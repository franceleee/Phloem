//! Weather and seasons. One call to `advance` = one day.

use super::biome::{Biome, ClimateParams, Rest};
use rand::Rng;
use std::f32::consts::TAU;

pub const DAYS_PER_YEAR: u32 = 365;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
    /// Rainforest: the long wet part of the year.
    Wet,
    /// Rainforest: about three months of little rain.
    Dry,
}

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
            Season::Wet => "Wet season",
            Season::Dry => "Dry season",
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Climate {
    /// Days since the game started.
    pub day: u32,
    /// Mean air temperature today, deg C.
    pub temp: f32,
    /// Lowest temperature tonight, deg C.
    pub temp_min: f32,
    /// Relative humidity 0..1.
    pub humidity: f32,
    /// Vapour pressure deficit, kPa: how hard the air pulls water out of leaves.
    pub vpd: f32,
    /// Rain today, mm.
    pub rain: f32,
    /// Cloud cover 0..1.
    pub cloud: f32,
    /// Photosynthetically active radiation reaching open ground today, mol/m2/day.
    pub par: f32,
    /// Hours of daylight.
    pub daylength: f32,
    /// Sun elevation at solar noon, radians.
    pub noon_elevation: f32,
    /// Running dryness: days since meaningful rain.
    pub dry_days: u32,
    /// Gaea mode with seasons off: the day of the year held here. Not saved.
    #[serde(skip)]
    pub locked_doy: Option<u32>,
    /// Which biome's climate this is. Saves from before biomes load as the woodland.
    #[serde(default)]
    pub biome: Biome,
    /// The dry season is on (biomes with one): it starts on its day and ends when the rains return.
    #[serde(default)]
    pub dry_season: bool,
    /// Year whose dry season has already begun, so early rains end it for good.
    #[serde(default)]
    pub dry_year: u32,
    /// Recent rain, mm, fading by a quarter each day: high after soaking rains.
    #[serde(default)]
    pub wet_mm: f32,
}

/// Day of year the game starts on (early spring).
pub const START_DOY: u32 = 75;
/// Rain cannot end a dry season before it is this many days old (early rains come from day 40).
const DRY_SEASON_MIN_DAYS: u32 = 40;

impl Climate {
    pub fn new() -> Self {
        Self::new_in(Biome::Woodland)
    }

    pub fn new_in(biome: Biome) -> Self {
        let p = &biome.params().climate;
        let mut c = Self {
            locked_doy: None,
            biome,
            dry_season: false,
            dry_year: 0,
            wet_mm: 0.0,
            day: 0,
            temp: if biome == Biome::Woodland { 10.0 } else { p.temp_mean },
            temp_min: 4.0,
            humidity: 0.7,
            vpd: 0.4,
            rain: 0.0,
            cloud: 0.3,
            par: 20.0,
            daylength: 12.0,
            noon_elevation: 0.8,
            dry_days: 0,
        };
        c.compute_sun();
        c
    }

    pub fn day_of_year(&self) -> u32 {
        self.locked_doy.unwrap_or((self.day + START_DOY) % DAYS_PER_YEAR)
    }

    /// Year (from 1) and day of the year for a day count since planting.
    pub fn date_of(day: u32) -> (u32, u32) {
        ((day + START_DOY) / DAYS_PER_YEAR + 1, (day + START_DOY) % DAYS_PER_YEAR)
    }

    pub fn year(&self) -> u32 {
        (self.day + START_DOY) / DAYS_PER_YEAR + 1
    }

    fn params(&self) -> &'static ClimateParams {
        &self.biome.params().climate
    }

    pub fn season(&self) -> Season {
        if self.params().dry_season.is_some() {
            return if self.dry_season { Season::Dry } else { Season::Wet };
        }
        match self.day_of_year() {
            79..=171 => Season::Spring,
            172..=264 => Season::Summer,
            265..=354 => Season::Autumn,
            _ => Season::Winter,
        }
    }

    /// 0 at the start of the season, 1 at its end.
    pub fn season_progress(&self) -> f32 {
        let d = self.day_of_year() as f32;
        if let Some(ds) = &self.params().dry_season {
            let (start, len) = (ds.start_doy as f32, ds.days as f32);
            let since = (d - start).rem_euclid(DAYS_PER_YEAR as f32);
            return if self.dry_season {
                (since / len).clamp(0.0, 1.0)
            } else {
                ((since - len).rem_euclid(DAYS_PER_YEAR as f32) / (DAYS_PER_YEAR as f32 - len)).clamp(0.0, 1.0)
            };
        }
        let (a, b) = match self.season() {
            Season::Spring => (79.0, 172.0),
            Season::Summer => (172.0, 265.0),
            Season::Autumn => (265.0, 355.0),
            Season::Winter => {
                let d2 = if d >= 355.0 { d - 355.0 } else { d + 10.0 };
                return (d2 / 89.0).clamp(0.0, 1.0);
            }
            Season::Wet | Season::Dry => return 0.0,
        };
        ((d - a) / (b - a)).clamp(0.0, 1.0)
    }

    fn declination(&self) -> f32 {
        let doy = self.day_of_year() as f32;
        23.44f32.to_radians() * (TAU * (doy - 80.0) / 365.0).sin()
    }

    fn compute_sun(&mut self) {
        let lat = self.params().latitude.to_radians();
        let dec = self.declination();
        self.noon_elevation = std::f32::consts::FRAC_PI_2 - (lat - dec);
        // Sunrise hour angle.
        let cos_h = (-lat.tan() * dec.tan()).clamp(-1.0, 1.0);
        self.daylength = 2.0 * cos_h.acos().to_degrees() / 15.0;
    }

    /// Sun direction (unit vector pointing TO the sun) at a time of day (0..24 h).
    /// Returns None while the sun is below the horizon. x = east, y = up, z = south.
    pub fn sun_dir(&self, hour: f32) -> Option<[f32; 3]> {
        let lat = self.params().latitude.to_radians();
        let dec = self.declination();
        let h = ((hour - 12.0) * 15.0).to_radians();
        let sin_el = lat.sin() * dec.sin() + lat.cos() * dec.cos() * h.cos();
        if sin_el <= 0.0 {
            return None;
        }
        let el = sin_el.asin();
        let cos_az = ((dec.sin() - el.sin() * lat.sin()) / (el.cos() * lat.cos())).clamp(-1.0, 1.0);
        let mut az = cos_az.acos(); // from north
        if h > 0.0 {
            az = TAU - az;
        }
        // az measured from north, clockwise toward east.
        let x = el.cos() * az.sin();
        let z = -el.cos() * az.cos(); // north is -z, so south is +z
        Some([x, el.sin(), z])
    }

    /// After midsummer, once days fall below 14 h: plants set bud and store for winter.
    /// Only biomes whose plants rest for the cold have short days in this sense.
    pub fn short_days(&self) -> bool {
        if self.params().rest.kind != Rest::Cold {
            return false;
        }
        let doy = self.day_of_year();
        (doy > 200 && self.daylength < 14.0) || doy < 80 || doy > 330
    }

    /// Today's rest cue for plants: none in the growing season, the cold rest after midsummer's
    /// short days, or the dry-season rest (aestivation).
    pub fn rest(&self) -> Rest {
        match self.params().rest.kind {
            Rest::Cold if self.short_days() => Rest::Cold,
            Rest::Dry if self.dry_season => Rest::Dry,
            _ => Rest::None,
        }
    }

    /// Days until the next dry season begins (0 while it is on); None in biomes without one.
    pub fn days_to_dry_season(&self) -> Option<u32> {
        let ds = self.params().dry_season.as_ref()?;
        if self.dry_season {
            return Some(0);
        }
        Some((ds.start_doy + DAYS_PER_YEAR - self.day_of_year()) % DAYS_PER_YEAR)
    }

    /// End of the day, after any weather event changed it: the dry season begins on its day and
    /// ends once soaking rains have come back (not by the calendar).
    pub fn settle_day(&mut self) {
        self.wet_mm = self.wet_mm * 0.75 + self.rain;
        let Some(ds) = &self.params().dry_season else {
            self.dry_season = false;
            return;
        };
        let since = (self.day_of_year() + DAYS_PER_YEAR - ds.start_doy) % DAYS_PER_YEAR;
        if !self.dry_season && since < 30 && self.dry_year != self.year() {
            self.dry_season = true;
            self.dry_year = self.year();
            // The wet season's rain is behind us: only rain inside the dry season can end it.
            self.wet_mm = 0.0;
        } else if self.dry_season && ((since >= DRY_SEASON_MIN_DAYS && self.wet_mm >= 30.0) || since > ds.days + 60) {
            self.dry_season = false;
        }
    }

    /// Apply a weather event's change to today's weather and recompute dryness of the air.
    pub fn modify(&mut self, dtemp: f32, rain: Option<f32>, frost_night: Option<f32>, humidity_scale: f32) {
        self.temp += dtemp;
        self.temp_min += dtemp;
        if let Some(r) = rain {
            self.rain = r;
            if r > 3.0 {
                self.dry_days = 0;
            }
            if r > 0.0 {
                self.cloud = self.cloud.max(0.7);
            } else {
                self.cloud *= 0.4;
            }
        }
        if let Some(f) = frost_night {
            self.temp_min = f;
            self.temp = self.temp.min(f + 9.0);
        }
        self.humidity = (self.humidity * humidity_scale).clamp(0.15, 0.98);
        self.vpd = svp(self.temp) * (1.0 - self.humidity);
    }

    pub fn sunrise(&self) -> f32 {
        12.0 - self.daylength / 2.0
    }

    pub fn sunset(&self) -> f32 {
        12.0 + self.daylength / 2.0
    }

    pub fn advance(&mut self, rng: &mut impl Rng) {
        let p = self.params();
        self.day += 1;
        self.compute_sun();
        let doy = self.day_of_year() as f32;
        // The dry regime holds from the dry season's first day to the end of its window; after
        // that the wet season's rain returns (unless late rains hold it off).
        let dry = p.dry_season.as_ref().filter(|ds| self.dry_season && (self.day_of_year() + DAYS_PER_YEAR - ds.start_doy) % DAYS_PER_YEAR < ds.days);
        let seasonal = (TAU * (doy - p.temp_phase_doy) / 365.0).sin();
        let mean = p.temp_mean + p.temp_amp * seasonal + dry.map_or(0.0, |d| d.temp_rise);
        // Weather persists from day to day.
        let wobble: f32 = rng.random_range(-p.wobble..p.wobble);
        self.temp = (self.temp * 0.35 + (mean + wobble) * 0.65).clamp(-25.0, 40.0);
        self.temp_min = self.temp - rng.random_range(p.night_drop.0..p.night_drop.1);

        let (rain_chance, rain_mm, humidity_base) = match dry {
            Some(d) => (d.rain_chance, d.rain_mm, d.humidity_base),
            None => (p.rain_chance + p.rain_amp * (TAU * (doy - p.rain_peak_doy) / 365.0).cos(), p.rain_mm, p.humidity_base),
        };
        let raining = rng.random::<f32>() < rain_chance;
        self.cloud = if raining {
            rng.random_range(0.6..1.0)
        } else {
            (self.cloud * 0.5 + rng.random_range(0.0..0.5) * 0.5).clamp(0.0, 1.0)
        };
        self.rain = if raining { rng.random_range(rain_mm.0..rain_mm.1) } else { 0.0 };
        if self.rain > 3.0 {
            self.dry_days = 0;
        } else {
            self.dry_days += 1;
        }
        self.humidity = (humidity_base + 0.4 * self.cloud + if raining { 0.1 } else { 0.0 }).clamp(0.2, 0.98);
        self.vpd = svp(self.temp) * (1.0 - self.humidity);

        // Clear-sky PAR scales with day length and sun height; clouds cut it.
        let clear = 62.0 * self.noon_elevation.sin().max(0.05) * (self.daylength / 24.0) * 1.25;
        self.par = clear * (1.0 - 0.7 * self.cloud);
    }
}

impl Default for Climate {
    fn default() -> Self {
        Self::new()
    }
}

/// Saturation vapour pressure in kPa (Tetens).
pub fn svp(t: f32) -> f32 {
    0.6108 * ((17.27 * t) / (t + 237.3)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn summer_days_longer_than_winter() {
        let mut c = Climate::new();
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(1);
        let mut summer = 0.0;
        let mut winter = 24.0f32;
        for _ in 0..365 {
            c.advance(&mut rng);
            summer = f32::max(summer, c.daylength);
            winter = winter.min(c.daylength);
        }
        assert!(summer > 15.0 && winter < 9.5, "summer {summer} winter {winter}");
    }

    #[test]
    fn rainforest_is_warm_with_one_dry_season() {
        for seed in 1..=5 {
            rainforest_years(seed);
        }
    }

    fn rainforest_years(seed: u64) {
        let mut c = Climate::new_in(Biome::Rainforest);
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let (mut coldest, mut dry_days, mut starts) = (99.0f32, 0, 0);
        let (mut short, mut long) = (24.0f32, 0.0f32);
        let (mut rain_wet, mut rain_dry) = (0.0, 0.0);
        let mut was_dry = false;
        let mut run = 0;
        for _ in 0..(3 * 365) {
            c.advance(&mut rng);
            c.settle_day();
            if c.dry_season {
                run += 1;
            } else {
                // Every dry season, the later ones too, lasts six weeks to five months.
                assert!(!was_dry || (40..=150).contains(&run), "seed {seed}: a dry season of {run} days");
                run = 0;
            }
            coldest = coldest.min(c.temp_min);
            short = short.min(c.daylength);
            long = long.max(c.daylength);
            if c.dry_season {
                dry_days += 1;
                rain_dry += c.rain;
            } else {
                rain_wet += c.rain;
            }
            if c.dry_season && !was_dry {
                starts += 1;
                assert_eq!(c.season(), Season::Dry);
            }
            was_dry = c.dry_season;
            assert_eq!(c.rest(), if c.dry_season { Rest::Dry } else { Rest::None });
            assert!(!c.short_days());
        }
        assert!(coldest > 10.0, "no frost: coldest night {coldest}");
        assert_eq!(starts, 3, "seed {seed}: one dry season a year");
        let per_year = dry_days as f32 / 3.0;
        assert!((75.0..=120.0).contains(&per_year), "seed {seed}: dry season about three months: {per_year} days");
        assert!(rain_dry / (dry_days as f32) < 0.2 * rain_wet / ((3 * 365 - dry_days) as f32), "the dry season is dry");
        assert!(long - short < 0.6 && (short - 12.0).abs() < 0.5, "about 12 h days all year: {short}..{long}");
    }

    #[test]
    fn woodland_has_no_dry_season() {
        let mut c = Climate::new();
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(1);
        for _ in 0..365 {
            c.advance(&mut rng);
            c.settle_day();
            assert!(!c.dry_season);
            assert_ne!(c.rest(), Rest::Dry);
        }
    }

    #[test]
    fn sun_is_south_at_noon_and_down_at_midnight() {
        let c = Climate::new();
        let s = c.sun_dir(12.0).unwrap();
        assert!(s[2] > 0.0 && s[1] > 0.0);
        assert!(c.sun_dir(0.0).is_none());
    }
}
