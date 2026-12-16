//! Minimal pure-Rust glTF 2.0 (`.glb`) trunk loader for custom plants.
//!
//! Loads a rendered 3D trunk model directly from `plants/<id>/trunk.glb` (outside Bevy's
//! `assets/` directory), grounds its base at `y = 0`, normalizes its height to `1.0` unit,
//! extracts embedded base-color and normal textures with matte paper-diorama PBR defaults,
//! and automatically detects outer branch-tip anchors (`TwigAnchor`) so procedural
//! paper-craft leaves attach directly onto the trunk's real twigs.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// One automatically detected branch-tip / twig anchor on a normalized (height = 1.0) trunk mesh.
#[derive(Clone, Copy, Debug)]
pub struct TwigAnchor {
    /// Position in normalized trunk space (`y` in `0.0..1.0`, grounded at `y = 0`).
    pub pos: Vec3,
    /// Outward/upward branch direction for orienting leaf sprays.
    pub dir: Vec3,
}

/// Loaded GPU mesh, textures, and twig anchors for a custom `trunk.glb`.
#[derive(Clone, Debug)]
pub struct LoadedTrunk {
    pub mesh: Mesh,
    pub base_color_texture: Option<Handle<Image>>,
    pub normal_map_texture: Option<Handle<Image>>,
    pub twigs: Vec<TwigAnchor>,
}

/// Parse a `.glb` file from disk into a normalized `LoadedTrunk`.
pub fn load_trunk_glb(path: &Path, images: &mut Assets<Image>) -> Option<LoadedTrunk> {
    let bytes = fs::read(path).ok()?;
    parse_trunk_glb(&bytes, images)
}

/// Parse raw `.glb` bytes into a normalized `LoadedTrunk`.
pub fn parse_trunk_glb(bytes: &[u8], images: &mut Assets<Image>) -> Option<LoadedTrunk> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return None;
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
    if version != 2 {
        return None;
    }

    let mut off = 12usize;
    let mut gltf: Option<Value> = None;
    let mut bin: &[u8] = &[];
    while off + 8 <= bytes.len() {
        let chunk_len = u32::from_le_bytes(bytes[off..off + 4].try_into().ok()?) as usize;
        let chunk_type = &bytes[off + 4..off + 8];
        off += 8;
        if off + chunk_len > bytes.len() {
            break;
        }
        let chunk = &bytes[off..off + chunk_len];
        off += chunk_len;
        if chunk_type == b"JSON" {
            gltf = serde_json::from_slice(chunk).ok();
        } else if chunk_type == b"BIN\0" {
            bin = chunk;
        }
    }

    let gltf = gltf?;
    let prim = gltf.get("meshes")?.get(0)?.get("primitives")?.get(0)?;
    let attrs = prim.get("attributes")?;

    let pos_idx = attrs.get("POSITION")?.as_u64()? as usize;
    let raw_pos = read_vec3_accessor(&gltf, bin, pos_idx)?;
    if raw_pos.is_empty() {
        return None;
    }

    // Compute bounds and normalize: grounded at y = 0, centered horizontally, height = 1.0.
    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    for p in &raw_pos {
        let v = Vec3::from_array(*p);
        min_p = min_p.min(v);
        max_p = max_p.max(v);
    }
    let height = (max_p.y - min_p.y).max(1e-4);
    let cx = (min_p.x + max_p.x) * 0.5;
    let cz = (min_p.z + max_p.z) * 0.5;
    let scale = 1.0 / height;

    let pos: Vec<[f32; 3]> = raw_pos
        .iter()
        .map(|p| [(p[0] - cx) * scale, (p[1] - min_p.y) * scale, (p[2] - cz) * scale])
        .collect();

    let norm = attrs
        .get("NORMAL")
        .and_then(|v| v.as_u64())
        .and_then(|i| read_vec3_accessor(&gltf, bin, i as usize))
        .filter(|n| n.len() == pos.len())
        .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; pos.len()]);

    let uv = attrs
        .get("TEXCOORD_0")
        .and_then(|v| v.as_u64())
        .and_then(|i| read_vec2_accessor(&gltf, bin, i as usize))
        .filter(|u| u.len() == pos.len())
        .unwrap_or_else(|| vec![[0.0, 0.0]; pos.len()]);

    let tan = attrs
        .get("TANGENT")
        .and_then(|v| v.as_u64())
        .and_then(|i| read_vec4_accessor(&gltf, bin, i as usize))
        .filter(|t| t.len() == pos.len());

    let indices = prim
        .get("indices")
        .and_then(|v| v.as_u64())
        .and_then(|i| read_indices_accessor(&gltf, bin, i as usize));

    // Automatically detect and strip artificial circular dirt/rock pedestals (common in
    // image-to-3D GLB outputs) so the tree's real root flare emerges cleanly from the soil.
    let (pos, indices) = strip_pedestal_base(pos, indices);

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, norm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    if let Some(t) = tan {
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, t);
    }
    if let Some(idx) = indices {
        mesh.insert_indices(Indices::U32(idx));
    }

    // Extract embedded base-color and normal textures from the first material.
    let mut base_color_texture = None;
    let mut normal_map_texture = None;
    if let Some(mat) = gltf.get("materials").and_then(|m| m.get(0)) {
        if let Some(tex_idx) = mat
            .get("pbrMetallicRoughness")
            .and_then(|p| p.get("baseColorTexture"))
            .and_then(|t| t.get("index"))
            .and_then(|i| i.as_u64())
        {
            if let Some(mut img) = decode_gltf_texture(&gltf, bin, tex_idx as usize, true) {
                super::textures::finish_card(&mut img);
                base_color_texture = Some(images.add(img));
            }
        }
        if let Some(tex_idx) = mat
            .get("normalTexture")
            .and_then(|t| t.get("index"))
            .and_then(|i| i.as_u64())
        {
            if let Some(img) = decode_gltf_texture(&gltf, bin, tex_idx as usize, false) {
                normal_map_texture = Some(images.add(img));
            }
        }
    }

    let twigs = extract_twig_anchors(&pos);

    Some(LoadedTrunk {
        mesh,
        base_color_texture,
        normal_map_texture,
        twigs,
    })
}

/// Detect and remove an artificial circular dirt/rock pedestal plinth at the bottom of a
/// normalized (height = 1.0) 3D trunk mesh, then tuck the real root collar cleanly into `y = 0`
/// and re-normalize the remaining tree height to `1.0`.
fn strip_pedestal_base(mut pos: Vec<[f32; 3]>, indices: Option<Vec<u32>>) -> (Vec<[f32; 3]>, Option<Vec<u32>>) {
    const BANDS: usize = 16; // 0.00..0.32 in 0.02 height bands
    let mut band_r: [Vec<f32>; BANDS] = std::array::from_fn(|_| Vec::new());
    for p in &pos {
        if p[1] >= 0.0 && p[1] < 0.32 {
            let b = ((p[1] / 0.02) as usize).min(BANDS - 1);
            band_r[b].push((p[0] * p[0] + p[2] * p[2]).sqrt());
        }
    }
    let percentile = |v: &mut Vec<f32>, q: f32| -> f32 {
        if v.is_empty() {
            return 0.0;
        }
        v.sort_by(|a, b| a.total_cmp(b));
        let idx = ((v.len() - 1) as f32 * q).round() as usize;
        v[idx]
    };

    // Find the clean trunk waist in y = 0.18..0.30 (bands 9..15).
    let mut waist_r = f32::INFINITY;
    let mut waist_n = usize::MAX;
    for b in 9..15 {
        if band_r[b].len() >= 12 {
            let med = percentile(&mut band_r[b], 0.50);
            if med > 0.01 && med < waist_r {
                waist_r = med;
                waist_n = band_r[b].len();
            }
        }
    }
    if !waist_r.is_finite() {
        return (pos, indices);
    }

    // Check whether the bottom bands (y = 0.00..0.14) form a wide, dense pedestal puck.
    let mut bottom_max_p90 = 0.0f32;
    let mut bottom_max_n = 0usize;
    for b in 0..7 {
        if !band_r[b].is_empty() {
            bottom_max_p90 = bottom_max_p90.max(percentile(&mut band_r[b], 0.90));
            bottom_max_n = bottom_max_n.max(band_r[b].len());
        }
    }
    if bottom_max_p90 <= waist_r * 2.2 || bottom_max_n <= waist_n.saturating_mul(3) {
        return (pos, indices);
    }

    // Walk up from the bottom to find where the wide pedestal ends and the real root flare begins.
    let mut cut_y = 0.14f32;
    for b in 3..11 {
        let p90 = percentile(&mut band_r[b], 0.90);
        let n = band_r[b].len();
        // Once the wide dirt rim drops below ~2.6x waist radius (or vertex density falls off sharply),
        // we are on the real tapered root flare.
        if p90 <= waist_r * 2.65 && n <= bottom_max_n / 3 {
            cut_y = (b as f32) * 0.02;
            break;
        }
        cut_y = ((b + 1) as f32) * 0.02;
    }
    cut_y = cut_y.clamp(0.10, 0.20);

    // Filter out pedestal triangles (all 3 vertices below cut_y, or centroid below cut_y and wide).
    let filtered_indices = indices.map(|idx| {
        let mut kept = Vec::with_capacity(idx.len());
        for tri in idx.chunks_exact(3) {
            let (a, b, c) = (pos[tri[0] as usize], pos[tri[1] as usize], pos[tri[2] as usize]);
            let cy = (a[1] + b[1] + c[1]) / 3.0;
            let max_y = a[1].max(b[1]).max(c[1]);
            let cx = (a[0] + b[0] + c[0]) / 3.0;
            let cz = (a[2] + b[2] + c[2]) / 3.0;
            let cr = (cx * cx + cz * cz).sqrt();
            // Drop any triangle belonging to the dirt pedestal below the root collar.
            if max_y < cut_y || (cy < cut_y && cr > waist_r * 1.45) {
                continue;
            }
            kept.extend_from_slice(tri);
        }
        kept
    });

    // Re-ground the remaining root collar slightly into the soil (-0.015) and re-normalize height to 1.0.
    let new_h = (1.0 - cut_y).max(0.2);
    let sink = 0.015;
    for p in &mut pos {
        p[0] /= new_h;
        p[1] = (p[1] - cut_y) / new_h - sink;
        p[2] /= new_h;
    }

    (pos, filtered_indices)
}

/// Automatically find well-spaced outer/upper branch-tip anchors on a normalized trunk mesh.
fn extract_twig_anchors(pos: &[[f32; 3]]) -> Vec<TwigAnchor> {
    // Score crown vertices (above the lower trunk waist) by how far outward/upward they reach.
    let mut candidates: Vec<(f32, Vec3)> = pos
        .iter()
        .filter_map(|p| {
            let v = Vec3::from_array(*p);
            if v.y < 0.36 {
                return None;
            }
            let r = (v.x * v.x + v.z * v.z).sqrt();
            // Favor outer branch tips and upper crown twigs over inner trunk junctions.
            if r < 0.06 && v.y < 0.82 {
                return None;
            }
            let score = r * 1.15 + v.y * 0.72;
            Some((score, v))
        })
        .collect();

    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));

    let min_dist_sq = 0.072f32 * 0.072f32;
    let max_twigs = 88usize;
    let mut chosen: Vec<TwigAnchor> = Vec::with_capacity(max_twigs);
    let crown_center = Vec3::new(0.0, 0.52, 0.0);

    for &(_, v) in &candidates {
        if chosen.len() >= max_twigs {
            break;
        }
        if chosen.iter().any(|t| t.pos.distance_squared(v) < min_dist_sq) {
            continue;
        }
        let radial = Vec3::new(v.x, (v.y - crown_center.y) * 0.65 + 0.18, v.z);
        let dir = radial.normalize_or(Vec3::Y);
        chosen.push(TwigAnchor { pos: v, dir });
    }

    chosen
}

fn accessor_slice<'a>(gltf: &Value, bin: &'a [u8], acc_idx: usize) -> Option<(&'a [u8], usize, u64)> {
    let acc = gltf.get("accessors")?.get(acc_idx)?;
    let bv_idx = acc.get("bufferView")?.as_u64()? as usize;
    let bv = gltf.get("bufferViews")?.get(bv_idx)?;
    let offset = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize
        + acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let count = acc.get("count")?.as_u64()? as usize;
    let comp = acc.get("componentType")?.as_u64()?;
    if offset > bin.len() {
        return None;
    }
    Some((&bin[offset..], count, comp))
}

fn read_vec2_accessor(gltf: &Value, bin: &[u8], acc_idx: usize) -> Option<Vec<[f32; 2]>> {
    let (data, count, comp) = accessor_slice(gltf, bin, acc_idx)?;
    if comp != 5126 || data.len() < count * 8 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let b = &data[i * 8..i * 8 + 8];
        out.push([
            f32::from_le_bytes(b[0..4].try_into().ok()?),
            f32::from_le_bytes(b[4..8].try_into().ok()?),
        ]);
    }
    Some(out)
}

fn read_vec3_accessor(gltf: &Value, bin: &[u8], acc_idx: usize) -> Option<Vec<[f32; 3]>> {
    let (data, count, comp) = accessor_slice(gltf, bin, acc_idx)?;
    if comp != 5126 || data.len() < count * 12 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let b = &data[i * 12..i * 12 + 12];
        out.push([
            f32::from_le_bytes(b[0..4].try_into().ok()?),
            f32::from_le_bytes(b[4..8].try_into().ok()?),
            f32::from_le_bytes(b[8..12].try_into().ok()?),
        ]);
    }
    Some(out)
}

fn read_vec4_accessor(gltf: &Value, bin: &[u8], acc_idx: usize) -> Option<Vec<[f32; 4]>> {
    let (data, count, comp) = accessor_slice(gltf, bin, acc_idx)?;
    if comp != 5126 || data.len() < count * 16 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let b = &data[i * 16..i * 16 + 16];
        out.push([
            f32::from_le_bytes(b[0..4].try_into().ok()?),
            f32::from_le_bytes(b[4..8].try_into().ok()?),
            f32::from_le_bytes(b[8..12].try_into().ok()?),
            f32::from_le_bytes(b[12..16].try_into().ok()?),
        ]);
    }
    Some(out)
}

fn read_indices_accessor(gltf: &Value, bin: &[u8], acc_idx: usize) -> Option<Vec<u32>> {
    let (data, count, comp) = accessor_slice(gltf, bin, acc_idx)?;
    match comp {
        5123 if data.len() >= count * 2 => {
            let mut out = Vec::with_capacity(count);
            for i in 0..count {
                out.push(u16::from_le_bytes(data[i * 2..i * 2 + 2].try_into().ok()?) as u32);
            }
            Some(out)
        }
        5125 if data.len() >= count * 4 => {
            let mut out = Vec::with_capacity(count);
            for i in 0..count {
                out.push(u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().ok()?));
            }
            Some(out)
        }
        _ => None,
    }
}

fn decode_gltf_texture(gltf: &Value, bin: &[u8], tex_idx: usize, is_srgb: bool) -> Option<Image> {
    let src_idx = gltf.get("textures")?.get(tex_idx)?.get("source")?.as_u64()? as usize;
    let img_obj = gltf.get("images")?.get(src_idx)?;
    let bv_idx = img_obj.get("bufferView")?.as_u64()? as usize;
    let bv = gltf.get("bufferViews")?.get(bv_idx)?;
    let offset = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let length = bv.get("byteLength")?.as_u64()? as usize;
    if offset + length > bin.len() {
        return None;
    }
    let ext = match img_obj.get("mimeType").and_then(|m| m.as_str()).unwrap_or("image/png") {
        "image/jpeg" => "jpg",
        _ => "png",
    };
    let mut img = Image::from_buffer(
        &bin[offset..offset + length],
        ImageType::Extension(ext),
        CompressedImageFormats::NONE,
        is_srgb,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .ok()?;
    if !is_srgb {
        img.texture_descriptor.format = TextureFormat::Rgba8Unorm;
    }
    Some(img)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn cinchona_practice_trunk_glb_loads_normalizes_and_finds_twigs() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("plants/cinchona_practice/trunk.glb");
        assert!(path.exists(), "missing {}", path.display());
        let mut images = Assets::<Image>::default();
        let trunk = load_trunk_glb(&path, &mut images).expect("load cinchona trunk.glb");
        let Some(VertexAttributeValues::Float32x3(pos)) = trunk.mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("missing positions");
        };
        assert!(pos.len() > 10_000, "unexpectedly small trunk mesh: {}", pos.len());
        let max_y = pos.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!((max_y - 0.985).abs() < 0.03, "trunk top should be near 1.0 after grounding, got {max_y}");
        let Some(Indices::U32(idx)) = trunk.mesh.indices() else {
            panic!("expected u32 indices");
        };
        // Pedestal triangles should be stripped, leaving fewer triangles than the raw 14,990-tri GLB.
        assert!(idx.len() / 3 < 13_000, "expected pedestal triangles to be stripped, got {} tris", idx.len() / 3);
        assert!(trunk.base_color_texture.is_some(), "expected embedded base color texture");
        assert!(trunk.normal_map_texture.is_some(), "expected embedded normal texture");
        assert!(trunk.twigs.len() >= 40, "expected >= 40 twig anchors, got {}", trunk.twigs.len());
        assert!(trunk.twigs.iter().all(|t| t.pos.y >= 0.35), "all twigs should sit in the crown");
    }
}
