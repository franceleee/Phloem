//! Draws the player's plant in full detail. The plant itself is the dashboard:
//! drooping = short of water, yellow = short of nitrogen or old, pale = shaded, lime = young.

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
    Color::hsl(88.0 + hue_gene * 60.0, 0.5, 0.42)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let a = a.to_srgba();
    let b = b.to_srgba();
    let t = t.clamp(0.0, 1.0);
    Color::srgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

pub fn plant_meshes(p: &Plant) -> (Mesh, Mesh) {
    let (mut sp, mut sn, mut sc) = (Vec::new(), Vec::new(), Vec::new());
    let (mut lp, mut ln, mut lc) = (Vec::new(), Vec::new(), Vec::new());
    let green = species_green(p.traits.hue);
    let bark_young = Color::srgb(0.42, 0.55, 0.26);
    let bark_old = Color::srgb(0.45, 0.33, 0.22);

    for (_, ph) in p.living() {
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
        let woody = ((ph.radius - 0.0015) / 0.004).clamp(0.0, 1.0);
        let c = lin(mix(bark_young, bark_old, woody));
        let ring = |center: Vec3, rad: f32, k: usize| {
            let t = k as f32 / 6.0 * std::f32::consts::TAU;
            center + (side * t.cos() + up2 * t.sin()) * rad
        };
        for k in 0..6 {
            let a0 = ring(a, r, k);
            let a1 = ring(a, r, k + 1);
            let b0 = ring(b, r * 0.92, k);
            let b1 = ring(b, r * 0.92, k + 1);
            tri(&mut sp, &mut sn, &mut sc, a0, b0, b1, c, c, c);
            tri(&mut sp, &mut sn, &mut sc, a0, b1, a1, c, c, c);
        }

        // Leaf blade.
        if let Some(l) = &ph.leaf {
            let len = (l.area * 2.2).sqrt();
            let width = len * 0.42;
            let droop = ((1.0 - l.water) * 0.9 + (1.0 - l.health) * 0.4).clamp(0.0, 1.0);
            let dir = (l.out + Vec3::new(0.0, 0.25 - droop * 1.1, 0.0)).normalize();
            let side = {
                let s = dir.cross(Vec3::Y);
                if s.length_squared() < 1e-6 { Vec3::X } else { s.normalize() }
            };
            let normal = side.cross(dir);
            let base = ph.top() + l.out * 0.008;
            let tip = base + dir * len + Vec3::new(0.0, -droop * len * 0.35, 0.0);
            let mid = base + dir * (len * 0.45) + normal * (width * 0.18);
            let left = base + dir * (len * 0.4) - side * width * 0.5;
            let right = base + dir * (len * 0.4) + side * width * 0.5;

            // Colour: species green, yellowing with low N or failing health, pale in shade, lime when young.
            let mut col = green;
            let young = (1.0 - l.age / 8.0).clamp(0.0, 1.0);
            col = mix(col, Color::srgb(0.62, 0.80, 0.30), young * 0.6);
            let yellow = ((1.0 - l.n_rel) * 0.8).max((1.0 - l.health) * 1.2).clamp(0.0, 1.0);
            col = mix(col, Color::srgb(0.86, 0.76, 0.28), yellow);
            if l.health < 0.4 {
                col = mix(col, Color::srgb(0.60, 0.38, 0.18), (0.4 - l.health) / 0.4);
            }
            col = mix(col, Color::srgb(0.75, 0.82, 0.62), (1.0 - l.light).clamp(0.0, 1.0) * 0.35);
            col = mix(col, Color::srgb(0.45, 0.47, 0.35), (1.0 - l.water).clamp(0.0, 1.0) * 0.4);
            let c = lin(col);
            let cm = lin(mix(col, Color::srgb(0.9, 0.95, 0.7), 0.15));
            tri(&mut lp, &mut ln, &mut lc, base, left, mid, c, c, cm);
            tri(&mut lp, &mut ln, &mut lc, left, tip, mid, c, c, cm);
            tri(&mut lp, &mut ln, &mut lc, mid, tip, right, cm, c, c);
            tri(&mut lp, &mut ln, &mut lc, base, mid, right, c, cm, c);
            // Petiole: a thin sliver from the node to the blade.
            let pc = lin(bark_young);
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
