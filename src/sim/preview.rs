//! Seed previews: grow a chosen DNA alone, in good weather, to show the player roughly what
//! the seed tends to become. Same plant rules as the game; no rivals, no events. The weather is
//! the chosen biome's good growing weather.

use super::biome::{Biome, Rest};
use super::dna::Dna;
use super::light::LightField;
use super::plant::Plant;
use super::soil::Soil;
use bevy::math::Vec3;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Days of good growing weather a preview shows (about one season).
pub const PREVIEW_DAYS: u32 = 120;

/// Grow `dna` alone in open ground for `days` days of the biome's sunny, well-watered growing
/// weather (woodland: mild; rainforest: warm, humid, 12 h days).
pub fn grow_preview(dna: &Dna, days: u32, biome: Biome) -> Plant {
    grow_preview_as(dna, days, biome, None)
}

/// As `grow_preview`, as a plant of `species` (it grows by its own growth form: a herb stays
/// low and leafy, a fern earns in dim light, a palm keeps one stem).
pub fn grow_preview_as(dna: &Dna, days: u32, biome: Biome, species: Option<&super::species::Profile>) -> Plant {
    let mut rng = ChaCha8Rng::seed_from_u64(0xB1D);
    let mut p = Plant::new(dna.clone(), Vec3::ZERO);
    if let Some(s) = species {
        p.set_profile(s.clone());
    }
    let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
    let soil = Soil::generate_with(16, 16, 0.5, 1, &biome.params().soil);
    let (par, temp, vpd) = match biome {
        Biome::Woodland => (35.0, 20.0, 1.0),
        Biome::Rainforest => (32.0, 26.0, 0.8),
        Biome::Desert => (42.0, 27.0, 1.8),
        Biome::Wetland => (30.0, 18.0, 0.5),
        Biome::Alpine => (38.0, 15.0, 0.8),
    };
    for _ in 0..days {
        if !p.alive {
            break;
        }
        field.clear();
        p.refresh_geometry();
        p.deposit_leaves(&mut field);
        p.update_light(&field);
        p.compute_demand(&soil, vpd, temp);
        let (w, n) = (p.water_demand, p.n_demand);
        p.step(w, n, par, temp, temp - 5.0, Rest::None, &mut rng, &field);
    }
    p.refresh_geometry();
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_grow_and_differ() {
        let a = grow_preview(&Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), PREVIEW_DAYS, Biome::Woodland);
        let b = grow_preview(&Dna::from_str("TTTTCCCCAAAAGGGGTTTTCCCCAAAAGGGGTTTTCCCCAA"), PREVIEW_DAYS, Biome::Woodland);
        let c = grow_preview(&Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), PREVIEW_DAYS, Biome::Rainforest);
        assert!(c.living().count() > 3 && c.height() > 0.0);
        assert!(a.living().count() > 3 && b.living().count() > 3);
        assert!(a.height() > 0.0 && b.height() > 0.0);
        assert!((a.height() - b.height()).abs() > 1e-4 || a.living().count() != b.living().count());
    }
}
