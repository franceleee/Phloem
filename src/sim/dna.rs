//! DNA strings: the growth rules of a plant (the L-system parameters and its strategy).
//!
//! A DNA string is written in the four letters A, C, G, T. Every 3 letters form one codon
//! (a value 0..63); each gene reads one codon and maps it onto a trait range. The same string
//! always gives the same plant species; random mutations change the letters.
//!
//! Strings may be shorter than today's genes (saved before a gene was added): a missing gene
//! reads as the middle of its range, so old plants keep their traits and new genes stay neutral.

pub use super::genes::Gene;
use rand::Rng;

pub const GENES: usize = super::genes::SLOTS;
pub const DNA_LEN: usize = GENES * 3;
/// The genes random DNA drew from the random stream before more were added. Later genes are
/// spun from those letters instead, so a world seed still offers the same seeds as before.
const DRAWN_GENES: usize = 14;
const LETTERS: [char; 4] = ['A', 'C', 'G', 'T'];
/// The codon a missing gene reads as: 32 of 0..63, the middle of every trait range.
const NEUTRAL_CODON: &str = "GAA";

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Dna {
    pub code: String,
}

/// Decoded traits. Each is a real, physical rule of growth.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Traits {
    /// Length of a new internode in metres.
    pub internode_len: f32,
    /// Final area of one leaf in m2.
    pub leaf_area: f32,
    /// Divergence angle between successive leaves (phyllotaxis), radians. 137.5 deg is the golden angle.
    pub phyllotaxis: f32,
    /// Angle of a new branch from its parent axis, radians.
    pub branch_angle: f32,
    /// Chance per day that a dormant axillary bud wakes, given enough light and sugar.
    pub branching: f32,
    /// Apical dominance: how strongly the leading tip suppresses the buds below it (0..1).
    pub apical_dominance: f32,
    /// Shade avoidance: how much internodes stretch in shade (0..1).
    pub shade_avoidance: f32,
    /// Share of new carbon sent to roots (root/shoot strategy).
    pub root_share: f32,
    /// Photosynthetic capacity per leaf area at full light, relative.
    pub leaf_capacity: f32,
    /// Leaf lifespan in days.
    pub leaf_life: f32,
    /// How quickly the stomata close under water stress (0 = risky, 1 = cautious).
    pub water_caution: f32,
    /// Wood density: stronger stems, slower and costlier growth (0..1).
    pub wood_density: f32,
    /// Hue of the foliage (cosmetic, species identity), 0..1.
    pub hue: f32,
    /// Seed output when mature (rivals: how fast they spread).
    pub fecundity: f32,
    /// Foraging reach 0..1: how far and fast the roots push out, and how far ahead of its stores
    /// the plant spends to do it. 0.5 is the behaviour from before the value existed.
    #[serde(default = "half")]
    pub foraging_reach: f32,
    /// Reserve margin 0..1: how much the plant keeps back beyond what the coming rest needs.
    /// 0.5 is the behaviour from before the value existed.
    #[serde(default = "half")]
    pub reserve_margin: f32,
    /// Flowering eagerness 0..1: how young and how lavishly it flowers (0.5 as before).
    #[serde(default = "half")]
    pub flowering_eagerness: f32,
    /// Fungus terms 0..1: how much sugar it offers its fungus for the same setting (0.5 as before).
    #[serde(default = "half")]
    pub fungus_terms: f32,
    /// Toxin strength 0..1: how strong and costly its root toxins are (0.5 as before).
    #[serde(default = "half")]
    pub toxin_strength: f32,
    /// Hardening speed 0..1: how fast it toughens to the cold, and how much hardened tissue slows
    /// its growth (the middle as before).
    #[serde(default = "half")]
    pub hardening_speed: f32,
    /// Ready defence 0..1: how much of its defence is kept up all the time, rather than raised
    /// only after an attack (the middle and above as before; above it, some always-on defence).
    #[serde(default = "half")]
    pub ready_defence: f32,
}

fn half() -> f32 {
    super::genes::MIDDLE
}

impl Traits {
    /// Traits from a value for each gene (0..1): the DNA's own, or what it comes out as today.
    pub fn from_values(v: impl Fn(Gene) -> f32) -> Traits {
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        Traits {
            internode_len: lerp(0.03, 0.10, v(Gene::InternodeLength)),
            leaf_area: lerp(0.004, 0.02, v(Gene::LeafSize)),
            phyllotaxis: lerp(90.0, 180.0, v(Gene::LeafArrangement)).to_radians(),
            branch_angle: lerp(25.0, 65.0, v(Gene::BranchAngle)).to_radians(),
            branching: lerp(0.01, 0.08, v(Gene::Branching)),
            apical_dominance: lerp(0.2, 0.95, v(Gene::Leader)),
            shade_avoidance: lerp(0.0, 1.0, v(Gene::ShadeStretch)),
            root_share: lerp(0.2, 0.55, v(Gene::RootShare)),
            leaf_capacity: lerp(0.7, 1.3, v(Gene::LeafPower)),
            leaf_life: lerp(90.0, 400.0, v(Gene::LeafLife)),
            water_caution: lerp(0.1, 0.9, v(Gene::WaterCaution)),
            wood_density: lerp(0.2, 0.9, v(Gene::WoodDensity)),
            hue: v(Gene::Hue),
            fecundity: lerp(0.2, 1.0, v(Gene::SeedNumber)),
            foraging_reach: v(Gene::ForagingReach),
            reserve_margin: v(Gene::ReserveMargin),
            flowering_eagerness: v(Gene::FloweringEagerness),
            fungus_terms: v(Gene::FungusTerms),
            toxin_strength: v(Gene::ToxinStrength),
            hardening_speed: v(Gene::HardeningSpeed),
            ready_defence: v(Gene::ReadyDefence),
        }
    }
}

/// A well-mixed number (splitmix64).
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

impl Dna {
    pub fn random(rng: &mut impl Rng) -> Self {
        let mut code: String = (0..DRAWN_GENES * 3).map(|_| LETTERS[rng.random_range(0..4)]).collect();
        let mut h = code.bytes().fold(0x5EED_u64, |h, b| mix(h ^ b as u64));
        while code.len() < DNA_LEN {
            h = mix(h);
            code.push(LETTERS[(h % 4) as usize]);
        }
        Self { code }
    }

    /// Parse a DNA string. Letters other than A, C, G, T are skipped; a short string is padded
    /// with neutral genes (a broken last codon is completed with A first).
    pub fn from_str(s: &str) -> Self {
        let mut code: String = s
            .chars()
            .map(|c| c.to_ascii_uppercase())
            .filter(|c| LETTERS.contains(c))
            .collect();
        while code.len() < DNA_LEN && code.len() % 3 != 0 {
            code.push('A');
        }
        while code.len() < DNA_LEN {
            code.push_str(NEUTRAL_CODON);
        }
        code.truncate(DNA_LEN);
        Self { code }
    }

    /// A copy with a value set to about `value` (0..1).
    pub fn with(&self, g: Gene, value: f32) -> Self {
        self.with_gene(g.slot(), value)
    }

    /// The DNA's own value of a gene, 0..1 (a gene the string is too short for reads as the
    /// middle of its range).
    pub fn value(&self, g: Gene) -> f32 {
        self.gene(g.slot())
    }

    /// A copy with gene slot `i` set to about `value` (0..1). Prefer `with`.
    pub fn with_gene(&self, i: usize, value: f32) -> Self {
        let mut d = Dna::from_str(&self.code);
        let v = (value.clamp(0.0, 1.0) * 63.0).round() as usize;
        let codon: String = [v / 16, (v / 4) % 4, v % 4].iter().map(|&k| LETTERS[k]).collect();
        d.code.replace_range(i * 3..i * 3 + 3, &codon);
        d
    }

    /// A copy with each letter mutated at the given rate.
    pub fn mutated(&self, rate: f32, rng: &mut impl Rng) -> Self {
        let code = self
            .code
            .chars()
            .map(|c| if rng.random::<f32>() < rate { LETTERS[rng.random_range(0..4)] } else { c })
            .collect();
        Self { code }
    }

    /// Gene value in 0..=1. A gene the string is too short to hold reads as neutral (about 0.5).
    pub fn gene(&self, i: usize) -> f32 {
        let b = self.code.as_bytes();
        if b.len() < i * 3 + 3 {
            return 32.0 / 63.0;
        }
        let mut v = 0u32;
        for k in 0..3 {
            let l = b[i * 3 + k];
            let d = match l {
                b'A' => 0,
                b'C' => 1,
                b'G' => 2,
                _ => 3,
            };
            v = v * 4 + d;
        }
        v as f32 / 63.0
    }

    /// The traits the DNA itself gives (no acclimation).
    pub fn traits(&self) -> Traits {
        Traits::from_values(|g| self.value(g))
    }
}

/// One readable tendency of a seed, for the seed-choice screen: a value 0..1 between two words.
#[derive(Clone, Debug)]
pub struct Tendency {
    pub name: &'static str,
    pub low: &'static str,
    pub high: &'static str,
    pub value: f32,
}

impl Dna {
    /// The seed's tendencies in plain words. They describe how it grows, never what kind of
    /// plant it is: what it becomes is left to its DNA and the player's choices.
    pub fn tendencies(&self) -> Vec<Tendency> {
        let g = |x: Gene| self.value(x);
        let t = |name, low, high, value: f32| Tendency { name, low, high, value: value.clamp(0.0, 1.0) };
        vec![
            t("Growth", "compact", "leggy", g(Gene::InternodeLength)),
            t("Leaves", "small", "large", g(Gene::LeafSize)),
            t("Branching", "one leader", "bushy", (g(Gene::Branching) + 1.0 - g(Gene::Leader)) * 0.5),
            t("Roots", "shoots first", "roots first", g(Gene::RootShare)),
            t("Thirst", "bold", "cautious", g(Gene::WaterCaution)),
            t("Wood", "soft, quick", "dense, strong", g(Gene::WoodDensity)),
            t("Leaf life", "short", "long", g(Gene::LeafLife)),
            t("In shade", "stays put", "stretches", g(Gene::ShadeStretch)),
            t("Leaf power", "modest", "strong", g(Gene::LeafPower)),
            t("Reach", "stays close", "ranges far", g(Gene::ForagingReach)),
            t("Stores", "spends", "keeps back", g(Gene::ReserveMargin)),
            t("Flowering", "late", "early", g(Gene::FloweringEagerness)),
            t("Fungus", "thrifty", "generous", g(Gene::FungusTerms)),
            t("Toxins", "mild", "strong", g(Gene::ToxinStrength)),
            t("Hardening", "slow", "quick", g(Gene::HardeningSpeed)),
            t("Defence", "when bitten", "kept up", g(Gene::ReadyDefence)),
        ]
    }

    /// Two or three words for the seed's strongest tendencies, e.g. "Bushy, cautious".
    pub fn summary(&self) -> String {
        let mut ts = self.tendencies();
        ts.sort_by(|a, b| (b.value - 0.5).abs().partial_cmp(&(a.value - 0.5).abs()).unwrap_or(std::cmp::Ordering::Equal));
        let words: Vec<String> = ts
            .iter()
            .take(2)
            .map(|t| {
                let high = t.value >= 0.5;
                match (t.name, high) {
                    ("Growth", _) | ("Branching", _) | ("Thirst", _) => (if high { t.high } else { t.low }).to_string(),
                    ("Leaves", _) => format!("{} leaves", if high { "large" } else { "small" }),
                    ("Roots", _) => (if high { "roots first" } else { "shoots first" }).to_string(),
                    ("Wood", _) => (if high { "dense wood" } else { "soft wood" }).to_string(),
                    ("Leaf life", _) => (if high { "long-lived leaves" } else { "short-lived leaves" }).to_string(),
                    ("In shade", _) => (if high { "stretches in shade" } else { "stays put in shade" }).to_string(),
                    ("Reach", _) => (if high { "roots range far" } else { "roots stay close" }).to_string(),
                    ("Stores", _) => (if high { "keeps stores back" } else { "spends its stores" }).to_string(),
                    ("Flowering", _) => (if high { "flowers early" } else { "flowers late" }).to_string(),
                    ("Fungus", _) => (if high { "generous to its fungus" } else { "thrifty with its fungus" }).to_string(),
                    ("Toxins", _) => (if high { "strong toxins" } else { "mild toxins" }).to_string(),
                    ("Hardening", _) => (if high { "hardens quickly" } else { "hardens slowly" }).to_string(),
                    ("Defence", _) => (if high { "defence kept up" } else { "defends when bitten" }).to_string(),
                    _ => (if high { "strong leaves" } else { "modest leaves" }).to_string(),
                }
            })
            .collect();
        let s = words.join(", ");
        let mut c = s.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => s,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_string_same_traits() {
        let a = Dna::from_str("ACGTACGTACGT");
        let b = Dna::from_str("acgtacgtacgt");
        assert_eq!(a, b);
        assert_eq!(a.traits().internode_len, b.traits().internode_len);
    }

    #[test]
    fn short_dna_strings_read_as_neutral() {
        // A string saved before more genes existed: missing genes are neutral, present ones kept.
        let old: Dna = serde_json::from_str(r#"{"code":"TTTACG"}"#).expect("parses");
        assert_eq!(old.gene(0), 1.0);
        assert!((old.gene(5) - 0.5).abs() < 0.02);
        let t = old.traits();
        assert!(t.leaf_life.is_finite() && t.leaf_life > 200.0 && t.leaf_life < 300.0);
        let parsed = Dna::from_str("TTTA");
        assert_eq!(parsed.code.len(), DNA_LEN);
        assert_eq!(parsed.gene(0), 1.0);
        assert!((parsed.gene(9) - 0.5).abs() < 0.02);
        let set = Dna::from_str("").with_gene(9, 1.0);
        assert_eq!(set.gene(9), 1.0);
        assert_eq!(set.code.len(), DNA_LEN);
    }

    #[test]
    fn new_genes_keep_old_dna_and_old_seeds_as_they_were() {
        // A string saved with 14 genes: the new values read as their middle, today's behaviour.
        let old = Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA");
        assert!((old.value(Gene::ForagingReach) - 0.5).abs() < 0.02);
        assert!((old.value(Gene::ReserveMargin) - 0.5).abs() < 0.02);
        let t = old.traits();
        assert!((t.foraging_reach - 0.5).abs() < 0.02 && (t.reserve_margin - 0.5).abs() < 0.02);
        // Random DNA draws the same first 14 genes from the stream as before, and the stream
        // is left where it was, so a world seed offers the same seeds.
        use rand::SeedableRng;
        let mut a = rand_chacha::ChaCha8Rng::seed_from_u64(9);
        let mut b = rand_chacha::ChaCha8Rng::seed_from_u64(9);
        let d = Dna::random(&mut a);
        let old_way: String = (0..42).map(|_| LETTERS[b.random_range(0..4)]).collect();
        assert_eq!(&d.code[..42], old_way);
        assert_eq!(d.code.len(), DNA_LEN);
        assert_eq!(a.random::<u32>(), b.random::<u32>());
        // A saved Traits without the new fields loads them as the middle.
        let mut v = serde_json::to_value(old.traits()).unwrap();
        v.as_object_mut().unwrap().remove("foraging_reach");
        let back: Traits = serde_json::from_value(v).unwrap();
        assert_eq!(back.foraging_reach, super::super::genes::MIDDLE);
    }

    #[test]
    fn values_are_read_by_name() {
        let d = Dna::from_str("").with(Gene::WaterCaution, 1.0).with(Gene::SeedNumber, 0.0);
        assert_eq!(d.value(Gene::WaterCaution), 1.0);
        assert_eq!(d.gene(10), 1.0);
        assert_eq!(d.value(Gene::SeedNumber), 0.0);
        assert!((d.traits().water_caution - 0.9).abs() < 1e-6);
    }

    #[test]
    fn genes_in_range() {
        let d = Dna::from_str(&"T".repeat(DNA_LEN));
        for i in 0..GENES {
            assert!((0.0..=1.0).contains(&d.gene(i)));
        }
        assert_eq!(d.gene(0), 1.0);
    }

    #[test]
    fn tendencies_in_range_and_summary_not_empty() {
        let d = Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA");
        for t in d.tendencies() {
            assert!((0.0..=1.0).contains(&t.value), "{} {}", t.name, t.value);
        }
        assert!(!d.summary().is_empty());
    }
}
