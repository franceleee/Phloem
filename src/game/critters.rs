//! The animals of the plot, drawn as part of the world and tied to what the simulation does:
//! snails climb onto the low leaves they are eating and leave slime trails; ants of the Ant pact
//! walk the stems and tend the aphid colonies; butterflies visit open flowers (yours only when
//! insects pollinate it); birds soar, perch on the crowns, forage on the ground and come for ripe
//! fruit. Leaf damage itself (bites, yellowing, honeydew) is drawn with the plant.
//! Nothing here changes the simulation. They move in real time, so the world breathes while paused.

use super::palette::{self as pal, hash01, shade};
use super::scene::{build_mesh, lin, tri};
use super::{Clock, Sim};
use crate::sim::world::{CELL, GRID, GRAZE_REACH};
use bevy::prelude::*;
use rand::{Rng, SeedableRng};

pub struct CrittersPlugin;

impl Plugin for CrittersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Spots>()
            .init_resource::<SnailPaths>()
            .add_systems(Startup, (spawn_snails, spawn_slime, spawn_ants, spawn_butterflies, spawn_birds))
            .add_systems(Update, (crawl_snails, lay_slime, walk_ants, fly_butterflies, fly_birds, beat_wings, report_showcase).chain());
    }
}

type Buf = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 4]>);

/// Where the animals sit (or are about to land) right now, each with the room it takes. Each
/// kind writes its own list every frame; before one settles it checks every list, so no two
/// animals sit in one spot (birds on a crown, butterflies on a flower, snails on a leaf).
#[derive(Resource, Default)]
pub(super) struct Spots {
    snails: Vec<(Vec3, f32)>,
    butterflies: Vec<(Vec3, f32)>,
    birds: Vec<(Vec3, f32)>,
}

impl Spots {
    /// Pairs of animals sitting in each other right now (the smoke test wants none), each as
    /// "kind-kind at (x, y, z)".
    pub(super) fn crowded(&self) -> Vec<String> {
        let tag = |name: &'static str, l: &Vec<(Vec3, f32)>| l.iter().map(move |s| (name, *s)).collect::<Vec<_>>();
        let all: Vec<(&str, (Vec3, f32))> = [tag("snail", &self.snails), tag("butterfly", &self.butterflies), tag("bird", &self.birds)].concat();
        let mut out = Vec::new();
        for (k, a) in all.iter().enumerate() {
            for b in &all[k + 1..] {
                if a.1 .0.distance(b.1 .0) < a.1 .1 + b.1 .1 - 1e-4 {
                    out.push(format!("{}-{} at {:.2}", a.0, b.0, a.1 .0));
                }
            }
        }
        out
    }

    /// Whether a spot of radius `r` is clear of the animals of the other kinds.
    fn clear_of_others(&self, p: Vec3, r: f32, mine: Kind) -> bool {
        let lists = [(Kind::Snail, &self.snails), (Kind::Butterfly, &self.butterflies), (Kind::Bird, &self.birds)];
        lists.iter().filter(|(k, _)| *k != mine).all(|(_, l)| clear_of(l, p, r))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Snail,
    Butterfly,
    Bird,
}

/// Whether a spot of radius `r` keeps clear of every spot in a list.
fn clear_of(list: &[(Vec3, f32)], p: Vec3, r: f32) -> bool {
    list.iter().all(|(q, qr)| q.distance(p) >= r + qr)
}

/// Room each animal takes where it sits (about half its drawn length or span), m.
const SNAIL_ROOM: f32 = 0.05;
const BUTTERFLY_ROOM: f32 = 0.045;
const BIRD_ROOM: f32 = 0.13;

/// Smoke test only: one of each animal posed round your plant for a close shot.
#[derive(Resource)]
pub struct CritterShowcase;

/// Where the showcase puts its animals, as offsets from your plant's stem.
fn showcase_at(w: &crate::sim::world::World, dx: f32, dy: f32, dz: f32) -> Vec3 {
    let o = w.player.origin;
    let (x, z) = (o.x + dx, o.z + dz);
    Vec3::new(x, super::scene::floor_at(w, x, z) + dy, z)
}

fn buf() -> Buf {
    (Vec::new(), Vec::new(), Vec::new())
}

fn finish(b: Buf) -> Mesh {
    build_mesh(b.0, b.1, b.2)
}

/// A low-poly ellipsoid (flat-shaded facets, the look of the rest of the world). `colour` picks
/// each corner's colour from its offset from the centre (scaled to a unit sphere) so a body can be
/// darker on top, banded or pale-bellied. `floor` flattens everything below that height.
fn blob(b: &mut Buf, centre: Vec3, r: Vec3, segs: usize, rings: usize, floor: Option<f32>, colour: &dyn Fn(Vec3) -> [f32; 4]) {
    let at = |ri: usize, si: usize| -> (Vec3, Vec3) {
        let th = ri as f32 / rings as f32 * std::f32::consts::PI;
        let ph = si as f32 / segs as f32 * std::f32::consts::TAU;
        let u = Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
        let mut p = centre + u * r;
        if let Some(f) = floor {
            p.y = p.y.max(f);
        }
        (p, u)
    };
    for ri in 0..rings {
        for si in 0..segs {
            let (a, ua) = at(ri, si);
            let (bb, ub) = at(ri + 1, si);
            let (c, uc) = at(ri + 1, si + 1);
            let (d, ud) = at(ri, si + 1);
            if ri + 1 < rings || floor.is_none() {
                tri(&mut b.0, &mut b.1, &mut b.2, a, c, bb, colour(ua), colour(uc), colour(ub));
            }
            if ri > 0 {
                tri(&mut b.0, &mut b.1, &mut b.2, a, d, c, colour(ua), colour(ud), colour(uc));
            }
        }
    }
}

/// A thin tapering stalk (four-sided) from `a` to `b`.
fn stalk(b: &mut Buf, a: Vec3, z: Vec3, ra: f32, rb: f32, ca: [f32; 4], cb: [f32; 4]) {
    let axis = (z - a).normalize_or(Vec3::Y);
    let s = if axis.y.abs() < 0.9 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
    let u = axis.cross(s);
    let ring = |c: Vec3, r: f32| [c + s * r, c + u * r, c - s * r, c - u * r];
    let (lo, hi) = (ring(a, ra), ring(z, rb));
    for k in 0..4 {
        let j = (k + 1) % 4;
        tri(&mut b.0, &mut b.1, &mut b.2, lo[k], hi[k], hi[j], ca, cb, cb);
        tri(&mut b.0, &mut b.1, &mut b.2, lo[k], hi[j], lo[j], ca, cb, ca);
    }
}

/// In the smoke test, say how many of each animal the showcase put on screen and where the ants are.
fn report_showcase(show: Option<Res<CritterShowcase>>, mut said: Local<bool>, sim: Res<Sim>, snails: Query<&Transform, With<Snail>>, ants: Query<&Transform, With<Ant>>, flies: Query<&Transform, With<Butterfly>>, birds: Query<&Transform, With<Bird>>) {
    if show.is_none() || *said {
        return;
    }
    *said = true;
    let shown = |q: Vec<&Transform>| q.iter().filter(|t| t.scale != Vec3::ZERO).count();
    let o = sim.0.player.origin;
    let near = ants.iter().filter(|t| t.scale != Vec3::ZERO).map(|t| t.translation.distance(o)).fold(f32::MAX, f32::min);
    println!("SMOKE critters snails={} ants={} butterflies={} birds={} nearest_ant_m={near:.2}", shown(snails.iter().collect()), shown(ants.iter().collect()), shown(flies.iter().collect()), shown(birds.iter().collect()));
}

// ---------------------------------------------------------------------------------------------
// Snails

const SNAIL_COUNT: usize = 6;
/// A snail is drawn this long (a little larger than life, like the aphids, so it can be found).
const SNAIL_LEN: f32 = 0.07;
/// Where the snails set out from, metres from the stem.
const SNAIL_START: f32 = 1.8;
/// Share of the event spent crawling in; then they climb onto the leaves.
const SNAIL_ARRIVE: f32 = 0.3;

#[derive(Component)]
struct Snail {
    k: usize,
    phase: f32,
}

/// A snail, one unit long along +z (head forward): a soft, flat-bottomed foot, a head with two
/// eye stalks and two short feelers, and a banded spiral shell on its back.
fn snail_mesh() -> Mesh {
    let mut b = buf();
    let body = pal::SNAIL_BODY;
    let foot = |u: Vec3| lin(if u.y > 0.35 { shade(body, 0.86) } else if u.y < -0.2 { shade(body, 1.08) } else { body });
    blob(&mut b, Vec3::new(0.0, 0.07, -0.02), Vec3::new(0.15, 0.09, 0.5), 10, 6, Some(0.0), &foot);
    blob(&mut b, Vec3::new(0.0, 0.13, 0.4), Vec3::new(0.1, 0.09, 0.13), 8, 5, Some(0.0), &foot);
    let (sk, eye) = (lin(shade(body, 0.8)), lin(pal::SNAIL_EYE));
    for s in [-1.0f32, 1.0] {
        let top = Vec3::new(s * 0.1, 0.4, 0.62);
        stalk(&mut b, Vec3::new(s * 0.04, 0.18, 0.46), top, 0.022, 0.012, sk, sk);
        blob(&mut b, top, Vec3::splat(0.03), 6, 4, None, &|_| eye);
        stalk(&mut b, Vec3::new(s * 0.05, 0.1, 0.5), Vec3::new(s * 0.09, 0.07, 0.63), 0.016, 0.008, sk, sk);
    }
    // The shell: a tube winding out from the apex, coiled over the back, mouth down at the body.
    let centre = Vec3::new(0.0, 0.34, -0.1);
    let turns = 2.6f32;
    let steps = 44;
    let ring_n = 8;
    let a1 = std::f32::consts::PI * 0.62;
    let a0 = a1 - turns * std::f32::consts::TAU;
    let path = |u: f32| -> Vec3 {
        let a = a0 + (a1 - a0) * u;
        let rr = 0.02 + 0.2 * u.powf(1.25);
        centre + Vec3::new((1.0 - u) * 0.13, a.cos() * rr, a.sin() * rr)
    };
    let tube = |u: f32| 0.012 + 0.15 * u.powf(1.1);
    let shell = pal::SNAIL_SHELL;
    let mut prev: Vec<Vec3> = Vec::new();
    let mut prev_c: Vec<[f32; 4]> = Vec::new();
    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let p = path(u);
        let t = (path((u + 0.01).min(1.0)) - path((u - 0.01).max(0.0))).normalize_or(Vec3::Z);
        let n1 = t.cross(Vec3::X).normalize_or(Vec3::Y);
        let n2 = t.cross(n1).normalize_or(Vec3::Z);
        let mut ring = Vec::with_capacity(ring_n);
        let mut cols = Vec::with_capacity(ring_n);
        for k in 0..ring_n {
            let psi = k as f32 / ring_n as f32 * std::f32::consts::TAU;
            ring.push(p + (n1 * psi.cos() + n2 * psi.sin()) * tube(u));
            // Dark bands run along the spiral; fine growth lines cross it.
            let band = matches!(k, 1 | 2 | 5);
            let growth = if (u * 60.0).fract() < 0.18 { 0.9 } else { 1.0 };
            let c = if i == steps { pal::SNAIL_LIP } else if band { pal::SNAIL_BAND } else { shade(shell, growth * (0.92 + 0.16 * hash01(i as u32, k as u32))) };
            cols.push(lin(c));
        }
        if !prev.is_empty() {
            for k in 0..ring_n {
                let j = (k + 1) % ring_n;
                tri(&mut b.0, &mut b.1, &mut b.2, prev[k], ring[k], ring[j], prev_c[k], cols[k], cols[j]);
                tri(&mut b.0, &mut b.1, &mut b.2, prev[k], ring[j], prev[j], prev_c[k], cols[j], prev_c[j]);
            }
        }
        prev = ring;
        prev_c = cols;
    }
    finish(b)
}

fn spawn_snails(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(snail_mesh());
    // Shiny, damp skin and shell.
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.35, double_sided: true, cull_mode: None, ..default() });
    for k in 0..SNAIL_COUNT {
        commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default().with_scale(Vec3::ZERO), bevy::light::NotShadowCaster, Snail { k, phase: snail_phase(k) }));
    }
}

/// Where along its crawl the snails are: 0 at the start of the event, 1 at the end.
fn snail_progress(day: u32, hour: f32, start: u32, days: u32) -> f32 {
    ((day.saturating_sub(start)) as f32 + hour / 24.0) / days.max(1) as f32
}

/// How many snails show: more for a stronger visit, fewer when Defence or ants put them off
/// (the same put-off the simulation uses for their bites).
fn snails_shown(strength: f32, put_off: f32) -> usize {
    ((strength.clamp(0.5, 2.5) * 2.4 * put_off).round() as usize).clamp(1, SNAIL_COUNT)
}

/// Distance from the stem along a snail's path at progress `f`.
fn snail_distance(f: f32) -> f32 {
    let g = (f / SNAIL_ARRIVE).clamp(0.0, 1.0);
    SNAIL_START + (0.1 - SNAIL_START) * g
}

/// A slight wander so the trail and the crawl are not ruler-straight.
fn snail_wobble(d: f32, phase: f32) -> f32 {
    (d * 3.1 + phase).sin() * 0.07 + (d * 7.3 + phase * 2.0).sin() * 0.025
}

fn snail_path_point(w: &crate::sim::world::World, angle: f32, phase: f32, d: f32) -> Vec3 {
    let o = w.player.origin;
    let a = angle + snail_wobble(d, phase) / d.max(0.3);
    let (x, z) = (o.x + a.cos() * d, o.z + a.sin() * d);
    Vec3::new(x, super::scene::floor_at(w, x, z), z)
}

#[allow(clippy::too_many_arguments)]
fn crawl_snails(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, cut: Res<super::below::GroundCut>, ribs: Res<super::plant_render::LeafRibs>, show: Option<Res<CritterShowcase>>, mut paths: ResMut<SnailPaths>, mut spots: ResMut<Spots>, mut q: Query<(&mut Transform, &Snail)>) {
    let w = &sim.0;
    spots.snails.clear();
    if show.is_some() {
        // One on the ground, one on the leaf closest to the camera's side.
        let leaf = ribs.0.iter().max_by(|a, b| (a.base.x + a.base.z).partial_cmp(&(b.base.x + b.base.z)).unwrap_or(std::cmp::Ordering::Equal));
        for (mut tf, s) in &mut q {
            tf.translation = showcase_at(w, 0.18, 0.0, 0.16);
            tf.rotation = Quat::from_rotation_y(0.6);
            tf.scale = if s.k == 0 { Vec3::splat(SNAIL_LEN) } else { Vec3::ZERO };
            if let (1, Some(rib)) = (s.k, leaf) {
                let up = if rib.normal.y < 0.0 { -rib.normal } else { rib.normal };
                tf.translation = rib.point(0.45) + rib.side * (rib.len * 0.1) + up * 0.004;
                tf.rotation = Transform::IDENTITY.looking_to(-(rib.side + rib.dir * 0.5).normalize_or(Vec3::Z), up).rotation;
                tf.scale = Vec3::splat(SNAIL_LEN);
            }
        }
        return;
    }
    let here = w.hazards.current.as_ref().filter(|h| h.kind == crate::sim::events::HazardKind::Grazers);
    if let Some(h) = here {
        paths.plan(w, h.start);
    }
    let t = time.elapsed_secs();
    let p = &w.player;
    let put_off = (1.0 - 0.8 * p.defence_now()) * if p.ants_active() { 0.25 } else { 1.0 };
    // The low leaves in their reach, lowest first: what they climb onto and eat (as drawn).
    let mut low: Vec<&super::plant_render::LeafRib> = ribs
        .0
        .iter()
        .filter(|r| p.phytomers.get(r.node).and_then(|ph| ph.leaf.as_ref()).is_some_and(|l| l.pos.y - p.origin.y <= GRAZE_REACH))
        .collect();
    low.sort_by(|a, b| a.base.y.partial_cmp(&b.base.y).unwrap_or(std::cmp::Ordering::Equal));
    for (mut tf, s) in &mut q {
        let Some(h) = here.filter(|h| s.k < snails_shown(h.strength, put_off)) else {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        };
        let f = snail_progress(w.climate.day, clock.hour(), h.start, h.days).clamp(0.0, 1.0);
        let creep = 1.0 + (t * 1.3 + s.phase).sin() * 0.06; // the foot stretches as it glides
        // One snail to a leaf: the first ones climb the lowest leaves; any more wait apart on the
        // ground round the stem (two never sit in one spot).
        let on_leaf = (f >= SNAIL_ARRIVE && p.alive && p.leaf_count() > 1).then(|| low.get(s.k)).flatten();
        if let Some(rib) = on_leaf {
            // On the leaf it is eating, on the blade beside the midrib, head toward the edge.
            let edge = rib.side * if s.k % 2 == 0 { 1.0 } else { -1.0 };
            let along = 0.45 + 0.08 * (t * 0.07 + s.phase).sin();
            let up = if rib.normal.y < 0.0 { -rib.normal } else { rib.normal };
            tf.translation = rib.point(along) + edge * (rib.len * 0.1) + up * 0.004;
            let head = (edge + rib.dir * 0.5).normalize_or(Vec3::Z);
            tf.rotation = Transform::IDENTITY.looking_to(-head, up).rotation;
            tf.scale = Vec3::new(SNAIL_LEN, SNAIL_LEN, SNAIL_LEN * creep);
            spots.snails.push((tf.translation, SNAIL_ROOM));
            continue;
        }
        // Crawling in over the ground (or, with nothing in reach, waiting round the stem), on a
        // path clear of rocks, logs and trunks.
        let angle = paths.angles[s.k];
        let d = snail_distance(f).max(if f >= SNAIL_ARRIVE { SNAIL_WAIT + 0.03 * (t * 0.2 + s.phase).sin() } else { 0.0 });
        let here_pt = snail_path_point(w, angle, s.phase, d);
        let ahead = snail_path_point(w, angle, s.phase, (d - 0.05).max(0.05));
        let toward = Vec3::new(ahead.x - here_pt.x, 0.0, ahead.z - here_pt.z).normalize_or(Vec3::Z);
        tf.translation = here_pt;
        tf.rotation = Quat::from_rotation_y(toward.x.atan2(toward.z));
        // In Below, none crawl on the ground that is cut away.
        tf.scale = if cut.removes(tf.translation) { Vec3::ZERO } else { Vec3::new(SNAIL_LEN, SNAIL_LEN, SNAIL_LEN * creep) };
        spots.snails.push((tf.translation, SNAIL_ROOM));
    }
}

/// How far from the stem snails with no leaf of their own wait, m.
const SNAIL_WAIT: f32 = 0.2;

/// The bearing each snail crawls in on for the current visit: near its own share of the circle,
/// turned until the whole path is clear of rocks, logs and trunks, and far enough from the
/// others' that two never wait in one spot.
#[derive(Resource)]
struct SnailPaths {
    start: Option<u32>,
    angles: [f32; SNAIL_COUNT],
}

impl Default for SnailPaths {
    fn default() -> Self {
        Self { start: None, angles: std::array::from_fn(|k| snail_home_angle(k)) }
    }
}

fn snail_phase(k: usize) -> f32 {
    k as f32 * 1.7
}

fn snail_home_angle(k: usize) -> f32 {
    k as f32 / SNAIL_COUNT as f32 * std::f32::consts::TAU + 0.4
}

impl SnailPaths {
    fn plan(&mut self, w: &crate::sim::world::World, start: u32) {
        if self.start == Some(start) {
            return;
        }
        self.start = Some(start);
        let clear = |a: f32, phase: f32| -> bool {
            let mut d = SNAIL_WAIT;
            while d <= SNAIL_START {
                let pt = snail_path_point(w, a, phase, d);
                if !w.clear_of_ground(pt.x, pt.z, SNAIL_ROOM) || !w.clear_of_plants(pt.x, pt.z, SNAIL_ROOM, None) {
                    return false;
                }
                d += 0.08;
            }
            true
        };
        // Bearings at least this far apart (radians): about two snail lengths where they wait.
        let apart = 2.5 * SNAIL_ROOM / SNAIL_WAIT;
        let mut chosen: Vec<f32> = Vec::new();
        for k in 0..SNAIL_COUNT {
            let home = snail_home_angle(k);
            let free = |a: f32, chosen: &[f32]| chosen.iter().all(|c| ((a - c + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs() >= apart);
            let a = (0..24)
                .map(|i| home + if i % 2 == 0 { 1.0 } else { -1.0 } * (i / 2) as f32 * 0.13)
                .find(|&a| free(a, &chosen) && clear(a, snail_phase(k)))
                .or_else(|| (0..24).map(|i| home + if i % 2 == 0 { 1.0 } else { -1.0 } * (i / 2) as f32 * 0.13).find(|&a| free(a, &chosen)))
                .unwrap_or(home);
            self.angles[k] = a;
            chosen.push(a);
        }
    }
}

/// The silvery trails the snails leave on the ground, from where they set out to where they are;
/// they stay a few days after the snails have gone, fading.
#[derive(Component)]
struct Slime;

/// Days a trail stays after the snails have gone.
const SLIME_DAYS: f32 = 6.0;

fn spawn_slime(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(build_mesh(Vec::new(), Vec::new(), Vec::new()));
    let mut base = pal::SLIME;
    base.set_alpha(0.3);
    let mat = materials.add(StandardMaterial { base_color: base, perceptual_roughness: 0.12, metallic: 0.25, reflectance: 0.8, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() });
    commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), bevy::light::NotShadowCaster, Slime));
}

#[derive(Default)]
struct SlimeState {
    /// The visit the trails belong to: start day, days, strength.
    visit: Option<(u32, u32, f32)>,
    /// Day and hour (in tenths) the mesh was last built for, to rebuild only when it changes.
    built: Option<(u32, u32, bool)>,
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn lay_slime(
    sim: Res<Sim>,
    clock: Res<Clock>,
    cut: Res<super::below::GroundCut>,
    paths: Res<SnailPaths>,
    mut state: Local<SlimeState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    q: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>), With<Slime>>,
) {
    let w = &sim.0;
    if let Some(h) = w.hazards.current.as_ref().filter(|h| h.kind == crate::sim::events::HazardKind::Grazers) {
        state.visit = Some((h.start, h.days, h.strength));
    }
    let Some((start, days, strength)) = state.visit else { return };
    let since_end = w.climate.day as f32 + clock.hour() / 24.0 - (start + days) as f32;
    let fade = if since_end <= 0.0 { 1.0 } else { 1.0 - since_end / SLIME_DAYS };
    let key = (w.climate.day, (clock.hour() * 2.0) as u32, cut.0.is_some());
    if state.built == Some(key) {
        return;
    }
    state.built = Some(key);
    let Ok((mesh, mat)) = q.single() else { return };
    if let Some(mut m) = materials.get_mut(&mat.0) {
        let mut c = pal::SLIME;
        c.set_alpha(0.3 * fade.clamp(0.0, 1.0));
        m.base_color = c;
    }
    let mut b = buf();
    if fade > 0.0 {
        let p = &w.player;
        let put_off = (1.0 - 0.8 * p.defence_now()) * if p.ants_active() { 0.25 } else { 1.0 };
        let f = if since_end <= 0.0 { snail_progress(w.climate.day, clock.hour(), start, days).clamp(0.0, 1.0) } else { 1.0 };
        let reached = snail_distance(f);
        let col = lin(Color::WHITE);
        for k in 0..snails_shown(strength, put_off) {
            let (angle, phase) = (paths.angles[k], snail_phase(k));
            let mut d = SNAIL_START;
            let mut prev: Option<(Vec3, Vec3)> = None;
            while d > reached {
                let a = snail_path_point(w, angle, phase, d) + Vec3::Y * 0.003;
                let next = snail_path_point(w, angle, phase, (d - 0.05).max(reached));
                let along = Vec3::new(next.x - a.x, 0.0, next.z - a.z).normalize_or(Vec3::X);
                let side = along.cross(Vec3::Y).normalize_or(Vec3::Z) * (0.006 + 0.002 * (d * 9.0 + phase).sin());
                let (l, r) = (a - side, a + side);
                if let Some((pl, pr)) = prev {
                    if !cut.removes(a) {
                        tri(&mut b.0, &mut b.1, &mut b.2, pl, l, r, col, col, col);
                        tri(&mut b.0, &mut b.1, &mut b.2, pl, r, pr, col, col, col);
                    }
                }
                prev = Some((l, r));
                d -= 0.05;
            }
        }
    } else {
        state.visit = None;
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        *m = finish(b);
    }
}

// ---------------------------------------------------------------------------------------------
// Ants (Ant pact)

const ANT_COUNT: usize = 14;
/// Drawn larger than life (like the aphids), or they would be specks.
const ANT_LEN: f32 = 0.032;

#[derive(Component)]
struct Ant {
    /// The internode it is walking on.
    node: usize,
    /// 0 at the internode's base, 1 at its top.
    t: f32,
    /// Walking up (+1) or down (-1).
    way: f32,
    /// Where round the stem it walks.
    around: f32,
    seed: u32,
    hops: u32,
}

/// An ant, one unit long along +z: head, thorax and a big dark gaster on a narrow waist, six legs
/// and two elbowed feelers.
fn ant_mesh() -> Mesh {
    let mut b = buf();
    let (body, gaster) = (lin(pal::ANT_BODY), lin(pal::ANT_GASTER));
    blob(&mut b, Vec3::new(0.0, 0.12, 0.36), Vec3::new(0.11, 0.09, 0.12), 6, 4, None, &|_| body);
    blob(&mut b, Vec3::new(0.0, 0.12, 0.1), Vec3::new(0.07, 0.07, 0.15), 6, 4, None, &|_| body);
    blob(&mut b, Vec3::new(0.0, 0.14, -0.27), Vec3::new(0.14, 0.12, 0.2), 6, 4, None, &|_| gaster);
    for s in [-1.0f32, 1.0] {
        for (k, z) in [0.18f32, 0.1, 0.02].iter().enumerate() {
            let knee = Vec3::new(s * 0.2, 0.2, *z + (k as f32 - 1.0) * 0.08);
            let foot = Vec3::new(s * 0.3, 0.0, *z + (k as f32 - 1.0) * 0.2);
            stalk(&mut b, Vec3::new(s * 0.04, 0.1, *z), knee, 0.015, 0.012, body, body);
            stalk(&mut b, knee, foot, 0.012, 0.008, body, gaster);
        }
        let elbow = Vec3::new(s * 0.08, 0.26, 0.5);
        stalk(&mut b, Vec3::new(s * 0.04, 0.16, 0.45), elbow, 0.012, 0.01, body, body);
        stalk(&mut b, elbow, Vec3::new(s * 0.14, 0.2, 0.66), 0.01, 0.008, body, body);
    }
    finish(b)
}

fn spawn_ants(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(ant_mesh());
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.4, ..default() });
    for k in 0..ANT_COUNT {
        let seed = 0xA17 + k as u32 * 31;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::default().with_scale(Vec3::ZERO),
            bevy::light::NotShadowCaster,
            // Each walks its own line round the stem (evenly spread), so two on one stem pass side by side.
            Ant { node: usize::MAX, t: hash01(seed, 1), way: if k % 2 == 0 { 1.0 } else { -1.0 }, around: (k as f32 + 0.5) / ANT_COUNT as f32 * std::f32::consts::TAU, seed, hops: 0 },
        ));
    }
}

/// Ants walk the stems while the Ant pact's nectaries pay them, gather at the aphid colonies, and
/// half of them patrol the leaves, out along the blade and back.
fn walk_ants(time: Res<Time<Real>>, sim: Res<Sim>, ribs: Res<super::plant_render::LeafRibs>, show: Option<Res<CritterShowcase>>, mut q: Query<(&mut Transform, &mut Ant)>) {
    let p = &sim.0.player;
    let on = p.alive && (p.ants_active() || show.is_some());
    let dt = time.delta_secs().min(0.1);
    let n = p.phytomers.len();
    for (mut tf, mut a) in &mut q {
        if !on || n == 0 {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            a.node = usize::MAX;
            continue;
        }
        let leafy = a.seed % 2 == 1;
        let usable = |i: usize| -> bool { !p.phytomers[i].dead && (!leafy || p.phytomers[i].leaf.is_some()) };
        // A new (or lost) ant starts on a colony when there is one, else somewhere on the plant.
        if a.node >= n || !usable(a.node) {
            let colonies: Vec<usize> = p.living().filter(|(i, ph)| ph.pests > 0.05 && usable(*i)).map(|(i, _)| i).collect();
            let mut all: Vec<usize> = p.living().filter(|(i, _)| usable(*i)).map(|(i, _)| i).collect();
            if leafy {
                // Patrollers keep to the sunlit outer leaves, where they can be seen.
                all.sort_by(|x, y| {
                    let lx = p.phytomers[*x].leaf.as_ref().map(|l| l.light).unwrap_or(0.0);
                    let ly = p.phytomers[*y].leaf.as_ref().map(|l| l.light).unwrap_or(0.0);
                    ly.partial_cmp(&lx).unwrap_or(std::cmp::Ordering::Equal)
                });
                all.truncate((all.len() / 6).max(4));
            }
            if all.is_empty() {
                tf.scale = Vec3::ZERO;
                continue;
            }
            let pick = hash01(a.seed, a.hops + 7);
            a.node = if !colonies.is_empty() && pick < 0.6 { colonies[(pick * 97.0) as usize % colonies.len()] } else { all[(pick * 131.0) as usize % all.len()] };
            a.t = if leafy { 0.0 } else { a.t };
            a.way = if leafy { 1.0 } else { a.way };
            a.hops += 1;
        }
        let ph = &p.phytomers[a.node];
        // The path: along the internode, or (patrollers) from the node out across the leaf.
        let rib = if leafy { ribs.0.iter().find(|r| r.node == a.node) } else { None };
        let (from, to, lift, up) = match rib {
            Some(r) => {
                // Along the drawn midrib (its arch followed in two straight steps).
                let up = if r.normal.y < 0.0 { -r.normal } else { r.normal };
                let (p0, p1, p2) = (r.point(0.05), r.point(0.5), r.point(0.92));
                let (from, to) = if a.t < 0.5 { (p0, p1) } else { (p1, p2) };
                let local = if a.t < 0.5 { a.t * 2.0 } else { a.t * 2.0 - 1.0 };
                // Each patroller keeps to its own lane beside the midrib, so two on one leaf pass
                // side by side instead of through each other.
                let lane = (a.around.sin() * 0.6 + 0.2 * a.around.cos().signum()) * r.len * 0.12;
                let at = from.lerp(to, local.clamp(0.0, 1.0)) + up * 0.003 + r.side * lane;
                let len = p0.distance(p1) + p1.distance(p2);
                let speed = if ph.pests > 0.05 { 0.012 } else { 0.035 };
                a.t += a.way * speed * dt / len.max(0.005);
                if a.t > 1.0 {
                    a.way = -1.0;
                    a.t = 1.0;
                } else if a.t < 0.0 {
                    a.node = usize::MAX;
                    a.hops += 1;
                }
                let fwd = (to - from).normalize_or(Vec3::Y) * a.way;
                tf.translation = at;
                tf.rotation = Transform::IDENTITY.looking_to(-fwd, up).rotation;
                tf.scale = Vec3::splat(ANT_LEN);
                continue;
            }
            None if leafy => {
                // The leaf is not drawn yet (or has gone): find another.
                a.node = usize::MAX;
                continue;
            }
            _ => {
                let axis = ph.dir.normalize_or(Vec3::Y);
                let side = if axis.y.abs() < 0.95 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
                let out = side * a.around.cos() + axis.cross(side) * a.around.sin();
                (ph.base, ph.top(), (ph.radius * 1.6).max(0.0025) + 0.001, out)
            }
        };
        let len = from.distance(to).max(0.005);
        // At a colony they slow down to tend it.
        let speed = if ph.pests > 0.05 { 0.012 } else { 0.035 };
        a.t += a.way * speed * dt / len;
        if a.t > 1.0 || a.t < 0.0 {
            a.hops += 1;
            let up_end = a.t > 1.0;
            if leafy {
                // Out to the leaf's end and back; back at the node, on to the next leaf.
                if up_end {
                    a.way = -1.0;
                    a.t = 1.0;
                } else {
                    a.node = usize::MAX;
                }
                continue;
            }
            let next = if up_end {
                let kids: Vec<usize> = p.living().filter(|(_, k)| k.parent == Some(a.node)).map(|(i, _)| i).collect();
                (!kids.is_empty()).then(|| kids[(hash01(a.seed, a.hops) * 53.0) as usize % kids.len()])
            } else {
                ph.parent
            };
            match next {
                Some(nx) if !p.phytomers[nx].dead => {
                    a.node = nx;
                    a.t = if up_end { 0.0 } else { 1.0 };
                }
                _ => {
                    a.way = -a.way;
                    a.t = a.t.clamp(0.0, 1.0);
                }
            }
            continue;
        }
        let fwd = (to - from).normalize_or(Vec3::Y) * a.way;
        tf.translation = from.lerp(to, a.t.clamp(0.0, 1.0)) + up * lift;
        tf.rotation = Transform::IDENTITY.looking_to(-fwd, up).rotation;
        tf.scale = Vec3::splat(ANT_LEN);
    }
}

// ---------------------------------------------------------------------------------------------
// Wings (butterflies and birds)

/// The wing beat of a butterfly or bird: the angle its wings are raised (0 = spread flat) and how
/// far they are folded in (1 = spread).
#[derive(Component, Default)]
struct Flap {
    angle: f32,
    spread: f32,
    /// 0 = wings out to the sides, 1 = folded back along the body (a perched bird).
    fold: f32,
}

/// One wing, a child of the animal; `side` is -1 for the left wing, +1 for the right.
#[derive(Component)]
struct Wing {
    side: f32,
    pivot: Vec3,
}

fn beat_wings(owners: Query<&Flap>, mut wings: Query<(&mut Transform, &Wing, &ChildOf)>) {
    for (mut tf, w, parent) in &mut wings {
        let Ok(f) = owners.get(parent.parent()) else { continue };
        tf.translation = w.pivot;
        tf.rotation = Quat::from_rotation_y(w.side * f.fold * std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(w.side * f.angle);
        tf.scale = Vec3::new(f.spread.max(0.05), 1.0, 1.0);
    }
}

// ---------------------------------------------------------------------------------------------
// Butterflies

const BUTTERFLY_COUNT: usize = 24;
const BUTTERFLY_SIZE: f32 = 0.04;

#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Wander,
    ToFlower,
    Sitting,
}

#[derive(Component)]
struct Butterfly {
    home: Vec3,
    range: f32,
    pos: Vec3,
    target: Vec3,
    mood: Mood,
    /// Seconds left in this mood.
    left: f32,
    seed: u32,
    picks: u32,
    beat: f32,
}

/// One butterfly wing pair on side `s` (in the xz plane, root at the body): fore and hind wing
/// in the kind's colour with a dark margin, an eyespot on the hind wing, darker underneath.
fn butterfly_wing_mesh(s: f32, base: Color) -> Mesh {
    let mut b = buf();
    let main = lin(base);
    let edge = lin(pal::BUTTERFLY_MARGIN);
    let under = lin(shade(base, 0.55));
    let fore = [Vec3::new(0.02, 0.0, 0.12), Vec3::new(0.5, 0.0, 0.55), Vec3::new(0.98, 0.0, 0.42), Vec3::new(0.86, 0.0, 0.05), Vec3::new(0.3, 0.0, -0.05)];
    let hind = [Vec3::new(0.02, 0.0, -0.04), Vec3::new(0.55, 0.0, -0.08), Vec3::new(0.7, 0.0, -0.45), Vec3::new(0.32, 0.0, -0.7), Vec3::new(0.05, 0.0, -0.38)];
    let mut panel = |pts: &[Vec3], lift: f32| {
        let root = pts[0];
        let inner: Vec<Vec3> = pts.iter().map(|p| root + (*p - root) * 0.72).collect();
        let sx = |v: Vec3| Vec3::new(v.x * s, v.y + lift, v.z);
        for k in 1..pts.len() - 1 {
            // Upper side, then the paler underside the other way round.
            tri(&mut b.0, &mut b.1, &mut b.2, sx(root), sx(inner[k]), sx(inner[k + 1]), main, main, main);
            tri(&mut b.0, &mut b.1, &mut b.2, sx(root), sx(inner[k + 1]), sx(inner[k]), under, under, under);
        }
        for k in 0..pts.len() {
            let j = (k + 1) % pts.len();
            if k == 0 || j == 0 {
                continue;
            }
            tri(&mut b.0, &mut b.1, &mut b.2, sx(inner[k]), sx(pts[k]), sx(pts[j]), edge, edge, edge);
            tri(&mut b.0, &mut b.1, &mut b.2, sx(inner[k]), sx(pts[j]), sx(inner[j]), edge, edge, edge);
            tri(&mut b.0, &mut b.1, &mut b.2, sx(inner[k]), sx(pts[j]), sx(pts[k]), under, under, under);
            tri(&mut b.0, &mut b.1, &mut b.2, sx(inner[k]), sx(inner[j]), sx(pts[j]), under, under, under);
        }
    };
    panel(&fore, 0.004);
    panel(&hind, 0.0);
    // Eyespot on the hind wing: a gold ring round a dark pupil.
    let c = Vec3::new(0.4 * s, 0.008, -0.36);
    let (ring, eye) = (lin(pal::BUTTERFLY_EYE_RING), lin(pal::BUTTERFLY_EYE));
    for k in 0..6 {
        let a0 = k as f32 / 6.0 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / 6.0 * std::f32::consts::TAU;
        let p = |a: f32, r: f32| c + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let (o0, o1) = if s > 0.0 { (p(a1, 0.09), p(a0, 0.09)) } else { (p(a0, 0.09), p(a1, 0.09)) };
        let (i0, i1) = if s > 0.0 { (p(a1, 0.045), p(a0, 0.045)) } else { (p(a0, 0.045), p(a1, 0.045)) };
        tri(&mut b.0, &mut b.1, &mut b.2, i0, o1, o0, ring, ring, ring);
        tri(&mut b.0, &mut b.1, &mut b.2, i0, i1, o1, ring, ring, ring);
        tri(&mut b.0, &mut b.1, &mut b.2, c + Vec3::Y * 0.001, i1, i0, eye, eye, eye);
    }
    finish(b)
}

fn butterfly_body_mesh() -> Mesh {
    let mut b = buf();
    let body = lin(pal::BUTTERFLY_BODY);
    blob(&mut b, Vec3::new(0.0, 0.0, 0.05), Vec3::new(0.06, 0.06, 0.4), 6, 4, None, &|_| body);
    blob(&mut b, Vec3::new(0.0, 0.01, 0.47), Vec3::splat(0.06), 5, 3, None, &|_| body);
    for s in [-1.0f32, 1.0] {
        let tip = Vec3::new(s * 0.2, 0.12, 0.9);
        stalk(&mut b, Vec3::new(s * 0.02, 0.03, 0.5), tip, 0.01, 0.008, body, body);
        blob(&mut b, tip, Vec3::splat(0.025), 4, 3, None, &|_| body);
    }
    finish(b)
}

fn spawn_butterflies(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0xB077);
    let body = meshes.add(butterfly_body_mesh());
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, double_sided: true, cull_mode: None, perceptual_roughness: 0.7, ..default() });
    let wings: Vec<(Handle<Mesh>, Handle<Mesh>)> = pal::BUTTERFLY.iter().map(|c| (meshes.add(butterfly_wing_mesh(-1.0, *c)), meshes.add(butterfly_wing_mesh(1.0, *c)))).collect();
    for k in 0..BUTTERFLY_COUNT {
        let home = Vec3::new(rng.random_range(-half * 0.8..half * 0.8), rng.random_range(0.4..1.1), rng.random_range(-half * 0.8..half * 0.8));
        let (wl, wr) = wings[k % wings.len()].clone();
        commands
            .spawn((
                Transform::from_translation(home).with_scale(Vec3::ZERO),
                Visibility::default(),
                Butterfly { home, range: rng.random_range(0.8..2.5), pos: home, target: home, mood: Mood::Wander, left: 0.0, seed: 0xB0 + k as u32 * 17, picks: 0, beat: rng.random_range(0.0..10.0) },
                Flap { angle: 0.0, spread: 1.0, fold: 0.0 },
            ))
            .with_children(|p| {
                p.spawn((Mesh3d(body.clone()), MeshMaterial3d(mat.clone()), Transform::default(), bevy::light::NotShadowCaster));
                p.spawn((Mesh3d(wl), MeshMaterial3d(mat.clone()), Transform::default(), bevy::light::NotShadowCaster, Wing { side: -1.0, pivot: Vec3::new(-0.03, 0.02, 0.1) }));
                p.spawn((Mesh3d(wr), MeshMaterial3d(mat.clone()), Transform::default(), bevy::light::NotShadowCaster, Wing { side: 1.0, pivot: Vec3::new(0.03, 0.02, 0.1) }));
            });
    }
}

/// Where butterflies feed: your plant's open flowers (only if insects pollinate it; the Ant
/// pact's ants chase most of them off, as in the simulation) and the wildflowers in bloom.
fn flower_spots(sim: &Sim, wild: &Query<(&GlobalTransform, &super::scene::Flower)>) -> Vec<(Vec3, bool)> {
    let p = &sim.0.player;
    let mut spots = Vec::new();
    if p.alive && p.kind().pollination == crate::sim::species::Pollination::Insects {
        for f in p.flowers.iter().filter(|f| f.stage == crate::sim::bloom::Stage::Open) {
            if let Some(ph) = p.phytomers.get(f.node) {
                spots.push((ph.top() + Vec3::Y * 0.02, true));
            }
        }
    }
    for (g, _) in wild.iter() {
        let s = g.compute_transform().scale.x;
        if s > 0.02 {
            spots.push((g.translation() + Vec3::Y * (s * 0.6 + 0.01), false));
        }
    }
    spots
}

#[allow(clippy::too_many_arguments)]
fn fly_butterflies(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, show: Option<Res<CritterShowcase>>, wild: Query<(&GlobalTransform, &super::scene::Flower)>, mut spots_now: ResMut<Spots>, mut q: Query<(&mut Transform, &mut Butterfly, &mut Flap)>) {
    let c = &sim.0.climate;
    spots_now.butterflies.clear();
    if show.is_some() {
        for (k, (mut tf, _, mut flap)) in q.iter_mut().enumerate() {
            let poses = [(-0.2, 0.2, 0.12, 0.2), (-0.1, 0.06, 0.28, 1.3), (0.05, 0.3, -0.2, -0.3)];
            if let Some(&(x, y, z, a)) = poses.get(k) {
                tf.translation = showcase_at(&sim.0, x, y, z);
                tf.rotation = Quat::from_rotation_y(0.9 + k as f32);
                tf.scale = Vec3::splat(BUTTERFLY_SIZE);
                flap.angle = a;
                flap.spread = 1.0;
            } else {
                tf.scale = Vec3::ZERO;
            }
        }
        return;
    }
    let out = super::ambience::butterflies_out(c.season(), c.season_progress(), clock.hour(), c.rain, c.temp);
    let t = time.elapsed_secs();
    let dt = time.delta_secs().min(0.1);
    let spots = if out { flower_spots(&sim, &wild) } else { Vec::new() };
    let ants = sim.0.player.ants_active();
    // The flowers taken: one butterfly to a flower (by its seed, so it does not block itself).
    let mut busy: Vec<(u32, Vec3)> = q.iter().filter(|(_, b, _)| matches!(b.mood, Mood::ToFlower | Mood::Sitting)).map(|(_, b, _)| (b.seed, b.target)).collect();
    for (mut tf, mut b, mut flap) in &mut q {
        if !out {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            b.mood = Mood::Wander;
            continue;
        }
        b.left -= dt;
        if b.left <= 0.0 {
            b.picks += 1;
            let r = hash01(b.seed, b.picks);
            match b.mood {
                Mood::Wander | Mood::Sitting if !spots.is_empty() && r < 0.55 => {
                    // Prefer flowers near home; ants on your plant send most of them away.
                    let mut best: Option<(f32, Vec3)> = None;
                    for (k, (s, yours)) in spots.iter().enumerate() {
                        if *yours && ants && hash01(b.seed, b.picks * 7 + k as u32) < 0.65 {
                            continue;
                        }
                        // Taken by another butterfly (or a bird sits there): choose another.
                        let seed = b.seed;
                        if busy.iter().any(|(o, t)| *o != seed && t.distance(*s) < 2.0 * BUTTERFLY_ROOM) || !spots_now.clear_of_others(*s, BUTTERFLY_ROOM, Kind::Butterfly) {
                            continue;
                        }
                        let d = s.distance(b.home) + hash01(b.seed, b.picks * 13 + k as u32) * 3.0 - if *yours { 1.5 } else { 0.0 };
                        if best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, *s));
                        }
                    }
                    if let Some((_, s)) = best {
                        b.target = s;
                        b.mood = Mood::ToFlower;
                        b.left = 12.0;
                        let seed = b.seed;
                        busy.retain(|(o, _)| *o != seed);
                        busy.push((seed, s));
                    } else {
                        b.left = 2.0; // every flower taken: look again in a moment
                    }
                }
                _ => {
                    let a = r * std::f32::consts::TAU;
                    let to = b.home + Vec3::new(a.cos() * b.range, hash01(b.seed, b.picks + 50) * 0.6 - 0.2, a.sin() * b.range);
                    // Never a spot inside a trunk or a rock: then back toward home instead.
                    b.target = if sim.0.clear_of_plants(to.x, to.z, BUTTERFLY_ROOM, None) && (to.y > 0.5 || sim.0.clear_of_ground(to.x, to.z, BUTTERFLY_ROOM)) { to } else { b.home };
                    b.mood = Mood::Wander;
                    let seed = b.seed;
                    busy.retain(|(o, _)| *o != seed);
                    b.left = 2.0 + 3.0 * hash01(b.seed, b.picks + 90);
                }
            }
        }
        let to = b.target - b.pos;
        let dist = to.length();
        if b.mood == Mood::ToFlower && dist < 0.02 {
            b.mood = Mood::Sitting;
            b.left = 3.0 + 4.0 * hash01(b.seed, b.picks + 200);
        }
        if b.mood == Mood::Sitting {
            b.pos = b.target;
            // Resting on the flower: wings held up together, opened now and then to bask.
            let bask = ((t * 0.7 + b.beat).sin() * 0.5 + 0.5).powf(3.0);
            flap.angle = 1.35 - bask * 1.1;
            flap.spread = 1.0;
        } else {
            // Bouncy flight: hops up and down, a little side wobble.
            let speed = if b.mood == Mood::ToFlower { 0.7 } else { 0.45 };
            let step = to.normalize_or_zero() * (speed * dt).min(dist);
            let bob = Vec3::new((t * 5.0 + b.beat).sin() * 0.15, (t * 9.0 + b.beat).sin() * 0.35, 0.0) * dt;
            b.pos += step + bob;
            b.beat += dt;
            flap.angle = 0.45 + (t * 16.0 + b.beat).sin() * 0.95;
            flap.spread = 1.0;
        }
        let heading = Vec3::new(to.x, 0.0, to.z).normalize_or(Vec3::Z);
        tf.translation = b.pos;
        tf.rotation = Quat::from_rotation_y(heading.x.atan2(heading.z));
        tf.scale = Vec3::splat(BUTTERFLY_SIZE);
        if matches!(b.mood, Mood::ToFlower | Mood::Sitting) {
            spots_now.butterflies.push((b.target, BUTTERFLY_ROOM));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Birds

const BIRD_COUNT: usize = 9;
const BIRD_SIZE: f32 = 0.17;

#[derive(Clone, Copy, PartialEq)]
enum Flight {
    Soar,
    ToPerch,
    Perched,
    Home,
}

#[derive(Component)]
struct Bird {
    centre: Vec3,
    radius: f32,
    phase: f32,
    speed: f32,
    pos: Vec3,
    target: Vec3,
    flight: Flight,
    left: f32,
    /// On the ground (hops and pecks) rather than on a branch.
    ground: bool,
    seed: u32,
    picks: u32,
    heading: Vec3,
}

/// A small bird, one unit long along +z: round body (darker back, coloured breast), head with
/// eyes and a pointed beak, a tail fan and thin legs. `kind` 0 is a dark songbird with a warm
/// breast, 1 a green bird with a pale belly.
fn bird_body_mesh(kind: usize) -> Mesh {
    let mut b = buf();
    let (back, belly) = if kind == 0 { (pal::BIRD, pal::BIRD_BREAST) } else { (pal::BIRD_GREEN, pal::BIRD_PALE) };
    let body = move |u: Vec3| lin(if u.y < -0.15 && u.z > -0.6 { belly } else if u.y > 0.5 { shade(back, 0.9) } else { back });
    blob(&mut b, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.2, 0.19, 0.38), 8, 6, None, &body);
    let head = move |u: Vec3| lin(if u.y < -0.3 && u.z > 0.0 { belly } else { back });
    blob(&mut b, Vec3::new(0.0, 0.13, 0.36), Vec3::splat(0.15), 8, 5, None, &head);
    let (beak, eye) = (lin(pal::BIRD_BEAK), lin(pal::BIRD_EYE));
    // Beak: a short pyramid.
    let base = [Vec3::new(-0.04, 0.13, 0.48), Vec3::new(0.04, 0.13, 0.48), Vec3::new(0.0, 0.08, 0.48), Vec3::new(0.0, 0.16, 0.47)];
    let tip = Vec3::new(0.0, 0.11, 0.66);
    tri(&mut b.0, &mut b.1, &mut b.2, base[0], base[3], tip, beak, beak, beak);
    tri(&mut b.0, &mut b.1, &mut b.2, base[3], base[1], tip, beak, beak, beak);
    tri(&mut b.0, &mut b.1, &mut b.2, base[1], base[2], tip, beak, beak, beak);
    tri(&mut b.0, &mut b.1, &mut b.2, base[2], base[0], tip, beak, beak, beak);
    for s in [-1.0f32, 1.0] {
        blob(&mut b, Vec3::new(s * 0.11, 0.18, 0.43), Vec3::splat(0.028), 4, 3, None, &|_| eye);
        // Legs.
        stalk(&mut b, Vec3::new(s * 0.06, -0.12, 0.02), Vec3::new(s * 0.07, -0.3, 0.05), 0.015, 0.01, eye, eye);
    }
    // Tail fan.
    let tc = lin(shade(back, 0.8));
    let root = Vec3::new(0.0, 0.03, -0.3);
    tri(&mut b.0, &mut b.1, &mut b.2, root, Vec3::new(-0.13, 0.08, -0.72), Vec3::new(0.0, 0.07, -0.78), tc, tc, tc);
    tri(&mut b.0, &mut b.1, &mut b.2, root, Vec3::new(0.0, 0.07, -0.78), Vec3::new(0.13, 0.08, -0.72), tc, tc, tc);
    tri(&mut b.0, &mut b.1, &mut b.2, root, Vec3::new(0.0, 0.07, -0.78), Vec3::new(-0.13, 0.08, -0.72), tc, tc, tc);
    tri(&mut b.0, &mut b.1, &mut b.2, root, Vec3::new(0.13, 0.08, -0.72), Vec3::new(0.0, 0.07, -0.78), tc, tc, tc);
    finish(b)
}

/// One bird wing on side `s`, root at the shoulder: swept back, darker flight feathers at the tip.
fn bird_wing_mesh(s: f32, kind: usize) -> Mesh {
    let mut b = buf();
    let back = if kind == 0 { pal::BIRD } else { pal::BIRD_GREEN };
    let (main, tipc, under) = (lin(back), lin(shade(back, 0.65)), lin(shade(back, 1.15)));
    let x = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
    let root_f = x(Vec3::new(0.0, 0.0, 0.14));
    let root_b = x(Vec3::new(0.0, 0.0, -0.16));
    let elbow = x(Vec3::new(0.45, 0.02, 0.06));
    let tip = x(Vec3::new(0.95, 0.0, -0.22));
    let trail = x(Vec3::new(0.55, 0.0, -0.3));
    let quads = [(root_f, elbow, trail, root_b, main, main), (elbow, tip, trail, trail, tipc, tipc)];
    for (a, bb, c, d, ca, cb) in quads {
        if s > 0.0 {
            tri(&mut b.0, &mut b.1, &mut b.2, a, c, bb, ca, cb, cb);
            tri(&mut b.0, &mut b.1, &mut b.2, a, d, c, ca, ca, cb);
            tri(&mut b.0, &mut b.1, &mut b.2, a, bb, c, under, under, under);
            tri(&mut b.0, &mut b.1, &mut b.2, a, c, d, under, under, under);
        } else {
            tri(&mut b.0, &mut b.1, &mut b.2, a, bb, c, ca, cb, cb);
            tri(&mut b.0, &mut b.1, &mut b.2, a, c, d, ca, cb, ca);
            tri(&mut b.0, &mut b.1, &mut b.2, a, c, bb, under, under, under);
            tri(&mut b.0, &mut b.1, &mut b.2, a, d, c, under, under, under);
        }
    }
    finish(b)
}

fn spawn_birds(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, double_sided: true, cull_mode: None, perceptual_roughness: 0.85, ..default() });
    let kinds: Vec<(Handle<Mesh>, Handle<Mesh>, Handle<Mesh>)> = (0..2).map(|k| (meshes.add(bird_body_mesh(k)), meshes.add(bird_wing_mesh(-1.0, k)), meshes.add(bird_wing_mesh(1.0, k)))).collect();
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0xB1BD);
    for k in 0..BIRD_COUNT {
        let centre = Vec3::new(rng.random_range(-half * 0.6..half * 0.6), rng.random_range(7.0..10.0), rng.random_range(-half * 0.6..half * 0.6));
        let (body, wl, wr) = kinds[k % 2].clone();
        commands
            .spawn((
                Transform::from_translation(centre).with_scale(Vec3::ZERO),
                Visibility::default(),
                Bird { centre, radius: rng.random_range(2.0..5.0), phase: rng.random_range(0.0..6.28), speed: rng.random_range(0.12..0.22), pos: centre, target: centre, flight: Flight::Soar, left: rng.random_range(4.0..25.0), ground: false, seed: 0xB1 + k as u32 * 23, picks: 0, heading: Vec3::Z },
                Flap { angle: 0.0, spread: 1.0, fold: 0.0 },
            ))
            .with_children(|p| {
                p.spawn((Mesh3d(body), MeshMaterial3d(mat.clone()), Transform::default(), bevy::light::NotShadowCaster));
                p.spawn((Mesh3d(wl), MeshMaterial3d(mat.clone()), Transform::default(), bevy::light::NotShadowCaster, Wing { side: -1.0, pivot: Vec3::new(-0.12, 0.1, 0.08) }));
                p.spawn((Mesh3d(wr), MeshMaterial3d(mat.clone()), Transform::default(), bevy::light::NotShadowCaster, Wing { side: 1.0, pivot: Vec3::new(0.12, 0.1, 0.08) }));
            });
    }
}

/// A place a bird can land: a spot (the top of a crown, a fruit, your plant's tip) and how far
/// round it birds may spread (a crown holds several, each on its own part of it).
#[derive(Clone, Copy)]
struct Perch {
    top: Vec3,
    /// Crown radius birds spread over (0: a single point, birds sit beside it).
    spread: f32,
    /// Crown half-depth: how far the crown's surface falls away from the top toward its edge.
    fall: f32,
}

/// Where birds land: the crowns of the taller neighbours, the top of your plant once it is tall
/// enough to hold one, your ripe fruit when animals carry its seeds (listed several times, so
/// fruit is a likely pick).
fn perches(w: &crate::sim::world::World) -> Vec<Perch> {
    let mut out = Vec::new();
    for r in w.rivals.iter().filter(|r| r.alive && r.height > 1.5) {
        let y = super::scene::floor_at(w, r.x, r.z) + r.height * 0.97;
        out.push(Perch { top: Vec3::new(r.x, y, r.z), spread: r.crown_r * 0.45, fall: r.crown_depth() * 0.5 });
    }
    let p = &w.player;
    if p.alive {
        if p.kind().travel == crate::sim::species::SeedTravel::Animals {
            for f in p.flowers.iter().filter(|f| f.stage == crate::sim::bloom::Stage::Ripe) {
                if let Some(ph) = p.phytomers.get(f.node) {
                    for _ in 0..4 {
                        out.push(Perch { top: ph.top() + Vec3::Y * 0.03, spread: 0.0, fall: 0.0 });
                    }
                }
            }
        }
        if p.height() > 1.2 {
            let top = p.living().map(|(_, ph)| ph.top()).fold(p.origin, |a, b| if b.y > a.y { b } else { a });
            out.push(Perch { top: top + Vec3::Y * 0.02, spread: 0.0, fall: 0.0 });
        }
    }
    out
}

/// The spot on a perch for one try (`u`, `v` in 0..1): on a crown, somewhere on its upper
/// surface; by a fruit or a tip, just beside it (a bird does not sit inside the fruit).
fn perch_spot(pc: &Perch, u: f32, v: f32) -> Vec3 {
    let a = u * std::f32::consts::TAU;
    if pc.spread > 0.0 {
        let f = v.sqrt() * 0.95;
        let d = f * pc.spread;
        // The crown's top surface drops away toward its edge (an ellipsoid's).
        let drop = pc.fall * (1.0 - (1.0 - (f * 0.45).powi(2)).sqrt());
        pc.top + Vec3::new(a.cos() * d, -drop, a.sin() * d)
    } else {
        pc.top + Vec3::new(a.cos(), 0.0, a.sin()) * (BIRD_ROOM * 0.6)
    }
}

/// Whether a bird can stand on the ground here: not on a rock, a log or a trunk, nor in a clump
/// of ground plants.
fn ground_free(w: &crate::sim::world::World, soft: &super::room::SoftRoom, p: Vec3) -> bool {
    // While snails are crawling in, the ground round your stem is theirs.
    let snails = w.hazards.current.as_ref().is_some_and(|h| h.kind == crate::sim::events::HazardKind::Grazers);
    let o = w.player.origin;
    if snails && (p.x - o.x).hypot(p.z - o.z) < SNAIL_START + 0.3 {
        return false;
    }
    w.clear_of_ground(p.x, p.z, BIRD_ROOM) && w.clear_of_plants(p.x, p.z, BIRD_ROOM, None) && soft.0.iter().all(|&(x, z, r, _, _)| (x - p.x).hypot(z - p.z) >= r + BIRD_ROOM * 0.5)
}

fn ground_spot(w: &crate::sim::world::World, seed: u32, k: u32) -> Vec3 {
    let half = GRID as f32 * CELL * 0.5;
    let o = w.player.origin;
    let x = (o.x + (hash01(seed, k) - 0.5) * half).clamp(-half * 0.9, half * 0.9);
    let z = (o.z + (hash01(seed, k + 1) - 0.5) * half).clamp(-half * 0.9, half * 0.9);
    Vec3::new(x, super::scene::floor_at(w, x, z), z)
}

#[allow(clippy::too_many_arguments)]
fn fly_birds(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, cut: Res<super::below::GroundCut>, show: Option<Res<CritterShowcase>>, soft: Res<super::room::SoftRoom>, mut spots_now: ResMut<Spots>, mut q: Query<(&mut Transform, &mut Bird, &mut Flap)>) {
    let w = &sim.0;
    spots_now.birds.clear();
    if show.is_some() {
        for (k, (mut tf, _, mut flap)) in q.iter_mut().enumerate() {
            let poses = [(0.05, 0.0, 0.42, -0.35, 0.55, 2.6), (0.42, 0.35, 0.0, 0.7, 1.0, 1.2)];
            if let Some(&(x, y, z, a, s, yaw)) = poses.get(k) {
                flap.fold = if y == 0.0 { 1.0 } else { 0.0 };
                tf.translation = showcase_at(w, x, y, z) + if y == 0.0 { Vec3::Y * (0.3 * BIRD_SIZE) } else { Vec3::ZERO };
                tf.rotation = Quat::from_rotation_y(yaw);
                tf.scale = Vec3::splat(BIRD_SIZE);
                flap.angle = a;
                flap.spread = s;
            } else {
                tf.scale = Vec3::ZERO;
            }
        }
        return;
    }
    let out = super::ambience::birds_out(clock.hour(), w.climate.rain);
    let t = time.elapsed_secs();
    let dt = time.delta_secs().min(0.1);
    let spots = if out { perches(w) } else { Vec::new() };
    // Where the other birds sit or are heading: none lands within a bird's room of another.
    let mut busy: Vec<(u32, Vec3)> = q.iter().filter(|(_, b, _)| matches!(b.flight, Flight::ToPerch | Flight::Perched)).map(|(_, b, _)| (b.seed, b.target)).collect();
    let free = |busy: &[(u32, Vec3)], seed: u32, p: Vec3, spots_now: &Spots| busy.iter().all(|(o, t)| *o == seed || t.distance(p) >= 2.0 * BIRD_ROOM) && spots_now.clear_of_others(p, BIRD_ROOM, Kind::Bird);
    for (mut tf, mut b, mut flap) in &mut q {
        if !out {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            b.flight = Flight::Soar;
            continue;
        }
        b.left -= dt;
        let a = t * b.speed + b.phase;
        let circle = b.centre + Vec3::new(a.cos() * b.radius, (a * 2.3).sin() * 0.4, a.sin() * b.radius);
        match b.flight {
            Flight::Soar => {
                b.pos = circle;
                b.heading = Vec3::new(-a.sin(), 0.0, a.cos());
                // Glide, with a burst of flaps now and then.
                let flapping = (t * 0.5 + b.phase).sin() > 0.6;
                flap.angle = if flapping { (t * 13.0 + b.phase).sin() * 0.9 } else { 0.12 };
                flap.spread = 1.0;
                flap.fold = 0.0;
                if b.left <= 0.0 {
                    b.picks += 1;
                    let r = hash01(b.seed, b.picks);
                    // A few tries for a free spot; with none, it keeps soaring a while.
                    let seed = b.seed;
                    let mut pick: Option<(Vec3, bool)> = None;
                    for k in 0..8u32 {
                        let (spot, ground) = if r < 0.45 && !spots.is_empty() {
                            let pc = &spots[(hash01(seed, b.picks * 11 + k + 3) * 997.0) as usize % spots.len()];
                            (perch_spot(pc, hash01(seed, b.picks * 13 + k), hash01(seed, b.picks * 17 + k)), false)
                        } else if r < 0.7 {
                            (ground_spot(w, seed, b.picks * 5 + k * 2), true)
                        } else {
                            break;
                        };
                        if free(&busy, seed, spot, &spots_now) && (!ground || ground_free(w, &soft, spot)) {
                            pick = Some((spot, ground));
                            break;
                        }
                    }
                    match pick {
                        Some((spot, ground)) => {
                            b.target = spot;
                            b.ground = ground;
                            b.flight = Flight::ToPerch;
                            busy.retain(|(o, _)| *o != seed);
                            busy.push((seed, spot));
                        }
                        None => b.left = 6.0 + 12.0 * hash01(b.seed, b.picks + 9),
                    }
                }
            }
            Flight::ToPerch | Flight::Home => {
                let goal = if b.flight == Flight::Home { circle } else { b.target };
                let to = goal - b.pos;
                let dist = to.length();
                let step = to.normalize_or_zero() * (3.0 * dt).min(dist);
                b.pos += step;
                if to.length_squared() > 1e-6 {
                    b.heading = Vec3::new(to.x, 0.0, to.z).normalize_or(b.heading);
                }
                flap.angle = (t * 18.0 + b.phase).sin() * 1.0;
                flap.spread = 1.0;
                flap.fold = 0.0;
                if dist < 0.05 {
                    if b.flight == Flight::Home {
                        b.flight = Flight::Soar;
                        b.left = 8.0 + 14.0 * hash01(b.seed, b.picks + 11);
                    } else {
                        b.flight = Flight::Perched;
                        b.left = 5.0 + 8.0 * hash01(b.seed, b.picks + 13);
                        flap.fold = 1.0;
                    }
                }
            }
            Flight::Perched => {
                b.pos = b.target;
                // Wings folded back along the body; looks about; pecks (on the ground or at fruit), hops.
                flap.angle = -0.35;
                flap.spread = 0.55;
                flap.fold = 1.0;
                let look = (t * 0.9 + b.phase).sin();
                if (t * 2.0 + b.phase).sin() > 0.97 {
                    b.heading = Quat::from_rotation_y(look * 0.8) * b.heading;
                }
                if b.ground && (t * 0.6 + b.phase).sin() > 0.95 {
                    // A hop, only onto free ground (never into another bird, a rock or a trunk).
                    let hop = Quat::from_rotation_y(look) * Vec3::Z * 0.004;
                    let mut next = Vec3::new(b.target.x + hop.x, b.target.y, b.target.z + hop.z);
                    next.y = super::scene::floor_at(w, next.x, next.z);
                    if free(&busy, b.seed, next, &spots_now) && ground_free(w, &soft, next) {
                        b.target = next;
                        let seed = b.seed;
                        busy.retain(|(o, _)| *o != seed);
                        busy.push((seed, next));
                    }
                }
                if b.left <= 0.0 {
                    b.flight = Flight::Home;
                    let seed = b.seed;
                    busy.retain(|(o, _)| *o != seed);
                }
            }
        }
        let peck = if b.flight == Flight::Perched && (t * 3.1 + b.phase).sin() > 0.75 { 0.45 } else { 0.0 };
        let bank = if b.flight == Flight::Soar { -0.25 } else { 0.0 };
        tf.translation = b.pos + if b.flight == Flight::Perched { Vec3::Y * (0.3 * BIRD_SIZE) } else { Vec3::ZERO };
        tf.rotation = Quat::from_rotation_y(b.heading.x.atan2(b.heading.z)) * Quat::from_rotation_x(peck) * Quat::from_rotation_z(bank);
        tf.scale = if b.ground && b.flight == Flight::Perched && cut.removes(b.pos) { Vec3::ZERO } else { Vec3::splat(BIRD_SIZE) };
        if matches!(b.flight, Flight::ToPerch | Flight::Perched) {
            spots_now.birds.push((b.target, BIRD_ROOM));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snails_crawl_in_then_climb() {
        assert!((snail_distance(0.0) - SNAIL_START).abs() < 1e-5);
        assert!(snail_distance(0.15) < SNAIL_START && snail_distance(0.15) > 0.1);
        assert!((snail_distance(SNAIL_ARRIVE) - 0.1).abs() < 1e-5);
        assert!((snail_distance(1.0) - 0.1).abs() < 1e-5);
        assert_eq!(snail_progress(10, 0.0, 10, 8), 0.0);
        assert!((snail_progress(14, 0.0, 10, 8) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn defence_and_ants_mean_fewer_snails() {
        let full = snails_shown(2.0, 1.0);
        assert!(snails_shown(2.0, 0.25) < full);
        assert!(snails_shown(2.0, 0.2 * 0.25) >= 1, "a visit always shows at least one");
        assert!(full <= SNAIL_COUNT);
    }

    #[test]
    fn critter_meshes_build() {
        for (k, m) in [snail_mesh(), ant_mesh(), butterfly_body_mesh(), butterfly_wing_mesh(1.0, pal::BUTTERFLY[0]), bird_body_mesh(0), bird_wing_mesh(-1.0, 1)].iter().enumerate() {
            assert!(m.count_vertices() >= 24, "mesh {k} has only {} corners", m.count_vertices());
        }
    }
}
