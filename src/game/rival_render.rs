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
    /// Crown shapes: broadleaf tree, conifer, shrub, herb (see `crown_kind`).
    crowns: [Handle<Mesh>; 4],
    trunk: Handle<Mesh>,
    crown_mats: Vec<Handle<StandardMaterial>>,
    bark: Handle<StandardMaterial>,
    herb_stem: Handle<StandardMaterial>,
    shown: HashMap<u32, (Entity, Entity)>,
    /// Dead trees left standing as bare grey snags for a while: trunk entity and the day it died.
    snags: HashMap<u32, (Entity, u32)>,
    snag: Handle<StandardMaterial>,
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
    for (_, (te, _)) in assets.snags.drain() {
        commands.entity(te).despawn();
    }
    assets.first = true;
}

fn setup_rival_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let crowns = [meshes.add(crown_mesh()), meshes.add(conifer_mesh()), meshes.add(shrub_mesh()), meshes.add(herb_mesh())];
    let trunk = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(6));
    let crown_mats = (0..2 * HUES * HEALTH)
        .map(|_| materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, ..default() }))
        .collect();
    let bark = materials.add(StandardMaterial { base_color: pal::BARK_OLD, perceptual_roughness: 1.0, ..default() });
    let herb_stem = materials.add(StandardMaterial { base_color: pal::STEM_GREEN, perceptual_roughness: 1.0, ..default() });
    let snag = materials.add(StandardMaterial { base_color: pal::SNAG, perceptual_roughness: 1.0, ..default() });
    commands.insert_resource(RivalAssets { crowns, trunk, crown_mats, bark, herb_stem, shown: HashMap::new(), snags: HashMap::new(), snag, first: true });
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

fn deciduous(r: &Rival) -> bool {
    r.deciduous()
}

/// How long a dead tree stands as a snag, in days.
const SNAG_DAYS: u32 = 240;

fn mat_index(r: &Rival) -> usize {
    let h = ((r.traits.hue * HUES as f32) as usize).min(HUES - 1);
    // Thirst shows before it does harm: a crown short of water already looks dull and yellowed.
    let look = r.health.min(r.water_status.clamp(0.0, 1.0) + 0.35);
    let hl = if look > 0.7 { 0 } else if look > 0.35 { 1 } else { 2 };
    (deciduous(r) as usize * HUES + h) * HEALTH + hl
}

/// How full a crown looks: deciduous crowns follow their real leaf area (bare in winter).
fn leafiness(r: &Rival) -> f32 {
    if deciduous(r) { r.foliage().clamp(0.15, 1.0) } else { 1.0 }
}

/// Which crown shape a rival gets: evergreen trees are conifers, other trees broadleaf;
/// shrubs are low mounds of small blobs, herbs a clump of strap leaves.
fn crown_kind(r: &Rival) -> usize {
    match r.form {
        Form::Tree if !deciduous(r) => 1,
        Form::Tree => 0,
        Form::Shrub => 2,
        Form::Herb => 3,
    }
}

/// Unit icosphere corners and faces, the base of the blob crowns.
fn ico_parts(subdiv: u32) -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let ico = Sphere::new(1.0).mesh().ico(subdiv).expect("icosphere");
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = ico.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return (Vec::new(), Vec::new());
    };
    let pts: Vec<Vec3> = ps.iter().map(|p| Vec3::from_array(*p)).collect();
    let tris: Vec<[usize; 3]> = match ico.indices() {
        Some(ix) => ix.iter().collect::<Vec<_>>().chunks(3).map(|c| [c[0], c[1], c[2]]).collect(),
        None => (0..pts.len() / 3).map(|k| [k * 3, k * 3 + 1, k * 3 + 2]).collect(),
    };
    (pts, tris)
}

/// Brightness for a crown face at height h (-1 bottom .. 1 top): darker underneath.
fn crown_light(h: f32, seed: u32) -> [f32; 4] {
    lin(shade(Color::WHITE, 0.70 + (h + 1.0) * 0.17 + hash01(seed, 9) * 0.08))
}

/// A conifer: four stacked, slightly drooping cones with ragged edges. Spans y -1..1, radius 1 at the bottom.
fn conifer_mesh() -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let sides = 9;
    let tiers = 4;
    for k in 0..tiers {
        let f = k as f32 / tiers as f32;
        let base_y = -1.0 + f * 1.55;
        let apex_y = base_y + 0.85 - f * 0.1;
        let rad = 1.0 - f * 0.68;
        let apex = Vec3::new(0.0, apex_y, 0.0);
        for s in 0..sides {
            let a0 = s as f32 / sides as f32 * std::f32::consts::TAU + k as f32 * 0.4;
            let a1 = (s + 1) as f32 / sides as f32 * std::f32::consts::TAU + k as f32 * 0.4;
            let r0 = rad * (0.85 + hash01((k * 31 + s) as u32, 4) * 0.25);
            let r1 = rad * (0.85 + hash01((k * 31 + (s + 1) % sides) as u32, 4) * 0.25);
            // The rim droops a little below the tier's base.
            let p0 = Vec3::new(a0.cos() * r0, base_y - 0.06, a0.sin() * r0);
            let p1 = Vec3::new(a1.cos() * r1, base_y - 0.06, a1.sin() * r1);
            let c_top = crown_light(apex_y, (k * 10 + s) as u32);
            let c_rim = crown_light(base_y - 0.3, (k * 10 + s) as u32);
            tri(&mut pos, &mut nor, &mut col, apex, p1, p0, c_top, c_rim, c_rim);
            // Underside, so the tier does not look hollow from below.
            let under = Vec3::new(0.0, base_y + 0.12, 0.0);
            let cu = crown_light(-1.0, (k * 10 + s) as u32);
            tri(&mut pos, &mut nor, &mut col, under, p0, p1, cu, cu, cu);
        }
    }
    build_mesh(pos, nor, col)
}

/// A shrub: a low mound of many small blobs. Unit size; the crown transform flattens it.
fn shrub_mesh() -> Mesh {
    let (pts, tris) = ico_parts(0);
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let mut blobs = vec![(Vec3::new(0.0, 0.0, 0.0), 0.62)];
    for k in 0..8 {
        let a = k as f32 / 8.0 * std::f32::consts::TAU + 0.3;
        let r = 0.55 + hash01(k, 2) * 0.12;
        blobs.push((Vec3::new(a.cos() * r, -0.25 + hash01(k, 3) * 0.35, a.sin() * r), 0.38 + hash01(k, 5) * 0.1));
    }
    for (b, (c, r)) in blobs.iter().enumerate() {
        for (f, t) in tris.iter().enumerate() {
            let p = [pts[t[0]], pts[t[1]], pts[t[2]]].map(|v| *c + v * *r);
            let cl = crown_light((p[0].y + p[1].y + p[2].y) / 3.0, (b * 100 + f) as u32);
            tri(&mut pos, &mut nor, &mut col, p[0], p[1], p[2], cl, cl, cl);
        }
    }
    build_mesh(pos, nor, col)
}

/// A herb: a clump of arching strap leaves rising from the base. Spans y -1..1.
fn herb_mesh() -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let n = 11;
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU + hash01(k, 1) * 0.5;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let tall = 0.7 + hash01(k, 2) * 0.3;
        let p0 = Vec3::new(0.0, -1.0, 0.0);
        let p1 = dir * 0.45 + Vec3::Y * (-1.0 + 1.6 * tall);
        let p2 = dir * (0.95 + hash01(k, 3) * 0.1) + Vec3::Y * (-1.0 + 1.2 * tall);
        let w = 0.16;
        let (cb, cm, ct) = (crown_light(-1.0, k), crown_light(0.2, k), crown_light(0.9, k));
        tri(&mut pos, &mut nor, &mut col, p0, p1 - side * w, p1 + side * w, cb, cm, cm);
        tri(&mut pos, &mut nor, &mut col, p1 - side * w, p2, p1 + side * w, cm, ct, cm);
    }
    build_mesh(pos, nor, col)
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
    let full = if deciduous(r) { leafy } else { (r.lai() / 3.0).clamp(0.35, 1.0) };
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
    gaea: Res<super::gaea::GaeaView>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut look: Local<bool>,
) {
    // Redraw whenever the simulated day moved on (by the clock or otherwise) or a world loaded.
    let day = sim.0.climate.day;
    let rf = gaea.rainforest;
    if rf != *look {
        // Swap what each crown shape looks like; every rival keeps its shape slot.
        *look = rf;
        let new = if rf {
            [super::rainforest::emergent_mesh(), super::rainforest::palm_mesh(), super::rainforest::tree_fern_mesh(), super::rainforest::big_leaf_mesh()]
        } else {
            [crown_mesh(), conifer_mesh(), shrub_mesh(), herb_mesh()]
        };
        for (h, m) in assets.crowns.clone().iter().zip(new) {
            if let Some(mut slot) = meshes.get_mut(h) {
                *slot = m;
            }
        }
        assets.first = true;
    }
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
                // The rainforest look is evergreen all year.
                let season = if rf { Season::Summer } else { c.season() };
                col = match season {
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
        let (ct, tt) = transforms(r, ground, if rf { 1.0 } else { leafiness(r) });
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
                let ce = commands.spawn((Mesh3d(assets.crowns[crown_kind(r)].clone()), MeshMaterial3d(mat), ct, RivalVisual(r.id))).id();
                let tm = if r.form == Form::Herb { assets.herb_stem.clone() } else { assets.bark.clone() };
                let te = commands.spawn((Mesh3d(assets.trunk.clone()), MeshMaterial3d(tm), tt, RivalVisual(r.id))).id();
                assets.shown.insert(r.id, (ce, te));
            }
        }
    }
    let gone: Vec<u32> = assets.shown.keys().filter(|id| !alive_ids.contains(id)).copied().collect();
    // Trees that die in a storm were blown over: they lie on the ground instead of standing.
    let storm = matches!(&w.hazards.current, Some(h) if h.kind == crate::sim::events::HazardKind::Storm && day <= h.start + h.days + 1);
    for id in gone {
        if let Some((ce, te)) = assets.shown.remove(&id) {
            commands.entity(ce).despawn();
            // A dead tree stands on as a bare grey snag, leaning a little, before it falls; smaller plants just go.
            let tall = q.get(te).map(|t| t.scale.y > 1.2).unwrap_or(false);
            if tall && !assets.first {
                let snag = assets.snag.clone();
                if let Ok(mut t) = q.get_mut(te) {
                    let lean = if storm { std::f32::consts::FRAC_PI_2 - 0.04 } else { 0.06 + pal::hash01(id, 7) * 0.08 };
                    let yaw = pal::hash01(id, 8) * std::f32::consts::TAU;
                    let foot = t.translation - Vec3::Y * t.scale.y * 0.5 + if storm { Vec3::Y * t.scale.x * 0.8 } else { Vec3::ZERO };
                    let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(lean);
                    t.rotation = rot;
                    t.translation = foot + rot * Vec3::Y * t.scale.y * 0.5;
                    t.scale.x *= 0.85;
                    t.scale.z *= 0.85;
                }
                commands.entity(te).insert(MeshMaterial3d(snag));
                assets.snags.insert(id, (te, day));
            } else {
                commands.entity(te).despawn();
            }
        }
    }
    // Snags fall and rot away after about two thirds of a year.
    let fallen: Vec<u32> = assets.snags.iter().filter(|(_, (_, d))| day.saturating_sub(*d) > SNAG_DAYS || day < *d).map(|(id, _)| *id).collect();
    for id in fallen {
        if let Some((te, _)) = assets.snags.remove(&id) {
            commands.entity(te).despawn();
        }
    }
}
