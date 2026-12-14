//! The species table (DNA_DESIGN.md sections 3 and 5): real species, keyed by their binomial,
//! each with its fixed ways of living (how it is pollinated, how its seeds travel, whether it
//! makes runners, its growth form and flowering season) and, for each value, a typical setting
//! and a range. Ways of living never mutate; values vary inside the range. Each way of living
//! is one row of data (`Pollination::row`, `SeedTravel::row`, `Runners::row`), so adding a way
//! means adding a row.

use super::dna::Dna;
use super::genes::Gene;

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

/// Growth form.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Habit {
    #[default]
    Tree,
    Shrub,
    Herb,
    Palm,
    Climber,
    Epiphyte,
    /// Spores instead of flowers.
    Fern,
}

/// How a growth form lives: the numbers that make a herb play like a herb and a palm like a
/// palm. Every species takes its form's row, so a species added later (to the catalog or in
/// Plant Studio) is balanced by its form with nothing else to tune.
pub struct HabitRow {
    /// Plain name ("herb").
    pub name: &'static str,
    /// Natural height, m, when the species gives none: near it, the plant stops climbing and
    /// puts its sugar into foliage, its underground store, flowers and runners instead.
    pub height: f32,
    /// Mature enough to reproduce: this many living nodes, or this much leaf area (m2).
    pub mature_nodes: usize,
    pub mature_leaf_area: f32,
    /// The youngest it reproduces, as a share of a tree's age.
    pub age_scale: f32,
    /// Light at which a leaf earns half its best, mol/m2/day (lower: at home in shade).
    pub light_half: f32,
    /// Upkeep of a leaf, as a share of a tree leaf's.
    pub leaf_upkeep: f32,
    /// How fast a leaf that loses sugar fails, as a share of a tree leaf's (lower: holds shaded leaves).
    pub shade_hold: f32,
    /// Storm and weight strain on its stems, as a share of a woody tree's (lower: bends, not snaps).
    pub stem_flex: f32,
    /// How hard snails and slugs hit it, as a share of a tree's (low plants regrow from the base).
    pub graze: f32,
    /// How readily side buds wake, as a share of a tree's: 0 for a plant that grows from one bud
    /// (a palm, a herb, a fern), which makes no side shoots.
    pub side_shoots: f32,
    /// Most green leaves it carries at once (a crown or a clump): past it, the oldest yellows and
    /// falls as a new one unfolds. usize::MAX: no limit (a branching tree or shrub).
    pub crown: usize,
    /// Stem length per node, as a share of a tree's (a herb or fern stays a low clump).
    pub internode: f32,
    /// Size of each leaf, as a share of the DNA's (few big leaves instead of many small ones).
    pub leaf_scale: f32,
}

impl Habit {
    pub const ALL: [Habit; 7] = [Habit::Tree, Habit::Shrub, Habit::Herb, Habit::Palm, Habit::Climber, Habit::Epiphyte, Habit::Fern];

    pub fn row(self) -> &'static HabitRow {
        match self {
            Habit::Tree => &HabitRow { name: "tree", height: 26.0, mature_nodes: 300, mature_leaf_area: f32::INFINITY, age_scale: 1.0, light_half: 14.0, leaf_upkeep: 1.0, shade_hold: 1.0, stem_flex: 1.0, graze: 1.0, side_shoots: 1.0, crown: usize::MAX, internode: 1.0, leaf_scale: 1.0 },
            Habit::Palm => &HabitRow { name: "palm", height: 20.0, mature_nodes: 60, mature_leaf_area: 2.5, age_scale: 0.9, light_half: 12.0, leaf_upkeep: 0.95, shade_hold: 0.85, stem_flex: 0.45, graze: 0.8, side_shoots: 0.0, crown: 14, internode: 0.45, leaf_scale: 4.0 },
            Habit::Shrub => &HabitRow { name: "shrub", height: 6.0, mature_nodes: 120, mature_leaf_area: 1.2, age_scale: 0.75, light_half: 11.0, leaf_upkeep: 0.9, shade_hold: 0.8, stem_flex: 0.85, graze: 0.9, side_shoots: 1.0, crown: usize::MAX, internode: 0.85, leaf_scale: 1.0 },
            Habit::Herb => &HabitRow { name: "herb", height: 2.0, mature_nodes: 30, mature_leaf_area: 0.3, age_scale: 0.5, light_half: 7.0, leaf_upkeep: 0.75, shade_hold: 0.5, stem_flex: 0.35, graze: 0.6, side_shoots: 0.0, crown: 9, internode: 0.3, leaf_scale: 3.0 },
            Habit::Fern => &HabitRow { name: "fern", height: 1.5, mature_nodes: 30, mature_leaf_area: 0.25, age_scale: 0.55, light_half: 6.0, leaf_upkeep: 0.7, shade_hold: 0.45, stem_flex: 0.3, graze: 0.55, side_shoots: 0.0, crown: 16, internode: 0.12, leaf_scale: 1.8 },
            Habit::Climber => &HabitRow { name: "climber", height: 18.0, mature_nodes: 150, mature_leaf_area: 1.0, age_scale: 0.8, light_half: 11.0, leaf_upkeep: 0.9, shade_hold: 0.8, stem_flex: 0.6, graze: 0.9, side_shoots: 0.7, crown: usize::MAX, internode: 1.3, leaf_scale: 1.0 },
            Habit::Epiphyte => &HabitRow { name: "epiphyte", height: 1.5, mature_nodes: 20, mature_leaf_area: 0.15, age_scale: 0.6, light_half: 7.0, leaf_upkeep: 0.75, shade_hold: 0.55, stem_flex: 0.4, graze: 0.6, side_shoots: 0.0, crown: 12, internode: 0.15, leaf_scale: 1.5 },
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
    pub habit: Habit,
    pub pollination: Pollination,
    pub travel: SeedTravel,
    pub runners: Runners,
    pub season: Season,
    /// (value, typical setting, low, high). Values not listed take the full range around 0.5.
    pub values: &'static [(Gene, f32, f32, f32)],
}

impl SpeciesRow {
    /// This row as a full species profile.
    pub fn profile(&self) -> Profile {
        Profile { binomial: self.binomial.to_string(), common: self.common.to_string(), habit: self.habit, pollination: self.pollination, travel: self.travel, runners: self.runners, season: self.season, values: self.values.to_vec(), max_height: natural_height(self.binomial) }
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
        ways_words(self.pollination, self.travel, self.runners)
    }
}

/// The plant words for a set of ways of living.
pub fn ways_words(pollination: Pollination, travel: SeedTravel, runners: Runners) -> String {
    let pol = match pollination {
        Pollination::Insects => "pollinated by insects",
        Pollination::Wind => "pollinated by the wind",
        Pollination::Selfing => "its own pollen",
        Pollination::Spores => "spores, no flowers",
    };
    let run = runners.row().map(|r| format!(", spreads by {}s", r.words.trim_start_matches("a ").trim_start_matches("an "))).unwrap_or_default();
    format!("{pol}; seeds {}{run}", travel.row().words)
}

/// One species, whichever list it comes from (a starter, the full catalog, or a Plant Studio
/// design): who it is, its fixed ways of living, its growth form, its natural height and its
/// value ranges. A plant carries its own profile (saved with it), and so does every seed and
/// offspring of your line, so any species plays as itself.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Profile {
    pub binomial: String,
    pub common: String,
    pub habit: Habit,
    pub pollination: Pollination,
    pub travel: SeedTravel,
    pub runners: Runners,
    pub season: Season,
    /// (value, typical setting, low, high). Values not listed take the full range around 0.5.
    pub values: Vec<(Gene, f32, f32, f32)>,
    /// Natural height, m (0: its growth form's).
    pub max_height: f32,
}

impl Profile {
    /// A value's typical setting and range in this species.
    pub fn value(&self, g: Gene) -> (f32, f32, f32) {
        self.values.iter().find(|v| v.0 == g).map(|v| (v.1, v.2, v.3)).unwrap_or((0.5, 0.0, 1.0))
    }

    /// The species' typical DNA.
    pub fn typical(&self) -> Dna {
        self.values.iter().fold(Dna::from_str(""), |d, v| d.with(v.0, v.1))
    }

    /// A random individual of this species inside its ranges.
    pub fn random_dna(&self, rng: &mut impl rand::Rng) -> Dna {
        let mut d = Dna::random(rng);
        for &(g, t, lo, hi) in &self.values {
            let spread = (hi - lo) * 0.38;
            let v = (t + rng.random_range(-spread..=spread)).clamp(lo, hi);
            d = d.with(g, v);
        }
        d
    }

    pub fn ways(&self) -> String {
        ways_words(self.pollination, self.travel, self.runners)
    }

    /// Its growth form's numbers.
    pub fn habit_row(&self) -> &'static HabitRow {
        self.habit.row()
    }

    /// Natural height, m: its own, else its growth form's.
    pub fn max_height(&self) -> f32 {
        if self.max_height > 0.05 { self.max_height } else { self.habit.row().height }
    }

    /// "Alocasia baginda, dragon scale".
    pub fn title(&self) -> String {
        if self.common.is_empty() { self.binomial.clone() } else { format!("{}, {}", self.binomial, self.common) }
    }

    /// Two lines for a tooltip: the name, then its form and ways of living.
    pub fn tip(&self) -> String {
        format!("{}\nA {} ({} m at most); {}.", self.title(), self.habit.row().name, metres(self.max_height()), self.ways())
    }
}

/// The 6 starters as profiles (index = `SPECIES` index), made once.
pub fn starter_profiles() -> &'static [Profile] {
    static P: std::sync::OnceLock<Vec<Profile>> = std::sync::OnceLock::new();
    P.get_or_init(|| SPECIES.iter().map(|s| s.profile()).collect())
}

/// The full standard catalog, made once.
pub fn catalog() -> &'static [CatalogSpecies] {
    static C: std::sync::OnceLock<Vec<CatalogSpecies>> = std::sync::OnceLock::new();
    C.get_or_init(standard_catalog)
}

/// Every catalog species as a profile (same order as `catalog()`), made once.
pub fn catalog_profiles() -> &'static [Profile] {
    static P: std::sync::OnceLock<Vec<Profile>> = std::sync::OnceLock::new();
    P.get_or_init(|| catalog().iter().map(|c| c.profile()).collect())
}

/// A catalog species' profile by its binomial.
pub fn profile_by_binomial(binomial: &str) -> Option<&'static Profile> {
    catalog_profiles().iter().find(|p| p.binomial == binomial)
}

use Gene::*;

/// The first species (Franz, 2026-12-11), one for each way of seed travel and one with runners.
pub const SPECIES: &[SpeciesRow] = &[
    SpeciesRow {
        binomial: "Hura crepitans",
        common: "sandbox tree",
        habit: Habit::Tree,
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
        habit: Habit::Tree,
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
        habit: Habit::Tree,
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
        habit: Habit::Shrub,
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
        habit: Habit::Palm,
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
        habit: Habit::Fern,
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

/// One playable & editable standard-lifestyle species in the full catalog (all 43 standard `FLORA`
/// species that fit the 6 seed-dispersal + runner mechanics).
#[derive(Clone, Debug)]
pub struct CatalogSpecies {
    pub binomial: &'static str,
    pub common: &'static str,
    pub habit: Habit,
    pub pollination: Pollination,
    pub travel: SeedTravel,
    pub runners: Runners,
    pub season: Season,
    /// Starter index in `SPECIES` if this is one of the 6 hand-tuned starters.
    pub starter: Option<usize>,
    /// Typical gene settings + ranges.
    pub values: Vec<(Gene, f32, f32, f32)>,
    /// Natural height, m (0: its growth form's).
    pub max_height: f32,
}

impl CatalogSpecies {
    pub fn profile(&self) -> Profile {
        Profile { binomial: self.binomial.to_string(), common: self.common.to_string(), habit: self.habit, pollination: self.pollination, travel: self.travel, runners: self.runners, season: self.season, values: self.values.clone(), max_height: self.max_height }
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

    pub fn ways(&self) -> String {
        ways_words(self.pollination, self.travel, self.runners)
    }
}

/// Natural heights where a species stands well off its growth form's (m); the rest take the form's.
fn natural_height(binomial: &str) -> f32 {
    match binomial {
        "Bertholletia excelsa" | "Cariniana legalis" => 45.0,
        "Hura crepitans" | "Hevea brasiliensis" => 35.0,
        "Mauritia flexuosa" | "Roystonea regia" => 28.0,
        "Socratea exorrhiza" | "Euterpe oleracea" => 22.0,
        "Licuala grandis" => 5.0,
        "Annona squamosa" | "Annona reticulata" => 8.0,
        "Cinchona officinalis" => 10.0,
        "Alocasia macrorrhizos" | "Amorphophallus titanum" | "Amorphophallus gigas" => 4.0,
        "Monstera deliciosa" => 3.0,
        "Alocasia reginula" | "Alocasia cuprea" | "Calathea makoyana" | "Calathea zebrina" | "Goeppertia insignis" | "Caladium bicolor" | "Adiantum tenerum" | "Pteris ensiformis" => 0.8,
        "Nephrolepis exaltata" | "Asplenium nidus" => 1.2,
        _ => 0.0,
    }
}

/// A height in metres for the screen: one decimal under 10 m (0.8), none above (26).
pub fn metres(m: f32) -> String {
    if m < 10.0 { format!("{m:.1}") } else { format!("{m:.0}") }
}

/// Build the full list of all 43 standard-lifestyle `FLORA` species (trees, palms, shrubs, herbs,
/// and ferns) that fit Phloem's existing 6 seed-dispersal and runner rules.
pub fn standard_catalog() -> Vec<CatalogSpecies> {
    use super::flora::{FloraForm, FLORA};
    let mut out = Vec::new();
    for f in FLORA {
        if EXPANSION_ONLY.contains(&f.binomial) {
            continue;
        }
        if let Some(si) = by_binomial(f.binomial) {
            let s = &SPECIES[si];
            out.push(CatalogSpecies {
                binomial: s.binomial,
                common: s.common,
                habit: s.habit,
                pollination: s.pollination,
                travel: s.travel,
                runners: s.runners,
                season: s.season,
                starter: Some(si),
                values: s.values.to_vec(),
                max_height: natural_height(s.binomial),
            });
            continue;
        }
        let is_fern = matches!(f.binomial, "Pteris ensiformis" | "Asplenium nidus" | "Adiantum tenerum");
        let habit = if is_fern {
            Habit::Fern
        } else {
            match f.form {
                FloraForm::Tree => Habit::Tree,
                FloraForm::Palm => Habit::Palm,
                FloraForm::Shrub => Habit::Shrub,
                FloraForm::Herb | FloraForm::Understory => Habit::Herb,
            }
        };
        let (pollination, travel, runners, season, values) = match f.binomial {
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
            binomial: f.binomial,
            common: f.common,
            habit,
            pollination,
            travel,
            runners,
            season,
            starter: None,
            values,
            max_height: natural_height(f.binomial),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn each_species_is_a_real_drawn_species_with_sane_ranges() {
        for s in SPECIES {
            assert!(crate::sim::flora::FLORA.iter().any(|f| f.binomial == s.binomial), "{} has no card", s.binomial);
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
