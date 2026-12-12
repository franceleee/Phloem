//! Monikers: a plant's character in a few words, read from its DNA (how it grows, drinks,
//! stretches and seeds). Neighbours wear one so the player can tell who they are up against,
//! and each seed on the seed screen is introduced by its own. The same rules make both: a
//! moniker is never a species label, only a reading of the plant's real growth rules.

use super::dna::Dna;
use super::genes::Gene;
use Gene::*;

/// One character: its name and what it means in play.
pub struct Moniker {
    pub name: &'static str,
    pub about: &'static str,
}

/// Gene readings (0..1) that make each moniker; a pair (gene, high) counts the gene as it is
/// when `high`, else as 1 - gene. A moniker's score is the mean of its readings.
const READINGS: [&[(Gene, bool)]; 9] = [
    // Fast Pioneer: soft wood, short-lived leaves, strong leaves, plenty of seed.
    &[(WoodDensity, false), (LeafLife, false), (LeafPower, true), (SeedNumber, true)],
    // Deep Drinker: roots first, bold with water.
    &[(RootShare, true), (WaterCaution, false)],
    // Shade Lurker: does not stretch in shade, long-lived and large leaves.
    &[(ShadeStretch, false), (LeafLife, true), (LeafSize, true)],
    // Sky Racer: stretches in shade, long internodes, one strong leader, few side shoots.
    &[(ShadeStretch, true), (InternodeLength, true), (Leader, true), (Branching, false)],
    // Slow Fortress: dense wood, long-lived leaves, little seed.
    &[(WoodDensity, true), (LeafLife, true), (SeedNumber, false)],
    // Careful Saver: cautious with water, modest leaves.
    &[(WaterCaution, true), (LeafPower, false)],
    // Wide Sprawler: bushy (many woken buds, weak leader), large leaves.
    &[(Branching, true), (Leader, false), (LeafSize, true)],
    // Root Miser: roots first, cautious with water, compact.
    &[(RootShare, true), (WaterCaution, true), (InternodeLength, false)],
    // Chemical Bully: strong root toxins and roots first.
    &[(ToxinStrength, true), (RootShare, true)],
];

pub const MONIKERS: [Moniker; 10] = [
    Moniker { name: "Fast Pioneer", about: "Soft wood, quick leaves and plenty of seed: first into any gap, rarely there for long." },
    Moniker { name: "Deep Drinker", about: "Puts its sugar into roots and keeps drinking as the soil dries: hard on the water around it." },
    Moniker { name: "Shade Lurker", about: "Waits under others on long-lived leaves and does not stretch: patient, and there for years." },
    Moniker { name: "Sky Racer", about: "Stretches for the light on one tall leader: it races for the canopy." },
    Moniker { name: "Slow Fortress", about: "Dense wood and long-lived leaves: slow to grow, hard to shift." },
    Moniker { name: "Careful Saver", about: "Closes up at the first dry day: it seldom wilts and seldom hurries." },
    Moniker { name: "Wide Sprawler", about: "Branches early and wide and claims the light beside it." },
    Moniker { name: "Root Miser", about: "Hoards its sugar in roots and spends water carefully: slow above ground, sure below." },
    Moniker { name: "Chemical Bully", about: "Spends spare sugar poisoning the topsoil around its roots, weakening smaller neighbours and seedlings nearby." },
    Moniker { name: "Steady Generalist", about: "Nothing extreme: a little of everything, and no clear weakness." },
];

/// Below this best score nothing stands out, and the plant is a Steady Generalist.
const STANDS_OUT: f32 = 0.62;
/// A moniker never fits a plant with one of its genes leaning the other way this far (below
/// 0.4 is where the seed screen names the opposite tendency).
const CONTRADICTS: f32 = 0.4;

/// Each moniker's score for this DNA (the generalist's is fixed at the threshold; a moniker
/// one of whose genes leans the other way scores 0).
pub fn scores(dna: &Dna) -> [f32; 10] {
    let mut s = [STANDS_OUT; 10];
    for (k, r) in READINGS.iter().enumerate() {
        let reads: Vec<f32> = r.iter().map(|&(g, high)| if high { dna.value(g) } else { 1.0 - dna.value(g) }).collect();
        s[k] = if reads.iter().any(|&v| v < CONTRADICTS) { 0.0 } else { reads.iter().sum::<f32>() / reads.len() as f32 };
    }
    s
}

/// The moniker that fits this DNA best (ties go to the earlier one).
pub fn of(dna: &Dna) -> &'static Moniker {
    let s = scores(dna);
    let mut best = MONIKERS.len() - 1;
    for k in 0..READINGS.len() {
        if s[k] > s[best] {
            best = k;
        }
    }
    &MONIKERS[best]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn neutral_dna_is_a_generalist_and_extremes_are_named() {
        assert_eq!(of(&Dna::from_str("")).name, "Steady Generalist");
        // Roots first and bold with water: a Deep Drinker.
        let d = Dna::from_str("").with(RootShare, 1.0).with(WaterCaution, 0.0);
        assert_eq!(of(&d).name, "Deep Drinker");
        // Dense wood, long-lived leaves, little seed: a Slow Fortress.
        let d = Dna::from_str("").with(WoodDensity, 1.0).with(LeafLife, 1.0).with(SeedNumber, 0.0);
        assert_eq!(of(&d).name, "Slow Fortress");
    }

    #[test]
    fn a_moniker_never_contradicts_its_own_genes() {
        // Every gene a moniker reads leans its way (no Deep Drinker that is cautious with water).
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(5);
        for _ in 0..2000 {
            let d = Dna::random(&mut rng);
            let m = of(&d);
            let Some(k) = MONIKERS.iter().position(|x| x.name == m.name).filter(|&k| k < READINGS.len()) else { continue };
            for &(g, high) in READINGS[k] {
                let v = if high { d.value(g) } else { 1.0 - d.value(g) };
                assert!(v >= CONTRADICTS, "{} with gene {g:?} at {:.2}", m.name, d.value(g));
            }
        }
    }

    #[test]
    fn random_seeds_meet_every_moniker() {
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(3);
        let mut seen = [0usize; 10];
        for _ in 0..2000 {
            let d = Dna::random(&mut rng);
            let m = of(&d);
            seen[MONIKERS.iter().position(|x| x.name == m.name).unwrap()] += 1;
        }
        eprintln!("monikers in 2000 random seeds: {seen:?}");
        for (k, n) in seen.iter().enumerate() {
            assert!(*n >= 40, "{} only {n} times in 2000: {seen:?}", MONIKERS[k].name);
            assert!(*n <= 700, "{} {n} times in 2000: {seen:?}", MONIKERS[k].name);
        }
    }
}
