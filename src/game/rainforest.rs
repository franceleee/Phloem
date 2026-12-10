//! The rainforest look: meshes and colours for a wet tropical forest. Drawing only.
//! For now it is switched on in Gaea mode ("Rainforest look") over the usual world, to see the
//! assets in place; a real rainforest biome (its own climate and species) comes later.
//!
//! Crowns use the same unit space as the temperate ones (centre at the crown middle,
//! y -1..1, radius about 1) and are lit by vertex colour, so the species green still applies.

use super::palette::{hash01, shade};
use super::scene::{build_mesh, lin, tri};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Positions, normals, colours, and texture coordinates (only where there are leaf cards).
type Buf = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<[f32; 2]>);

fn buf() -> Buf {
    (Vec::new(), Vec::new(), Vec::new(), Vec::new())
}

fn light(h: f32, seed: u32) -> [f32; 4] {
    lin(shade(Color::WHITE, 0.68 + (h + 1.0) * 0.17 + hash01(seed, 9) * 0.08))
}

fn quad(b: &mut Buf, a: Vec3, bb: Vec3, c: Vec3, d: Vec3, ca: [f32; 4], cc: [f32; 4]) {
    tri(&mut b.0, &mut b.1, &mut b.2, a, bb, c, ca, ca, cc);
    tri(&mut b.0, &mut b.1, &mut b.2, a, c, d, ca, cc, cc);
}

fn done(b: Buf) -> Mesh {
    super::tree_shapes::with_uvs(build_mesh(b.0, b.1, b.2), b.3)
}

/// A clump of leaves (an ellipsoid), covered in paper-leaf cards like the temperate crowns.
fn blob(b: &mut Buf, c: Vec3, r: Vec3, seed: u32) {
    super::tree_shapes::leaf_cards(&mut b.0, &mut b.1, &mut b.2, &mut b.3, c, r, seed);
}

/// Lianas: thin ribbons hanging from the crown's underside, swinging out a little.
fn lianas(b: &mut Buf, n: u32, spread: f32, from_y: f32, seed: u32) {
    for k in 0..n {
        let a = hash01(k + seed, 20) * TAU;
        let r = 0.3 + hash01(k + seed, 21) * spread;
        let top = Vec3::new(a.cos() * r, from_y, a.sin() * r);
        let len = 0.9 + hash01(k + seed, 22) * 1.1;
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 0.025;
        let mut prev = top;
        let segs = 5;
        for s in 1..=segs {
            let f = s as f32 / segs as f32;
            let p = top + Vec3::new(a.cos() * f * 0.12, -len * f, a.sin() * f * 0.12) + side * (f * 9.0).sin() * 2.0;
            let c0 = light(-0.4, k * 10 + s);
            let c1 = light(-0.9, k * 10 + s);
            quad(b, prev - side, p - side, p + side, prev + side, c0, c1);
            prev = p;
        }
    }
}

/// Dipterocarp crowns, the trees that make up most of a lowland rainforest in South East Asia.
/// The tall straight bole carries the crown high up; the crown itself is broad and lumpy, made of
/// separate clumps of leaves on a few heavy limbs. Styles:
/// 0 cauliflower: a dome of many tight clumps, the common canopy tree;
/// 1 emergent umbrella: a wide, flat crown standing above the rest, lianas hanging underneath;
/// 2 layered: a few flat pads of leaves on separate limbs, with gaps of sky between them;
/// 3 young: a narrower, taller crown, worn by trees still growing up into the canopy.
pub fn dipterocarp_mesh(v: usize) -> Mesh {
    let mut b = buf();
    match v % 4 {
        0 => {
            blob(&mut b, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.6, 0.45, 0.6), 1);
            // Clumps spread over a dome: a golden-angle spiral from the rim up to the top.
            let n = 15u32;
            for k in 0..n {
                let f = (k as f32 + 0.5) / n as f32;
                let a = k as f32 * 2.39996 + hash01(k, 4) * 0.3;
                let up = f * 1.2;
                let ring = 0.72 * up.cos().max(0.25);
                let c = Vec3::new(a.cos() * ring, -0.25 + up.sin() * 0.75, a.sin() * ring);
                blob(&mut b, c, Vec3::splat(0.3 + hash01(k, 5) * 0.08) * Vec3::new(1.0, 0.85, 1.0), 20 + k);
            }
            lianas(&mut b, 4, 0.5, -0.35, 0);
        }
        1 => {
            blob(&mut b, Vec3::new(0.0, 0.3, 0.0), Vec3::new(0.62, 0.36, 0.62), 1);
            for k in 0..8u32 {
                let a = k as f32 / 8.0 * TAU + 0.2;
                let r = 0.66 + hash01(k, 1) * 0.15;
                let c = Vec3::new(a.cos() * r, 0.1 + hash01(k, 2) * 0.25, a.sin() * r);
                blob(&mut b, c, Vec3::new(0.42, 0.26, 0.42) * (0.85 + hash01(k, 3) * 0.3), 10 + k);
            }
            lianas(&mut b, 9, 0.6, -0.05, 0);
        }
        2 => {
            // A top pad and four pads lower down on their own limbs, apart from each other.
            blob(&mut b, Vec3::new(0.05, 0.55, -0.05), Vec3::new(0.5, 0.22, 0.5), 1);
            for k in 0..4u32 {
                let a = k as f32 / 4.0 * TAU + hash01(k, 6) * 0.6;
                let r = 0.62 + hash01(k, 7) * 0.12;
                let c = Vec3::new(a.cos() * r, -0.35 + hash01(k, 8) * 0.55, a.sin() * r);
                blob(&mut b, c, Vec3::new(0.4, 0.2, 0.4) * (0.9 + hash01(k, 9) * 0.25), 30 + k);
                blob(&mut b, c + Vec3::new(a.sin() * 0.22, 0.08, -a.cos() * 0.22), Vec3::new(0.26, 0.16, 0.26), 40 + k);
            }
            lianas(&mut b, 5, 0.5, -0.45, 3);
        }
        _ => {
            for (k, (y, r)) in [(-0.45, 0.55), (0.1, 0.6), (0.6, 0.42)].into_iter().enumerate() {
                blob(&mut b, Vec3::new(0.0, y, 0.0), Vec3::new(r, 0.42, r), 50 + k as u32);
            }
            for k in 0..5u32 {
                let a = k as f32 / 5.0 * TAU + hash01(k, 10) * 0.5;
                let c = Vec3::new(a.cos() * 0.5, -0.4 + hash01(k, 11) * 0.9, a.sin() * 0.5);
                blob(&mut b, c, Vec3::splat(0.3), 60 + k);
            }
        }
    }
    done(b)
}

/// One pinnate frond (palm or fern): a spine arching out and down, with leaflets zig-zagging along it.
fn frond(b: &mut Buf, root: Vec3, dir: Vec3, rise: f32, reach: f32, droop: f32, width: f32, segs: usize, seed: u32) {
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let spine = |f: f32| root + dir * (reach * f) + Vec3::Y * (rise * (f * PI * 0.8).sin() - droop * f * f);
    // A pinnate frond as on the cards: a thin rachis with many narrow, tapered leaflets in pairs,
    // longest in the middle, hanging a little below the spine.
    let pairs = segs * 3;
    let rib = light(-0.2, seed * 50);
    for s in 0..segs {
        let (f0, f1) = (s as f32 / segs as f32, (s + 1) as f32 / segs as f32);
        let (p0, p1) = (spine(f0), spine(f1));
        let w = Vec3::Y * 0.012 + side * 0.006;
        tri(&mut b.0, &mut b.1, &mut b.2, p0 - w, p1, p0 + w, rib, rib, rib);
    }
    for k in 0..pairs {
        let f = (k as f32 + 0.5) / pairs as f32;
        let p = spine(f);
        let ahead = (spine((f + 0.02).min(1.0)) - spine((f - 0.02).max(0.0))).normalize_or(dir);
        let len = width * 1.6 * (f * PI).sin().max(0.2) * (0.9 + 0.2 * hash01(seed * 97 + k as u32, 3));
        let base_c = light(p.y, seed * 50 + k as u32);
        let tip_c = light(p.y - 0.4, seed * 50 + k as u32 + 7);
        for sgn in [-1.0f32, 1.0] {
            // Each leaflet sweeps forward and droops; two triangles, broad at a third of its length.
            let out = (side * sgn * 0.85 + ahead * 0.45 - Vec3::Y * 0.35).normalize();
            let across = out.cross(Vec3::Y).normalize_or(ahead) * len * 0.09;
            let mid = p + out * len * 0.35 + across * sgn;
            let mid2 = p + out * len * 0.35 - across * sgn;
            let tip = p + out * len - Vec3::Y * len * 0.15;
            b.3.resize(b.0.len(), super::tree_shapes::LEAF_ATLAS_SOLID);
            let uv = super::tree_shapes::vein_uv;
            tri(&mut b.0, &mut b.1, &mut b.2, p, mid, tip, base_c, base_c, tip_c);
            tri(&mut b.0, &mut b.1, &mut b.2, p, tip, mid2, base_c, tip_c, base_c);
            b.3.extend([uv(0.0, 0.0), uv(0.35, sgn), uv(1.0, 0.0), uv(0.0, 0.0), uv(1.0, 0.0), uv(0.35, -sgn)]);
        }
    }
}

/// Palm: a crown of long arching fronds from one point at the top. Styles:
/// 0 the usual spreading crown; 1 oil palm: many shorter, stiffer fronds; 2 a few very long,
/// drooping fronds; 3 a tight, upright crown of young fronds.
pub fn palm_mesh(v: usize) -> Mesh {
    let mut b = buf();
    let (n, rise, reach, droop, width, young) = match v % 4 {
        0 => (10u32, 0.35, 1.05, 1.2, 0.36, 3u32),
        1 => (14, 0.3, 0.85, 0.9, 0.3, 4),
        2 => (7, 0.4, 1.2, 1.5, 0.4, 2),
        _ => (9, 0.6, 0.75, 0.6, 0.3, 5),
    };
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + hash01(k + v as u32 * 7, 1) * 0.3;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        frond(&mut b, Vec3::new(0.0, 0.35, 0.0), dir, rise + hash01(k, 2) * 0.2, reach, droop, width, 8, k);
    }
    // A few young fronds standing up in the middle.
    for k in 0..young {
        let a = k as f32 / young as f32 * TAU + 0.5;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        frond(&mut b, Vec3::new(0.0, 0.35, 0.0), dir, 0.75, 0.35, 0.2, 0.2, 4, 20 + k);
    }
    done(b)
}

/// Tree fern: many shorter, finer fronds that rise, then droop; a dense rosette. Styles: 0 the
/// usual rosette; 1 a fuller, rounder one; 2 an open one with long, nodding fronds; 3 a young,
/// upright shuttlecock.
pub fn tree_fern_mesh(v: usize) -> Mesh {
    let mut b = buf();
    let (n, rise, reach, droop) = match v % 4 {
        0 => (14u32, 0.6, 0.95, 1.1),
        1 => (18, 0.55, 0.85, 0.9),
        2 => (10, 0.7, 1.1, 1.4),
        _ => (12, 0.9, 0.7, 0.6),
    };
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + hash01(k + v as u32 * 5, 3) * 0.25;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        frond(&mut b, Vec3::new(0.0, -0.1, 0.0), dir, rise, reach, droop, 0.26, 7, 40 + k);
    }
    done(b)
}

/// Broad paddle leaf (banana or aroid): petiole, then a wide oval blade with a midrib fold.
fn paddle(b: &mut Buf, base: Vec3, dir: Vec3, len: f32, width: f32, lift: f32, seed: u32) {
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let steps = [0.0f32, 0.15, 0.35, 0.55, 0.75, 0.9, 1.0];
    let mid = |t: f32| base + dir * (len * t) + Vec3::Y * (lift * (t * PI * 0.9).sin() - 0.25 * len * t * t);
    let half = |t: f32| width * (t * PI).sin().max(0.0).powf(0.6); // sin(PI) can come out a hair below 0: powf would give NaN
    for k in 1..steps.len() {
        let (t0, t1) = (steps[k - 1], steps[k]);
        let (m0, m1) = (mid(t0), mid(t1));
        let drop = |t: f32| Vec3::Y * (-half(t) * 0.25);
        let (l0, l1) = (m0 - side * half(t0) + drop(t0), m1 - side * half(t1) + drop(t1));
        let (r0, r1) = (m0 + side * half(t0) + drop(t0), m1 + side * half(t1) + drop(t1));
        let cm = light(0.6, seed * 20 + k as u32);
        let ce = light(0.1, seed * 20 + k as u32);
        // The veined leaf from the atlas, midrib down the middle.
        b.3.resize(b.0.len(), super::tree_shapes::LEAF_ATLAS_SOLID);
        let uv = super::tree_shapes::vein_uv;
        tri(&mut b.0, &mut b.1, &mut b.2, m0, l0, l1, cm, ce, ce);
        tri(&mut b.0, &mut b.1, &mut b.2, m0, l1, m1, cm, ce, cm);
        tri(&mut b.0, &mut b.1, &mut b.2, m0, r1, r0, cm, ce, ce);
        tri(&mut b.0, &mut b.1, &mut b.2, m0, m1, r1, cm, cm, ce);
        b.3.extend([uv(t0, 0.0), uv(t0, -1.0), uv(t1, -1.0), uv(t0, 0.0), uv(t1, -1.0), uv(t1, 0.0), uv(t0, 0.0), uv(t1, 1.0), uv(t0, 1.0), uv(t0, 0.0), uv(t1, 0.0), uv(t1, 1.0)]);
    }
}

/// Understory herb: a clump of big paddle leaves on upright stalks. Spans y -1..1. Styles:
/// 0 the usual clump; 1 banana-like: few, tall stalks and long leaves; 2 a low, wide clump of
/// many broad leaves; 3 a narrow clump of upright leaves.
pub fn big_leaf_mesh(v: usize) -> Mesh {
    let mut b = buf();
    // (leaves, stalk height boost, leaf length, leaf width, outward lean)
    let (n, tall, len, width, lean) = match v % 4 {
        0 => (6u32, 0.0, 0.95, 0.32, 0.3),
        1 => (4, 0.35, 1.2, 0.3, 0.45),
        2 => (8, -0.35, 0.85, 0.4, 0.2),
        _ => (5, 0.2, 0.9, 0.22, 0.7),
    };
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + hash01(k + v as u32 * 3, 5) * 0.4;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x) * 0.03;
        let top = dir * 0.15 + Vec3::Y * (-0.2 + hash01(k, 6) * 0.6 + tall);
        let foot = Vec3::new(0.0, -1.0, 0.0);
        let cs = light(-0.6, k);
        quad(&mut b, foot - side, top - side, top + side, foot + side, cs, cs);
        paddle(&mut b, top, (dir * (1.0 - lean) + Vec3::Y * lean).normalize(), len, width, 0.35, k);
    }
    done(b)
}

/// Ground cover tuft: a few small heart-shaped leaves on short stems, held flat. Unit height.
pub fn ground_leaf_tuft() -> Mesh {
    let mut b = buf();
    let n = 5;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + hash01(k, 8) * 0.5;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let base = dir * 0.15 + Vec3::Y * (0.25 + hash01(k, 9) * 0.35);
        let side = Vec3::new(-dir.z, 0.0, dir.x) * 0.02;
        let c = [0.55, 0.55, 0.55, 1.0];
        quad(&mut b, -side, base - side, base + side, side, c, c);
        paddle(&mut b, base, dir, 0.55, 0.26, 0.05, 60 + k);
    }
    done(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meshes_build_and_stay_near_unit_size() {
        let mut all: Vec<(String, Mesh)> = vec![("ground".to_string(), ground_leaf_tuft())];
        for v in 0..4 {
            all.push((format!("dipterocarp {v}"), dipterocarp_mesh(v)));
            all.push((format!("palm {v}"), palm_mesh(v)));
            all.push((format!("tree fern {v}"), tree_fern_mesh(v)));
            all.push((format!("big leaf {v}"), big_leaf_mesh(v)));
        }
        for (name, m) in all {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("{name}: no positions") };
            assert!(ps.len() >= 30 && ps.len() % 3 == 0, "{name}: {} points", ps.len());
            for p in ps {
                let v = Vec3::from_array(*p);
                assert!(v.is_finite(), "{name}");
                assert!(v.x.abs() < 1.8 && v.z.abs() < 1.8 && v.y > -2.8 && v.y < 1.6, "{name}: {v:?}");
            }
        }
    }

    #[test]
    fn styles_differ() {
        let count = |m: Mesh| m.count_vertices();
        for f in [palm_mesh as fn(usize) -> Mesh, tree_fern_mesh, big_leaf_mesh] {
            let sizes: Vec<usize> = (0..4).map(|v| count(f(v))).collect();
            assert!(sizes.iter().any(|s| *s != sizes[0]), "all four styles are the same: {sizes:?}");
        }
    }
}
