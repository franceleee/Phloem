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

type Buf = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 4]>);

fn buf() -> Buf {
    (Vec::new(), Vec::new(), Vec::new())
}

fn light(h: f32, seed: u32) -> [f32; 4] {
    lin(shade(Color::WHITE, 0.68 + (h + 1.0) * 0.17 + hash01(seed, 9) * 0.08))
}

fn quad(b: &mut Buf, a: Vec3, bb: Vec3, c: Vec3, d: Vec3, ca: [f32; 4], cc: [f32; 4]) {
    tri(&mut b.0, &mut b.1, &mut b.2, a, bb, c, ca, ca, cc);
    tri(&mut b.0, &mut b.1, &mut b.2, a, c, d, ca, cc, cc);
}

fn done(b: Buf) -> Mesh {
    build_mesh(b.0, b.1, b.2)
}

/// Faceted, flattened blob.
fn blob(b: &mut Buf, c: Vec3, r: Vec3, seed: u32) {
    let ico = Sphere::new(1.0).mesh().ico(1).expect("icosphere");
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = ico.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let pts: Vec<Vec3> = ps.iter().map(|p| c + Vec3::from_array(*p) * r).collect();
    let ix: Vec<usize> = match ico.indices() {
        Some(ix) => ix.iter().collect(),
        None => (0..pts.len()).collect(),
    };
    for (f, t) in ix.chunks(3).enumerate() {
        let (p0, p1, p2) = (pts[t[0]], pts[t[1]], pts[t[2]]);
        let cl = light((p0.y + p1.y + p2.y) / 3.0, seed * 1000 + f as u32);
        tri(&mut b.0, &mut b.1, &mut b.2, p0, p1, p2, cl, cl, cl);
    }
}

/// Emergent canopy tree: a broad, flat umbrella of blobs with lianas hanging underneath.
pub fn emergent_mesh() -> Mesh {
    let mut b = buf();
    blob(&mut b, Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.62, 0.42, 0.62), 1);
    for k in 0..7u32 {
        let a = k as f32 / 7.0 * TAU + 0.2;
        let r = 0.62 + hash01(k, 1) * 0.15;
        let c = Vec3::new(a.cos() * r, 0.05 + hash01(k, 2) * 0.3, a.sin() * r);
        blob(&mut b, c, Vec3::new(0.42, 0.3, 0.42) * (0.85 + hash01(k, 3) * 0.3), 10 + k);
    }
    // Lianas: thin ribbons hanging from the crown's underside, swinging out a little.
    for k in 0..9u32 {
        let a = hash01(k, 20) * TAU;
        let r = 0.3 + hash01(k, 21) * 0.6;
        let top = Vec3::new(a.cos() * r, -0.15, a.sin() * r);
        let len = 0.9 + hash01(k, 22) * 1.1;
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 0.025;
        let mut prev = top;
        let segs = 5;
        for s in 1..=segs {
            let f = s as f32 / segs as f32;
            let p = top + Vec3::new(a.cos() * f * 0.12, -len * f, a.sin() * f * 0.12) + side * (f * 9.0).sin() * 2.0;
            let c0 = light(-0.4, k * 10 + s);
            let c1 = light(-0.9, k * 10 + s);
            quad(&mut b, prev - side, p - side, p + side, prev + side, c0, c1);
            prev = p;
        }
    }
    done(b)
}

/// One pinnate frond (palm or fern): a spine arching out and down, with leaflets zig-zagging along it.
fn frond(b: &mut Buf, root: Vec3, dir: Vec3, rise: f32, reach: f32, droop: f32, width: f32, segs: usize, seed: u32) {
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let spine = |f: f32| root + dir * (reach * f) + Vec3::Y * (rise * (f * PI * 0.8).sin() - droop * f * f);
    for s in 0..segs {
        let f0 = s as f32 / segs as f32;
        let f1 = (s + 1) as f32 / segs as f32;
        let (p0, p1) = (spine(f0), spine(f1));
        // Leaflets: widest in the middle of the frond, alternating a little in length.
        let w = |f: f32, k: usize| width * (f * PI).sin().max(0.15) * if k % 2 == 0 { 1.0 } else { 0.75 };
        let c_in = light(p0.y, seed * 50 + s as u32);
        let c_out = light(p1.y - 0.3, seed * 50 + s as u32 + 7);
        let tipl = p1 - side * w(f1, s) - Vec3::Y * w(f1, s) * 0.4;
        let tipr = p1 + side * w(f1, s) - Vec3::Y * w(f1, s) * 0.4;
        tri(&mut b.0, &mut b.1, &mut b.2, p0, tipl, p1, c_in, c_out, c_in);
        tri(&mut b.0, &mut b.1, &mut b.2, p0, p1, tipr, c_in, c_in, c_out);
    }
}

/// Palm: a crown of long arching fronds from one point at the top.
pub fn palm_mesh() -> Mesh {
    let mut b = buf();
    let n = 10;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + hash01(k, 1) * 0.3;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        frond(&mut b, Vec3::new(0.0, 0.35, 0.0), dir, 0.35 + hash01(k, 2) * 0.2, 1.05, 1.2, 0.36, 8, k);
    }
    // A few young fronds standing up in the middle.
    for k in 0..3u32 {
        let a = k as f32 / 3.0 * TAU + 0.5;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        frond(&mut b, Vec3::new(0.0, 0.35, 0.0), dir, 0.75, 0.35, 0.2, 0.2, 4, 20 + k);
    }
    done(b)
}

/// Tree fern: many shorter, finer fronds that rise, then droop; a dense rosette.
pub fn tree_fern_mesh() -> Mesh {
    let mut b = buf();
    let n = 14;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + hash01(k, 3) * 0.25;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        frond(&mut b, Vec3::new(0.0, -0.1, 0.0), dir, 0.6, 0.95, 1.1, 0.26, 7, 40 + k);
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
        tri(&mut b.0, &mut b.1, &mut b.2, m0, l0, l1, cm, ce, ce);
        tri(&mut b.0, &mut b.1, &mut b.2, m0, l1, m1, cm, ce, cm);
        tri(&mut b.0, &mut b.1, &mut b.2, m0, r1, r0, cm, ce, ce);
        tri(&mut b.0, &mut b.1, &mut b.2, m0, m1, r1, cm, cm, ce);
    }
}

/// Understory herb: a clump of big paddle leaves on upright stalks. Spans y -1..1.
pub fn big_leaf_mesh() -> Mesh {
    let mut b = buf();
    let n = 6;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + hash01(k, 5) * 0.4;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x) * 0.03;
        let top = dir * 0.15 + Vec3::Y * (-0.2 + hash01(k, 6) * 0.6);
        let foot = Vec3::new(0.0, -1.0, 0.0);
        let cs = light(-0.6, k);
        quad(&mut b, foot - side, top - side, top + side, foot + side, cs, cs);
        paddle(&mut b, top, (dir + Vec3::Y * 0.3).normalize(), 0.95, 0.32, 0.35, k);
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
        for (name, m) in [("emergent", emergent_mesh()), ("palm", palm_mesh()), ("tree fern", tree_fern_mesh()), ("big leaf", big_leaf_mesh()), ("ground", ground_leaf_tuft())] {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("{name}: no positions") };
            assert!(ps.len() >= 30 && ps.len() % 3 == 0, "{name}: {} points", ps.len());
            for p in ps {
                let v = Vec3::from_array(*p);
                assert!(v.is_finite(), "{name}");
                assert!(v.x.abs() < 1.8 && v.z.abs() < 1.8 && v.y > -2.8 && v.y < 1.6, "{name}: {v:?}");
            }
        }
    }
}
