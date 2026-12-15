//! The species table (DNA_DESIGN.md sections 3 and 5): real species, keyed by their binomial,
//! each with its fixed ways of living (how it is pollinated, how its seeds travel, whether it
//! makes runners, its growth form and flowering season) and, for each value, a typical setting
//! and a range. Ways of living never mutate; values vary inside the range. Each way of living
//! is one row of data (`Pollination::row`, `SeedTravel::row`, `Runners::row`), so adding a way
//! means adding a row.

use super::dna::Dna;
use super::genes::Gene;
use super::structure::{GrowthForm, NutrientFlags, PlantBody, PlantWays, VectorKind};
use std::sync::OnceLock;

/// Plain-English summary of a plant's ways of living ("pollinated by insects; seeds ...").
pub fn ways_summary(ways: PlantWays) -> String {
    let pol = match ways.pollination {
        Pollination::Insects => "pollinated by insects",
        Pollination::Wind => "pollinated by the wind",
        Pollination::Selfing => "its own pollen",
        Pollination::Spores => "spores, no flowers",
    };
    let run = ways
        .runners
        .row()
        .map(|r| format!(", spreads by {}s", r.words.trim_start_matches("a ").trim_start_matches("an ")))
        .unwrap_or_default();
    format!("{pol}; seeds {}{run}", ways.travel.row().words)
}

/// How the flowers are pollinated.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Pollination {
    /// Coloured petals; insects fly on warm, dry days.
    #[default]
    Insects,
    /// Small plain flowers; no insects needed, less fruit set, rain washes the pollen down.
    Wind,
    /// Its own pollen: no partner needed, little mixing.
    Selfing,
    /// No flowers at all (ferns): spores.
    Spores,
}

/// The numbers of a way of pollination.
pub struct PollinationRow {
    /// Chance a day that an open flower is pollinated in good weather.
    pub visit: f32,
    /// Share of that chance left on a rainy day.
    pub rain: f32,
    /// Insects need warmth: below the first temperature nothing flies, up to the second fewer do.
    pub needs_warmth: bool,
    /// Pollen comes only from the plant itself (no partner, no mixing).
    pub own_pollen: bool,
}

impl Pollination {
    pub fn row(self) -> &'static PollinationRow {
        match self {
            Pollination::Insects => &PollinationRow { visit: 0.3, rain: 0.25, needs_warmth: true, own_pollen: false },
            Pollination::Wind => &PollinationRow { visit: 0.15, rain: 0.5, needs_warmth: false, own_pollen: false },
            Pollination::Selfing => &PollinationRow { visit: 0.5, rain: 0.8, needs_warmth: false, own_pollen: true },
            Pollination::Spores => &PollinationRow { visit: 0.0, rain: 0.0, needs_warmth: false, own_pollen: true },
        }
    }
}

/// How the seeds leave the mother plant.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SeedTravel {
    /// Animals eat the fruit and drop the seeds far off, scattered.
    #[default]
    Animals,
    /// The heavy fruit drops under the crown; rodents carry a few off and bury them.
    Drop,
    /// Winged or tiny seeds (or spores) blow downwind, far.
    Wind,
    /// The ripe pods burst on a dry day and throw the seeds all round.
    Pods,
    /// The fruit floats: the seeds end up in the dampest ground nearby.
    Water,
    /// Ants carry the seeds a short way into rich spots.
    Ants,
}

/// Where a way sends the seeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    /// Any direction.
    Around,
    /// Downwind.
    Downwind,
    /// The dampest soil within reach.
    Damp,
    /// The richest soil within reach.
    Rich,
}

/// The numbers of a way of seed travel.
pub struct TravelRow {
    /// Plain words for the log ("thrown out as the pods burst").
    pub words: &'static str,
    /// How far the seeds go, m.
    pub min: f32,
    pub max: f32,
    pub aim: Aim,
    /// The fruit only lets go on a dry day.
    pub dry_only: bool,
    /// Share carried further by animals (2 to 8 m) and buried, which helps them sprout.
    pub carried: f32,
    /// Share of the seeds that escape being eaten or rotting where they land.
    pub survive: f32,
}

impl SeedTravel {
    pub fn row(self) -> &'static TravelRow {
        match self {
            SeedTravel::Animals => &TravelRow { words: "carried off by animals that eat the fruit", min: 3.0, max: 12.0, aim: Aim::Around, dry_only: false, carried: 0.0, survive: 0.6 },
            SeedTravel::Drop => &TravelRow { words: "dropped under the crown in their heavy fruit", min: 0.2, max: 1.5, aim: Aim::Around, dry_only: false, carried: 0.25, survive: 0.35 },
            SeedTravel::Wind => &TravelRow { words: "blown downwind", min: 2.0, max: 14.0, aim: Aim::Downwind, dry_only: true, carried: 0.0, survive: 0.5 },
            SeedTravel::Pods => &TravelRow { words: "thrown out as the pods burst", min: 2.0, max: 11.0, aim: Aim::Around, dry_only: true, carried: 0.0, survive: 0.5 },
            SeedTravel::Water => &TravelRow { words: "floated off to damp ground", min: 1.0, max: 9.0, aim: Aim::Damp, dry_only: false, carried: 0.0, survive: 0.55 },
            SeedTravel::Ants => &TravelRow { words: "carried by ants into rich spots", min: 0.3, max: 2.0, aim: Aim::Rich, dry_only: false, carried: 0.0, survive: 0.7 },
        }
    }
}

/// How the plant spreads from its own tissue.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Runners {
    #[default]
    None,
    /// Runners above ground that root where they touch down.
    Stolons,
    /// Rhizomes below ground.
    Rhizomes,
    /// Corms or bulbs beside the parent.
    Corms,
}

/// The numbers of a way of runners.
pub struct RunnerRow {
    pub words: &'static str,
    /// How far from the parent the new plant roots, m.
    pub min: f32,
    pub max: f32,
    /// Sugar one runner costs the parent, g C.
    pub cost: f32,
    /// How established the new plant starts (it grew from the parent's tissue), years.
    pub start_age: f32,
    /// Days between two runners at most.
    pub every: u32,
}

impl Runners {
    pub fn row(self) -> Option<&'static RunnerRow> {
        match self {
            Runners::None => None,
            Runners::Stolons => Some(&RunnerRow { words: "a runner", min: 0.4, max: 1.2, cost: 1.5, start_age: 0.3, every: 45 }),
            Runners::Rhizomes => Some(&RunnerRow { words: "a rhizome shoot", min: 0.2, max: 0.7, cost: 2.5, start_age: 0.5, every: 60 }),
            Runners::Corms => Some(&RunnerRow { words: "a corm", min: 0.05, max: 0.3, cost: 2.0, start_age: 0.4, every: 90 }),
        }
    }
}

/// When in the year it flowers.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Season {
    /// Any time in the growing season.
    #[default]
    Growing,
    /// At the start of the wet season (or spring).
    WetStart,
    /// After a dry spell, as the rains come back.
    AfterDry,
    /// Once in its life, big, and then it dies.
    Once,
}

impl Season {
    /// Days into a growing season (after the last rest) when flower buds may form.
    pub fn window(self) -> (u32, u32) {
        match self {
            Season::Growing => (21, 160),
            Season::WetStart | Season::AfterDry | Season::Once => (21, 100),
        }
    }
}

/// One species: who it is, how it lives, and where its values sit.
pub struct SpeciesRow {
    /// The only identifier (Franz): the binomial.
    pub binomial: &'static str,
    pub common: &'static str,
    pub body: PlantBody,
    pub pollination: Pollination,
    pub travel: SeedTravel,
    pub runners: Runners,
    pub season: Season,
    /// (value, typical setting, low, high). Values not listed take the full range around 0.5.
    pub values: &'static [(Gene, f32, f32, f32)],
}

impl SpeciesRow {
    pub fn ways_struct(&self) -> PlantWays {
        PlantWays {
            pollination: self.pollination,
            travel: self.travel,
            runners: self.runners,
            season: self.season,
        }
    }
    /// A value's typical setting and range in this species.
    pub fn value(&self, g: Gene) -> (f32, f32, f32) {
        self.values.iter().find(|v| v.0 == g).map(|v| (v.1, v.2, v.3)).unwrap_or((0.5, 0.0, 1.0))
    }

    /// The species' typical DNA (each listed value at its typical setting).
    pub fn typical(&self) -> Dna {
        self.values.iter().fold(Dna::from_str(""), |d, v| d.with(v.0, v.1))
    }

    /// A random individual of this species: each listed value drawn near its typical setting
    /// inside its range, unlisted values random, so every seed is distinct yet genuinely this species.
    pub fn random_dna(&self, rng: &mut impl rand::Rng) -> Dna {
        let mut d = Dna::random(rng);
        for &(g, t, lo, hi) in self.values {
            let spread = (hi - lo) * 0.38;
            let v = (t + rng.random_range(-spread..=spread)).clamp(lo, hi);
            d = d.with(g, v);
        }
        d
    }

    /// The plant words for its ways, for the Guide and the log ("exploding pods, insects").
    pub fn ways(&self) -> String {
        ways_summary(self.ways_struct())
    }
}

use Gene::*;

const SOIL_NUTRIENTS: NutrientFlags = NutrientFlags { epiphyte: false, carnivorous: false, parasitic: false, fixes_nitrogen: false };

/// Starter dispersal presets built on top of `PlantBody` + `PlantWays` (one for each way of seed
/// travel and one with runners).
pub const SPECIES: &[SpeciesRow] = &[
    SpeciesRow {
        binomial: "Hura crepitans",
        common: "sandbox tree",
        body: PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 28.0, SOIL_NUTRIENTS),
        pollination: Pollination::Insects,
        travel: SeedTravel::Pods,
        runners: Runners::None,
        season: Season::Growing,
        // A fast pioneer tree with light wood and big heart-shaped leaves on one trunk.
        values: &[(WoodDensity, 0.35, 0.15, 0.6), (InternodeLength, 0.65, 0.4, 0.9), (LeafSize, 0.7, 0.45, 0.95), (Leader, 0.7, 0.45, 0.95), (Branching, 0.4, 0.15, 0.65), (LeafPower, 0.65, 0.4, 0.9), (LeafLife, 0.45, 0.2, 0.7), (WaterCaution, 0.4, 0.15, 0.65), (RootShare, 0.45, 0.2, 0.7), (ShadeStretch, 0.6, 0.35, 0.85), (SeedNumber, 0.5, 0.3, 0.75), (ForagingReach, 0.6, 0.35, 0.85), (ReserveMargin, 0.4, 0.15, 0.65)],
    },
    SpeciesRow {
        binomial: "Mangifera indica",
        common: "mango",
        body: PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 24.0, SOIL_NUTRIENTS),
        pollination: Pollination::Insects,
        travel: SeedTravel::Animals,
        runners: Runners::None,
        season: Season::AfterDry,
        // Evergreen, deep-rooted and drought-hardy; one big seed in a sweet fruit.
        values: &[(WoodDensity, 0.6, 0.4, 0.85), (LeafLife, 0.8, 0.6, 1.0), (RootShare, 0.6, 0.4, 0.85), (WaterCaution, 0.6, 0.35, 0.85), (LeafSize, 0.6, 0.35, 0.85), (Branching, 0.6, 0.35, 0.85), (Leader, 0.5, 0.25, 0.75), (SeedNumber, 0.15, 0.0, 0.4), (ForagingReach, 0.6, 0.35, 0.85), (ReserveMargin, 0.6, 0.35, 0.85)],
    },
    SpeciesRow {
        binomial: "Bertholletia excelsa",
        common: "Brazil nut",
        body: PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 40.0, SOIL_NUTRIENTS),
        pollination: Pollination::Insects,
        travel: SeedTravel::Drop,
        runners: Runners::None,
        season: Season::Growing,
        // An emergent giant: very dense wood, one tall leader, few heavy seeds.
        values: &[(WoodDensity, 0.85, 0.65, 1.0), (Leader, 0.9, 0.7, 1.0), (Branching, 0.3, 0.05, 0.55), (LeafLife, 0.7, 0.5, 0.95), (InternodeLength, 0.6, 0.35, 0.85), (SeedNumber, 0.1, 0.0, 0.35), (ShadeStretch, 0.5, 0.25, 0.75), (WaterCaution, 0.5, 0.25, 0.75), (ForagingReach, 0.5, 0.25, 0.75), (ReserveMargin, 0.7, 0.45, 0.95)],
    },
    SpeciesRow {
        binomial: "Cinchona officinalis",
        common: "quina",
        body: PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 5.0, SOIL_NUTRIENTS),
        pollination: Pollination::Insects,
        travel: SeedTravel::Wind,
        runners: Runners::None,
        season: Season::Growing,
        // A cloud-forest shrub or small tree with many tiny winged seeds.
        values: &[(WoodDensity, 0.5, 0.3, 0.75), (SeedNumber, 0.95, 0.75, 1.0), (LeafSize, 0.5, 0.25, 0.75), (LeafLife, 0.6, 0.35, 0.85), (WaterCaution, 0.6, 0.35, 0.85), (ShadeStretch, 0.6, 0.35, 0.85), (Branching, 0.55, 0.3, 0.8), (ForagingReach, 0.4, 0.15, 0.65), (ReserveMargin, 0.5, 0.25, 0.75)],
    },
    SpeciesRow {
        binomial: "Mauritia flexuosa",
        common: "moriche palm",
        body: PlantBody::new(GrowthForm::SingleCrown, VectorKind::Fibrous, 25.0, SOIL_NUTRIENTS),
        pollination: Pollination::Insects,
        travel: SeedTravel::Water,
        runners: Runners::None,
        season: Season::WetStart,
        // A swamp palm: one unbranched stem, huge fan leaves, bold with water it always has.
        values: &[(Branching, 0.05, 0.0, 0.25), (Leader, 0.95, 0.75, 1.0), (LeafSize, 0.95, 0.75, 1.0), (LeafLife, 0.8, 0.6, 1.0), (WaterCaution, 0.2, 0.0, 0.45), (WoodDensity, 0.6, 0.4, 0.85), (RootShare, 0.5, 0.25, 0.75), (SeedNumber, 0.3, 0.1, 0.55), (ForagingReach, 0.3, 0.05, 0.55), (ReserveMargin, 0.4, 0.15, 0.65)],
    },
    SpeciesRow {
        binomial: "Nephrolepis exaltata",
        common: "Boston fern",
        body: PlantBody::new(GrowthForm::Rosette, VectorKind::Fibrous, 0.9, SOIL_NUTRIENTS),
        pollination: Pollination::Spores,
        travel: SeedTravel::Wind,
        runners: Runners::Stolons,
        season: Season::Growing,
        // A fern of the forest floor: no wood, many fronds, spores and runners, at home in shade.
        values: &[(WoodDensity, 0.05, 0.0, 0.25), (InternodeLength, 0.2, 0.0, 0.45), (LeafSize, 0.4, 0.15, 0.65), (LeafLife, 0.55, 0.3, 0.8), (SeedNumber, 1.0, 0.8, 1.0), (Branching, 0.8, 0.55, 1.0), (Leader, 0.2, 0.0, 0.45), (ShadeStretch, 0.2, 0.0, 0.45), (RootShare, 0.4, 0.15, 0.65), (ForagingReach, 0.8, 0.55, 1.0), (ReserveMargin, 0.4, 0.15, 0.65)],
    },
];

/// A species by its binomial.
pub fn by_binomial(binomial: &str) -> Option<usize> {
    SPECIES.iter().position(|s| s.binomial == binomial)
}

/// The species whose typical values lie closest to these (each listed value counts, scaled by
/// its range, so a value the species holds narrowly weighs more).
pub fn closest(value: impl Fn(Gene) -> f32) -> usize {
    let mut best = (0, f32::MAX);
    for (k, s) in SPECIES.iter().enumerate() {
        let d: f32 = s.values.iter().map(|&(g, t, lo, hi)| ((value(g) - t) / (hi - lo).max(0.1)).powi(2)).sum::<f32>() / s.values.len() as f32;
        if d < best.1 {
            best = (k, d);
        }
    }
    best.0
}

/// Special-lifestyle species saved for future expansion packs (carnivores, parasites, epiphytic
/// orchids/bromeliads, climbing vanilla), plus retired species.
pub const EXPANSION_ONLY: &[&str] = &[
    "Coffea arabica",
    "Aechmea fasciata",
    "Nepenthes bicalcarata",
    "Nepenthes ampullaria",
    "Phalaenopsis amabilis",
    "Cattleya labiata",
    "Vanda coerulea",
    "Oncidium varicosum",
    "Paphiopedilum sanderianum",
    "Vanilla planifolia",
    "Drosera adelae",
    "Drosera burmannii",
    "Vriesea splendens",
    "Neoregelia carolinae",
    "Rafflesia arnoldii",
    "Rhizanthes lowii",
];

/// One playable & editable species in the simulation-owned catalog (decoupled from art-generated `FLORA`).
#[derive(Clone, Debug)]
pub struct CatalogSpecies {
    pub binomial: &'static str,
    pub common: &'static str,
    pub body: PlantBody,
    pub pollination: Pollination,
    pub travel: SeedTravel,
    pub runners: Runners,
    pub season: Season,
    /// Starter index in `SPECIES` if this is one of the 6 hand-tuned starters.
    pub starter: Option<usize>,
    /// Typical gene settings + ranges.
    pub values: Vec<(Gene, f32, f32, f32)>,
}

impl CatalogSpecies {
    pub fn ways_struct(&self) -> PlantWays {
        PlantWays {
            pollination: self.pollination,
            travel: self.travel,
            runners: self.runners,
            season: self.season,
        }
    }
    pub fn typical(&self) -> Dna {
        self.values.iter().fold(Dna::from_str(""), |d, &(g, t, _, _)| d.with(g, t))
    }

    pub fn random_dna(&self, rng: &mut impl rand::Rng) -> Dna {
        let mut d = Dna::random(rng);
        for &(g, t, lo, hi) in &self.values {
            let spread = (hi - lo) * 0.38;
            let v = (t + rng.random_range(-spread..=spread)).clamp(lo, hi);
            d = d.with(g, v);
        }
        d
    }

    pub fn value(&self, g: Gene) -> (f32, f32, f32) {
        self.values.iter().find(|v| v.0 == g).map(|v| (v.1, v.2, v.3)).unwrap_or((0.5, 0.0, 1.0))
    }

    pub fn ways(&self) -> String {
        ways_summary(self.ways_struct())
    }
}

/// Simulation-owned species table (independent of art-generated `FLORA`).
/// Each entry specifies `(binomial, common, PlantBody)` so adding or testing species never requires PNGs.
const CATALOG_BASE: &[(&str, &str, PlantBody)] = &[
    // Trees (Branching + Woody)
    ("Hevea brasiliensis", "rubber tree", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 30.0, SOIL_NUTRIENTS)),
    ("Bertholletia excelsa", "Brazil nut", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 40.0, SOIL_NUTRIENTS)),
    ("Couroupita guianensis", "cannonball tree", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 28.0, SOIL_NUTRIENTS)),
    ("Mangifera indica", "mango", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 24.0, SOIL_NUTRIENTS)),
    ("Spondias mombin", "hog plum", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 22.0, SOIL_NUTRIENTS)),
    ("Macaranga gigantea", "giant mahang", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 24.0, SOIL_NUTRIENTS)),
    ("Cariniana legalis", "jequitiba-rosa", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 38.0, SOIL_NUTRIENTS)),
    ("Lecythis pisonis", "monkey pot", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 30.0, SOIL_NUTRIENTS)),
    ("Hura crepitans", "sandbox tree", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 28.0, SOIL_NUTRIENTS)),
    ("Anacardium occidentale", "cashew", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 12.0, SOIL_NUTRIENTS)),
    ("Annona muricata", "soursop", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 9.0, SOIL_NUTRIENTS)),
    ("Annona squamosa", "sugar apple", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 7.0, SOIL_NUTRIENTS)),
    ("Annona reticulata", "custard apple", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 9.0, SOIL_NUTRIENTS)),
    ("Cananga odorata", "ylang-ylang", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 18.0, SOIL_NUTRIENTS)),
    // Palms (SingleCrown + Fibrous)
    ("Socratea exorrhiza", "walking palm", PlantBody::new(GrowthForm::SingleCrown, VectorKind::Fibrous, 20.0, SOIL_NUTRIENTS)),
    ("Euterpe oleracea", "acai palm", PlantBody::new(GrowthForm::SingleCrown, VectorKind::Fibrous, 22.0, SOIL_NUTRIENTS)),
    // Old dry leaves stay on the trunk (NTBG Tropical Plant Database, Licuala grandis).
    ("Licuala grandis", "ruffled fan palm", PlantBody::new(GrowthForm::SingleCrown, VectorKind::Fibrous, 2.5, SOIL_NUTRIENTS).with_hanging_fronds()),
    ("Roystonea regia", "royal palm", PlantBody::new(GrowthForm::SingleCrown, VectorKind::Fibrous, 28.0, SOIL_NUTRIENTS)),
    ("Mauritia flexuosa", "moriche palm", PlantBody::new(GrowthForm::SingleCrown, VectorKind::Fibrous, 25.0, SOIL_NUTRIENTS)),
    // Woody shrubs (Branching + Woody, lower stature)
    ("Cinchona officinalis", "quina", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 5.0, SOIL_NUTRIENTS)),
    ("Gardenia taitensis", "tiare", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 3.5, SOIL_NUTRIENTS)),
    ("Warszewiczia coccinea", "wild poinsettia", PlantBody::new(GrowthForm::Branching, VectorKind::Woody, 4.5, SOIL_NUTRIENTS)),
    // Forest-floor rosettes & giant arums
    ("Alocasia macrorrhizos", "giant taro", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 2.2, SOIL_NUTRIENTS)),
    ("Alocasia amazonica", "Amazonian elephant ear", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.8, SOIL_NUTRIENTS)),
    ("Alocasia cuprea", "mirror plant", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.6, SOIL_NUTRIENTS)),
    ("Alocasia reginula", "black velvet", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.45, SOIL_NUTRIENTS)),
    ("Alocasia baginda", "dragon scale", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.45, SOIL_NUTRIENTS)),
    ("Alocasia sanderiana", "kris plant", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.75, SOIL_NUTRIENTS)),
    ("Caladium bicolor", "caladium", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.6, SOIL_NUTRIENTS)),
    ("Calathea makoyana", "peacock plant", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.65, SOIL_NUTRIENTS)),
    ("Calathea orbifolia", "round-leaf calathea", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.8, SOIL_NUTRIENTS)),
    ("Calathea zebrina", "zebra plant", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.9, SOIL_NUTRIENTS)),
    ("Goeppertia insignis", "rattlesnake plant", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 0.75, SOIL_NUTRIENTS)),
    ("Amorphophallus titanum", "titan arum", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 3.0, SOIL_NUTRIENTS)),
    ("Amorphophallus gigas", "giant arum", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 2.8, SOIL_NUTRIENTS)),
    // Climbing & creeping aroids (SingleTip + GreenStem)
    ("Monstera deliciosa", "monstera", PlantBody::new(GrowthForm::SingleTip, VectorKind::GreenStem, 10.0, SOIL_NUTRIENTS)),
    ("Philodendron gloriosum", "velvet philodendron", PlantBody::new(GrowthForm::SingleTip, VectorKind::GreenStem, 1.2, SOIL_NUTRIENTS)),
    ("Philodendron verrucosum", "warty philodendron", PlantBody::new(GrowthForm::SingleTip, VectorKind::GreenStem, 6.0, SOIL_NUTRIENTS)),
    ("Anthurium regale", "royal anthurium", PlantBody::new(GrowthForm::Rosette, VectorKind::GreenStem, 1.2, SOIL_NUTRIENTS)),
    // Ferns (Rosette + Fibrous)
    ("Pteris ensiformis", "sword brake fern", PlantBody::new(GrowthForm::Rosette, VectorKind::Fibrous, 0.6, SOIL_NUTRIENTS)),
    ("Nephrolepis exaltata", "Boston fern", PlantBody::new(GrowthForm::Rosette, VectorKind::Fibrous, 0.9, SOIL_NUTRIENTS)),
    ("Asplenium nidus", "bird's nest fern", PlantBody::new(GrowthForm::Rosette, VectorKind::Fibrous, 1.0, SOIL_NUTRIENTS)),
    ("Adiantum tenerum", "maidenhair fern", PlantBody::new(GrowthForm::Rosette, VectorKind::Fibrous, 0.6, SOIL_NUTRIENTS)),
];

/// Look up a simulation `PlantBody` by binomial (returns `None` for unknown/custom binomials).
pub fn body_by_binomial(binomial: &str) -> Option<PlantBody> {
    CATALOG_BASE.iter().find(|(b, _, _)| *b == binomial).map(|(_, _, body)| *body)
}

/// Look up a species' common name by binomial in the simulation catalog.
pub fn common_by_binomial(binomial: &str) -> Option<&'static str> {
    CATALOG_BASE.iter().find(|(b, _, _)| *b == binomial).map(|(_, common, _)| *common)
}

/// Cached reference to all simulation-owned playable species (zero allocation after first call).
pub fn catalog() -> &'static [CatalogSpecies] {
    static CATALOG: OnceLock<Vec<CatalogSpecies>> = OnceLock::new();
    CATALOG.get_or_init(build_standard_catalog)
}

/// Look up a `CatalogSpecies` by its binomial.
pub fn catalog_by_binomial(binomial: &str) -> Option<&'static CatalogSpecies> {
    catalog().iter().find(|c| c.binomial == binomial)
}

/// Look up a `CatalogSpecies`'s index in `catalog()` by its binomial.
pub fn catalog_index_by_binomial(binomial: &str) -> Option<usize> {
    catalog().iter().position(|c| c.binomial == binomial)
}

/// Build an owned copy of all 43 simulation-owned playable species (decoupled from `FLORA`).
pub fn standard_catalog() -> Vec<CatalogSpecies> {
    catalog().to_vec()
}

fn build_standard_catalog() -> Vec<CatalogSpecies> {
    let mut out = Vec::with_capacity(CATALOG_BASE.len());
    for &(binomial, common, body) in CATALOG_BASE {
        if EXPANSION_ONLY.contains(&binomial) {
            continue;
        }
        if let Some(si) = by_binomial(binomial) {
            let s = &SPECIES[si];
            out.push(CatalogSpecies {
                binomial: s.binomial,
                common: s.common,
                body: s.body,
                pollination: s.pollination,
                travel: s.travel,
                runners: s.runners,
                season: s.season,
                starter: Some(si),
                values: s.values.to_vec(),
            });
            continue;
        }
        let (pollination, travel, runners, season, values) = match binomial {
            // Trees
            "Hevea brasiliensis" => (Pollination::Insects, SeedTravel::Pods, Runners::None, Season::Growing, vec![
                (WoodDensity, 0.50, 0.30, 0.72), (Leader, 0.78, 0.55, 0.96), (InternodeLength, 0.62, 0.40, 0.84),
                (LeafSize, 0.55, 0.35, 0.78), (LeafLife, 0.55, 0.35, 0.78), (ReadyDefence, 0.72, 0.50, 0.92),
            ]),
            "Cariniana legalis" => (Pollination::Insects, SeedTravel::Wind, Runners::None, Season::Growing, vec![
                (WoodDensity, 0.80, 0.60, 0.98), (Leader, 0.88, 0.68, 1.0), (Branching, 0.32, 0.12, 0.55),
                (SeedNumber, 0.82, 0.60, 0.98), (LeafLife, 0.72, 0.50, 0.92), (ReserveMargin, 0.68, 0.45, 0.90),
            ]),
            "Couroupita guianensis" | "Lecythis pisonis" => (Pollination::Insects, SeedTravel::Drop, Runners::None, Season::Growing, vec![
                (WoodDensity, 0.74, 0.52, 0.92), (Leader, 0.76, 0.54, 0.95), (SeedNumber, 0.20, 0.05, 0.42),
                (LeafSize, 0.58, 0.36, 0.80), (LeafLife, 0.65, 0.42, 0.86), (ReserveMargin, 0.66, 0.44, 0.88),
            ]),
            "Macaranga gigantea" => (Pollination::Insects, SeedTravel::Animals, Runners::None, Season::Growing, vec![
                (WoodDensity, 0.28, 0.10, 0.50), (InternodeLength, 0.75, 0.52, 0.95), (LeafSize, 0.90, 0.70, 1.0),
                (LeafPower, 0.75, 0.52, 0.94), (LeafLife, 0.35, 0.15, 0.58), (ShadeStretch, 0.72, 0.48, 0.92),
            ]),
            "Spondias mombin" | "Anacardium occidentale" | "Annona muricata" | "Annona squamosa" | "Annona reticulata" | "Cananga odorata" => (
                Pollination::Insects, SeedTravel::Animals, Runners::None, Season::AfterDry, vec![
                    (WoodDensity, 0.56, 0.35, 0.78), (Leader, 0.58, 0.35, 0.80), (Branching, 0.58, 0.35, 0.82),
                    (LeafSize, 0.56, 0.34, 0.78), (LeafLife, 0.68, 0.45, 0.88), (RootShare, 0.55, 0.32, 0.78),
                    (SeedNumber, 0.35, 0.15, 0.58),
                ],
            ),
            // Palms
            "Socratea exorrhiza" | "Euterpe oleracea" | "Roystonea regia" => (
                Pollination::Insects, SeedTravel::Water, Runners::None, Season::WetStart, vec![
                    (Branching, 0.06, 0.0, 0.22), (Leader, 0.94, 0.76, 1.0), (LeafSize, 0.88, 0.68, 1.0),
                    (LeafLife, 0.78, 0.56, 0.96), (WoodDensity, 0.62, 0.40, 0.84), (WaterCaution, 0.28, 0.10, 0.52),
                ],
            ),
            "Licuala grandis" => (
                Pollination::Insects, SeedTravel::Animals, Runners::None, Season::Growing, vec![
                    (Branching, 0.10, 0.0, 0.28), (Leader, 0.72, 0.50, 0.92), (LeafSize, 0.82, 0.60, 0.98),
                    (LeafLife, 0.80, 0.58, 0.96), (ShadeStretch, 0.25, 0.08, 0.48), (WoodDensity, 0.48, 0.28, 0.70),
                ],
            ),
            // Shrubs
            "Gardenia taitensis" | "Warszewiczia coccinea" => (
                Pollination::Insects, SeedTravel::Animals, Runners::None, Season::Growing, vec![
                    (WoodDensity, 0.48, 0.26, 0.70), (Branching, 0.70, 0.48, 0.90), (Leader, 0.42, 0.20, 0.65),
                    (LeafSize, 0.52, 0.30, 0.74), (LeafLife, 0.66, 0.42, 0.88), (FloweringEagerness, 0.72, 0.48, 0.92),
                ],
            ),
            // Ferns
            "Pteris ensiformis" | "Asplenium nidus" | "Adiantum tenerum" => (
                Pollination::Spores, SeedTravel::Wind, Runners::Rhizomes, Season::Growing, vec![
                    (WoodDensity, 0.06, 0.0, 0.24), (InternodeLength, 0.22, 0.05, 0.44), (LeafSize, 0.46, 0.22, 0.70),
                    (LeafLife, 0.58, 0.35, 0.80), (SeedNumber, 0.96, 0.78, 1.0), (Branching, 0.76, 0.52, 0.96),
                    (Leader, 0.22, 0.05, 0.45), (ShadeStretch, 0.24, 0.06, 0.48),
                ],
            ),
            // Tuberous giant arums
            "Amorphophallus titanum" | "Amorphophallus gigas" => (
                Pollination::Insects, SeedTravel::Animals, Runners::Corms, Season::WetStart, vec![
                    (WoodDensity, 0.14, 0.02, 0.34), (LeafSize, 0.92, 0.72, 1.0), (ReserveMargin, 0.86, 0.66, 1.0),
                    (RootShare, 0.72, 0.50, 0.92), (Branching, 0.20, 0.05, 0.42), (FloweringEagerness, 0.28, 0.10, 0.52),
                ],
            ),
            // Monstera & Philodendrons (broad shade-loving aroids)
            "Monstera deliciosa" | "Philodendron gloriosum" | "Philodendron verrucosum" | "Anthurium regale" => (
                Pollination::Insects, SeedTravel::Animals, Runners::Stolons, Season::Growing, vec![
                    (WoodDensity, 0.20, 0.05, 0.40), (LeafSize, 0.84, 0.62, 1.0), (LeafLife, 0.76, 0.54, 0.95),
                    (ShadeStretch, 0.46, 0.24, 0.70), (Branching, 0.52, 0.30, 0.76), (ForagingReach, 0.70, 0.46, 0.92),
                ],
            ),
            // Alocasia, Caladium, Calathea, Goeppertia (rhizomatous forest-floor herbs)
            _ => (
                Pollination::Insects, SeedTravel::Ants, Runners::Rhizomes, Season::Growing, vec![
                    (WoodDensity, 0.12, 0.02, 0.30), (InternodeLength, 0.28, 0.10, 0.50), (LeafSize, 0.74, 0.50, 0.94),
                    (LeafLife, 0.62, 0.40, 0.84), (ShadeStretch, 0.28, 0.10, 0.52), (Branching, 0.64, 0.40, 0.86),
                    (RootShare, 0.54, 0.32, 0.78), (ReserveMargin, 0.60, 0.38, 0.82),
                ],
            ),
        };
        out.push(CatalogSpecies {
            binomial,
            common,
            body,
            pollination,
            travel,
            runners,
            season,
            starter: None,
            values,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn each_species_has_sane_ranges_and_body_without_requiring_art() {
        for s in SPECIES {
            assert!(s.body.max_height_m > 0.2, "{} height", s.binomial);
            for &(g, t, lo, hi) in s.values {
                assert!((0.0..=1.0).contains(&lo) && lo <= t && t <= hi && hi <= 1.0, "{} {g:?}", s.binomial);
            }
            assert!(!s.ways().is_empty());
        }
        // One species for each way of seed travel in the first set, and one with runners.
        for way in [SeedTravel::Pods, SeedTravel::Animals, SeedTravel::Drop, SeedTravel::Wind, SeedTravel::Water] {
            assert!(SPECIES.iter().any(|s| s.travel == way), "{way:?}");
        }
        assert!(SPECIES.iter().any(|s| s.runners != Runners::None));
    }

    #[test]
    fn a_species_typical_dna_is_closest_to_itself_and_random_seeds_meet_several() {
        for (k, s) in SPECIES.iter().enumerate() {
            let d = s.typical();
            assert_eq!(closest(|g| d.value(g)), k, "{}", s.binomial);
        }
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(4);
        let mut seen = vec![0; SPECIES.len()];
        for _ in 0..600 {
            let d = Dna::random(&mut rng);
            seen[closest(|g| d.value(g))] += 1;
        }
        assert!(seen.iter().filter(|&&n| n > 0).count() >= 4, "{seen:?}");
    }

    #[test]
    fn random_dna_for_a_species_stays_in_its_ranges_and_resolves_to_it() {
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(99);
        for (k, s) in SPECIES.iter().enumerate() {
            for _ in 0..20 {
                let d = s.random_dna(&mut rng);
                assert_eq!(closest(|g| d.value(g)), k, "{}", s.binomial);
                for &(g, _, lo, hi) in s.values {
                    let v = d.value(g);
                    assert!(v >= lo - 0.02 && v <= hi + 0.02, "{} {g:?}: {v} not in {lo}..{hi}", s.binomial);
                }
            }
        }
    }

    #[test]
    fn standard_catalog_covers_all_non_expansion_flora() {
        let cat = standard_catalog();
        assert!(cat.len() >= 40, "expected >=40 standard species, got {}", cat.len());
        for s in &cat {
            assert!(!EXPANSION_ONLY.contains(&s.binomial), "{} should be expansion-only", s.binomial);
            assert!(!s.ways().is_empty());
        }
        for starter in SPECIES {
            assert!(cat.iter().any(|c| c.binomial == starter.binomial), "missing starter {}", starter.binomial);
        }
    }
}
