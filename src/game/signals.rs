//! Signs drawn in the world so the game can be read by sight instead of the log:
//! - your root toxins: a violet ring over the roots that make them, violet wisps rising from the
//!   neighbours they weaken, and a violet cross where one has died of them;
//! - young neighbours: a small green marker over every new shoot (brighter while it is new);
//! - the fungal network: its threads in the soil, the bundle that ties your roots to it (beads
//!   run along it while you trade) and the rival suitor's threads reaching for it too;
//! - Below: where the roots can reach, the spot they are steered to and the way there, rock in
//!   the way, a preview under the mouse, and the water and nitrogen in the soil they have felt;
//! - Inner view: your leaves fade so the branches and the shoots with aphids show.
//! Drawing only: nothing here changes the game.

use super::camera::CameraRig;
use super::interact::{Hover, HoverTarget};
use super::palette as pal;
use super::{Layer, MapMode, Phase, Sim};
use crate::sim::rival::Rival;
use crate::sim::world::{World, CELL};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct SignalsPlugin;

impl Plugin for SignalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InnerView>()
            .init_resource::<ToxinDeaths>()
            .add_systems(Update, (toxin_signs, shoot_marks, fungus_threads, haustoria_threads, root_steering, inner_marks))
            .add_systems(PostUpdate, inner_leaves);
    }
}

/// Inner view: the leaves fade so the branches inside show (a button on the plant panel, the
/// I key, or while Ctrl is held for pruning).
#[derive(Resource, Default)]
pub struct InnerView(pub bool);

/// Whether the inner view shows now (switched on, or Ctrl held).
pub fn inner_active(inner: &InnerView, keys: &ButtonInput<KeyCode>) -> bool {
    inner.0 || keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight)
}

const FLAT: Quat = Quat::from_xyzw(0.70710677, 0.0, 0.0, 0.70710677);

fn ground_at(w: &World, x: f32, z: f32) -> Vec3 {
    Vec3::new(x, super::scene::floor_at(w, x, z), z)
}

/// A circle on the ground drawn in dashes.
fn dashed_circle(g: &mut Gizmos, w: &World, cx: f32, cz: f32, r: f32, lift: f32, dashes: usize, col: Color) {
    for k in 0..dashes {
        let a0 = k as f32 / dashes as f32 * TAU;
        let a1 = (k as f32 + 0.55) / dashes as f32 * TAU;
        let p = |a: f32| {
            let (x, z) = (cx + a.cos() * r, cz + a.sin() * r);
            ground_at(w, x, z) + Vec3::Y * lift
        };
        g.line(p(a0), p((a0 + a1) * 0.5), col);
        g.line(p((a0 + a1) * 0.5), p(a1), col);
    }
}

// ---------------------------------------------------------------------------------------------
// Toxins

/// Whether your root toxins weaken this neighbour today (the rule of `World::allelopathy_step`:
/// toxins on, growing, sugar to pay for them, within reach, and not well taller than you).
pub fn toxin_harms(w: &World, r: &Rival) -> bool {
    let p = &w.player;
    if !r.alive || !p.alive || p.toxin < 0.01 || p.rest != crate::sim::biome::Rest::None || p.root_sugar <= 0.0 {
        return false;
    }
    let range = p.root_radius() + r.root_reach().0 * 0.5;
    p.root_distance(r.x, r.z) <= range && r.height < p.height() + 1.0
}

/// Where neighbours died while your toxins weakened them: (place, day).
#[derive(Resource, Default)]
struct ToxinDeaths {
    harmed: HashMap<u32, Vec3>,
    dead: Vec<(Vec3, u32)>,
    day: Option<u32>,
}

/// A cross stays this many days where a poisoned neighbour died.
const DEATH_MARK_DAYS: u32 = 40;

fn toxin_signs(time: Res<Time<Real>>, sim: Res<Sim>, phase: Res<Phase>, mut deaths: ResMut<ToxinDeaths>, mut g: Gizmos) {
    if *phase != Phase::Playing {
        return;
    }
    let w = &sim.0;
    let p = &w.player;
    let t = time.elapsed_secs();
    let day = w.climate.day;
    // Track who is harmed; one that dies while harmed leaves a mark.
    if deaths.day != Some(day) {
        deaths.day = Some(day);
        let now: HashMap<u32, Vec3> = w.rivals.iter().filter(|r| toxin_harms(w, r)).map(|r| (r.id, ground_at(w, r.x, r.z))).collect();
        let gone: Vec<Vec3> = deaths.harmed.iter().filter(|(id, _)| !w.rivals.iter().any(|r| r.id == **id && r.alive)).map(|(_, at)| *at).collect();
        for at in gone {
            deaths.dead.push((at, day));
        }
        deaths.harmed = now;
        deaths.dead.retain(|(_, d)| day >= *d && day - *d < DEATH_MARK_DAYS);
    }
    // The ring over the roots that make the toxins: solid and dashed, pulsing with the strength.
    if p.alive && p.toxin > 0.01 {
        let pulse = 0.65 + 0.35 * (t * 3.0).sin();
        let a = (0.35 + 0.6 * p.toxin) * pulse;
        let (tx, tz) = p.root_tip();
        let (cx, cz) = ((p.origin.x + tx) * 0.5, (p.origin.z + tz) * 0.5);
        let r = p.root_radius() + (tx - p.origin.x).hypot(tz - p.origin.z) * 0.5;
        let c = ground_at(w, cx, cz) + Vec3::Y * 0.02;
        g.circle(Isometry3d::new(c, FLAT), r, pal::TOXIN.with_alpha(a)).resolution(64);
        g.circle(Isometry3d::new(c, FLAT), r * 0.97, pal::TOXIN.with_alpha(a * 0.6)).resolution(64);
        dashed_circle(&mut g, w, cx, cz, r * 1.06, 0.02, 28, pal::TOXIN.with_alpha(a * 0.8));
    }
    // Wisps rising from each neighbour being weakened, and a violet ring at its foot.
    for (id, at) in &deaths.harmed {
        let ph = (*id as f32 * 0.37).fract() * TAU;
        g.circle(Isometry3d::new(*at + Vec3::Y * 0.02, FLAT), 0.22, pal::TOXIN.with_alpha(0.8)).resolution(20);
        for k in 0..3 {
            let f = ((t * 0.5 + ph + k as f32 / 3.0) % 1.0 + 1.0) % 1.0;
            let off = Vec3::new((t * 1.7 + ph + k as f32 * 2.0).sin() * 0.08, 0.05 + f * 0.6, (t * 1.3 + k as f32).cos() * 0.08);
            g.sphere(Isometry3d::from_translation(*at + off), 0.025 + 0.03 * f, pal::TOXIN.with_alpha(0.9 * (1.0 - f)));
        }
    }
    // A violet cross where a weakened neighbour has died.
    for (at, d) in &deaths.dead {
        let fade = 1.0 - (day - d) as f32 / DEATH_MARK_DAYS as f32;
        let c = pal::TOXIN.with_alpha(0.9 * fade);
        let s = 0.22;
        let y = Vec3::Y * 0.03;
        g.line(*at + y + Vec3::new(-s, 0.0, -s), *at + y + Vec3::new(s, 0.0, s), c);
        g.line(*at + y + Vec3::new(-s, 0.0, s), *at + y + Vec3::new(s, 0.0, -s), c);
        g.circle(Isometry3d::new(*at + y, FLAT), s * 1.3, c).resolution(20);
    }
}

// ---------------------------------------------------------------------------------------------
// New shoots

/// New shoots are marked while younger than this (days, the seedling look's six months).
const SHOOT_DAYS: f32 = 180.0;
/// A shoot this young is "just sprouted": its marker pulses.
const NEW_SHOOT_DAYS: f32 = 21.0;
/// At most this many shoots are marked (the nearest to your plant).
const MAX_SHOOT_MARKS: usize = 24;
/// Shoots further than this from your plant (m) are not marked.
const SHOOT_MARK_RANGE: f32 = 10.0;

fn shoot_marks(time: Res<Time<Real>>, sim: Res<Sim>, phase: Res<Phase>, layer: Res<Layer>, rig: Query<&CameraRig>, mut g: Gizmos) {
    if *phase != Phase::Playing || *layer != Layer::Above {
        return;
    }
    let w = &sim.0;
    let o = w.player.origin;
    let t = time.elapsed_secs();
    // Markers grow with the zoom so they can be found from far away.
    let k = rig.single().map(|r| (r.view_height / 6.0).clamp(0.6, 3.0)).unwrap_or(1.0);
    let mut young: Vec<(f32, &Rival)> = w.rivals.iter().filter(|r| r.alive && r.age < SHOOT_DAYS).map(|r| ((r.x - o.x).hypot(r.z - o.z), r)).filter(|(d, _)| *d < SHOOT_MARK_RANGE).collect();
    young.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, r) in young.into_iter().take(MAX_SHOOT_MARKS) {
        let at = ground_at(w, r.x, r.z);
        let fresh = r.age < NEW_SHOOT_DAYS;
        let a = if fresh { 0.75 + 0.25 * (t * 4.0 + r.id as f32).sin() } else { 0.85 - 0.45 * (r.age / SHOOT_DAYS) };
        let c = pal::SHOOT_MARK.with_alpha(a);
        let top = at + Vec3::Y * (r.height.max(0.05) + 0.12 * k);
        // A thin pin from the shoot up, topped by two small leaves, and a ring at its foot.
        g.line(at + Vec3::Y * r.height.max(0.02), top, c);
        g.line(top, top + Vec3::new(-0.05, 0.04, 0.0) * k, c);
        g.line(top, top + Vec3::new(0.05, 0.04, 0.0) * k, c);
        g.circle(Isometry3d::new(at + Vec3::Y * 0.015, FLAT), 0.06 * k, c.with_alpha(a * 0.6)).resolution(12);
        if fresh {
            g.circle(Isometry3d::new(at + Vec3::Y * 0.015, FLAT), 0.09 * k * (1.3 + 0.3 * (t * 4.0).sin()), c.with_alpha(a * 0.5)).resolution(16);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Root parasitism (haustoria threads)

fn haustoria_threads(time: Res<Time<Real>>, sim: Res<Sim>, phase: Res<Phase>, layer: Res<Layer>, mut g: Gizmos) {
    if *phase != Phase::Playing {
        return;
    }
    let w = &sim.0;
    if !w.player.alive {
        return;
    }
    let t = time.elapsed_secs();
    let below = *layer == Layer::Below;
    let depth = if below { 0.08 } else { 0.0 };
    let alpha = if below { 0.88 } else { 0.48 };
    let p2 = Vec2::new(w.player.origin.x, w.player.origin.z);

    // 1. Player haustoria tapping a host neighbour (warm amber-crimson, beads flowing toward you).
    if let Some(hid) = w.lifestyles.tapped_host {
        if let Some(r) = w.rivals.iter().find(|r| r.id == hid && r.alive) {
            let h2 = Vec2::new(r.x, r.z);
            let col = if w.lifestyles.host_burned { pal::ROCK_BLOCK } else { pal::HAUSTORIA_TAP };
            let pts = thread_points(w, h2, p2, hid.wrapping_mul(37), depth, 0.16);
            g.linestrip(pts.iter().copied(), col.with_alpha(alpha));
            if !w.lifestyles.host_burned {
                beads(&mut g, &pts, t, 0.55, 1.0, 4, 0.022, col);
            }
        }
    }

    // 2. Rival root leeches siphoning from your roots (pulsing blood-crimson, beads flowing away from you).
    for &(lid, _drain) in &w.lifestyles.leeches {
        if let Some(r) = w.rivals.iter().find(|r| r.id == lid && r.alive) {
            let l2 = Vec2::new(r.x, r.z);
            let pulse = 0.72 + 0.28 * (t * 3.6 + lid as f32).sin();
            let col = pal::HAUSTORIA_LEECH.with_alpha(alpha * pulse);
            let pts = thread_points(w, p2, l2, lid.wrapping_mul(53), depth, 0.18);
            g.linestrip(pts.iter().copied(), col);
            beads(&mut g, &pts, t, 0.60, 1.0, 4, 0.024, pal::HAUSTORIA_LEECH);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The fungal network

/// A wandering thread from a to b (on the ground, or `depth` below it), as points.
fn thread_points(w: &World, a: Vec2, b: Vec2, seed: u32, depth: f32, wander: f32) -> Vec<Vec3> {
    let n = ((a.distance(b) / 0.15) as usize).clamp(4, 40);
    let side = (b - a).perp().normalize_or_zero();
    (0..=n)
        .map(|k| {
            let f = k as f32 / n as f32;
            let s = pal::hash01(seed, k as u32) - 0.5;
            let bend = (f * std::f32::consts::PI).sin() * ((f * 7.0 + seed as f32 * 0.3).sin() * 0.6 + s * 0.8) * wander;
            let q = a.lerp(b, f) + side * bend;
            ground_at(w, q.x, q.y) + Vec3::Y * (0.012 - depth)
        })
        .collect()
}

/// Beads running along a thread (0..1 along it), `dir` 1.0 from start to end, -1.0 back.
fn beads(g: &mut Gizmos, pts: &[Vec3], t: f32, speed: f32, dir: f32, count: usize, r: f32, col: Color) {
    if pts.len() < 2 {
        return;
    }
    for k in 0..count {
        let mut f = (t * speed + k as f32 / count as f32).fract();
        if dir < 0.0 {
            f = 1.0 - f;
        }
        let x = f * (pts.len() - 1) as f32;
        let i = (x as usize).min(pts.len() - 2);
        let p = pts[i].lerp(pts[i + 1], x - i as f32);
        g.sphere(Isometry3d::from_translation(p), r, col);
    }
}

fn fungus_threads(time: Res<Time<Real>>, sim: Res<Sim>, phase: Res<Phase>, layer: Res<Layer>, mut g: Gizmos) {
    if *phase != Phase::Playing {
        return;
    }
    let w = &sim.0;
    let f = &w.fungus;
    if !f.met() {
        return;
    }
    let t = time.elapsed_secs();
    let below = *layer == Layer::Below;
    // Underground in Below (seen in the cut), on the ground Above.
    let depth = if below { 0.06 } else { 0.0 };
    let centre = Vec2::new(f.x, f.z);
    let seed = (f.x.to_bits() ^ f.z.to_bits().rotate_left(7)) & 0xFFFF;
    // The network: threads wandering out from its centre, branching once.
    let web = pal::FUNGUS.with_alpha(if below { 0.55 } else { 0.32 });
    for k in 0..22u32 {
        let ang = k as f32 / 22.0 * TAU + pal::hash01(seed, k) * 0.4;
        let len = f.radius * (0.55 + 0.45 * pal::hash01(seed, k + 50));
        let end = centre + Vec2::new(ang.cos(), ang.sin()) * len;
        let pts = thread_points(w, centre, end, seed + k, depth, 0.25);
        g.linestrip(pts.iter().copied(), web);
        let mid = (centre + end) * 0.5;
        let bang = ang + if k % 2 == 0 { 0.6 } else { -0.6 };
        let bend = mid + Vec2::new(bang.cos(), bang.sin()) * len * 0.35;
        g.linestrip(thread_points(w, mid, bend, seed + k + 100, depth, 0.12), web.with_alpha(web.alpha() * 0.7));
    }
    g.circle(Isometry3d::new(ground_at(w, f.x, f.z) + Vec3::Y * (0.015 - depth), FLAT), f.radius, web.with_alpha(web.alpha() * 0.5)).resolution(64);
    // Your bundle: from the far end of your roots to the nearest edge of the network (or to its
    // centre when the roots are inside it). Brighter while you trade, with beads: gold sugar
    // going out, green nitrogen coming back.
    let p = &w.player;
    if p.alive {
        let (rx, rz) = p.root_tip();
        let from = Vec2::new(rx, rz);
        let to = if f.covers(rx, rz) { centre } else { centre + (from - centre).normalize_or_zero() * f.radius };
        let trading = p.trade > 0.05 && (f.today.paid > 0.0 || f.today.got > 0.0);
        let pulse = 0.75 + 0.25 * (t * 3.0).sin();
        let col = pal::FUNGUS.with_alpha(if trading { 0.95 * pulse } else { 0.6 });
        for s in 0..3u32 {
            let pts = thread_points(w, from, to, seed + 300 + s, depth, 0.10 + 0.05 * s as f32);
            g.linestrip(pts.iter().copied(), col);
            if trading && s == 0 {
                beads(&mut g, &pts, t, 0.35, 1.0, 4, 0.03, pal::UI_WARN);
                beads(&mut g, &pts, t + 0.12, 0.35, -1.0, 4, 0.03, pal::CUE_NITROGEN);
            }
        }
    }
    // The rival suitor: rose threads from its foot to the network, with beads while it pays.
    if let Some(r) = f.suitor.and_then(|id| w.rivals.iter().find(|r| r.id == id && r.alive)) {
        let from = Vec2::new(r.x, r.z);
        let to = if f.covers(r.x, r.z) { centre } else { centre + (from - centre).normalize_or_zero() * f.radius };
        let paying = f.today.suitor_paid > 0.0;
        let outbids = f.today.suitor_got > f.today.got;
        let pulse = 0.7 + 0.3 * (t * 3.4 + 1.0).sin();
        let col = pal::SUITOR_THREAD.with_alpha(if outbids { 0.95 * pulse } else if paying { 0.75 } else { 0.5 });
        for s in 0..2u32 {
            let pts = thread_points(w, from, to, seed + 500 + s, depth, 0.12);
            g.linestrip(pts.iter().copied(), col);
            if paying && s == 0 {
                beads(&mut g, &pts, t, 0.3, 1.0, 3, 0.028, pal::SUITOR_THREAD);
            }
        }
        g.circle(Isometry3d::new(ground_at(w, r.x, r.z) + Vec3::Y * 0.02, FLAT), 0.25, col).resolution(20);
    }
}

// ---------------------------------------------------------------------------------------------
// Steering the roots (Below)

/// Below: at most this many damp and this many rich patches are marked.
const CUE_COUNT: usize = 8;

/// Steps along a straight line in the soil (m) while looking for rock.
const PATH_STEP: f32 = 0.1;

/// The first rock on the way from the stem toward (tx, tz), if any (its place).
pub fn rock_on_way(w: &World, tx: f32, tz: f32) -> Option<Vec2> {
    let o = w.player.origin;
    let (a, b) = (Vec2::new(o.x, o.z), Vec2::new(tx, tz));
    let d = a.distance(b);
    let n = (d / PATH_STEP).ceil() as usize;
    // Start a little out from the stem: the stem's own cell never blocks.
    (2..=n).map(|k| a.lerp(b, k as f32 / n.max(1) as f32)).find(|q| w.soil.cell_at(q.x, q.y).is_some_and(|(x, z)| w.soil.rock[w.soil.idx(x, z)]))
}

fn cross(g: &mut Gizmos, at: Vec3, s: f32, col: Color) {
    g.line(at + Vec3::new(-s, 0.0, -s), at + Vec3::new(s, 0.0, s), col);
    g.line(at + Vec3::new(-s, 0.0, s), at + Vec3::new(s, 0.0, -s), col);
}

/// A path from the stem toward (tx, tz): gold up to the reach and any rock, a red cross at the
/// rock, dim beyond.
fn path(g: &mut Gizmos, w: &World, tx: f32, tz: f32, alpha: f32) {
    let p = &w.player;
    let o = Vec2::new(p.origin.x, p.origin.z);
    let goal = Vec2::new(tx, tz);
    let reach = p.max_root_shift();
    let d = o.distance(goal);
    let rock = rock_on_way(w, tx, tz);
    let stop = rock.map(|r| o.distance(r)).unwrap_or(f32::MAX).min(reach);
    let n = ((d / 0.08) as usize).max(2);
    for k in 0..n {
        let (f0, f1) = (k as f32 / n as f32, (k as f32 + 0.6) / n as f32);
        let (q0, q1) = (o.lerp(goal, f0), o.lerp(goal, f1));
        let dist = o.distance(q0);
        let col = if dist < stop { pal::ROOT_TARGET.with_alpha(0.9 * alpha) } else if rock.is_some_and(|r| dist >= o.distance(r)) { pal::ROCK_BLOCK.with_alpha(0.55 * alpha) } else { pal::ROOT_TARGET.with_alpha(0.3 * alpha) };
        g.line(ground_at(w, q0.x, q0.y) + Vec3::Y * 0.03, ground_at(w, q1.x, q1.y) + Vec3::Y * 0.03, col);
    }
    if let Some(r) = rock {
        let at = ground_at(w, r.x, r.y) + Vec3::Y * 0.04;
        cross(g, at, 0.14, pal::ROCK_BLOCK.with_alpha(alpha));
        g.circle(Isometry3d::new(at, FLAT), 0.2, pal::ROCK_BLOCK.with_alpha(alpha)).resolution(20);
    } else if d > reach {
        // As far as the roots reach for now: a bar across the path.
        let at = o.lerp(goal, reach / d);
        let side = (goal - o).perp().normalize_or_zero() * 0.12;
        g.line(ground_at(w, at.x - side.x, at.y - side.y) + Vec3::Y * 0.03, ground_at(w, at.x + side.x, at.y + side.y) + Vec3::Y * 0.03, pal::ROOT_TARGET.with_alpha(alpha));
    }
}

/// A target reticle: a ring, an inner dot ring and four ticks.
fn reticle(g: &mut Gizmos, at: Vec3, r: f32, col: Color) {
    g.circle(Isometry3d::new(at, FLAT), r, col).resolution(32);
    g.circle(Isometry3d::new(at, FLAT), r * 0.3, col).resolution(16);
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        g.line(at + d * r * 0.6, at + d * r * 1.35, col);
    }
}

#[allow(clippy::too_many_arguments)]
fn root_steering(time: Res<Time<Real>>, sim: Res<Sim>, phase: Res<Phase>, layer: Res<Layer>, mode: Res<MapMode>, hover: Res<Hover>, mut g: Gizmos) {
    if *phase != Phase::Playing {
        return;
    }
    let w = &sim.0;
    let p = &w.player;
    if !p.alive {
        return;
    }
    let t = time.elapsed_secs();
    let below = *layer == Layer::Below;
    // The spot the roots are steered to, Above and Below.
    if let Some([tx, tz]) = p.root_target {
        let at = ground_at(w, tx, tz) + Vec3::Y * 0.03;
        let pulse = 0.75 + 0.25 * (t * 2.5).sin();
        reticle(&mut g, at, 0.16 + 0.02 * (t * 2.5).sin(), pal::ROOT_TARGET.with_alpha(pulse));
        path(&mut g, w, tx, tz, if below { 1.0 } else { 0.5 });
        let (fx, fz) = p.root_tip();
        g.sphere(Isometry3d::from_translation(ground_at(w, fx, fz) + Vec3::Y * 0.03), 0.035, pal::ROOT_TARGET);
    }
    if !below {
        return;
    }
    let o = p.origin;
    let reach = p.max_root_shift();
    // How far the roots can reach: a dashed ring round the stem.
    dashed_circle(&mut g, w, o.x, o.z, reach, 0.025, 40, pal::ROOT_TARGET.with_alpha(0.7));
    // Rock in reach: a red cross on each rocky cell.
    let soil = &w.soil;
    let span = reach + CELL;
    let near_cells = || {
        let (x0, z0) = soil.cell_at(o.x - span, o.z - span).unwrap_or((0, 0));
        let (x1, z1) = soil.cell_at(o.x + span, o.z + span).unwrap_or((crate::sim::world::GRID - 1, crate::sim::world::GRID - 1));
        (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
    };
    let mut felt: Vec<(Vec3, f32, f32)> = Vec::new();
    for (x, z) in near_cells() {
        let i = soil.idx(x, z);
        let (cx, cz) = soil.cell_centre(x, z);
        if (cx - o.x).hypot(cz - o.z) > span {
            continue;
        }
        let at = ground_at(w, cx, cz) + Vec3::Y * 0.035;
        if soil.rock[i] {
            cross(&mut g, at, CELL * 0.32, pal::ROCK_BLOCK.with_alpha(0.75));
        } else if w.is_explored(i) {
            felt.push((at, soil.moisture(i).clamp(0.0, 1.0), (soil.nitrogen_total(i) / 16.0).clamp(0.0, 1.0)));
        }
    }
    // The dampest (blue ring) and richest (green ring with a dot) of the soil the roots have
    // felt within reach, so the roots can be steered toward them: only the few that stand out
    // from the rest, and only in the Normal view (the map views show every cell).
    if *mode == MapMode::Normal && felt.len() > 3 {
        let best = |key: fn(&(Vec3, f32, f32)) -> f32| -> Vec<(Vec3, f32)> {
            let mut v: Vec<(Vec3, f32)> = felt.iter().map(|c| (c.0, key(c))).collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            let mean = v.iter().map(|c| c.1).sum::<f32>() / v.len() as f32;
            let top = v[0].1;
            v.into_iter().take(CUE_COUNT).filter(|c| c.1 > mean + (top - mean) * 0.4 && top - mean > 0.02).collect()
        };
        for (at, m) in best(|c| c.1) {
            g.circle(Isometry3d::new(at + Vec3::new(-CELL * 0.15, 0.0, 0.0), FLAT), CELL * (0.08 + 0.1 * m), pal::CUE_WATER.with_alpha(0.9)).resolution(12);
        }
        for (at, n) in best(|c| c.2) {
            let c = at + Vec3::new(CELL * 0.15, 0.0, 0.0);
            g.circle(Isometry3d::new(c, FLAT), CELL * (0.06 + 0.08 * n), pal::CUE_NITROGEN.with_alpha(0.9)).resolution(10);
            g.circle(Isometry3d::new(c, FLAT), CELL * 0.025, pal::CUE_NITROGEN).resolution(6);
        }
    }
    // Under the mouse: where a click would steer the roots, and what is in the way.
    if let HoverTarget::SoilCell(x, z) = hover.target {
        let (cx, cz) = soil.cell_centre(x, z);
        let rock = soil.rock[soil.idx(x, z)];
        let far = (cx - o.x).hypot(cz - o.z) > reach;
        let col = if rock || rock_on_way(w, cx, cz).is_some() { pal::ROCK_BLOCK } else if far { pal::UI_WARN } else { pal::ROOT_TARGET };
        let at = ground_at(w, cx, cz) + Vec3::Y * 0.04;
        reticle(&mut g, at, 0.14, col.with_alpha(0.9));
        let h = CELL * 0.5;
        let c = |dx: f32, dz: f32| ground_at(w, cx + dx, cz + dz) + Vec3::Y * 0.04;
        g.linestrip([c(-h, -h), c(h, -h), c(h, h), c(-h, h), c(-h, -h)], col.with_alpha(0.6));
        path(&mut g, w, cx, cz, 0.55);
    }
}

// ---------------------------------------------------------------------------------------------
// Inner view

/// While the inner view shows, your leaves are drawn this see-through.
const INNER_LEAF_ALPHA: f32 = 0.16;

/// Fades your leaves while the inner view shows (and puts them back after). Runs after the paper
/// look has set the leaves' daylight colour.
fn inner_leaves(inner: Res<InnerView>, keys: Res<ButtonInput<KeyCode>>, phase: Res<Phase>, mats: Option<Res<super::plant_render::PlantMats>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(m) = mats else { return };
    let on = *phase == Phase::Playing && inner_active(&inner, &keys);
    // Leaves cut from the species' card keep their alpha cut when the view is off.
    let rest = if m.leaf_cut { AlphaMode::Mask(0.5) } else { AlphaMode::Opaque };
    let (mode, a) = if on { (AlphaMode::Blend, INNER_LEAF_ALPHA) } else { (rest, 1.0) };
    let ok = materials.get(&m.leaf).is_some_and(|l| l.alpha_mode == mode && (l.base_color.alpha() - a).abs() < 0.01);
    if !ok {
        if let Some(mut l) = materials.get_mut(&m.leaf) {
            l.alpha_mode = mode;
            l.base_color = l.base_color.with_alpha(a);
        }
    }
}

/// Inner view: each shoot with aphids is outlined in red with a pin over it, so it is found at
/// once and can be pruned.
fn inner_marks(time: Res<Time<Real>>, inner: Res<InnerView>, keys: Res<ButtonInput<KeyCode>>, sim: Res<Sim>, phase: Res<Phase>, layer: Res<Layer>, mut g: Gizmos) {
    if *phase != Phase::Playing || *layer != Layer::Above || !inner_active(&inner, &keys) {
        return;
    }
    let p = &sim.0.player;
    let pulse = 0.7 + 0.3 * (time.elapsed_secs() * 4.0).sin();
    for (_, ph) in p.living() {
        if ph.pests > 0.05 {
            let c = pal::APHID_MARK.with_alpha(pulse);
            let (a, b) = (ph.base, ph.top());
            g.line(a, b, c);
            let mid = a.lerp(b, 0.6);
            g.sphere(Isometry3d::from_translation(mid), 0.012 + 0.02 * ph.pests.min(1.0), c);
            g.line(b, b + Vec3::Y * 0.06, c);
            g.sphere(Isometry3d::from_translation(b + Vec3::Y * 0.07), 0.01, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::biome::Biome;

    #[test]
    fn toxins_only_show_on_small_neighbours_in_reach_while_on() {
        let mut w = World::new_in(5, Biome::Woodland);
        w.player.root_sugar = 5.0;
        w.player.rest = crate::sim::biome::Rest::None;
        let o = w.player.origin;
        let i = w.rivals.iter().position(|r| r.alive).expect("a neighbour");
        let (x, z, h) = (o.x + w.player.root_radius() * 0.5, o.z, w.player.height());
        {
            let r = &mut w.rivals[i];
            r.x = x;
            r.z = z;
            r.height = h * 0.5;
        }
        w.player.toxin = 0.0;
        assert!(!toxin_harms(&w, &w.rivals[i]), "off: no harm shown");
        w.player.toxin = 0.8;
        assert!(toxin_harms(&w, &w.rivals[i]));
        w.rivals[i].height = h + 5.0;
        assert!(!toxin_harms(&w, &w.rivals[i]), "a much taller neighbour shrugs it off");
    }

    #[test]
    fn rock_on_the_way_is_found() {
        let mut w = World::new_in(5, Biome::Woodland);
        for r in w.soil.rock.iter_mut() {
            *r = false;
        }
        let o = w.player.origin;
        assert!(rock_on_way(&w, o.x + 2.0, o.z).is_none());
        let (x, z) = w.soil.cell_at(o.x + 1.0, o.z).unwrap();
        let i = w.soil.idx(x, z);
        w.soil.rock[i] = true;
        let hit = rock_on_way(&w, o.x + 2.0, o.z).expect("rock in the way");
        assert!((hit.x - (o.x + 1.0)).abs() < CELL);
    }
}
