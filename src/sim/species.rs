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
        let pol = match self.pollination {
            Pollination::Insects => "pollinated by insects",
            Pollination::Wind => "pollinated by the wind",
            Pollination::Selfing => "its own pollen",
            Pollination::Spores => "spores, no flowers",
        };
        let run = self.runners.row().map(|r| format!(", spreads by {}s", r.words.trim_start_matches("a ").trim_start_matches("an "))).unwrap_or_default();
        format!("{pol}; seeds {}{run}", self.travel.row().words)
    }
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
}
