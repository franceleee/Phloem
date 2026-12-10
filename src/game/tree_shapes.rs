//! Tree shapes for the neighbouring plants: several crown styles per kind and real branching
//! trunks, so no two trees in the plot look alike and bare winter trees show their limbs.
//! Every mesh is built once at start and shared; a rival picks one by its id.
//! Units: crowns span about -1..1 (scaled by the crown size); trunks span y -0.5..0.5 for the bole
//! (scaled uniformly by the trunk height), with limbs reaching above into the crown.

use super::palette::{self as pal, hash01, shade};
use super::scene::{build_mesh, lin, tri};
use bevy::prelude::*;
use rand::{Rng, SeedableRng};
use std::f32::consts::{PI, TAU};

/// How many styles each kind has.
pub const VARIANTS: usize = 4;

#[derive(Default)]
struct Parts {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    /// Texture coordinates, only for meshes with leaf cards (see `leaf_cards`).
    uv: Vec<[f32; 2]>,
}

impl Parts {
    /// One triangle, wound so it faces away from `inside`.
    fn face(&mut self, a: Vec3, b: Vec3, c: Vec3, inside: Vec3, ca: [f32; 4], cb: [f32; 4], cc: [f32; 4]) {
        let n = (b - a).cross(c - a);
        let g = (a + b + c) / 3.0;
        if n.dot(g - inside) >= 0.0 {
            tri(&mut self.pos, &mut self.nor, &mut self.col, a, b, c, ca, cb, cc);
        } else {
            tri(&mut self.pos, &mut self.nor, &mut self.col, a, c, b, ca, cc, cb);
        }
    }

    /// Like `face`, with texture coordinates for the three corners (kept with their corners when
    /// the winding is flipped).
    #[allow(clippy::too_many_arguments)]
    fn face_uv(&mut self, a: Vec3, b: Vec3, c: Vec3, inside: Vec3, ca: [f32; 4], cb: [f32; 4], cc: [f32; 4], ua: [f32; 2], ub: [f32; 2], uc: [f32; 2]) {
        self.uv.resize(self.pos.len(), LEAF_ATLAS_SOLID);
        let n = (b - a).cross(c - a);
        if n.dot((a + b + c) / 3.0 - inside) >= 0.0 {
            tri(&mut self.pos, &mut self.nor, &mut self.col, a, b, c, ca, cb, cc);
            self.uv.extend([ua, ub, uc]);
        } else {
            tri(&mut self.pos, &mut self.nor, &mut self.col, a, c, b, ca, cc, cb);
            self.uv.extend([ua, uc, ub]);
        }
    }

    /// A tapered tube from a (radius ra) to b (radius rb), in bark tones with a few dark furrows.
    fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: usize, c: Color, seed: u32) {
        // Twice the sides asked for, and smoothed later (see rival_render): round limbs, not prisms.
        let sides = sides * 2;
        let axis = (b - a).normalize_or_zero();
        if axis == Vec3::ZERO {
            return;
        }
        let side = if axis.y.abs() < 0.95 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
        let up2 = axis.cross(side);
        let ring = |cen: Vec3, r: f32, k: usize| {
            let t = k as f32 / sides as f32 * TAU;
            cen + (side * t.cos() + up2 * t.sin()) * r
        };
        for k in 0..sides {
            let mut tone = shade(c, 0.86 + hash01(seed, k as u32) * 0.24);
            if (k as u32 + seed) % 3 == 0 {
                tone = pal::mix(tone, pal::BARK_FURROW, 0.3);
            }
            let hi = lin(tone);
            let lo = lin(shade(tone, 0.82));
            let (a0, a1, b0, b1) = (ring(a, ra, k), ring(a, ra, k + 1), ring(b, rb, k), ring(b, rb, k + 1));
            self.face(a0, b0, b1, axis_point(a, b, (a0 + b0 + b1) / 3.0), lo, hi, hi);
            self.face(a0, b1, a1, axis_point(a, b, (a0 + b1 + a1) / 3.0), lo, hi, lo);
        }
        // Close the far end so cut limbs never show a hole.
        if rb > 0.0 {
            let tip = lin(shade(c, 0.8));
            for k in 0..sides {
                self.face(b, ring(b, rb, k), ring(b, rb, k + 1), b - axis, tip, tip, tip);
            }
        }
    }

    /// A curved, uneven limb along a spine of points: one continuous skin (no seams between
    /// segments), each ring turned with the spine, its radius from `radius(t)` (t 0..1 along the
    /// spine) and roughened like real wood: a few shallow flutes running along it, slow bulges, and
    /// here and there a knot. Bark tones with dark furrows, as `tube`. Smoothed later.
    fn limb(&mut self, pts: &[Vec3], radius: impl Fn(f32) -> f32, sides: usize, c: Color, seed: u32) {
        if pts.len() < 2 {
            return;
        }
        let n = pts.len();
        let tangent = |i: usize| (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        // Ring frames by parallel transport, so the skin does not twist.
        let t0 = tangent(0);
        let mut side = if t0.y.abs() < 0.95 { t0.cross(Vec3::Y).normalize() } else { t0.cross(Vec3::X).normalize() };
        let flutes = 3.0 + (seed % 3) as f32;
        let fphase = hash01(seed, 81) * TAU;
        let mut rings: Vec<Vec<Vec3>> = Vec::with_capacity(n);
        for i in 0..n {
            let t = tangent(i);
            side = (side - t * side.dot(t)).normalize_or(side);
            let up2 = t.cross(side);
            let along = i as f32 / (n - 1) as f32;
            let base_r = radius(along);
            let bulge = 1.0 + 0.07 * (hash01(seed * 31 + i as u32, 82) - 0.5);
            let knot_at = if hash01(seed * 17 + i as u32, 83) < 0.15 { Some(hash01(seed * 13 + i as u32, 84) * TAU) } else { None };
            rings.push(
                (0..sides)
                    .map(|k| {
                        let a = k as f32 / sides as f32 * TAU;
                        let flute = 1.0 + 0.06 * (a * flutes + fphase + along * 1.5).cos();
                        let knot = knot_at.map_or(1.0, |ka| 1.0 + 0.18 * ((a - ka).cos().max(0.0)).powi(6));
                        pts[i] + (side * a.cos() + up2 * a.sin()) * base_r * bulge * flute * knot
                    })
                    .collect(),
            );
        }
        for k in 0..sides {
            let mut tone = shade(c, 0.86 + hash01(seed, k as u32) * 0.24);
            if (k as u32 + seed) % 3 == 0 {
                tone = pal::mix(tone, pal::BARK_FURROW, 0.3);
            }
            let (hi, lo) = (lin(tone), lin(shade(tone, 0.82)));
            for i in 0..n - 1 {
                let (a0, a1) = (rings[i][k], rings[i][(k + 1) % sides]);
                let (b0, b1) = (rings[i + 1][k], rings[i + 1][(k + 1) % sides]);
                let axis = |p: Vec3| axis_point(pts[i], pts[i + 1], p);
                self.face(a0, b0, b1, axis((a0 + b0 + b1) / 3.0), lo, hi, hi);
                self.face(a0, b1, a1, axis((a0 + b1 + a1) / 3.0), lo, hi, lo);
            }
        }
        if radius(1.0) > 0.0 {
            let tip = lin(shade(c, 0.8));
            let e = pts[n - 1];
            for k in 0..sides {
                self.face(e, rings[n - 1][k], rings[n - 1][(k + 1) % sides], e - tangent(n - 1), tip, tip, tip);
            }
        }
    }

    /// A clump of foliage (an ellipsoid with radii r), covered in paper-leaf cards.
    fn blob(&mut self, _ico: &(Vec<Vec3>, Vec<[usize; 3]>), centre: Vec3, r: Vec3, seed: u32) {
        leaf_cards(&mut self.pos, &mut self.nor, &mut self.col, &mut self.uv, centre, r, seed);
    }

    fn mesh(self) -> Mesh {
        with_uvs(build_mesh(self.pos, self.nor, self.col), self.uv)
    }
}

/// Add texture coordinates to a mesh if it has any (padded for geometry drawn before the last leaf
/// card: those vertices sample the atlas's opaque corner).
pub(crate) fn with_uvs(mut mesh: Mesh, mut uv: Vec<[f32; 2]>) -> Mesh {
    if uv.is_empty() {
        return mesh;
    }
    let n = mesh.count_vertices();
    uv.resize(n, LEAF_ATLAS_SOLID);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh
}

/// Where in the leaf atlas the opaque grey corner is (for geometry that is not a leaf card).
pub(crate) const LEAF_ATLAS_SOLID: [f32; 2] = [0.01, 0.01];

/// The veined leaf in the atlas's third row (of four), unrolled: (u, v) for a point on a leaf blade at
/// `t` along it (0 base, 1 tip) and `across` it (-1 left edge, 0 midrib, 1 right edge).
pub(crate) fn vein_uv(t: f32, across: f32) -> [f32; 2] {
    [0.25 + 0.25 * across.clamp(-1.0, 1.0), 0.75 - t.clamp(0.0, 1.0) * 0.25 * 0.98]
}

/// Half the width of a leaf card, in crown units (a crown spans about -1..1).
const LEAF_CARD: f32 = 0.17;

/// Paper-leaf cards over a clump of foliage (an ellipsoid, centre c, radii r): sprays cut from
/// Franz's specimen cards (`textures::LEAVES`, four in a 2 x 2 atlas), each card facing out of the
/// clump at a slant. The normals are the clump's own, so a crown is lit round and soft rather than
/// faceted; the vertex colour darkens toward the crown's underside and the clump's inside.
pub(crate) fn leaf_cards(pos: &mut Vec<[f32; 3]>, nor: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>, uv: &mut Vec<[f32; 2]>, c: Vec3, r: Vec3, seed: u32) {
    uv.resize(pos.len(), LEAF_ATLAS_SOLID);
    let area = 4.0 * PI * (r.x * r.y + r.x * r.z + r.y * r.z) / 3.0;
    let n = ((area / (2.0 * LEAF_CARD).powi(2)) * 1.5).round().clamp(6.0, 160.0) as u32;
    let h = |k: u32, s: u32| hash01(seed.wrapping_mul(977).wrapping_add(k), s);
    for k in 0..n {
        // Spread evenly over the clump (golden-angle spiral), jittered.
        let f = (k as f32 + 0.5) / n as f32;
        let y = 1.0 - 2.0 * f;
        let ring = (1.0 - y * y).max(0.0).sqrt();
        let a = k as f32 * 2.399_963 + h(k, 1) * 0.6;
        let d = Vec3::new(a.cos() * ring, y, a.sin() * ring);
        // Fewer cards on the shaded underside.
        if d.y < -0.55 && h(k, 2) < 0.6 {
            continue;
        }
        let depth = 0.72 + 0.3 * h(k, 3);
        let p = c + d * r * depth;
        let out = (d / r.max(Vec3::splat(0.05))).normalize();
        let jitter = Vec3::new(h(k, 4) - 0.5, h(k, 5) - 0.5, h(k, 6) - 0.5);
        let face = (out + jitter * 1.2 + Vec3::Y * 0.25).normalize();
        let t0 = if face.y.abs() < 0.9 { face.cross(Vec3::Y) } else { face.cross(Vec3::X) }.normalize();
        let b0 = face.cross(t0);
        let spin = h(k, 7) * TAU;
        let (t, b) = (t0 * spin.cos() + b0 * spin.sin(), b0 * spin.cos() - t0 * spin.sin());
        let s = LEAF_CARD * (0.8 + 0.4 * h(k, 8));
        let corners = [p - t * s - b * s, p + t * s - b * s, p + t * s + b * s, p - t * s + b * s];
        let cell = ((h(k, 9) * 4.0) as usize).min(3);
        // The sprays fill the atlas's top two rows (of four), 2 x 2.
        let (u0, v0) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.25);
        let flip = h(k, 10) < 0.5;
        let (ul, ur) = if flip { (u0 + 0.5, u0) } else { (u0, u0 + 0.5) };
        let uvs = [[ul, v0 + 0.25], [ur, v0 + 0.25], [ur, v0], [ul, v0]];
        // Light: the crown's height shading, darker deep in the clump and underneath.
        let base = crown_light(p.y.clamp(-1.0, 1.0), seed * 131 + k);
        let dim = (0.72 + 0.28 * (depth - 0.72) / 0.3) * if d.y < 0.0 { 0.85 } else { 1.0 };
        let cl = [base[0] * dim, base[1] * dim, base[2] * dim, 1.0];
        for i in [0usize, 1, 2, 0, 2, 3] {
            pos.push(corners[i].to_array());
            nor.push(((corners[i] - c) / r.max(Vec3::splat(0.05))).normalize_or(Vec3::Y).to_array());
            col.push(cl);
            uv.push(uvs[i]);
        }
    }
}

/// A gently curved spine from a to b: a quadratic curve pulled toward `pull` at its middle, with a
/// little stable wander so no two limbs are alike. `n` points, ends exact.
fn bend(a: Vec3, b: Vec3, pull: Vec3, n: usize, seed: u32) -> Vec<Vec3> {
    let ctrl = (a + b) * 0.5 + pull;
    let len = (b - a).length();
    (0..n)
        .map(|i| {
            let t = i as f32 / (n - 1) as f32;
            let p = a.lerp(ctrl, t).lerp(ctrl.lerp(b, t), t);
            let w = (t * PI).sin() * len * 0.035;
            p + Vec3::new(hash01(seed * 7 + i as u32, 91) - 0.5, (hash01(seed * 7 + i as u32, 92) - 0.5) * 0.4, hash01(seed * 7 + i as u32, 93) - 0.5) * w
        })
        .collect()
}

/// The point on segment a-b nearest p (to orient tube faces outward).
fn axis_point(a: Vec3, b: Vec3, p: Vec3) -> Vec3 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    a + ab * t
}

/// White, shaded by height (-1 bottom .. 1 top): the crown material gives the colour.
fn crown_light(h: f32, seed: u32) -> [f32; 4] {
    lin(shade(Color::WHITE, 0.68 + (h + 1.0) * 0.17 + hash01(seed, 9) * 0.09))
}

fn ico(subdiv: u32) -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let m = Sphere::new(1.0).mesh().ico(subdiv).expect("icosphere");
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return (Vec::new(), Vec::new());
    };
    let pts: Vec<Vec3> = ps.iter().map(|p| Vec3::from_array(*p)).collect();
    let tris: Vec<[usize; 3]> = match m.indices() {
        Some(ix) => ix.iter().collect::<Vec<_>>().chunks(3).map(|c| [c[0], c[1], c[2]]).collect(),
        None => (0..pts.len() / 3).map(|k| [k * 3, k * 3 + 1, k * 3 + 2]).collect(),
    };
    (pts, tris)
}

fn rng(seed: u64) -> rand_chacha::ChaCha8Rng {
    rand_chacha::ChaCha8Rng::seed_from_u64(seed)
}

fn rand_dir(r: &mut impl Rng) -> Vec3 {
    let y: f32 = r.random_range(-1.0..1.0);
    let a: f32 = r.random_range(0.0..TAU);
    let s = (1.0 - y * y).sqrt();
    Vec3::new(a.cos() * s, y, a.sin() * s)
}

// ---------------------------------------------------------------- crowns

/// Broadleaf crowns: 0 round and full, 1 tall and oval, 2 wide and flat-topped (spreading),
/// 3 loose and lobed with gaps.
pub fn broadleaf_crown(v: usize) -> Mesh {
    let ico = ico(1);
    let mut r = rng(0xB1EAF + v as u64);
    let mut m = Parts::default();
    match v % VARIANTS {
        0 => {
            m.blob(&ico, Vec3::new(0.0, 0.05, 0.0), Vec3::splat(0.62), 1);
            for b in 0..8u32 {
                let d = rand_dir(&mut r) * Vec3::new(1.0, 0.75, 1.0);
                let rad = r.random_range(0.36..0.5);
                m.blob(&ico, d * (0.92 - rad), Vec3::splat(rad), 2 + b);
            }
        }
        1 => {
            for b in 0..7u32 {
                let y = -0.7 + 1.35 * b as f32 / 6.0;
                let a = b as f32 * 2.4;
                let rad = 0.5 - y.abs() * 0.2;
                m.blob(&ico, Vec3::new(a.cos() * 0.18, y, a.sin() * 0.18), Vec3::new(rad, rad * 0.8, rad), 10 + b);
            }
        }
        2 => {
            m.blob(&ico, Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.55, 0.32, 0.55), 20);
            let n = 7;
            for b in 0..n {
                let a = b as f32 / n as f32 * TAU + r.random_range(-0.3..0.3);
                let rr = r.random_range(0.5..0.68);
                let rad = r.random_range(0.3..0.4);
                m.blob(&ico, Vec3::new(a.cos() * rr, r.random_range(0.0..0.3), a.sin() * rr), Vec3::new(rad, rad * 0.5, rad), 21 + b);
            }
        }
        _ => {
            for b in 0..10u32 {
                let d = rand_dir(&mut r);
                let rad = r.random_range(0.24..0.42);
                m.blob(&ico, d * r.random_range(0.25..(0.95 - rad)), Vec3::new(rad, rad * r.random_range(0.7..1.0), rad), 40 + b);
            }
        }
    }
    m.mesh()
}

/// Conifer crowns: 0 spruce (tiers), 1 narrow column (cypress-like), 2 pine (few broad, drooping
/// tiers with gaps), 3 fir (many tidy tiers). Each tier is a dark inner skirt (the shade inside the
/// tree) covered in needle sprays: cards of the feathery moss from Franz's lichens and mosses card,
/// hanging out and down along the tier, so the silhouette is ragged and soft, not a cone.
pub fn conifer_crown(v: usize) -> Mesh {
    let (tiers, base_r, narrow, droop, sprays) = match v % VARIANTS {
        0 => (4, 1.0, 0.68, 0.15, 16),
        1 => (7, 0.55, 0.45, 0.04, 9),
        2 => (3, 1.0, 0.55, 0.32, 18),
        _ => (6, 0.9, 0.78, 0.18, 13),
    };
    let mut m = Parts::default();
    let step = 1.75 / tiers as f32;
    let sides = 12;
    for k in 0..tiers {
        let f = k as f32 / tiers as f32;
        let base_y = -1.0 + f * 1.6;
        let apex_y = (base_y + step * 1.7).min(1.0);
        let rad = base_r * (1.0 - f * narrow);
        let apex = Vec3::new(0.0, apex_y, 0.0);
        let inside = Vec3::new(0.0, (apex_y + base_y) * 0.5 - 0.2, 0.0);
        // The inner skirt, a little smaller and darker than the needles.
        let rim = |s: usize| {
            let a = s as f32 / sides as f32 * TAU;
            Vec3::new(a.cos() * rad * 0.78, base_y - droop * 0.6, a.sin() * rad * 0.78)
        };
        let dark = |h: f32| {
            let c = crown_light(h, k as u32 * 7);
            [c[0] * 0.62, c[1] * 0.62, c[2] * 0.62, 1.0]
        };
        for s in 0..sides {
            m.face_uv(apex, rim(s), rim(s + 1), inside, dark(apex_y), dark(base_y), dark(base_y), LEAF_ATLAS_SOLID, LEAF_ATLAS_SOLID, LEAF_ATLAS_SOLID);
        }
        // Needle sprays: from just below the tier's apex out past its rim, drooping.
        let n = (sprays as f32 * (1.0 - f * 0.5)).round().max(5.0) as usize;
        for s in 0..n {
            let a = (s as f32 + 0.5 * (k % 2) as f32) / n as f32 * TAU + hash01(k as u32 * 37 + s as u32, 71) * 0.4;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let start = apex - Vec3::Y * (apex_y - base_y) * (0.15 + 0.2 * hash01(s as u32 + k as u32 * 11, 72)) + out * rad * 0.15;
            let reach = rad * (0.95 + 0.25 * hash01(s as u32 * 3 + k as u32, 73));
            let tip = Vec3::new(a.cos() * reach, base_y - droop * (0.6 + 0.6 * hash01(s as u32, 74)), a.sin() * reach);
            let along = tip - start;
            let across = along.cross(Vec3::Y).normalize_or(Vec3::X) * along.length() * 0.42;
            let lift = along.cross(across).normalize_or(Vec3::Y) * along.length() * 0.08;
            let (c0, c1) = (crown_light(apex_y - 0.3, (k * 31 + s) as u32), crown_light(base_y, (k * 31 + s) as u32 + 9));
            // The spray image stands base down, tip up: map its base to the start, tip to the tip.
            let (ub, ut) = ([0.75, 0.75], [0.75, 0.5]);
            let (bl, br) = (start - across, start + across);
            let (tl, tr) = (tip - across + lift, tip + across + lift);
            let uvl = |u: [f32; 2], d: f32| [u[0] + d, u[1]];
            m.face_uv(bl, br, tr, inside, c0, c0, c1, uvl(ub, -0.25), uvl(ub, 0.25), uvl(ut, 0.25));
            m.face_uv(bl, tr, tl, inside, c0, c1, c1, uvl(ub, -0.25), uvl(ut, 0.25), uvl(ut, -0.25));
        }
    }
    m.mesh()
}

/// Shrub crowns: a low mound of blobs, varied in spread and height.
pub fn shrub_crown(v: usize) -> Mesh {
    let ico = ico(1);
    let mut r = rng(0x5A2B + v as u64);
    let mut m = Parts::default();
    let (n, flat) = match v % VARIANTS {
        0 => (6, 0.75),
        1 => (9, 0.6),
        2 => (5, 0.95),
        _ => (8, 0.7),
    };
    for b in 0..n {
        let a = b as f32 / n as f32 * TAU + r.random_range(-0.4..0.4);
        let rr = if b == 0 { 0.0 } else { r.random_range(0.3..0.55) };
        let rad = r.random_range(0.35..0.5);
        m.blob(&ico, Vec3::new(a.cos() * rr, r.random_range(-0.3..0.2), a.sin() * rr), Vec3::new(rad, rad * flat, rad), 60 + b as u32);
    }
    m.mesh()
}

/// Herb crowns: a clump of strap leaves, arched; styles differ in number, length and spread.
pub fn herb_crown(v: usize) -> Mesh {
    let mut r = rng(0x4E2B + v as u64);
    let mut m = Parts::default();
    let (n, spread) = match v % VARIANTS {
        0 => (7, 0.8),
        1 => (11, 0.6),
        2 => (5, 1.0),
        _ => (9, 0.9),
    };
    for b in 0..n {
        let a = b as f32 / n as f32 * TAU + r.random_range(-0.3..0.3);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = r.random_range(0.8..1.0) * spread;
        let w = r.random_range(0.08..0.14);
        let base = Vec3::new(0.0, -1.0, 0.0);
        let tip_h = r.random_range(0.6..1.2);
        // A strap that rises and arches over (a quadratic curve), tapering to a point.
        let at = |t: f32| {
            let peak = base + out * len * 0.45 + Vec3::Y * 1.4;
            let tip = base + out * len + Vec3::Y * tip_h;
            base.lerp(peak, t).lerp(peak.lerp(tip, t), t)
        };
        let width = |t: f32| w * (0.5 + 0.8 * (t * PI).sin()) * (1.0 - t * 0.9);
        let segs = 6;
        for s in 0..segs {
            let (t0, t1) = (s as f32 / segs as f32, (s + 1) as f32 / segs as f32);
            let (p0, p1) = (at(t0), at(t1));
            let (c0, c1) = (crown_light(-0.6 + 1.2 * t0, b as u32), crown_light(-0.6 + 1.2 * t1, b as u32 + 50));
            // Two-sided: both windings, so the leaf shows from either side.
            let uv = vein_uv;
            for sg in [1.0f32, -1.0] {
                let inside = (p0 + p1) * 0.5 - side.cross(out).normalize_or_zero() * sg;
                m.face_uv(p0 - side * width(t0), p1 - side * width(t1), p1 + side * width(t1), inside, c0, c1, c1, uv(t0, -1.0), uv(t1, -1.0), uv(t1, 1.0));
                m.face_uv(p0 - side * width(t0), p1 + side * width(t1), p0 + side * width(t0), inside, c0, c1, c0, uv(t0, -1.0), uv(t1, 1.0), uv(t0, 1.0));
            }
        }
    }
    m.mesh()
}

/// One flat leaf from base along out (a unit direction), widest at the middle, seen from both sides.
#[allow(clippy::too_many_arguments)]
fn sheet(m: &mut Parts, base: Vec3, out: Vec3, len: f32, w: f32, c0: [f32; 4], c1: [f32; 4], c2: [f32; 4]) {
    let side = if out.y.abs() < 0.95 { Vec3::Y.cross(out).normalize() } else { Vec3::X };
    let normal = side.cross(out).normalize_or_zero();
    // An oval leaf, slightly cupped along its midrib: a fan of edge points round the midrib.
    let mid = base + out * len * 0.5 + Vec3::Y * len * 0.12;
    let n = 12;
    let edge = |i: usize| {
        let t = i as f32 / n as f32; // 0 base, 0.5 tip, 1 base again
        let along = (t * PI).sin();
        let s = if t <= 0.5 { 1.0 } else { -1.0 };
        let half = w * (t * TAU).sin().abs().powf(0.7);
        base + out * len * along + side * half * s + normal * half * 0.25 + Vec3::Y * len * 0.12 * (along * PI).sin()
    };
    // Texture: the veined leaf, base to tip along the midrib.
    let euv = |i: usize| {
        let t = i as f32 / n as f32;
        vein_uv((t * PI).sin(), if t <= 0.5 { -1.0 } else { 1.0 })
    };
    for i in 0..n {
        let (a, b) = (edge(i), edge(i + 1));
        let ca = if (i as f32 / n as f32 - 0.5).abs() < 0.2 { c2 } else { c1 };
        for s in [1.0f32, -1.0] {
            m.face_uv(mid, a, b, mid - normal * s, c0, ca, ca, vein_uv(0.5, 0.0), euv(i), euv(i + 1));
        }
    }
}

/// Seedling crowns, for plants under 30 cm: 0 two seed leaves and a first pair of true leaves,
/// 1 only the two seed leaves (just up), 2 a small rosette of five leaves, 3 grass-like straps.
pub fn seedling_crown(v: usize) -> Mesh {
    let mut r = rng(0x5EED + v as u64);
    let mut m = Parts::default();
    let (seed_leaves, true_leaves, straps) = match v % VARIANTS {
        0 => (2, 2, 0),
        1 => (2, 0, 0),
        2 => (0, 5, 0),
        _ => (0, 0, 4),
    };
    for k in 0..seed_leaves {
        let a = k as f32 * PI + r.random_range(-0.2..0.2);
        let out = Vec3::new(a.cos(), 0.25, a.sin()).normalize();
        sheet(&mut m, Vec3::new(0.0, -0.3, 0.0), out, 0.9, 0.3, crown_light(-0.6, k as u32), crown_light(0.2, k as u32 + 7), crown_light(0.5, k as u32 + 9));
    }
    for k in 0..true_leaves {
        let a = k as f32 / true_leaves as f32 * TAU + 1.0 + r.random_range(-0.2..0.2);
        let out = Vec3::new(a.cos(), 0.7, a.sin()).normalize();
        sheet(&mut m, Vec3::new(0.0, 0.1, 0.0), out, 0.8, 0.26, crown_light(-0.2, k as u32 + 20), crown_light(0.6, k as u32 + 27), crown_light(0.9, k as u32 + 29));
    }
    for k in 0..straps {
        let a = k as f32 / straps as f32 * TAU + r.random_range(-0.3..0.3);
        let out = Vec3::new(a.cos() * 0.45, 1.0, a.sin() * 0.45).normalize();
        sheet(&mut m, Vec3::new(0.0, -0.5, 0.0), out, 1.3, 0.1, crown_light(-0.6, k as u32 + 40), crown_light(0.4, k as u32 + 47), crown_light(0.8, k as u32 + 49));
    }
    m.mesh()
}

/// Fruit and seed clusters: small faceted beads sprinkled over the outer shell of a crown. Uniform
/// scale by the crown's radius (the shell is a little flattened); the fruit material gives the colour.
pub fn fruit_cluster() -> Mesh {
    let mut m = Parts::default();
    // Small round berries (icosahedra, smoothed below) hung in clusters of three, like the
    // fruit on the cards: small enough to dot a crown, not crowd it.
    let sphere = ico(0);
    let clusters = 16;
    for k in 0..clusters {
        // Golden-angle spiral over the upper and outer shell.
        let f = (k as f32 + 0.5) / clusters as f32;
        let a = k as f32 * 2.399_963;
        let y = -0.35 + f * 0.95;
        let rr = (1.0 - y * y).max(0.0).sqrt() * 0.86;
        let centre = Vec3::new(a.cos() * rr, y * 0.6, a.sin() * rr);
        for j in 0..3u32 {
            let ja = j as f32 / 3.0 * TAU + a;
            let c = centre + Vec3::new(ja.cos() * 0.035, -0.02 * j as f32, ja.sin() * 0.035);
            let s = 0.026 + hash01(k * 3 + j, 61) * 0.012;
            let col = lin(shade(Color::WHITE, 0.85 + hash01(k * 3 + j, 63) * 0.15));
            for t in &sphere.1 {
                m.face(c + sphere.0[t[0]] * s, c + sphere.0[t[1]] * s, c + sphere.0[t[2]] * s, c, col, col, col);
            }
        }
    }
    super::scene::smooth(m.mesh(), 80.0)
}

// ---------------------------------------------------------------- trunks

/// Bark colour multiplier: the bark material brings the colour; vertices only shade it.
const BARK: Color = Color::WHITE;
/// Trunk radius at the foot, as a share of the bole height.
pub(crate) const BOLE_R: f32 = 0.04;

/// A broadleaf trunk: a leaning, curved bole that flares into surface roots at its foot and forks
/// into 2-4 limbs arching up and out into the crown, each with a side branch or two. Bare in winter,
/// these are what you see.
pub fn broadleaf_trunk(v: usize) -> Mesh {
    let mut r = rng(0x7B0E + v as u64);
    let mut m = Parts::default();
    let foot = Vec3::new(0.0, -0.5, 0.0);
    let fork_y = match v % VARIANTS {
        0 => 0.15,
        1 => 0.35,
        2 => -0.05,
        _ => 0.2,
    };
    let lean_a = r.random_range(0.0..TAU);
    let lean = Vec3::new(lean_a.cos(), 0.0, lean_a.sin()) * r.random_range(0.03..0.07);
    let fork = Vec3::new(0.0, fork_y, 0.0) + lean;
    let bole = bend(foot, fork, -lean * 0.6 + Vec3::new(lean.z, 0.0, -lean.x) * 0.5, 9, 1);
    // Thick at the foot (a flare into the roots), tapering to the fork.
    m.limb(&bole, |t| BOLE_R * (1.0 - 0.25 * t) * (1.0 + 0.7 * (1.0 - t).powi(5)), 14, BARK, 1);
    // Surface roots: arching from the flare out into the ground.
    let roots = 3 + v % 3;
    for k in 0..roots {
        let a = k as f32 / roots as f32 * TAU + 0.4 + r.random_range(-0.3..0.3);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let from = foot + out * BOLE_R * 0.5 + Vec3::Y * 0.07;
        let to = foot + out * r.random_range(0.12..0.2) - Vec3::Y * 0.015;
        let path = bend(from, to, Vec3::Y * 0.015 + out * 0.01, 6, 70 + k as u32);
        m.limb(&path, |t| BOLE_R * (0.5 - 0.38 * t), 8, BARK, 70 + k as u32);
    }
    let limbs = match v % VARIANTS {
        0 => 3,
        1 => 2,
        2 => 4,
        _ => 3,
    };
    let reach = match v % VARIANTS {
        2 => 0.38, // spreading
        1 => 0.12, // tall and narrow
        _ => 0.24,
    };
    let up = (fork - bole[bole.len() - 2]).normalize_or(Vec3::Y);
    for k in 0..limbs {
        let a = k as f32 / limbs as f32 * TAU + r.random_range(-0.4..0.4);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let end = fork + out * reach * r.random_range(0.8..1.2) + Vec3::Y * r.random_range(0.6..0.8) - Vec3::Y * fork_y.max(0.0) * 0.6;
        // Leaves the fork along the bole, then arches out.
        let pull = up * 0.12 - out * 0.04 + Vec3::Y * 0.02;
        let path = bend(fork, end, pull, 8, 10 + k);
        m.limb(&path, |t| BOLE_R * (0.62 - 0.48 * t), 10, BARK, 10 + k);
        for j in 0..2u32 {
            let from = path[3 + j as usize * 2];
            let sa = a + if j == 0 { 0.9 } else { -0.9 };
            let sdir = Vec3::new(sa.cos(), 0.0, sa.sin());
            let to = from + sdir * reach * 0.45 + Vec3::Y * 0.18;
            let sp = bend(from, to, Vec3::Y * 0.04, 5, 30 + k * 4 + j);
            m.limb(&sp, |t| BOLE_R * (0.22 - 0.16 * t), 6, BARK, 30 + k * 4 + j);
        }
    }
    m.mesh()
}

/// A conifer trunk: one tapering stem running up through the crown, leaning and wavering a
/// little, with a few short dead stubs low down.
pub fn conifer_trunk(v: usize) -> Mesh {
    let mut r = rng(0xC0F + v as u64);
    let mut m = Parts::default();
    let la = r.random_range(0.0..TAU);
    let top = Vec3::new(la.cos() * 0.03, 0.7, la.sin() * 0.03);
    let stem = bend(Vec3::new(0.0, -0.5, 0.0), top, Vec3::new(-la.sin(), 0.0, la.cos()) * 0.02, 10, 3);
    m.limb(&stem, |t| BOLE_R * (0.9 - 0.75 * t) * (1.0 + 0.5 * (1.0 - t).powi(6)), 12, BARK, 3);
    for k in 0..4u32 {
        let y = r.random_range(-0.2..0.4);
        let a = r.random_range(0.0..TAU);
        let from = stem[((y + 0.5) / 1.2 * 9.0) as usize];
        let to = from + Vec3::new(a.cos(), -0.15, a.sin()) * 0.12;
        let path = bend(from, to, Vec3::Y * 0.01, 4, 40 + k);
        m.limb(&path, |t| BOLE_R * (0.18 - 0.13 * t), 6, BARK, 40 + k);
    }
    m.mesh()
}

/// A shrub's stems: several thin stems rising from one root crown and bowing outward.
pub fn shrub_stems(v: usize) -> Mesh {
    let mut r = rng(0x5E3 + v as u64);
    let mut m = Parts::default();
    let n = 3 + v % VARIANTS;
    let foot = Vec3::new(0.0, -0.5, 0.0);
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + r.random_range(-0.3..0.3);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let end = foot + out * r.random_range(0.25..0.45) + Vec3::Y * r.random_range(0.9..1.15);
        let path = bend(foot + out * 0.02, end, Vec3::Y * 0.12 - out * 0.06, 8, 50 + k as u32);
        m.limb(&path, |t| BOLE_R * (0.9 - 0.7 * t), 8, BARK, 50 + k as u32);
    }
    m.mesh()
}

// ---------------------------------------------------------------- rainforest trunks

/// A rainforest giant: tall, straight and pale, with big plank buttresses at the foot and a
/// few heavy limbs at the top holding the umbrella crown.
pub fn buttress_trunk(v: usize) -> Mesh {
    let mut r = rng(0xB077 + v as u64);
    let mut m = Parts::default();
    let foot = Vec3::new(0.0, -0.5, 0.0);
    let la = r.random_range(0.0..TAU);
    let crown_base = Vec3::new(la.cos() * 0.035, 0.5, la.sin() * 0.035);
    let bole = bend(foot, crown_base, Vec3::new(-la.sin(), 0.0, la.cos()) * 0.03, 10, 2);
    m.limb(&bole, |t| BOLE_R * (0.9 - 0.2 * t), 16, BARK, 2);
    if v % VARIANTS == 2 {
        // A strangler fig's net: thin roots spiralling down the bole from the crown, joining and
        // flaring into the ground, as on the Ficus watkinsiana card.
        for k in 0..7u32 {
            let a0 = k as f32 / 7.0 * TAU;
            let twist = if k % 2 == 0 { 1.4 } else { -1.1 };
            let path: Vec<Vec3> = (0..14)
                .map(|i| {
                    let t = i as f32 / 13.0;
                    let a = a0 + twist * t;
                    let y = crown_base.y - t * (crown_base.y - foot.y + 0.01);
                    let on = BOLE_R * (0.97 - 0.2 * (1.0 - t)) + BOLE_R * 1.8 * t.powi(4);
                    let c = foot.lerp(crown_base, 1.0 - t);
                    Vec3::new(c.x + a.cos() * on, y, c.z + a.sin() * on)
                })
                .collect();
            m.limb(&path, |t| BOLE_R * (0.08 + 0.1 * t), 6, shade(BARK, 0.85), 200 + k);
        }
    }
    // Plank buttresses: thin walls that sweep down from the bole in a concave curve and snake a
    // little across the ground, thicker at the trunk.
    let fins = 4 + v % 2;
    for k in 0..fins {
        let a = k as f32 / fins as f32 * TAU + r.random_range(-0.25..0.25);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let across = Vec3::new(-a.sin(), 0.0, a.cos());
        let reach = r.random_range(0.13..0.2);
        let height = r.random_range(0.14..0.22);
        let wiggle = r.random_range(-1.0..1.0f32);
        let segs = 8;
        let at = |t: f32| {
            let bottom = foot + out * (BOLE_R * 0.6 + reach * t) + across * (t * PI).sin() * 0.025 * wiggle - Vec3::Y * 0.01;
            let top = bottom + Vec3::Y * (height * (1.0 - t).powf(1.8) + 0.004);
            let thick = BOLE_R * (0.22 * (1.0 - t) + 0.05);
            (bottom, top, across * thick)
        };
        let c = |t: f32| lin(shade(BARK, (0.95 + hash01(k as u32, 3) * 0.12) * (0.85 + 0.15 * (1.0 - t))));
        for s in 0..segs {
            let (t0, t1) = (s as f32 / segs as f32, (s + 1) as f32 / segs as f32);
            let ((b0, u0, w0), (b1, u1, w1)) = (at(t0), at(t1));
            let inside = (b0 + b1) * 0.5 + Vec3::Y * 0.001;
            for sgn in [1.0f32, -1.0] {
                let (w0, w1) = (w0 * sgn, w1 * sgn);
                m.face(b0 + w0, b1 + w1, u1 + w1, inside - (w0 + w1) * 2.0, c(t0), c(t1), c(t1));
                m.face(b0 + w0, u1 + w1, u0 + w0, inside - (w0 + w1) * 2.0, c(t0), c(t1), c(t0));
            }
            // The rounded top edge.
            m.face(u0 + w0, u1 + w1, u1 - w1, inside, c(t0), c(t1), c(t1));
            m.face(u0 + w0, u1 - w1, u0 - w0, inside, c(t0), c(t1), c(t0));
        }
    }
    for k in 0..3u32 {
        let a = k as f32 / 3.0 * TAU + r.random_range(-0.3..0.3);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        // Short and spreading, so they stay inside the broad, shallow crown.
        let end = crown_base + out * 0.12 + Vec3::Y * 0.05;
        let path = bend(crown_base - Vec3::Y * 0.05, end, Vec3::Y * 0.03, 6, 80 + k);
        m.limb(&path, |t| BOLE_R * (0.45 - 0.3 * t), 10, BARK, 80 + k);
    }
    m.mesh()
}

/// A palm stem: slender, gently curved, banded with old leaf scars. Style 3 stands on a cone of
/// stilt roots, like the walking palm (Socratea) on Franz's cards.
pub fn palm_trunk(v: usize) -> Mesh {
    let mut m = Parts::default();
    let bend_x = [0.06, 0.12, -0.08, 0.0][v % VARIANTS];
    let stilts = v % VARIANTS == 3;
    let foot_y = if stilts { -0.36 } else { -0.5 };
    let pts: Vec<Vec3> = (0..=18).map(|i| {
        let t = i as f32 / 18.0;
        Vec3::new((t * PI * 0.5).sin() * bend_x, foot_y + t * (0.65 - foot_y), 0.0)
    }).collect();
    // Leaf scars: a ring every few points, slightly proud of the stem.
    m.limb(&pts, |t| BOLE_R * (0.7 - 0.2 * t) * (1.0 + 0.07 * (t * 9.0 * TAU).cos().max(0.0)), 12, BARK, 90);
    if stilts {
        for k in 0..8u32 {
            let a = k as f32 / 8.0 * TAU + hash01(k, 95) * 0.4;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let from = pts[1] + out * BOLE_R * 0.5 + Vec3::Y * hash01(k, 96) * 0.06;
            let to = Vec3::new(0.0, -0.51, 0.0) + out * (0.09 + 0.04 * hash01(k, 97));
            let path = bend(from, to, out * 0.015, 6, 300 + k);
            m.limb(&path, |t| BOLE_R * (0.2 - 0.05 * t), 6, shade(BARK, 0.9), 300 + k);
        }
    }
    m.mesh()
}

/// A tree fern's stem: short, thick and shaggy with old frond bases.
pub fn fern_trunk(v: usize) -> Mesh {
    let mut r = rng(0xFE2 + v as u64);
    let mut m = Parts::default();
    let top = Vec3::new(0.0, 0.6, 0.0);
    let stem = bend(Vec3::new(0.0, -0.5, 0.0), top, Vec3::new(0.02, 0.0, 0.01), 8, 4);
    m.limb(&stem, |t| BOLE_R * (1.3 - 0.2 * t), 12, shade(BARK, 0.7), 4);
    for k in 0..14u32 {
        let y = r.random_range(-0.3..0.55);
        let a = r.random_range(0.0..TAU);
        let from = Vec3::new(a.cos() * BOLE_R, y, a.sin() * BOLE_R);
        let to = from + Vec3::new(a.cos() * 0.06, -0.08, a.sin() * 0.06);
        m.tube(from, to, BOLE_R * 0.3, BOLE_R * 0.05, 3, shade(BARK, 0.6), 100 + k);
    }
    m.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(m: &Mesh) -> (Vec3, Vec3, usize) {
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no positions") };
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in ps {
            let v = Vec3::from_array(*p);
            assert!(v.is_finite(), "NaN vertex");
            lo = lo.min(v);
            hi = hi.max(v);
        }
        (lo, hi, ps.len())
    }

    #[test]
    fn every_shape_builds_with_sane_size() {
        for v in 0..VARIANTS {
            for m in [broadleaf_crown(v), conifer_crown(v), shrub_crown(v), herb_crown(v), seedling_crown(v)] {
                let (lo, hi, n) = extent(&m);
                assert!(n > 30);
                assert!(lo.min_element() > -1.6 && hi.max_element() < 1.6, "crown {v}: {lo} {hi}");
            }
            for m in [broadleaf_trunk(v), conifer_trunk(v), shrub_stems(v), buttress_trunk(v), palm_trunk(v), fern_trunk(v)] {
                let (lo, hi, n) = extent(&m);
                assert!(n > 30);
                assert!(lo.y > -0.6 && hi.y < 1.4 && lo.x > -0.8 && hi.x < 0.8, "trunk {v}: {lo} {hi}");
            }
        }
    }
}