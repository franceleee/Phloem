//! Procedural handmade paper-craft leaf textures and automatic normal-map synthesis.
//!
//! One shared heightfield (raised tapered midrib, curved pinnate lateral veins with crisp
//! bevels and crease shadows, inter-vein paper-fold facets, and fine fibrous paper grain)
//! drives three things with zero per-species manual art work:
//! 1. Shared albedo + tangent-space normal map for all procedural / unskinned 3D leaves
//!    (player `leaf_blade` and neighbour `unskinned_foliage`).
//! 2. Automatic tangent-space normal maps derived from any `OrganCard` or custom leaf PNG,
//!    enriched with subtle handmade paper-fiber micro-relief.
//! 3. Plant Studio's procedural leaf PNG generator (`custom_tex::generate_leaf_png`).

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Dry handmade-paper surface finish shared across all leaf materials (never waxy/plastic).
pub const PAPER_LEAF_ROUGHNESS: f32 = 0.94;
pub const PAPER_LEAF_REFLECTANCE: f32 = 0.14;

/// Resolution of the shared procedural paper-craft leaf albedo and normal maps.
const TEX_SIZE: usize = 256;

/// Sample of the procedural paper-craft leaf surface at normalized leaf coordinates:
/// - `s`: across the blade (`-1.0` left edge, `0.0` midrib, `+1.0` right edge)
/// - `t`: along the blade (`0.0` base, `1.0` tip)
/// Returns `(height, vein_ridge, crease_ao, paper_grain)`.
#[derive(Clone, Copy, Debug)]
pub struct PaperLeafSample {
    /// Physical surface height (for normal-map gradients), roughly in `0.0..1.2`.
    pub height: f32,
    /// Raised vein / midrib prominence in `0.0..1.0` (slightly lighter paper ridge).
    pub vein: f32,
    /// Crease & cavity ambient occlusion multiplier in `0.62..1.08`.
    pub ao: f32,
    /// Fine fibrous paper luminance variation in `0.90..1.10`.
    pub grain: f32,
}

/// Deterministic 2D hash in `0.0..1.0`.
#[inline]
fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Smooth value noise in `0.0..1.0`.
fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2(ix, iy, seed);
    let b = hash2(ix + 1, iy, seed);
    let c = hash2(ix, iy + 1, seed);
    let d = hash2(ix + 1, iy + 1, seed);
    let ab = a + (b - a) * ux;
    let cd = c + (d - c) * ux;
    ab + (cd - ab) * uy
}

/// Handmade fibrous paper grain in `-1.0..1.0`: layered short fiber streaks at three angles
/// plus fine pulp tooth, matching matte diorama cardstock.
pub fn paper_fiber(x: f32, y: f32) -> f32 {
    // Three directional fiber layers (stretched along different angles like pressed cotton pulp).
    let f1 = value_noise(x * 0.55 + y * 0.14, -x * 0.14 + y * 0.12, 11) - 0.5;
    let f2 = value_noise(x * 0.16 - y * 0.48, x * 0.48 + y * 0.16, 23) - 0.5;
    let f3 = value_noise(x * 0.34 + y * 0.32, -x * 0.32 + y * 0.34, 37) - 0.5;
    // Fine matte tooth.
    let tooth = value_noise(x * 0.85, y * 0.85, 53) - 0.5;
    (f1 * 0.36 + f2 * 0.32 + f3 * 0.22 + tooth * 0.30).clamp(-1.0, 1.0)
}

/// Smoothstep helper.
#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Evaluate the procedural paper-craft leaf surface at `(s, t)` (`s` in `-1..1`, `t` in `0..1`).
pub fn sample_paper_leaf(s: f32, t: f32) -> PaperLeafSample {
    let as_ = s.abs().clamp(0.0, 1.0);
    let tc = t.clamp(0.0, 1.0);

    // 1. Raised, tapered midrib paper strip down the centre.
    let mid_half = (0.036 * (1.0 - 0.72 * tc)).max(0.008);
    let mid_ridge = 1.0 - smoothstep(mid_half * 0.45, mid_half * 1.45, as_);
    // Crisp dark micro-groove tucked right beside the raised midrib strip.
    let mid_groove = smoothstep(mid_half * 0.85, mid_half * 1.55, as_)
        * (1.0 - smoothstep(mid_half * 1.55, mid_half * 3.1, as_));

    // 2. Pinnate lateral veins arching gracefully from midrib toward the margin (7-8 pairs).
    // Slight left/right stagger so veins alternate organically like real Cinchona leaves.
    let stagger = if s < 0.0 { 0.0 } else { 0.38 };
    let vein_freq = 7.5;
    // Veins sweep upward as they move out from the midrib, curving slightly steeper near the margin.
    let arch_curve = 0.28 * as_.powf(1.20) + 0.08 * as_.powf(2.4);
    let phase = (tc - arch_curve) * vein_freq + stagger;
    let frac = phase - phase.floor(); // 0..1 within one inter-vein bay
    // Distance to nearest lateral vein centre (0 at vein, 0.5 at mid-bay).
    let d_vein = (frac - 0.5).abs();
    let dist_from_vein = 0.5 - d_vein; // 0 at vein, 0.5 at mid-bay

    // Lateral veins taper smoothly from midrib to edge and fade right at the very base/tip.
    let end_fade = smoothstep(0.04, 0.14, tc) * (1.0 - smoothstep(0.88, 0.98, tc));
    let edge_fade = 1.0 - smoothstep(0.74, 0.98, as_);
    let lat_half = (0.068 * (1.0 - 0.55 * as_)).max(0.022);
    let lat_ridge = (1.0 - smoothstep(lat_half * 0.35, lat_half * 1.35, dist_from_vein))
        * end_fade
        * (0.25 + 0.75 * edge_fade);

    // Directional micro-shadow groove just below each raised lateral vein (towards the base),
    // giving the unmistakable glued-paper-strip shadow seen in handmade paper-craft leaves.
    let below_groove = smoothstep(lat_half * 0.5, lat_half * 1.3, frac)
        * (1.0 - smoothstep(lat_half * 1.3, lat_half * 3.2, frac))
        * end_fade
        * (0.35 + 0.65 * edge_fade);
    let above_groove = smoothstep(lat_half * 0.5, lat_half * 1.3, 1.0 - frac)
        * (1.0 - smoothstep(lat_half * 1.3, lat_half * 2.4, 1.0 - frac))
        * end_fade
        * (0.25 + 0.75 * edge_fade);

    // 3. Inter-vein paper-fold facets: subtle creased domes between lateral veins plus a gentle
    // broad paper-warp across the blade so light breaks into tactile planes instead of smooth plastic.
    let bay_dome = (frac * std::f32::consts::PI).sin().powf(0.75) * (0.25 + 0.75 * (1.0 - as_ * 0.45));
    let crease_warp = (value_noise(s * 2.4 + 4.1, tc * 3.2 + 1.7, 79) - 0.5) * 0.28;
    // Slight downward bevel at the very rim of the cut paper edge.
    let rim_bevel = smoothstep(0.86, 1.0, as_) * 0.10;

    // 4. Fine fibrous paper grain.
    let px = (s * 0.5 + 0.5) * TEX_SIZE as f32;
    let py = (1.0 - tc) * TEX_SIZE as f32;
    let fiber = paper_fiber(px, py);

    // Combine into physical height (used for tangent-space normals).
    let height = 0.20
        + mid_ridge * 0.46
        + lat_ridge * 0.30
        + bay_dome * 0.12
        + crease_warp * 0.14
        - mid_groove * 0.08
        - below_groove * 0.06
        - rim_bevel
        + fiber * 0.055;

    let vein = (mid_ridge * 0.95 + lat_ridge * 0.68).clamp(0.0, 1.0);

    // Baked cavity/crease AO + subtle inter-vein facet contrast so veins stay crisp even from far away.
    let ao = (1.0
        - mid_groove * 0.22
        - below_groove * 0.20
        - above_groove * 0.07
        + (bay_dome - 0.55) * 0.09
        + crease_warp * 0.16
        - rim_bevel * 0.45)
        .clamp(0.62, 1.08);

    let grain = (1.0 + fiber * 0.085).clamp(0.90, 1.10);

    PaperLeafSample { height, vein, ao, grain }
}

/// Build the shared neutral paper-craft leaf albedo + tangent-space normal map pair for all
/// procedural / unskinned 3D leaves.
///
/// The albedo is neutral (mean ~0.82) so vertex/material tints carry species colour, health,
/// nitrogen, and season while preserving crisp raised veins, crease shadows, and paper grain.
pub fn build_shared_paper_leaf_textures() -> (Image, Image) {
    let w = TEX_SIZE;
    let h = TEX_SIZE;
    let mut heights = vec![0.0f32; w * h];
    let mut albedo = vec![255u8; w * h * 4];

    for y in 0..h {
        let t = 1.0 - (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let s = u * 2.0 - 1.0;
            let smp = sample_paper_leaf(s, t);
            heights[y * w + x] = smp.height;

            // Neutral warm-paper base (~0.80) lifted slightly on raised paper veins and darkened in creases.
            let base = 0.80 * smp.ao * smp.grain;
            let r = (base + smp.vein * 0.14).clamp(0.0, 1.0);
            let g = (base + smp.vein * 0.15).clamp(0.0, 1.0);
            let b = (base * 0.97 + smp.vein * 0.09).clamp(0.0, 1.0);
            let i = (y * w + x) * 4;
            albedo[i] = (r * 255.0).round() as u8;
            albedo[i + 1] = (g * 255.0).round() as u8;
            albedo[i + 2] = (b * 255.0).round() as u8;
            albedo[i + 3] = 255;
        }
    }

    let mut albedo_img = Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        albedo,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    super::textures::finish_card(&mut albedo_img);

    let normal_img = heightfield_to_normal_image(w, h, &heights, 5.5);
    (albedo_img, normal_img)
}

/// Automatically synthesize a tangent-space normal map from any RGBA8 leaf texture (built-in
/// `OrganCard` or custom Plant Studio `leaf.png`), combining its luminance relief (veins, folds)
/// with subtle handmade paper-fiber micro-relief.
pub fn normal_map_from_rgba(w: usize, h: usize, rgba: &[u8], strength: f32) -> Image {
    let mut heights = vec![0.0f32; w * h];
    let mut lum_sum = 0.0f64;
    let mut opaque_n = 0u64;
    for p in rgba.chunks_exact(4) {
        if p[3] > 128 {
            let l = (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64) / 255.0;
            lum_sum += l;
            opaque_n += 1;
        }
    }
    let mean_lum = if opaque_n > 0 { (lum_sum / opaque_n as f64) as f32 } else { 0.5 };

    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let a = rgba[i + 3];
            let l = if a > 128 {
                (0.299 * rgba[i] as f32 + 0.587 * rgba[i + 1] as f32 + 0.114 * rgba[i + 2] as f32) / 255.0
            } else {
                // Keep transparent border at mean luminance so cutout edges don't create false normal rims.
                mean_lum
            };
            // Blend subtle handmade paper-fiber micro-relief so every card shares tactile paper tooth.
            let fiber = paper_fiber(x as f32 * 0.9, y as f32 * 0.9) * 0.045;
            heights[y * w + x] = l + fiber;
        }
    }

    heightfield_to_normal_image(w, h, &heights, strength)
}

/// Convert a scalar heightfield into a mipmapped linear `Rgba8Unorm` tangent-space normal map.
///
/// Convention matches Bevy/glTF with leaf tangents `(side, 1.0)` (or `(-side, -1.0)` when flipped):
/// - `+X` (red) points along `+u` (`+side`)
/// - `+Y` (green) points along `-v` (`+dir`, toward the tip, i.e. decreasing pixel `y`)
/// - `+Z` (blue) points along `+normal`
fn heightfield_to_normal_image(w: usize, h: usize, heights: &[f32], strength: f32) -> Image {
    let mut px = vec![0u8; w * h * 4];
    let sample = |x: i32, y: i32| -> f32 {
        let cx = x.clamp(0, (w as i32) - 1) as usize;
        let cy = y.clamp(0, (h as i32) - 1) as usize;
        heights[cy * w + cx]
    };

    for y in 0..h {
        let yi = y as i32;
        for x in 0..w {
            let xi = x as i32;
            // 3x3 Sobel gradient for clean, smooth ridges without single-pixel aliasing.
            let tl = sample(xi - 1, yi - 1);
            let tc = sample(xi, yi - 1);
            let tr = sample(xi + 1, yi - 1);
            let ml = sample(xi - 1, yi);
            let mr = sample(xi + 1, yi);
            let bl = sample(xi - 1, yi + 1);
            let bc = sample(xi, yi + 1);
            let br = sample(xi + 1, yi + 1);

            let dh_dx = ((tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl)) * 0.25;
            // +bitangent points toward decreasing y (base -> tip).
            let dh_dy_up = ((tl + 2.0 * tc + tr) - (bl + 2.0 * bc + br)) * 0.25;

            let n = Vec3::new(-dh_dx * strength, -dh_dy_up * strength, 1.0).normalize();
            let i = (y * w + x) * 4;
            px[i] = ((n.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            px[i + 1] = ((n.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            px[i + 2] = ((n.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            px[i + 3] = 255;
        }
    }

    let mut img = Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8Unorm, // Linear (never sRGB) for normal maps.
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    add_normal_mips(&mut img);
    img
}

/// Generate normalized mip levels for a linear tangent-space normal map.
fn add_normal_mips(img: &mut Image) {
    let size = img.texture_descriptor.size;
    let Some(data) = img.data.as_ref() else { return };
    let (mut w, mut h) = (size.width as usize, size.height as usize);
    if data.len() != w * h * 4 {
        return;
    }
    let mut all = data.clone();
    let mut level = data.clone();
    let mut count = 1u32;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = Vec3::ZERO;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                    let p = &level[(sy * w + sx) * 4..];
                    sum += Vec3::new(p[0] as f32 / 255.0 * 2.0 - 1.0, p[1] as f32 / 255.0 * 2.0 - 1.0, p[2] as f32 / 255.0 * 2.0 - 1.0);
                }
                let n = sum.normalize_or(Vec3::Z);
                let i = (y * nw + x) * 4;
                next[i] = ((n.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                next[i + 1] = ((n.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                next[i + 2] = ((n.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                next[i + 3] = 255;
            }
        }
        all.extend_from_slice(&next);
        level = next;
        (w, h) = (nw, nh);
        count += 1;
    }
    img.data = Some(all);
    img.texture_descriptor.mip_level_count = count;
}

/// Load a PNG byte slice as both an sRGB albedo texture and an auto-derived linear normal map.
pub fn load_leaf_with_normal(images: &mut Assets<Image>, name: &str, bytes: &[u8]) -> (Option<Handle<Image>>, Option<Handle<Image>>) {
    let albedo = super::textures::load(images, name, bytes);
    let normal = albedo.as_ref().and_then(|handle| {
        let img = images.get(handle)?;
        let w = img.texture_descriptor.size.width as usize;
        let h = img.texture_descriptor.size.height as usize;
        let data = img.data.as_ref()?;
        let base_len = w * h * 4;
        if data.len() < base_len {
            return None;
        }
        let nrm = normal_map_from_rgba(w, h, &data[..base_len], 3.4);
        Some(images.add(nrm))
    });
    (albedo, normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_paper_leaf_builds_albedo_and_linear_normal_with_vein_relief() {
        let (albedo, normal) = build_shared_paper_leaf_textures();
        assert_eq!(albedo.texture_descriptor.size.width, TEX_SIZE as u32);
        assert_eq!(normal.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert!(albedo.texture_descriptor.mip_level_count >= 9);
        assert!(normal.texture_descriptor.mip_level_count >= 9);

        // Midrib sits higher than the neighbouring groove and produces non-flat normal vectors.
        let mid = sample_paper_leaf(0.0, 0.45);
        let groove = sample_paper_leaf(0.055, 0.45);
        assert!(mid.height > groove.height + 0.15, "midrib should stand proud of the blade");
        assert!(mid.vein > 0.7 && groove.ao < 0.98, "midrib ridge and crease shadow expected");

        // Normal map should have real tilt (non-flat X/Y channels), not uniform (128, 128, 255).
        let ndata = normal.data.as_ref().unwrap();
        let base_px = &ndata[..TEX_SIZE * TEX_SIZE * 4];
        let tilted = base_px.chunks_exact(4).filter(|p| (p[0] as i32 - 128).abs() > 14 || (p[1] as i32 - 128).abs() > 14).count();
        assert!(tilted > TEX_SIZE * TEX_SIZE / 8, "normal map should carry crisp vein/fold tilt ({tilted})");
    }

    #[test]
    fn normal_map_from_rgba_handles_transparent_borders_cleanly() {
        let w = 32usize;
        let h = 32usize;
        let mut rgba = vec![0u8; w * h * 4];
        for y in 6..26 {
            for x in 8..24 {
                let i = (y * w + x) * 4;
                let v = if x == 16 { 220 } else { 110 };
                rgba[i] = v;
                rgba[i + 1] = v;
                rgba[i + 2] = v;
                rgba[i + 3] = 255;
            }
        }
        let nrm = normal_map_from_rgba(w, h, &rgba, 3.5);
        assert_eq!(nrm.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert!(nrm.texture_descriptor.mip_level_count >= 6);
        let data = nrm.data.as_ref().unwrap();
        // Far outside the leaf alpha mask, normal should stay near flat (only subtle paper fiber).
        let corner = &data[0..4];
        assert!(corner[2] > 235, "transparent corner should stay nearly flat: {corner:?}");
    }
}
