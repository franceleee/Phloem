//! Biomes as data. A biome is a climate, a soil, a pool of neighbouring species and a set of
//! events, all read from one table (`Biome::params`). The rest of the simulation reads these
//! numbers instead of asking "is this the rainforest?", so a new biome is a new table row.

use super::events::HazardKind;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Biome {
    /// Temperate woodland edge: four seasons, a cold winter rest.
    #[default]
    Woodland,
    /// Lowland tropical rainforest: warm all year, a wet season and one dry season.
    Rainforest,
    /// Warm arid desert edge: scarce rain, hot dry summer aestivation, sandy rocky soil.
    Desert,
    /// Mild humid wetland: abundant rain, rich peat soil, lush competition, cool winter rest.
    Wetland,
    /// High alpine ridge: short cool summer, long freezing winter, rocky scree, frequent late frosts.
    Alpine,
}

impl Biome {
    pub const ALL: [Biome; 5] = [Biome::Rainforest, Biome::Woodland, Biome::Desert, Biome::Wetland, Biome::Alpine];

    pub fn params(self) -> &'static BiomeParams {
        match self {
            Biome::Woodland => &WOODLAND,
            Biome::Rainforest => &RAINFOREST,
            Biome::Desert => &DESERT,
            Biome::Wetland => &WETLAND,
            Biome::Alpine => &ALPINE,
        }
    }

    pub fn name(self) -> &'static str {
        self.params().name
    }
}

/// Why a plant rests. More reasons (flooding, shade, fire) can join later.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rest {
    /// Not resting: the growing season.
    #[default]
    None,
    /// Winter dormancy, cued by shortening days and cold.
    Cold,
    /// Aestivation: the dry-season rest, cued by drought and ended by the rains.
    Dry,
}

/// The main rest of a biome's year and roughly how long it lasts.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct SeasonRest {
    pub kind: Rest,
    pub days: f32,
}

impl Default for SeasonRest {
    fn default() -> Self {
        SeasonRest { kind: Rest::Cold, days: 150.0 }
    }
}

/// One dry season a year: rain is rare from `start_doy` for about `days` days.
pub struct DrySeason {
    pub start_doy: u32,
    pub days: u32,
    pub rain_chance: f32,
    pub rain_mm: (f32, f32),
    pub humidity_base: f32,
    /// The dry season is this much warmer, deg C.
    pub temp_rise: f32,
}

pub struct ClimateParams {
    /// Degrees north. Sets day length and the sun's path.
    pub latitude: f32,
    pub temp_mean: f32,
    /// Seasonal swing of the daily mean, deg C.
    pub temp_amp: f32,
    /// Day of the year the seasonal swing is at its mean, rising (the warmest day is a quarter year later).
    pub temp_phase_doy: f32,
    /// Random day-to-day change, deg C.
    pub wobble: f32,
    /// How much colder the night is than the day's mean, deg C (range).
    pub night_drop: (f32, f32),
    pub rain_chance: f32,
    /// Seasonal swing of the rain chance, wettest around `rain_peak_doy`.
    pub rain_amp: f32,
    pub rain_peak_doy: f32,
    pub rain_mm: (f32, f32),
    pub humidity_base: f32,
    pub dry_season: Option<DrySeason>,
    /// The rest this biome's plants make each year.
    pub rest: SeasonRest,
    /// Days of the year on which the game warns if the stores look thin for the rest.
    pub warn_doys: [u32; 3],
}

pub struct SoilParams {
    /// Names of the four strata, top first.
    pub names: [&'static str; 4],
    /// Plant-available water per metre of soil, mm: base + loaminess * extra.
    pub water_per_m: [(f32, f32); 4],
    /// Mineral nitrogen per layer, g/m2: base + fertility * extra.
    pub nitrogen: [(f32, f32); 4],
    /// Organic matter (litter, humus), g/m2: base + fertility * extra.
    pub organic: (f32, f32),
    /// Noise level above which a cell is rock. Higher: fewer rocks.
    pub rock_above: f32,
    /// How fast organic matter releases nitrogen, relative to the woodland.
    pub mineralization: f32,
    /// How much draining water washes nitrogen down and out, relative to the woodland.
    pub leaching: f32,
}

/// How the neighbouring species are drawn. Genes not named here stay fully random.
pub struct RivalPool {
    /// Share of species with long-lived (evergreen) leaves. None: leaf life stays random.
    pub evergreen_share: Option<f32>,
    /// Leaf-life gene range (0..1) for evergreen and for leaf-dropping species.
    pub evergreen_leaf_gene: (f32, f32),
    pub deciduous_leaf_gene: (f32, f32),
    /// (gene, low, high): other genes drawn within a range.
    pub genes: &'static [(super::genes::Gene, f32, f32)],
    /// Days of the year (inclusive) on which mature rivals scatter seed.
    pub seed_doys: (u32, u32),
}

/// When an event can be forecast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    /// Only while the dry season is on.
    DrySeason,
}

/// An event kind that can come between two days of the year (inclusive; wraps past new year).
pub struct EventRule {
    pub kind: HazardKind,
    pub from_doy: u32,
    pub to_doy: u32,
    pub when: When,
}

impl EventRule {
    pub fn fits(&self, doy: u32, dry_season: bool) -> bool {
        let in_window = if self.from_doy <= self.to_doy { (self.from_doy..=self.to_doy).contains(&doy) } else { doy >= self.from_doy || doy <= self.to_doy };
        in_window && (self.when == When::Always || dry_season)
    }
}

pub struct BiomeParams {
    pub name: &'static str,
    pub climate: ClimateParams,
    pub soil: SoilParams,
    pub rivals: RivalPool,
    pub events: &'static [EventRule],
}

const fn rule(kind: HazardKind, from_doy: u32, to_doy: u32) -> EventRule {
    EventRule { kind, from_doy, to_doy, when: When::Always }
}

const fn dry_rule(kind: HazardKind, from_doy: u32, to_doy: u32) -> EventRule {
    EventRule { kind, from_doy, to_doy, when: When::DrySeason }
}

pub static WOODLAND: BiomeParams = BiomeParams {
    name: "Woodland",
    climate: ClimateParams {
        latitude: 45.0,
        temp_mean: 11.0,
        temp_amp: 11.0,
        temp_phase_doy: 110.0,
        wobble: 3.0,
        night_drop: (4.0, 9.0),
        rain_chance: 0.28,
        rain_amp: 0.08,
        rain_peak_doy: 300.0,
        rain_mm: (1.0, 18.0),
        humidity_base: 0.45,
        dry_season: None,
        rest: SeasonRest { kind: Rest::Cold, days: 150.0 },
        warn_doys: [235, 265, 295],
    },
    soil: SoilParams {
        names: ["Topsoil", "Subsoil", "Clay", "Deep"],
        water_per_m: [(80.0, 110.0), (70.0, 100.0), (140.0, 0.0), (90.0, 0.0)],
        nitrogen: [(4.0, 8.0), (2.0, 3.0), (1.0, 0.0), (0.4, 0.0)],
        organic: (150.0, 250.0),
        rock_above: 0.42,
        mineralization: 1.0,
        leaching: 1.0,
    },
    rivals: RivalPool { evergreen_share: None, evergreen_leaf_gene: (0.0, 1.0), deciduous_leaf_gene: (0.0, 1.0), genes: &[], seed_doys: (230, 250) },
    // Order matters: it keeps the woodland's random draws exactly as before biomes existed.
    events: &[
        rule(HazardKind::LateFrost, 85, 130),
        rule(HazardKind::DrySpell, 150, 250),
        rule(HazardKind::HeatWave, 150, 250),
        rule(HazardKind::Aphids, 120, 230),
        rule(HazardKind::Grazers, 60, 250),
        rule(HazardKind::Caterpillars, 100, 250),
        rule(HazardKind::Storm, 90, 330),
        rule(HazardKind::SoakingRain, 90, 330),
    ],
};

/// The rainforest's dry season: about three months from mid July (day 200).
pub const RF_DRY_START: u32 = 200;
pub const RF_DRY_DAYS: u32 = 90;

pub static RAINFOREST: BiomeParams = BiomeParams {
    name: "Rainforest",
    climate: ClimateParams {
        latitude: 5.0,
        temp_mean: 25.5,
        temp_amp: 0.0,
        temp_phase_doy: 110.0,
        wobble: 1.5,
        night_drop: (5.0, 8.0),
        rain_chance: 0.6,
        rain_amp: 0.0,
        rain_peak_doy: 0.0,
        rain_mm: (3.0, 30.0),
        humidity_base: 0.6,
        dry_season: Some(DrySeason { start_doy: RF_DRY_START, days: RF_DRY_DAYS, rain_chance: 0.07, rain_mm: (0.5, 5.0), humidity_base: 0.3, temp_rise: 2.5 }),
        rest: SeasonRest { kind: Rest::Dry, days: RF_DRY_DAYS as f32 },
        warn_doys: [RF_DRY_START - 40, RF_DRY_START - 25, RF_DRY_START - 10],
    },
    soil: SoilParams {
        // Thin, old, weathered soil: the nitrogen sits in the litter and humus, the red laterite
        // below is poor. Warmth rots litter fast; heavy rain washes nitrogen away.
        names: ["Leaf litter and humus", "Topsoil", "Laterite", "Saprolite"],
        water_per_m: [(110.0, 90.0), (80.0, 60.0), (110.0, 0.0), (70.0, 0.0)],
        nitrogen: [(2.0, 3.0), (0.8, 1.2), (0.3, 0.0), (0.1, 0.0)],
        organic: (450.0, 350.0),
        rock_above: 0.62,
        mineralization: 2.2,
        leaching: 3.0,
    },
    rivals: RivalPool {
        evergreen_share: Some(0.75),
        // Leaf life gene 0.72..1 is 313-400 days (evergreen); 0.05..0.55 is 105-260 days.
        evergreen_leaf_gene: (0.72, 1.0),
        deciduous_leaf_gene: (0.05, 0.55),
        // Denser wood (more trees), bolder stomata.
        genes: &[(super::genes::Gene::WoodDensity, 0.35, 1.0), (super::genes::Gene::WaterCaution, 0.1, 0.8)],
        // Seed falls early in the wet season, so seedlings have months of rain before the dry season.
        seed_doys: (100, 120),
    },
    events: &[
        rule(HazardKind::DrySpell, 300, 170),
        dry_rule(HazardKind::HeatWave, 205, 285),
        dry_rule(HazardKind::EarlyRains, 240, 262),
        dry_rule(HazardKind::LateRains, 272, 286),
        rule(HazardKind::Aphids, 0, 364),
        rule(HazardKind::Grazers, 0, 364),
        rule(HazardKind::Caterpillars, 0, 364),
        rule(HazardKind::Storm, 0, 364),
        rule(HazardKind::SoakingRain, 295, 190),
    ],
};

/// The desert's long dry summer: about 130 days from day 170.
pub const DESERT_DRY_START: u32 = 170;
pub const DESERT_DRY_DAYS: u32 = 130;

pub static DESERT: BiomeParams = BiomeParams {
    name: "Desert",
    climate: ClimateParams {
        latitude: 28.0,
        temp_mean: 23.0,
        temp_amp: 7.5,
        temp_phase_doy: 105.0,
        wobble: 2.5,
        night_drop: (10.0, 15.0),
        rain_chance: 0.18,
        rain_amp: 0.05,
        rain_peak_doy: 45.0,
        rain_mm: (2.0, 16.0),
        humidity_base: 0.28,
        dry_season: Some(DrySeason { start_doy: DESERT_DRY_START, days: DESERT_DRY_DAYS, rain_chance: 0.03, rain_mm: (0.5, 4.0), humidity_base: 0.18, temp_rise: 4.0 }),
        rest: SeasonRest { kind: Rest::Dry, days: DESERT_DRY_DAYS as f32 },
        warn_doys: [DESERT_DRY_START - 40, DESERT_DRY_START - 25, DESERT_DRY_START - 10],
    },
    soil: SoilParams {
        names: ["Sand crust", "Caliche sand", "Gravel", "Deep aquifer"],
        water_per_m: [(55.0, 45.0), (65.0, 55.0), (95.0, 0.0), (120.0, 0.0)],
        nitrogen: [(2.0, 3.5), (1.2, 2.0), (0.6, 0.0), (0.3, 0.0)],
        organic: (50.0, 90.0),
        rock_above: 0.36,
        mineralization: 0.85,
        leaching: 0.5,
    },
    rivals: RivalPool {
        evergreen_share: Some(0.45),
        evergreen_leaf_gene: (0.72, 1.0),
        deciduous_leaf_gene: (0.05, 0.55),
        genes: &[(super::genes::Gene::WaterCaution, 0.55, 1.0), (super::genes::Gene::RootShare, 0.5, 1.0), (super::genes::Gene::LeafSize, 0.0, 0.45)],
        seed_doys: (60, 90),
    },
    events: &[
        rule(HazardKind::DrySpell, 0, 364),
        dry_rule(HazardKind::HeatWave, 175, 295),
        dry_rule(HazardKind::EarlyRains, 250, 280),
        dry_rule(HazardKind::LateRains, 285, 305),
        rule(HazardKind::Storm, 0, 364),
        rule(HazardKind::SoakingRain, 310, 150),
        rule(HazardKind::Grazers, 30, 165),
        rule(HazardKind::Caterpillars, 30, 165),
    ],
};

pub static WETLAND: BiomeParams = BiomeParams {
    name: "Wetland",
    climate: ClimateParams {
        latitude: 42.0,
        temp_mean: 12.5,
        temp_amp: 9.5,
        temp_phase_doy: 110.0,
        wobble: 2.0,
        night_drop: (5.0, 9.0),
        rain_chance: 0.48,
        rain_amp: 0.1,
        rain_peak_doy: 150.0,
        rain_mm: (3.0, 26.0),
        humidity_base: 0.78,
        dry_season: None,
        rest: SeasonRest { kind: Rest::Cold, days: 120.0 },
        warn_doys: [230, 250, 265],
    },
    soil: SoilParams {
        names: ["Peat moss", "Muck", "Alluvial silt", "Water table"],
        water_per_m: [(160.0, 80.0), (150.0, 70.0), (170.0, 0.0), (180.0, 0.0)],
        nitrogen: [(5.0, 9.0), (3.0, 4.0), (1.5, 0.0), (0.8, 0.0)],
        organic: (420.0, 380.0),
        rock_above: 0.85,
        mineralization: 0.75,
        leaching: 1.8,
    },
    rivals: RivalPool {
        evergreen_share: None,
        evergreen_leaf_gene: (0.0, 1.0),
        deciduous_leaf_gene: (0.0, 1.0),
        genes: &[(super::genes::Gene::WaterCaution, 0.0, 0.45), (super::genes::Gene::LeafSize, 0.45, 1.0)],
        seed_doys: (220, 245),
    },
    events: &[
        rule(HazardKind::LateFrost, 80, 120),
        rule(HazardKind::SoakingRain, 60, 330),
        rule(HazardKind::Storm, 60, 330),
        rule(HazardKind::Aphids, 110, 250),
        rule(HazardKind::Grazers, 60, 260),
        rule(HazardKind::Caterpillars, 60, 260),
        rule(HazardKind::DrySpell, 180, 230),
    ],
};

pub static ALPINE: BiomeParams = BiomeParams {
    name: "Alpine",
    climate: ClimateParams {
        latitude: 46.0,
        temp_mean: 8.5,
        temp_amp: 11.5,
        temp_phase_doy: 120.0,
        wobble: 2.8,
        night_drop: (7.0, 12.0),
        rain_chance: 0.36,
        rain_amp: 0.08,
        rain_peak_doy: 165.0,
        rain_mm: (2.0, 20.0),
        humidity_base: 0.52,
        dry_season: None,
        rest: SeasonRest { kind: Rest::Cold, days: 175.0 },
        warn_doys: [215, 235, 250],
    },
    soil: SoilParams {
        names: ["Alpine turf", "Stony loam", "Scree", "Bedrock"],
        water_per_m: [(75.0, 65.0), (60.0, 50.0), (70.0, 0.0), (50.0, 0.0)],
        nitrogen: [(3.0, 5.0), (1.4, 2.0), (0.6, 0.0), (0.2, 0.0)],
        organic: (120.0, 160.0),
        rock_above: 0.32,
        mineralization: 0.65,
        leaching: 1.2,
    },
    rivals: RivalPool {
        evergreen_share: Some(0.55),
        evergreen_leaf_gene: (0.72, 1.0),
        deciduous_leaf_gene: (0.05, 0.55),
        genes: &[(super::genes::Gene::HardeningSpeed, 0.55, 1.0), (super::genes::Gene::InternodeLength, 0.0, 0.45), (super::genes::Gene::WoodDensity, 0.45, 0.95)],
        seed_doys: (205, 225),
    },
    events: &[
        rule(HazardKind::LateFrost, 90, 155),
        rule(HazardKind::Storm, 70, 340),
        rule(HazardKind::SoakingRain, 110, 260),
        rule(HazardKind::DrySpell, 160, 220),
        rule(HazardKind::Grazers, 120, 220),
        rule(HazardKind::Caterpillars, 120, 220),
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_wrap_past_new_year() {
        let r = rule(HazardKind::DrySpell, 300, 170);
        assert!(r.fits(320, false) && r.fits(10, false) && !r.fits(200, false));
        let d = dry_rule(HazardKind::LateRains, 272, 286);
        assert!(d.fits(280, true) && !d.fits(280, false));
    }

    #[test]
    fn rainforest_has_no_frost_events() {
        assert!(Biome::Rainforest.params().events.iter().all(|e| e.kind != HazardKind::LateFrost));
        assert!(Biome::Desert.params().events.iter().all(|e| e.kind != HazardKind::LateFrost));
        assert_eq!(Biome::Desert.params().climate.rest.kind, Rest::Dry);
        assert_eq!(Biome::Wetland.params().climate.rest.kind, Rest::Cold);
        assert_eq!(Biome::Alpine.params().climate.rest.kind, Rest::Cold);
    }
}
