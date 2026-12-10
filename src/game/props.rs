//! Extra ground props, placed from the soil when a world is made: stumps, pebbles, mossy boulders,
//! anthills, seed-head grass and clover in the woodland; bromeliads, giant leaves, pitcher plants,
//! termite mounds and root ridges in the rainforest. Both sets are placed; the ones that do not
//! belong to the game's biome are scaled to nothing (so the Gaea switch changes the look at once).
//! Colours live in the vertices (from the palette); one white material serves them all.

use super::below::Decor;
use super::gaea::GaeaView;
use super::palette::{self as pal, hash01, mix, shade};
use super::saves::WorldGen;
use super::scene::{build_mesh, lin, tri, Tuft};
use super::Sim;
use bevy::prelude::*;
use rand::{Rng, SeedableRng};
use std::f32::consts::{PI, TAU};

pub struct PropsPlugin;

impl Plugin for PropsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_props)
            .add_systems(Update, (place_props.after(super::scene::regen_scene), show_props.after(place_props)));
    }
}

/// A prop and the size it has when shown.
#[derive(Component)]
struct Prop {
    /// The biome it belongs to: None both, Some(false) the woodland, Some(true) the rainforest.
    only: Option<bool>,
    scale: Vec3,
}

#[derive(Resource)]
struct PropAssets {
    mat: Handle<StandardMaterial>,
    stump: Handle<Mesh>,
    pebbles: Handle<Mesh>,
    boulder: Handle<Mesh>,
    anthill: Handle<Mesh>,
    seed_grass: Handle<Mesh>,
    clover: Handle<Mesh>,
    bromeliad: Handle<Mesh>,
    giant_leaf: Handle<Mesh>,
    pitcher: Handle<Mesh>,
    termite: Handle<Mesh>,
    ridge: Handle<Mesh>,
    branch: Handle<Mesh>,
    thistle: Handle<Mesh>,
    toadstools: Handle<Mesh>,
    fiddleheads: Handle<Mesh>,
    orchid: Handle<Mesh>,
    frond: Handle<Mesh>,
    liana: Handle<Mesh>,
}

fn setup_props(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut add = |m: Mesh| meshes.add(m);
    let a = PropAssets {
        mat: materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() }),
        stump: add(stump_mesh()),
        pebbles: add(pebbles_mesh()),
        boulder: add(boulder_mesh()),
        anthill: add(anthill_mesh()),
        seed_grass: add(seed_grass_mesh()),
        clover: add(clover_mesh()),
        bromeliad: add(bromeliad_mesh()),
        giant_leaf: add(giant_leaf_mesh()),
        pitcher: add(pitcher_mesh()),
        termite: add(termite_mesh()),
        ridge: add(ridge_mesh()),
        branch: add(branch_mesh()),
        thistle: add(thistle_mesh()),
        toadstools: add(toadstools_mesh()),
        fiddleheads: add(fiddleheads_mesh()),
        orchid: add(orchid_mesh()),
        frond: add(frond_mesh()),
        liana: add(liana_mesh()),
    };
    commands.insert_resource(a);
}

/// Every prop mesh, for the size test.
#[cfg(test)]
fn all_meshes() -> Vec<(&'static str, Mesh)> {
    vec![
        ("stump", stump_mesh()),
        ("pebbles", pebbles_mesh()),
        ("boulder", boulder_mesh()),
        ("anthill", anthill_mesh()),
        ("seed grass", seed_grass_mesh()),
        ("clover", clover_mesh()),
        ("bromeliad", bromeliad_mesh()),
        ("giant leaf", giant_leaf_mesh()),
        ("pitcher", pitcher_mesh()),
        ("termite", termite_mesh()),
        ("ridge", ridge_mesh()),
        ("branch", branch_mesh()),
        ("thistle", thistle_mesh()),
        ("toadstools", toadstools_mesh()),
        ("fiddleheads", fiddleheads_mesh()),
        ("orchid", orchid_mesh()),
        ("frond", frond_mesh()),
        ("liana", liana_mesh()),
    ]
}

// ---------------------------------------------------------------- building blocks

struct B {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    c: Vec<[f32; 4]>,
}

impl B {
    fn new() -> Self {
        B { p: Vec::new(), n: Vec::new(), c: Vec::new() }
    }
    #[allow(clippy::too_many_arguments)]
    fn t(&mut self, a: Vec3, b: Vec3, c: Vec3, ca: [f32; 4], cb: [f32; 4], cc: [f32; 4]) {
        tri(&mut self.p, &mut self.n, &mut self.c, a, b, c, ca, cb, cc);
    }
    fn mesh(self) -> Mesh {
        build_mesh(self.p, self.n, self.c)
    }
}

/// A point on a slightly irregular ring (n points) at height y.
fn ring(y: f32, r: f32, k: usize, n: usize, wob: f32, seed: u32) -> Vec3 {
    let k = k % n;
    let a = k as f32 / n as f32 * TAU;
    let rr = r * (1.0 + (hash01(k as u32 + seed * 31, 17) - 0.5) * wob);
    Vec3::new(a.cos() * rr, y, a.sin() * rr)
}

/// A lumpy solid of revolution: rings of (height, radius, colour), optionally closed by an apex.
fn lathe(b: &mut B, rings: &[(f32, f32, Color)], n: usize, wob: f32, seed: u32, apex: Option<(f32, Color)>, off: Vec3) {
    let col = |c: Color, k: usize, j: usize| lin(shade(c, 0.9 + hash01((k % n) as u32 * 7 + j as u32 + seed * 13, 5) * 0.2));
    for j in 0..rings.len() - 1 {
        let (y0, r0, c0) = rings[j];
        let (y1, r1, c1) = rings[j + 1];
        let s0 = seed + j as u32;
        for k in 0..n {
            let a0 = ring(y0, r0, k, n, wob, s0) + off;
            let a1 = ring(y0, r0, k + 1, n, wob, s0) + off;
            let b0 = ring(y1, r1, k, n, wob, s0 + 1) + off;
            let b1 = ring(y1, r1, k + 1, n, wob, s0 + 1) + off;
            b.t(a0, b0, b1, col(c0, k, j), col(c1, k, j + 1), col(c1, k + 1, j + 1));
            b.t(a0, b1, a1, col(c0, k, j), col(c1, k + 1, j + 1), col(c0, k + 1, j));
        }
    }
    if let Some((ay, ac)) = apex {
        let j = rings.len() - 1;
        let (y, r, c) = rings[j];
        for k in 0..n {
            let p0 = ring(y, r, k, n, wob, seed + j as u32) + off;
            let p1 = ring(y, r, k + 1, n, wob, seed + j as u32) + off;
            b.t(p0, Vec3::new(0.0, ay, 0.0) + off, p1, col(c, k, j), lin(ac), col(c, k + 1, j));
        }
    }
}

/// A flat blade from base to tip, widest at the middle, seen from both sides.
#[allow(clippy::too_many_arguments)]
fn blade(b: &mut B, base: Vec3, mid: Vec3, tip: Vec3, side: Vec3, w0: f32, w: f32, c0: [f32; 4], c1: [f32; 4], c2: [f32; 4]) {
    b.t(base - side * w0, mid - side * w, mid + side * w, c0, c1, c1);
    b.t(base - side * w0, mid + side * w, base + side * w0, c0, c1, c0);
    b.t(mid - side * w, tip, mid + side * w, c1, c2, c1);
}

// ---------------------------------------------------------------- woodland props

/// A cut stump (radius 1, height 0.8): flared foot, pale cut top with a ring and a patch of moss.
fn stump_mesh() -> Mesh {
    let mut b = B::new();
    let bark = pal::BARK_OLD;
    lathe(&mut b, &[(0.0, 1.25, shade(bark, 0.8)), (0.18, 1.0, bark), (0.8, 0.9, shade(bark, 1.1))], 8, 0.18, 3, None, Vec3::ZERO);
    let top = 0.8;
    let wood = lin(pal::WOOD_END);
    let core = lin(shade(pal::WOOD_END, 0.7));
    let rim_colour = |k: usize| lin(if hash01((k % 8) as u32, 41) < 0.45 { mix(pal::WOOD_END, pal::MOSS, 0.8) } else { shade(pal::WOOD_END, 0.8) });
    for k in 0..8 {
        let (o0, o1) = (ring(top, 0.9, k, 8, 0.18, 5), ring(top, 0.9, k + 1, 8, 0.18, 5));
        let (i0, i1) = (ring(top + 0.02, 0.5, k, 8, 0.1, 9), ring(top + 0.02, 0.5, k + 1, 8, 0.1, 9));
        b.t(o0, i0, i1, rim_colour(k), wood, wood);
        b.t(o0, i1, o1, rim_colour(k), wood, rim_colour(k + 1));
        b.t(i0, Vec3::new(0.0, top + 0.04, 0.0), i1, wood, core, wood);
    }
    b.mesh()
}

/// A small heap of four pebbles (about 1 across).
fn pebbles_mesh() -> Mesh {
    let mut b = B::new();
    for (i, &(ox, oz, r)) in [(0.0f32, 0.0f32, 0.35f32), (0.55, 0.2, 0.22), (-0.4, 0.45, 0.18), (0.15, -0.5, 0.25)].iter().enumerate() {
        let c = if i % 2 == 0 { pal::ROCK } else { pal::ROCK_DARK };
        lathe(&mut b, &[(0.0, r, shade(c, 0.8)), (r * 0.5, r * 0.9, c)], 6, 0.25, i as u32 * 3 + 1, Some((r * 0.85, shade(c, 1.1))), Vec3::new(ox, 0.0, oz));
    }
    b.mesh()
}

/// A rounded boulder (radius 1, height 1) with a mossy top.
fn boulder_mesh() -> Mesh {
    let mut b = B::new();
    lathe(
        &mut b,
        &[(0.0, 1.0, pal::ROCK_DARK), (0.4, 0.95, pal::ROCK), (0.75, 0.7, mix(pal::ROCK, pal::MOSS, 0.55)), (0.92, 0.35, mix(pal::ROCK, pal::MOSS, 0.85))],
        9,
        0.25,
        11,
        Some((1.0, pal::MOSS)),
        Vec3::ZERO,
    );
    b.mesh()
}

/// An anthill: a low mound of fine soil with a dark crater at the top.
fn anthill_mesh() -> Mesh {
    let mut b = B::new();
    let soil = pal::ANTHILL;
    lathe(&mut b, &[(0.0, 1.0, shade(soil, 0.75)), (0.25, 0.7, soil), (0.42, 0.22, shade(soil, 1.1))], 9, 0.2, 21, None, Vec3::ZERO);
    let dark = lin(shade(soil, 0.3));
    let lip = lin(shade(soil, 1.05));
    for k in 0..9 {
        let (r0, r1) = (ring(0.42, 0.22, k, 9, 0.2, 23), ring(0.42, 0.22, k + 1, 9, 0.2, 23));
        let (h0, h1) = (ring(0.33, 0.1, k, 9, 0.0, 0), ring(0.33, 0.1, k + 1, 9, 0.0, 0));
        b.t(r0, h0, h1, lip, dark, dark);
        b.t(r0, h1, r1, lip, dark, lip);
        b.t(h0, Vec3::new(0.0, 0.26, 0.0), h1, dark, dark, dark);
    }
    b.mesh()
}

/// Tall grass gone to seed (height 1): six stems with golden seed heads.
fn seed_grass_mesh() -> Mesh {
    let mut b = B::new();
    let (s0, s1) = (lin(pal::STEM_GREEN), lin(pal::DRY_GRASS));
    for k in 0..6u32 {
        let a = k as f32 / 6.0 * TAU + (k as f32 * 1.9).sin() * 0.3;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let lean = 0.1 + 0.07 * (k % 3) as f32;
        let h = 0.75 + 0.25 * hash01(k, 61);
        let base = out * 0.08;
        let top = base + out * lean + Vec3::Y * h;
        let mid = (base + top) * 0.5 + out * 0.03;
        blade(&mut b, base, mid, top, side, 0.025, 0.02, s0, s0, s1);
        // The seed head: a slim diamond with a few drooping grains.
        let head = lin(shade(pal::SEED_HEAD, 0.9 + hash01(k, 62) * 0.2));
        let tipc = lin(shade(pal::SEED_HEAD, 1.15));
        let c = top + Vec3::Y * 0.08;
        let pts: Vec<Vec3> = (0..4).map(|m| c + (out * (m as f32 * PI / 2.0).cos() + side * (m as f32 * PI / 2.0).sin()) * 0.035).collect();
        for m in 0..4 {
            b.t(top, pts[m], pts[(m + 1) % 4], head, head, head);
            b.t(top + Vec3::Y * 0.22, pts[(m + 1) % 4], pts[m], tipc, head, head);
        }
        // One broad leaf low on the stem.
        let lb = base + Vec3::Y * 0.1;
        let lt = lb + out * 0.28 + Vec3::Y * 0.22;
        blade(&mut b, lb, (lb + lt) * 0.5, lt, side, 0.02, 0.035, s0, s0, s1);
    }
    b.mesh()
}

/// A patch of clover (radius about 0.8): three-lobed leaves lying on the ground, two white blooms.
fn clover_mesh() -> Mesh {
    let mut b = B::new();
    let leaf = pal::CLOVER_LEAF;
    for k in 0..7u32 {
        let a = k as f32 / 7.0 * TAU + hash01(k, 71) * 0.5;
        let rad = 0.18 + 0.5 * hash01(k, 72);
        let c = Vec3::new(a.cos() * rad, 0.02 + 0.01 * hash01(k, 73), a.sin() * rad);
        let turn = hash01(k, 74) * TAU;
        let heart = lin(shade(leaf, 1.3));
        for l in 0..3 {
            let la = turn + l as f32 * TAU / 3.0;
            let d = Vec3::new(la.cos(), 0.0, la.sin());
            let s = Vec3::new(-la.sin(), 0.0, la.cos());
            let edge = lin(shade(leaf, 0.8 + 0.3 * hash01(k * 3 + l, 75)));
            b.t(c, c + d * 0.13 + s * 0.09 + Vec3::Y * 0.02, c + d * 0.24, heart, edge, edge);
            b.t(c, c + d * 0.24, c + d * 0.13 - s * 0.09 + Vec3::Y * 0.02, heart, edge, edge);
        }
    }
    let (white, gold) = (lin(pal::CLOVER_BLOOM), lin(pal::FLOWER_CENTRE));
    for (k, &(bx, bz)) in [(0.25f32, 0.3f32), (-0.35, -0.2)].iter().enumerate() {
        let base = Vec3::new(bx, 0.02, bz);
        let top = base + Vec3::Y * (0.2 + 0.05 * k as f32);
        let stem = lin(pal::FLOWER_STEM);
        b.t(base - Vec3::X * 0.01, top, base + Vec3::X * 0.01, stem, stem, stem);
        for m in 0..6 {
            let a0 = m as f32 / 6.0 * TAU;
            let a1 = (m + 1) as f32 / 6.0 * TAU;
            b.t(top + Vec3::Y * 0.05, top + Vec3::new(a0.cos(), 0.0, a0.sin()) * 0.06, top + Vec3::new(a1.cos(), 0.0, a1.sin()) * 0.06, gold, white, white);
        }
    }
    b.mesh()
}

// ---------------------------------------------------------------- rainforest props

/// A bromeliad (radius 1, height about 0.7): a rosette of arching blades round a red heart.
fn bromeliad_mesh() -> Mesh {
    let mut b = B::new();
    let heart = lin(pal::BROMELIAD_HEART);
    for k in 0..9u32 {
        let a = k as f32 / 9.0 * TAU + hash01(k, 81) * 0.4;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let reach = 0.85 + 0.25 * hash01(k, 82);
        let base = out * 0.05 + Vec3::Y * 0.12;
        let mid = out * 0.45 + Vec3::Y * (0.5 + 0.15 * hash01(k, 83));
        let tip = out * reach + Vec3::Y * (0.32 + 0.2 * hash01(k, 84));
        let leaf = shade(pal::RF_TUFTS[(k % 4) as usize], 1.05);
        blade(&mut b, base, mid, tip, side, 0.03, 0.1, lin(mix(leaf, pal::BROMELIAD_HEART, 0.45)), lin(leaf), lin(shade(leaf, 0.8)));
    }
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        b.t(out * 0.04 + side * 0.03 + Vec3::Y * 0.1, out * 0.1 + Vec3::Y * 0.55, out * 0.04 - side * 0.03 + Vec3::Y * 0.1, lin(shade(pal::BROMELIAD_HEART, 0.8)), heart, lin(shade(pal::BROMELIAD_HEART, 0.8)));
    }
    b.mesh()
}

/// A giant heart-shaped leaf on a long stalk (height about 1.1, reach about 0.9).
fn giant_leaf_mesh() -> Mesh {
    let mut b = B::new();
    let stem = lin(pal::STEM_GREEN);
    let top = Vec3::new(0.2, 0.85, 0.0);
    for s in [Vec3::X, Vec3::Z] {
        b.t(-s * 0.03, top - s * 0.02, top + s * 0.02, stem, stem, stem);
        b.t(-s * 0.03, top + s * 0.02, s * 0.03, stem, stem, stem);
    }
    let tilt = Quat::from_rotation_z(-0.4);
    let centre = top + tilt * Vec3::new(0.32, 0.0, 0.0);
    let n = 12;
    let base_leaf = pal::RF_TUFTS[1];
    let edge = |k: usize| {
        let a = k as f32 / n as f32 * TAU;
        let notch = if k % n == 0 { 0.5 } else { 1.0 };
        centre + tilt * Vec3::new(-a.cos() * 0.6 * notch, 0.0, a.sin() * 0.45 * notch)
    };
    let mid = lin(mix(base_leaf, pal::VEIN, 0.35));
    for k in 0..n {
        let cl = |m: usize| lin(shade(base_leaf, 0.82 + 0.3 * hash01(m as u32 % n as u32, 91)));
        b.t(centre, edge(k), edge(k + 1), mid, cl(k), cl(k + 1));
    }
    b.mesh()
}

/// A cluster-ready pitcher plant: three urns of different heights and a few strap leaves.
fn pitcher_mesh() -> Mesh {
    let mut b = B::new();
    for (i, &(ox, oz, h)) in [(0.0f32, 0.0f32, 0.8f32), (0.38, 0.15, 0.55), (-0.3, 0.25, 0.45)].iter().enumerate() {
        let green = shade(pal::RF_TUFTS[2], 1.0);
        let lip = pal::PITCHER_LIP;
        lathe(
            &mut b,
            &[(0.0, 0.09, shade(green, 0.8)), (h * 0.3, 0.2, green), (h * 0.6, 0.14, mix(green, lip, 0.4)), (h * 0.9, 0.17, lip)],
            7,
            0.1,
            41 + i as u32 * 5,
            Some((h * 0.8, shade(lip, 0.35))),
            Vec3::new(ox, 0.0, oz),
        );
        // The lid, tilted back over the mouth.
        let c = Vec3::new(ox, h * 0.97, oz);
        let lidc = lin(shade(lip, 1.1));
        b.t(c + Vec3::new(-0.16, 0.0, 0.1), c + Vec3::new(0.16, 0.0, 0.1), c + Vec3::new(0.0, 0.14, 0.28), lidc, lidc, lidc);
    }
    for k in 0..4u32 {
        let a = k as f32 / 4.0 * TAU + 0.5;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let g = pal::RF_TUFTS[3];
        blade(&mut b, out * 0.1 + Vec3::Y * 0.02, out * 0.5 + Vec3::Y * 0.18, out * 0.95 + Vec3::Y * 0.05, side, 0.03, 0.07, lin(shade(g, 0.8)), lin(g), lin(shade(g, 1.1)));
    }
    b.mesh()
}

/// A termite mound (radius 1, height 1.6): a lumpy tower of laterite with a few side buttresses.
fn termite_mesh() -> Mesh {
    let mut b = B::new();
    let t = pal::TERMITE;
    lathe(
        &mut b,
        &[(0.0, 1.0, shade(t, 0.75)), (0.35, 0.78, t), (0.75, 0.5, shade(t, 1.1)), (1.15, 0.28, t), (1.45, 0.1, shade(t, 1.15))],
        8,
        0.3,
        31,
        Some((1.6, shade(t, 1.2))),
        Vec3::ZERO,
    );
    for (i, &(ox, oz, r)) in [(0.8f32, 0.1f32, 0.3f32), (-0.6, 0.5, 0.25), (-0.2, -0.75, 0.28)].iter().enumerate() {
        lathe(&mut b, &[(0.0, r, shade(t, 0.8)), (r * 0.8, r * 0.7, t)], 6, 0.3, 51 + i as u32 * 3, Some((r * 1.3, shade(t, 1.1))), Vec3::new(ox, 0.0, oz));
    }
    b.mesh()
}

/// A buttress root running over the ground (length 1 along x, height about 0.5): bark, moss on top.
fn ridge_mesh() -> Mesh {
    let mut b = B::new();
    let (segs, around) = (6usize, 5usize);
    let point = |j: usize, m: usize| {
        let x = j as f32 / segs as f32 - 0.5;
        let r = 0.5 * (PI * j as f32 / segs as f32).sin().max(0.12);
        let a = m as f32 / around as f32 * PI;
        Vec3::new(x, a.sin() * r, a.cos() * r * 0.8)
    };
    let colour = |j: usize, m: usize| {
        let up = (m as f32 / around as f32 * PI).sin();
        let moss = ((up - 0.5) * 1.5).clamp(0.0, 1.0) * 0.6;
        lin(shade(mix(pal::BARK_OLD, pal::MOSS, moss), 0.85 + hash01((j * 7 + m) as u32, 95) * 0.25))
    };
    for j in 0..segs {
        for m in 0..around {
            let (a0, a1, b0, b1) = (point(j, m), point(j, m + 1), point(j + 1, m), point(j + 1, m + 1));
            b.t(a0, b0, b1, colour(j, m), colour(j + 1, m), colour(j + 1, m + 1));
            b.t(a0, b1, a1, colour(j, m), colour(j + 1, m + 1), colour(j, m + 1));
        }
    }
    b.mesh()
}


/// A tapered tube from a to b (n sides), one colour shaded a little per side.
fn tube(b: &mut B, a: Vec3, e: Vec3, ra: f32, re: f32, n: usize, c: Color, seed: u32) {
    let axis = (e - a).normalize_or_zero();
    if axis == Vec3::ZERO {
        return;
    }
    let side = if axis.y.abs() < 0.95 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
    let up = axis.cross(side);
    let at = |cen: Vec3, r: f32, k: usize| {
        let t = (k % n) as f32 / n as f32 * TAU;
        cen + (side * t.cos() + up * t.sin()) * r
    };
    for k in 0..n {
        let tone = lin(shade(c, 0.85 + hash01(seed + k as u32, 21) * 0.3));
        b.t(at(a, ra, k), at(e, re, k), at(e, re, k + 1), tone, tone, tone);
        b.t(at(a, ra, k), at(e, re, k + 1), at(a, ra, k + 1), tone, tone, tone);
    }
}

/// A fallen branch (length 1 along x) with a fork and two twigs.
fn branch_mesh() -> Mesh {
    let mut b = B::new();
    let bark = pal::BARK_OLD;
    tube(&mut b, Vec3::new(-0.5, 0.03, 0.0), Vec3::new(0.5, 0.02, 0.04), 0.035, 0.015, 5, bark, 1);
    tube(&mut b, Vec3::new(-0.1, 0.04, 0.0), Vec3::new(0.15, 0.1, 0.3), 0.018, 0.008, 4, bark, 5);
    tube(&mut b, Vec3::new(0.2, 0.03, 0.02), Vec3::new(0.4, 0.09, -0.22), 0.014, 0.006, 4, bark, 9);
    tube(&mut b, Vec3::new(-0.35, 0.04, 0.0), Vec3::new(-0.45, 0.1, -0.2), 0.012, 0.005, 4, shade(bark, 0.9), 13);
    let end = lin(pal::WOOD_END);
    b.t(Vec3::new(-0.5, 0.03, 0.0), Vec3::new(-0.5, 0.065, 0.0), Vec3::new(-0.5, 0.03, 0.035), end, end, end);
    b.mesh()
}

/// A thistle (height 1): spiky leaves low, a stem, a purple head with a green cup.
fn thistle_mesh() -> Mesh {
    let mut b = B::new();
    let g = pal::STEM_GREEN;
    for k in 0..5u32 {
        let a = k as f32 / 5.0 * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        blade(&mut b, out * 0.03 + Vec3::Y * 0.02, out * 0.25 + Vec3::Y * 0.2, out * 0.45 + Vec3::Y * 0.12, side, 0.02, 0.07, lin(shade(g, 0.8)), lin(g), lin(shade(g, 1.15)));
    }
    let top = Vec3::new(0.0, 0.8, 0.0);
    tube(&mut b, Vec3::new(0.0, 0.0, 0.0), top, 0.025, 0.015, 4, g, 3);
    let cup = lin(shade(g, 0.9));
    let bloom = lin(pal::FLOWERS[2]);
    for k in 0..7 {
        let a0 = k as f32 / 7.0 * TAU;
        let a1 = (k + 1) as f32 / 7.0 * TAU;
        let p0 = top + Vec3::new(a0.cos(), 0.0, a0.sin()) * 0.07;
        let p1 = top + Vec3::new(a1.cos(), 0.0, a1.sin()) * 0.07;
        b.t(top - Vec3::Y * 0.04, p1, p0, cup, cup, cup);
        // The purple brush on top: a spiky fan.
        b.t(p0 + Vec3::Y * 0.02, top + Vec3::Y * (0.16 + 0.04 * (k % 2) as f32), p1 + Vec3::Y * 0.02, bloom, lin(shade(pal::FLOWERS[2], 1.2)), bloom);
    }
    b.mesh()
}

/// A fairy ring of nine small toadstools (radius about 0.8).
fn toadstools_mesh() -> Mesh {
    let mut b = B::new();
    for k in 0..9u32 {
        let a = k as f32 / 9.0 * TAU + hash01(k, 31) * 0.3;
        let r = 0.7 + 0.15 * hash01(k, 32);
        let off = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let s = 0.7 + 0.6 * hash01(k, 33);
        lathe(&mut b, &[(0.0, 0.04 * s, pal::MUSHROOM_STEM), (0.14 * s, 0.032 * s, pal::MUSHROOM_STEM)], 5, 0.1, k, None, off);
        lathe(
            &mut b,
            &[(0.12 * s, 0.13 * s, mix(pal::MUSHROOM_CAP, pal::MUSHROOM_STEM, 0.45)), (0.19 * s, 0.1 * s, pal::MUSHROOM_CAP)],
            6,
            0.1,
            k + 40,
            Some((0.23 * s, pal::MUSHROOM_CAP)),
            off,
        );
    }
    b.mesh()
}

/// Four unrolling fern fiddleheads (height about 0.6): curled green croziers.
fn fiddleheads_mesh() -> Mesh {
    let mut b = B::new();
    let g = pal::TUFTS[1];
    for k in 0..4u32 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let base = dir * 0.12;
        let mut prev = base;
        for s in 1..=8 {
            let t = s as f32 / 8.0;
            // Rises, then curls over and in on itself.
            let ang = t * t * 3.6;
            let p = base + Vec3::Y * (0.45 * t.min(0.7) + 0.08 * ang.sin()) + dir * (0.09 * (1.0 - ang.cos())) * t;
            tube(&mut b, prev, p, 0.022 * (1.0 - 0.6 * t), 0.022 * (1.0 - 0.6 * (t + 0.125)), 4, mix(g, pal::TIP_FRESH, t), k * 9 + s);
            prev = p;
        }
    }
    b.mesh()
}

/// An orchid (height about 0.8): two broad leaves and an arching spike of five blooms.
fn orchid_mesh() -> Mesh {
    let mut b = B::new();
    let g = pal::RF_TUFTS[1];
    for k in 0..2u32 {
        let a = k as f32 * PI + 0.5;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        blade(&mut b, out * 0.03 + Vec3::Y * 0.02, out * 0.3 + Vec3::Y * 0.22, out * 0.62 + Vec3::Y * 0.1, side, 0.03, 0.12, lin(shade(g, 0.8)), lin(g), lin(shade(g, 1.1)));
    }
    let mut prev = Vec3::new(0.0, 0.0, 0.0);
    for s in 1..=6 {
        let t = s as f32 / 6.0;
        let p = Vec3::new(0.35 * t * t, 0.7 * (1.0 - (1.0 - t) * (1.0 - t)), 0.0);
        tube(&mut b, prev, p, 0.014, 0.01, 4, pal::STEM_GREEN, 70 + s);
        if s >= 2 {
            // A bloom: five petals round a gold lip.
            let petal = lin(pal::RF_FLOWERS[2]);
            let lip = lin(pal::RF_FLOWERS[3]);
            for m in 0..5 {
                let a0 = m as f32 / 5.0 * TAU;
                let a1 = (m + 1) as f32 / 5.0 * TAU;
                b.t(p + Vec3::Y * 0.01, p + Vec3::new(a0.cos() * 0.09, 0.03, a0.sin() * 0.09), p + Vec3::new(a1.cos() * 0.09, 0.03, a1.sin() * 0.09), lip, petal, petal);
            }
        }
        prev = p;
    }
    b.mesh()
}

/// A fallen palm frond lying on the ground (length 1 along x): a rib with paired leaflets.
fn frond_mesh() -> Mesh {
    let mut b = B::new();
    let g = pal::RF_TUFTS[0];
    let rib = lin(shade(pal::STEM_GREEN, 0.9));
    for s in 0..10 {
        let x0 = -0.5 + s as f32 / 10.0;
        let x1 = x0 + 0.1;
        let y0 = 0.03 + 0.04 * (1.0 - (x0 * 2.0).abs());
        let y1 = 0.03 + 0.04 * (1.0 - (x1 * 2.0).abs());
        b.t(Vec3::new(x0, y0, -0.01), Vec3::new(x1, y1, -0.01), Vec3::new(x1, y1, 0.01), rib, rib, rib);
        b.t(Vec3::new(x0, y0, -0.01), Vec3::new(x1, y1, 0.01), Vec3::new(x0, y0, 0.01), rib, rib, rib);
        let len = 0.32 * (1.0 - ((x0 + 0.5) * 2.0 - 1.0).powi(2) * 0.6);
        for sd in [1.0f32, -1.0] {
            let base = Vec3::new(x0 + 0.03, y0, 0.0);
            let tip = base + Vec3::new(0.06, -0.02, sd * len);
            let w = lin(shade(g, 0.8 + 0.3 * hash01(s as u32 * 2 + (sd > 0.0) as u32, 51)));
            b.t(base, base + Vec3::new(0.05, 0.0, 0.0), tip, rib, w, w);
        }
    }
    b.mesh()
}

/// A liana creeping over the ground in a loop (about 1.6 across): a thick mossy vine with a few leaves.
fn liana_mesh() -> Mesh {
    let mut b = B::new();
    let pt = |t: f32| Vec3::new(-0.8 + 1.6 * t, 0.05 + 0.1 * (t * 9.0).sin().abs(), 0.35 * (t * 6.0).sin());
    let mut prev = pt(0.0);
    for s in 1..=16 {
        let t = s as f32 / 16.0;
        let p = pt(t);
        let r = 0.035 * (1.0 - 0.4 * t);
        tube(&mut b, prev, p, r, r * 0.95, 5, mix(pal::BARK_OLD, pal::MOSS, 0.45), s * 3);
        if s % 3 == 0 {
            let side = Vec3::Z * if s % 2 == 0 { 1.0 } else { -1.0 };
            let leaf = lin(shade(pal::RF_TUFTS[1], 0.9 + 0.2 * hash01(s, 61)));
            b.t(p, p + side * 0.22 + Vec3::Y * 0.1 + Vec3::X * 0.06, p + side * 0.12 + Vec3::X * 0.16 + Vec3::Y * 0.03, leaf, leaf, leaf);
        }
        prev = p;
    }
    b.mesh()
}

// ---------------------------------------------------------------- placement

#[allow(clippy::too_many_arguments)]
fn put(commands: &mut Commands, a: &PropAssets, mesh: &Handle<Mesh>, p: Vec3, scale: Vec3, yaw: f32, only: Option<bool>, shadow: bool, sway: bool) {
    let mut e = commands.spawn((
        Decor(Vec3::new(p.x, 0.0, p.z)),
        Prop { only, scale },
        Mesh3d(mesh.clone()),
        MeshMaterial3d(a.mat.clone()),
        Transform::from_translation(p).with_scale(Vec3::ZERO).with_rotation(Quat::from_rotation_y(yaw)),
    ));
    if !shadow {
        e.insert(bevy::light::NotShadowCaster);
    }
    if sway {
        e.insert(Tuft { yaw, phase: p.x * 1.1 + p.z * 0.9 });
    }
}

/// Place both biomes' props for the current world (once per world).
fn place_props(mut commands: Commands, sim: Res<Sim>, wg: Res<WorldGen>, mut seen: Local<Option<u64>>, assets: Option<Res<PropAssets>>) {
    if *seen == Some(wg.0) {
        return;
    }
    let Some(a) = assets else { return };
    *seen = Some(wg.0);
    let w = &sim.0;
    let po = w.player.origin;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(w.seed ^ 0x9209);
    for z in 0..crate::sim::world::GRID {
        for x in 0..crate::sim::world::GRID {
            let i = w.soil.idx(x, z);
            let (cx, cz) = w.soil.cell_centre(x, z);
            let near2 = (cx - po.x).powi(2) + (cz - po.z).powi(2);
            let h = w.soil.height[i];
            let moist = w.soil.capacity[i][0];
            let light = w.ground_light[i];
            let spot = |rng: &mut rand_chacha::ChaCha8Rng, s: f32| Vec3::new(cx + rng.random_range(-s..s), h, cz + rng.random_range(-s..s));
            let yaw = |rng: &mut rand_chacha::ChaCha8Rng| rng.random_range(0.0..TAU);
            if w.soil.rock[i] {
                // Rocks gather boulders and pebbles, in both biomes.
                if rng.random::<f32>() < 0.3 {
                    let s = rng.random_range(0.2..0.4);
                    let (p, y) = (spot(&mut rng, 0.12), yaw(&mut rng));
                    put(&mut commands, &a, &a.boulder, p, Vec3::new(s, s * 0.7, s), y, None, true, false);
                }
                if rng.random::<f32>() < 0.5 {
                    let s = rng.random_range(0.15..0.3);
                    let (p, y) = (spot(&mut rng, 0.15), yaw(&mut rng));
                    put(&mut commands, &a, &a.pebbles, p, Vec3::splat(s), y, None, false, false);
                }
                continue;
            }
            if near2 < 0.5 * 0.5 {
                continue;
            }
            // Woodland.
            if near2 > 1.2 * 1.2 && rng.random::<f32>() < 0.012 {
                let s = rng.random_range(0.1..0.2);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.stump, p, Vec3::new(s, s * rng.random_range(0.7..1.3), s), y, Some(false), true, false);
            }
            if light > 0.6 && moist < 28.0 && rng.random::<f32>() < 0.02 {
                let s = rng.random_range(0.08..0.15);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.anthill, p, Vec3::new(s, s, s), y, Some(false), false, false);
            }
            if rng.random::<f32>() < 0.03 {
                let s = rng.random_range(0.12..0.25);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.pebbles, p, Vec3::splat(s), y, Some(false), false, false);
            }
            if light > 0.5 && rng.random::<f32>() < 0.1 {
                for _ in 0..rng.random_range(1..4) {
                    let s = rng.random_range(0.22..0.4);
                    let (p, y) = (spot(&mut rng, 0.22), yaw(&mut rng));
                    put(&mut commands, &a, &a.seed_grass, p, Vec3::splat(s), y, Some(false), false, true);
                }
            }
            if moist > 20.0 && rng.random::<f32>() < 0.1 {
                let s = rng.random_range(0.12..0.2);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.clover, p, Vec3::splat(s), y, Some(false), false, false);
            }
            if rng.random::<f32>() < 0.02 {
                let (s, p, y) = (rng.random_range(0.5..1.0), spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.branch, p, Vec3::splat(s), y, Some(false), false, false);
            }
            if light > 0.5 && rng.random::<f32>() < 0.025 {
                let (s, p, y) = (rng.random_range(0.25..0.45), spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.thistle, p, Vec3::splat(s), y, Some(false), false, true);
            }
            if moist > 24.0 && light < 0.7 && rng.random::<f32>() < 0.012 {
                let (s, p, y) = (rng.random_range(0.2..0.32), spot(&mut rng, 0.1), yaw(&mut rng));
                put(&mut commands, &a, &a.toadstools, p, Vec3::splat(s), y, Some(false), false, false);
            }
            if moist > 24.0 && rng.random::<f32>() < 0.04 {
                let (s, p, y) = (rng.random_range(0.25..0.4), spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.fiddleheads, p, Vec3::splat(s), y, Some(false), false, true);
            }
            if light < 0.6 && rng.random::<f32>() < 0.004 {
                let s = rng.random_range(0.2..0.35);
                let (p, y) = (spot(&mut rng, 0.15), yaw(&mut rng));
                put(&mut commands, &a, &a.boulder, p, Vec3::new(s, s * 0.7, s), y, Some(false), true, false);
            }
            // Rainforest.
            if light < 0.7 && rng.random::<f32>() < 0.07 {
                let s = rng.random_range(0.14..0.28);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.bromeliad, p, Vec3::splat(s), y, Some(true), false, true);
            }
            if moist > 20.0 && rng.random::<f32>() < 0.07 {
                let s = rng.random_range(0.22..0.42);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.giant_leaf, p, Vec3::splat(s), y, Some(true), false, true);
            }
            if moist > 26.0 && rng.random::<f32>() < 0.04 {
                for _ in 0..rng.random_range(1..4) {
                    let s = rng.random_range(0.15..0.26);
                    let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                    put(&mut commands, &a, &a.pitcher, p, Vec3::splat(s), y, Some(true), false, false);
                }
            }
            if near2 > 1.2 * 1.2 && rng.random::<f32>() < 0.008 {
                let s = rng.random_range(0.15..0.28);
                let (p, y) = (spot(&mut rng, 0.15), yaw(&mut rng));
                put(&mut commands, &a, &a.termite, p, Vec3::splat(s), y, Some(true), true, false);
            }
            if light < 0.7 && rng.random::<f32>() < 0.03 {
                let (s, p, y) = (rng.random_range(0.2..0.35), spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.orchid, p, Vec3::splat(s), y, Some(true), false, true);
            }
            if rng.random::<f32>() < 0.03 {
                let (s, p, y) = (rng.random_range(0.5..0.9), spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.frond, p, Vec3::splat(s), y, Some(true), false, false);
            }
            if rng.random::<f32>() < 0.012 {
                let (s, p, y) = (rng.random_range(0.4..0.7), spot(&mut rng, 0.2), yaw(&mut rng));
                put(&mut commands, &a, &a.liana, p, Vec3::splat(s), y, Some(true), false, false);
            }
            if light < 0.7 && rng.random::<f32>() < 0.03 {
                let len = rng.random_range(0.5..1.2);
                let hs = rng.random_range(0.12..0.2);
                let (p, y) = (spot(&mut rng, 0.15), yaw(&mut rng));
                put(&mut commands, &a, &a.ridge, p, Vec3::new(len, hs * 2.0, hs * 2.0), y, Some(true), true, false);
            }
        }
    }
}

/// Show the props of the game's biome; the others are scaled to nothing.
fn show_props(gaea: Res<GaeaView>, mut q: Query<(&mut Transform, &Prop)>, added: Query<(), Added<Prop>>, mut last: Local<Option<bool>>) {
    if *last == Some(gaea.rainforest) && added.is_empty() {
        return;
    }
    *last = Some(gaea.rainforest);
    for (mut t, p) in &mut q {
        let s = match p.only {
            Some(rf) if rf != gaea.rainforest => Vec3::ZERO,
            _ => p.scale,
        };
        if t.scale != s {
            t.scale = s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prop_builds_with_sane_size() {
        for (name, m) in all_meshes() {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("{name}: no positions") };
            assert!(ps.len() >= 12, "{name}: too few vertices");
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for p in ps {
                let v = Vec3::from_array(*p);
                assert!(v.is_finite(), "{name}: NaN vertex");
                lo = lo.min(v);
                hi = hi.max(v);
            }
            assert!(lo.y > -0.05 && hi.y < 1.9, "{name}: height {} to {}", lo.y, hi.y);
            assert!(lo.x > -1.6 && hi.x < 1.6 && lo.z > -1.6 && hi.z < 1.6, "{name}: spread {lo} {hi}");
        }
    }
}