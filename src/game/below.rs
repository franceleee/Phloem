//! The Below layer: the near half of the plot is cut away along a plane behind your roots, so
//! you look at a cross-section of the soil (its layers, coloured by the map view) with your
//! root system drawn in it. Above is the plot as usual.

use super::camera::CameraRig;
use super::palette as pal;
use super::scene::{build_mesh, lin, ramp, tri};
use super::{DayTicked, MapMode, Phase, Sim};
use crate::sim::plant::Plant;
use crate::sim::soil::{LAYERS, LAYER_DEPTH};
use crate::sim::world::{World, CELL, GRID};
use bevy::prelude::*;
use rand::{Rng, SeedableRng};

/// Which layer of the world is shown.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layer {
    #[default]
    Above,
    Below,
}

/// The cut-away plane while Below is shown: a point on it and the horizontal direction toward
/// the camera. Everything on the camera's side of it is hidden.
#[derive(Resource, Clone, Copy, PartialEq, Default, Debug)]
pub struct GroundCut(pub Option<(Vec3, Vec3)>);

impl GroundCut {
    /// True if a point is on the cut-away (camera) side.
    pub fn removes(&self, p: Vec3) -> bool {
        match self.0 {
            Some((o, toward)) => (Vec3::new(p.x, 0.0, p.z) - Vec3::new(o.x, 0.0, o.z)).dot(toward) > 0.0,
            None => false,
        }
    }
}

/// Surface decoration (grass, ferns, rocks) hidden on the cut-away side.
#[derive(Component)]
pub struct Decor(pub Vec3);

#[derive(Component)]
struct SectionMesh;
#[derive(Component)]
struct RootsMesh;

#[derive(Resource)]
struct BelowState {
    section: Handle<Mesh>,
    roots: Handle<Mesh>,
    yaw_step: i32,
    mode: MapMode,
    roots_version: u64,
    since: f32,
}

pub struct BelowPlugin;

impl Plugin for BelowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GroundCut>().add_systems(Startup, spawn).add_systems(Update, update);
    }
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 1.0, double_sided: true, cull_mode: None, ..default() });
    let section = meshes.add(build_mesh(Vec::new(), Vec::new(), Vec::new()));
    let roots = meshes.add(build_mesh(Vec::new(), Vec::new(), Vec::new()));
    commands.spawn((Mesh3d(section.clone()), MeshMaterial3d(mat.clone()), Visibility::Hidden, SectionMesh, bevy::light::NotShadowCaster));
    commands.spawn((Mesh3d(roots.clone()), MeshMaterial3d(mat), Visibility::Hidden, RootsMesh));
    commands.insert_resource(BelowState { section, roots, yaw_step: i32::MIN, mode: MapMode::Normal, roots_version: u64::MAX, since: 1.0 });
}

#[allow(clippy::too_many_arguments)]
fn update(
    time: Res<Time>,
    layer: Res<Layer>,
    phase: Res<Phase>,
    sim: Res<Sim>,
    mode: Res<MapMode>,
    ticked: Res<DayTicked>,
    rig: Query<&CameraRig>,
    mut cut: ResMut<GroundCut>,
    mut state: ResMut<BelowState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vis: ParamSet<(Query<&mut Visibility, With<SectionMesh>>, Query<&mut Visibility, With<RootsMesh>>, Query<(&mut Visibility, &Decor, Option<&super::room::Overgrown>)>)>,
) {
    let below = *layer == Layer::Below && *phase == Phase::Playing;
    let p = &sim.0.player;
    let new_cut = if below {
        let Ok(rig) = rig.single() else { return };
        // Turn in 3 degree steps so the cut does not rebuild every frame while rotating.
        let step = (rig.yaw.to_degrees() / 3.0).round() as i32;
        let yaw = (step as f32 * 3.0).to_radians();
        let toward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        // The plane sits just behind the roots, so the whole root system is in front of it,
        // steered roots included.
        let shift = Vec3::new(p.root_shift[0], 0.0, p.root_shift[1]);
        let point = p.origin - toward * (p.root_radius() + 0.05 + (-shift.dot(toward)).max(0.0));
        if step != state.yaw_step || ticked.0 || state.mode != *mode || cut.0.is_none() {
            state.yaw_step = step;
            state.mode = *mode;
            let m = section_mesh(&sim, *mode, point, toward);
            if let Some(mut h) = meshes.get_mut(&state.section) {
                *h = m;
            }
        }
        GroundCut(Some((point, toward)))
    } else {
        GroundCut(None)
    };
    let cut_changed = *cut != new_cut;
    if cut_changed {
        *cut = new_cut;
        for (mut v, d, over) in &mut vis.p2() {
            // Decor a plant's foot has grown over stays hidden (room.rs).
            let want = if cut.removes(d.0) || over.is_some_and(|o| o.0) { Visibility::Hidden } else { Visibility::Inherited };
            if *v != want {
                *v = want;
            }
        }
    }
    let v = if below { Visibility::Inherited } else { Visibility::Hidden };
    for mut cur in &mut vis.p0() {
        if *cur != v {
            *cur = v;
        }
    }
    for mut cur in &mut vis.p1() {
        if *cur != v {
            *cur = v;
        }
    }
    // Roots: rebuilt as they grow (at most a few times a second).
    state.since += time.delta_secs();
    if below && state.roots_version != sim.0.version && state.since > 0.2 {
        state.since = 0.0;
        state.roots_version = sim.0.version;
        let m = roots_mesh(&sim);
        if let Some(mut h) = meshes.get_mut(&state.roots) {
            *h = m;
        }
    }
    if !below {
        state.yaw_step = i32::MIN; // rebuild when shown again
        state.roots_version = u64::MAX;
    }
}

/// At most this many rivals' roots are drawn (the nearest).
const MAX_RIVAL_ROOTS: usize = 12;
/// Rivals whose roots come within this distance (m) of your stem have their roots drawn.
const NEIGHBOUR_REACH: f32 = 2.0;

const STRATA: [(f32, f32, f32); LAYERS] = [(0.36, 0.26, 0.17), (0.48, 0.36, 0.24), (0.58, 0.44, 0.33), (0.44, 0.42, 0.40)];

fn layer_colour(sim: &Sim, mode: MapMode, i: usize, l: usize) -> Color {
    let s = &sim.0.soil;
    let known = sim.0.is_explored(i);
    let moist = if known { (s.water[i][l] / s.capacity[i][l].max(1e-3)).clamp(0.0, 1.0) } else { 0.4 };
    let (r, g, b) = STRATA[l];
    let base = Color::srgb(r, g, b);
    match mode {
        MapMode::Moisture | MapMode::Nitrogen if !known => pal::mix(base, pal::UNEXPLORED, 0.72),
        MapMode::Moisture => ramp(&[(0.0, Color::srgb(0.70, 0.52, 0.30)), (0.5, Color::srgb(0.55, 0.65, 0.55)), (1.0, Color::srgb(0.15, 0.35, 0.75))], moist),
        MapMode::Nitrogen => {
            let n = (s.nitrogen[i][l] / 4.0).clamp(0.0, 1.0);
            ramp(&[(0.0, Color::srgb(0.85, 0.82, 0.65)), (0.5, Color::srgb(0.55, 0.70, 0.35)), (1.0, Color::srgb(0.10, 0.40, 0.20))], n)
        }
        _ => {
            // Plain strata, darker where wet, grey where the top layer is rock.
            let c = ramp(&[(0.0, base), (1.0, Color::srgb(r * 0.55, g * 0.55, b * 0.6))], moist * 0.8);
            if s.rock[i] && l == 0 { ramp(&[(0.0, c), (1.0, Color::srgb(0.55, 0.54, 0.5))], 0.6) } else { c }
        }
    }
}

/// The soil cross-section along the cut plane, from one edge of the plot to the other.
fn section_mesh(sim: &Sim, mode: MapMode, point: Vec3, toward: Vec3) -> Mesh {
    let s = &sim.0.soil;
    let half = GRID as f32 * CELL * 0.5 - 0.001;
    let right = Vec3::new(toward.z, 0.0, -toward.x);
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    // Fine steps along the floor's own surface, so the cut face meets the ground without a gap.
    let step = CELL * 0.25;
    let reach = GRID as f32 * CELL;
    let mut t = -reach;
    while t < reach {
        let a = point + right * t;
        let b = point + right * (t + step);
        t += step;
        let inside = |p: Vec3| p.x.abs() <= half && p.z.abs() <= half;
        if !inside(a) || !inside(b) {
            continue;
        }
        let mid = (a + b) * 0.5;
        let Some((cx, cz)) = s.cell_at(mid.x, mid.z) else { continue };
        let i = s.idx(cx, cz);
        let lip = 0.006;
        let (mut ta, mut tb) = (super::scene::floor_height(sim, a.x, a.z) + lip, super::scene::floor_height(sim, b.x, b.z) + lip);
        for l in 0..LAYERS {
            let d = LAYER_DEPTH[l];
            let c = lin(layer_colour(sim, mode, i, l));
            let a0 = Vec3::new(a.x, ta, a.z);
            let b0 = Vec3::new(b.x, tb, b.z);
            let a1 = Vec3::new(a.x, ta - d, a.z);
            let b1 = Vec3::new(b.x, tb - d, b.z);
            tri(&mut pos, &mut nor, &mut col, a0, b1, b0, c, c, c);
            tri(&mut pos, &mut nor, &mut col, a0, a1, b1, c, c, c);
            ta -= d;
            tb -= d;
        }
        // The floor of the cut-away part of the box, at the slab's bottom: the roots shown in
        // front of the cut hang over soil, not over empty space.
        let reach_out = |p: Vec3| -> f32 {
            let lx = if toward.x > 1e-4 { (half - p.x) / toward.x } else if toward.x < -1e-4 { (-half - p.x) / toward.x } else { f32::MAX };
            let lz = if toward.z > 1e-4 { (half - p.z) / toward.z } else if toward.z < -1e-4 { (-half - p.z) / toward.z } else { f32::MAX };
            lx.min(lz).max(0.0)
        };
        // Plain deep soil (not a cell of the map, so no map colour or fog).
        let deep = match sim.0.biome() {
            crate::sim::biome::Biome::Rainforest => pal::LATERITE,
            crate::sim::biome::Biome::Desert => pal::DESERT_SOIL,
            crate::sim::biome::Biome::Wetland => pal::WETLAND_SOIL,
            crate::sim::biome::Biome::Alpine => pal::ALPINE_SOIL,
            crate::sim::biome::Biome::Woodland => pal::BARE_SOIL,
        };
        let fc = lin(pal::shade(deep, 0.5));
        let (ab, bb) = (Vec3::new(a.x, ta, a.z), Vec3::new(b.x, tb, b.z));
        let (af, bf) = (ab + toward * reach_out(a), bb + toward * reach_out(b));
        tri(&mut pos, &mut nor, &mut col, ab, bf, bb, fc, fc, fc);
        tri(&mut pos, &mut nor, &mut col, ab, af, bf, fc, fc, fc);
    }
    build_mesh(pos, nor, col)
}

/// The root system, drawn from the plant's root mass, spread and depth. The layout comes from
/// the DNA, so it grows steadily instead of jumping: more roots appear as the mass grows.
/// Steered roots lean out toward where they have grown, with a lead root to the far end.
pub fn root_segments(p: &Plant) -> Vec<(Vec3, Vec3, f32)> {
    let seed = p.dna.code.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
    let shift = Vec3::new(p.root_shift[0], 0.0, p.root_shift[1]);
    root_system(seed, p.origin, p.root_depth(), p.root_radius(), p.root_mass.max(0.0), shift)
}

/// A rival's roots, drawn the same way from its root mass and the reach the simulation gives it.
fn rival_root_segments(r: &crate::sim::rival::Rival, ground: f32) -> Vec<(Vec3, Vec3, f32)> {
    let (radius, depth) = r.root_reach();
    // Only part of a big rival's root mass is drawn, so its roots read as roots, not a mat.
    root_system(r.id as u64 ^ 0x5EED, Vec3::new(r.x, ground, r.z), depth, radius, (r.root_c * 0.5).min(4.0), Vec3::ZERO)
}

/// `shift`: how far (x, z) the roots have been steered out from the stem.
fn root_system(seed: u64, o: Vec3, depth: f32, spread: f32, mass: f32, shift: Vec3) -> Vec<(Vec3, Vec3, f32)> {
    let reach = shift.length();
    let toward = if reach > 0.01 { shift / reach } else { Vec3::ZERO };
    let mut segs = Vec::new();
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    let r0 = 0.0015 + 0.004 * mass.sqrt().min(3.0);
    // Main root straight down, gently wandering.
    let mut prev = o;
    let mut tap = vec![o];
    for k in 1..=6 {
        let f = k as f32 / 6.0;
        let wob = Vec3::new(rng.random_range(-1.0..1.0), 0.0, rng.random_range(-1.0..1.0)) * spread * 0.06;
        let next = o + Vec3::new(wob.x, -depth * 0.95 * f, wob.z);
        segs.push((prev, next, r0 * (1.0 - f * 0.7)));
        tap.push(next);
        prev = next;
    }
    // Side roots: count grows with mass.
    let count = (3.0 + mass * 6.0).clamp(3.0, 28.0) as usize;
    for k in 0..28 {
        // Draw the random numbers for every side root so their layout never shifts.
        let at = rng.random_range(0.05..0.7f32);
        let az = rng.random_range(0.0..std::f32::consts::TAU);
        let len = rng.random_range(0.55..1.0f32);
        let dip = rng.random_range(0.15..0.6f32);
        let subs: Vec<(f32, f32, f32)> = (0..3).map(|_| (rng.random_range(0.3..0.9), rng.random_range(-1.2..1.2), rng.random_range(0.2..0.45))).collect();
        if k >= count {
            continue;
        }
        let start_i = ((at * 6.0) as usize).min(5);
        let start = tap[start_i];
        let mut out = Vec3::new(az.cos(), 0.0, az.sin());
        let mut length = spread * len;
        // Steered: every other side root leans out toward the far end and reaches further.
        if reach > 0.01 && k % 2 == 0 {
            out = (out + toward * 2.0).normalize();
            length += reach * (0.5 + 0.5 * len);
        }
        let rl = r0 * 0.5;
        let mut pts = vec![start];
        for s in 1..=4 {
            let f = s as f32 / 4.0;
            let p = start + out * length * f - Vec3::Y * (length * dip * f * f + depth * 0.05 * f);
            pts.push(Vec3::new(p.x, p.y.max(o.y - depth), p.z));
        }
        for s in 0..4 {
            segs.push((pts[s], pts[s + 1], rl * (1.0 - s as f32 * 0.2)));
        }
        // Finer roots off each side root.
        for (f, turn, l) in subs {
            let idx = ((f * 4.0) as usize).min(3);
            let base = pts[idx];
            let dir = Quat::from_rotation_y(turn) * out;
            let end = base + dir * length * l - Vec3::Y * length * l * 0.4;
            segs.push((base, Vec3::new(end.x, end.y.max(o.y - depth), end.z), rl * 0.4));
        }
    }
    // A lead root from high on the main root out to the far end of the steered roots.
    if reach > 0.01 {
        let start = tap[1];
        let end = o + shift - Vec3::Y * depth * 0.3;
        let mut prev = start;
        for s in 1..=6 {
            let f = s as f32 / 6.0;
            let sag = (f * std::f32::consts::PI).sin() * depth * 0.08;
            let p = start.lerp(end, f) - Vec3::Y * sag;
            let p = Vec3::new(p.x, p.y.max(o.y - depth), p.z);
            segs.push((prev, p, r0 * 0.7 * (1.0 - f * 0.5)));
            prev = p;
        }
    }
    segs
}

/// The rivals whose roots Below draws (indices into `World::rivals`), nearest first: living
/// neighbours whose roots come close to your stem, at most `MAX_RIVAL_ROOTS`.
pub fn below_rivals(w: &World) -> Vec<usize> {
    let o = w.player.origin;
    let mut near: Vec<(f32, usize)> = w
        .rivals
        .iter()
        .enumerate()
        .filter(|(_, r)| r.alive)
        .map(|(i, r)| (((r.x - o.x).powi(2) + (r.z - o.z).powi(2)).sqrt(), i))
        .filter(|&(d, i)| d < w.rivals[i].root_reach().0 + NEIGHBOUR_REACH)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().take(MAX_RIVAL_ROOTS).map(|(_, i)| i).collect()
}

/// Your roots in warm cream and brown; the roots of nearby rivals that reach into your zone in
/// cool grey, and in rose those that drink from the soil your roots reach today, so the
/// competition underground can be seen.
fn roots_mesh(sim: &Sim) -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let w = &sim.0;
    let p = &w.player;
    let mut sets: Vec<(Vec<(Vec3, Vec3, f32)>, Color, Color)> = Vec::new();
    if p.alive {
        sets.push((root_segments(p), Color::srgb(0.90, 0.84, 0.68), Color::srgb(0.55, 0.40, 0.26)));
    }
    for i in below_rivals(w) {
        let r = &w.rivals[i];
        let segs = rival_root_segments(r, w.soil.ground_height(r.x, r.z));
        if w.root_rivals.iter().any(|&(id, _)| id == r.id) {
            sets.push((segs, pal::RIVAL_ROOT_COMPETING, pal::shade(pal::RIVAL_ROOT_COMPETING, 0.62)));
        } else {
            sets.push((segs, Color::srgb(0.70, 0.70, 0.74), Color::srgb(0.42, 0.42, 0.47)));
        }
    }
    for (segs, young, old) in sets {
        for (a, b, r) in segs {
            let axis = (b - a).normalize_or_zero();
            if axis == Vec3::ZERO {
                continue;
            }
            let r = r.max(0.0012);
            let side = if axis.y.abs() < 0.95 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
            let up2 = axis.cross(side);
            let t = ((r - 0.0015) / 0.004).clamp(0.0, 1.0);
            let c = lin(ramp(&[(0.0, young), (1.0, old)], t));
            for k in 0..4 {
                let ang = |k: usize| k as f32 / 4.0 * std::f32::consts::TAU;
                let off = |k: usize| (side * ang(k).cos() + up2 * ang(k).sin()) * r;
                let (a0, a1, b0, b1) = (a + off(k), a + off(k + 1), b + off(k) * 0.85, b + off(k + 1) * 0.85);
                tri(&mut pos, &mut nor, &mut col, a0, b0, b1, c, c, c);
                tri(&mut pos, &mut nor, &mut col, a0, b1, a1, c, c, c);
            }
        }
    }
    build_mesh(pos, nor, col)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::dna::Dna;

    #[test]
    fn roots_stay_in_their_zone_and_grow_with_mass() {
        let mut p = Plant::new(Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), Vec3::ZERO);
        let small = root_segments(&p).len();
        for (a, b, _) in root_segments(&p) {
            assert!(a.y <= 1e-4 && b.y >= -p.root_depth() - 1e-3, "{a} {b}");
        }
        p.root_mass = 3.0;
        assert!(root_segments(&p).len() > small);
    }
}
