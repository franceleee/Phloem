//! Weather and seasons. One call to `advance` = one day.

use rand::Rng;
use std::f32::consts::TAU;

pub const DAYS_PER_YEAR: u32 = 365;
/// Latitude of the plot in degrees (temperate).
const LATITUDE: f32 = 45.0;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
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
}

/// Day of year the game starts on (early spring).
pub const START_DOY: u32 = 75;

impl Climate {
    pub fn new() -> Self {
        let mut c = Self {
            locked_doy: None,
            day: 0,
            temp: 10.0,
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

    pub fn season(&self) -> Season {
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
        let (a, b) = match self.season() {
            Season::Spring => (79.0, 172.0),
            Season::Summer => (172.0, 265.0),
            Season::Autumn => (265.0, 355.0),
            Season::Winter => {
                let d2 = if d >= 355.0 { d - 355.0 } else { d + 10.0 };
                return (d2 / 89.0).clamp(0.0, 1.0);
            }
        };
        ((d - a) / (b - a)).clamp(0.0, 1.0)
    }

    fn declination(&self) -> f32 {
        let doy = self.day_of_year() as f32;
        23.44f32.to_radians() * (TAU * (doy - 80.0) / 365.0).sin()
    }

    fn compute_sun(&mut self) {
        let lat = LATITUDE.to_radians();
        let dec = self.declination();
        self.noon_elevation = std::f32::consts::FRAC_PI_2 - (lat - dec);
        // Sunrise hour angle.
        let cos_h = (-lat.tan() * dec.tan()).clamp(-1.0, 1.0);
        self.daylength = 2.0 * cos_h.acos().to_degrees() / 15.0;
    }

    /// Sun direction (unit vector pointing TO the sun) at a time of day (0..24 h).
    /// Returns None while the sun is below the horizon. x = east, y = up, z = south.
    pub fn sun_dir(&self, hour: f32) -> Option<[f32; 3]> {
        let lat = LATITUDE.to_radians();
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
    pub fn short_days(&self) -> bool {
        let doy = self.day_of_year();
        (doy > 200 && self.daylength < 14.0) || doy < 80 || doy > 330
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
        self.day += 1;
        self.compute_sun();
        let doy = self.day_of_year() as f32;
        let seasonal = (TAU * (doy - 110.0) / 365.0).sin();
        let mean = 11.0 + 11.0 * seasonal;
        // Weather persists from day to day.
        let wobble: f32 = rng.random_range(-3.0..3.0);
        self.temp = (self.temp * 0.35 + (mean + wobble) * 0.65).clamp(-25.0, 40.0);
        self.temp_min = self.temp - rng.random_range(4.0..9.0);

        let rain_chance = 0.28 + 0.08 * (TAU * (doy - 300.0) / 365.0).cos();
        let raining = rng.random::<f32>() < rain_chance;
        self.cloud = if raining {
            rng.random_range(0.6..1.0)
        } else {
            (self.cloud * 0.5 + rng.random_range(0.0..0.5) * 0.5).clamp(0.0, 1.0)
        };
        self.rain = if raining { rng.random_range(1.0..18.0) } else { 0.0 };
        if self.rain > 3.0 {
            self.dry_days = 0;
        } else {
            self.dry_days += 1;
        }
        self.humidity = (0.45 + 0.4 * self.cloud + if raining { 0.1 } else { 0.0 }).clamp(0.2, 0.98);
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
    fn sun_is_south_at_noon_and_down_at_midnight() {
        let c = Climate::new();
        let s = c.sun_dir(12.0).unwrap();
        assert!(s[2] > 0.0 && s[1] > 0.0);
        assert!(c.sun_dir(0.0).is_none());
    }
}
