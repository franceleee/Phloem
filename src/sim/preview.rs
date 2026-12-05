//! Seed previews: grow a chosen DNA alone, in good weather, to show the player roughly what
//! the seed tends to become. Same plant rules as the game; no rivals, no events.

use super::dna::Dna;
use super::light::LightField;
use super::plant::Plant;
use super::soil::Soil;
use bevy::math::Vec3;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Days of good growing weather a preview shows (about one season).
pub const PREVIEW_DAYS: u32 = 120;

/// Grow `dna` alone in open ground for `days` days of mild, sunny, well-watered weather.
pub fn grow_preview(dna: &Dna, days: u32) -> Plant {
    let mut rng = ChaCha8Rng::seed_from_u64(0xB1D);
    let mut p = Plant::new(dna.clone(), Vec3::ZERO);
    let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
    let soil = Soil::generate(16, 16, 0.5, 1);
    for _ in 0..days {
        if !p.alive {
            break;
        }
        field.clear();
        p.refresh_geometry();
        p.deposit_leaves(&mut field);
        p.update_light(&field);
        p.compute_demand(&soil, 1.0, 20.0);
        let (w, n) = (p.water_demand, p.n_demand);
        p.step(w, n, 35.0, 20.0, false, &mut rng, &field);
    }
    p.refresh_geometry();
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_grow_and_differ() {
        let a = grow_preview(&Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), PREVIEW_DAYS);
        let b = grow_preview(&Dna::from_str("TTTTCCCCAAAAGGGGTTTTCCCCAAAAGGGGTTTTCCCCAA"), PREVIEW_DAYS);
        assert!(a.living().count() > 3 && b.living().count() > 3);
        assert!(a.height() > 0.0 && b.height() > 0.0);
        assert!((a.height() - b.height()).abs() > 1e-4 || a.living().count() != b.living().count());
    }
}
