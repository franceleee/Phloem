//! Runtime custom organ textures for Phloem Plant Studio:
//! - Automatic paper-background removal & alpha cutout for imported leaf PNG/JPG images
//! - Procedural botanical leaf & bark PNG generators (zero external tools required)
//! - Minimal pure-Rust PNG encoder (using `flate2`, already in `Cargo.toml`)
//! - File-mtime hot-reload cache (`CustomOrganCache`) so editing `leaf.png`/`bark.png` in any
//!   external art tool updates the live 3D plant immediately
//! - Zero-dependency Windows native file picker, Explorer opener, and clipboard copy/paste

use super::organs::OrganCard;
use crate::sim::custom::{CustomPlant, CustomRegistry, Morphology, SurfaceStyle, VectorKind};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Unified view of either a built-in `&'static OrganCard` or a runtime `DynamicOrgan`.
#[derive(Clone, Copy, Debug)]
pub struct OrganView {
    pub blade: [f32; 2],
    pub area: f32,
    pub half: f32,
    pub leaf_u: f32,
    pub patch_u: f32,
    pub leaf_mean: [f32; 3],
    pub bark_mean: [f32; 3],
    pub has_bark: bool,
}

impl OrganView {
    pub fn from_static(k: &OrganCard) -> Self {
        Self {
            blade: k.blade,
            area: k.area,
            half: k.half,
            leaf_u: k.leaf_u,
            patch_u: k.patch_u,
            leaf_mean: k.leaf_mean,
            bark_mean: k.bark_mean,
            has_bark: k.bark.is_some(),
        }
    }

    pub fn leaf_colour(self) -> Color {
        Color::srgb(self.leaf_mean[0], self.leaf_mean[1], self.leaf_mean[2])
    }

    pub fn bark_colour(self) -> Color {
        Color::srgb(self.bark_mean[0], self.bark_mean[1], self.bark_mean[2])
    }
}

/// Owned runtime organ kit loaded from `plants/<id>/leaf.png`, `bark.png`, and optional `trunk.glb`.
#[derive(Clone, Debug)]
pub struct DynamicOrgan {
    pub view: OrganView,
    pub leaf_handle: Option<Handle<Image>>,
    pub leaf_normal_handle: Option<Handle<Image>>,
    pub bark_handle: Option<Handle<Image>>,
    pub trunk_model: Option<super::glb_trunk::LoadedTrunk>,
    pub leaf_mtime: Option<SystemTime>,
    pub bark_mtime: Option<SystemTime>,
    pub trunk_mtime: Option<SystemTime>,
    /// Incremented whenever the textures reload from disk so `plant_render` refreshes.
    pub generation: u64,
}

/// Bevy resource holding the loaded `CustomRegistry` and cached GPU textures for custom plants.
#[derive(Resource, Default)]
pub struct CustomOrganCache {
    pub registry: CustomRegistry,
    pub organs: HashMap<String, DynamicOrgan>,
    pub generation: u64,
}

impl CustomOrganCache {
    pub fn load_default() -> Self {
        let dir = crate::files::plants_dir();
        let registry = dir.as_deref().map(CustomRegistry::load_from_dir).unwrap_or_default();
        Self { registry, organs: HashMap::new(), generation: 1 }
    }

    /// Ensure the textures for `id` are loaded into `images`, hot-reloading if the PNG files
    /// changed on disk. Returns the cached `DynamicOrgan` if a custom leaf or bark exists.
    pub fn get_or_reload(&mut self, id: &str, images: &mut Assets<Image>) -> Option<&DynamicOrgan> {
        let folder = self.registry.plant_dir(id)?;
        let plant = self.registry.by_id(id)?;
        let leaf_file = plant.surface.leaf_texture.as_deref().unwrap_or("leaf.png");
        let bark_file = plant.surface.bark_texture.as_deref().unwrap_or("bark.png");
        let leaf_path = folder.join(leaf_file);
        let bark_path = folder.join(bark_file);
        let trunk_path = plant.surface.trunk_model.as_deref().map(|f| folder.join(f));

        let leaf_mtime = fs::metadata(&leaf_path).and_then(|m| m.modified()).ok();
        let bark_mtime = fs::metadata(&bark_path).and_then(|m| m.modified()).ok();
        let trunk_mtime = trunk_path.as_deref().and_then(|p| fs::metadata(p).and_then(|m| m.modified()).ok());

        if leaf_mtime.is_none() && bark_mtime.is_none() && trunk_mtime.is_none() {
            self.organs.remove(id);
            return None;
        }

        let needs_reload = match self.organs.get(id) {
            Some(existing) => {
                existing.leaf_mtime != leaf_mtime
                    || existing.bark_mtime != bark_mtime
                    || existing.trunk_mtime != trunk_mtime
            }
            None => true,
        };

        if needs_reload {
            let mut view = OrganView {
                blade: [0.0, 1.0],
                area: 0.42,
                half: 0.36,
                leaf_u: 0.90,
                patch_u: 0.95,
                leaf_mean: plant.surface.leaf_tint,
                bark_mean: plant.surface.bark_tint,
                has_bark: false,
            };
            let mut leaf_handle = None;
            let mut leaf_normal_handle = None;
            let mut bark_handle = None;
            let mut trunk_model = None;

            if leaf_mtime.is_some() {
                if let Ok(bytes) = fs::read(&leaf_path) {
                    if let Some((mut img, metrics)) = decode_and_analyze_leaf(&bytes, plant.surface.leaf_tint) {
                        view.blade = metrics.blade;
                        view.area = metrics.area;
                        view.half = metrics.half;
                        view.leaf_u = metrics.leaf_u;
                        view.patch_u = metrics.patch_u;
                        view.leaf_mean = metrics.leaf_mean;
                        let nrm = img.data.as_ref().map(|px| {
                            super::paper_leaf::normal_map_from_rgba(
                                img.texture_descriptor.size.width as usize,
                                img.texture_descriptor.size.height as usize,
                                px,
                                3.4,
                            )
                        });
                        super::textures::finish_card(&mut img);
                        leaf_handle = Some(images.add(img));
                        leaf_normal_handle = nrm.map(|n| images.add(n));
                    }
                }
            }
            if bark_mtime.is_some() {
                if let Ok(bytes) = fs::read(&bark_path) {
                    if let Some((img, mean)) = decode_bark(&bytes, plant.surface.bark_tint) {
                        view.bark_mean = mean;
                        view.has_bark = true;
                        bark_handle = Some(images.add(img));
                    }
                }
            }

            if trunk_mtime.is_some() {
                if let Some(tp) = trunk_path.as_deref() {
                    trunk_model = super::glb_trunk::load_trunk_glb(tp, images);
                }
            }

            self.generation += 1;
            self.organs.insert(
                id.to_string(),
                DynamicOrgan {
                    view,
                    leaf_handle,
                    leaf_normal_handle,
                    bark_handle,
                    trunk_model,
                    leaf_mtime,
                    bark_mtime,
                    trunk_mtime,
                    generation: self.generation,
                },
            );
        }

        self.organs.get(id)
    }

    /// Force reload of a specific plant's textures on next check.
    pub fn invalidate(&mut self, id: &str) {
        self.organs.remove(id);
        self.generation += 1;
    }
}

struct LeafMetrics {
    blade: [f32; 2],
    area: f32,
    half: f32,
    leaf_u: f32,
    patch_u: f32,
    leaf_mean: [f32; 3],
}

fn decode_image_bytes(bytes: &[u8], ext_hint: &str) -> Option<(u32, u32, Vec<u8>)> {
    let ext = match ext_hint.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "jpg",
        _ => "png",
    };
    let img = Image::from_buffer(
        bytes,
        ImageType::Extension(ext),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .ok()?;
    let rgba = img.convert(bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb)?;
    let w = rgba.texture_descriptor.size.width;
    let h = rgba.texture_descriptor.size.height;
    let data = rgba.data?;
    if data.len() == (w as usize) * (h as usize) * 4 {
        Some((w, h, data))
    } else {
        None
    }
}

fn decode_and_analyze_leaf(bytes: &[u8], fallback_mean: [f32; 3]) -> Option<(Image, LeafMetrics)> {
    let (w, h, data) = decode_image_bytes(bytes, "png")?;
    let (w_us, h_us) = (w as usize, h as usize);
    // Check if the right edge already has a white patch strip (width >= 48 and right 6% opaque white).
    let mut has_patch = false;
    let patch_start = (w_us * 92) / 100;
    if w_us >= 48 && patch_start < w_us {
        let mid_y = h_us / 2;
        let idx = (mid_y * w_us + (w_us - 2)) * 4;
        if data[idx + 3] > 240 && data[idx] > 235 && data[idx + 1] > 235 && data[idx + 2] > 235 {
            has_patch = true;
        }
    }

    let (final_w, final_h, final_rgba, leaf_u, patch_u) = if has_patch {
        let lu = patch_start as f32 / w_us as f32;
        let pu = ((patch_start + w_us) as f32 * 0.5) / w_us as f32;
        (w, h, data, lu.clamp(0.75, 0.96), pu.clamp(0.90, 0.99))
    } else {
        // Append a clean 12px white patch strip on the right so petiole_tube samples solid white.
        let pad = (w / 10).clamp(10, 24);
        let nw = w + pad;
        let mut out = vec![0u8; (nw as usize) * h_us * 4];
        for y in 0..h_us {
            let src_row = &data[y * w_us * 4..(y + 1) * w_us * 4];
            let dst_row = &mut out[y * (nw as usize) * 4..(y * (nw as usize) + w_us) * 4];
            dst_row.copy_from_slice(src_row);
            for x in w_us..(nw as usize) {
                let p = (y * (nw as usize) + x) * 4;
                out[p] = 255;
                out[p + 1] = 255;
                out[p + 2] = 255;
                out[p + 3] = 255;
            }
        }
        let lu = w as f32 / nw as f32;
        let pu = (w as f32 + pad as f32 * 0.5) / nw as f32;
        (nw, h, out, lu, pu)
    };

    // Measure opaque leaf pixels inside the leaf region (0..leaf_u).
    let leaf_w = ((final_w as f32) * leaf_u) as usize;
    let mut sum = [0.0f64; 3];
    let mut count = 0u64;
    let mut min_y = final_h as usize;
    let mut max_y = 0usize;
    let mut min_x = leaf_w;
    let mut max_x = 0usize;
    for y in 0..(final_h as usize) {
        for x in 0..leaf_w {
            let i = (y * (final_w as usize) + x) * 4;
            if final_rgba[i + 3] > 128 {
                sum[0] += final_rgba[i] as f64 / 255.0;
                sum[1] += final_rgba[i + 1] as f64 / 255.0;
                sum[2] += final_rgba[i + 2] as f64 / 255.0;
                count += 1;
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                min_x = min_x.min(x);
                max_x = max_x.max(x);
            }
        }
    }
    let leaf_mean = if count > 16 {
        [(sum[0] / count as f64) as f32, (sum[1] / count as f64) as f32, (sum[2] / count as f64) as f32]
    } else {
        fallback_mean
    };
    let span_y = (max_y.saturating_sub(min_y) + 1).max(1) as f32;
    let span_x = (max_x.saturating_sub(min_x) + 1).max(1) as f32;
    let area = (count as f32 / (span_y * span_y)).clamp(0.10, 1.40);
    let half = (0.5 * (leaf_w as f32 / final_h.max(1) as f32)).max(span_x / (2.0 * span_y)).clamp(0.15, 0.95);

    let img = Image::new(
        bevy::render::render_resource::Extent3d { width: final_w, height: final_h, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        final_rgba,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    Some((
        img,
        LeafMetrics {
            blade: [0.0, 1.0],
            area,
            half,
            leaf_u,
            patch_u,
            leaf_mean,
        },
    ))
}

fn decode_bark(bytes: &[u8], fallback_mean: [f32; 3]) -> Option<(Image, [f32; 3])> {
    let (w, h, data) = decode_image_bytes(bytes, "png")?;
    let mut sum = [0.0f64; 3];
    let mut count = 0u64;
    for chunk in data.chunks_exact(4) {
        if chunk[3] > 128 {
            sum[0] += chunk[0] as f64 / 255.0;
            sum[1] += chunk[1] as f64 / 255.0;
            sum[2] += chunk[2] as f64 / 255.0;
            count += 1;
        }
    }
    let mean = if count > 16 {
        [(sum[0] / count as f64) as f32, (sum[1] / count as f64) as f32, (sum[2] / count as f64) as f32]
    } else {
        fallback_mean
    };
    let mut img = Image::new(
        bevy::render::render_resource::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..default()
    });
    Some((img, mean))
}

/// Import an external leaf PNG or JPG, automatically remove solid/paper backgrounds if opaque,
/// crop tightly to the leaf, append the white patch strip, and write a clean cutout PNG to `dest`.
pub fn import_and_cutout_leaf(src: &Path, dest: &Path) -> Result<(), String> {
    let bytes = fs::read(src).map_err(|e| format!("could not read {}: {e}", src.display()))?;
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("png");
    let (w, h, mut rgba) = decode_image_bytes(&bytes, ext).ok_or_else(|| "unsupported image format (use PNG or JPG)".to_string())?;
    let (w_us, h_us) = (w as usize, h as usize);

    // Check if the image already has meaningful transparency.
    let transparent_px = rgba.chunks_exact(4).filter(|p| p[3] < 200).count();
    let already_cut = transparent_px * 20 > w_us * h_us;

    if !already_cut {
        // Sample border pixels to find the background paper colour.
        let mut bg = [0.0f64; 3];
        let mut n = 0.0f64;
        for x in 0..w_us {
            for y in [0, h_us.saturating_sub(1)] {
                let i = (y * w_us + x) * 4;
                bg[0] += rgba[i] as f64;
                bg[1] += rgba[i + 1] as f64;
                bg[2] += rgba[i + 2] as f64;
                n += 1.0;
            }
        }
        let bg = [(bg[0] / n) as f32, (bg[1] / n) as f32, (bg[2] / n) as f32];
        // Flood-fill from borders so interior pale highlights/veins stay opaque.
        let mut visited = vec![false; w_us * h_us];
        let mut stack: Vec<(usize, usize)> = Vec::with_capacity(w_us * 2 + h_us * 2);
        let is_bg = |x: usize, y: usize, buf: &[u8]| -> bool {
            let i = (y * w_us + x) * 4;
            let dr = buf[i] as f32 - bg[0];
            let dg = buf[i + 1] as f32 - bg[1];
            let db = buf[i + 2] as f32 - bg[2];
            (dr * dr + dg * dg + db * db).sqrt() < 46.0
        };
        for x in 0..w_us {
            for y in [0, h_us.saturating_sub(1)] {
                if is_bg(x, y, &rgba) && !visited[y * w_us + x] {
                    visited[y * w_us + x] = true;
                    stack.push((x, y));
                }
            }
        }
        for y in 0..h_us {
            for x in [0, w_us.saturating_sub(1)] {
                if is_bg(x, y, &rgba) && !visited[y * w_us + x] {
                    visited[y * w_us + x] = true;
                    stack.push((x, y));
                }
            }
        }
        while let Some((x, y)) = stack.pop() {
            rgba[(y * w_us + x) * 4 + 3] = 0;
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < w_us && ny < h_us && !visited[ny * w_us + nx] && is_bg(nx, ny, &rgba) {
                    visited[ny * w_us + nx] = true;
                    stack.push((nx, ny));
                }
            }
        }
    }

    // Tight bounding box around opaque leaf pixels.
    let (mut x0, mut y0, mut x1, mut y1) = (w_us, h_us, 0usize, 0usize);
    for y in 0..h_us {
        for x in 0..w_us {
            if rgba[(y * w_us + x) * 4 + 3] > 32 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return Err("no visible leaf pixels remained after background removal".to_string());
    }
    let cw = (x1 - x0 + 1).max(1);
    let ch = (y1 - y0 + 1).max(1);
    // Downscale cleanly if huge (max 384px on the longest side) so GPU memory stays compact.
    let scale = (384.0 / (cw.max(ch) as f32)).min(1.0);
    let tw = ((cw as f32 * scale).round() as usize).max(16);
    let th = ((ch as f32 * scale).round() as usize).max(16);
    let patch_w = (tw / 10).clamp(12, 24);
    let out_w = tw + patch_w;
    let mut out = vec![0u8; out_w * th * 4];
    for y in 0..th {
        let sy = y0 + ((y as f32 / th as f32) * ch as f32).min((ch - 1) as f32) as usize;
        for x in 0..tw {
            let sx = x0 + ((x as f32 / tw as f32) * cw as f32).min((cw - 1) as f32) as usize;
            let si = (sy * w_us + sx) * 4;
            let di = (y * out_w + x) * 4;
            out[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
        }
        for x in tw..out_w {
            let di = (y * out_w + x) * 4;
            out[di] = 255;
            out[di + 1] = 255;
            out[di + 2] = 255;
            out[di + 3] = 255;
        }
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
    }
    let png = encode_png_rgba(out_w as u32, th as u32, &out)?;
    fs::write(dest, png).map_err(|e| format!("write leaf.png: {e}"))
}

/// Import an external bark PNG or JPG, resize to 256×256 tileable RGBA, and save to `dest`.
pub fn import_bark(src: &Path, dest: &Path) -> Result<(), String> {
    let bytes = fs::read(src).map_err(|e| format!("could not read {}: {e}", src.display()))?;
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("png");
    let (w, h, rgba) = decode_image_bytes(&bytes, ext).ok_or_else(|| "unsupported image format (use PNG or JPG)".to_string())?;
    let (w_us, h_us) = (w as usize, h as usize);
    let side = 256usize;
    let mut out = vec![255u8; side * side * 4];
    for y in 0..side {
        let sy = ((y as f32 / side as f32) * h_us as f32).min((h_us - 1) as f32) as usize;
        for x in 0..side {
            let sx = ((x as f32 / side as f32) * w_us as f32).min((w_us - 1) as f32) as usize;
            let si = (sy * w_us + sx) * 4;
            let di = (y * side + x) * 4;
            out[di] = rgba[si];
            out[di + 1] = rgba[si + 1];
            out[di + 2] = rgba[si + 2];
            out[di + 3] = 255;
        }
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
    }
    let png = encode_png_rgba(side as u32, side as u32, &out)?;
    fs::write(dest, png).map_err(|e| format!("write bark.png: {e}"))
}

/// Generate a procedural paper-craft botanical leaf PNG (clean ovate-acuminate cutout with
/// raised tapered midrib, arched pinnate lateral veins + crease shadows, inter-vein paper-fold
/// facets, and fibrous matte paper grain, plus the white patch strip) matching `morph` and
/// `surface`, ready to use immediately or paint over externally.
pub fn generate_leaf_png(morph: &Morphology, surface: &SurfaceStyle, dest: &Path) -> Result<(), String> {
    let leaf_w = 224usize;
    let patch_w = 24usize;
    let w = leaf_w + patch_w;
    let h = 256usize;
    let mut rgba = vec![0u8; w * h * 4];
    let base = surface.leaf_tint;
    let width_scale = (0.44 + (morph.leaf_width - 0.35) * 0.36).clamp(0.24, 0.94);

    for y in 0..h {
        // v = 0 at base (bottom), 1 at tip (top).
        let v = 1.0 - (y as f32 / (h - 1) as f32);
        // Clean ovate-acuminate paper-cut silhouette: full belly below middle, graceful pointed tip.
        let half_w = if v < 0.08 {
            // Short tapered petiole stem into the blade base.
            let pt = (v / 0.08).clamp(0.0, 1.0);
            (0.032 + 0.025 * pt * pt).min(0.95)
        } else {
            let bv = ((v - 0.08) / 0.90).clamp(0.0, 1.0);
            let belly = (bv * std::f32::consts::PI).sin().max(0.0).powf(0.76) * (1.14 - 0.32 * bv);
            // Subtle acuminate drip-tip taper near the apex.
            let tip_taper = if bv > 0.78 {
                let u_tip = ((bv - 0.78) / 0.22).clamp(0.0, 1.0);
                1.0 - 0.28 * u_tip * u_tip
            } else {
                1.0
            };
            (belly * tip_taper * width_scale).clamp(0.0, 0.95)
        };

        for x in 0..leaf_w {
            let u = (x as f32 / (leaf_w - 1) as f32) * 2.0 - 1.0;
            let au = u.abs();
            if au <= half_w && v > 0.015 && v < 0.985 {
                let s_norm = if half_w > 1e-4 { (u / half_w).clamp(-1.0, 1.0) } else { 0.0 };
                let bv = ((v - 0.08) / 0.90).clamp(0.0, 1.0);
                let smp = super::paper_leaf::sample_paper_leaf(s_norm, bv);
                // Crisp directional paper-fold lighting + subtle edge darkening.
                let edge_shade = 0.88 + 0.12 * (1.0 - (au / half_w.max(0.01)).powf(2.4));
                let light = (smp.ao * smp.grain * edge_shade).clamp(0.58, 1.18);
                // Raised paper-strip veins read slightly paler/warmer than the deep leaf blade.
                let r = ((base[0] * light + smp.vein * 0.14).clamp(0.0, 1.0) * 255.0) as u8;
                let g = ((base[1] * light + smp.vein * 0.16).clamp(0.0, 1.0) * 255.0) as u8;
                let b = ((base[2] * light + smp.vein * 0.07).clamp(0.0, 1.0) * 255.0) as u8;
                let i = (y * w + x) * 4;
                rgba[i] = r;
                rgba[i + 1] = g;
                rgba[i + 2] = b;
                rgba[i + 3] = 255;
            }
        }
        // White patch strip on the right.
        for x in leaf_w..w {
            let i = (y * w + x) * 4;
            rgba[i] = 255;
            rgba[i + 1] = 255;
            rgba[i + 2] = 255;
            rgba[i + 3] = 255;
        }
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
    }
    let png = encode_png_rgba(w as u32, h as u32, &rgba)?;
    fs::write(dest, png).map_err(|e| format!("write leaf.png: {e}"))
}

/// Generate a procedural tileable bark PNG matching `morph.vector_kind` and `surface.bark_tint`.
pub fn generate_bark_png(morph: &Morphology, surface: &SurfaceStyle, dest: &Path) -> Result<(), String> {
    let side = 256usize;
    let mut rgba = vec![255u8; side * side * 4];
    let base = surface.bark_tint;
    for y in 0..side {
        let fy = y as f32 / side as f32 * std::f32::consts::TAU;
        for x in 0..side {
            let fx = x as f32 / side as f32 * std::f32::consts::TAU;
            let pattern = match morph.vector_kind {
                VectorKind::Woody => {
                    let ridge = (fx * 9.0 + (fy * 2.0).sin() * 1.1).sin() * 0.5 + 0.5;
                    let crack = (fx * 19.0 + fy * 3.0).cos() * 0.12;
                    0.74 + ridge * 0.36 + crack
                }
                VectorKind::Fibrous => {
                    // Horizontal ringed leaf-scar banding.
                    let ring = (fy * 12.0).sin() * 0.16;
                    let fiber = (fx * 24.0).sin() * 0.06;
                    0.92 + ring + fiber
                }
                VectorKind::Succulent => {
                    // Fluted vertical ribs with waxy sheen.
                    let rib = (fx * 6.0).cos() * 0.18;
                    0.94 + rib
                }
                VectorKind::GreenStem => {
                    // Smooth herbaceous stem with fine striations.
                    0.96 + (fx * 14.0).sin() * 0.06 + (fy * 4.0).cos() * 0.04
                }
            };
            let i = (y * side + x) * 4;
            rgba[i] = ((base[0] * pattern).clamp(0.0, 1.0) * 255.0) as u8;
            rgba[i + 1] = ((base[1] * pattern).clamp(0.0, 1.0) * 255.0) as u8;
            rgba[i + 2] = ((base[2] * pattern).clamp(0.0, 1.0) * 255.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
    }
    let png = encode_png_rgba(side as u32, side as u32, &rgba)?;
    fs::write(dest, png).map_err(|e| format!("write bark.png: {e}"))
}

/// Pure-Rust RGBA8 PNG encoder using `flate2` (zero extra crate dependencies).
pub fn encode_png_rgba(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        return Err("RGBA buffer length mismatch".to_string());
    }
    let mut raw = Vec::with_capacity((h as usize) * ((w as usize) * 4 + 1));
    for y in 0..(h as usize) {
        raw.push(0u8); // filter type 0 (None)
        let row = &rgba[y * (w as usize) * 4..(y + 1) * (w as usize) * 4];
        raw.extend_from_slice(row);
    }
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&raw).map_err(|e| format!("zlib write: {e}"))?;
    let idat = enc.finish().map_err(|e| format!("zlib finish: {e}"))?;

    let mut out = Vec::with_capacity(64 + idat.len());
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]); // PNG signature
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &idat);
    write_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = 0xFFFF_FFFFu32;
    for &b in kind.iter().chain(data.iter()) {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if (crc & 1) != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    out.extend_from_slice(&(!crc).to_be_bytes());
}

/// Open a native file dialog to pick a PNG or JPG image (Windows `GetOpenFileNameW`).
#[cfg(windows)]
pub fn pick_image_file(title: &str) -> Option<PathBuf> {
    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut core::ffi::c_void,
        h_instance: *mut core::ffi::c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: usize,
        lpfn_hook: usize,
        lp_template_name: *const u16,
        pv_reserved: *mut core::ffi::c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }
    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }
    let filter: Vec<u16> = "Images (*.png;*.jpg;*.jpeg)\0*.png;*.jpg;*.jpeg\0All files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buf = vec![0u16; 4096];
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: core::ptr::null_mut(),
        h_instance: core::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: core::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: buf.as_mut_ptr(),
        n_max_file: buf.len() as u32,
        lpstr_file_title: core::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: core::ptr::null(),
        lpstr_title: title_w.as_ptr(),
        flags: 0x0008_0000 | 0x0000_1000 | 0x0000_0008, // OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: core::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: core::ptr::null(),
        pv_reserved: core::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
}

#[cfg(not(windows))]
pub fn pick_image_file(_title: &str) -> Option<PathBuf> {
    None
}

/// Open a folder in the OS file manager (Windows Explorer).
pub fn open_folder(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
}

/// Copy plain text to the Windows clipboard (supports Franz's copy/paste rule).
#[cfg(windows)]
pub fn clipboard_set(text: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut core::ffi::c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(fmt: u32, hmem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut core::ffi::c_void;
        fn GlobalLock(hmem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn GlobalUnlock(hmem: *mut core::ffi::c_void) -> i32;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    unsafe {
        if OpenClipboard(core::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if !ptr.is_null() {
            core::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            GlobalUnlock(hmem);
            SetClipboardData(CF_UNICODETEXT, hmem);
        }
        CloseClipboard();
        true
    }
}

#[cfg(not(windows))]
pub fn clipboard_set(_text: &str) -> bool {
    false
}

/// Read plain text from the Windows clipboard.
#[cfg(windows)]
pub fn clipboard_get() -> Option<String> {
    const CF_UNICODETEXT: u32 = 13;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut core::ffi::c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(fmt: u32) -> *mut core::ffi::c_void;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalLock(hmem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn GlobalUnlock(hmem: *mut core::ffi::c_void) -> i32;
    }
    unsafe {
        if OpenClipboard(core::ptr::null_mut()) == 0 {
            return None;
        }
        let hmem = GetClipboardData(CF_UNICODETEXT);
        if hmem.is_null() {
            CloseClipboard();
            return None;
        }
        let ptr = GlobalLock(hmem) as *const u16;
        let out = if ptr.is_null() {
            None
        } else {
            let mut len = 0usize;
            while len < 65_536 && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = core::slice::from_raw_parts(ptr, len);
            let s = String::from_utf16_lossy(slice);
            GlobalUnlock(hmem);
            Some(s)
        };
        CloseClipboard();
        out
    }
}

#[cfg(not(windows))]
pub fn clipboard_get() -> Option<String> {
    None
}

/// Ensure a custom plant's folder exists and return its path.
pub fn ensure_plant_folder(reg: &CustomRegistry, plant: &CustomPlant) -> Option<PathBuf> {
    let dir = reg.plant_dir(&plant.id)?;
    let _ = fs::create_dir_all(&dir);
    Some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_leaf_and_bark_pngs_encode_and_decode_cleanly() {
        let dir = std::env::temp_dir().join(format!("phloem_tex_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let leaf = dir.join("leaf.png");
        let bark = dir.join("bark.png");
        let m = Morphology::default();
        let s = SurfaceStyle::default();
        generate_leaf_png(&m, &s, &leaf).unwrap();
        generate_bark_png(&m, &s, &bark).unwrap();

        let lbytes = fs::read(&leaf).unwrap();
        let (_, metrics) = decode_and_analyze_leaf(&lbytes, s.leaf_tint).expect("decode leaf");
        assert!(metrics.area > 0.1 && metrics.half > 0.15 && metrics.leaf_u > 0.8);

        let bbytes = fs::read(&bark).unwrap();
        let (_, mean) = decode_bark(&bbytes, s.bark_tint).expect("decode bark");
        assert!(mean[0] > 0.1 && mean[1] > 0.1);
        let _ = fs::remove_dir_all(&dir);
    }
}
