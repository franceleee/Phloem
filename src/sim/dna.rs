//! DNA strings: the growth rules of a plant (the L-system parameters and its strategy).
//!
//! A DNA string is written in the four letters A, C, G, T. Every 3 letters form one codon
//! (a value 0..63); each gene reads one codon and maps it onto a trait range. The same string
//! always gives the same plant species; random mutations change the letters.

use rand::Rng;

pub const GENES: usize = 14;
pub const DNA_LEN: usize = GENES * 3;
const LETTERS: [char; 4] = ['A', 'C', 'G', 'T'];

#[derive(Clone, Debug, PartialEq)]
pub struct Dna {
    pub code: String,
}

/// Decoded traits. Each is a real, physical rule of growth.
#[derive(Clone, Debug)]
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

    pub fn from_str(s: &str) -> Self {
        let mut code: String = s
            .chars()
            .map(|c| c.to_ascii_uppercase())
            .filter(|c| LETTERS.contains(c))
            .collect();
        while code.len() < DNA_LEN {
            code.push('A');
        }
        code.truncate(DNA_LEN);
        Self { code }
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

    /// Gene value in 0..=1.
    pub fn gene(&self, i: usize) -> f32 {
        let b = self.code.as_bytes();
        let mut v = 0u32;
        for k in 0..3 {
            let l = b[(i * 3 + k) % b.len()];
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
    fn genes_in_range() {
        let d = Dna::from_str("TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT");
        for i in 0..GENES {
            assert!((0.0..=1.0).contains(&d.gene(i)));
        }
        assert_eq!(d.gene(0), 1.0);
    }
}
