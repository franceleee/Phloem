//! Standalone 3D botanical frameworks ("wireframes") for non-player plants.
//!
//! Every growth habit is built as separate 3D part meshes (grounded root flare + wood/stems,
//! and 3D cupped foliage/fronds) with baked hemisphere/sun/AO vertex shading matching the hero
//! plant (`plant_render.rs`). The framework operates completely on its own **without any texture
//! or skin** (`foliage_unskinned` uses sculpted 3D leaf blades), while `foliage_card` provides
//! matching UV-mapped cupped lamina geometry so any species' `OrganCard` leaf and bark textures
//! wrap cleanly onto the exact same 3D skeleton whenever available.

use super::palette::hash01;
use super::scene::{build_mesh, tri};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Number of structural variations generated per growth habit so neighbours never look identical.
pub const VARIANTS: usize = 4;

/// The physical 3D skeleton ("body plan") a plant is built on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyPlan {
    Seedling,
    BroadleafTree,
    Conifer,
    Palm,
    Shrub,
    Herb,
    Fern,
    /// Twining helical vine / liana climbing stem with outward 3D leaf sprays.
    Vine,
    /// Epiphytic air plant (orchid / bromeliad rosette) with aerial roots and flower spike.
    AirPlant,
    /// Desert: fluted columnar cactus (saguaro / cardon) with curving upward arms.
    ColumnarCactus,
    /// Desert: tight spiral of thick pointed succulent blades (agave / yucca) with central stalk.
    SucculentRosette,
    /// Desert: low, gnarled spreading woody scrub (creosote / mesquite / acacia) with sparse leaves.
    DesertScrub,
    /// Wetland: buttressed swamp cypress ringed with emerging 3D cypress knees.
    CypressTree,
    /// Wetland: arching sedges and cattails with dark 3D seed spikes.
    ReedClump,
    /// Alpine: wind-sculpted, leeward-leaning gnarled timberline pine (krummholz).
    Krummholz,
    /// Alpine: compact rock-hugging cushion mound dotted with tiny alpine blossoms.
    CushionPlant,
}

impl BodyPlan {
    pub const ALL: [BodyPlan; 16] = [
        BodyPlan::Seedling,
        BodyPlan::BroadleafTree,
        BodyPlan::Conifer,
        BodyPlan::Palm,
        BodyPlan::Shrub,
        BodyPlan::Herb,
        BodyPlan::Fern,
        BodyPlan::Vine,
        BodyPlan::AirPlant,
        BodyPlan::ColumnarCactus,
        BodyPlan::SucculentRosette,
        BodyPlan::DesertScrub,
        BodyPlan::CypressTree,
        BodyPlan::ReedClump,
        BodyPlan::Krummholz,
        BodyPlan::CushionPlant,
    ];
}

/// UV & aspect parameters for wrapping an `OrganCard::leaf` onto `foliage_card` geometry.
#[derive(Clone, Copy, Debug)]
pub struct LeafWrap {
    /// Bottom and top of the leaf texture along the midrib (0 = base, 1 = tip).
    pub blade: [f32; 2],
    /// Half-width of the leaf picture in midrib lengths.
    pub half: f32,
    /// Horizontal UV share occupied by the leaf (the white patch sits to its right).
    pub leaf_u: f32,
}

impl Default for LeafWrap {
    fn default() -> Self {
        Self { blade: [0.0, 1.0], half: 0.34, leaf_u: 0.90 }
    }
}

/// One leaf or frond anchor on a 3D skeleton: where it attaches, which way it points, and its size.
#[derive(Clone, Copy)]
struct LeafAnchor {
    base: Vec3,
    dir: Vec3,
    normal: Vec3,
    len: f32,
    droop: f32,
    crown_ao: f32,
    flip: bool,
    /// Whether this leaf is a narrow/frond-like blade when unskinned (palms, ferns, conifers).
    narrow: bool,
}

/// One flower/fruit inflorescence anchor on a 3D skeleton (branch tip, crownshaft, or spike).
#[derive(Clone, Copy)]
struct BloomAnchor {
    pos: Vec3,
    dir: Vec3,
    size: f32,
}

/// Raw vertex buffers for one 3D part mesh.
#[derive(Default)]
struct Buf {
    pos: Vec<[f32; 3]>,
    norm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    tan: Vec<[f32; 4]>,
}

impl Buf {
    fn finish(self) -> Mesh {
        let mut uv = self.uv;
        let mut tan = self.tan;
        let mut m = build_mesh(self.pos, self.norm, self.col);
        let n = m.count_vertices();
        if uv.len() < n {
            uv.resize(n, [0.0, 0.0]);
        }
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        if !tan.is_empty() {
            if tan.len() < n {
                tan.resize(n, [1.0, 0.0, 0.0, 1.0]);
            }
            m.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tan);
        }
        m
    }
}

/// Baked 3D hemisphere + key-light + AO shading (matches `plant_render::bake_shade`).
/// Keeps low-poly wood, root buttresses and cupped leaves sculptural in both sun and shade,
/// with or without a texture skin.
pub fn bake_shade(n: Vec3, ao: f32) -> [f32; 4] {
    let sun = Vec3::new(0.45, 0.82, 0.35).normalize();
    let ndl = n.normalize_or(Vec3::Y).dot(sun);
    let hemi = 0.5 + 0.5 * n.y.clamp(-1.0, 1.0);
    let key = 0.72 + 0.32 * (ndl * 0.5 + 0.5);
    let fill = 0.86 + 0.14 * hemi;
    let base = (key * fill * ao).clamp(0.36, 1.22);
    let warm = (ndl * 0.055).clamp(-0.04, 0.05);
    [base * (1.0 + warm), base, base * (1.0 - warm * 1.1), 1.0]
}

fn bark_u(k: usize, sides: usize) -> f32 {
    let t = (k % sides) as f32 / sides as f32;
    if t <= 0.5 { t * 2.0 } else { (1.0 - t) * 2.0 }
}

/// Grounded 5-lobe 3D root flare and buttress collar anchoring the plant solidly into the soil.
fn add_root_flare(b: &mut Buf, base: Vec3, r: f32, flare_h: f32, spread: f32, sink: f32) {
    let lobes = 5usize;
    let n_ring = lobes * 2;
    let ring_pt = |k: usize, y: f32, rad: f32| {
        let ang = k as f32 / n_ring as f32 * TAU;
        let ridge = if k % 2 == 0 { 1.38 } else { 0.85 };
        base + Vec3::new(ang.cos() * rad * ridge, y, ang.sin() * rad * ridge)
    };
    let levels = [
        (flare_h, r * 1.04, 0.96f32, 0.55f32),
        (flare_h * 0.32, r * 1.32 + spread * 0.38, 0.80, 0.25),
        (-sink, r * 1.52 + spread, 0.50, 0.0),
    ];
    for lv in 0..2 {
        let (y0, r0, ao0, v0) = levels[lv];
        let (y1, r1, ao1, v1) = levels[lv + 1];
        for k in 0..n_ring {
            let (a0, a1) = (ring_pt(k, y0, r0), ring_pt(k + 1, y0, r0));
            let (b0, b1) = (ring_pt(k, y1, r1), ring_pt(k + 1, y1, r1));
            let nrm = (b0 - a0).cross(b1 - a0).normalize_or(Vec3::Y);
            let c0 = bake_shade(nrm, ao0);
            let c1 = bake_shade(nrm, ao1);
            tri(&mut b.pos, &mut b.norm, &mut b.col, a0, b1, b0, c0, c1, c1);
            tri(&mut b.pos, &mut b.norm, &mut b.col, a0, a1, b1, c0, c0, c1);
            let (u0, u1) = (bark_u(k, 6), bark_u(k + 1, 6));
            b.uv.extend([[u0, v0], [u1, v1], [u0, v1], [u0, v0], [u1, v0], [u1, v1]]);
        }
    }
}

/// One tapered cylindrical wood/stem segment with cylindrical bark UVs and baked AO shading.
#[allow(clippy::too_many_arguments)]
fn add_tube(b: &mut Buf, a: Vec3, c: Vec3, ra: f32, rc: f32, sides: usize, ao_a: f32, ao_c: f32, v0: f32, v1: f32) {
    let axis = (c - a).normalize_or(Vec3::Y);
    let side = if axis.y.abs() < 0.92 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
    let fwd = side.cross(axis);
    let ring = |center: Vec3, rad: f32, k: usize| {
        let ang = k as f32 / sides as f32 * TAU;
        let dir = side * ang.cos() + fwd * ang.sin();
        (center + dir * rad, dir)
    };
    for k in 0..sides {
        let (a0, na0) = ring(a, ra, k);
        let (a1, na1) = ring(a, ra, k + 1);
        let (c0, nc0) = ring(c, rc, k);
        let (c1, nc1) = ring(c, rc, k + 1);
        let (ca0, ca1) = (bake_shade(na0, ao_a), bake_shade(na1, ao_a));
        let (cc0, cc1) = (bake_shade(nc0, ao_c), bake_shade(nc1, ao_c));
        tri(&mut b.pos, &mut b.norm, &mut b.col, a0, c0, c1, ca0, cc0, cc1);
        tri(&mut b.pos, &mut b.norm, &mut b.col, a0, c1, a1, ca0, cc1, ca1);
        let (u0, u1) = (bark_u(k, sides), bark_u(k + 1, sides));
        b.uv.extend([[u0, v0], [u0, v1], [u1, v1], [u0, v0], [u1, v1], [u1, v0]]);
    }
}

/// One fluted/ribbed 3D cactus column segment (alternating ridges and grooves).
#[allow(clippy::too_many_arguments)]
fn add_ribbed_tube(b: &mut Buf, a: Vec3, c: Vec3, ra: f32, rc: f32, ribs: usize, ao_a: f32, ao_c: f32, v0: f32, v1: f32) {
    let n = ribs * 2;
    let axis = (c - a).normalize_or(Vec3::Y);
    let side = if axis.y.abs() < 0.92 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
    let fwd = side.cross(axis);
    let ring = |center: Vec3, rad: f32, k: usize| {
        let ang = k as f32 / n as f32 * TAU;
        let flute = if k % 2 == 0 { 1.16 } else { 0.84 };
        let dir = side * ang.cos() + fwd * ang.sin();
        (center + dir * (rad * flute), dir)
    };
    for k in 0..n {
        let (a0, na0) = ring(a, ra, k);
        let (a1, na1) = ring(a, ra, k + 1);
        let (c0, nc0) = ring(c, rc, k);
        let (c1, nc1) = ring(c, rc, k + 1);
        let groove_ao = if k % 2 == 1 { 0.86 } else { 1.02 };
        let (ca0, ca1) = (bake_shade(na0, ao_a * groove_ao), bake_shade(na1, ao_a * groove_ao));
        let (cc0, cc1) = (bake_shade(nc0, ao_c * groove_ao), bake_shade(nc1, ao_c * groove_ao));
        tri(&mut b.pos, &mut b.norm, &mut b.col, a0, c0, c1, ca0, cc0, cc1);
        tri(&mut b.pos, &mut b.norm, &mut b.col, a0, c1, a1, ca0, cc1, ca1);
        let (u0, u1) = (bark_u(k, n), bark_u(k + 1, n));
        b.uv.extend([[u0, v0], [u0, v1], [u1, v1], [u0, v0], [u1, v1], [u1, v0]]);
    }
}

/// Build the wood/stem mesh AND collect all leaf/frond and bloom/fruit anchor points for a `(BodyPlan, variant)`.
/// Everything lives in normalized plant space: `y = 0` is ground, `y = 1` is crown top,
/// and horizontal radius is roughly `0.5..0.95` (scaled to `crown_r` and `height` per instance).
fn build_skeleton(plan: BodyPlan, variant: usize) -> (Mesh, Vec<LeafAnchor>, Vec<BloomAnchor>) {
    let mut wood = Buf::default();
    let mut leaves = Vec::new();
    let mut blooms = Vec::new();
    let seed = (plan as u32 + 1) * 97 + variant as u32 * 31;
    let rnd = |salt: u32| hash01(seed, salt);

    match plan {
        BodyPlan::Seedling => {
            add_root_flare(&mut wood, Vec3::ZERO, 0.045, 0.10, 0.04, 0.04);
            let lean = Vec3::new((rnd(1) - 0.5) * 0.12, 0.0, (rnd(2) - 0.5) * 0.12);
            let mid = Vec3::new(lean.x * 0.4, 0.45, lean.z * 0.4);
            let top = Vec3::new(lean.x, 0.82, lean.z);
            add_tube(&mut wood, Vec3::new(0.0, 0.04, 0.0), mid, 0.045, 0.034, 4, 0.78, 0.90, 0.0, 1.0);
            add_tube(&mut wood, mid, top, 0.034, 0.022, 4, 0.90, 0.98, 1.0, 2.0);
            let yaw0 = rnd(3) * TAU;
            for i in 0..4 {
                let ang = yaw0 + i as f32 * 2.39996;
                let h = 0.55 + (i as f32 / 3.0) * 0.28;
                let base = mid.lerp(top, (h - 0.45) / 0.37);
                let out = Vec3::new(ang.cos(), 0.35 + 0.25 * (i as f32 / 3.0), ang.sin()).normalize();
                let tip = base + out * 0.14;
                add_tube(&mut wood, base, tip, 0.014, 0.009, 3, 0.85, 0.96, 0.0, 0.5);
                leaves.push(LeafAnchor {
                    base: tip,
                    dir: (out + Vec3::Y * 0.12).normalize(),
                    normal: Vec3::Y,
                    len: 0.46 + 0.12 * rnd(10 + i as u32),
                    droop: 0.18,
                    crown_ao: 0.86 + 0.12 * (i as f32 / 3.0),
                    flip: i % 2 == 1,
                    narrow: false,
                });
            }
        }

        BodyPlan::BroadleafTree => {
            // Grounded 5-lobe buttress collar + curved tapered trunk.
            let r0 = 0.13 + 0.025 * rnd(1);
            let fork_y = 0.44 + 0.10 * rnd(2);
            add_root_flare(&mut wood, Vec3::ZERO, r0, 0.16, 0.09, 0.05);
            let bow = Vec3::new((rnd(3) - 0.5) * 0.12, 0.0, (rnd(4) - 0.5) * 0.12);
            let p1 = Vec3::new(bow.x * 0.45, fork_y * 0.52, bow.z * 0.45);
            let p2 = Vec3::new(bow.x, fork_y, bow.z);
            add_tube(&mut wood, Vec3::new(0.0, 0.08, 0.0), p1, r0, r0 * 0.82, 6, 0.78, 0.88, 0.0, 1.8);
            add_tube(&mut wood, p1, p2, r0 * 0.82, r0 * 0.66, 5, 0.88, 0.94, 1.8, 3.6);

            // 4 primary spreading boughs + 1 central leader, each splitting into 2 twigs.
            let boughs = 4usize;
            let yaw0 = rnd(5) * TAU;
            for b in 0..=boughs {
                let is_leader = b == boughs;
                let ang = yaw0 + b as f32 / boughs as f32 * TAU + (rnd(10 + b as u32) - 0.5) * 0.45;
                let spread = if is_leader { 0.18 } else { 0.46 + 0.14 * rnd(20 + b as u32) };
                let end_y = if is_leader { 0.82 + 0.06 * rnd(25) } else { 0.68 + 0.14 * rnd(30 + b as u32) };
                let start = if is_leader { p2 } else { p1.lerp(p2, 0.65 + 0.35 * rnd(35 + b as u32)) };
                let bough_end = Vec3::new(p2.x + ang.cos() * spread, end_y, p2.z + ang.sin() * spread);
                let rb = if is_leader { r0 * 0.52 } else { r0 * 0.44 };
                add_tube(&mut wood, start, bough_end, rb, rb * 0.52, 4, 0.88, 0.94, 0.0, 1.6);

                let twigs = if is_leader { 3 } else { 2 };
                for tw in 0..twigs {
                    let tang = ang + (tw as f32 - (twigs - 1) as f32 * 0.5) * 0.85 + (rnd(40 + (b * 4 + tw) as u32) - 0.5) * 0.35;
                    let tlen = if is_leader { 0.24 } else { 0.28 + 0.10 * rnd(50 + (b * 4 + tw) as u32) };
                    let ty = (end_y + 0.10 + 0.09 * rnd(60 + (b * 4 + tw) as u32)).min(0.95);
                    let twig_end = Vec3::new(bough_end.x + tang.cos() * tlen, ty, bough_end.z + tang.sin() * tlen);
                    add_tube(&mut wood, bough_end, twig_end, rb * 0.48, rb * 0.24, 3, 0.90, 0.96, 0.0, 1.0);
                    blooms.push(BloomAnchor {
                        pos: twig_end + Vec3::Y * 0.04,
                        dir: Vec3::new(tang.cos(), 0.55, tang.sin()).normalize(),
                        size: 0.11 + 0.04 * rnd(65 + (b * 4 + tw) as u32),
                    });

                    // Lush 3D bouquet of 6 cupped leaves around each twig tip + mid-twig fullness.
                    let leaves_here = 6usize;
                    let l_yaw = rnd(70 + (b * 4 + tw) as u32) * TAU;
                    for lf in 0..leaves_here {
                        let la = l_yaw + lf as f32 / leaves_here as f32 * TAU + (rnd(90 + lf as u32) - 0.5) * 0.35;
                        let pitch = if lf == 0 { 0.48 } else if lf == 1 { 0.28 } else { 0.02 + 0.24 * rnd(100 + lf as u32) };
                        let dir = Vec3::new(la.cos(), pitch, la.sin()).normalize();
                        let anchor_pt = if lf >= 4 { bough_end.lerp(twig_end, 0.58) } else { twig_end };
                        let crown_ao = (0.64 + 0.36 * ((ty - 0.45) / 0.5).clamp(0.0, 1.0)).clamp(0.60, 1.0);
                        leaves.push(LeafAnchor {
                            base: anchor_pt + dir * 0.03,
                            dir,
                            normal: (Vec3::Y + dir * 0.25).normalize(),
                            len: 0.42 + 0.14 * rnd(110 + (b * 12 + tw * 6 + lf) as u32),
                            droop: 0.22 + 0.14 * rnd(120 + lf as u32),
                            crown_ao,
                            flip: (b + tw + lf) % 2 == 1,
                            narrow: false,
                        });
                    }
                }
            }
        }

        BodyPlan::Conifer => {
            let r0 = 0.11 + 0.02 * rnd(1);
            add_root_flare(&mut wood, Vec3::ZERO, r0, 0.13, 0.07, 0.05);
            let segs = 4;
            let mut prev = Vec3::new(0.0, 0.06, 0.0);
            for s in 1..=segs {
                let t = s as f32 / segs as f32;
                let next = Vec3::new((rnd(2) - 0.5) * 0.04 * t, 0.06 + 0.88 * t, (rnd(3) - 0.5) * 0.04 * t);
                let ra = r0 * (1.0 - (s - 1) as f32 / segs as f32 * 0.82);
                let rc = r0 * (1.0 - t * 0.86);
                add_tube(&mut wood, prev, next, ra, rc, 5, 0.78 + 0.14 * t, 0.82 + 0.14 * t, (s - 1) as f32, s as f32);
                prev = next;
            }
            // 5 whorled tiers of branches from bottom to spire.
            let tiers = 5usize;
            for tier in 0..tiers {
                let frac = tier as f32 / (tiers - 1) as f32;
                let y = 0.22 + frac * 0.68;
                let reach = (1.0 - frac * 0.78) * 0.68;
                let branches = if tier < 3 { 5 } else { 4 };
                let yaw0 = rnd(10 + tier as u32) * TAU + tier as f32 * 0.7;
                for br in 0..branches {
                    let ang = yaw0 + br as f32 / branches as f32 * TAU;
                    let start = Vec3::new(0.0, y, 0.0);
                    let end = Vec3::new(ang.cos() * reach * 0.75, y - reach * 0.14, ang.sin() * reach * 0.75);
                    add_tube(&mut wood, start, end, 0.032 * (1.0 - frac * 0.5), 0.012, 3, 0.78 + 0.16 * frac, 0.86 + 0.12 * frac, 0.0, 1.0);
                    let dir = Vec3::new(ang.cos(), -0.14 + 0.28 * frac, ang.sin()).normalize();
                    if tier >= 2 && br % 2 == 0 {
                        blooms.push(BloomAnchor { pos: end, dir: Vec3::new(ang.cos(), -0.25, ang.sin()).normalize(), size: 0.08 });
                    }
                    leaves.push(LeafAnchor {
                        base: start.lerp(end, 0.35),
                        dir,
                        normal: Vec3::Y,
                        len: (0.48 - frac * 0.22).max(0.22),
                        droop: 0.22 * (1.0 - frac * 0.5),
                        crown_ao: 0.65 + 0.35 * frac,
                        flip: (tier + br) % 2 == 1,
                        narrow: true,
                    });
                }
            }
        }

        BodyPlan::Palm => {
            // Grounded flared / stilt base + slender bowed ringed trunk + crownshaft.
            let r0 = 0.095 + 0.02 * rnd(1);
            add_root_flare(&mut wood, Vec3::ZERO, r0, 0.14, 0.08, 0.05);
            let lean = Vec3::new((rnd(2) - 0.5) * 0.24, 0.0, (rnd(3) - 0.5) * 0.24);
            let segs = 5;
            let top_y = 0.84;
            let mut prev = Vec3::new(0.0, 0.06, 0.0);
            for s in 1..=segs {
                let t = s as f32 / segs as f32;
                let curve = t * t;
                let next = Vec3::new(lean.x * curve, 0.06 + (top_y - 0.06) * t, lean.z * curve);
                let ra = r0 * (1.0 - (s - 1) as f32 / segs as f32 * 0.34);
                let rc = r0 * (1.0 - t * 0.38);
                add_tube(&mut wood, prev, next, ra, rc, 6, 0.78 + 0.16 * t, 0.82 + 0.16 * t, (s - 1) as f32 * 1.4, s as f32 * 1.4);
                prev = next;
            }
            // Two phyllotactic whorls of arching 3D palm fronds.
            let fronds = 11usize;
            let yaw0 = rnd(5) * TAU;
            // Hanging inflorescence / fruit bunches just beneath the palm crownshaft.
            for k in 0..3 {
                let a = yaw0 + k as f32 * TAU / 3.0 + 0.4;
                let dir = Vec3::new(a.cos(), -0.45, a.sin()).normalize();
                blooms.push(BloomAnchor {
                    pos: prev + Vec3::new(a.cos() * 0.09, -0.05, a.sin() * 0.09),
                    dir,
                    size: 0.12,
                });
            }
            for f in 0..fronds {
                let ang = yaw0 + f as f32 * 2.39996; // golden angle
                let upper = f < 5;
                let pitch = if upper { 0.55 + 0.25 * rnd(20 + f as u32) } else { 0.16 + 0.20 * rnd(30 + f as u32) };
                let dir = Vec3::new(ang.cos(), pitch, ang.sin()).normalize();
                leaves.push(LeafAnchor {
                    base: prev + Vec3::Y * if upper { 0.03 } else { -0.02 },
                    dir,
                    normal: (Vec3::Y - Vec3::new(ang.cos(), 0.0, ang.sin()) * 0.15).normalize(),
                    len: if upper { 0.62 + 0.10 * rnd(40 + f as u32) } else { 0.74 + 0.12 * rnd(50 + f as u32) },
                    droop: if upper { 0.36 } else { 0.54 },
                    crown_ao: if upper { 0.96 } else { 0.78 },
                    flip: f % 2 == 1,
                    narrow: true,
                });
            }
        }

        BodyPlan::Shrub => {
            add_root_flare(&mut wood, Vec3::ZERO, 0.085, 0.11, 0.06, 0.04);
            let stems = 4usize;
            let yaw0 = rnd(1) * TAU;
            for s in 0..stems {
                let ang = yaw0 + s as f32 / stems as f32 * TAU + (rnd(10 + s as u32) - 0.5) * 0.4;
                let reach = 0.36 + 0.14 * rnd(20 + s as u32);
                let top_y = 0.56 + 0.18 * rnd(30 + s as u32);
                let mid = Vec3::new(ang.cos() * reach * 0.5, top_y * 0.55, ang.sin() * reach * 0.5);
                let end = Vec3::new(ang.cos() * reach, top_y, ang.sin() * reach);
                add_tube(&mut wood, Vec3::new(0.0, 0.05, 0.0), mid, 0.046, 0.032, 4, 0.76, 0.88, 0.0, 1.0);
                add_tube(&mut wood, mid, end, 0.032, 0.018, 3, 0.88, 0.94, 1.0, 2.0);
                blooms.push(BloomAnchor {
                    pos: end + Vec3::Y * 0.04,
                    dir: Vec3::new(ang.cos(), 0.65, ang.sin()).normalize(),
                    size: 0.12 + 0.03 * rnd(35 + s as u32),
                });
                for lf in 0..4 {
                    let la = ang + (lf as f32 - 1.5) * 0.85 + (rnd(40 + (s * 4 + lf) as u32) - 0.5) * 0.3;
                    let pitch = 0.12 + 0.36 * (lf as f32 / 3.0);
                    let dir = Vec3::new(la.cos(), pitch, la.sin()).normalize();
                    leaves.push(LeafAnchor {
                        base: mid.lerp(end, 0.45 + 0.55 * (lf as f32 / 3.0)),
                        dir,
                        normal: Vec3::Y,
                        len: 0.40 + 0.12 * rnd(60 + (s * 4 + lf) as u32),
                        droop: 0.24,
                        crown_ao: 0.72 + 0.26 * (lf as f32 / 3.0),
                        flip: (s + lf) % 2 == 1,
                        narrow: false,
                    });
                }
            }
        }

        BodyPlan::Herb => {
            // Basal corm + arching 3D petioles carrying dramatic cupped broad leaves.
            add_root_flare(&mut wood, Vec3::ZERO, 0.065, 0.08, 0.05, 0.03);
            let count = 7usize;
            let yaw0 = rnd(1) * TAU;
            for i in 0..count {
                let ang = yaw0 + i as f32 * 2.39996;
                let inner = i < 3;
                let pet_h = if inner { 0.52 + 0.12 * rnd(10 + i as u32) } else { 0.32 + 0.12 * rnd(20 + i as u32) };
                let pet_r = if inner { 0.14 + 0.06 * rnd(30 + i as u32) } else { 0.28 + 0.08 * rnd(40 + i as u32) };
                let pet_end = Vec3::new(ang.cos() * pet_r, pet_h, ang.sin() * pet_r);
                add_tube(&mut wood, Vec3::new(0.0, 0.03, 0.0), pet_end, 0.026, 0.016, 4, 0.72, 0.92, 0.0, 1.0);
                let dir = Vec3::new(ang.cos(), if inner { 0.42 } else { 0.18 }, ang.sin()).normalize();
                leaves.push(LeafAnchor {
                    base: pet_end,
                    dir,
                    normal: Vec3::Y,
                    len: if inner { 0.52 + 0.10 * rnd(50 + i as u32) } else { 0.56 + 0.12 * rnd(60 + i as u32) },
                    droop: if inner { 0.26 } else { 0.36 },
                    crown_ao: if inner { 0.94 } else { 0.76 },
                    flip: i % 2 == 1,
                    narrow: false,
                });
            }
            // Central upright flower stalk (spathe / inflorescence) rising from the basal corm.
            let stalk_top = Vec3::new((rnd(71) - 0.5) * 0.08, 0.78 + 0.12 * rnd(72), (rnd(73) - 0.5) * 0.08);
            add_tube(&mut wood, Vec3::new(0.0, 0.04, 0.0), stalk_top * 0.85, 0.018, 0.012, 3, 0.78, 0.94, 0.0, 1.0);
            blooms.push(BloomAnchor { pos: stalk_top, dir: Vec3::Y, size: 0.14 });
        }

        BodyPlan::Fern => {
            add_root_flare(&mut wood, Vec3::ZERO, 0.06, 0.06, 0.04, 0.03);
            let fronds = 10usize;
            let yaw0 = rnd(1) * TAU;
            for i in 0..fronds {
                let ang = yaw0 + i as f32 * 2.39996;
                let inner = i < 4;
                let pitch = if inner { 0.65 + 0.18 * rnd(10 + i as u32) } else { 0.24 + 0.18 * rnd(20 + i as u32) };
                let dir = Vec3::new(ang.cos(), pitch, ang.sin()).normalize();
                let stem_end = Vec3::new(0.0, 0.05, 0.0) + dir * 0.12;
                add_tube(&mut wood, Vec3::new(0.0, 0.02, 0.0), stem_end, 0.016, 0.010, 3, 0.70, 0.88, 0.0, 0.5);
                leaves.push(LeafAnchor {
                    base: stem_end,
                    dir,
                    normal: Vec3::Y,
                    len: if inner { 0.72 + 0.12 * rnd(30 + i as u32) } else { 0.84 + 0.14 * rnd(40 + i as u32) },
                    droop: if inner { 0.42 } else { 0.58 },
                    crown_ao: if inner { 0.94 } else { 0.76 },
                    flip: i % 2 == 1,
                    narrow: true,
                });
            }
        }

        BodyPlan::Vine => {
            // Twining helical climbing stem rising from a slender root anchor with outward 3D leaves.
            add_root_flare(&mut wood, Vec3::ZERO, 0.042, 0.08, 0.04, 0.03);
            let segs = 9usize;
            let turns = 1.6 + 0.5 * rnd(1);
            let helix_r = 0.14 + 0.06 * rnd(2);
            let yaw0 = rnd(3) * TAU;
            let mut prev = Vec3::new(yaw0.cos() * helix_r * 0.4, 0.04, yaw0.sin() * helix_r * 0.4);
            for s in 1..=segs {
                let t = s as f32 / segs as f32;
                let ang = yaw0 + t * turns * TAU;
                let r = helix_r * (0.55 + 0.55 * t);
                let next = Vec3::new(ang.cos() * r, 0.04 + 0.90 * t, ang.sin() * r);
                let ra = 0.036 * (1.0 - (s - 1) as f32 / segs as f32 * 0.45);
                let rc = 0.036 * (1.0 - t * 0.50);
                add_tube(&mut wood, prev, next, ra, rc, 4, 0.78 + 0.16 * t, 0.82 + 0.16 * t, (s - 1) as f32, s as f32);
                if s >= 2 {
                    let out = Vec3::new(ang.cos(), 0.25 + 0.25 * rnd(20 + s as u32), ang.sin()).normalize();
                    let pet_tip = next + out * 0.08;
                    add_tube(&mut wood, next, pet_tip, 0.012, 0.008, 3, 0.85, 0.94, 0.0, 0.5);
                    leaves.push(LeafAnchor {
                        base: pet_tip,
                        dir: out,
                        normal: Vec3::Y,
                        len: 0.36 + 0.12 * rnd(30 + s as u32),
                        droop: 0.28,
                        crown_ao: 0.72 + 0.26 * t,
                        flip: s % 2 == 1,
                        narrow: false,
                    });
                    if s >= 5 && s % 2 == 1 {
                        blooms.push(BloomAnchor {
                            pos: next + out * 0.12 + Vec3::Y * 0.03,
                            dir: out,
                            size: 0.12,
                        });
                    }
                }
                prev = next;
            }
        }

        BodyPlan::AirPlant => {
            // Epiphytic pseudobulb / tank rosette with dangling aerial roots, arching strap leaves,
            // and an arching orchid / bromeliad flower spike.
            add_root_flare(&mut wood, Vec3::ZERO, 0.065, 0.07, 0.05, 0.02);
            // 4 fine aerial root tendrils hanging gently below the crown.
            let yaw0 = rnd(1) * TAU;
            for r_idx in 0..4 {
                let a = yaw0 + r_idx as f32 * TAU / 4.0 + 0.3;
                let start = Vec3::new(a.cos() * 0.05, 0.03, a.sin() * 0.05);
                let end = Vec3::new(a.cos() * 0.14, -0.12 - 0.06 * rnd(10 + r_idx as u32), a.sin() * 0.14);
                add_tube(&mut wood, start, end, 0.010, 0.005, 3, 0.72, 0.60, 0.0, 0.5);
            }
            let straps = 8usize;
            for i in 0..straps {
                let ang = yaw0 + i as f32 * 2.39996;
                let inner = i < 3;
                let pitch = if inner { 0.62 + 0.20 * rnd(20 + i as u32) } else { 0.20 + 0.18 * rnd(30 + i as u32) };
                let dir = Vec3::new(ang.cos(), pitch, ang.sin()).normalize();
                leaves.push(LeafAnchor {
                    base: Vec3::new(ang.cos() * 0.04, 0.06, ang.sin() * 0.04),
                    dir,
                    normal: Vec3::Y,
                    len: if inner { 0.56 + 0.10 * rnd(40 + i as u32) } else { 0.68 + 0.12 * rnd(50 + i as u32) },
                    droop: if inner { 0.32 } else { 0.48 },
                    crown_ao: if inner { 0.95 } else { 0.78 },
                    flip: i % 2 == 1,
                    narrow: true,
                });
            }
            // Arching flower spike with 3 sequential blossoms.
            let sa = yaw0 + 0.8;
            let p0 = Vec3::new(0.0, 0.08, 0.0);
            let p1 = Vec3::new(sa.cos() * 0.14, 0.56, sa.sin() * 0.14);
            let p2 = Vec3::new(sa.cos() * 0.34, 0.82, sa.sin() * 0.34);
            add_tube(&mut wood, p0, p1, 0.016, 0.012, 3, 0.82, 0.92, 0.0, 1.0);
            add_tube(&mut wood, p1, p2, 0.012, 0.008, 3, 0.92, 0.96, 1.0, 2.0);
            for k in 0..3 {
                let t = 0.35 + k as f32 * 0.32;
                let bp = p1.lerp(p2, t);
                blooms.push(BloomAnchor {
                    pos: bp + Vec3::Y * 0.03,
                    dir: Vec3::new(sa.cos(), 0.45, sa.sin()).normalize(),
                    size: 0.13 - k as f32 * 0.015,
                });
            }
        }

        BodyPlan::ColumnarCactus => {
            // Fluted 6-ribbed columnar cactus with 1..3 curving upward arms and crown blossoms.
            let r0 = 0.18 + 0.03 * rnd(1);
            add_root_flare(&mut wood, Vec3::ZERO, r0 * 0.92, 0.10, 0.05, 0.04);
            let segs = 5;
            let mut prev = Vec3::new(0.0, 0.04, 0.0);
            for s in 1..=segs {
                let t = s as f32 / segs as f32;
                let next = Vec3::new((rnd(2) - 0.5) * 0.05 * t, 0.04 + 0.92 * t, (rnd(3) - 0.5) * 0.05 * t);
                let ra = r0 * (1.0 - (s - 1) as f32 / segs as f32 * 0.18);
                let rc = if s == segs { r0 * 0.48 } else { r0 * (1.0 - t * 0.18) };
                add_ribbed_tube(&mut wood, prev, next, ra, rc, 6, 0.80 + 0.16 * t, 0.84 + 0.14 * t, (s - 1) as f32, s as f32);
                prev = next;
            }
            blooms.push(BloomAnchor { pos: prev + Vec3::Y * 0.02, dir: Vec3::Y, size: 0.14 });
            // 2..3 classic curving upward saguaro arms.
            let arms = 2 + (variant % 2);
            let yaw0 = rnd(5) * TAU;
            for a_idx in 0..arms {
                let ang = yaw0 + a_idx as f32 * TAU / arms as f32 + (rnd(10 + a_idx as u32) - 0.5) * 0.5;
                let y0 = 0.34 + 0.16 * a_idx as f32 + 0.06 * rnd(20 + a_idx as u32);
                let reach = 0.32 + 0.10 * rnd(30 + a_idx as u32);
                let p0 = Vec3::new(0.0, y0, 0.0);
                let elbow = Vec3::new(ang.cos() * reach, y0 + 0.06, ang.sin() * reach);
                let top = Vec3::new(ang.cos() * (reach * 1.05), (y0 + 0.36 + 0.12 * rnd(40 + a_idx as u32)).min(0.92), ang.sin() * (reach * 1.05));
                let ar = r0 * 0.68;
                add_ribbed_tube(&mut wood, p0, elbow, ar * 0.82, ar, 5, 0.82, 0.90, 0.0, 1.0);
                add_ribbed_tube(&mut wood, elbow, top, ar, ar * 0.55, 5, 0.90, 0.98, 1.0, 2.2);
                blooms.push(BloomAnchor { pos: top + Vec3::Y * 0.02, dir: Vec3::Y, size: 0.12 });
            }
        }

        BodyPlan::SucculentRosette => {
            // Thick, pointed agave/yucca blades radiating in a tight spiral rosette + central flower stalk.
            add_root_flare(&mut wood, Vec3::ZERO, 0.10, 0.08, 0.06, 0.03);
            let blades = 14usize;
            let yaw0 = rnd(1) * TAU;
            for i in 0..blades {
                let ang = yaw0 + i as f32 * 2.39996;
                let frac = i as f32 / (blades - 1) as f32;
                let pitch = 0.92 - frac * 0.78;
                let dir = Vec3::new(ang.cos(), pitch, ang.sin()).normalize();
                leaves.push(LeafAnchor {
                    base: Vec3::new(ang.cos() * 0.05, 0.05 + 0.06 * (1.0 - frac), ang.sin() * 0.05),
                    dir,
                    normal: Vec3::Y,
                    len: 0.54 + 0.24 * frac,
                    droop: 0.04 + 0.12 * frac,
                    crown_ao: 0.96 - 0.22 * frac,
                    flip: i % 2 == 1,
                    narrow: true,
                });
            }
            let stalk_top = Vec3::new(0.0, 0.96, 0.0);
            add_tube(&mut wood, Vec3::new(0.0, 0.08, 0.0), stalk_top, 0.032, 0.014, 4, 0.82, 0.96, 0.0, 2.0);
            for k in 0..3 {
                let y = 0.72 + k as f32 * 0.11;
                let a = yaw0 + k as f32 * 2.1;
                blooms.push(BloomAnchor { pos: Vec3::new(a.cos() * 0.08, y, a.sin() * 0.08), dir: Vec3::new(a.cos(), 0.6, a.sin()).normalize(), size: 0.11 });
            }
        }

        BodyPlan::DesertScrub => {
            // Low, gnarled, multi-stemmed desert scrub (acacia/mesquite/creosote) with sparse drought foliage.
            add_root_flare(&mut wood, Vec3::ZERO, 0.095, 0.10, 0.07, 0.04);
            let stems = 5usize;
            let yaw0 = rnd(1) * TAU;
            for s in 0..stems {
                let ang = yaw0 + s as f32 / stems as f32 * TAU + (rnd(10 + s as u32) - 0.5) * 0.45;
                let reach = 0.48 + 0.18 * rnd(20 + s as u32);
                let top_y = 0.58 + 0.24 * rnd(30 + s as u32);
                let kink = Vec3::new((ang + 0.35).cos() * reach * 0.48, top_y * 0.48, (ang + 0.35).sin() * reach * 0.48);
                let end = Vec3::new(ang.cos() * reach, top_y, ang.sin() * reach);
                add_tube(&mut wood, Vec3::new(0.0, 0.05, 0.0), kink, 0.044, 0.028, 4, 0.78, 0.88, 0.0, 1.0);
                add_tube(&mut wood, kink, end, 0.028, 0.014, 3, 0.88, 0.94, 1.0, 2.0);
                blooms.push(BloomAnchor { pos: end + Vec3::Y * 0.03, dir: Vec3::Y, size: 0.10 });
                for lf in 0..3 {
                    let la = ang + (lf as f32 - 1.0) * 0.95;
                    let dir = Vec3::new(la.cos(), 0.15 + 0.25 * rnd(40 + (s * 3 + lf) as u32), la.sin()).normalize();
                    leaves.push(LeafAnchor {
                        base: kink.lerp(end, 0.55 + 0.45 * (lf as f32 / 2.0)),
                        dir,
                        normal: Vec3::Y,
                        len: 0.28 + 0.09 * rnd(50 + (s * 3 + lf) as u32),
                        droop: 0.20,
                        crown_ao: 0.78 + 0.20 * (lf as f32 / 2.0),
                        flip: (s + lf) % 2 == 1,
                        narrow: true,
                    });
                }
            }
        }

        BodyPlan::CypressTree => {
            // Dramatic flared swamp buttress trunk ringed with emerging 3D cypress knees + wide feathery crown.
            let r0 = 0.17 + 0.03 * rnd(1);
            add_root_flare(&mut wood, Vec3::ZERO, r0, 0.22, 0.14, 0.06);
            // 6 emerging 3D cypress knees around the wet base.
            let knees = 6usize;
            let kyaw = rnd(2) * TAU;
            for k in 0..knees {
                let ka = kyaw + k as f32 / knees as f32 * TAU + (rnd(10 + k as u32) - 0.5) * 0.35;
                let dist = 0.32 + 0.18 * rnd(20 + k as u32);
                let kh = 0.09 + 0.09 * rnd(30 + k as u32);
                let kb = Vec3::new(ka.cos() * dist, -0.02, ka.sin() * dist);
                let kt = Vec3::new(ka.cos() * dist, kh, ka.sin() * dist);
                add_tube(&mut wood, kb, kt, 0.042, 0.016, 4, 0.62, 0.88, 0.0, 0.6);
            }
            let p1 = Vec3::new(0.0, 0.46, 0.0);
            let p2 = Vec3::new((rnd(3) - 0.5) * 0.06, 0.82, (rnd(4) - 0.5) * 0.06);
            add_tube(&mut wood, Vec3::new(0.0, 0.12, 0.0), p1, r0 * 0.92, r0 * 0.58, 6, 0.78, 0.88, 0.0, 2.0);
            add_tube(&mut wood, p1, p2, r0 * 0.58, r0 * 0.32, 5, 0.88, 0.95, 2.0, 3.6);
            // Broad flat-topped wetland cypress boughs.
            let boughs = 5usize;
            for b in 0..boughs {
                let ang = kyaw + b as f32 / boughs as f32 * TAU + 0.3;
                let y0 = 0.52 + (b as f32 / boughs as f32) * 0.28;
                let reach = 0.56 + 0.16 * rnd(40 + b as u32);
                let start = p1.lerp(p2, (y0 - 0.46) / 0.36);
                let end = Vec3::new(ang.cos() * reach, y0 + 0.12, ang.sin() * reach);
                add_tube(&mut wood, start, end, r0 * 0.30, r0 * 0.14, 4, 0.86, 0.94, 0.0, 1.4);
                blooms.push(BloomAnchor { pos: end + Vec3::Y * 0.02, dir: Vec3::new(ang.cos(), -0.2, ang.sin()).normalize(), size: 0.09 });
                for lf in 0..5 {
                    let la = ang + (lf as f32 - 2.0) * 0.65;
                    let dir = Vec3::new(la.cos(), 0.08 + 0.20 * (lf as f32 / 4.0), la.sin()).normalize();
                    leaves.push(LeafAnchor {
                        base: start.lerp(end, 0.45 + 0.55 * (lf as f32 / 4.0)),
                        dir,
                        normal: Vec3::Y,
                        len: 0.42 + 0.10 * rnd(60 + (b * 5 + lf) as u32),
                        droop: 0.32,
                        crown_ao: 0.70 + 0.28 * ((y0 - 0.48) / 0.35).clamp(0.0, 1.0),
                        flip: (b + lf) % 2 == 1,
                        narrow: true,
                    });
                }
            }
        }

        BodyPlan::ReedClump => {
            // Dense arching wetland reeds/sedges + upright stalks with dark 3D cattail seed heads.
            add_root_flare(&mut wood, Vec3::ZERO, 0.08, 0.06, 0.05, 0.03);
            let blades = 12usize;
            let yaw0 = rnd(1) * TAU;
            for i in 0..blades {
                let ang = yaw0 + i as f32 * 2.39996;
                let inner = i < 5;
                let dir = Vec3::new(ang.cos() * if inner { 0.35 } else { 0.65 }, if inner { 0.92 } else { 0.72 }, ang.sin() * if inner { 0.35 } else { 0.65 }).normalize();
                leaves.push(LeafAnchor {
                    base: Vec3::new(ang.cos() * 0.06, 0.03, ang.sin() * 0.06),
                    dir,
                    normal: Vec3::Y,
                    len: 0.76 + 0.18 * rnd(10 + i as u32),
                    droop: if inner { 0.25 } else { 0.45 },
                    crown_ao: if inner { 0.96 } else { 0.80 },
                    flip: i % 2 == 1,
                    narrow: true,
                });
            }
            // 3 upright cattail stalks with cylindrical seed heads at the tips.
            for k in 0..3 {
                let a = yaw0 + k as f32 * TAU / 3.0 + 0.2;
                let base = Vec3::new(a.cos() * 0.06, 0.03, a.sin() * 0.06);
                let top = Vec3::new(a.cos() * 0.14, 0.86 + 0.10 * rnd(30 + k as u32), a.sin() * 0.14);
                add_tube(&mut wood, base, top, 0.016, 0.011, 3, 0.78, 0.94, 0.0, 2.0);
                blooms.push(BloomAnchor { pos: top - Vec3::Y * 0.06, dir: Vec3::Y, size: 0.12 });
            }
        }

        BodyPlan::Krummholz => {
            // Wind-sculpted, twisted alpine timberline pine leaning strongly leeward (+X) with dense mats.
            let r0 = 0.12 + 0.02 * rnd(1);
            add_root_flare(&mut wood, Vec3::ZERO, r0, 0.14, 0.10, 0.05);
            let p1 = Vec3::new(0.16, 0.34, (rnd(2) - 0.5) * 0.10);
            let p2 = Vec3::new(0.42, 0.64, (rnd(3) - 0.5) * 0.12);
            let p3 = Vec3::new(0.62, 0.82, (rnd(4) - 0.5) * 0.10);
            add_tube(&mut wood, Vec3::new(0.0, 0.06, 0.0), p1, r0, r0 * 0.78, 5, 0.76, 0.86, 0.0, 1.0);
            add_tube(&mut wood, p1, p2, r0 * 0.78, r0 * 0.52, 4, 0.86, 0.92, 1.0, 2.0);
            add_tube(&mut wood, p2, p3, r0 * 0.52, r0 * 0.26, 4, 0.92, 0.96, 2.0, 3.0);
            let nodes = [p1, p2, p3];
            for (ni, &np) in nodes.iter().enumerate() {
                for br in 0..4 {
                    let spread = (br as f32 - 1.5) * 0.55;
                    let dir = Vec3::new(0.85, 0.15 + 0.10 * ni as f32, spread).normalize();
                    let tip = np + dir * (0.28 + 0.08 * rnd(20 + (ni * 4 + br) as u32));
                    add_tube(&mut wood, np, tip, 0.026, 0.012, 3, 0.85, 0.94, 0.0, 0.8);
                    leaves.push(LeafAnchor {
                        base: np.lerp(tip, 0.45),
                        dir,
                        normal: Vec3::Y,
                        len: 0.38 + 0.10 * rnd(40 + (ni * 4 + br) as u32),
                        droop: 0.14,
                        crown_ao: 0.76 + 0.22 * (ni as f32 / 2.0),
                        flip: (ni + br) % 2 == 1,
                        narrow: true,
                    });
                }
                blooms.push(BloomAnchor { pos: np + Vec3::new(0.18, 0.05, 0.0), dir: Vec3::Y, size: 0.09 });
            }
        }

        BodyPlan::CushionPlant => {
            // Compact rock-hugging alpine cushion dome dotted with tiny bright alpine blossoms.
            add_root_flare(&mut wood, Vec3::ZERO, 0.14, 0.12, 0.16, 0.04);
            let tufts = 12usize;
            let yaw0 = rnd(1) * TAU;
            for i in 0..tufts {
                let ang = yaw0 + i as f32 * 2.39996;
                let ring_r = if i < 4 { 0.14 } else { 0.34 };
                let y = if i < 4 { 0.34 } else { 0.18 };
                let dir = Vec3::new(ang.cos(), if i < 4 { 0.75 } else { 0.32 }, ang.sin()).normalize();
                leaves.push(LeafAnchor {
                    base: Vec3::new(ang.cos() * ring_r, y, ang.sin() * ring_r),
                    dir,
                    normal: Vec3::Y,
                    len: 0.36 + 0.10 * rnd(10 + i as u32),
                    droop: 0.26,
                    crown_ao: if i < 4 { 0.96 } else { 0.78 },
                    flip: i % 2 == 1,
                    narrow: false,
                });
                if i < 6 {
                    blooms.push(BloomAnchor {
                        pos: Vec3::new(ang.cos() * (ring_r + 0.12), y + 0.20, ang.sin() * (ring_r + 0.12)),
                        dir: Vec3::Y,
                        size: 0.13,
                    });
                }
            }
        }
    }

    (wood.finish(), leaves, blooms)
}

/// Add one 3D cupped leaf card UV-mapped to an `OrganCard`'s alpha-cutout leaf texture
/// (same arched midrib + organic lateral camber + baked hemisphere/sun/AO shading as hero plant).
fn add_card_leaf(b: &mut Buf, a: &LeafAnchor, wrap: LeafWrap) {
    let dir = a.dir.normalize_or(Vec3::X);
    let side = dir.cross(a.normal).normalize_or(dir.cross(Vec3::Y).normalize_or(Vec3::Z));
    let normal = side.cross(dir).normalize_or(Vec3::Y);
    let w = (wrap.half * a.len).clamp(a.len * 0.16, a.len * 0.68);
    let [t0, t1] = wrap.blade;
    let rows = 3usize;
    let cols: [f32; 3] = [-1.0, 0.0, 1.0];

    let pt = |t: f32, s: f32| -> Vec3 {
        let tc = t.clamp(0.0, 1.0);
        let arch = (tc * PI).sin() * 0.14 - tc * tc * (0.12 + a.droop * 0.45);
        let camber = s.abs() * 0.18 * (0.35 + 0.65 * (tc * PI).sin());
        a.base + dir * (a.len * t) + normal * (a.len * arch + w * camber) + side * (s * w)
    };
    let uv = |t: f32, s: f32| -> [f32; 2] {
        let si = if a.flip { -s } else { s };
        [(si + 1.0) * 0.5 * wrap.leaf_u, (t1 - t) / (t1 - t0).max(1e-3)]
    };
    let vcol = |t: f32, n: Vec3| -> [f32; 4] {
        let base_ao = 0.80 + 0.20 * (t.clamp(0.0, 1.0) / 0.28).clamp(0.0, 1.0);
        bake_shade(n, a.crown_ao * base_ao)
    };

    let t_dir = if a.flip { -side } else { side };
    let t_w = if a.flip { -1.0 } else { 1.0 };
    let tangent = [t_dir.x, t_dir.y, t_dir.z, t_w];

    for r in 0..rows {
        let ta = t0 + (t1 - t0) * r as f32 / rows as f32;
        let tb = t0 + (t1 - t0) * (r + 1) as f32 / rows as f32;
        for c in 0..cols.len() - 1 {
            let (sa, sb) = (cols[c], cols[c + 1]);
            let (p00, p10, p11, p01) = (pt(ta, sa), pt(ta, sb), pt(tb, sb), pt(tb, sa));
            let nrm = (p10 - p00).cross(p01 - p00).normalize_or(normal);
            let nrm = if nrm.dot(normal) < 0.0 { -nrm } else { nrm };
            let (c0, c1) = (vcol(ta, nrm), vcol(tb, nrm));
            tri(&mut b.pos, &mut b.norm, &mut b.col, p00, p10, p11, c0, c0, c1);
            tri(&mut b.pos, &mut b.norm, &mut b.col, p00, p11, p01, c0, c1, c1);
            b.uv.extend([uv(ta, sa), uv(ta, sb), uv(tb, sb), uv(ta, sa), uv(tb, sb), uv(tb, sa)]);
            b.tan.extend([tangent; 6]);
        }
    }
}

/// Add one sculpted, tapered 3D botanical leaf/frond blade with paper-craft UVs and tangents.
fn add_unskinned_leaf(b: &mut Buf, a: &LeafAnchor) {
    let dir = a.dir.normalize_or(Vec3::X);
    let side = dir.cross(a.normal).normalize_or(dir.cross(Vec3::Y).normalize_or(Vec3::Z));
    let normal = side.cross(dir).normalize_or(Vec3::Y);
    let max_w = a.len * if a.narrow { 0.22 } else { 0.38 };
    const STEPS: [f32; 7] = [0.0, 0.14, 0.30, 0.48, 0.66, 0.84, 1.0];
    let profile = |t: f32| -> f32 {
        if a.narrow {
            // Arching frond / strap blade: gentle taper to a fine tip.
            (t * PI).sin().max(0.0).powf(0.65)
        } else {
            // Broad botanical ovate-acuminate blade: widest below the middle, crisp pointed tip.
            let s = (t * PI).sin().max(0.0).powf(0.80);
            s * (1.16 - 0.34 * t)
        }
    };
    let row = |t: f32| -> (Vec3, Vec3, Vec3) {
        let arch = (t * PI).sin() * 0.14 - t * t * (0.12 + a.droop * 0.45);
        let mid = a.base + dir * (a.len * t) + normal * (a.len * arch);
        let w = profile(t) * max_w;
        let fold = normal * (w * 0.26);
        (mid, mid - side * w + fold, mid + side * w + fold)
    };
    let tangent = [side.x, side.y, side.z, 1.0];

    let mut prev = row(STEPS[0]);
    for k in 1..STEPS.len() {
        let t0 = STEPS[k - 1];
        let t1 = STEPS[k];
        let cur = row(t1);
        let base_ao0 = 0.80 + 0.20 * (t0 / 0.28).clamp(0.0, 1.0);
        let base_ao1 = 0.80 + 0.20 * (t1 / 0.28).clamp(0.0, 1.0);
        let nl = (prev.1 - prev.0).cross(cur.0 - prev.0).normalize_or(normal);
        let nl = if nl.dot(normal) < 0.0 { -nl } else { nl };
        let nr = (cur.0 - prev.0).cross(prev.2 - prev.0).normalize_or(normal);
        let nr = if nr.dot(normal) < 0.0 { -nr } else { nr };
        let (cl0, cl1) = (bake_shade(nl, a.crown_ao * base_ao0), bake_shade(nl, a.crown_ao * base_ao1));
        let (cr0, cr1) = (bake_shade(nr, a.crown_ao * base_ao0), bake_shade(nr, a.crown_ao * base_ao1));
        // Left half
        tri(&mut b.pos, &mut b.norm, &mut b.col, prev.0, prev.1, cur.1, cl0, cl0, cl1);
        tri(&mut b.pos, &mut b.norm, &mut b.col, prev.0, cur.1, cur.0, cl0, cl1, cl1);
        // Right half
        tri(&mut b.pos, &mut b.norm, &mut b.col, prev.0, cur.2, prev.2, cr0, cr1, cr0);
        tri(&mut b.pos, &mut b.norm, &mut b.col, prev.0, cur.0, cur.2, cr0, cr1, cr1);
        let (v0, v1) = (1.0 - t0, 1.0 - t1);
        b.uv.extend([
            [0.5, v0], [0.0, v0], [0.0, v1], [0.5, v0], [0.0, v1], [0.5, v1],
            [0.5, v0], [1.0, v1], [1.0, v0], [0.5, v0], [0.5, v1], [1.0, v1],
        ]);
        b.tan.extend([tangent; 12]);
        prev = cur;
    }
}

/// Add one sculpted 5-petal cupped 3D botanical blossom at a `BloomAnchor` (works unskinned or textured).
fn add_blossom(b: &mut Buf, a: &BloomAnchor) {
    let up = a.dir.normalize_or(Vec3::Y);
    let side = if up.y.abs() < 0.92 { up.cross(Vec3::Y).normalize() } else { up.cross(Vec3::X).normalize() };
    let fwd = side.cross(up);
    let r = a.size;
    // 5 cupped petals arranged around the blossom center.
    for k in 0..5 {
        let ang = k as f32 / 5.0 * TAU;
        let out = side * ang.cos() + fwd * ang.sin();
        let perp = side * (-ang.sin()) + fwd * ang.cos();
        let base = a.pos + out * (r * 0.14);
        let mid_l = a.pos + out * (r * 0.62) - perp * (r * 0.38) + up * (r * 0.08);
        let mid_r = a.pos + out * (r * 0.62) + perp * (r * 0.38) + up * (r * 0.08);
        let tip = a.pos + out * (r * 1.05) + up * (r * 0.06);
        let nrm = (mid_r - base).cross(tip - base).normalize_or(up);
        let nrm = if nrm.dot(up) < 0.0 { -nrm } else { nrm };
        let c_base = bake_shade(nrm, 0.82);
        let c_tip = bake_shade(nrm, 1.05);
        tri(&mut b.pos, &mut b.norm, &mut b.col, base, mid_l, tip, c_base, c_tip, c_tip);
        tri(&mut b.pos, &mut b.norm, &mut b.col, base, tip, mid_r, c_base, c_tip, c_tip);
        b.uv.extend([[0.5, 0.0], [0.0, 0.55], [0.5, 1.0], [0.5, 0.0], [0.5, 1.0], [1.0, 0.55]]);
    }
}

/// Add a hanging cluster of 3 faceted 3D fruits / seed pods beneath a `BloomAnchor`.
/// Slightly oblate in normalized space so tall tree height scaling keeps fruits plump and round.
fn add_fruit_cluster(b: &mut Buf, a: &BloomAnchor) {
    let r = a.size * 0.52;
    let ry = r * 0.36;
    for k in 0..3 {
        let ang = k as f32 * TAU / 3.0 + 0.5;
        let center = a.pos + Vec3::new(ang.cos() * r * 0.85, -ry * (1.2 + 0.5 * (k as f32)), ang.sin() * r * 0.85);
        let top = center + Vec3::Y * ry;
        let bot = center - Vec3::Y * (ry * 1.15);
        let ring = |i: usize| {
            let ea = i as f32 / 5.0 * TAU;
            center + Vec3::new(ea.cos() * r * 0.72, 0.0, ea.sin() * r * 0.72)
        };
        for i in 0..5 {
            let (p0, p1) = (ring(i), ring(i + 1));
            let nt = (p0 - top).cross(p1 - top).normalize_or(Vec3::Y);
            let nb = (p1 - bot).cross(p0 - bot).normalize_or(-Vec3::Y);
            let ct = bake_shade(nt, 0.98);
            let cb = bake_shade(nb, 0.72);
            tri(&mut b.pos, &mut b.norm, &mut b.col, top, p0, p1, ct, ct, ct);
            tri(&mut b.pos, &mut b.norm, &mut b.col, bot, p1, p0, cb, cb, cb);
            b.uv.extend([[0.5, 1.0], [0.0, 0.5], [1.0, 0.5], [0.5, 0.0], [1.0, 0.5], [0.0, 0.5]]);
        }
    }
}

/// Build the standalone (unskinned) 3D framework for `(plan, variant)`: `(wood_mesh, unskinned_foliage_mesh)`.
pub fn build_unskinned(plan: BodyPlan, variant: usize) -> (Mesh, Mesh) {
    let (wood, anchors, _) = build_skeleton(plan, variant);
    let mut fol = Buf::default();
    for a in &anchors {
        add_unskinned_leaf(&mut fol, a);
    }
    (wood, fol.finish())
}

/// Build the organ-wrapped 3D foliage mesh for `(plan, variant)` matching a specific `OrganCard`'s
/// exact UV layout and aspect ratio, positioned on the exact same 3D skeleton as `build_unskinned`.
pub fn build_card_foliage(plan: BodyPlan, variant: usize, wrap: LeafWrap) -> Mesh {
    let (_, anchors, _) = build_skeleton(plan, variant);
    let mut fol = Buf::default();
    for a in &anchors {
        add_card_leaf(&mut fol, a, wrap);
    }
    fol.finish()
}

/// Build the 3D blossom clusters anchored to `(plan, variant)`'s real branch tips / inflorescences.
pub fn build_flowers(plan: BodyPlan, variant: usize) -> Mesh {
    let (_, _, blooms) = build_skeleton(plan, variant);
    let mut buf = Buf::default();
    for a in &blooms {
        add_blossom(&mut buf, a);
    }
    buf.finish()
}

/// Build the 3D hanging fruit / seed-pod clusters anchored beneath `(plan, variant)`'s bloom sites.
pub fn build_fruit(plan: BodyPlan, variant: usize) -> Mesh {
    let (_, _, blooms) = build_skeleton(plan, variant);
    let mut buf = Buf::default();
    for a in &blooms {
        add_fruit_cluster(&mut buf, a);
    }
    buf.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn assert_valid(m: &Mesh, label: &str, min_verts: usize) {
        let Some(VertexAttributeValues::Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("{label}: missing positions");
        };
        assert!(pos.len() >= min_verts, "{label}: too few vertices ({})", pos.len());
        assert!(pos.iter().all(|p| p.iter().all(|v| v.is_finite())), "{label}: non-finite vertex");
        let Some(VertexAttributeValues::Float32x2(uv)) = m.attribute(Mesh::ATTRIBUTE_UV_0) else {
            panic!("{label}: missing UVs");
        };
        assert_eq!(uv.len(), pos.len(), "{label}: UV count mismatch");
    }

    #[test]
    fn every_body_plan_builds_valid_unskinned_and_wrapped_3d_meshes() {
        for plan in BodyPlan::ALL {
            for v in 0..VARIANTS {
                let (wood, fol_raw) = build_unskinned(plan, v);
                assert_valid(&wood, &format!("{plan:?}[{v}] wood"), 18);
                let min_fol = if plan == BodyPlan::ColumnarCactus { 0 } else { 18 };
                assert_valid(&fol_raw, &format!("{plan:?}[{v}] unskinned foliage"), min_fol);
                let fol_card = build_card_foliage(plan, v, LeafWrap::default());
                assert_valid(&fol_card, &format!("{plan:?}[{v}] card foliage"), min_fol);
                let fl = build_flowers(plan, v);
                let fr = build_fruit(plan, v);
                let min_bf = if matches!(plan, BodyPlan::Seedling | BodyPlan::Fern) { 0 } else { 15 };
                assert_valid(&fl, &format!("{plan:?}[{v}] flowers"), min_bf);
                assert_valid(&fr, &format!("{plan:?}[{v}] fruit"), min_bf);
            }
        }
    }
}
