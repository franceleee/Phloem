//! Your plant built from its own species' card: the kit of parts tools/make_organs.py cuts from
//! Franz's macro cards (src/game/organ_cards.rs). Every species with a macro card has a kit, found
//! by its binomial, so any plant can wear its own card: the leaf repeats at every node with a thin
//! paper edge round it, and the bark wraps the stems. Drawn in the paper look; the 3D look keeps
//! the drawn leaves.

use super::organ_cards::KITS;
use bevy::prelude::*;

/// One species' kit of parts (generated, see organ_cards.rs).
pub struct OrganCard {
    /// The species, as the species table names it ("Genus species").
    pub binomial: &'static str,
    /// PNG: the leaf upright (base at the bottom, tip at the top) with alpha, then a white patch.
    pub leaf: &'static [u8],
    /// The picture's bottom and top edges along the midrib (0 the leaf's base, 1 its tip).
    pub blade: [f32; 2],
    /// The leaf's own area over its midrib length squared, so a drawn leaf keeps the simulation's area.
    pub area: f32,
    /// Half the leaf picture's width, in midrib lengths.
    pub half: f32,
    /// The share of the picture's width the leaf takes; the white patch is at `patch_u`.
    pub leaf_u: f32,
    pub patch_u: f32,
    /// The leaf's average colour (sRGB 0..1): health and season tint from it.
    pub leaf_mean: [f32; 3],
    /// PNG: bark that repeats up and down (mirrored left and right round the stem), or None.
    pub bark: Option<&'static [u8]>,
    pub bark_mean: [f32; 3],
    /// The leaf's outer edge as (across: -1 left .. 1 right of the picture, along: 0 base .. 1 tip).
    #[allow(dead_code)]
    pub outline: &'static [[f32; 2]],
}

impl OrganCard {
    pub fn leaf_colour(&self) -> Color {
        Color::srgb(self.leaf_mean[0], self.leaf_mean[1], self.leaf_mean[2])
    }

    pub fn bark_colour(&self) -> Color {
        Color::srgb(self.bark_mean[0], self.bark_mean[1], self.bark_mean[2])
    }
}

/// The kit for a species, by binomial ("Genus species").
pub fn kit(binomial: &str) -> Option<&'static OrganCard> {
    KITS.iter().find(|k| k.binomial == binomial)
}

/// The vertex colour that turns a picture whose average is `mean` into one whose average is
/// `target` (per channel, in linear light): a card leaf yellows, pales or browns like the drawn
/// ones while keeping its own veins and markings.
pub fn tint(target: Color, mean: Color) -> [f32; 4] {
    let (t, m) = (target.to_linear(), mean.to_linear());
    let r = |a: f32, b: f32| (a / b.max(0.01)).clamp(0.0, 4.0);
    [r(t.red, m.red), r(t.green, m.green), r(t.blue, m.blue), 1.0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};

    fn read(bytes: &[u8]) -> Image {
        Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::default()).expect("png")
    }

    #[test]
    fn every_kit_reads_and_has_a_cut_leaf_and_a_white_patch() {
        assert!(KITS.len() >= 40, "only {} kits", KITS.len());
        for k in KITS {
            let img = read(k.leaf);
            let (w, h) = (img.texture_descriptor.size.width as usize, img.texture_descriptor.size.height as usize);
            let px = img.data.as_ref().unwrap();
            assert_eq!(px.len(), w * h * 4, "{}", k.binomial);
            let alpha = |x: usize, y: usize| px[(y * w + x) * 4 + 3];
            let clear = (0..w * h).filter(|i| px[i * 4 + 3] < 20).count();
            assert!(clear > w * h / 20, "{}: the leaf is not cut out", k.binomial);
            let (pu, mid) = (((k.patch_u * w as f32) as usize).min(w - 1), h / 2);
            assert_eq!(alpha(pu, mid), 255, "{}: no white patch", k.binomial);
            assert!(px[(mid * w + pu) * 4] > 240, "{}: the patch is not white", k.binomial);
            assert!(k.blade[0] < 0.1 && k.blade[1] > 0.9 && k.blade[1] > k.blade[0], "{}: blade {:?}", k.binomial, k.blade);
            assert!(k.half > 0.02 && k.area > 0.0 && k.leaf_u > 0.5 && k.leaf_u < 1.0, "{}", k.binomial);
            assert!(k.outline.len() >= 6 && k.outline.len() <= 36, "{}: {} outline points", k.binomial, k.outline.len());
            if let Some(b) = k.bark {
                let img = read(b);
                assert!(img.texture_descriptor.size.width >= 64, "{}", k.binomial);
            }
        }
    }

    #[test]
    fn the_species_table_mostly_has_kits() {
        let have = crate::sim::species::SPECIES.iter().filter(|s| kit(s.binomial).is_some()).count();
        assert!(have >= 5, "{have} species with a kit");
        assert!(kit("Monstera deliciosa").is_some());
    }

    #[test]
    fn the_tint_of_a_leaf_to_its_own_colour_is_white() {
        let k = kit("Hura crepitans").unwrap();
        let t = tint(k.leaf_colour(), k.leaf_colour());
        assert!(t.iter().all(|v| (v - 1.0).abs() < 1e-3), "{t:?}");
        // Yellowing raises red against green.
        let y = tint(super::super::palette::LEAF_YELLOW, k.leaf_colour());
        assert!(y[0] > y[1]);
    }
}
