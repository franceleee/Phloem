//! Rivals drawn cheaply: every rival shares a few meshes and a small set of materials,
//! so hundreds of them batch into a handful of draw calls.

use super::palette::{self as pal, hash01, mix};
use super::plant_render::species_green;
use super::{DayTicked, Sim};
use crate::sim::climate::Season;
use crate::sim::rival::Rival;
use crate::sim::structure::GrowthForm;
use bevy::prelude::*;
use std::collections::HashMap;

pub struct RivalRenderPlugin;

impl Plugin for RivalRenderPlugin {
    fn build(&self, app: &mut App) {
        // Paused while the 3D multi-part flora renderer draws the neighbours instead (see flora_render.rs).
        let classic = || not(super::flora_render::flora_active);
        app.add_systems(Startup, setup_rival_assets).add_systems(Update, (regen_rivals, sync_rivals.after(regen_rivals).run_if(classic()), cutaway.after(sync_rivals).run_if(classic()), sway_crowns.run_if(classic())));
    }
}

const HUES: usize = 8;
const HEALTH: usize = 4;

#[derive(Resource)]
struct RivalAssets {
    /// Crown shapes: broadleaf tree, conifer, shrub, herb (see `crown_kind`), VARIANTS styles each.
    crowns: Vec<Handle<Mesh>>,
    /// Branching trunks for broadleaf trees, conifers and shrubs, VARIANTS styles each (herbs use `trunk`).
    trunks: Vec<Handle<Mesh>>,
    trunk: Handle<Mesh>,
    crown_mats: Vec<Handle<StandardMaterial>>,
    /// Bark furred with a little moss, and with a lot (old trees): see `bark_for`.
    barks: Vec<Handle<StandardMaterial>>,
    herb_stem: Handle<StandardMaterial>,
    /// Fruit clusters on crowns of plants that seeded this year (one shared mesh and material).
    fruit_mesh: Handle<Mesh>,
    fruit_mat: Handle<StandardMaterial>,
    fruit: HashMap<u32, Entity>,
    /// Crown entity, trunk entity and the mesh slot (kind * VARIANTS + style) they show.
    shown: HashMap<u32, (Entity, Entity, usize)>,
    /// Dead trees left standing as bare grey snags for a while: trunk entity and the day it died.
    snags: HashMap<u32, (Entity, u32)>,
    snag: Handle<StandardMaterial>,
    rf_snag: Handle<StandardMaterial>,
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
    for (_, (ce, te, _)) in assets.shown.drain() {
        commands.entity(ce).despawn();
        commands.entity(te).despawn();
    }
    for (_, (te, _)) in assets.snags.drain() {
        commands.entity(te).despawn();
    }
    assets.first = true;
}

fn setup_rival_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let bark_tex = super::textures::load(&mut images, "bark", super::textures::BARK);
    let leaves_tex = super::textures::load(&mut images, "leaves", super::textures::LEAVES);
    let moss_tex = super::textures::load(&mut images, "moss", super::textures::MOSS);
    let lichen_tex = super::textures::load(&mut images, "lichen", super::textures::LICHEN);
    let crowns = temperate_crowns().into_iter().map(|m| meshes.add(m)).collect();
    let trunks = temperate_trunks().into_iter().map(|m| meshes.add(m)).collect();
    let trunk = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(6));
    let crown_mats = (0..2 * HUES * HEALTH)
        // Both faces drawn: palm and fern fronds, lianas and herb leaves are single sheets that
        // would vanish when seen from their back.
        .map(|_| materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: leaves_tex.clone(), alpha_mode: AlphaMode::Mask(0.5), perceptual_roughness: 0.9, double_sided: true, cull_mode: None, ..default() }))
        .collect();
    let bark = materials.add(StandardMaterial { base_color: pal::BARK_OLD, base_color_texture: bark_tex.clone(), perceptual_roughness: 1.0, ..default() });
    // Mossy trunks wear the moss texture, lichen-crusted ones the lichen texture.
    let mut covered = |c: Color, tex: &Option<Handle<Image>>| materials.add(StandardMaterial { base_color: c, base_color_texture: tex.clone(), perceptual_roughness: 1.0, ..default() });
    let barks = vec![bark.clone(), covered(pal::BARK_MOSSY, &moss_tex), covered(pal::BARK_MOSSY_THICK, &moss_tex), covered(pal::BARK_LICHEN, &lichen_tex)];
    let herb_stem = materials.add(StandardMaterial { base_color: pal::STEM_GREEN, perceptual_roughness: 1.0, ..default() });
    let snag = materials.add(StandardMaterial { base_color: pal::SNAG, perceptual_roughness: 1.0, ..default() });
    let rf_snag = materials.add(StandardMaterial { base_color: pal::RF_SNAG, perceptual_roughness: 1.0, ..default() });
    let fruit_mesh = meshes.add(shapes::fruit_cluster());
    let fruit_mat = materials.add(StandardMaterial { base_color: pal::FRUIT_RIPE, perceptual_roughness: 0.6, ..default() });
    commands.insert_resource(RivalAssets { crowns, trunks, trunk, crown_mats, barks, herb_stem, fruit_mesh, fruit_mat, fruit: HashMap::new(), shown: HashMap::new(), snags: HashMap::new(), snag, rf_snag, first: true });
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
        let Some(&(ce, te, _)) = assets.shown.get(&r.id) else { continue };
        let ground = w.soil.ground_height(r.x, r.z);
        let c = Vec3::new(r.x, ground + r.height - r.crown_depth() * 0.5, r.z);
        let rel = c - focus;
        let along = rel.dot(back);
        // Distance from the crown centre to the sight line through the focus.
        let perp = (rel - back * along).length();
        // In the Below layer, plants on the cut-away side are hidden with the ground they stand on.
        let blocking = (along > 0.0 && perp < r.crown_r + rig.view_height * 0.18) || cut.removes(Vec3::new(r.x, 0.0, r.z));
        let v = if blocking { Visibility::Hidden } else { Visibility::Inherited };
        for e in [ce, te].into_iter().chain(assets.fruit.get(&r.id).copied()) {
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
/// In the rainforest dead wood rots fast: a snag stands about two months.
const RF_SNAG_DAYS: u32 = 60;

fn mat_index(r: &Rival) -> usize {
    let h = ((r.traits.hue * HUES as f32) as usize).min(HUES - 1);
    // Thirst shows before it does harm: a crown short of water already looks dull and yellowed.
    let look = r.health.min(r.water_status.clamp(0.0, 1.0) + 0.35);
    let hl = if look > 0.7 {
        // A healthy crown short of nitrogen is pale rather than yellow.
        if r.n_status() < STARVED_BELOW { 3 } else { 0 }
    } else if look > 0.35 {
        1
    } else {
        2
    };
    (deciduous(r) as usize * HUES + h) * HEALTH + hl
}

/// Woodland plants set seed from day 230 of the year; before that, last year's flag is stale.
fn day_of_year_before_seed(c: &crate::sim::climate::Climate) -> bool {
    c.day_of_year() < 235
}

/// Below this nitrogen status (0..1) a crown is drawn pale.
const STARVED_BELOW: f32 = 0.45;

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

/// Which crown shape a rival gets. Woodland: evergreen trees are conifers, other trees broadleaf;
/// shrubs are low mounds of small blobs, herbs a clump of strap leaves. Rainforest (`rf`): most
/// tree species are dipterocarps (kind 0), evergreen or not; about one in six is a palm (kind 1);
/// shrubs are tree ferns and herbs big-leaved clumps.
fn crown_kind(r: &Rival, rf: bool) -> usize {
    if seedling(r) {
        return SEEDLING_KIND;
    }
    if r.body.growth_form == GrowthForm::SingleCrown {
        return 1;
    }
    if r.body.is_tall() {
        if rf { palm_species(r) as usize } else if !deciduous(r) { 1 } else { 0 }
    } else if !r.body.is_low() {
        2
    } else {
        3
    }
}

/// Crown kind of a seedling: a few young leaves on a hair-thin stem, whatever it will grow into.
const SEEDLING_KIND: usize = 4;

/// New rivals keep the seedling look for their first six months, whatever their growth form.
const SEEDLING_DAYS: f32 = 180.0;

/// Whether an age in days still gets the seedling look (also used by the paper life-stage cards).
pub(super) fn seedling_age(age_days: f32) -> bool {
    age_days < SEEDLING_DAYS
}

fn seedling(r: &Rival) -> bool {
    seedling_age(r.age)
}

/// Share of rainforest tree species drawn as palms; the rest are dipterocarps.
const PALM_SHARE: f32 = 1.0 / 6.0;

/// Whether a rainforest tree's species is a palm (fixed by the species, so a species looks alike).
fn palm_species(r: &Rival) -> bool {
    hash01(r.species, 41) < PALM_SHARE
}

/// Below this height a dipterocarp wears the young, narrow crown (style 3).
const YOUNG_DIPTEROCARP: f32 = 6.0;

/// Drawn crown depth of a dipterocarp, as a share of its crown radius: a broad, shallow crown on a
/// long clean bole. Only the drawing; the light the tree casts is unchanged.
const DIPTEROCARP_DEPTH: f32 = 0.9;

fn dipterocarp(r: &Rival, rf: bool) -> bool {
    rf && r.body.is_tall() && r.body.growth_form != GrowthForm::SingleCrown && !palm_species(r)
}

use super::tree_shapes::{self as shapes, VARIANTS};

/// Which of the styles of its kind a plant gets (fixed by its id).
/// Rainforest dipterocarps: the young style until grown, then one of the three grown ones.
fn variant(r: &Rival, rf: bool) -> usize {
    if seedling(r) {
        return ((hash01(r.id, 31) * VARIANTS as f32) as usize).min(VARIANTS - 1);
    }
    if dipterocarp(r, rf) {
        return if r.height < YOUNG_DIPTEROCARP { 3 } else { ((hash01(r.id, 31) * 3.0) as usize).min(2) };
    }
    ((hash01(r.id, 31) * VARIANTS as f32) as usize).min(VARIANTS - 1)
}

/// The mesh slot (crown kind and style) a rival is drawn with.
fn slot(r: &Rival, rf: bool) -> usize {
    crown_kind(r, rf) * VARIANTS + variant(r, rf)
}

/// Bark texture repeats per mesh unit on trunks.
const BARK_UV: f32 = 6.0;

/// Leafy crowns (broadleaf, shrub, dipterocarp) are built of paper-leaf cards that carry their own
/// texture coordinates; conifers, palms, ferns, herbs and seedlings have none and keep plain colours.
fn temperate_crowns() -> Vec<Mesh> {
    let mut v = Vec::new();
    for f in [shapes::broadleaf_crown as fn(usize) -> Mesh, shapes::conifer_crown, shapes::shrub_crown, shapes::herb_crown] {
        v.extend((0..VARIANTS).map(f));
    }
    v.extend((0..VARIANTS).map(shapes::seedling_crown));
    v
}

fn temperate_trunks() -> Vec<Mesh> {
    let mut v = Vec::new();
    for f in [shapes::broadleaf_trunk as fn(usize) -> Mesh, shapes::conifer_trunk, shapes::shrub_stems] {
        v.extend((0..VARIANTS).map(|i| super::textures::planar_uvs(super::scene::smooth(f(i), 60.0), BARK_UV)));
    }
    v
}

/// The rainforest look: dipterocarps (four styles), palms, tree ferns and big-leaved herbs.
fn rainforest_crowns() -> Vec<Mesh> {
    let mut v: Vec<Mesh> = (0..VARIANTS).map(super::rainforest::dipterocarp_mesh).collect();
    for f in [super::rainforest::palm_mesh as fn(usize) -> Mesh, super::rainforest::tree_fern_mesh, super::rainforest::big_leaf_mesh] {
        v.extend((0..VARIANTS).map(f));
    }
    v.extend((0..VARIANTS).map(shapes::seedling_crown));
    v
}

fn rainforest_trunks() -> Vec<Mesh> {
    let mut v = Vec::new();
    for f in [shapes::buttress_trunk as fn(usize) -> Mesh, shapes::palm_trunk, shapes::fern_trunk] {
        v.extend((0..VARIANTS).map(|i| super::textures::planar_uvs(super::scene::smooth(f(i), 60.0), BARK_UV)));
    }
    v
}

fn transforms(r: &Rival, ground: f32, leafy: f32, rf: bool) -> (Transform, Transform) {
    let depth = r.crown_depth().max(0.02);
    let depth = if dipterocarp(r, rf) { depth.min(r.crown_r * DIPTEROCARP_DEPTH).max(0.02) } else { depth };
    let crown_c = Vec3::new(r.x, ground + r.height - depth * 0.5, r.z);
    // Crown fullness follows leaf area: a thin crown is drawn smaller.
    let width = if deciduous(r) { deciduous_crown_width(leafy) } else { (r.lai() / 3.0).clamp(0.35, 1.0).sqrt() };
    // A crown starved of light is thin and small; one in full light is drawn full.
    let width = width * (0.8 + 0.2 * r.light.clamp(0.0, 1.0).sqrt());
    let depth = depth * leafy.sqrt().max(0.5);
    let crown = if width == 0.0 {
        Transform::from_translation(crown_c).with_scale(Vec3::ZERO)
    } else {
        Transform::from_translation(crown_c).with_scale(Vec3::new(r.crown_r * width, depth * 0.5, r.crown_r * width))
    };
    let trunk_r = if seedling(r) || r.body.is_low() {
        0.004
    } else if r.body.is_tall() {
        0.03 + 0.022 * r.height
    } else {
        0.015 + 0.01 * r.height
    };
    let trunk_h = (r.height - depth * 0.6).max(0.01);
    // Each plant turned its own way, so shared shapes never line up.
    let yaw = Quat::from_rotation_y(hash01(r.id, 33) * std::f32::consts::TAU);
    let crown = crown.with_rotation(yaw);
    let at = Vec3::new(r.x, ground + trunk_h * 0.5, r.z);
    let trunk = if crown_kind(r, rf) < 3 {
        // Branching trunks are modelled in proportion: scale them evenly by the bole height.
        Transform::from_translation(at).with_scale(Vec3::splat(trunk_h)).with_rotation(yaw)
    } else {
        Transform::from_translation(at).with_scale(Vec3::new(trunk_r, trunk_h, trunk_r))
    };
    (crown, trunk)
}

/// A crown that sways: its resting turn (the rival's yaw) and a phase so neighbours move apart.
#[derive(Component)]
struct Crown {
    yaw: f32,
    phase: f32,
}

/// Crowns move in the breeze every frame (the simulation only changes them once a day), harder
/// on cloudy days and hard in a storm. Real time, so they keep moving while the game is paused.
fn sway_crowns(time: Res<Time<Real>>, sim: Res<Sim>, mut q: Query<(&mut Transform, &Crown)>) {
    let storm = super::ambience::storm_now(&sim);
    let t = time.elapsed_secs() * (0.8 + storm);
    let amp = 0.012 + sim.0.climate.cloud * 0.02 + storm * 0.12;
    let axis = Vec3::new(0.6, 0.0, -0.8).normalize();
    for (mut tf, c) in &mut q {
        let w = (t * 0.9 + c.phase).sin() * 0.7 + (t * 1.7 + c.phase * 1.3).sin() * 0.3;
        tf.rotation = Quat::from_axis_angle(axis, w * amp) * Quat::from_rotation_y(c.yaw);
    }
}

/// Bark: old trees (3 and 8 years) grow moss, more of it in the rainforest; a fixed share of
/// each species stays clean, and old woodland ones may wear lichen instead. Herbs have green stems.
fn bark_for(r: &Rival, rf: bool, a: &RivalAssets) -> Handle<StandardMaterial> {
    if r.body.is_low() {
        return a.herb_stem.clone();
    }
    let years = r.age / 365.0;
    let mossy = hash01(r.id, 51) < if rf { 0.9 } else { 0.5 };
    // Woodland trunks without moss that reach five years grow pale lichen instead (about half).
    if !mossy && !rf && years >= 5.0 && hash01(r.id, 53) < 0.5 {
        return a.barks[3].clone();
    }
    let i = if !mossy || years < 3.0 { 0 } else if years < 8.0 { 1 } else { 2 };
    a.barks[i].clone()
}

/// A dead tree's trunk, from how it stood alive: standing on as a snag, leaning a little, or
/// after a storm lying on the ground. Branching trunks are scaled evenly by the bole height, so
/// their real radius is `BOLE_R` times that; plain stems are scaled by their radius.
fn snag_pose(mut t: Transform, id: u32, storm: bool) -> Transform {
    let lean = if storm { std::f32::consts::FRAC_PI_2 - 0.04 } else { 0.06 + pal::hash01(id, 7) * 0.08 };
    let yaw = pal::hash01(id, 8) * std::f32::consts::TAU;
    let even = (t.scale.x - t.scale.y).abs() < 1e-4;
    let radius = if even { t.scale.x * shapes::BOLE_R } else { t.scale.x };
    let foot = t.translation - Vec3::Y * t.scale.y * 0.5 + if storm { Vec3::Y * radius } else { Vec3::ZERO };
    let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(lean);
    t.rotation = rot;
    t.translation = foot + rot * Vec3::Y * t.scale.y * 0.5;
    t.scale.x *= 0.85;
    t.scale.z *= 0.85;
    t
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
    mut nipped: Local<Option<u32>>,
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
    // A frost that nips young leaves (the night low the rivals' own leaf loss reacts to) leaves
    // growing crowns browned for about two weeks.
    if matches!(c.season(), Season::Spring | Season::Summer) && c.temp_min < -2.5 && !rf {
        *nipped = Some(day);
    }
    let scar = match *nipped {
        Some(d) if day >= d && day - d < 14 => 0.5 * (1.0 - (day - d) as f32 / 14.0),
        _ => 0.0,
    };
    for d in 0..2 {
        for h in 0..HUES {
            for hl in 0..HEALTH {
                let mut col = species_green((h as f32 + 0.5) / HUES as f32);
                col = match hl {
                    0 => col,
                    1 => mix(col, pal::LEAF_YELLOW, 0.45),
                    2 => mix(col, pal::LEAF_DEAD, 0.7),
                    _ => mix(col, pal::LEAF_STARVED, 0.65),
                };
                let deciduous = d == 1;
                // Rainforest: drought-deciduous crowns yellow and drop in the dry season and
                // flush pale when the rains return; evergreen ones only dull a little.
                col = match c.season() {
                    Season::Dry if deciduous => mix(col, pal::RF_DRY_CROWN, (t * 2.5).min(1.0)),
                    Season::Dry => mix(col, pal::LEAF_DRY, 0.25 + 0.25 * t),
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
                if deciduous && scar > 0.0 {
                    col = mix(col, pal::LEAF_DEAD, scar);
                }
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
        let (ct, tt) = transforms(r, ground, leafiness(r), rf);
        let want = slot(r, rf);
        let mat = assets.crown_mats[mat_index(r)].clone();
        match assets.shown.get(&r.id) {
            Some(&(ce, te, had)) => {
                if let Ok(mut t) = q.get_mut(ce) {
                    *t = ct;
                }
                if let Ok(mut t) = q.get_mut(te) {
                    *t = tt;
                }
                commands.entity(ce).insert(MeshMaterial3d(mat));
                if !r.body.is_low() {
                    commands.entity(te).insert(MeshMaterial3d(bark_for(r, rf, &assets)));
                }
                // A young dipterocarp grown into the canopy, or the look switched: new shapes.
                if had != want {
                    let (kind, var) = (want / VARIANTS, want % VARIANTS);
                    commands.entity(ce).insert(Mesh3d(assets.crowns[want].clone()));
                    let tmesh = if kind < 3 { assets.trunks[kind * VARIANTS + var].clone() } else { assets.trunk.clone() };
                    commands.entity(te).insert(Mesh3d(tmesh));
                    assets.shown.insert(r.id, (ce, te, want));
                }
            }
            None => {
                let (kind, var) = (want / VARIANTS, want % VARIANTS);
                let crown = Crown { yaw: hash01(r.id, 33) * std::f32::consts::TAU, phase: hash01(r.id, 35) * std::f32::consts::TAU };
                let ce = commands.spawn((Mesh3d(assets.crowns[want].clone()), MeshMaterial3d(mat), ct, RivalVisual(r.id), crown)).id();
                let tm = bark_for(r, rf, &assets);
                let tmesh = if kind < 3 { assets.trunks[kind * VARIANTS + var].clone() } else { assets.trunk.clone() };
                let te = commands.spawn((Mesh3d(tmesh), MeshMaterial3d(tm), tt, RivalVisual(r.id))).id();
                assets.shown.insert(r.id, (ce, te, want));
            }
        }
    }
    // Fruit: plants that seeded this year carry it from late summer on (autumn in the woodland, the
    // wet season in the rainforest); it ripens green to red. Gone in winter and next spring.
    let ripe = match c.season() {
        Season::Summer => Some(t),
        Season::Autumn | Season::Wet | Season::Dry => Some(1.0),
        _ => None,
    };
    if let (Some(m), Some(rp)) = (materials.get_mut(&assets.fruit_mat), ripe) {
        m.into_inner().base_color = mix(pal::FRUIT_UNRIPE, pal::FRUIT_RIPE, rp);
    }
    let year = c.year();
    let mut fruiting = std::collections::HashSet::new();
    for r in w.rivals.iter().filter(|r| r.alive) {
        let (Some(_), Some(&(ce, _, _))) = (ripe, assets.shown.get(&r.id)) else { continue };
        let leafy = if deciduous(r) { r.foliage() } else { 1.0 };
        // Rainforest shrubs are tree ferns: they make spores, not fruit.
        if r.seeded_year != year || r.body.is_low() || (rf && !r.body.is_tall()) || seedling(r) || leafy < 0.5 || (!rf && day_of_year_before_seed(c)) {
            continue;
        }
        fruiting.insert(r.id);
        let Ok(crown) = q.get(ce).copied() else { continue };
        let tf = Transform::from_translation(crown.translation).with_scale(Vec3::splat(crown.scale.x)).with_rotation(crown.rotation);
        match assets.fruit.get(&r.id) {
            Some(&fe) => {
                if let Ok(mut t) = q.get_mut(fe) {
                    t.translation = tf.translation;
                    t.scale = tf.scale;
                }
            }
            None => {
                let cr = Crown { yaw: hash01(r.id, 33) * std::f32::consts::TAU, phase: hash01(r.id, 35) * std::f32::consts::TAU };
                let fe = commands.spawn((Mesh3d(assets.fruit_mesh.clone()), MeshMaterial3d(assets.fruit_mat.clone()), tf, RivalVisual(r.id), cr)).id();
                assets.fruit.insert(r.id, fe);
            }
        }
    }
    let stale: Vec<u32> = assets.fruit.keys().filter(|id| !fruiting.contains(id)).copied().collect();
    for id in stale {
        if let Some(fe) = assets.fruit.remove(&id) {
            commands.entity(fe).despawn();
        }
    }
    let gone: Vec<u32> = assets.shown.keys().filter(|id| !alive_ids.contains(id)).copied().collect();
    // Trees that die in a storm were blown over: they lie on the ground instead of standing.
    let storm = matches!(&w.hazards.current, Some(h) if h.kind == crate::sim::events::HazardKind::Storm && day <= h.start + h.days + 1);
    for id in gone {
        if let Some((ce, te, _)) = assets.shown.remove(&id) {
            commands.entity(ce).despawn();
            // A dead tree stands on as a bare grey snag, leaning a little, before it falls; smaller plants just go.
            let tall = q.get(te).map(|t| t.scale.y > 1.2).unwrap_or(false);
            if tall && !assets.first {
                let snag = if rf { assets.rf_snag.clone() } else { assets.snag.clone() };
                if let Ok(mut t) = q.get_mut(te) {
                    *t = snag_pose(*t, id, storm);
                }
                commands.entity(te).insert(MeshMaterial3d(snag));
                assets.snags.insert(id, (te, day));
            } else {
                commands.entity(te).despawn();
            }
        }
    }
    // Snags fall and rot away after about two thirds of a year.
    // In the rainforest they go within about two months.
    let snag_days = if rf { RF_SNAG_DAYS } else { SNAG_DAYS };
    let fallen: Vec<u32> = assets.snags.iter().filter(|(_, (_, d))| day.saturating_sub(*d) > snag_days || day < *d).map(|(id, _)| *id).collect();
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
    fn storm_log_lies_on_the_ground() {
        // A 10 m branching trunk (scaled evenly) and a thin herb-like stem, both standing on y = 0.
        for t in [Transform::from_xyz(3.0, 5.0, 2.0).with_scale(Vec3::splat(10.0)), Transform::from_xyz(0.0, 1.0, 0.0).with_scale(Vec3::new(0.05, 2.0, 0.05))] {
            for id in 0..20 {
                let log = snag_pose(t, id, true);
                let axis = log.rotation * Vec3::Y;
                assert!(axis.y.abs() < 0.1, "a storm log lies flat");
                let radius = if t.scale.x == t.scale.y { t.scale.x * shapes::BOLE_R } else { t.scale.x };
                // The log's underside touches the ground, give or take its slight tilt.
                let low = log.translation.y - axis.y.abs() * t.scale.y * 0.5 - radius;
                assert!(low.abs() < 0.5, "log {id} floats {low} m");
            }
            let snag = snag_pose(t, 3, false);
            assert!((snag.translation.y - t.translation.y).abs() < 0.1, "a snag stays standing on its foot");
        }
    }

    #[test]
    fn rainforest_trees_are_mostly_dipterocarps() {
        use rand::SeedableRng;
        let dna = crate::sim::dna::Dna::random(&mut rand_chacha::ChaCha8Rng::seed_from_u64(5));
        let (mut palms, mut trees) = (0, 0);
        for s in 0..600 {
            let mut r = Rival::new(s, s, 0.0, 0.0, dna.clone(), 0.0);
            r.body.max_height_m = 14.0; r.body.growth_form = GrowthForm::Branching;
            r.height = 5.0;
            r.age = 400.0; // not a seedling
            trees += 1;
            match crown_kind(&r, true) {
                1 => palms += 1,
                0 => {}
                k => panic!("a rainforest tree got crown kind {k}"),
            }
            // The woodland keeps its old rule: evergreen trees are conifers.
            assert_eq!(crown_kind(&r, false), if r.deciduous() { 0 } else { 1 });
        }
        let share = palms as f32 / trees as f32;
        assert!(share > 0.08 && share < 0.25, "palm share {share}");
        // A young dipterocarp wears the young crown, a grown one one of the three grown styles.
        let mut r = Rival::new(1, 7, 0.0, 0.0, dna, 0.0);
        r.body.max_height_m = 14.0; r.body.growth_form = GrowthForm::Branching;
        r.species = (0..1000).find(|s| hash01(*s, 41) >= PALM_SHARE).unwrap();
        r.age = 400.0;
        r.height = 3.0;
        assert_eq!(variant(&r, true), 3);
        r.height = 12.0;
        assert!(variant(&r, true) < 3);
        // Grown, it is drawn with a crown no deeper than 0.9 of its radius on a long bole.
        r.crown_r = 3.0;
        let (c, t) = transforms(&r, 0.0, 1.0, true);
        assert!(c.scale.y * 2.0 <= 3.0 * DIPTEROCARP_DEPTH + 1e-3);
        assert!(t.scale.y > r.height * 0.6);
    }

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

    #[test]
    fn small_plants_are_seedlings_and_old_trees_mossy() {
        use rand::SeedableRng;
        let dna = crate::sim::dna::Dna::random(&mut rand_chacha::ChaCha8Rng::seed_from_u64(9));
        let mut r = Rival::new(5, 3, 0.0, 0.0, dna, 0.0);
        r.body.max_height_m = 3.2; r.body.growth_form = GrowthForm::Branching;
        r.height = 1.0;
        assert!(seedling(&r), "a young rival stays a seedling even if tall");
        assert_eq!(crown_kind(&r, false), SEEDLING_KIND);
        assert_eq!(crown_kind(&r, true), SEEDLING_KIND);
        assert!(slot(&r, false) / VARIANTS == SEEDLING_KIND && slot(&r, false) < (SEEDLING_KIND + 1) * VARIANTS);
        r.age = SEEDLING_DAYS;
        assert!(!seedling(&r));
        assert_eq!(crown_kind(&r, false), 2);
        r.body.max_height_m = 1.0; r.body.growth_form = GrowthForm::Branching;
        r.age = 0.0;
        assert!(seedling(&r));
        r.age = SEEDLING_DAYS;
        assert!(!seedling(&r));
    }

    #[test]
    fn seedling_look_uses_the_first_six_months() {
        assert!(seedling_age(0.0));
        assert!(seedling_age(SEEDLING_DAYS - 1.0));
        assert!(!seedling_age(SEEDLING_DAYS));
        assert!(!seedling_age(SEEDLING_DAYS + 1.0));
    }
}