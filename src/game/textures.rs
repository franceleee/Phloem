//! Painted textures, made from Franz's Flow botanical cards by tools/make_textures.py and embedded
//! in the game (so the installed exe needs no asset folder). They are grey: the materials' colours
//! (species, season, health) tint them. Meshes that should show one get texture coordinates from
//! `planar_uvs`; a mesh without them draws its material's plain colour as before.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageAddressMode, ImageSampler, ImageSamplerDescriptor, ImageType};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

/// Bark from the Brazil nut card's furrowed bark panel (2K).
pub const BARK: &[u8] = include_bytes!("../../assets/textures/bark.png");
/// A feather moss mat and a script-marked crustose lichen, from the lichens and mosses cards (2K).
pub const MOSS: &[u8] = include_bytes!("../../assets/textures/moss.png");
pub const LICHEN: &[u8] = include_bytes!("../../assets/textures/lichen.png");
/// A soft, low-contrast grain of cushion moss for the ground (same card).
pub const FLOOR: &[u8] = include_bytes!("../../assets/textures/floor.png");
/// Richer moss and scattered cut-paper leaf litter for the paper-diorama ground.
pub const PAPER_FLOOR: &[u8] = include_bytes!("../../assets/textures/paper_floor.png");
/// Four leaf sprays cut from the 2K specimen cards (Cariniana, cashew, Brazil nut, Annona), grey
/// with alpha, in a 2 x 2 atlas: the paper-leaf cards of the crowns.
pub const LEAVES: &[u8] = include_bytes!("../../assets/textures/leaves.png");

/// Read an embedded PNG into a repeating, mipmapped texture. A texture that cannot be read is
/// logged (phloem.log) and left out: the game then draws plain colours.
pub fn load(images: &mut Assets<Image>, name: &str, bytes: &[u8]) -> Option<Handle<Image>> {
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    match Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, sampler, RenderAssetUsages::default()) {
        Ok(mut img) => {
            add_mips(&mut img);
            Some(images.add(img))
        }
        Err(e) => {
            error!("The {name} texture could not be read ({e}); drawing without it.");
            None
        }
    }
}

/// A card image made in the game (the plain paper cards): the same sampling and smaller copies as
/// one loaded with `load`.
pub fn finish_card(img: &mut Image) {
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    add_mips(img);
}

/// Smaller copies of the image (each half the last, averaged 2 x 2), so distant crowns and trunks
/// do not shimmer. Only for 4-byte pixels (the PNGs load as RGBA 8-bit); others are left as they are.
/// For a cut-out (leaf cards) each level's alpha is scaled so as much of it stays above the 0.5
/// cut as in the full image: otherwise distant crowns would thin out and vanish.
fn add_mips(img: &mut Image) {
    let size = img.texture_descriptor.size;
    let Some(data) = img.data.as_ref() else { return };
    let (mut w, mut h) = (size.width as usize, size.height as usize);
    if data.len() != w * h * 4 {
        return;
    }
    let covered = |px: &[u8]| px.chunks(4).filter(|p| p[3] > 127).count() as f32 / (px.len() / 4).max(1) as f32;
    let cutout = data.chunks(4).any(|p| p[3] < 250);
    let coverage = covered(data);
    let mut all = data.clone();
    let mut level = data.clone();
    let mut count = 1;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut s = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                        s += level[(sy * w + sx) * 4 + c] as u32;
                    }
                    next[(y * nw + x) * 4 + c] = (s / 4) as u8;
                }
            }
        }
        if cutout {
            keep_coverage(&mut next, coverage);
        }
        all.extend_from_slice(&next);
        level = next;
        (w, h) = (nw, nh);
        count += 1;
    }
    img.data = Some(all);
    img.texture_descriptor.mip_level_count = count;
}

/// Scale a mip level's alpha (bisection on the scale) so the share of pixels above the 0.5 cut
/// matches `target`.
fn keep_coverage(px: &mut [u8], target: f32) {
    let share = |s: f32, px: &[u8]| px.chunks(4).filter(|p| p[3] as f32 * s > 127.0).count() as f32 / (px.len() / 4).max(1) as f32;
    let (mut lo, mut hi) = (1.0f32, 4.0f32);
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        if share(mid, px) < target { lo = mid } else { hi = mid }
    }
    for p in px.chunks_mut(4) {
        p[3] = (p[3] as f32 * hi).min(255.0) as u8;
    }
}

/// Texture coordinates for a flat-shaded mesh (three vertices per triangle): each triangle is
/// projected along the axis its face points most along, with `scale` repeats per mesh unit. Each
/// facet gets its own patch of the texture, like the pieces of a paper collage.
pub fn planar_uvs(mut mesh: Mesh, scale: f32) -> Mesh {
    let Some(VertexAttributeValues::Float32x3(ps)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return mesh };
    let ps: Vec<Vec3> = ps.iter().map(|p| Vec3::from_array(*p)).collect();
    let mut uv = Vec::with_capacity(ps.len());
    for t in ps.chunks(3) {
        let n = if t.len() == 3 { (t[1] - t[0]).cross(t[2] - t[0]).abs() } else { Vec3::Y };
        for p in t {
            uv.push(if n.x >= n.y && n.x >= n.z {
                [p.z * scale, -p.y * scale]
            } else if n.z >= n.y {
                [p.x * scale, -p.y * scale]
            } else {
                [p.x * scale, p.z * scale]
            });
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_textures_read_and_get_mips() {
        for (name, bytes) in [("bark", BARK), ("moss", MOSS), ("lichen", LICHEN), ("floor", FLOOR), ("paper_floor", PAPER_FLOOR), ("leaves", LEAVES)] {
            let mut img = Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::default()).expect(name);
            let s = img.texture_descriptor.size;
            assert!(s.width >= 256 && s.height >= 256, "{name} is {}x{}", s.width, s.height);
            add_mips(&mut img);
            assert!(img.texture_descriptor.mip_level_count >= 9, "{name}: {} mips", img.texture_descriptor.mip_level_count);
        }
    }

    #[test]
    fn every_vertex_gets_a_uv() {
        let m = planar_uvs(super::super::tree_shapes::broadleaf_crown(0), 1.0);
        let n = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().len();
        assert_eq!(m.attribute(Mesh::ATTRIBUTE_UV_0).unwrap().len(), n);
    }
}
