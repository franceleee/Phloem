//! Rivals drawn cheaply: every rival shares a few meshes and a small set of materials,
//! so hundreds of them batch into a handful of draw calls.

use super::palette::{self as pal, hash01, mix};
use super::plant_render::species_green;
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
    /// Crown shapes: broadleaf tree, conifer, shrub, herb (see `crown_kind`), VARIANTS styles each.
    crowns: Vec<Handle<Mesh>>,
    /// Branching trunks for broadleaf trees, conifers and shrubs, VARIANTS styles each (herbs use `trunk`).
    trunks: Vec<Handle<Mesh>>,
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
    let crowns = temperate_crowns().into_iter().map(|m| meshes.add(m)).collect();
    let trunks = temperate_trunks().into_iter().map(|m| meshes.add(m)).collect();
    let trunk = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(6));
    let crown_mats = (0..2 * HUES * HEALTH)
        .map(|_| materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, ..default() }))
        .collect();
    let bark = materials.add(StandardMaterial { base_color: pal::BARK_OLD, perceptual_roughness: 1.0, ..default() });
    let herb_stem = materials.add(StandardMaterial { base_color: pal::STEM_GREEN, perceptual_roughness: 1.0, ..default() });
    let snag = materials.add(StandardMaterial { base_color: pal::SNAG, perceptual_roughness: 1.0, ..default() });
    commands.insert_resource(RivalAssets { crowns, trunks, trunk, crown_mats, bark, herb_stem, shown: HashMap::new(), snags: HashMap::new(), snag, first: true });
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
    if deciduous(r) { r.foliage().clamp(0.0, 1.0) } else { 1.0 }
}

/// Below this share of its summer leaves a deciduous crown is not drawn: the tree stands bare,
/// only trunk and limbs (they keep about 2% through winter).
const BARE_BELOW: f32 = 0.06;

/// Crown width factor for a deciduous crown: 0 (hidden) when nearly leafless.
fn deciduous_crown_width(leafy: f32) -> f32 {
    if leafy < BARE_BELOW { 0.0 } else { leafy.sqrt() }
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

use super::tree_shapes::{self as shapes, VARIANTS};

/// Which of the styles of its kind a plant gets (fixed by its id).
fn variant(r: &Rival) -> usize {
    ((hash01(r.id, 31) * VARIANTS as f32) as usize).min(VARIANTS - 1)
}

fn temperate_crowns() -> Vec<Mesh> {
    let mut v = Vec::new();
    for f in [shapes::broadleaf_crown as fn(usize) -> Mesh, shapes::conifer_crown, shapes::shrub_crown, shapes::herb_crown] {
        v.extend((0..VARIANTS).map(f));
    }
    v
}

fn temperate_trunks() -> Vec<Mesh> {
    let mut v = Vec::new();
    for f in [shapes::broadleaf_trunk as fn(usize) -> Mesh, shapes::conifer_trunk, shapes::shrub_stems] {
        v.extend((0..VARIANTS).map(f));
    }
    v
}

/// The rainforest look: canopy giants, palms, tree ferns and big-leaved herbs.
fn rainforest_crowns() -> Vec<Mesh> {
    let mut v = Vec::new();
    for f in [super::rainforest::emergent_mesh as fn() -> Mesh, super::rainforest::palm_mesh, super::rainforest::tree_fern_mesh, super::rainforest::big_leaf_mesh] {
        v.extend((0..VARIANTS).map(|_| f()));
    }
    v
}

fn rainforest_trunks() -> Vec<Mesh> {
    let mut v = Vec::new();
    for f in [shapes::buttress_trunk as fn(usize) -> Mesh, shapes::palm_trunk, shapes::fern_trunk] {
        v.extend((0..VARIANTS).map(f));
    }
    v
}

fn transforms(r: &Rival, ground: f32, leafy: f32) -> (Transform, Transform) {
    let depth = r.crown_depth().max(0.02);
    let crown_c = Vec3::new(r.x, ground + r.height - depth * 0.5, r.z);
    // Crown fullness follows leaf area: a thin crown is drawn smaller.
    let width = if deciduous(r) { deciduous_crown_width(leafy) } else { (r.lai() / 3.0).clamp(0.35, 1.0).sqrt() };
    let depth = depth * leafy.sqrt().max(0.5);
    let crown = if width == 0.0 {
        Transform::from_translation(crown_c).with_scale(Vec3::ZERO)
    } else {
        Transform::from_translation(crown_c).with_scale(Vec3::new(r.crown_r * width, depth * 0.5, r.crown_r * width))
    };
    let trunk_r = match r.form {
        Form::Tree => 0.03 + 0.022 * r.height,
        Form::Shrub => 0.015 + 0.01 * r.height,
        Form::Herb => 0.004,
    };
    let trunk_h = (r.height - depth * 0.6).max(0.01);
    // Each plant turned its own way, so shared shapes never line up.
    let yaw = Quat::from_rotation_y(hash01(r.id, 33) * std::f32::consts::TAU);
    let crown = crown.with_rotation(yaw);
    let at = Vec3::new(r.x, ground + trunk_h * 0.5, r.z);
    let trunk = if crown_kind(r) < 3 {
        // Branching trunks are modelled in proportion: scale them evenly by the bole height.
        Transform::from_translation(at).with_scale(Vec3::splat(trunk_h)).with_rotation(yaw)
    } else {
        Transform::from_translation(at).with_scale(Vec3::new(trunk_r, trunk_h, trunk_r))
    };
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
        let (new_crowns, new_trunks) = if rf { (rainforest_crowns(), rainforest_trunks()) } else { (temperate_crowns(), temperate_trunks()) };
        for (h, m) in assets.crowns.clone().iter().zip(new_crowns).chain(assets.trunks.clone().iter().zip(new_trunks)) {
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
                // Rainforest: drought-deciduous crowns yellow and drop in the dry season and
                // flush pale when the rains return; evergreen ones only dull a little.
                col = match c.season() {
                    Season::Dry if deciduous => mix(col, pal::RF_DRY_CROWN, (t * 2.5).min(1.0)),
                    Season::Dry => mix(col, pal::LEAF_DRY, 0.15 + 0.15 * t),
                    Season::Wet if deciduous => mix(pal::RF_FLUSH, col, (t * 5.0).min(1.0)),
                    Season::Wet => col,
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
        let (ct, tt) = transforms(r, ground, leafiness(r));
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
                let (kind, var) = (crown_kind(r), variant(r));
                let ce = commands.spawn((Mesh3d(assets.crowns[kind * VARIANTS + var].clone()), MeshMaterial3d(mat), ct, RivalVisual(r.id))).id();
                let tm = if r.form == Form::Herb { assets.herb_stem.clone() } else { assets.bark.clone() };
                let tmesh = if kind < 3 { assets.trunks[kind * VARIANTS + var].clone() } else { assets.trunk.clone() };
                let te = commands.spawn((Mesh3d(tmesh), MeshMaterial3d(tm), tt, RivalVisual(r.id))).id();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winter_crowns_are_bare() {
        // Winter keeps about 2% of the leaves: no crown, only trunk and limbs.
        assert_eq!(deciduous_crown_width(0.02), 0.0);
        assert_eq!(deciduous_crown_width(0.0), 0.0);
        // Leafing out in spring the crown comes back and grows with the leaves.
        assert!(deciduous_crown_width(0.1) > 0.0);
        assert!(deciduous_crown_width(0.5) < deciduous_crown_width(1.0));
        assert_eq!(deciduous_crown_width(1.0), 1.0);
    }
}
