//! Seed previews: grow a chosen DNA alone, in good weather, to show the player roughly what
//! the seed tends to become. Same plant rules as the game; no rivals, no events. The weather is
//! the chosen biome's good growing weather.

use super::biome::{Biome, Rest};
use super::dna::Dna;
use super::light::LightField;
use super::plant::Plant;
use super::soil::Soil;
use super::structure::{GrowthForm, PlantBody, TrunkAnchor};
use bevy::math::Vec3;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Days of good growing weather a preview shows (about one season).
pub const PREVIEW_DAYS: u32 = 120;

/// Grow `dna` alone in open ground for `days` days of the biome's sunny, well-watered growing
/// weather (woodland: mild; rainforest: warm, humid, 12 h days).
pub fn grow_preview(dna: &Dna, days: u32, biome: Biome) -> Plant {
    let body = PlantBody::from_traits(&dna.traits());
    grow_preview_body(dna, body, days, biome)
}

/// Grow `dna` with an explicit `PlantBody` (for catalog species and Plant Studio previews).
/// When previewing a `SingleTip` vine, provides a lightweight wooden trellis post so climbing
/// growth is visible on the turntable.
pub fn grow_preview_body(dna: &Dna, body: PlantBody, days: u32, biome: Biome) -> Plant {
    let mut rng = ChaCha8Rng::seed_from_u64(0xB1D);
    let mut p = Plant::new(dna.clone(), Vec3::ZERO);
    p.body = body;
    let anchors: Vec<TrunkAnchor> = if body.growth_form == GrowthForm::SingleTip {
        vec![TrunkAnchor {
            id: 1,
            x: 0.22,
            z: 0.0,
            height: body.max_height_m.clamp(1.2, 4.0),
            radius: 0.08,
            alive: true,
        }]
    } else {
        Vec::new()
    };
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
        p.step_with_anchors(w, n, par, temp, temp - 5.0, Rest::None, &mut rng, &field, &anchors);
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

    fn stock(binomial: &str, days: u32) -> Plant {
        let c = crate::sim::species::catalog_by_binomial(binomial).unwrap();
        grow_preview_body(&c.typical(), c.body, days, Biome::Rainforest)
    }

    #[test]
    fn a_palm_keeps_its_fronds_in_the_crown_and_keeps_making_them_at_full_height() {
        // Two years old: a crown of about `crown_fronds` fronds high up, none low on the trunk.
        let p = stock("Mauritia flexuosa", 730);
        let h = p.height();
        let fronds: Vec<f32> = p.living().filter(|(_, ph)| ph.leaf.is_some()).map(|(_, ph)| (ph.top().y - p.origin.y) / h).collect();
        assert!(fronds.len() >= 8 && fronds.len() <= p.crown_fronds() + 4, "{} fronds", fronds.len());
        assert!(fronds.iter().all(|&y| y > 0.5), "fronds low on the trunk: {fronds:?}");
        // At its height ceiling for years, a small palm still carries a full crown (about one frond
        // a month, each living about its leaf life, so close to the crown count).
        let q = stock("Licuala grandis", 1460);
        assert!(q.leaf_count() + 2 >= q.crown_fronds(), "{} fronds", q.leaf_count());
    }

    #[test]
    fn only_palms_that_keep_dead_fronds_show_a_short_skirt() {
        let hang = |p: &Plant| p.living().filter(|(_, ph)| ph.dead_frond.is_some()).count();
        let licuala = stock("Licuala grandis", 730);
        assert!(hang(&licuala) >= 1 && hang(&licuala) <= licuala.skirt_fronds(), "{} hanging", hang(&licuala));
        // A young one, not yet old enough to flower, drops them clean.
        assert_eq!(hang(&stock("Licuala grandis", 180)), 0);
        // A crownshaft palm never keeps them.
        assert_eq!(hang(&stock("Socratea exorrhiza", 1460)), 0);
    }

    #[test]
    fn rosettes_and_trees_let_their_old_and_shaded_leaves_go() {
        // A rosette keeps a crown of fronds, far fewer leaves than the about 900 before 0.0.64.
        let r = stock("Alocasia macrorrhizos", 365);
        assert!(r.leaf_count() < 450, "{} leaves", r.leaf_count());
        // A tree keeps few leaves in deep shade under its own crown.
        let t = stock("Hura crepitans", 730);
        let best = t.best_leaf_light();
        let dark = t.living().filter_map(|(_, ph)| ph.leaf.as_ref()).filter(|l| l.light < best * 0.05).count();
        assert!(dark * 20 < t.leaf_count(), "{dark} of {} leaves in deep shade", t.leaf_count());
    }
}
