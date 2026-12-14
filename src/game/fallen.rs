//! Storm-broken limbs: when a storm snaps branches off your plant they no longer just vanish.
//! Each broken branch lies on the ground at the foot of where it hung, wood and withered leaves,
//! for about a month, then sinks into the litter. Read from the plant day by day (a phytomer that
//! died while a storm blew); nothing is saved, so after loading a game none lie there.
//! Drawing only: nothing here changes the game.

use super::palette::{self as pal, mix};
use super::scene::{build_mesh, lin, tri};
use super::{Layer, Phase, Sim};
use crate::sim::events::HazardKind;
use crate::sim::plant::Plant;
use bevy::prelude::*;

pub struct FallenPlugin;

impl Plugin for FallenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Fallen>().add_systems(Startup, setup).add_systems(Update, (watch, show).chain());
    }
}

/// How long a broken branch lies on the ground (days), the last few sinking away.
const LIE_DAYS: u32 = 30;
const SINK_DAYS: u32 = 6;

/// One broken branch, already laid on the ground: wood segments (a, b, radius) and leaf spots
/// (centre, size, facing).
struct Limb {
    day: u32,
    wood: Vec<(Vec3, Vec3, f32)>,
    leaves: Vec<(Vec3, f32, Vec3)>,
}

#[derive(Resource, Default)]
pub struct Fallen {
    seed: u64,
    version: u64,
    day: u32,
    /// Which phytomers were alive at the last look.
    alive: Vec<bool>,
    limbs: Vec<Limb>,
    dirty: bool,
}

#[derive(Component)]
struct FallenMesh;

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() });
    commands.spawn((Mesh3d(meshes.add(build_mesh(Vec::new(), Vec::new(), Vec::new()))), MeshMaterial3d(mat), Transform::default(), Visibility::Hidden, FallenMesh));
}

/// The broken branches of a plant: phytomers dead now that were alive before, grouped by the
/// first dead one of each (whose parent still lives), and laid flat on the ground outward.
impl Fallen {
    /// How many broken branches lie on the ground now.
    pub fn lying(&self) -> usize {
        self.limbs.len()
    }
}

/// `clear(spot, radius)` says whether a piece of wood may lie there (not in a rock, a log, a trunk
/// or another fallen branch); each branch falls on the first clear bearing near its own.
fn lay_down(p: &Plant, alive_before: &[bool], day: u32, floor: impl Fn(f32, f32) -> f32, clear: impl Fn(Vec3, f32) -> bool) -> Vec<Limb> {
    let n = p.phytomers.len().min(alive_before.len());
    let fresh: Vec<bool> = (0..n).map(|i| alive_before[i] && p.phytomers[i].dead).collect();
    let mut limbs = Vec::new();
    for root in 0..n {
        if !fresh[root] || p.phytomers[root].parent.is_some_and(|q| q < n && fresh[q]) {
            continue;
        }
        // The whole broken piece: the root and every fresh descendant (children come later).
        let mut inside = vec![false; n];
        inside[root] = true;
        for i in root + 1..n {
            if let Some(q) = p.phytomers[i].parent {
                inside[i] = fresh[i] && q < n && inside[q];
            }
        }
        let r0 = &p.phytomers[root];
        let pivot = r0.base;
        // It falls outward, away from the stem, and lies along the ground.
        let mut out = Vec3::new(r0.dir.x, 0.0, r0.dir.z);
        if out.length_squared() < 1e-4 {
            out = Vec3::new((root as f32 * 2.4).cos(), 0.0, (root as f32 * 2.4).sin());
        }
        let natural = out.normalize();
        let lay = |out: Vec3| {
            let turn = Quat::from_rotation_arc(r0.dir.normalize_or(Vec3::Y), (out - Vec3::Y * 0.08).normalize());
            let drop_at = Vec3::new(pivot.x, 0.0, pivot.z) + out * 0.05;
            let place = |v: Vec3| {
                let q = drop_at + turn * (v - pivot);
                Vec3::new(q.x, floor(q.x, q.z), q.z)
            };
            let mut wood = Vec::new();
            let mut leaves = Vec::new();
            for i in (root..n).filter(|&i| inside[i]) {
                let ph = &p.phytomers[i];
                let (a, b) = (place(ph.base), place(ph.base + ph.dir * ph.length));
                let r = ph.radius.clamp(0.0015, 0.03);
                wood.push((a + Vec3::Y * r, b + Vec3::Y * r, r));
                if let Some(l) = &ph.leaf {
                    let size = (l.area.max(0.0).sqrt() * 0.9).clamp(0.02, 0.16);
                    let facing = Vec3::new((i as f32 * 1.7).cos(), 0.0, (i as f32 * 1.7).sin());
                    leaves.push((b + Vec3::Y * 0.006, size, facing));
                }
            }
            (wood, leaves)
        };
        // How many of its pieces would lie in something (or in a branch already laid this time).
        let blocked = |wood: &[(Vec3, Vec3, f32)], limbs: &[Limb]| -> usize {
            wood.iter()
                .filter(|(a, b, r)| {
                    [*a, *b, (*a + *b) * 0.5].iter().any(|q| !clear(*q, *r) || limbs.iter().flat_map(|l| l.wood.iter()).any(|(c, d, s)| [*c, *d, (*c + *d) * 0.5].iter().any(|o| Vec3::new(o.x - q.x, 0.0, o.z - q.z).length() < r + s + 0.005)))
                })
                .count()
        };
        let mut best: Option<(usize, Vec<(Vec3, Vec3, f32)>, Vec<(Vec3, f32, Vec3)>)> = None;
        for k in 0..12 {
            let turn = if k % 2 == 0 { 1.0 } else { -1.0 } * ((k + 1) / 2) as f32 * 0.3;
            let (wood, leaves) = lay(Quat::from_rotation_y(turn) * natural);
            let bad = blocked(&wood, &limbs);
            if best.as_ref().is_none_or(|b| bad < b.0) {
                best = Some((bad, wood, leaves));
            }
            if bad == 0 {
                break;
            }
        }
        if let Some((_, wood, leaves)) = best.filter(|b| !b.1.is_empty()) {
            limbs.push(Limb { day, wood, leaves });
        }
    }
    limbs
}

fn watch(sim: Res<Sim>, mut fallen: ResMut<Fallen>) {
    let w = &sim.0;
    let p = &w.player;
    let day = w.climate.day;
    // A new game or a load: start over.
    if fallen.seed != w.seed || day < fallen.day || day > fallen.day + 40 {
        fallen.seed = w.seed;
        fallen.limbs.clear();
        fallen.alive.clear();
        fallen.dirty = true;
    }
    if fallen.version == w.version && fallen.day == day {
        return;
    }
    fallen.version = w.version;
    let storm = matches!(&w.hazards.current, Some(h) if h.kind == HazardKind::Storm && day >= h.start && day <= h.start + h.days + 1);
    if storm && !fallen.alive.is_empty() {
        // Wood may lie anywhere but in a rock, a log, a neighbour's trunk or a branch already down.
        let lying: Vec<(Vec3, f32)> = fallen.limbs.iter().flat_map(|l| l.wood.iter().flat_map(|(a, b, r)| [(*a, *r), (*b, *r), ((*a + *b) * 0.5, *r)])).collect();
        let clear = |q: Vec3, r: f32| {
            w.clear_of_ground(q.x, q.z, r)
                && w.rivals.iter().filter(|o| o.alive).all(|o| (o.x - q.x).hypot(o.z - q.z) >= o.room() + r)
                && lying.iter().all(|(o, s)| Vec3::new(o.x - q.x, 0.0, o.z - q.z).length() >= r + s + 0.005)
        };
        let new = lay_down(p, &fallen.alive, day, |x, z| super::scene::floor_at(w, x, z), clear);
        if !new.is_empty() {
            fallen.limbs.extend(new);
            fallen.dirty = true;
        }
    }
    fallen.alive = p.phytomers.iter().map(|ph| !ph.dead).collect();
    if fallen.day != day {
        fallen.day = day;
        let before = fallen.limbs.len();
        fallen.limbs.retain(|l| day.saturating_sub(l.day) < LIE_DAYS);
        // Sinking ones change every day.
        fallen.dirty |= before != fallen.limbs.len() || fallen.limbs.iter().any(|l| day.saturating_sub(l.day) + SINK_DAYS >= LIE_DAYS);
    }
}

/// A thin four-sided stick from a to b.
fn stick(pos: &mut Vec<[f32; 3]>, nor: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>, a: Vec3, b: Vec3, r: f32, c: [f32; 4]) {
    let axis = (b - a).normalize_or(Vec3::X);
    let s = axis.cross(Vec3::Y).normalize_or(Vec3::Z) * r;
    let u = s.cross(axis).normalize_or(Vec3::Y) * r;
    let ring = [s, u, -s, -u];
    for k in 0..4 {
        let (p0, p1) = (ring[k], ring[(k + 1) % 4]);
        tri(pos, nor, col, a + p0, b + p0, b + p1, c, c, c);
        tri(pos, nor, col, a + p0, b + p1, a + p1, c, c, c);
    }
}

fn show(
    sim: Res<Sim>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    mut fallen: ResMut<Fallen>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(&Mesh3d, &mut Visibility), With<FallenMesh>>,
) {
    let Ok((mesh, mut vis)) = q.single_mut() else { return };
    let on = *phase == Phase::Playing && *layer == Layer::Above && !fallen.limbs.is_empty();
    vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !fallen.dirty {
        return;
    }
    fallen.dirty = false;
    let day = sim.0.climate.day;
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    for l in &fallen.limbs {
        let age = day.saturating_sub(l.day);
        // Sinks into the litter over its last days.
        let sink = ((age + SINK_DAYS) as f32 - LIE_DAYS as f32).max(0.0) / SINK_DAYS as f32;
        let down = Vec3::Y * sink * 0.05;
        let wood = lin(mix(pal::BARK_OLD, pal::BARK_FURROW, 0.3 + 0.3 * (age as f32 / LIE_DAYS as f32)));
        for &(a, b, r) in &l.wood {
            stick(&mut pos, &mut nor, &mut col, a - down, b - down, r * (1.0 - sink * 0.6), wood);
        }
        // Leaves wither from green-brown to dead brown in the first week.
        let leaf = lin(mix(pal::LEAF_DRY, pal::LEAF_DEAD, (age as f32 / 7.0).min(1.0)));
        for &(c, size, f) in &l.leaves {
            let s = size * 0.5 * (1.0 - sink);
            let side = Vec3::new(-f.z, 0.0, f.x) * s * 0.45;
            let (tip, back) = (c + f * s - down, c - f * s - down);
            tri(&mut pos, &mut nor, &mut col, back, c + side - down, tip, leaf, leaf, leaf);
            tri(&mut pos, &mut nor, &mut col, back, tip, c - side - down, leaf, leaf, leaf);
        }
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        *m = build_mesh(pos, nor, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::biome::Biome;
    use crate::sim::world::World;

    #[test]
    fn a_snapped_branch_lies_flat_on_the_ground() {
        let mut w = World::new_in(5, Biome::Woodland);
        for _ in 0..120 {
            w.step_day();
        }
        let p = &mut w.player;
        let alive: Vec<bool> = p.phytomers.iter().map(|ph| !ph.dead).collect();
        let Some(root) = p.living().map(|(i, _)| i).filter(|&i| i > 0).last() else { panic!("no branch to break") };
        let mut rep = Default::default();
        p.kill_subtree(root, &mut rep);
        let limbs = lay_down(p, &alive, 1, |_, _| 0.0, |_, _| true);
        assert_eq!(limbs.len(), 1, "one broken piece");
        for (a, b, r) in &limbs[0].wood {
            assert!(a.y >= 0.0 && a.y <= r * 2.0 + 1e-4 && b.y <= r * 2.0 + 1e-4, "lies on the ground: {a} {b}");
        }
        assert!(lay_down(p, &p.phytomers.iter().map(|ph| !ph.dead).collect::<Vec<_>>(), 1, |_, _| 0.0, |_, _| true).is_empty(), "nothing new, nothing laid");
    }

    #[test]
    fn a_snapped_branch_falls_clear_of_what_lies_there() {
        let mut w = World::new_in(5, Biome::Woodland);
        for _ in 0..120 {
            w.step_day();
        }
        let p = &mut w.player;
        let alive: Vec<bool> = p.phytomers.iter().map(|ph| !ph.dead).collect();
        let Some(root) = p.living().map(|(i, _)| i).filter(|&i| i > 0).last() else { panic!("no branch to break") };
        let mut rep = Default::default();
        p.kill_subtree(root, &mut rep);
        // Where it would fall by itself is blocked (a boulder there): it falls beside it instead.
        let natural = lay_down(p, &alive, 1, |_, _| 0.0, |_, _| true);
        // A boulder where its far end would land.
        let start = natural[0].wood[0].0;
        let rock = natural[0].wood.iter().map(|w| w.1).max_by(|a, b| a.distance(start).partial_cmp(&b.distance(start)).unwrap()).unwrap();
        let size = rock.distance(start) * 0.3;
        let clear = |q: Vec3, r: f32| Vec3::new(q.x - rock.x, 0.0, q.z - rock.z).length() >= size + r;
        let limbs = lay_down(p, &alive, 1, |_, _| 0.0, clear);
        assert!(limbs[0].wood.iter().all(|(a, b, r)| clear(*a, *r) && clear(*b, *r)), "it lies clear of the boulder");
    }
}
