//! Where the seeds offered at the start of a game come from. Kept apart from the seed screen so
//! other sources (a fixed species, a mix of species, seeds from a plant you grew) can plug in
//! later without changing the screen.

use super::dna::Dna;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SeedSource {
    /// Seeds from random DNA: any tendencies, no species.
    #[default]
    RandomDna,
}

impl SeedSource {
    /// `count` seeds for a world with this seed; `round` counts rerolls. Uses its own random
    /// stream, so the world itself stays the same whatever the player picks.
    pub fn offers(self, world_seed: u64, round: u32, count: usize) -> Vec<Dna> {
        match self {
            SeedSource::RandomDna => {
                let mut rng = ChaCha8Rng::seed_from_u64(world_seed ^ 0x5EED_5EED ^ (round as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                (0..count).map(|_| Dna::random(&mut rng)).collect()
            }
        }
    }
}
