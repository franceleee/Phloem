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
            .add_systems(Update, (place_props.after(super::scene::regen_scene), showcase.after(place_props), show_props.after(showcase), paper_edges.after(show_props)));
    }
}

/// A prop and the size it has when shown.
#[derive(Component)]
struct Prop {
    /// The biome it belongs to: None both, Some(false) the woodland, Some(true) the rainforest.
    only: Option<bool>,
    scale: Vec3,
}

/// How many aroid and pitcher plant forms there are.
const AROID_FORMS: usize = 5;
const PITCHER_FORMS: usize = 4;

#[derive(Resource)]
pub(super) struct PropAssets {
    mat: Handle<StandardMaterial>,
    /// The cream die-cut edge round stone and wood props in the paper look.
    edge_mat: Handle<StandardMaterial>,
    stone_mat: Handle<StandardMaterial>,
    bark_mat: Handle<StandardMaterial>,
    stump: Handle<Mesh>,
    pebbles: Handle<Mesh>,
    boulder: Handle<Mesh>,
    anthill: Handle<Mesh>,
    seed_grass: Handle<Mesh>,
    clover: Handle<Mesh>,
    bromeliad: Handle<Mesh>,
    /// Aroid clumps and pitcher plants, several forms each (see `aroid_mesh`, `pitcher_mesh`).
    aroids: Vec<Handle<Mesh>>,
    pitchers: Vec<Handle<Mesh>>,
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

fn setup_props(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let mut add = |m: Mesh| meshes.add(m);
    let stone_tex = super::textures::load(&mut images, "lichen", super::textures::LICHEN);
    let bark_tex = super::textures::load(&mut images, "bark", super::textures::BARK);
    let a = PropAssets {
        // Drawn inside out (front faces culled), a little larger than the prop: only its rim shows.
        edge_mat: materials.add(StandardMaterial { base_color: pal::PAPER_EDGE, unlit: true, cull_mode: Some(bevy::render::render_resource::Face::Front), ..default() }),
        // Leaves on props wear the veined leaf from the atlas; stone/earth props wear lichen grain
        // and woody props wear furrowed bark so they blend with the paper trees.
        mat: materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: super::textures::load(&mut images, "leaves", super::textures::LEAVES), perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() }),
        stone_mat: materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: stone_tex, perceptual_roughness: 1.0, ..default() }),
        bark_mat: materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: bark_tex, perceptual_roughness: 0.95, ..default() }),
        stump: add(super::textures::planar_uvs(stump_mesh(), 2.2)),
        pebbles: add(super::textures::planar_uvs(pebbles_mesh(), 2.2)),
        boulder: add(super::textures::planar_uvs(boulder_mesh(), 1.8)),
        anthill: add(super::textures::planar_uvs(anthill_mesh(), 2.2)),
        seed_grass: add(seed_grass_mesh()),
        clover: add(clover_mesh()),
        bromeliad: add(bromeliad_mesh()),
        aroids: (0..AROID_FORMS).map(|v| add(aroid_mesh(v))).collect(),
        pitchers: (0..PITCHER_FORMS).map(|v| add(pitcher_mesh(v))).collect(),
        termite: add(super::textures::planar_uvs(termite_mesh(), 2.4)),
        ridge: add(super::textures::planar_uvs(ridge_mesh(), 2.4)),
        branch: add(super::textures::planar_uvs(branch_mesh(), 2.4)),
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
        ("aroid 0", aroid_mesh(0)),
        ("aroid 1", aroid_mesh(1)),
        ("aroid 2", aroid_mesh(2)),
        ("aroid 3", aroid_mesh(3)),
        ("aroid 4", aroid_mesh(4)),
        ("pitcher 0", pitcher_mesh(0)),
        ("pitcher 1", pitcher_mesh(1)),
        ("pitcher 2", pitcher_mesh(2)),
        ("pitcher 3", pitcher_mesh(3)),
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
    /// Texture coordinates, only where a leaf carries the veined leaf from the atlas.
    u: Vec<[f32; 2]>,
}

impl B {
    fn new() -> Self {
        B { p: Vec::new(), n: Vec::new(), c: Vec::new(), u: Vec::new() }
    }
    #[allow(clippy::too_many_arguments)]
    fn t(&mut self, a: Vec3, b: Vec3, c: Vec3, ca: [f32; 4], cb: [f32; 4], cc: [f32; 4]) {
        tri(&mut self.p, &mut self.n, &mut self.c, a, b, c, ca, cb, cc);
    }
    /// Texture coordinates for the triangles just added (the last `uvs.len()` vertices).
    fn uv(&mut self, uvs: &[[f32; 2]]) {
        self.u.resize(self.p.len() - uvs.len(), super::tree_shapes::LEAF_ATLAS_SOLID);
        self.u.extend_from_slice(uvs);
    }

    fn mesh(self) -> Mesh {
        // Smooth shading on every prop; edges sharper than 55 degrees (blades, lids) stay crisp.
        super::tree_shapes::with_uvs(super::scene::smooth(build_mesh(self.p, self.n, self.c), 55.0), self.u)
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
    // Twice the sides asked for, smoothed in `B::mesh`: rounded, not faceted.
    let n = n * 2;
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
    // The veined leaf from the atlas: midrib from base to tip.
    let uv = super::tree_shapes::vein_uv;
    b.uv(&[uv(0.0, -0.3), uv(0.5, -1.0), uv(0.5, 1.0), uv(0.0, -0.3), uv(0.5, 1.0), uv(0.0, 0.3), uv(0.5, -1.0), uv(1.0, 0.0), uv(0.5, 1.0)]);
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
        // A rounded stone: a domed profile, smoothed.
        lathe(&mut b, &[(0.0, r * 0.85, shade(c, 0.8)), (r * 0.25, r, c), (r * 0.55, r * 0.82, shade(c, 1.05)), (r * 0.75, r * 0.45, shade(c, 1.1))], 6, 0.15, i as u32 * 3 + 1, Some((r * 0.82, shade(c, 1.12))), Vec3::new(ox, 0.0, oz));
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

/// One Nepenthes pitcher standing on its foot at `at`, height h: a swollen urn (profile of
/// (height share, radius as a share of h)), a mouth that rises toward the back (+x), a ribbed rim
/// (peristome) rolled outward, a pale waxy lining and a lid over the back.
#[allow(clippy::too_many_arguments)]
fn urn(b: &mut B, at: Vec3, h: f32, profile: &[(f32, f32)], body: Color, top: Color, speckle: Option<Color>, rim: Color, fangs: bool, seed: u32) {
    let n = 10;
    let slant = 0.22;
    let pt = |t: f32, r: f32, k: usize| {
        let a = (k % n) as f32 / n as f32 * TAU;
        at + Vec3::new(a.cos() * r * h, t * h + slant * h * t.powi(4) * a.cos(), a.sin() * r * h)
    };
    let skin = |t: f32, k: usize, j: usize| {
        let mut c = mix(body, top, t);
        if let Some(s) = speckle {
            if hash01((k % n) as u32 * 17 + j as u32 * 5 + seed * 101, 7) < 0.35 {
                c = mix(c, s, 0.6);
            }
        }
        lin(shade(c, 0.88 + 0.2 * hash01((k % n) as u32 + seed * 7, 3)))
    };
    for j in 0..profile.len() - 1 {
        let ((t0, r0), (t1, r1)) = (profile[j], profile[j + 1]);
        for k in 0..n {
            b.t(pt(t0, r0, k), pt(t1, r1, k), pt(t1, r1, k + 1), skin(t0, k, j), skin(t1, k, j + 1), skin(t1, k + 1, j + 1));
            b.t(pt(t0, r0, k), pt(t1, r1, k + 1), pt(t0, r0, k + 1), skin(t0, k, j), skin(t1, k + 1, j + 1), skin(t0, k + 1, j));
        }
    }
    // The peristome: out over a rolled ridge and back in to the lining; every other rib darker.
    let rm = profile[profile.len() - 1].1;
    let rib = |k: usize| lin(shade(rim, if k % 2 == 0 { 1.2 } else { 0.7 }));
    let inside = lin(pal::PITCHER_INSIDE);
    let deep = lin(shade(pal::PITCHER_INSIDE, 0.35));
    let rings = [(1.0, rm), (1.04, rm * 1.22), (1.0, rm * 1.32), (0.97, rm * 0.92)];
    for j in 0..rings.len() - 1 {
        let ((t0, r0), (t1, r1)) = (rings[j], rings[j + 1]);
        for k in 0..n {
            b.t(pt(t0, r0, k), pt(t1, r1, k), pt(t1, r1, k + 1), rib(k), rib(k), rib(k + 1));
            b.t(pt(t0, r0, k), pt(t1, r1, k + 1), pt(t0, r0, k + 1), rib(k), rib(k + 1), rib(k + 1));
        }
    }
    for k in 0..n {
        let (a0, a1) = (pt(0.97, rm * 0.92, k), pt(0.97, rm * 0.92, k + 1));
        let (d0, d1) = (pt(0.5, rm * 0.7, k), pt(0.5, rm * 0.7, k + 1));
        b.t(a0, d0, d1, inside, deep, deep);
        b.t(a0, d1, a1, inside, deep, inside);
    }
    // The lid: an oval held up over the back of the mouth, tilted toward the front.
    let back = pt(1.0, rm, 0) + Vec3::Y * 0.06 * h;
    let lc = back + Vec3::new(-rm * h * 0.35, 0.18 * h, 0.0);
    let lid = lin(shade(top, 1.1));
    let lid_edge = lin(shade(rim, 1.0));
    let m = 8;
    let lp = |i: usize| {
        let a = i as f32 / m as f32 * TAU;
        lc + Vec3::new(a.cos() * rm * h * 0.75, a.cos() * rm * h * 0.3, a.sin() * rm * h * 0.7)
    };
    for i in 0..m {
        b.t(lc, lp(i), lp(i + 1), lid, lid_edge, lid_edge);
    }
    b.t(back - Vec3::Z * 0.03 * h, back + Vec3::Z * 0.03 * h, lc, lid_edge, lid_edge, lid);
    if fangs {
        // Two pale fangs hanging from the lid's base into the mouth.
        let fang = lin(pal::PITCHER_INSIDE);
        for s in [-1.0f32, 1.0] {
            let root = back + Vec3::new(-0.02 * h, 0.0, s * rm * h * 0.25);
            b.t(root - Vec3::Z * 0.03 * h, root + Vec3::Z * 0.03 * h, root + Vec3::new(-0.08 * h, -0.2 * h, 0.0), fang, fang, lin(shade(pal::PITCHER_INSIDE, 1.2)));
        }
    }
}

/// A thin cord through `pts` (two crossed ribbons, so it shows from every side).
fn cord(b: &mut B, pts: &[Vec3], w: f32, c: Color) {
    for i in 1..pts.len() {
        let (p0, p1) = (pts[i - 1], pts[i]);
        let d = (p1 - p0).normalize_or_zero();
        let s1 = d.cross(Vec3::Y).normalize_or(Vec3::X) * w;
        let s2 = d.cross(s1).normalize_or(Vec3::Z) * w;
        let (c0, c1) = (lin(shade(c, 0.85)), lin(c));
        for s in [s1, s2] {
            b.t(p0 - s, p1 - s, p1 + s, c0, c1, c1);
            b.t(p0 - s, p1 + s, p0 + s, c0, c1, c0);
        }
    }
}

/// A tendril from a leaf tip that dips and curls into the foot of its pitcher.
fn tendril(b: &mut B, from: Vec3, to: Vec3, c: Color) {
    let pts: Vec<Vec3> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            let sag = (t * PI).sin() * 0.08 + (t * TAU * 1.5).sin() * 0.02 * t;
            from.lerp(to, t) - Vec3::Y * sag
        })
        .collect();
    cord(b, &pts, 0.008, c);
}

/// Nepenthes pitcher plants, four forms after the botanical cards (unit size, foot at y = 0):
/// 0 a rajah-like rosette with two big squat wine-red pitchers on the ground; 1 a climbing
/// bicalcarata with lime, red-speckled pitchers with fangs hanging from its leaf tips; 2 an
/// edwardsiana-like climber with tall orange tubes under broad ribbed rims; 3 an ampullaria-like
/// carpet of round green, speckled pitchers round a short stem.
fn pitcher_mesh(v: usize) -> Mesh {
    let mut b = B::new();
    let leaf = pal::RF_TUFTS[1];
    let stem = pal::STEM_GREEN;
    let lf = |b: &mut B, base: Vec3, dir: Vec3, len: f32| -> Vec3 {
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let tip = base + dir * len + Vec3::Y * -0.05;
        blade(b, base, base + dir * len * 0.5 + Vec3::Y * 0.06, tip, side, 0.02, 0.075 * len / 0.45, lin(shade(leaf, 0.8)), lin(leaf), lin(shade(leaf, 1.12)));
        tip
    };
    match v % 4 {
        0 => {
            let squat = [(0.0, 0.16), (0.15, 0.44), (0.45, 0.52), (0.75, 0.44), (0.92, 0.36), (1.0, 0.4)];
            let pots = [(Vec3::new(0.42, 0.0, 0.12), 0.55), (Vec3::new(-0.36, 0.0, -0.3), 0.42), (Vec3::new(-0.1, 0.0, 0.5), 0.3)];
            for (i, &(at, h)) in pots.iter().enumerate() {
                urn(&mut b, at, h, &squat, pal::PITCHER_WINE, shade(pal::PITCHER_WINE, 1.25), Some(shade(pal::PITCHER_WINE, 0.7)), pal::PITCHER_RIM, false, i as u32);
            }
            for k in 0..6u32 {
                let a = k as f32 / 6.0 * TAU + 0.3;
                let dir = Vec3::new(a.cos(), 0.25, a.sin()).normalize();
                let tip = lf(&mut b, Vec3::Y * 0.08, dir, 0.5);
                if let Some(&(at, _)) = pots.get(k as usize) {
                    tendril(&mut b, tip, at + Vec3::Y * 0.02, stem);
                }
            }
        }
        1 | 2 => {
            let tall = v % 4 == 2;
            let top = if tall { 1.3 } else { 1.1 };
            tube(&mut b, Vec3::ZERO, Vec3::new(0.05, top, 0.02), 0.03, 0.015, 5, shade(stem, 0.85), 11 + v as u32);
            let (prof, body, tip_c, speck, rim, h): (&[(f32, f32)], Color, Color, Option<Color>, Color, f32) = if tall {
                (&[(0.0, 0.1), (0.12, 0.2), (0.4, 0.21), (0.75, 0.19), (0.95, 0.21), (1.0, 0.27)], pal::PITCHER_ORANGE, shade(pal::PITCHER_ORANGE, 1.15), None, pal::PITCHER_RIM, 0.42)
            } else {
                (&[(0.0, 0.12), (0.2, 0.38), (0.45, 0.4), (0.65, 0.3), (0.9, 0.3), (1.0, 0.34)], pal::PITCHER_LIME, mix(pal::PITCHER_LIME, pal::PITCHER_ORANGE, 0.35), Some(pal::PITCHER_SPECKLE), shade(pal::PITCHER_LIME, 0.8), 0.3)
            };
            for k in 0..5u32 {
                let y = 0.3 + k as f32 / 4.0 * (top - 0.35);
                let a = k as f32 * 2.4 + v as f32;
                let dir = Vec3::new(a.cos(), 0.15, a.sin()).normalize();
                let base = Vec3::new(0.05 * y / top, y, 0.02 * y / top);
                let tip = lf(&mut b, base, dir, 0.45);
                if k < 3 {
                    // A hanging pitcher below the leaf tip, its tendril dipping into its foot.
                    let at = tip + dir * 0.08 - Vec3::Y * (0.45 + 0.1 * k as f32) * h / 0.3;
                    let at = Vec3::new(at.x, at.y.max(0.0), at.z);
                    urn(&mut b, at, h, prof, body, tip_c, speck, rim, !tall, 20 + k + v as u32 * 9);
                    tendril(&mut b, tip, at, stem);
                }
            }
        }
        _ => {
            let round = [(0.0, 0.22), (0.3, 0.5), (0.6, 0.5), (0.85, 0.4), (1.0, 0.38)];
            for i in 0..7u32 {
                let a = i as f32 * 2.2;
                let r = if i == 0 { 0.0 } else { 0.22 + 0.2 * hash01(i, 31) };
                let at = Vec3::new(a.cos() * r + 0.1, 0.0, a.sin() * r);
                let h = 0.22 + 0.1 * hash01(i, 32);
                urn(&mut b, at, h, &round, pal::RF_TUFTS[3], mix(pal::RF_TUFTS[3], pal::PITCHER_WINE, 0.4), Some(pal::PITCHER_WINE), pal::PITCHER_RIM, false, 40 + i);
            }
            tube(&mut b, Vec3::new(-0.2, 0.0, -0.2), Vec3::new(-0.2, 0.55, -0.18), 0.02, 0.012, 5, stem, 47);
            for k in 0..4u32 {
                let a = k as f32 * 1.7;
                lf(&mut b, Vec3::new(-0.2, 0.25 + 0.1 * k as f32, -0.19), Vec3::new(a.cos(), 0.35, a.sin()).normalize(), 0.4);
            }
        }
    }
    b.mesh()
}

/// One big aroid leaf off a stalk top at `joint`, pointing along `dir`: shape 0 an arrow with
/// two back lobes (Alocasia), 1 a heart (Caladium, elephant ear), 2 a broad oval (Calathea). The
/// blade fans from a `centre`-coloured heart to `leaf` at the edge; thin `vein` strips run out to it.
#[allow(clippy::too_many_arguments)]
fn aroid_leaf(b: &mut B, joint: Vec3, dir: Vec3, len: f32, width: f32, droop: f32, shape: u8, leaf: Color, vein: Color, centre: Color, seed: u32) {
    let half: &[(f32, f32)] = match shape {
        0 => &[(1.0, 0.0), (0.75, 0.26), (0.45, 0.4), (0.15, 0.44), (-0.1, 0.42), (-0.38, 0.46), (-0.22, 0.18), (-0.02, 0.02)],
        1 => &[(1.0, 0.0), (0.8, 0.3), (0.5, 0.5), (0.2, 0.56), (-0.1, 0.5), (-0.3, 0.32), (-0.32, 0.1), (-0.12, 0.01)],
        _ => &[(1.0, 0.0), (0.88, 0.3), (0.65, 0.46), (0.38, 0.5), (0.12, 0.42), (-0.04, 0.22), (-0.06, 0.0)],
    };
    // The whole outline (tip, one side, back, other side), resampled to evenly spaced points.
    let mut outline: Vec<(f32, f32)> = half.to_vec();
    outline.extend(half.iter().rev().skip(1).map(|&(u, v)| (u, -v)));
    let total: f32 = outline.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum();
    let n = 26;
    let mut pts = Vec::with_capacity(n);
    let (mut seg, mut acc) = (0usize, 0.0f32);
    for i in 0..n {
        let want = total * i as f32 / n as f32;
        loop {
            let (a, c) = (outline[seg], outline[(seg + 1).min(outline.len() - 1)]);
            let l = ((c.0 - a.0).powi(2) + (c.1 - a.1).powi(2)).sqrt();
            if acc + l >= want || seg + 2 >= outline.len() {
                let t = if l > 0.0 { ((want - acc) / l).clamp(0.0, 1.0) } else { 0.0 };
                pts.push((a.0 + (c.0 - a.0) * t, a.1 + (c.1 - a.1) * t));
                break;
            }
            acc += l;
            seg += 1;
        }
    }
    let side = Vec3::new(-dir.z, 0.0, dir.x).normalize_or(Vec3::X);
    let fwd = dir.normalize();
    let at = |u: f32, v: f32| {
        let s = u.max(0.0);
        joint + fwd * (u * len) + side * (v * width * len) - Vec3::Y * (droop * s * s * len + v.abs() * 0.12 * len)
    };
    let c = at(0.18, 0.0);
    let cc = lin(centre);
    let col = |k: usize| lin(shade(leaf, 0.88 + 0.2 * hash01(k as u32 + seed * 29, 13)));
    for i in 0..n {
        let (p0, p1) = (pts[i], pts[(i + 1) % n]);
        b.t(c, at(p0.0, p0.1), at(p1.0, p1.1), cc, col(i), col((i + 1) % n));
        // The veined leaf from the atlas: along runs base (-0.4) to tip (1), across by the half width.
        let vu = |p: (f32, f32)| super::tree_shapes::vein_uv((p.0 + 0.4) / 1.4, p.1 / 0.56);
        b.uv(&[vu((0.18, 0.0)), vu(p0), vu(p1)]);
    }
    // Veins: thin strips from the heart out to every third edge point, just above the blade.
    let lift = Vec3::Y * 0.004 * len;
    let vc = lin(vein);
    let vt = lin(mix(vein, leaf, 0.5));
    for i in (0..n).step_by(3) {
        let e = at(pts[i].0 * 0.92, pts[i].1 * 0.92) + lift;
        let s = (e - c).cross(Vec3::Y).normalize_or(Vec3::X) * 0.012 * len;
        b.t(c + lift - s, e, c + lift + s, vc, vt, vc);
    }
    // The midrib to the tip.
    let rib = lin(mix(vein, centre, 0.5));
    let (m0, m1) = (at(0.0, 0.0), at(0.98, 0.0));
    let w = side * 0.012 * len + Vec3::Y * 0.004;
    b.t(m0 - w, m1, m0 + w, rib, rib, rib);
}

/// Aroid clumps after the cards, five forms (unit size, foot at y = 0): 0 Alocasia amazonica
/// (dark arrow leaves, silver veins); 1 Caladium (green hearts flushed pink); 2 elephant ear
/// (three big plain hearts on tall stalks); 3 Calathea orbifolia (a low clump of silver-striped
/// rounds); 4 copper Alocasia.
fn aroid_mesh(v: usize) -> Mesh {
    let mut b = B::new();
    // (leaves, shape, stalk height, leaf length, width, leaf, vein, centre, stalk colour)
    let (n, shape, tall, len, wid, leaf, vein, centre, stalk) = match v % 5 {
        0 => (4u32, 0u8, 0.7, 0.55, 0.9, pal::ALOCASIA_DARK, pal::ALOCASIA_VEIN, mix(pal::ALOCASIA_DARK, pal::ALOCASIA_VEIN, 0.2), pal::PETIOLE_PURPLE),
        1 => (5, 1, 0.45, 0.42, 0.85, mix(pal::RF_TUFTS[1], pal::ALOCASIA_VEIN, 0.15), pal::CALADIUM_PINK, pal::CALADIUM_PINK, mix(pal::STEM_GREEN, pal::CALADIUM_PINK, 0.4)),
        2 => (3, 1, 0.95, 0.75, 0.85, pal::ELEPHANT_EAR, shade(pal::ELEPHANT_EAR, 1.35), shade(pal::ELEPHANT_EAR, 1.2), pal::STEM_GREEN),
        3 => (7, 2, 0.38, 0.4, 1.0, pal::CALATHEA_BASE, pal::CALATHEA_STRIPE, pal::CALATHEA_STRIPE, pal::STEM_GREEN),
        _ => (3, 1, 0.5, 0.45, 0.8, pal::ALOCASIA_COPPER, shade(pal::ALOCASIA_COPPER, 0.6), shade(pal::ALOCASIA_COPPER, 1.3), pal::PETIOLE_PURPLE),
    };
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + hash01(k + v as u32 * 5, 61) * 0.5;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let h = tall * (0.75 + 0.35 * hash01(k + v as u32 * 5, 62));
        let joint = out * (0.12 + 0.1 * hash01(k, 63)) + Vec3::Y * h;
        tube(&mut b, out * 0.02, joint, 0.022, 0.014, 5, stalk, 80 + k + v as u32 * 10);
        // Leaves hang from the stalk top, tipped down and out.
        let dir = (out * 0.8 - Vec3::Y * if shape == 2 { 0.12 } else { 0.45 }).normalize();
        aroid_leaf(&mut b, joint, dir, len * (0.8 + 0.3 * hash01(k, 64)), wid, 0.25, shape, leaf, vein, centre, k + v as u32 * 7);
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
    // Round, not square: at least eight sides (smoothed in `B::mesh`).
    let n = (n * 2).max(8);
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
fn put(commands: &mut Commands, mat: &Handle<StandardMaterial>, mesh: &Handle<Mesh>, p: Vec3, scale: Vec3, yaw: f32, only: Option<bool>, shadow: bool, sway: bool) -> Entity {
    let mut e = commands.spawn((
        Decor(Vec3::new(p.x, 0.0, p.z)),
        Prop { only, scale },
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation(p).with_scale(Vec3::ZERO).with_rotation(Quat::from_rotation_y(yaw)),
    ));
    if !shadow {
        e.insert(bevy::light::NotShadowCaster);
    }
    if sway {
        e.insert(Tuft { yaw, phase: p.x * 1.1 + p.z * 0.9 });
    }
    e.id()
}

/// Place both biomes' props for the current world (once per world). The hard ones (boulders,
/// stumps, mounds, root ridges, fallen branches) are the simulation's own ground things
/// (space.rs); the leafy ones each take a free spot (room.rs): none inside a rock, a trunk or
/// another clump.
pub(super) fn place_props(mut commands: Commands, sim: Res<Sim>, wg: Res<WorldGen>, mut seen: Local<Option<u64>>, assets: Option<Res<PropAssets>>, mut soft: ResMut<super::room::SoftRoom>) {
    use super::room::{Footprint, Overgrown, Placer};
    use crate::sim::space::Thing;
    if *seen == Some(wg.0) {
        return;
    }
    let Some(a) = assets else { return };
    *seen = Some(wg.0);
    let w = &sim.0;
    soft.clear(Placer::Props);
    for t in &w.ground {
        let (mat, mesh, shadow) = match t.kind {
            Thing::Boulder => (&a.stone_mat, &a.boulder, true),
            Thing::Stump => (&a.bark_mat, &a.stump, true),
            Thing::Anthill => (&a.stone_mat, &a.anthill, false),
            Thing::TermiteMound => (&a.stone_mat, &a.termite, true),
            Thing::RootRidge => (&a.bark_mat, &a.ridge, true),
            Thing::Branch => (&a.bark_mat, &a.branch, false),
            Thing::Rock | Thing::Cobble | Thing::Log => continue, // drawn by scene.rs
        };
        let p = Vec3::new(t.x, super::scene::floor_at(w, t.x, t.z), t.z);
        put(&mut commands, mat, mesh, p, Vec3::from_array(t.scale), t.yaw, t.only, shadow, false);
    }
    let po = w.player.origin;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(w.seed ^ 0x9209);
    // A leafy prop of unit radius `unit` at scale `s`: put down if it has room. Clumps keep out of
    // each other; low cover (pebbles, clover, fallen fronds, lianas on the ground) only out of
    // rocks and trunks.
    #[allow(clippy::too_many_arguments)]
    let leafy = |commands: &mut Commands, soft: &mut super::room::SoftRoom, mat: &Handle<StandardMaterial>, mesh: &Handle<Mesh>, p: Vec3, s: Vec3, yaw: f32, only: Option<bool>, unit: f32, clump: bool, sway: bool| {
        let r = unit * s.x.max(s.z);
        if soft.take(w, p.x, p.z, r, only, clump, Placer::Props) {
            let e = put(commands, mat, mesh, Vec3::new(p.x, super::scene::floor_at(w, p.x, p.z), p.z), s, yaw, only, false, sway);
            commands.entity(e).insert((Footprint(r, only), Overgrown::default()));
        }
    };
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
                // Pebbles gather among the boulders, in both biomes.
                if rng.random::<f32>() < 0.5 {
                    let s = rng.random_range(0.15..0.3);
                    let (p, y) = (spot(&mut rng, 0.15), yaw(&mut rng));
                    leafy(&mut commands, &mut soft, &a.stone_mat, &a.pebbles, p, Vec3::splat(s), y, None, PEBBLES_R, false, false);
                }
                continue;
            }
            if near2 < 0.5 * 0.5 {
                continue;
            }
            // Woodland.
            if rng.random::<f32>() < 0.03 {
                let s = rng.random_range(0.12..0.25);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.stone_mat, &a.pebbles, p, Vec3::splat(s), y, Some(false), PEBBLES_R, false, false);
            }
            if light > 0.5 && rng.random::<f32>() < 0.1 {
                for _ in 0..rng.random_range(1..4) {
                    let s = rng.random_range(0.22..0.4);
                    let (p, y) = (spot(&mut rng, 0.22), yaw(&mut rng));
                    leafy(&mut commands, &mut soft, &a.mat, &a.seed_grass, p, Vec3::splat(s), y, Some(false), SEED_GRASS_R, true, true);
                }
            }
            if moist > 20.0 && rng.random::<f32>() < 0.1 {
                let s = rng.random_range(0.12..0.2);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.mat, &a.clover, p, Vec3::splat(s), y, Some(false), CLOVER_R, false, false);
            }
            if light > 0.5 && rng.random::<f32>() < 0.025 {
                let (s, p, y) = (rng.random_range(0.25..0.45), spot(&mut rng, 0.2), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.mat, &a.thistle, p, Vec3::splat(s), y, Some(false), THISTLE_R, true, true);
            }
            if moist > 24.0 && light < 0.7 && rng.random::<f32>() < 0.012 {
                let (s, p, y) = (rng.random_range(0.2..0.32), spot(&mut rng, 0.1), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.mat, &a.toadstools, p, Vec3::splat(s), y, Some(false), TOADSTOOLS_R, true, false);
            }
            if moist > 24.0 && rng.random::<f32>() < 0.04 {
                let (s, p, y) = (rng.random_range(0.25..0.4), spot(&mut rng, 0.2), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.mat, &a.fiddleheads, p, Vec3::splat(s), y, Some(false), FIDDLEHEADS_R, true, true);
            }
            // Rainforest.
            if light < 0.7 && rng.random::<f32>() < 0.07 {
                let s = rng.random_range(0.14..0.28);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.mat, &a.bromeliad, p, Vec3::splat(s), y, Some(true), BROMELIAD_R, true, true);
            }
            if moist > 20.0 && rng.random::<f32>() < 0.07 {
                let s = rng.random_range(0.22..0.42);
                let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                let v = rng.random_range(0..AROID_FORMS);
                leafy(&mut commands, &mut soft, &a.mat, &a.aroids[v], p, Vec3::splat(s), y, Some(true), AROID_R, true, true);
            }
            if moist > 26.0 && rng.random::<f32>() < 0.04 {
                // One form per patch, as a real clump would be.
                let v = rng.random_range(0..PITCHER_FORMS);
                for _ in 0..rng.random_range(1..4) {
                    let s = rng.random_range(0.15..0.26);
                    let (p, y) = (spot(&mut rng, 0.2), yaw(&mut rng));
                    leafy(&mut commands, &mut soft, &a.mat, &a.pitchers[v], p, Vec3::splat(s), y, Some(true), PITCHER_R, true, false);
                }
            }
            if light < 0.7 && rng.random::<f32>() < 0.03 {
                let (s, p, y) = (rng.random_range(0.2..0.35), spot(&mut rng, 0.2), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.mat, &a.orchid, p, Vec3::splat(s), y, Some(true), ORCHID_R, true, true);
            }
            if rng.random::<f32>() < 0.03 {
                let (s, p, y) = (rng.random_range(0.5..0.9), spot(&mut rng, 0.2), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.mat, &a.frond, p, Vec3::splat(s), y, Some(true), FROND_R, false, false);
            }
            if rng.random::<f32>() < 0.012 {
                let (s, p, y) = (rng.random_range(0.4..0.7), spot(&mut rng, 0.2), yaw(&mut rng));
                leafy(&mut commands, &mut soft, &a.mat, &a.liana, p, Vec3::splat(s), y, Some(true), LIANA_R, false, false);
            }
        }
    }
}

/// Unit sizes of the leafy props (radius at scale 1, from their meshes; a test checks them).
const PEBBLES_R: f32 = 0.81;
const SEED_GRASS_R: f32 = 0.36;
const CLOVER_R: f32 = 0.91;
const THISTLE_R: f32 = 0.45;
const TOADSTOOLS_R: f32 = 0.95;
const FIDDLEHEADS_R: f32 = 0.3;
const BROMELIAD_R: f32 = 1.09;
const AROID_R: f32 = 0.92;
const PITCHER_R: f32 = 0.74;
const ORCHID_R: f32 = 0.62;
const FROND_R: f32 = 0.53;
const LIANA_R: f32 = 0.93;

/// Smoke test only: inserted to set a ring of every aroid and pitcher plant form round the
/// player's plant, so they get a close-up shot. Removed again once placed.
#[derive(Resource)]
pub struct PropShowcase;

fn showcase(mut commands: Commands, sc: Option<Res<PropShowcase>>, sim: Res<Sim>, assets: Option<Res<PropAssets>>, mut soft: ResMut<super::room::SoftRoom>) {
    if sc.is_none() {
        return;
    }
    let Some(a) = assets else { return };
    commands.remove_resource::<PropShowcase>();
    let o = sim.0.player.origin;
    let forms: Vec<(&Handle<Mesh>, f32, f32)> = a.pitchers.iter().map(|m| (m, 0.5, PITCHER_R)).chain(a.aroids.iter().map(|m| (m, 0.6, AROID_R))).collect();
    let n = forms.len();
    for (i, (m, s, unit)) in forms.into_iter().enumerate() {
        // Round the plant, each on its own free spot (stepping out along its bearing if a rock,
        // a trunk or another clump is in the way).
        let ang = i as f32 / n as f32 * TAU;
        for k in 0..12 {
            let d = 1.7 + k as f32 * 0.15;
            let (x, z) = (o.x + ang.cos() * d, o.z + ang.sin() * d);
            if soft.take(&sim.0, x, z, unit * s, Some(true), true, super::room::Placer::Props) {
                let p = Vec3::new(x, super::scene::floor_at(&sim.0, x, z), z);
                put(&mut commands, &a.mat, m, p, Vec3::splat(s), ang, Some(true), false, false);
                break;
            }
        }
    }
}

/// Show the props of the game's biome; the others are scaled to nothing.
/// In the paper look the rainforest's leafy 3D props (bromeliads, aroids, pitcher plants, orchids,
/// fronds, lianas) give way to the paper understory (see paper.rs); rocks, mounds and roots stay.
fn show_props(
    gaea: Res<GaeaView>,
    paper: Res<super::paper::PaperLook>,
    assets: Option<Res<PropAssets>>,
    mut q: Query<(&mut Transform, &Prop, &MeshMaterial3d<StandardMaterial>)>,
    added: Query<(), Added<Prop>>,
    mut last: Local<Option<(bool, bool)>>,
) {
    let Some(a) = assets else { return };
    let paper_rf = paper.0 && gaea.rainforest;
    if *last == Some((gaea.rainforest, paper_rf)) && added.is_empty() {
        return;
    }
    *last = Some((gaea.rainforest, paper_rf));
    for (mut t, p, m) in &mut q {
        let leafy = m.0.id() == a.mat.id();
        let s = match p.only {
            Some(rf) if rf != gaea.rainforest => Vec3::ZERO,
            Some(true) if paper_rf && leafy => Vec3::ZERO,
            _ => p.scale,
        };
        if t.scale != s {
            t.scale = s;
        }
    }
}

/// Marks the die-cut edge drawn round a stone or wood prop.
#[derive(Component)]
struct PaperEdge;

/// A stone or wood piece of the ground (a scene rock or log) that wears a paper edge too.
#[derive(Component)]
pub struct Edged;

/// The edge's width (m), the same at any prop size.
const EDGE_WIDTH: f32 = 0.03;

/// In the paper look, stone and wood props (boulders, pebbles, termite mounds, stumps, fallen
/// branches, root ridges) get a cream die-cut edge like the paper cards, so they sit with them.
fn paper_edges(
    mut commands: Commands,
    gaea: Res<GaeaView>,
    paper: Res<super::paper::PaperLook>,
    assets: Option<Res<PropAssets>>,
    added: Query<(Entity, &Mesh3d, &MeshMaterial3d<StandardMaterial>, Option<&Prop>, &Transform, Has<Edged>), Or<(Added<Prop>, Added<Edged>)>>,
    mut edges: Query<&mut Visibility, With<PaperEdge>>,
    mut last: Local<Option<bool>>,
) {
    let Some(a) = assets else { return };
    let on = paper.0 && gaea.rainforest;
    for (e, mesh, mat, p, tf, edged) in &added {
        if !edged && mat.0.id() != a.stone_mat.id() && mat.0.id() != a.bark_mat.id() {
            continue;
        }
        let scale = p.map_or(tf.scale, |p| p.scale);
        let size = scale.x.min(scale.z).max(0.05);
        let grow = 1.0 + EDGE_WIDTH / size;
        commands.entity(e).with_children(|c| {
            c.spawn((
                Mesh3d(mesh.0.clone()),
                MeshMaterial3d(a.edge_mat.clone()),
                Transform::from_scale(Vec3::new(grow, 1.0 + EDGE_WIDTH * 0.5 / scale.y.max(0.05), grow)),
                if on { Visibility::Inherited } else { Visibility::Hidden },
                PaperEdge,
                bevy::light::NotShadowCaster,
                bevy::light::NotShadowReceiver,
            ));
        });
    }
    if *last != Some(on) {
        *last = Some(on);
        for mut v in &mut edges {
            *v = if on { Visibility::Inherited } else { Visibility::Hidden };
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

    /// The sizes the spacing uses (here and in sim/space.rs) still cover the meshes as drawn.
    #[test]
    fn spacing_sizes_cover_the_props() {
        use crate::sim::space as sp;
        let r = |m: &Mesh| -> f32 {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no positions") };
            ps.iter().map(|p| p[0].hypot(p[2])).fold(0.0, f32::max)
        };
        // Long ones: within half a unit along x, and their half width across.
        let long = |m: &Mesh, half_w: f32| -> bool {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no positions") };
            ps.iter().all(|p| p[0].abs() <= 0.5 + 0.01 && p[2].abs() <= half_w)
        };
        for (name, m, unit) in [("stump", stump_mesh(), sp::STUMP_R), ("boulder", boulder_mesh(), sp::BOULDER_R), ("anthill", anthill_mesh(), sp::ANTHILL_R), ("termite", termite_mesh(), sp::TERMITE_R), ("pebbles", pebbles_mesh(), PEBBLES_R), ("seed grass", seed_grass_mesh(), SEED_GRASS_R), ("clover", clover_mesh(), CLOVER_R), ("thistle", thistle_mesh(), THISTLE_R), ("toadstools", toadstools_mesh(), TOADSTOOLS_R), ("fiddleheads", fiddleheads_mesh(), FIDDLEHEADS_R), ("bromeliad", bromeliad_mesh(), BROMELIAD_R), ("orchid", orchid_mesh(), ORCHID_R), ("frond", frond_mesh(), FROND_R), ("liana", liana_mesh(), LIANA_R)] {
            assert!(r(&m) <= unit + 1e-3, "{name}: {} > {unit}", r(&m));
        }
        for v in 0..AROID_FORMS {
            assert!(r(&aroid_mesh(v)) <= AROID_R + 1e-3, "aroid {v}");
        }
        for v in 0..PITCHER_FORMS {
            assert!(r(&pitcher_mesh(v)) <= PITCHER_R + 1e-3, "pitcher {v}");
        }
        assert!(long(&ridge_mesh(), sp::RIDGE_HALF_WIDTH + 0.01), "ridge");
        assert!(long(&branch_mesh(), sp::BRANCH_HALF_WIDTH + 0.01), "branch");
    }
}