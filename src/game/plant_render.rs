//! Draws the player's plant in full detail. The plant itself is the dashboard:
//! drooping = short of water, yellow = short of nitrogen or old, pale = shaded, lime = young.

use super::palette::{self as pal, hash01, shade};
use super::scene::{build_mesh, lin, tri};
use super::Sim;
use crate::sim::plant::{Bud, Plant};
use bevy::prelude::*;

pub struct PlantRenderPlugin;

impl Plugin for PlantRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_plant_meshes).add_systems(Update, (rebuild_plant, draw_bud_marks));
    }
}

#[derive(Resource)]
pub struct PlantMeshes {
    stems: Handle<Mesh>,
    leaves: Handle<Mesh>,
    built_version: u64,
    since: f32,
}

fn spawn_plant_meshes(mut commands: Commands, sim: Res<Sim>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let (s, l) = plant_meshes(&sim.0.player);
    let stems = meshes.add(s);
    let leaves = meshes.add(l);
    let stem_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, ..default() });
    let leaf_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.7,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((Mesh3d(stems.clone()), MeshMaterial3d(stem_mat)));
    commands.spawn((Mesh3d(leaves.clone()), MeshMaterial3d(leaf_mat)));
    commands.insert_resource(PlantMeshes { stems, leaves, built_version: sim.0.version, since: 0.0 });
}

fn rebuild_plant(time: Res<Time>, sim: Res<Sim>, world_gen: Res<super::saves::WorldGen>, mut seen: Local<u64>, mut pm: ResMut<PlantMeshes>, mut meshes: ResMut<Assets<Mesh>>) {
    pm.since += time.delta_secs();
    if *seen != world_gen.0 {
        *seen = world_gen.0; // another world was loaded: rebuild now
        pm.built_version = u64::MAX;
        pm.since = 1.0;
    }
    if pm.built_version == sim.0.version || pm.since < 0.15 {
        return;
    }
    pm.since = 0.0;
    pm.built_version = sim.0.version;
    let (s, l) = plant_meshes(&sim.0.player);
    if let Some(mut m) = meshes.get_mut(&pm.stems) {
        *m = s;
    }
    if let Some(mut m) = meshes.get_mut(&pm.leaves) {
        *m = l;
    }
}

/// Foliage base colour from the species' hue gene: yellow-green .. blue-green.
pub fn species_green(hue_gene: f32) -> Color {
    Color::hsl(88.0 + hue_gene * 60.0, 0.45, 0.43)
}

/// Leaf outline, cosmetic and fixed per species (from the fine digits of the hue gene).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LeafShape {
    /// Egg-shaped, broadest below the middle.
    Oval,
    /// Long and narrow, like a willow or grass-like herb.
    Lance,
    /// Heart-shaped: broad, notched base.
    Heart,
    /// Wavy lobes along the edge, like an oak.
    Lobed,
}

pub fn leaf_shape(hue_gene: f32) -> LeafShape {
    match ((hue_gene * 52.0) as usize) % 4 {
        0 => LeafShape::Oval,
        1 => LeafShape::Lance,
        2 => LeafShape::Heart,
        _ => LeafShape::Lobed,
    }
}

/// Half-width of the blade at t (0 = base, 1 = tip), relative to the blade length.
fn half_width(shape: LeafShape, t: f32) -> f32 {
    let s = (t * std::f32::consts::PI).sin().max(0.0);
    match shape {
        LeafShape::Oval => 0.26 * s.powf(0.8) * (1.15 - 0.4 * t),
        LeafShape::Lance => 0.12 * s.powf(0.7),
        LeafShape::Heart => 0.30 * s.powf(0.55) * (1.25 - 0.75 * t),
        LeafShape::Lobed => 0.25 * s.powf(0.8) * (0.72 + 0.28 * (t * 5.0 * std::f32::consts::PI).cos().abs()),
    }
}

/// Points along the midrib where the blade outline is sampled.
const LEAF_STEPS: [f32; 7] = [0.0, 0.12, 0.28, 0.45, 0.62, 0.80, 1.0];

/// One leaf blade: a curved midrib with a slight V-fold, outline from the species' shape.
#[allow(clippy::too_many_arguments)]
fn leaf_blade(lp: &mut Vec<[f32; 3]>, ln: &mut Vec<[f32; 3]>, lc: &mut Vec<[f32; 4]>, shape: LeafShape, base: Vec3, dir: Vec3, side: Vec3, normal: Vec3, len: f32, droop: f32, col: Color) {
    let edge = lin(shade(col, 0.9));
    let rib = lin(pal::mix(col, pal::VEIN, 0.22));
    let tipc = lin(pal::mix(col, pal::VEIN, 0.08));
    // Heart leaves start a little past the node so the notch shows.
    let start = if shape == LeafShape::Heart { 0.06 } else { 0.0 };
    let point = |t: f32| -> (Vec3, Vec3, Vec3) {
        let along = start + t * (1.0 - start);
        // Midrib arches up, then down toward the tip; more when drooping.
        let arch = (t * std::f32::consts::PI).sin() * 0.10 - t * t * (0.10 + droop * 0.35);
        let m = base + dir * (len * along) + normal * (len * arch);
        let w = half_width(shape, t) * len;
        let fold = normal * (w * 0.25); // edges sit a little above the midrib: a shallow V
        (m, m - side * w + fold, m + side * w + fold)
    };
    let mut prev = point(LEAF_STEPS[0]);
    for k in 1..LEAF_STEPS.len() {
        let t = LEAF_STEPS[k];
        let cur = point(t);
        let rc = if k == LEAF_STEPS.len() - 1 { tipc } else { rib };
        // Left half
        tri(lp, ln, lc, prev.0, prev.1, cur.1, rib, edge, edge);
        tri(lp, ln, lc, prev.0, cur.1, cur.0, rib, edge, rc);
        // Right half
        tri(lp, ln, lc, prev.0, cur.2, prev.2, rib, edge, edge);
        tri(lp, ln, lc, prev.0, cur.0, cur.2, rib, rc, edge);
        prev = cur;
    }
}

pub fn plant_meshes(p: &Plant) -> (Mesh, Mesh) {
    let (mut sp, mut sn, mut sc) = (Vec::new(), Vec::new(), Vec::new());
    let (mut lp, mut ln, mut lc) = (Vec::new(), Vec::new(), Vec::new());
    let green = species_green(p.traits.hue);
    let shape = leaf_shape(p.traits.hue);

    for (i, ph) in p.living() {
        // Internode: a hexagonal prism, tapering slightly.
        let a = ph.base;
        let b = ph.top();
        let axis = (b - a).normalize_or_zero();
        if axis == Vec3::ZERO {
            continue;
        }
        let r = (ph.radius * 1.6).max(0.0025);
        let side = if axis.y.abs() < 0.95 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
        let up2 = axis.cross(side);
        // Young stems are green, then tan, then grey-brown bark with dark furrows.
        let woody = ((ph.radius - 0.0015) / 0.004).clamp(0.0, 1.0);
        let old = ((ph.radius - 0.006) / 0.012).clamp(0.0, 1.0);
        let stem = pal::mix(pal::mix(pal::STEM_GREEN, pal::BARK_TAN, woody), pal::BARK_OLD, old);
        let ring = |center: Vec3, rad: f32, k: usize| {
            let t = k as f32 / 6.0 * std::f32::consts::TAU;
            center + (side * t.cos() + up2 * t.sin()) * rad
        };
        for k in 0..6 {
            let n = hash01(i as u32, k as u32);
            let mut c = shade(stem, 0.9 + n * 0.16);
            if woody > 0.5 && (k + i) % 3 == 0 {
                c = pal::mix(c, pal::BARK_FURROW, 0.35 * woody);
            }
            let top = lin(c);
            // The node end of each internode is a touch darker: reads as rings along the stem.
            let low = lin(shade(c, 0.86));
            let a0 = ring(a, r, k);
            let a1 = ring(a, r, k + 1);
            let b0 = ring(b, r * 0.92, k);
            let b1 = ring(b, r * 0.92, k + 1);
            tri(&mut sp, &mut sn, &mut sc, a0, b0, b1, low, top, top);
            tri(&mut sp, &mut sn, &mut sc, a0, b1, a1, low, top, low);
        }

        // Leaf blade.
        if let Some(l) = &ph.leaf {
            let len = (l.area * 2.2).sqrt();
            let droop = ((1.0 - l.water) * 0.9 + (1.0 - l.health) * 0.4).clamp(0.0, 1.0);
            let dir = (l.out + Vec3::new(0.0, 0.25 - droop * 1.1, 0.0)).normalize();
            let side = {
                let s = dir.cross(Vec3::Y);
                if s.length_squared() < 1e-6 { Vec3::X } else { s.normalize() }
            };
            let normal = side.cross(dir);
            let base = ph.top() + l.out * 0.008;

            // Colour: species green, yellowing with low N or failing health, pale in shade, lime when young.
            let mut col = shade(green, 0.95 + hash01(i as u32, 99) * 0.1);
            let young = (1.0 - l.age / 8.0).clamp(0.0, 1.0);
            col = pal::mix(col, pal::LEAF_YOUNG, young * 0.6);
            let yellow = ((1.0 - l.n_rel) * 0.8).max((1.0 - l.health) * 1.2).clamp(0.0, 1.0);
            col = pal::mix(col, pal::LEAF_YELLOW, yellow);
            if l.health < 0.4 {
                col = pal::mix(col, pal::LEAF_DEAD, (0.4 - l.health) / 0.4);
            }
            col = pal::mix(col, pal::LEAF_PALE, (1.0 - l.light).clamp(0.0, 1.0) * 0.35);
            col = pal::mix(col, pal::LEAF_DRY, (1.0 - l.water).clamp(0.0, 1.0) * 0.4);
            leaf_blade(&mut lp, &mut ln, &mut lc, shape, base, dir, side, normal, len, droop, col);
            // Petiole: a thin sliver from the node to the blade.
            let pc = lin(pal::STEM_GREEN);
            tri(&mut lp, &mut ln, &mut lc, ph.top(), base + side * 0.001, base - side * 0.001, pc, pc, pc);
        }
    }
    (build_mesh(sp, sn, sc), build_mesh(lp, ln, lc))
}

/// Woken buds glow gold, pinched buds are dark red, the growing tips are marked lightly.
fn draw_bud_marks(sim: Res<Sim>, mut gizmos: Gizmos, hover: Res<super::interact::Hover>) {
    let p = &sim.0.player;
    for (i, ph) in p.living() {
        let pos = ph.top();
        let s = 0.006;
        if ph.axil == Bud::Dormant && ph.woken {
            gizmos.sphere(Isometry3d::from_translation(pos), s, Color::srgb(1.0, 0.8, 0.2));
        } else if ph.axil == Bud::Pinched {
            gizmos.sphere(Isometry3d::from_translation(pos), s, Color::srgb(0.6, 0.15, 0.1));
        }
        if let super::interact::HoverTarget::Node(h) | super::interact::HoverTarget::Leaf(h) = hover.target {
            if h == i {
                gizmos.sphere(Isometry3d::from_translation(pos), s * 1.8, Color::srgb(1.0, 1.0, 1.0));
                if let Some(l) = &ph.leaf {
                    gizmos.sphere(Isometry3d::from_translation(l.pos), (l.area).sqrt() * 0.7, Color::srgb(0.9, 1.0, 0.8));
                }
            }
        }
    }
}
