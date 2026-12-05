//! DNA strings: the growth rules of a plant (the L-system parameters and its strategy).
//!
//! A DNA string is written in the four letters A, C, G, T. Every 3 letters form one codon
//! (a value 0..63); each gene reads one codon and maps it onto a trait range. The same string
//! always gives the same plant species; random mutations change the letters.
//!
//! Strings may be shorter than today's genes (saved before a gene was added): a missing gene
//! reads as the middle of its range, so old plants keep their traits and new genes stay neutral.

use rand::Rng;

pub const GENES: usize = 14;
pub const DNA_LEN: usize = GENES * 3;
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
}

impl Dna {
    pub fn random(rng: &mut impl Rng) -> Self {
        let code = (0..DNA_LEN).map(|_| LETTERS[rng.random_range(0..4)]).collect();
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

    /// A copy with gene `i` set to about `value` (0..1). Used to draw a biome's species.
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

    pub fn traits(&self) -> Traits {
        let g = |i| self.gene(i);
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        Traits {
            internode_len: lerp(0.03, 0.10, g(0)),
            leaf_area: lerp(0.004, 0.02, g(1)),
            phyllotaxis: lerp(90.0, 180.0, g(2)).to_radians(),
            branch_angle: lerp(25.0, 65.0, g(3)).to_radians(),
            branching: lerp(0.01, 0.08, g(4)),
            apical_dominance: lerp(0.2, 0.95, g(5)),
            shade_avoidance: lerp(0.0, 1.0, g(6)),
            root_share: lerp(0.2, 0.55, g(7)),
            leaf_capacity: lerp(0.7, 1.3, g(8)),
            leaf_life: lerp(90.0, 400.0, g(9)),
            water_caution: lerp(0.1, 0.9, g(10)),
            wood_density: lerp(0.2, 0.9, g(11)),
            hue: g(12),
            fecundity: lerp(0.2, 1.0, g(13)),
        }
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
        let g = |i| self.gene(i);
        let t = |name, low, high, value: f32| Tendency { name, low, high, value: value.clamp(0.0, 1.0) };
        vec![
            t("Growth", "compact", "leggy", g(0)),
            t("Leaves", "small", "large", g(1)),
            t("Branching", "one leader", "bushy", (g(4) + 1.0 - g(5)) * 0.5),
            t("Roots", "shoots first", "roots first", g(7)),
            t("Thirst", "bold", "cautious", g(10)),
            t("Wood", "soft, quick", "dense, strong", g(11)),
            t("Leaf life", "short", "long", g(9)),
            t("In shade", "stays put", "stretches", g(6)),
            t("Leaf power", "modest", "strong", g(8)),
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
    fn genes_in_range() {
        let d = Dna::from_str("TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT");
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
