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
    let crown_mats = (0..2 * HUES * HEALTH)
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

/// Twigs of a deciduous crown in winter.
const BARE: Color = Color::srgb(0.40, 0.36, 0.33);

/// Plants whose leaves live less than this many days drop them for winter (drawn bare).
const DECIDUOUS_BELOW: f32 = 300.0;

fn deciduous(r: &Rival) -> bool {
    r.traits.leaf_life < DECIDUOUS_BELOW
}

fn mat_index(r: &Rival) -> usize {
    let h = ((r.traits.hue * HUES as f32) as usize).min(HUES - 1);
    let hl = if r.health > 0.7 { 0 } else if r.health > 0.35 { 1 } else { 2 };
    (deciduous(r) as usize * HUES + h) * HEALTH + hl
}

/// How full a deciduous crown looks through the year: 1 in summer, thin in late autumn,
/// a small twiggy ball in winter, leafing out in spring.
fn leafiness(r: &Rival, season: Season, t: f32) -> f32 {
    if !deciduous(r) {
        return 1.0;
    }
    match season {
        Season::Summer => 1.0,
        Season::Autumn => 1.0 - 0.85 * ((t - 0.5) * 2.0).clamp(0.0, 1.0),
        Season::Winter => 0.15,
        Season::Spring => 0.15 + 0.85 * (t * 2.0).min(1.0),
    }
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

fn transforms(r: &Rival, ground: f32, leafy: f32) -> (Transform, Transform) {
    let depth = r.crown_depth().max(0.02);
    let crown_c = Vec3::new(r.x, ground + r.height - depth * 0.5, r.z);
    // Crown fullness follows leaf area: a thin crown is drawn smaller.
    let full = (r.lai() / 3.0).clamp(0.35, 1.0) * leafy;
    let depth = depth * leafy.sqrt().max(0.5);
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
    mut drawn_day: Local<Option<u32>>,
) {
    // Redraw whenever the simulated day moved on (by the clock or otherwise) or a world loaded.
    let day = sim.0.climate.day;
    if !ticked.0 && !assets.first && *drawn_day == Some(day) {
        return;
    }
    *drawn_day = Some(day);
    assets.first = false;
    let w = &sim.0;

    // Material colours: leaf habit x hue bucket x health bucket, tinted by season. Deciduous
    // crowns colour in autumn and stand bare in winter; evergreen ones only darken a little.
    let c = &w.climate;
    let t = c.season_progress();
    for d in 0..2 {
        for h in 0..HUES {
            for hl in 0..HEALTH {
                let mut col = species_green((h as f32 + 0.5) / HUES as f32);
                col = match hl {
                    0 => col,
                    1 => mix(col, pal::LEAF_YELLOW, 0.45),
                    _ => mix(col, pal::LEAF_DEAD, 0.7),
                };
                let deciduous = d == 1;
                col = match c.season() {
                    Season::Autumn if deciduous => mix(col, Color::srgb(0.85, 0.42, 0.12), (t * 1.2).min(1.0) * (0.55 + 0.45 * h as f32 / HUES as f32)),
                    Season::Autumn => mix(col, Color::srgb(0.20, 0.32, 0.18), t * 0.25),
                    Season::Winter if deciduous => BARE,
                    Season::Winter => mix(col, Color::srgb(0.20, 0.30, 0.20), 0.35),
                    Season::Spring if deciduous => mix(Color::srgb(0.62, 0.80, 0.35), col, (t * 1.5).min(1.0)),
                    Season::Spring => mix(col, Color::srgb(0.55, 0.75, 0.30), (1.0 - t) * 0.25),
                    Season::Summer => col,
                };
                if let Some(mut m) = materials.get_mut(&assets.crown_mats[(d * HUES + h) * HEALTH + hl]) {
                    m.base_color = col;
                }
            }
        }
    }

    let mut alive_ids = std::collections::HashSet::new();
    for r in w.rivals.iter().filter(|r| r.alive) {
        alive_ids.insert(r.id);
        let ground = w.soil.ground_height(r.x, r.z);
        let (ct, tt) = transforms(r, ground, leafiness(r, c.season(), t));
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
