//! Draws the player's plant in full detail. The plant itself is the dashboard:
//! drooping = short of water, yellow = short of nitrogen or old, pale = shaded, lime = young.

use super::palette::{self as pal, hash01, shade};
use super::scene::{build_mesh, lin, tri};
use super::Sim;
use crate::sim::bloom::{Flower, Stage};
use super::custom_tex::{CustomOrganCache, OrganView};
use super::organs::{self, OrganCard};
use crate::sim::custom::Morphology;
use crate::sim::plant::{Bud, Leaf, Plant};
use bevy::prelude::*;

pub struct PlantRenderPlugin;

impl Plugin for PlantRenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LeafRibs>().add_systems(Startup, spawn_plant_meshes).add_systems(Update, (rebuild_plant, sway_leaves.after(rebuild_plant), draw_bud_marks));
    }
}

#[derive(Resource)]
pub struct PlantMeshes {
    stems: Handle<Mesh>,
    /// Stems wrapped in the species' own bark (paper look, a species whose card shows bark).
    bark: Handle<Mesh>,
    leaves: Handle<Mesh>,
    /// Optional rendered 3D trunk GLB entity (for practice / custom trunk models).
    trunk_entity: Entity,
    trunk_mesh: Handle<Mesh>,
    trunk_mat: Handle<StandardMaterial>,
    /// The species card the plant wears now (paper look), by binomial or custom id; None: drawn leaves.
    kit: Option<String>,
    /// Generation of the custom organ texture cache last bound.
    custom_gen: u64,
    built_version: u64,
    since: f32,
    /// Resting leaf positions and how each point may move, for the breeze.
    sway: LeafSway,
    /// Time since the leaves were last moved.
    sway_since: f32,
    /// The leaf mesh holds the resting positions (zoomed far out, the breeze is not drawn).
    at_rest: bool,
}

/// Where one of your plant's leaves is drawn: the midrib from its base, so animals can sit and walk
/// on the drawn blade rather than on the simulation's flat leaf position.
#[derive(Clone, Copy, Debug)]
pub struct LeafRib {
    pub node: usize,
    pub base: Vec3,
    pub dir: Vec3,
    pub side: Vec3,
    pub normal: Vec3,
    pub len: f32,
    pub droop: f32,
}

impl LeafRib {
    /// A point on the upper face of the midrib, `t` from 0 (base) to 1 (tip).
    pub fn point(&self, t: f32) -> Vec3 {
        let arch = (t * std::f32::consts::PI).sin() * 0.12 - t * t * (0.105 + self.droop * 0.37);
        self.base + self.dir * (self.len * t) + self.normal * (self.len * arch)
    }
}

/// The drawn leaves of your plant, rebuilt with its meshes.
#[derive(Resource, Default)]
pub struct LeafRibs(pub Vec<LeafRib>);

/// Each leaf's drawn midrib, worked out the same way the leaf meshes are.
pub fn leaf_ribs(p: &Plant, kit: Option<OrganView>) -> Vec<LeafRib> {
    let petiole_mul = p.custom_morphology.as_ref().map(|m| m.petiole_len).unwrap_or(1.0);
    let mut out = Vec::new();
    for (i, ph) in p.living() {
        let Some(l) = &ph.leaf else { continue };
        let droop = ((1.0 - l.water) * 0.9 + (1.0 - l.health) * 0.4).clamp(0.0, 1.0);
        let dir = (l.out + Vec3::new(0.0, 0.25 - droop * 1.1, 0.0)).normalize();
        let side = {
            let s = dir.cross(Vec3::Y);
            if s.length_squared() < 1e-6 { Vec3::X } else { s.normalize() }
        };
        let normal = side.cross(dir);
        let (base, len) = if let Some(k) = kit {
            let len = (l.area / k.area.max(0.08)).sqrt();
            let petiole_len = (len * 0.12 * petiole_mul).clamp(0.008, 0.085);
            (ph.top() + dir * petiole_len, len)
        } else {
            (ph.top() + l.out * 0.008, (l.area * 2.2).sqrt())
        };
        out.push(LeafRib { node: i, base, dir, side, normal, len, droop: (droop + 0.3 * l.sapped).min(1.2) });
    }
    out
}

/// Zoomed out further than this (view height in metres), single leaves are too small to see move.
const SWAY_MAX_VIEW: f32 = 8.0;

/// For each leaf-mesh vertex: where it rests, and (how far it swings per unit of breeze, phase).
/// Points near the node barely move, leaf tips and edges move most.
#[derive(Default)]
pub struct LeafSway {
    rest: Vec<[f32; 3]>,
    reach: Vec<[f32; 2]>,
}

/// Your plant's materials, so the paper look can light them like the cut-outs.
#[derive(Resource)]
pub struct PlantMats {
    pub stem: Handle<StandardMaterial>,
    pub leaf: Handle<StandardMaterial>,
    pub bark: Handle<StandardMaterial>,
    /// The leaves are cut from the species' card: drawn with an alpha cut, not as solid blades.
    pub leaf_cut: bool,
    /// Shared procedural paper-craft leaf albedo & normal map for drawn / unskinned leaves.
    paper_leaf: Handle<Image>,
    paper_leaf_normal: Handle<Image>,
    /// Fallback painted bark texture so every woody species wears real bark on its 3D frame.
    default_bark: Option<Handle<Image>>,
}

/// Leaves move at most this often (seconds): smooth enough, and keeps the upload small.
const SWAY_STEP: f32 = 1.0 / 30.0;

fn spawn_plant_meshes(mut commands: Commands, sim: Res<Sim>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let (paper_albedo_img, paper_normal_img) = super::paper_leaf::build_shared_paper_leaf_textures();
    let paper_leaf = images.add(paper_albedo_img);
    let paper_leaf_normal = images.add(paper_normal_img);
    let default_bark = super::textures::load(&mut images, "bark", super::textures::BARK);
    let (s, bk, l, sway) = plant_meshes_swaying(&sim.0.player, None);
    let stems = meshes.add(s);
    let bark = meshes.add(bk);
    let leaves = meshes.add(l);
    let stem_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, ..default() });
    let bark_mat = materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: default_bark.clone(), perceptual_roughness: 0.9, ..default() });
    let leaf_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        // Procedural handmade paper-craft leaf (raised veins, crease shadows, matte paper grain).
        base_color_texture: Some(paper_leaf.clone()),
        normal_map_texture: Some(paper_leaf_normal.clone()),
        perceptual_roughness: super::paper_leaf::PAPER_LEAF_ROUGHNESS,
        reflectance: super::paper_leaf::PAPER_LEAF_REFLECTANCE,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(PlantMats { stem: stem_mat.clone(), leaf: leaf_mat.clone(), bark: bark_mat.clone(), leaf_cut: false, paper_leaf, paper_leaf_normal, default_bark });
    commands.spawn((Mesh3d(stems.clone()), MeshMaterial3d(stem_mat)));
    commands.spawn((Mesh3d(bark.clone()), MeshMaterial3d(bark_mat)));
    commands.spawn((Mesh3d(leaves.clone()), MeshMaterial3d(leaf_mat)));
    let trunk_mesh = meshes.add(build_mesh(Vec::new(), Vec::new(), Vec::new()));
    let trunk_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.92,
        reflectance: super::paper_leaf::PAPER_LEAF_REFLECTANCE,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let trunk_entity = commands
        .spawn((Mesh3d(trunk_mesh.clone()), MeshMaterial3d(trunk_mat.clone()), Transform::default(), Visibility::Hidden))
        .id();
    commands.insert_resource(PlantMeshes { stems, bark, leaves, trunk_entity, trunk_mesh, trunk_mat, kit: None, custom_gen: 0, built_version: sim.0.version, since: 0.0, sway, sway_since: 0.0, at_rest: true });
}

/// The species card your plant should wear: with the paper look on, its species' kit (using its
/// display binomial so any of the 43 catalog species wears its own stock card if it has one);
/// with Paper look off (`--classic`), the drawn leaves.
fn wanted_kit(sim: &Sim, look: &super::paper::PaperLook, _gaea: &super::gaea::GaeaView) -> Option<&'static OrganCard> {
    if !look.0 {
        return None;
    }
    if let Some(custom_bin) = sim.0.player.custom_binomial.as_deref() {
        return organs::kit(custom_bin);
    }
    organs::kit(sim.0.player.display_binomial())
}

#[allow(clippy::too_many_arguments)]
fn rebuild_plant(
    time: Res<Time>,
    sim: Res<Sim>,
    world_gen: Res<super::saves::WorldGen>,
    look: Res<super::paper::PaperLook>,
    gaea: Res<super::gaea::GaeaView>,
    mut custom_cache: ResMut<CustomOrganCache>,
    mut seen: Local<u64>,
    mut pm: ResMut<PlantMeshes>,
    mut mats: ResMut<PlantMats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut ribs: ResMut<LeafRibs>,
    mut trunk_q: Query<(&mut Transform, &mut Visibility)>,
) {
    pm.since += time.delta_secs();
    // Prefer custom Plant Studio textures when this plant has a custom_id or an in-place binomial override.
    let lookup_id = sim
        .0
        .player
        .custom_id
        .clone()
        .unwrap_or_else(|| crate::sim::custom::sanitize_slug(sim.0.player.display_binomial()));
    let custom_dyn = if look.0 {
        custom_cache.get_or_reload(&lookup_id, &mut images).cloned()
    } else {
        None
    };

    let (want_key, want_view, custom_gen) = if let Some(dyn_org) = &custom_dyn {
        let key = Some(format!("custom:{lookup_id}"));
        let view = if dyn_org.leaf_handle.is_some() { Some(dyn_org.view) } else { None };
        (key, view, dyn_org.generation)
    } else {
        let static_kit = wanted_kit(&sim, &look, &gaea);
        (static_kit.map(|k| k.binomial.to_string()), static_kit.map(OrganView::from_static), 0)
    };

    if want_key != pm.kit || custom_gen != pm.custom_gen {
        pm.kit = want_key;
        pm.custom_gen = custom_gen;
        let (leaf_img, leaf_nrm, bark_img) = if let Some(dyn_org) = &custom_dyn {
            (dyn_org.leaf_handle.clone(), dyn_org.leaf_normal_handle.clone(), dyn_org.bark_handle.clone())
        } else {
            let static_kit = wanted_kit(&sim, &look, &gaea);
            let (l, ln) = static_kit
                .map(|k| super::paper_leaf::load_leaf_with_normal(&mut images, k.binomial, k.leaf))
                .unwrap_or((None, None));
            let b = static_kit.and_then(|k| k.bark).and_then(|b| super::textures::load(&mut images, "bark", b));
            (l, ln, b)
        };
        mats.leaf_cut = leaf_img.is_some();
        if let Some(mut m) = materials.get_mut(&mats.leaf) {
            m.alpha_mode = if leaf_img.is_some() { AlphaMode::Mask(0.5) } else { AlphaMode::Opaque };
            m.base_color_texture = leaf_img.or_else(|| Some(mats.paper_leaf.clone()));
            m.normal_map_texture = if mats.leaf_cut { leaf_nrm } else { Some(mats.paper_leaf_normal.clone()) };
        }
        if let Some(mut m) = materials.get_mut(&mats.bark) {
            m.base_color_texture = bark_img.or_else(|| mats.default_bark.clone());
        }
        if let Some(trunk) = custom_dyn.as_ref().and_then(|d| d.trunk_model.as_ref()) {
            if let Some(mut tm) = meshes.get_mut(&pm.trunk_mesh) {
                *tm = trunk.mesh.clone();
            }
            if let Some(mut tmat) = materials.get_mut(&pm.trunk_mat) {
                tmat.base_color_texture = trunk.base_color_texture.clone();
                tmat.normal_map_texture = trunk.normal_map_texture.clone();
            }
        }
        pm.built_version = u64::MAX;
        pm.since = 1.0;
    }
    let kit_view = if mats.leaf_cut { want_view } else { None };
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
    let active_trunk = custom_dyn.as_ref().and_then(|d| d.trunk_model.as_ref());
    let (s, bk, l, sway) = if let Some(trunk) = active_trunk {
        let base = sim.0.player.phytomers.first().map(|ph| ph.base).unwrap_or(Vec3::ZERO);
        let scale = sim.0.player.height().max(0.45);
        if let Ok((mut tf, mut vis)) = trunk_q.get_mut(pm.trunk_entity) {
            tf.translation = base;
            tf.scale = Vec3::splat(scale);
            *vis = Visibility::Inherited;
        }
        let (l, sway) = build_trunk_model_leaves(&sim.0.player, trunk, base, scale);
        (build_mesh(Vec::new(), Vec::new(), Vec::new()), build_mesh(Vec::new(), Vec::new(), Vec::new()), l, sway)
    } else {
        if let Ok((_, mut vis)) = trunk_q.get_mut(pm.trunk_entity) {
            *vis = Visibility::Hidden;
        }
        plant_meshes_swaying_view(&sim.0.player, kit_view)
    };
    ribs.0 = leaf_ribs(&sim.0.player, kit_view);
    if let Some(mut m) = meshes.get_mut(&pm.stems) {
        *m = s;
    }
    if let Some(mut m) = meshes.get_mut(&pm.bark) {
        *m = bk;
    }
    if let Some(mut m) = meshes.get_mut(&pm.leaves) {
        *m = l;
    }
    pm.sway = sway;
    pm.at_rest = true;
    pm.sway_since = SWAY_STEP; // move the new leaves right away, so they don't jump back to rest
}

/// How much one leaf point is pushed by the breeze at time t (seconds): sideways along the wind, and up and down.
fn breeze(t: f32, phase: f32, strength: f32) -> Vec3 {
    let wind = Vec3::new(0.6, 0.0, -0.8);
    let a = (t * 1.6 + phase).sin() * 0.7 + (t * 2.7 + phase * 1.3).sin() * 0.3;
    let b = (t * 2.2 + phase * 0.7).sin();
    (wind * a + Vec3::Y * (b * 0.6)) * strength
}

/// Your plant's leaves sway in the same breeze as the grass (real time, so also while paused).
fn sway_leaves(time: Res<Time<Real>>, sim: Res<Sim>, cam: Query<&super::camera::CameraRig>, mut pm: ResMut<PlantMeshes>, mut meshes: ResMut<Assets<Mesh>>) {
    pm.sway_since += time.delta_secs();
    if pm.sway_since < SWAY_STEP || pm.sway.rest.is_empty() {
        return;
    }
    pm.sway_since = 0.0;
    let far = cam.single().map(|r| r.view_height > SWAY_MAX_VIEW).unwrap_or(false);
    if far {
        // Put the leaves back at rest once, then leave the mesh alone (saves the work and the upload).
        if !pm.at_rest {
            let rest = pm.sway.rest.clone();
            if let Some(mut m) = meshes.get_mut(&pm.leaves) {
                if m.count_vertices() == rest.len() {
                    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, rest);
                }
            }
            pm.at_rest = true;
        }
        return;
    }
    pm.at_rest = false;
    let t = time.elapsed_secs();
    // Same strength rule as the grass: a little more on cloudy days.
    let strength = 0.10 + sim.0.climate.cloud * 0.14;
    let moved: Vec<[f32; 3]> = pm
        .sway
        .rest
        .iter()
        .zip(&pm.sway.reach)
        .map(|(p, [reach, phase])| if *reach == 0.0 { *p } else { (Vec3::from_array(*p) + breeze(t, *phase, strength) * *reach).to_array() })
        .collect();
    if let Some(mut m) = meshes.get_mut(&pm.leaves) {
        if m.count_vertices() == moved.len() {
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, moved);
        }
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
        LeafShape::Oval => {
            // Fuller ovate-acuminate curve with a graceful pointed tip (paper-cut silhouette).
            let tip_taper = if t > 0.78 {
                let u = ((t - 0.78) / 0.22).clamp(0.0, 1.0);
                1.0 - 0.24 * u * u
            } else {
                1.0
            };
            0.29 * s.powf(0.76) * (1.16 - 0.36 * t) * tip_taper
        }
        LeafShape::Lance => 0.13 * s.powf(0.7),
        LeafShape::Heart => 0.30 * s.powf(0.55) * (1.25 - 0.75 * t),
        LeafShape::Lobed => 0.25 * s.powf(0.8) * (0.72 + 0.28 * (t * 5.0 * std::f32::consts::PI).cos().abs()),
    }
}

/// Strain above which a stem shows it is overloaded.
const STRAIN_SHOWN: f32 = 0.45;

/// Points along the midrib where the blade outline is sampled (smooth razor-cut paper curve).
const LEAF_STEPS: [f32; 11] = [0.0, 0.08, 0.18, 0.28, 0.39, 0.50, 0.61, 0.72, 0.82, 0.91, 1.0];

/// Finer points along the midrib for a bitten leaf, so the round bites show.
const LEAF_STEPS_FINE: [f32; 17] = [0.0, 0.0625, 0.125, 0.1875, 0.25, 0.3125, 0.375, 0.4375, 0.5, 0.5625, 0.625, 0.6875, 0.75, 0.8125, 0.875, 0.9375, 1.0];

/// What the snails left of the blade's half-width at `t` (0 base, 1 tip) on one side (`s` below
/// 0 is the left): a few round bites out of the edge, more, wider and deeper the more was eaten,
/// and a ragged blunt end where a badly eaten leaf has lost its tip. 1 = untouched.
pub fn bite_keep(bitten: f32, seed: u32, t: f32, s: f32) -> f32 {
    if bitten < 0.01 {
        return 1.0;
    }
    let side = if s < 0.0 { 0 } else { 1 };
    let bites = (1 + (bitten * 7.0) as u32).min(5);
    let depth = (0.35 + 0.6 * bitten.sqrt()).min(0.92);
    let mut keep = 1.0f32;
    for k in 0..bites {
        let centre = 0.18 + 0.72 * hash01(seed, 700 + k * 2 + side);
        let radius = (0.06 + 0.09 * hash01(seed, 720 + k * 2 + side)) * (0.7 + bitten);
        let d = (t - centre) / radius;
        if d.abs() < 1.0 {
            keep = keep.min(1.0 - depth * (1.0 - d * d).sqrt());
        }
    }
    if bitten > 0.3 {
        let from = 1.0 - (bitten - 0.3) * 0.9;
        keep = keep.min(((from + 0.05 - t) / 0.05).clamp(0.0, 1.0));
    }
    keep.max(0.0)
}

/// What caterpillars left of the blade's half-width at `t` on one side: a wide bay chewed in
/// from the edge with a ragged, toothed floor, starting on one side of the outer blade and
/// spreading; where they ate hardest only the midrib is left. 1 = untouched.
pub fn chew_keep(chewed: f32, seed: u32, t: f32, s: f32) -> f32 {
    if chewed < 0.01 {
        return 1.0;
    }
    let side = if s < 0.0 { 0 } else { 1 };
    // They start on one side; the other side is eaten only once the first is well chewed.
    let first = (hash01(seed, 760) < 0.5) as u32;
    let amount = if side == first { chewed } else { (chewed - 0.2) * 1.2 };
    if amount <= 0.0 {
        return 1.0;
    }
    let centre = 0.5 + 0.3 * hash01(seed, 762 + side);
    let reach = 0.1 + 0.55 * amount;
    let depth = (0.45 + 0.9 * amount).min(0.97);
    let d = (t - centre) / reach;
    if d.abs() >= 1.0 {
        return 1.0;
    }
    // A flat-bottomed bay, its floor toothed by the jaws.
    let bay = depth * (1.0 - d.powi(4)).sqrt();
    let tooth = ((t * 47.0 + hash01(seed, 764 + side) * 9.0).fract() - 0.5).abs() * 2.0;
    (1.0 - bay * (0.88 + 0.12 * tooth)).max(0.03)
}

/// What is left of the blade's half-width after snails and caterpillars.
pub fn leaf_keep(bitten: f32, chewed: f32, seed: u32, t: f32, s: f32) -> f32 {
    bite_keep(bitten, seed, t, s).min(chew_keep(chewed, seed, t, s))
}

/// Leaf colour after aphids: yellowing as they suck the shoot.
fn sapped_colour(col: Color, sapped: f32) -> Color {
    if sapped < 0.01 { col } else { pal::mix(col, pal::LEAF_SAPPED, sapped * 0.55) }
}

/// Damage a vertex colour: a brown rim where a bite cut the edge, black sooty mould in spots on a
/// leaf aphids have dripped honeydew on.
fn damage_tint(c: [f32; 4], cut: f32, sapped: f32, mould_seed: f32) -> [f32; 4] {
    let mut c = c;
    if cut > 0.03 {
        let e = lin(pal::LEAF_BITE_EDGE);
        let k = (cut * 2.5).min(0.75);
        for j in 0..3 {
            c[j] = c[j] * (1.0 - k) + e[j] * k;
        }
    }
    if sapped > 0.4 && mould_seed < (sapped - 0.4) * 0.9 {
        let m = lin(pal::SOOTY_MOULD);
        for j in 0..3 {
            c[j] = c[j] * 0.35 + m[j] * 0.65;
        }
    }
    c
}

/// One leaf blade: a curved midrib with a slight V-fold, outline from the species' shape. Snail
/// bites (`bitten`) cut round notches out of its edge; aphid damage (`sapped`) curls it.
#[allow(clippy::too_many_arguments)]
fn leaf_blade(lp: &mut Vec<[f32; 3]>, ln: &mut Vec<[f32; 3]>, lc: &mut Vec<[f32; 4]>, lr: &mut Vec<[f32; 2]>, lu: &mut Vec<[f32; 2]>, lt: &mut Vec<[f32; 4]>, phase: f32, shape: LeafShape, base: Vec3, dir: Vec3, side: Vec3, normal: Vec3, len: f32, droop: f32, col: Color, bitten: f32, chewed: f32, seed: u32, sapped: f32) {
    let edge = lin(shade(col, 0.92));
    let rib = lin(pal::mix(col, pal::VEIN, 0.14));
    let tipc = lin(pal::mix(col, pal::VEIN, 0.06));
    let fold_k = 0.25 + 0.9 * sapped;
    let droop = (droop + 0.3 * sapped).min(1.2);
    let tangent = [side.x, side.y, side.z, 1.0];
    // Heart leaves start a little past the node so the notch shows.
    let start = if shape == LeafShape::Heart { 0.06 } else { 0.0 };
    let point = |t: f32| -> (Vec3, Vec3, Vec3, f32, f32) {
        let along = start + t * (1.0 - start);
        // Midrib arches up, then down toward the tip; more when drooping.
        let arch = (t * std::f32::consts::PI).sin() * 0.10 - t * t * (0.10 + droop * 0.35);
        let m = base + dir * (len * along) + normal * (len * arch);
        let w = half_width(shape, t) * len;
        let (kl, kr) = (leaf_keep(bitten, chewed, seed, t, -1.0), leaf_keep(bitten, chewed, seed, t, 1.0));
        let fold = normal * (w * fold_k); // edges sit a little above the midrib: a shallow V
        (m, m - side * (w * kl) + fold * kl, m + side * (w * kr) + fold * kr, 1.0 - kl, 1.0 - kr)
    };
    let steps: &[f32] = if bitten >= 0.01 || chewed >= 0.01 { &LEAF_STEPS_FINE } else { &LEAF_STEPS };
    let mut prev = point(steps[0]);
    for k in 1..steps.len() {
        let t = steps[k];
        let cur = point(t);
        let rc = if k == steps.len() - 1 { tipc } else { rib };
        let m0 = hash01(seed, 800 + k as u32);
        let m1 = hash01(seed, 900 + k as u32);
        let (el0, el1) = (damage_tint(edge, prev.3, sapped, m0), damage_tint(edge, cur.3, sapped, m1));
        let (er0, er1) = (damage_tint(edge, prev.4, sapped, m1), damage_tint(edge, cur.4, sapped, m0));
        // Left half
        tri(lp, ln, lc, prev.0, prev.1, cur.1, rib, el0, el1);
        tri(lp, ln, lc, prev.0, cur.1, cur.0, rib, el1, rc);
        // Right half
        tri(lp, ln, lc, prev.0, cur.2, prev.2, rib, er1, er0);
        tri(lp, ln, lc, prev.0, cur.0, cur.2, rib, rc, er1);
        // Direct [0..1] UVs into the shared procedural paper-craft leaf texture (v=1 base, v=0 tip).
        let t0 = steps[k - 1];
        let uv = |tt: f32, across: f32| -> [f32; 2] {
            [(across.clamp(-1.0, 1.0) + 1.0) * 0.5, 1.0 - tt.clamp(0.0, 1.0)]
        };
        let (l0, l1, r0, r1) = (-(1.0 - prev.3), -(1.0 - cur.3), 1.0 - prev.4, 1.0 - cur.4);
        lu.extend([uv(t0, 0.0), uv(t0, l0), uv(t, l1), uv(t0, 0.0), uv(t, l1), uv(t, 0.0), uv(t0, 0.0), uv(t, r1), uv(t0, r0), uv(t0, 0.0), uv(t, 0.0), uv(t, r1)]);
        lt.extend([tangent; 12]);
        // How far each point swings: grows toward the tip; the edges flutter a little more.
        let (m0, e0, m1, e1) = (t0 * len, t0 * len * 1.2, t * len, t * len * 1.2);
        let r = |x: f32| [x, phase];
        lr.extend([r(m0), r(e0), r(e1), r(m0), r(e1), r(m1), r(m0), r(e1), r(e0), r(m0), r(m1), r(e1)]);
        prev = cur;
    }
}

/// Rows along the midrib of a 3D cupped card leaf; 5 columns across for organic botanical camber.
const CARD_ROWS: usize = 6;
const CARD_COLS: [f32; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];

/// Metroid Prime 3-style baked 3D hemisphere + key-light + AO shading factor, so low-poly
/// textured stems, root buttresses and cupped leaves keep rich 3D volume even in unlit paper mode.
fn bake_shade(n: Vec3, ao: f32) -> [f32; 3] {
    let sun = Vec3::new(0.45, 0.82, 0.35).normalize();
    let ndl = n.normalize_or(Vec3::Y).dot(sun);
    let hemi = 0.5 + 0.5 * n.y.clamp(-1.0, 1.0);
    let key = 0.70 + 0.34 * (ndl * 0.5 + 0.5);
    let fill = 0.86 + 0.14 * hemi;
    let base = (key * fill * ao).clamp(0.35, 1.25);
    // Warm sunlit highlight, cool shaded underside.
    let warm = (ndl * 0.06).clamp(-0.04, 0.05);
    [base * (1.0 + warm), base, base * (1.0 - warm * 1.1)]
}

fn mul_tint(t: [f32; 4], s: [f32; 3]) -> [f32; 4] {
    [t[0] * s[0], t[1] * s[1], t[2] * s[2], t[3]]
}

/// Sculpted 3D fibrous rhizome crown for ferns (`Habit::Fern`), anchoring the clumping frond
/// rosette solidly into the soil with dark ground-contact AO.
#[allow(clippy::too_many_arguments)]
fn fern_rhizome(bp: &mut Vec<[f32; 3]>, bn: &mut Vec<[f32; 3]>, bc: &mut Vec<[f32; 4]>, bu: &mut Vec<[f32; 2]>, base: Vec3, r: f32, bark_col: Color) {
    let mound_r = (r * 3.8).clamp(0.018, 0.14);
    let mound_h = (r * 2.4).clamp(0.012, 0.08);
    let sink = (r * 1.1).clamp(0.006, 0.03);
    let target = pal::mix(pal::BARK_OLD, pal::WET_SOIL, 0.45);
    let t_col = organs::tint(target, bark_col);
    let segs = 8usize;
    let pt = |k: usize, y: f32, rad: f32| {
        let ang = k as f32 / segs as f32 * std::f32::consts::TAU;
        let bump = 0.88 + 0.24 * hash01(k as u32, 71);
        base + Vec3::new(ang.cos() * rad * bump, y, ang.sin() * rad * bump)
    };
    let apex = base + Vec3::Y * mound_h;
    let mid_y = mound_h * 0.45;
    for k in 0..segs {
        let (m0, m1) = (pt(k, mid_y, mound_r * 0.82), pt(k + 1, mid_y, mound_r * 0.82));
        let (b0, b1) = (pt(k, -sink, mound_r * 1.12), pt(k + 1, -sink, mound_r * 1.12));
        let n_top = (m0 - apex).cross(m1 - apex).normalize_or(Vec3::Y);
        let n_bot = (b0 - m0).cross(b1 - m0).normalize_or(Vec3::Y);
        let c_apex = mul_tint(t_col, bake_shade(n_top, 0.92));
        let c_mid = mul_tint(t_col, bake_shade(n_top, 0.78));
        let c_bot = mul_tint(t_col, bake_shade(n_bot, 0.48));
        tri(bp, bn, bc, apex, m1, m0, c_apex, c_mid, c_mid);
        tri(bp, bn, bc, m0, b1, b0, c_mid, c_bot, c_bot);
        tri(bp, bn, bc, m0, m1, b1, c_mid, c_mid, c_bot);
        let (u0, u1) = (bark_u(k % 6), bark_u((k + 1) % 6));
        bu.extend([[0.5, 0.8], [u1, 0.4], [u0, 0.4]]);
        bu.extend([[u0, 0.4], [u1, 0.0], [u0, 0.0], [u0, 0.4], [u1, 0.4], [u1, 0.0]]);
    }
}

/// Coiled green fern fiddlehead (crozier) at a growing fern shoot tip.
#[allow(clippy::too_many_arguments)]
fn fiddlehead_tip(sp: &mut Vec<[f32; 3]>, sn: &mut Vec<[f32; 3]>, sc: &mut Vec<[f32; 4]>, b: Vec3, axis: Vec3, side: Vec3, up2: Vec3, r: f32, col: Color) {
    let coil_r = (r * 2.2).max(0.005);
    let tube_r = (r * 0.85).max(0.0022);
    let steps = 7usize;
    let mut prev_c = b;
    for s in 1..=steps {
        let t = s as f32 / steps as f32;
        let ang = t * std::f32::consts::PI * 1.65;
        let shrink = 1.0 - t * 0.55;
        let cur_c = b + axis * (coil_r * 1.8 * t.powf(0.75) + ang.sin() * coil_r * 0.65 * shrink)
            + side * ((1.0 - ang.cos()) * coil_r * 0.75 * shrink);
        let seg_dir = (cur_c - prev_c).normalize_or(axis);
        let s1 = seg_dir.cross(up2).normalize_or(side);
        let s2 = seg_dir.cross(s1).normalize_or(up2);
        let r0 = tube_r * (1.0 - (s - 1) as f32 / steps as f32 * 0.45);
        let r1 = tube_r * (1.0 - t * 0.45);
        for k in 0..4 {
            let a0 = k as f32 / 4.0 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / 4.0 * std::f32::consts::TAU;
            let off0 = s1 * a0.cos() + s2 * a0.sin();
            let off1 = s1 * a1.cos() + s2 * a1.sin();
            let (p00, p01) = (prev_c + off0 * r0, prev_c + off1 * r0);
            let (p10, p11) = (cur_c + off0 * r1, cur_c + off1 * r1);
            let nrm = (p10 - p00).cross(p11 - p00).normalize_or(Vec3::Y);
            let c0 = mul_tint(lin(col), bake_shade(nrm, 0.88 + 0.12 * t));
            tri(sp, sn, sc, p00, p10, p11, c0, c0, c0);
            tri(sp, sn, sc, p00, p11, p01, c0, c0, c0);
        }
        prev_c = cur_c;
    }
}

/// Sculpted 3D root collar and flared buttress roots anchoring node 0 solidly into the soil,
/// wrapped in the bark texture with dark ground-contact AO so the plant never looks floaty.
#[allow(clippy::too_many_arguments)]
fn root_flare(bp: &mut Vec<[f32; 3]>, bn: &mut Vec<[f32; 3]>, bc: &mut Vec<[f32; 4]>, bu: &mut Vec<[f32; 2]>, base: Vec3, r: f32, target: Color, bark_col: Color, flare_scale: f32) {
    if flare_scale <= 0.02 {
        return;
    }
    let lobes = 5usize;
    let flare_h = (r * 6.5 * flare_scale.sqrt()).clamp(0.024, 0.55);
    let spread = (r * 2.8 * flare_scale).clamp(0.010, 0.36);
    let sink = (r * 1.4).clamp(0.008, 0.05);
    // Grounded flared collar ring from flare_h down into the soil (y - sink).
    let ring_pt = |k: usize, y: f32, rad: f32| {
        let ang = k as f32 / (lobes * 2) as f32 * std::f32::consts::TAU;
        let ridge = if k % 2 == 0 { 1.38 } else { 0.86 };
        base + Vec3::new(ang.cos() * rad * ridge, y, ang.sin() * rad * ridge)
    };
    let n_ring = lobes * 2;
    let top_r = r * 1.05;
    let mid_r = r * 1.35 + spread * 0.35;
    let bot_r = r * 1.55 + spread;
    let levels = [(flare_h, top_r, 0.96f32, 0.6f32), (flare_h * 0.32, mid_r, 0.80, 0.3), (-sink, bot_r, 0.50, 0.0)];
    for lv in 0..2 {
        let (y0, r0, ao0, v0) = levels[lv];
        let (y1, r1, ao1, v1) = levels[lv + 1];
        for k in 0..n_ring {
            let (a0, a1) = (ring_pt(k, y0, r0), ring_pt(k + 1, y0, r0));
            let (b0, b1) = (ring_pt(k, y1, r1), ring_pt(k + 1, y1, r1));
            let nrm = (b0 - a0).cross(b1 - a0).normalize_or(Vec3::Y);
            let t_col = organs::tint(target, bark_col);
            let c0 = mul_tint(t_col, bake_shade(nrm, ao0));
            let c1 = mul_tint(t_col, bake_shade(nrm, ao1));
            tri(bp, bn, bc, a0, b1, b0, c0, c1, c1);
            tri(bp, bn, bc, a0, a1, b1, c0, c0, c1);
            let (u0, u1) = (bark_u(k % 6), bark_u((k + 1) % 6));
            bu.extend([[u0, v0], [u1, v1], [u0, v1], [u0, v0], [u1, v0], [u1, v1]]);
        }
    }
}

/// A real 3D tapered 3-sided petiole stalk connecting the stem solidly into the leaf base,
/// with darker AO at the node socket so leaves never look detached or floating.
#[allow(clippy::too_many_arguments)]
fn petiole_tube(lp: &mut Vec<[f32; 3]>, ln: &mut Vec<[f32; 3]>, lc: &mut Vec<[f32; 4]>, lr: &mut Vec<[f32; 2]>, lu: &mut Vec<[f32; 2]>, lt: &mut Vec<[f32; 4]>, start: Vec3, end: Vec3, r: f32, col: Color, patch_uv: [f32; 2], phase: f32, end_reach: f32) {
    let axis = (end - start).normalize_or(Vec3::X);
    let side = if axis.y.abs() < 0.92 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
    let up = side.cross(axis);
    let base_c = lin(shade(col, 0.72));
    let tip_c = lin(shade(col, 0.95));
    let tangent = [side.x, side.y, side.z, 1.0];
    let pt = |c: Vec3, rad: f32, k: usize| {
        let a = k as f32 / 3.0 * std::f32::consts::TAU;
        c + (side * a.cos() + up * a.sin()) * rad
    };
    for k in 0..3 {
        let (a0, a1) = (pt(start, r, k), pt(start, r, k + 1));
        let (b0, b1) = (pt(end, r * 0.65, k), pt(end, r * 0.65, k + 1));
        tri(lp, ln, lc, a0, b0, b1, base_c, tip_c, tip_c);
        tri(lp, ln, lc, a0, b1, a1, base_c, tip_c, base_c);
        lu.extend([patch_uv; 6]);
        lt.extend([tangent; 6]);
        lr.extend([[0.0, phase], [end_reach, phase], [end_reach, phase], [0.0, phase], [end_reach, phase], [0.0, phase]]);
    }
}

/// A leaf's colour: from its species' base colour, lime when young, yellowing with too little
/// nitrogen or failing health, brown when dying, pale in shade, dull when short of water.
fn leaf_colour(start: Color, l: &Leaf) -> Color {
    let mut col = start;
    let young = (1.0 - l.age / 8.0).clamp(0.0, 1.0);
    col = pal::mix(col, pal::LEAF_YOUNG, young * 0.6);
    let yellow = ((1.0 - l.n_rel) * 0.8).max((1.0 - l.health) * 1.2).clamp(0.0, 1.0);
    col = pal::mix(col, pal::LEAF_YELLOW, yellow);
    if l.health < 0.4 {
        col = pal::mix(col, pal::LEAF_DEAD, (0.4 - l.health) / 0.4);
    }
    col = pal::mix(col, pal::LEAF_PALE, (1.0 - l.light).clamp(0.0, 1.0) * 0.35);
    pal::mix(col, pal::LEAF_DRY, (1.0 - l.water).clamp(0.0, 1.0) * 0.4)
}

/// One 3D cupped leaf wrapped in the species' botanical card texture: arched midrib with organic
/// lateral camber (5 columns across), baked 3D hemisphere/sun/AO vertex shading so the texture
/// carries rich botanical detail over a tactile low-poly 3D frame (Metroid Prime 3 style).
#[allow(clippy::too_many_arguments)]
fn card_leaf(lp: &mut Vec<[f32; 3]>, ln: &mut Vec<[f32; 3]>, lc: &mut Vec<[f32; 4]>, lr: &mut Vec<[f32; 2]>, lu: &mut Vec<[f32; 2]>, lt: &mut Vec<[f32; 4]>, k: OrganView, phase: f32, base: Vec3, dir: Vec3, side: Vec3, normal: Vec3, len: f32, droop: f32, tint: [f32; 4], crown_ao: f32, flip: bool, body: crate::sim::structure::PlantBody, morph: Option<&Morphology>, bitten: f32, chewed: f32, seed: u32, sapped: f32) {
    let width_mul = morph.map(|m| m.leaf_width).unwrap_or(1.0);
    let arch_mul = morph.map(|m| 0.4 + m.leaf_arch * 1.7).unwrap_or(1.0);
    // Aphid damage curls the blade.
    let cup_mul = morph.map(|m| 0.25 + m.leaf_cup * 2.1).unwrap_or(1.0) * (1.0 + 1.5 * sapped);
    let extra_droop = morph.map(|m| (m.leaf_droop - 0.25) * 0.55).unwrap_or(0.0);
    let eff_droop = (droop + extra_droop + 0.3 * sapped).clamp(0.0, 1.3);
    let w = k.half * len * width_mul;
    let point = |t: f32, s: f32| -> Vec3 {
        let tc = t.clamp(0.0, 1.0);
        // Natural lengthwise midrib arch + water-stress droop; single-crown palms and fibrous rosettes arch higher.
        let arch = match body.growth_form {
            crate::sim::structure::GrowthForm::SingleCrown => (tc * std::f32::consts::PI).sin() * 0.24 * arch_mul - tc * tc * (0.26 + eff_droop * 0.35),
            crate::sim::structure::GrowthForm::Rosette if body.tissue == crate::sim::structure::VectorKind::Fibrous => (tc * std::f32::consts::PI).sin() * 0.22 * arch_mul - tc * tc * (0.28 + eff_droop * 0.38),
            _ => (tc * std::f32::consts::PI).sin() * 0.13 * arch_mul - tc * tc * (0.11 + eff_droop * 0.38),
        };
        // Organic 3D cupped lamina camber: palms get a pleated fan wave across the blade.
        let as_ = s.abs();
        let camber = if body.growth_form == crate::sim::structure::GrowthForm::SingleCrown {
            let pleat = (as_ * std::f32::consts::PI * 2.0).cos() * 0.10;
            ((as_ * 0.18 - as_ * as_ * 0.14 + pleat) * cup_mul) * (0.35 + 0.65 * (tc * std::f32::consts::PI).sin())
        } else {
            ((as_ * 0.24 - as_ * as_ * 0.16) * cup_mul) * (0.4 + 0.6 * (tc * std::f32::consts::PI).sin())
        };
        base + dir * (len * t) + normal * (len * arch + w * camber) + side * (s * w)
    };
    let [t0, t1] = k.blade;
    // Snail bites: the blade is cut back at the edge (geometry and picture together, so the
    // picture's edge is bitten off rather than squeezed).
    let cut_s = |t: f32, s: f32| -> f32 {
        if (bitten < 0.01 && chewed < 0.01) || s == 0.0 {
            return s;
        }
        let tn = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
        let keep = leaf_keep(bitten, chewed, seed, tn, s);
        if keep >= 1.0 {
            return s;
        }
        // The leaf fills only part of its picture: bite from where its real edge is, about.
        let edge = (k.area / (2.0 * k.half).max(1e-3) * 1.35).clamp(0.35, 1.0);
        s.signum() * s.abs().min(edge * keep)
    };
    let point = |t: f32, s: f32| point(t, cut_s(t, s));
    let uv = |t: f32, s: f32| -> [f32; 2] {
        let s = cut_s(t, s);
        let si = if flip { -s } else { s };
        [(si + 1.0) * 0.5 * k.leaf_u, (t1 - t) / (t1 - t0)]
    };
    let reach = |t: f32, s: f32| [t.max(0.0) * len * (1.0 + 0.22 * s.abs()), phase];
    let vert_col = |t: f32, s: f32, n: Vec3| -> [f32; 4] {
        // Subtle ambient occlusion near the petiole base and central midrib crease.
        let tc = t.clamp(0.0, 1.0);
        let base_ao = 0.80 + 0.20 * (tc / 0.25).clamp(0.0, 1.0);
        let crease_ao = 0.94 + 0.06 * s.abs();
        let c = mul_tint(tint, bake_shade(n, crown_ao * base_ao * crease_ao));
        let cut = if s.abs() > 0.9 { (s - cut_s(t, s)).abs() } else { 0.0 };
        damage_tint(c, cut, sapped, hash01(seed, 1000 + ((t * 40.0) as u32) * 7 + ((s + 1.0) * 2.0) as u32))
    };
    let t_dir = if flip { -side } else { side };
    let t_w = if flip { -1.0 } else { 1.0 };
    let tangent = [t_dir.x, t_dir.y, t_dir.z, t_w];
    let rows = if bitten >= 0.01 || chewed >= 0.01 { 16 } else { CARD_ROWS };
    for r in 0..rows {
        let ta = t0 + (t1 - t0) * r as f32 / rows as f32;
        let tb = t0 + (t1 - t0) * (r + 1) as f32 / rows as f32;
        for c in 0..CARD_COLS.len() - 1 {
            let (sa, sb) = (CARD_COLS[c], CARD_COLS[c + 1]);
            let (p00, p10, p11, p01) = (point(ta, sa), point(ta, sb), point(tb, sb), point(tb, sa));
            let n1 = (p10 - p00).cross(p11 - p00).normalize_or(normal);
            let n2 = (p11 - p00).cross(p01 - p00).normalize_or(normal);
            let (c00, c10, c11, c01) = (vert_col(ta, sa, n1), vert_col(ta, sb, n1), vert_col(tb, sb, n1), vert_col(tb, sa, n2));
            tri(lp, ln, lc, p00, p10, p11, c00, c10, c11);
            tri(lp, ln, lc, p00, p11, p01, vert_col(ta, sa, n2), vert_col(tb, sb, n2), c01);
            lu.extend([uv(ta, sa), uv(ta, sb), uv(tb, sb), uv(ta, sa), uv(tb, sb), uv(tb, sa)]);
            lt.extend([tangent; 6]);
            lr.extend([reach(ta, sa), reach(ta, sb), reach(tb, sb), reach(ta, sa), reach(tb, sb), reach(tb, sa)]);
        }
    }
}

/// Where round a stem the bark picture is (u), for ring corner `k` of 6: across the picture on the
/// near half and back on the far half, so the bark meets itself without a seam.
fn bark_u(k: usize) -> f32 {
    1.0 - (1.0 - 2.0 * k as f32 / 6.0).abs()
}

/// The plant's stem, bark and leaf meshes, plus what the breeze needs to move the leaves. With a
/// species card (`kit`), the leaves are cut from it and the stems wear its bark (if it shows one).
pub fn plant_meshes_swaying(p: &Plant, kit: Option<&OrganCard>) -> (Mesh, Mesh, Mesh, LeafSway) {
    plant_meshes_swaying_view(p, kit.map(OrganView::from_static))
}

/// Core 3D mesh builder supporting both built-in `OrganCard`s and custom Plant Studio `OrganView`s
/// plus `Plant::custom_morphology` and `Plant::custom_surface` overrides.
pub fn plant_meshes_swaying_view(p: &Plant, kit: Option<OrganView>) -> (Mesh, Mesh, Mesh, LeafSway) {
    let (mut sp, mut sn, mut sc) = (Vec::new(), Vec::new(), Vec::new());
    let (mut bp, mut bn, mut bc) = (Vec::new(), Vec::new(), Vec::new());
    let mut bu: Vec<[f32; 2]> = Vec::new();
    let bark = kit.filter(|k| k.has_bark);
    let (mut lp, mut ln, mut lc) = (Vec::new(), Vec::new(), Vec::new());
    let mut lr: Vec<[f32; 2]> = Vec::new();
    let mut lu: Vec<[f32; 2]> = Vec::new();
    let mut lt: Vec<[f32; 4]> = Vec::new();
    let morph = p.custom_morphology.as_ref();
    let surf = p.custom_surface.as_ref();
    let green = surf.map(|s| Color::srgb(s.leaf_tint[0], s.leaf_tint[1], s.leaf_tint[2])).unwrap_or_else(|| species_green(p.traits.hue));
    let shape = leaf_shape(p.traits.hue);
    let mut flower_at: Vec<Option<&Flower>> = vec![None; p.phytomers.len()];
    for f in &p.flowers {
        if let Some(slot) = flower_at.get_mut(f.node) {
            *slot = Some(f);
        }
    }
    let (petal, ripe) = flower_colours(p);
    let stamen = surf.map(|s| Color::srgb(s.stamen_color[0], s.stamen_color[1], s.stamen_color[2])).unwrap_or(pal::FLOWER_HEART);
    let body = p.body;
    let is_fern = body.growth_form == crate::sim::structure::GrowthForm::Rosette && body.tissue == crate::sim::structure::VectorKind::Fibrous;
    let is_palm = body.growth_form == crate::sim::structure::GrowthForm::SingleCrown;
    let travel = p.ways.travel;
    let stem_taper = morph.map(|m| m.stem_taper).unwrap_or(1.0);
    let stem_gnarl = morph.map(|m| m.stem_gnarl).unwrap_or(0.0);
    let flare_scale = morph.map(|m| m.root_flare).unwrap_or(1.0);
    let petiole_mul = morph.map(|m| m.petiole_len).unwrap_or(1.0);

    for (i, ph) in p.living() {
        // Internode: a hexagonal prism, tapering slightly.
        let a = ph.base;
        let b = ph.top();
        let axis = (b - a).normalize_or_zero();
        if axis == Vec3::ZERO {
            continue;
        }
        let r = (ph.radius * 1.6 * stem_taper).max(0.0025);
        let side = if axis.y.abs() < 0.95 { axis.cross(Vec3::Y).normalize() } else { axis.cross(Vec3::X).normalize() };
        let up2 = axis.cross(side);
        // Young stems are green, then tan, then grey-brown bark with dark furrows.
        let woody = ((ph.radius - 0.0015) / 0.004).clamp(0.0, 1.0);
        let old = ((ph.radius - 0.006) / 0.012).clamp(0.0, 1.0);
        let custom_bark = surf.map(|s| Color::srgb(s.bark_tint[0], s.bark_tint[1], s.bark_tint[2]));
        let mut stem = if let Some(cb) = custom_bark {
            pal::mix(pal::STEM_GREEN, cb, woody.max(0.35))
        } else {
            pal::mix(pal::mix(pal::STEM_GREEN, pal::BARK_TAN, woody), pal::BARK_OLD, old)
        };
        // An overloaded limb, one a storm may snap, takes on a reddish tinge.
        if ph.strain > STRAIN_SHOWN {
            let t = ((ph.strain - STRAIN_SHOWN) / (1.0 - STRAIN_SHOWN)).clamp(0.0, 1.0);
            stem = pal::mix(stem, pal::STEM_STRAIN, 0.2 + 0.4 * t);
        }
        let ring = |center: Vec3, rad: f32, k: usize| {
            let t = k as f32 / 6.0 * std::f32::consts::TAU;
            let bump = if stem_gnarl > 0.01 { 1.0 + stem_gnarl * 0.22 * (hash01(i as u32, k as u32 + 19) - 0.5) } else { 1.0 };
            center + (side * t.cos() + up2 * t.sin()) * (rad * bump)
        };
        // Every stem wears painted bark texture (the species' own macro bark when available, else
        // the embedded botanical bark texture tinted to the plant's stem/bark colour), with baked
        // 3D directional + ground-contact AO shading and a sculpted root flare at the soil base.
        let bark_col = bark.map(|kc| kc.bark_colour()).unwrap_or(Color::srgb(0.50, 0.45, 0.40));
        let mut target = if bark.is_some() {
            let tint_dst = custom_bark.unwrap_or(bark_col);
            pal::mix(pal::STEM_GREEN, tint_dst, woody)
        } else {
            stem
        };
        if ph.strain > STRAIN_SHOWN {
            let t = ((ph.strain - STRAIN_SHOWN) / (1.0 - STRAIN_SHOWN)).clamp(0.0, 1.0);
            target = pal::mix(target, pal::STEM_STRAIN, 0.2 + 0.4 * t);
        }
        if ph.parent.is_none() {
            if is_fern {
                fern_rhizome(&mut bp, &mut bn, &mut bc, &mut bu, a, r, bark_col);
            } else {
                root_flare(&mut bp, &mut bn, &mut bc, &mut bu, a, r, target, bark_col, flare_scale);
            }
        }
        // Ringed palm leaf-scar banding on SingleCrown trunks.
        if is_palm && ph.order == 0 && woody > 0.25 {
            let ring_band = if i % 2 == 0 { 1.06 } else { 0.92 };
            target = shade(target, ring_band);
        }
        let base_ao = if ph.parent.is_none() { 0.65 } else { 0.90 };
        let v0 = hash01(i as u32, 61);
        let v1 = v0 + (b - a).length() / (std::f32::consts::TAU * r);
        for k in 0..6 {
            let n = hash01(i as u32, k as u32);
            let (a0, a1) = (ring(a, r, k), ring(a, r, k + 1));
            let (b0, b1) = (ring(b, r * 0.92, k), ring(b, r * 0.92, k + 1));
            let fnrm = (b0 - a0).cross(b1 - a0).normalize_or(Vec3::Y);
            let t_top = organs::tint(shade(target, 0.92 + n * 0.14), bark_col);
            let t_low = organs::tint(shade(target, (0.92 + n * 0.14) * 0.88), bark_col);
            let top = mul_tint(t_top, bake_shade(fnrm, 1.0));
            let low = mul_tint(t_low, bake_shade(fnrm, base_ao));
            tri(&mut bp, &mut bn, &mut bc, a0, b0, b1, low, top, top);
            tri(&mut bp, &mut bn, &mut bc, a0, b1, a1, low, top, low);
            let (u0, u1) = (bark_u(k), bark_u(k + 1));
            bu.extend([[u0, v0], [u0, v1], [u1, v1], [u0, v0], [u1, v1], [u1, v0]]);
        }

        // Aphids: a colony of small pale-green bodies crowding the shoot just below the node,
        // more the worse the infestation. Drawn a little larger than life so they can be found.
        if ph.pests > 0.05 {
            aphid_colony(&mut sp, &mut sn, &mut sc, i as u32, a, b, side, up2, r, ph.pests);
        }

        // The growing tip: a coiled fiddlehead on ferns, a fresh green point while it grows, a brown
        // shrivelled one when hungry, or a fat red-brown resting bud when resting.
        if ph.tip {
            let (col, len, fat) = tip_look(ph.starved, p.rest != crate::sim::biome::Rest::None);
            if is_fern && p.rest == crate::sim::biome::Rest::None {
                fiddlehead_tip(&mut sp, &mut sn, &mut sc, b, axis, side, up2, r, col);
            } else {
                let base_r = r * fat;
                let tip = b + axis * (r * len).max(0.006);
                let cl = lin(col);
                let dark = lin(shade(col, 0.75));
                for k in 0..5 {
                    let t0 = k as f32 / 5.0 * std::f32::consts::TAU;
                    let t1 = (k + 1) as f32 / 5.0 * std::f32::consts::TAU;
                    let q0 = b + (side * t0.cos() + up2 * t0.sin()) * base_r;
                    let q1 = b + (side * t1.cos() + up2 * t1.sin()) * base_r;
                    tri(&mut sp, &mut sn, &mut sc, q0, tip, q1, dark, cl, dark);
                }
            }
        }

        if let Some(f) = flower_at[i] {
            flower_mesh(&mut sp, &mut sn, &mut sc, f, b, axis, side, up2, r, petal, stamen, ripe, travel, morph);
        }

        // Leaf blade (or a dead frond still hanging below a palm's crown, drawn brown and drooping).
        if let Some(l) = ph.leaf.as_ref().or(ph.dead_frond.as_ref()) {
            let len = (l.area * 2.2).sqrt();
            let droop = ((1.0 - l.water) * 0.9 + (1.0 - l.health) * 0.4).clamp(0.0, 1.0);
            let dir = (l.out + Vec3::new(0.0, 0.25 - droop * 1.1, 0.0)).normalize();
            let side = {
                let s = dir.cross(Vec3::Y);
                if s.length_squared() < 1e-6 { Vec3::X } else { s.normalize() }
            };
            let normal = side.cross(dir);
            let base = ph.top() + l.out * 0.008;
            let phase = hash01(i as u32, 7) * std::f32::consts::TAU;
            let vary = 0.95 + hash01(i as u32, 99) * 0.1;

            // Carnivorous pitcher trap hanging from a curved tendril at the leaf tip.
            if p.body.nutrients.carnivorous && l.age > 3.0 && (i % 2 == 0 || p.phytomers.len() <= 4) {
                let tip_pos = ph.top() + dir * (len * 0.96) - Vec3::Y * (len * (0.12 + droop * 0.30));
                pitcher_trap_mesh(&mut sp, &mut sn, &mut sc, tip_pos, dir, side, len);
            }

            // A sculpted 3D cupped leaf wrapped in the species' botanical card texture, anchored
            // cleanly onto the stem by a real 3D petiole stalk (zero floating gap, baked 3D depth).
            if let Some(k) = kit {
                let len = (l.area / k.area.max(0.08)).sqrt();
                let mean = k.leaf_colour();
                let base_col = surf.map(|s| Color::srgb(s.leaf_tint[0], s.leaf_tint[1], s.leaf_tint[2])).unwrap_or(mean);
                let col = sapped_colour(leaf_colour(shade(base_col, vary), l), l.sapped);
                let flip = hash01(i as u32, 13) < 0.5;
                // Deeper/shaded inner-crown leaves get richer ambient occlusion so the crown has 3D depth.
                let crown_ao = 0.72 + 0.28 * l.light.clamp(0.0, 1.0);
                let petiole_len = (len * 0.12 * petiole_mul).clamp(0.008, 0.085);
                let leaf_base = ph.top() + dir * petiole_len;
                let pet_r = (r * 0.38).clamp(0.0012, 0.0045);
                let start_in_stem = ph.top() - dir * (r * 0.35);
                petiole_tube(&mut lp, &mut ln, &mut lc, &mut lr, &mut lu, &mut lt, start_in_stem, leaf_base + dir * 0.002, pet_r, pal::mix(pal::STEM_GREEN, col, 0.3), [k.patch_u, 0.5], phase, petiole_len * 0.25);
                card_leaf(&mut lp, &mut ln, &mut lc, &mut lr, &mut lu, &mut lt, k, phase, leaf_base, dir, side, normal, len, droop, organs::tint(col, mean), crown_ao, flip, body, morph, l.bitten, l.chewed, i as u32, l.sapped);
                honeydew(&mut sp, &mut sn, &mut sc, i as u32, leaf_base, dir, side, normal, len, l.sapped);
                continue;
            }

            // Colour: species green, yellowing with low N or failing health, pale in shade, lime when young.
            let col = sapped_colour(leaf_colour(shade(green, vary), l), l.sapped);
            // A dark ink outline: a slightly larger blade just under the leaf, so your plant stands
            // out from the cream-edged paper cut-outs round it.
            let rim = pal::mix(pal::PLAYER_RIM, col, 0.15);
            leaf_blade(&mut lp, &mut ln, &mut lc, &mut lr, &mut lu, &mut lt, phase, shape, base - dir * (len * 0.03) - normal * 0.0012, dir, side, normal, len * 1.09, droop, rim, l.bitten, l.chewed, i as u32, l.sapped);
            leaf_blade(&mut lp, &mut ln, &mut lc, &mut lr, &mut lu, &mut lt, phase, shape, base, dir, side, normal, len, droop, col, l.bitten, l.chewed, i as u32, l.sapped);
            honeydew(&mut sp, &mut sn, &mut sc, i as u32, base, dir, side, normal, len, l.sapped);
            // Petiole: a thin sliver from the node to the blade (held still at the node).
            let pc = lin(pal::STEM_GREEN);
            let pet_tan = [side.x, side.y, side.z, 1.0];
            tri(&mut lp, &mut ln, &mut lc, ph.top(), base + side * 0.001, base - side * 0.001, pc, pc, pc);
            lr.extend([[0.0, phase]; 3]);
            lu.extend([[0.5, 0.98]; 3]);
            lt.extend([pet_tan; 3]);
        }
    }
    debug_assert_eq!(lp.len(), lr.len());
    debug_assert_eq!(lp.len(), lu.len());
    debug_assert_eq!(lp.len(), lt.len());
    let sway = if lp.is_empty() { LeafSway::default() } else { LeafSway { rest: lp.clone(), reach: lr } };
    let mut bark_mesh = build_mesh(bp, bn, bc);
    bu.resize(bark_mesh.count_vertices(), [0.0, 0.0]);
    bark_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, bu);
    let mut leaf_mesh = super::tree_shapes::with_uvs(build_mesh(lp, ln, lc), lu);
    lt.resize(leaf_mesh.count_vertices(), [1.0, 0.0, 0.0, 1.0]);
    leaf_mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, lt);
    (build_mesh(sp, sn, sc), bark_mesh, leaf_mesh, sway)
}

/// Populate a rendered 3D trunk GLB's detected twig anchors with procedural paper-craft leaves
/// (matte paper texture + tangent-space vein normal map, zero per-species leaf PNG needed).
fn build_trunk_model_leaves(p: &Plant, trunk: &super::glb_trunk::LoadedTrunk, base: Vec3, scale: f32) -> (Mesh, LeafSway) {
    let (mut lp, mut ln, mut lc) = (Vec::new(), Vec::new(), Vec::new());
    let mut lr: Vec<[f32; 2]> = Vec::new();
    let mut lu: Vec<[f32; 2]> = Vec::new();
    let mut lt: Vec<[f32; 4]> = Vec::new();

    // Derive live health/water/nitrogen state from the simulated plant's living leaves.
    let mut n_leaves = 0u32;
    let (mut health_sum, mut water_sum, mut n_sum) = (0.0f32, 0.0f32, 0.0f32);
    for (_, ph) in p.living() {
        if let Some(l) = &ph.leaf {
            n_leaves += 1;
            health_sum += l.health;
            water_sum += l.water;
            n_sum += l.n_rel;
        }
    }
    // If the plant has shed all its leaves (winter/dry rest), show the bare rendered trunk.
    if n_leaves == 0 {
        let mut empty = super::tree_shapes::with_uvs(build_mesh(lp, ln, lc), lu);
        empty.insert_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; empty.count_vertices()]);
        return (empty, LeafSway::default());
    }
    let avg_health = (health_sum / n_leaves as f32).clamp(0.0, 1.0);
    let avg_water = (water_sum / n_leaves as f32).clamp(0.0, 1.0);
    let avg_n = (n_sum / n_leaves as f32).clamp(0.0, 1.0);
    let droop = ((1.0 - avg_water) * 0.9 + (1.0 - avg_health) * 0.4).clamp(0.0, 1.0);

    let green = p
        .custom_surface
        .as_ref()
        .map(|s| Color::srgb(s.leaf_tint[0], s.leaf_tint[1], s.leaf_tint[2]))
        .unwrap_or_else(|| species_green(p.traits.hue));
    let mut col_base = green;
    let yellow = ((1.0 - avg_n) * 0.7).max((1.0 - avg_health) * 1.1).clamp(0.0, 1.0);
    col_base = pal::mix(col_base, pal::LEAF_YELLOW, yellow);
    if avg_health < 0.4 {
        col_base = pal::mix(col_base, pal::LEAF_DEAD, (0.4 - avg_health) / 0.4);
    }
    col_base = pal::mix(col_base, pal::LEAF_DRY, (1.0 - avg_water) * 0.35);

    let width_mul = p.custom_morphology.as_ref().map(|m| m.leaf_width).unwrap_or(1.0);
    let leaf_scale = (0.115 * (0.75 + 0.25 * width_mul)).clamp(0.08, 0.17) * scale;

    for (ti, twig) in trunk.twigs.iter().enumerate() {
        let anchor = base + twig.pos * scale;
        let out = twig.dir.normalize_or(Vec3::Y);
        let right = if out.y.abs() < 0.92 { out.cross(Vec3::Y).normalize() } else { out.cross(Vec3::X).normalize() };
        let up = right.cross(out).normalize_or(Vec3::Y);
        let crown_ao = (0.76 + 0.24 * ((twig.pos.y - 0.35) / 0.65).clamp(0.0, 1.0)).clamp(0.72, 1.02);

        // Two opposite decussate pairs (4 leaves) per twig tip, matching Cinchona's opposite phyllotaxis.
        for k in 0..4u32 {
            let seed = ti as u32 * 17 + k;
            let yaw = (k as f32 * 0.5 + 0.25 * hash01(seed, 3)) * std::f32::consts::PI;
            let pitch = 0.22 + 0.42 * hash01(seed, 5) - droop * 0.45;
            let dir = (out * 0.72 + (right * yaw.cos() + up * yaw.sin()) * 0.65 + Vec3::Y * pitch).normalize_or(out);
            let side = {
                let s = dir.cross(Vec3::Y);
                if s.length_squared() < 1e-6 { Vec3::X } else { s.normalize() }
            };
            let normal = side.cross(dir);
            let len = leaf_scale * (0.78 + 0.44 * hash01(seed, 11));
            let phase = hash01(seed, 19) * std::f32::consts::TAU;
            let vary = (0.88 + 0.24 * hash01(seed, 29)) * crown_ao;
            let col = shade(col_base, vary);
            let leaf_base = anchor + dir * (len * 0.08);
            leaf_blade(&mut lp, &mut ln, &mut lc, &mut lr, &mut lu, &mut lt, phase, LeafShape::Oval, leaf_base, dir, side, normal, len, droop, col, 0.0, 0.0, seed, 0.0);
            // Short petiole bridging the twig anchor directly into the leaf base.
            let pc = lin(pal::mix(pal::STEM_GREEN, col, 0.4));
            let pet_tan = [side.x, side.y, side.z, 1.0];
            let pw = (len * 0.025).clamp(0.001, 0.004);
            tri(&mut lp, &mut ln, &mut lc, anchor, leaf_base + side * pw, leaf_base - side * pw, pc, pc, pc);
            lr.extend([[0.0, phase]; 3]);
            lu.extend([[0.5, 0.98]; 3]);
            lt.extend([pet_tan; 3]);
        }
    }

    let sway = if lp.is_empty() { LeafSway::default() } else { LeafSway { rest: lp.clone(), reach: lr } };
    let mut leaf_mesh = super::tree_shapes::with_uvs(build_mesh(lp, ln, lc), lu);
    lt.resize(leaf_mesh.count_vertices(), [1.0, 0.0, 0.0, 1.0]);
    leaf_mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, lt);
    (leaf_mesh, sway)
}

/// The plant's petal and ripe-fruit colours, fixed by its custom surface style or DNA.
fn flower_colours(p: &Plant) -> (Color, Color) {
    if let Some(s) = &p.custom_surface {
        return (
            Color::srgb(s.petal_color[0], s.petal_color[1], s.petal_color[2]),
            Color::srgb(s.fruit_color[0], s.fruit_color[1], s.fruit_color[2]),
        );
    }
    let petal = pal::FLOWER_PETALS[((p.dna.value(crate::sim::genes::Gene::Hue) * 97.0) as usize) % pal::FLOWER_PETALS.len()];
    let ripe = pal::FRUIT_RIPE_KINDS[((p.dna.value(crate::sim::genes::Gene::SeedNumber) * 31.0) as usize) % pal::FRUIT_RIPE_KINDS.len()];
    (petal, ripe)
}

/// Both faces of a triangle (the stem material draws one side only).
#[allow(clippy::too_many_arguments)]
fn tri2(p: &mut Vec<[f32; 3]>, n: &mut Vec<[f32; 3]>, c: &mut Vec<[f32; 4]>, a: Vec3, b: Vec3, d: Vec3, ca: [f32; 4], cb: [f32; 4], cd: [f32; 4]) {
    tri(p, n, c, a, b, d, ca, cb, cd);
    tri(p, n, c, a, d, b, ca, cd, cb);
}

/// A sculpted 3D flower bud, cupped 5-petal blossom with sepal calyx, or hanging plump fruit/pod
/// at the top of a shoot (b), shaded with `bake_shade` to match the 0.0.44 3D botanical flora.
#[allow(clippy::too_many_arguments)]
fn flower_mesh(
    p: &mut Vec<[f32; 3]>,
    n: &mut Vec<[f32; 3]>,
    c: &mut Vec<[f32; 4]>,
    f: &Flower,
    b: Vec3,
    axis: Vec3,
    side: Vec3,
    up2: Vec3,
    r: f32,
    petal: Color,
    stamen: Color,
    ripe: Color,
    travel: crate::sim::species::SeedTravel,
    morph: Option<&Morphology>,
) {
    let petals = morph.map(|m| m.flower_petals.clamp(3, 10) as usize).unwrap_or(5);
    let fl_scale = morph.map(|m| m.flower_size).unwrap_or(1.0);
    let fr_scale = morph.map(|m| m.fruit_size).unwrap_or(1.0);
    let around = |k: f32| side * k.cos() + up2 * k.sin();
    let calyx_col = lin(pal::mix(pal::STEM_GREEN, pal::FLOWER_BUD, 0.45));
    let shaded = |col: [f32; 4], nrm: Vec3, ao: f32| mul_tint(col, bake_shade(nrm, ao));
    match f.stage {
        Stage::Bud => {
            // Green 5-sepal calyx cup hugging a swelling petal-tinted bud dome.
            let grow = 0.65 + 0.35 * (f.days / crate::sim::bloom::BUD_DAYS).clamp(0.0, 1.0);
            let w = (r * 2.0).max(0.0075) * grow * fl_scale;
            let mid = b + axis * (w * 1.35);
            let tip = b + axis * (w * 2.9);
            let bud_col = lin(pal::mix(pal::FLOWER_BUD, petal, 0.35 * grow));
            for k in 0..5 {
                let (t0, t1) = (k as f32 / 5.0 * std::f32::consts::TAU, (k + 1) as f32 / 5.0 * std::f32::consts::TAU);
                let (q0, q1) = (mid + around(t0) * w, mid + around(t1) * w);
                let n_low = (q0 - b).cross(q1 - b).normalize_or(axis);
                let n_top = (tip - q0).cross(q1 - q0).normalize_or(axis);
                let c_base = shaded(calyx_col, n_low, 0.78);
                let c_mid = shaded(calyx_col, n_low, 0.94);
                let c_tip = shaded(bud_col, n_top, 1.04);
                tri(p, n, c, b, q0, q1, c_base, c_mid, c_mid);
                tri(p, n, c, q0, tip, q1, c_mid, c_tip, c_mid);
            }
        }
        Stage::Open => {
            // Pedicel stalk + green sepal calyx + cupped 3D cambered petals + domed stamen heart.
            let pr = (r * 4.5).clamp(0.024, 0.048) * fl_scale;
            let centre = b + axis * (pr * 0.32);
            // Green calyx cup under the petals.
            let cal_r = pr * 0.36;
            let cal_rim = b + axis * (pr * 0.24);
            for k in 0..5 {
                let (t0, t1) = (k as f32 / 5.0 * std::f32::consts::TAU, (k + 1) as f32 / 5.0 * std::f32::consts::TAU);
                let (q0, q1) = (cal_rim + around(t0) * cal_r, cal_rim + around(t1) * cal_r);
                let nrm = (q0 - b).cross(q1 - b).normalize_or(axis);
                let cb = shaded(calyx_col, nrm, 0.75);
                let cr = shaded(calyx_col, nrm, 0.95);
                tri2(p, n, c, b, q0, q1, cb, cr, cr);
            }
            // Cupped 3D petals (count from Morphology::flower_petals).
            let p_base = lin(shade(petal, 0.84));
            let p_mid = lin(petal);
            let p_tip = lin(shade(petal, 1.08));
            let half_span = (std::f32::consts::PI / petals as f32 * 0.72).clamp(0.24, 0.56);
            for k in 0..petals {
                let a = k as f32 / petals as f32 * std::f32::consts::TAU;
                let out = around(a);
                let l_mid = centre + around(a - half_span) * (pr * 0.56) + axis * (pr * 0.24);
                let r_mid = centre + around(a + half_span) * (pr * 0.56) + axis * (pr * 0.24);
                let m_mid = centre + out * (pr * 0.54) + axis * (pr * 0.14);
                let tip = centre + out * (pr * 1.06) + axis * (pr * 0.16);
                let n1 = (l_mid - centre).cross(m_mid - centre).normalize_or(axis);
                let n2 = (m_mid - l_mid).cross(tip - l_mid).normalize_or(axis);
                let cb = shaded(p_base, n1, 0.84);
                let cm = shaded(p_mid, n1, 0.98);
                let ct = shaded(p_tip, n2, 1.06);
                tri2(p, n, c, centre, l_mid, m_mid, cb, cm, cm);
                tri2(p, n, c, centre, m_mid, r_mid, cb, cm, cm);
                tri2(p, n, c, l_mid, tip, m_mid, cm, ct, cm);
                tri2(p, n, c, m_mid, tip, r_mid, cm, ct, cm);
            }
            // Domed stamen heart.
            let hc = lin(stamen);
            let h_top = centre + axis * (pr * 0.28);
            let h_mid = centre + axis * (pr * 0.12);
            for k in 0..6 {
                let (t0, t1) = (k as f32 / 6.0 * std::f32::consts::TAU, (k + 1) as f32 / 6.0 * std::f32::consts::TAU);
                let (q0, q1) = (h_mid + around(t0) * (pr * 0.24), h_mid + around(t1) * (pr * 0.24));
                let nrm = (q0 - h_top).cross(q1 - h_top).normalize_or(axis);
                let ch = shaded(hc, nrm, 1.05);
                tri2(p, n, c, h_top, q0, q1, ch, ch, ch);
            }
        }
        Stage::Fruit | Stage::Ripe => {
            // Hanging pedicel + plump 3D fruit/pod shaped by the species' seed-travel mode.
            let fr = (0.008 + 0.020 * f.size) * fr_scale;
            let ripen = if f.stage == Stage::Ripe { 1.0 } else { ((f.size - 0.65) / 0.35).clamp(0.0, 1.0) };
            let col = pal::mix(pal::FRUIT_GROWING, ripe, ripen);
            let base_col = lin(col);
            let elong = match travel {
                crate::sim::species::SeedTravel::Pods | crate::sim::species::SeedTravel::Animals => 1.38,
                crate::sim::species::SeedTravel::Drop => 1.05,
                _ => 1.18,
            };
            let hang_y = fr * elong * 1.25;
            let stalk_top = b + axis * 0.004;
            let centre = stalk_top - Vec3::Y * hang_y;
            // Short hanging pedicel stalk.
            let sw = (fr * 0.14).max(0.0014);
            let sc = shaded(calyx_col, side, 0.85);
            tri2(p, n, c, stalk_top - side * sw, stalk_top + side * sw, centre + Vec3::Y * (fr * elong * 0.85), sc, sc, sc);
            // Plump 3D fruit body with baked hemisphere/sun shading.
            let pt = |lat: f32, lon: f32| {
                let rad_xy = fr * lat.sin();
                let rad_y = fr * elong * lat.cos();
                centre + Vec3::Y * rad_y + (side * lon.cos() + up2 * lon.sin()) * rad_xy
            };
            let lats = [0.0, 0.72, 1.55, 2.35, std::f32::consts::PI];
            for la in 0..4 {
                for lo in 0..7 {
                    let (l0, l1) = (lo as f32 / 7.0 * std::f32::consts::TAU, (lo + 1) as f32 / 7.0 * std::f32::consts::TAU);
                    let (a0, a1, b0, b1) = (pt(lats[la], l0), pt(lats[la], l1), pt(lats[la + 1], l0), pt(lats[la + 1], l1));
                    let nrm = (b0 - a0).cross(b1 - a0).normalize_or(Vec3::Y);
                    let ao_a = if la == 0 { 1.06 } else { 0.96 - la as f32 * 0.06 };
                    let ao_b = 0.96 - (la + 1) as f32 * 0.06;
                    let ca = shaded(base_col, nrm, ao_a);
                    let cb = shaded(base_col, nrm, ao_b);
                    tri2(p, n, c, a0, b0, b1, ca, cb, cb);
                    tri2(p, n, c, a0, b1, a1, ca, cb, ca);
                }
            }
        }
    }
}

/// Sculpted 3D carnivorous pitcher trap (`Nepenthes`-style) hanging from a curved tendril off a
/// leaf tip: swollen lime-crimson digestive belly, flared dark-red peristome collar, and rain lid.
fn pitcher_trap_mesh(p: &mut Vec<[f32; 3]>, n: &mut Vec<[f32; 3]>, c: &mut Vec<[f32; 4]>, leaf_tip: Vec3, dir: Vec3, side: Vec3, leaf_len: f32) {
    let s = (leaf_len * 0.32).clamp(0.016, 0.046);
    let tendril_mid = leaf_tip + dir * (s * 0.35) - Vec3::Y * (s * 0.75);
    let base = leaf_tip + dir * (s * 0.45) - Vec3::Y * (s * 1.45);
    let shaded = |col: Color, nrm: Vec3, ao: f32| mul_tint(lin(col), bake_shade(nrm, ao));
    // Curved tendril cord from leaf tip to pitcher bottom.
    let tw = (s * 0.08).max(0.0012);
    let tc = shaded(pal::mix(pal::STEM_GREEN, pal::PITCHER_RIM, 0.35), side, 0.88);
    tri2(p, n, c, leaf_tip - side * tw, leaf_tip + side * tw, tendril_mid, tc, tc, tc);
    tri2(p, n, c, tendril_mid - side * tw, tendril_mid + side * tw, base, tc, tc, tc);
    // Upright pitcher cup (4 vertical rings: base -> swollen belly -> waist -> flared peristome lip).
    let rings = [
        (0.00 * s, 0.14 * s, pal::mix(pal::PITCHER_BELLY, pal::PITCHER_RIM, 0.25), 0.78f32),
        (0.42 * s, 0.44 * s, pal::PITCHER_BELLY, 0.92),
        (0.82 * s, 0.34 * s, pal::mix(pal::PITCHER_BELLY, pal::PITCHER_RIM, 0.45), 0.98),
        (1.06 * s, 0.46 * s, pal::PITCHER_RIM, 1.06),
    ];
    let fwd = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::Z);
    let right = Vec3::Y.cross(fwd).normalize_or(Vec3::X);
    let pt = |y: f32, r: f32, k: usize| {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        base + Vec3::Y * y + (right * a.cos() + fwd * a.sin()) * r
    };
    for lv in 0..3 {
        let (y0, r0, col0, ao0) = rings[lv];
        let (y1, r1, col1, ao1) = rings[lv + 1];
        for k in 0..6 {
            let (a0, a1) = (pt(y0, r0, k), pt(y0, r0, k + 1));
            let (b0, b1) = (pt(y1, r1, k), pt(y1, r1, k + 1));
            let nrm = (b0 - a0).cross(b1 - a0).normalize_or(Vec3::Y);
            let (c0, c1) = (shaded(col0, nrm, ao0), shaded(col1, nrm, ao1));
            tri2(p, n, c, a0, b0, b1, c0, c1, c1);
            tri2(p, n, c, a0, b1, a1, c0, c1, c0);
        }
    }
    // Overhanging rain lid arching over the pitcher mouth.
    let hinge = base + Vec3::Y * (1.06 * s) - fwd * (0.42 * s);
    let lid_l = hinge + fwd * (0.42 * s) - right * (0.34 * s) + Vec3::Y * (0.26 * s);
    let lid_r = hinge + fwd * (0.42 * s) + right * (0.34 * s) + Vec3::Y * (0.26 * s);
    let lid_tip = hinge + fwd * (0.86 * s) + Vec3::Y * (0.20 * s);
    let lid_c = shaded(pal::mix(pal::PITCHER_BELLY, pal::PITCHER_RIM, 0.55), Vec3::Y, 1.06);
    tri2(p, n, c, hinge, lid_l, lid_tip, lid_c, lid_c, lid_c);
    tri2(p, n, c, hinge, lid_tip, lid_r, lid_c, lid_c, lid_c);
}

/// Colour, length and width (in stem radii) of a shoot tip.
fn tip_look(starved: f32, resting: bool) -> (Color, f32, f32) {
    if resting {
        (pal::WINTER_BUD, 4.5, 1.25)
    } else if starved >= 3.0 {
        (pal::TIP_STARVED, 2.5, 0.8)
    } else {
        (pal::TIP_FRESH, 5.0, 1.0)
    }
}

/// Aphids around the upper part of an internode (from a to b), spiralling round the stem.
#[allow(clippy::too_many_arguments)]
fn aphid_colony(p: &mut Vec<[f32; 3]>, n: &mut Vec<[f32; 3]>, c: &mut Vec<[f32; 4]>, seed: u32, a: Vec3, b: Vec3, side: Vec3, up2: Vec3, r: f32, pests: f32) {
    let count = 4 + (pests.min(1.0) * 18.0) as u32;
    let axis = (b - a).normalize_or_zero();
    for k in 0..count {
        let t = 0.45 + hash01(seed, 200 + k) * 0.55;
        let ang = hash01(seed, 300 + k) * std::f32::consts::TAU;
        let out = side * ang.cos() + up2 * ang.sin();
        let size = 0.007 + hash01(seed, 400 + k) * 0.004;
        let centre = a.lerp(b, t) + out * (r + size * 0.6);
        // A small pear-shaped body: an elongated octahedron along the stem.
        let body = if hash01(seed, 500 + k) < 0.15 { pal::APHID_DARK } else { pal::APHID };
        let top = lin(shade(body, 1.08));
        let bot = lin(shade(body, 0.8));
        let along = axis * size * 1.4;
        let w1 = out * size;
        let w2 = out.cross(axis).normalize_or_zero() * size * 0.8;
        let (head, tail) = (centre + along * 0.7, centre - along);
        let ring = [centre + w1, centre + w2, centre - w1 * 0.3, centre - w2];
        for q in 0..4 {
            let (r0, r1) = (ring[q], ring[(q + 1) % 4]);
            tri(p, n, c, head, r0, r1, top, top, top);
            tri(p, n, c, tail, r1, r0, bot, bot, bot);
        }
        // A crowded colony raises winged aphids to fly off and start new ones: two pale,
        // see-through-looking wings held back over the body.
        if pests > 0.55 && hash01(seed, 600 + k) < 0.18 {
            let wing = lin(pal::APHID_WING);
            let root = centre + w1 * 0.9;
            for s in [-1.0f32, 1.0] {
                let tip = root - along * 2.0 + w2 * (s * 1.6) + w1 * 0.8;
                tri(p, n, c, root, tip, root - along * 1.2 + w2 * (s * 0.4), wing, wing, wing);
            }
        }
    }
}

/// Honeydew: sticky, shining drops aphids leave on the leaf below them, once the damage shows.
#[allow(clippy::too_many_arguments)]
fn honeydew(p: &mut Vec<[f32; 3]>, n: &mut Vec<[f32; 3]>, c: &mut Vec<[f32; 4]>, seed: u32, base: Vec3, dir: Vec3, side: Vec3, normal: Vec3, len: f32, sapped: f32) {
    if sapped < 0.3 {
        return;
    }
    let drops = 1 + ((sapped - 0.3) * 4.0) as u32;
    let hi = lin(pal::HONEYDEW);
    let lo = lin(shade(pal::HONEYDEW, 0.75));
    for k in 0..drops.min(3) {
        let t = 0.25 + 0.55 * hash01(seed, 1100 + k);
        let s = (hash01(seed, 1120 + k) - 0.5) * 0.3;
        let r = (0.0012 + 0.001 * hash01(seed, 1140 + k)) * (len / 0.08).clamp(0.6, 1.4);
        let centre = base + dir * (len * t) + side * (len * s) + normal * (len * 0.06 + r * 0.6);
        let ring = [side * r, dir * r, -side * r, -dir * r];
        let top = centre + normal * (r * 0.9);
        for q in 0..4 {
            tri(p, n, c, top, centre + ring[q], centre + ring[(q + 1) % 4], hi, lo, lo);
        }
    }
}

/// Woken buds glow gold, pinched buds are dark red, the growing tips are marked lightly.
/// With Ctrl held over a node or leaf, the branch a prune there would cut is outlined.
fn draw_bud_marks(sim: Res<Sim>, mut gizmos: Gizmos, hover: Res<super::interact::Hover>, keys: Res<ButtonInput<KeyCode>>) {
    let p = &sim.0.player;
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    match (ctrl, hover.target) {
        (true, super::interact::HoverTarget::Leaf(idx)) => {
            if let Some(ph) = p.phytomers.get(idx).filter(|ph| !ph.dead) {
                if let Some(l) = ph.leaf.as_ref().or(ph.dead_frond.as_ref()) {
                    let handle = ph.top().lerp(l.pos, 1.25);
                    gizmos.line(ph.top(), l.pos, pal::PRUNE_PREVIEW);
                    gizmos.sphere(Isometry3d::from_translation(handle), 0.008, pal::PRUNE_PREVIEW);
                }
            }
        }
        (true, super::interact::HoverTarget::Node(root)) if p.can_prune_stem(root) => {
            for i in subtree(p, root) {
                let ph = &p.phytomers[i];
                gizmos.line(ph.base, ph.top(), pal::PRUNE_PREVIEW);
            }
            if let Some(ph) = p.phytomers.get(root) {
                gizmos.sphere(Isometry3d::from_translation(ph.base), 0.008, pal::PRUNE_PREVIEW);
            }
        }
        _ => {}
    }
    // The toxin ring, the fungal network and the steering marks are drawn in signals.rs.
    for (i, ph) in p.living() {
        let pos = ph.top();
        let s = 0.006;
        if ph.axil == Bud::Dormant && ph.woken {
            gizmos.sphere(Isometry3d::from_translation(pos), s, Color::srgb(1.0, 0.8, 0.2));
        } else if ph.axil == Bud::Pinched {
            gizmos.sphere(Isometry3d::from_translation(pos), s, Color::srgb(0.6, 0.15, 0.1));
        }
        if ph.pests > 0.05 {
            // A faint lime ring around an aphid colony, so it can be found from further away.
            gizmos.sphere(Isometry3d::from_translation(pos - (ph.top() - ph.base) * 0.25), s * 2.6, pal::APHID.with_alpha(0.7));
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

/// The living phytomers of the branch rooted at `root` (it and everything above it). Children
/// always come after their parent in the list, as in `Plant::subtree_stats`.
pub fn subtree(p: &Plant, root: usize) -> Vec<usize> {
    let n = p.phytomers.len();
    if root >= n || p.phytomers[root].dead {
        return Vec::new();
    }
    let mut in_tree = vec![false; n];
    in_tree[root] = true;
    let mut out = vec![root];
    for i in root + 1..n {
        if let Some(parent) = p.phytomers[i].parent {
            in_tree[i] = in_tree[parent];
        }
        if in_tree[i] && !p.phytomers[i].dead {
            out.push(i);
        }
    }
    out
}

#[cfg(test)]
mod sway_tests {
    use super::*;

    #[test]
    fn prune_preview_matches_the_branch_stats() {
        let mut p = Plant::new(crate::sim::dna::Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), Vec3::ZERO);
        let mut field = crate::sim::light::LightField::new(16, 16, 0.5, 24, 0.25);
        let soil = crate::sim::soil::Soil::generate(16, 16, 0.5, 1);
        let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(7);
        // The same days as the simulation's own plant tests.
        for _ in 0..60 {
            field.clear();
            p.refresh_geometry();
            p.deposit_leaves(&mut field);
            p.update_light(&field);
            p.compute_demand(&soil, 1.0, 20.0);
            let (w, n) = (p.water_demand, p.n_demand);
            p.step(w, n, 35.0, 20.0, 15.0, crate::sim::biome::Rest::None, &mut rng, &field);
        }
        assert!(p.living().count() > 3, "the test plant should have grown");
        for (i, _) in p.living() {
            assert_eq!(subtree(&p, i).len(), p.subtree_stats(i).nodes, "node {i}");
        }
    }

    #[test]
    fn breeze_is_small_and_bounded() {
        for k in 0..200 {
            let v = breeze(k as f32 * 0.37, k as f32, 0.24);
            assert!(v.length() < 0.35, "{v:?}");
        }
    }

    #[test]
    fn sculpted_flowers_fruit_and_palm_fern_habits_build_cleanly() {
        use crate::sim::species::{SPECIES, SeedTravel};
        // All 4 flower/fruit stages build valid non-empty 3D meshes.
        for stage in [Stage::Bud, Stage::Open, Stage::Fruit, Stage::Ripe] {
            for travel in [SeedTravel::Pods, SeedTravel::Animals, SeedTravel::Drop, SeedTravel::Water] {
                let (mut p, mut n, mut c) = (Vec::new(), Vec::new(), Vec::new());
                let f = Flower { node: 0, stage, days: 5.0, size: 0.8, starved: 0, took_tip: true };
                flower_mesh(&mut p, &mut n, &mut c, &f, Vec3::Y, Vec3::Y, Vec3::X, Vec3::Z, 0.008, Color::WHITE, pal::FLOWER_HEART, Color::srgb(0.8, 0.2, 0.1), travel, None);
                assert!(!p.is_empty(), "{stage:?} / {travel:?}");
                assert_eq!(p.len(), n.len());
                assert_eq!(p.len(), c.len());
            }
        }
        // Palm (Mauritia flexuosa) and Fern (Nephrolepis exaltata) player plants build cleanly with organ kits.
        let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(49);
        for (idx, row) in SPECIES.iter().enumerate() {
            let dna = row.random_dna(&mut rng);
            let mut pl = Plant::new(dna, Vec3::ZERO);
            pl.species = Some(idx as u16);
            let kit = organs::kit(row.binomial);
            let (stems, bark, leaves, _sway) = plant_meshes_swaying(&pl, kit);
            assert!(bark.count_vertices() > 0, "bark for {}", row.binomial);
            assert!(stems.count_vertices() > 0, "stems/tips for {}", row.binomial);
            assert!(leaves.count_vertices() > 0, "leaves for {}", row.binomial);
        }
        // Carnivorous pitcher traps add 3D pitcher geometry to `stems`.
        let mut cp = Plant::new(crate::sim::dna::Dna::from_str(""), Vec3::ZERO);
        cp.phytomers[0].leaf.as_mut().unwrap().age = 10.0;
        let (s_plain, _, _, _) = plant_meshes_swaying(&cp, None);
        cp.body.nutrients.carnivorous = true;
        let (s_traps, _, _, _) = plant_meshes_swaying(&cp, None);
        assert!(s_traps.count_vertices() > s_plain.count_vertices() + 30, "pitcher trap 3D geometry added");
    }
}