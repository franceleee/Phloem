//! Rivals drawn cheaply: every rival shares a few meshes and a small set of materials,
//! so hundreds of them batch into a handful of draw calls.

use super::palette::{self as pal, hash01, mix, shade};
use super::plant_render::species_green;
use super::scene::{build_mesh, lin, tri};
use super::{DayTicked, Sim};
use crate::sim::climate::Season;
use crate::sim::rival::{Form, Rival};
use bevy::prelude::*;
use std::collections::HashMap;

pub struct RivalRenderPlugin;

impl Plugin for RivalRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_rival_assets).add_systems(Update, (regen_rivals, sync_rivals.after(regen_rivals), cutaway.after(sync_rivals)));
    }
}

const HUES: usize = 8;
const HEALTH: usize = 3;

#[derive(Resource)]
struct RivalAssets {
    crown: Handle<Mesh>,
    trunk: Handle<Mesh>,
    crown_mats: Vec<Handle<StandardMaterial>>,
    bark: Handle<StandardMaterial>,
    herb_stem: Handle<StandardMaterial>,
    shown: HashMap<u32, (Entity, Entity)>,
    first: bool,
}

#[derive(Component)]
#[allow(dead_code)] // the rival id, kept for picking and debugging
pub struct RivalVisual(pub u32);

/// Another world was loaded: drop every rival drawn for the old one.
fn regen_rivals(mut commands: Commands, world_gen: Res<super::saves::WorldGen>, mut seen: Local<u64>, mut assets: ResMut<RivalAssets>) {
    if *seen == world_gen.0 {
        return;
    }
    *seen = world_gen.0;
    for (_, (ce, te)) in assets.shown.drain() {
        commands.entity(ce).despawn();
        commands.entity(te).despawn();
    }
    assets.first = true;
}

fn setup_rival_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let crown = meshes.add(crown_mesh());
    let trunk = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(6));
    let crown_mats = (0..HUES * HEALTH)
        .map(|_| materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, ..default() }))
        .collect();
    let bark = materials.add(StandardMaterial { base_color: pal::BARK_OLD, perceptual_roughness: 1.0, ..default() });
    let herb_stem = materials.add(StandardMaterial { base_color: pal::STEM_GREEN, perceptual_roughness: 1.0, ..default() });
    commands.insert_resource(RivalAssets { crown, trunk, crown_mats, bark, herb_stem, shown: HashMap::new(), first: true });
}

/// Cut-away: rivals standing between the camera and the camera's focus are hidden,
/// so your plant is never buried behind someone else's crown.
fn cutaway(
    sim: Res<Sim>,
    assets: Res<RivalAssets>,
    cam: Query<(&GlobalTransform, &super::camera::CameraRig)>,
    cut: Res<super::below::GroundCut>,
    mut vis: Query<&mut Visibility, With<RivalVisual>>,
) {
    let Ok((ct, rig)) = cam.single() else { return };
    let focus = rig.focus;
    let back = ct.back().as_vec3(); // from focus toward the camera
    let w = &sim.0;
    for r in w.rivals.iter().filter(|r| r.alive) {
        let Some(&(ce, te)) = assets.shown.get(&r.id) else { continue };
        let ground = w.soil.ground_height(r.x, r.z);
        let c = Vec3::new(r.x, ground + r.height - r.crown_depth() * 0.5, r.z);
        let rel = c - focus;
        let along = rel.dot(back);
        // Distance from the crown centre to the sight line through the focus.
        let perp = (rel - back * along).length();
        // In the Below layer, plants on the cut-away side are hidden with the ground they stand on.
        let blocking = (along > 0.0 && perp < r.crown_r + rig.view_height * 0.18) || cut.removes(Vec3::new(r.x, 0.0, r.z));
        let v = if blocking { Visibility::Hidden } else { Visibility::Inherited };
        for e in [ce, te] {
            if let Ok(mut cur) = vis.get_mut(e) {
                if *cur != v {
                    *cur = v;
                }
            }
        }
    }
}

fn mat_index(r: &Rival) -> usize {
    let h = ((r.traits.hue * HUES as f32) as usize).min(HUES - 1);
    let hl = if r.health > 0.7 { 0 } else if r.health > 0.35 { 1 } else { 2 };
    h * HEALTH + hl
}

/// A crown made of a few overlapping faceted blobs, lighter on top and darker underneath
/// (vertex colours multiply the material's season colour). Unit size, like the old sphere.
fn crown_mesh() -> Mesh {
    let ico = Sphere::new(1.0).mesh().ico(1).expect("icosphere");
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = ico.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return build_mesh(Vec::new(), Vec::new(), Vec::new());
    };
    let pts: Vec<Vec3> = ps.iter().map(|p| Vec3::from_array(*p)).collect();
    let tris: Vec<[usize; 3]> = match ico.indices() {
        Some(ix) => ix.iter().collect::<Vec<_>>().chunks(3).map(|c| [c[0], c[1], c[2]]).collect(),
        None => (0..pts.len() / 3).map(|k| [k * 3, k * 3 + 1, k * 3 + 2]).collect(),
    };
    // (centre, radius) of each blob, inside the unit sphere.
    let blobs = [(Vec3::new(0.0, 0.1, 0.0), 0.78), (Vec3::new(0.42, -0.12, 0.18), 0.55), (Vec3::new(-0.36, -0.08, 0.3), 0.55), (Vec3::new(0.05, -0.15, -0.45), 0.52), (Vec3::new(-0.1, 0.48, -0.05), 0.45)];
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    for (b, (c, r)) in blobs.iter().enumerate() {
        for (f, t) in tris.iter().enumerate() {
            let p = [pts[t[0]], pts[t[1]], pts[t[2]]].map(|v| *c + v * *r);
            let h = (p[0].y + p[1].y + p[2].y) / 3.0; // -1 bottom .. 1 top
            let light = 0.72 + (h + 1.0) * 0.16 + hash01((b * 100 + f) as u32, 9) * 0.08;
            let cl = lin(shade(Color::WHITE, light));
            tri(&mut pos, &mut nor, &mut col, p[0], p[1], p[2], cl, cl, cl);
        }
    }
    build_mesh(pos, nor, col)
}

fn transforms(r: &Rival, ground: f32) -> (Transform, Transform) {
    let depth = r.crown_depth().max(0.02);
    let crown_c = Vec3::new(r.x, ground + r.height - depth * 0.5, r.z);
    // Crown fullness follows leaf area: a thin crown is drawn smaller.
    let full = (r.lai() / 3.0).clamp(0.35, 1.0);
    let crown = Transform::from_translation(crown_c).with_scale(Vec3::new(r.crown_r * full.sqrt(), depth * 0.5, r.crown_r * full.sqrt()));
    let trunk_r = match r.form {
        Form::Tree => 0.03 + 0.022 * r.height,
        Form::Shrub => 0.015 + 0.01 * r.height,
        Form::Herb => 0.004,
    };
    let trunk_h = (r.height - depth * 0.6).max(0.01);
    let trunk = Transform::from_translation(Vec3::new(r.x, ground + trunk_h * 0.5, r.z)).with_scale(Vec3::new(trunk_r, trunk_h, trunk_r));
    (crown, trunk)
}

fn sync_rivals(
    mut commands: Commands,
    sim: Res<Sim>,
    ticked: Res<DayTicked>,
    mut assets: ResMut<RivalAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<&mut Transform, With<RivalVisual>>,
) {
    if !ticked.0 && !assets.first {
        return;
    }
    assets.first = false;
    let w = &sim.0;

    // Material colours: hue bucket x health bucket, tinted by season.
    let c = &w.climate;
    let t = c.season_progress();
    for h in 0..HUES {
        for hl in 0..HEALTH {
            let mut col = species_green((h as f32 + 0.5) / HUES as f32);
            col = match hl {
                0 => col,
                1 => mix(col, pal::LEAF_YELLOW, 0.45),
                _ => mix(col, pal::LEAF_DEAD, 0.7),
            };
            col = match c.season() {
                // Each hue turns its own autumn colour: some orange, some red.
                Season::Autumn => mix(col, if h % 3 == 1 { pal::AUTUMN_RED } else { pal::AUTUMN_ORANGE }, t * 0.6 * (h as f32 / HUES as f32 + 0.35)),
                Season::Winter => mix(col, pal::WINTER_CROWN, 0.35),
                Season::Spring => mix(col, pal::LEAF_YOUNG, (1.0 - t) * 0.25),
                Season::Summer => col,
            };
            if let Some(mut m) = materials.get_mut(&assets.crown_mats[h * HEALTH + hl]) {
                m.base_color = col;
            }
        }
    }

    let mut alive_ids = std::collections::HashSet::new();
    for r in w.rivals.iter().filter(|r| r.alive) {
        alive_ids.insert(r.id);
        let ground = w.soil.ground_height(r.x, r.z);
        let (ct, tt) = transforms(r, ground);
        let mat = assets.crown_mats[mat_index(r)].clone();
        match assets.shown.get(&r.id) {
            Some(&(ce, te)) => {
                if let Ok(mut t) = q.get_mut(ce) {
                    *t = ct;
                }
                if let Ok(mut t) = q.get_mut(te) {
                    *t = tt;
                }
                commands.entity(ce).insert(MeshMaterial3d(mat));
            }
            None => {
                let ce = commands.spawn((Mesh3d(assets.crown.clone()), MeshMaterial3d(mat), ct, RivalVisual(r.id))).id();
                let tm = if r.form == Form::Herb { assets.herb_stem.clone() } else { assets.bark.clone() };
                let te = commands.spawn((Mesh3d(assets.trunk.clone()), MeshMaterial3d(tm), tt, RivalVisual(r.id))).id();
                assets.shown.insert(r.id, (ce, te));
            }
        }
    }
    let gone: Vec<u32> = assets.shown.keys().filter(|id| !alive_ids.contains(id)).copied().collect();
    for id in gone {
        if let Some((ce, te)) = assets.shown.remove(&id) {
            commands.entity(ce).despawn();
            commands.entity(te).despawn();
        }
    }
}
