//! Instanced 3D multi-part renderer for all non-player plants (neighbours and forest-floor
//! understory), matching the hero plant's 3D framework + optional organ-skin wrapping pipeline.
//!
//! - **Layer 1 (Standalone 3D Framework):** Every plant stands on a grounded 3D skeleton
//!   (`flora_mesh::BodyPlan`: root flare + branching wood/stems + 3D cupped foliage/fronds).
//!   Plants without textures render cleanly unskinned using baked hemisphere/sun/AO shading.
//! - **Layer 2 (Optional Organ-Skin Wrapping):** Whenever a species has an `OrganCard` in
//!   `organs.rs`, its leaf cutout and bark strip wrap automatically onto the exact same 3D
//!   skeleton using the hero plant's `organs::tint()` pipeline.

use super::below::GroundCut;
use super::flora_mesh::{self, BodyPlan, LeafWrap, VARIANTS};
use super::gaea::GaeaView;
use super::organs::{self, OrganCard};
use super::palette::{self as pal, hash01, mix};
use super::paper::{PaperLook, PaperVeil};
use super::plant_render::species_green;
use super::{DayTicked, Layer, Phase, Sim};
use crate::sim::climate::Season;
use crate::sim::rival::Rival;
use crate::sim::structure::{GrowthForm, VectorKind};
use crate::sim::World;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

/// The 3D multi-part flora renderer is active whenever Paper Look is on (all biomes).
pub fn flora_active(look: Res<PaperLook>) -> bool {
    look.0
}

pub struct FloraRenderPlugin;

impl Plugin for FloraRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_flora)
            .add_systems(
                Update,
                (
                    sync_flora,
                    place_understory_3d,
                    veil_flora.after(sync_flora),
                    sway_flora.after(sync_flora).after(place_understory_3d),
                    cutaway_flora.after(sync_flora),
                    hide_classic_when_flora,
                ),
            );
    }
}

/// Visual look buckets for foliage:
/// 0 = healthy, 1 = thirsty, 2 = failing, 3 = short of nitrogen, 4 = veil (see-through in front of player),
/// 5 = poisoned by root toxins, 6 = autumn deciduous gold/amber.
const LOOKS: usize = 7;
const VEIL: usize = 4;
const POISONED: usize = 5;
const AUTUMN: usize = 6;
const VEIL_ALPHA: f32 = 0.26;
/// Distinct hue buckets for unskinned species so unskinned neighbours still show natural green variety.
const UNSKINNED_HUES: usize = 6;

#[derive(Component)]
struct FloraRoot {
    yaw: f32,
    lean_x: f32,
    lean_z: f32,
    height: f32,
    phase: f32,
}

#[derive(Component)]
struct FloraWood;

#[derive(Component)]
struct FloraFoliage;

#[derive(Component)]
struct FloraFlowers;

#[derive(Component)]
struct FloraFruit;

#[derive(Component)]
struct FloraShadow;

#[derive(Component)]
struct FloraUnderstory {
    yaw: f32,
    height: f32,
    phase: f32,
}

/// Cached GPU resources for a single skinned species (`OrganCard`).
struct SpeciesSkin {
    leaf_mats: [Handle<StandardMaterial>; LOOKS],
    bark_mat: Option<Handle<StandardMaterial>>,
    /// Per `(BodyPlan, variant)` wrapped `foliage_card` mesh built lazily on demand.
    card_meshes: HashMap<(BodyPlan, usize), Handle<Mesh>>,
}

struct ShownPlant {
    root: Entity,
    wood: Entity,
    foliage: Entity,
    flowers: Entity,
    fruit: Entity,
    shadow: Entity,
    plan: BodyPlan,
    skin_key: Option<&'static str>,
    look: usize,
}

#[derive(Clone)]
struct FrameMeshes {
    wood: Handle<Mesh>,
    foliage_unskinned: Handle<Mesh>,
    flowers: Handle<Mesh>,
    fruit: Handle<Mesh>,
}

const FLOWER_PALETTE: [Color; 6] = [
    Color::srgb(0.96, 0.93, 0.84), // warm cream-white (gardenia, cinchona, phalaenopsis)
    Color::srgb(0.95, 0.80, 0.24), // golden-yellow (cananga, oncidium, spondias)
    Color::srgb(0.94, 0.44, 0.24), // coral-orange (warszewiczia, vriesea)
    Color::srgb(0.90, 0.46, 0.68), // orchid-pink (cattleya, couroupita)
    Color::srgb(0.62, 0.48, 0.88), // violet-blue (vanda)
    Color::srgb(0.84, 0.22, 0.24), // crimson-scarlet (bromeliad, tropical blossom)
];

const FRUIT_PALETTE: [Color; 4] = [
    Color::srgb(0.82, 0.24, 0.18), // ripe crimson berry/drupe
    Color::srgb(0.92, 0.66, 0.18), // golden mango/palm fruit
    Color::srgb(0.34, 0.20, 0.42), // dark acai/plum cluster
    Color::srgb(0.54, 0.36, 0.20), // woody pod/nut (brazil nut, sandbox)
];

#[derive(Resource)]
struct FloraAssets {
    /// Pre-built standalone (unskinned) 3D meshes per `(BodyPlan, variant)`.
    frames: HashMap<(BodyPlan, usize), FrameMeshes>,
    /// Unskinned wood materials: woody bark, herbaceous green stem, sage cactus body, and translucent veil wood.
    wood_bark: Handle<StandardMaterial>,
    wood_stem: Handle<StandardMaterial>,
    wood_cactus: Handle<StandardMaterial>,
    wood_veil: Handle<StandardMaterial>,
    /// Unskinned foliage materials: `[hue_bucket][look]`.
    unskinned_foliage: Vec<[Handle<StandardMaterial>; LOOKS]>,
    /// Unskinned 3D flower & fruit materials (ready to accept future flower/fruit textures).
    flower_mats: [Handle<StandardMaterial>; 6],
    fruit_mats: [Handle<StandardMaterial>; 4],
    /// Optional per-species organ skins, created lazily only for species present in the plot.
    skins: HashMap<&'static str, SpeciesSkin>,
    /// Soft grounded contact shadow disc shared by all neighbours.
    shadow_mesh: Handle<Mesh>,
    shadow_mat: Handle<StandardMaterial>,
    /// Currently spawned neighbour plants, keyed by `Rival::id`.
    shown: HashMap<u32, ShownPlant>,
}

fn setup_flora(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut frames = HashMap::new();
    for plan in BodyPlan::ALL {
        for v in 0..VARIANTS {
            let (wood, fol) = flora_mesh::build_unskinned(plan, v);
            let fl = flora_mesh::build_flowers(plan, v);
            let fr = flora_mesh::build_fruit(plan, v);
            frames.insert(
                (plan, v),
                FrameMeshes {
                    wood: meshes.add(wood),
                    foliage_unskinned: meshes.add(fol),
                    flowers: meshes.add(fl),
                    fruit: meshes.add(fr),
                },
            );
        }
    }

    // Standalone unskinned wood/stem materials (work with zero textures).
    let wood_bark = materials.add(StandardMaterial {
        base_color: pal::BARK_OLD,
        perceptual_roughness: 0.92,
        ..default()
    });
    let wood_stem = materials.add(StandardMaterial {
        base_color: pal::STEM_GREEN,
        perceptual_roughness: 0.85,
        ..default()
    });
    let wood_cactus = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.56, 0.36),
        perceptual_roughness: 0.80,
        ..default()
    });
    let wood_veil = materials.add(StandardMaterial {
        base_color: pal::BARK_OLD.with_alpha(VEIL_ALPHA),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.92,
        ..default()
    });

    // Standalone unskinned foliage materials across natural green hues and 7 looks,
    // wearing the shared procedural paper-craft leaf albedo + normal map for tactile matte relief.
    let (paper_albedo_img, paper_normal_img) = super::paper_leaf::build_shared_paper_leaf_textures();
    let paper_albedo = images.add(paper_albedo_img);
    let paper_normal = images.add(paper_normal_img);
    let mut unskinned_foliage = Vec::with_capacity(UNSKINNED_HUES);
    for h in 0..UNSKINNED_HUES {
        let base_green = species_green((h as f32 + 0.5) / UNSKINNED_HUES as f32);
        let arr = std::array::from_fn(|k| {
            let col = unskinned_look_color(base_green, k);
            materials.add(StandardMaterial {
                base_color: col,
                base_color_texture: Some(paper_albedo.clone()),
                normal_map_texture: Some(paper_normal.clone()),
                alpha_mode: if k == VEIL { AlphaMode::Blend } else { AlphaMode::Opaque },
                perceptual_roughness: super::paper_leaf::PAPER_LEAF_ROUGHNESS,
                reflectance: super::paper_leaf::PAPER_LEAF_REFLECTANCE,
                double_sided: true,
                cull_mode: None,
                ..default()
            })
        });
        unskinned_foliage.push(arr);
    }

    let shadow_mesh = meshes.add(shadow_disc());
    let shadow_tex = images.add(shadow_image());
    let shadow_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.14, 0.11, 0.07, 0.50),
        base_color_texture: Some(shadow_tex),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        depth_bias: 40.0,
        ..default()
    });

    let flower_mats = std::array::from_fn(|i| {
        materials.add(StandardMaterial {
            base_color: FLOWER_PALETTE[i],
            perceptual_roughness: 0.62,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    });
    let fruit_mats = std::array::from_fn(|i| {
        materials.add(StandardMaterial {
            base_color: FRUIT_PALETTE[i],
            perceptual_roughness: 0.50,
            ..default()
        })
    });

    commands.insert_resource(FloraAssets {
        frames,
        wood_bark,
        wood_stem,
        wood_cactus,
        wood_veil,
        unskinned_foliage,
        flower_mats,
        fruit_mats,
        skins: HashMap::new(),
        shadow_mesh,
        shadow_mat,
        shown: HashMap::new(),
    });
}

fn unskinned_look_color(base: Color, look: usize) -> Color {
    match look {
        0 => base,
        1 => mix(base, pal::LEAF_DRY, 0.45),
        2 => mix(base, pal::LEAF_DEAD, 0.60),
        3 => mix(base, pal::LEAF_PALE, 0.45),
        VEIL => base.with_alpha(VEIL_ALPHA),
        POISONED => mix(base, pal::TOXIN, 0.52),
        AUTUMN => mix(base, pal::LEAF_YELLOW, 0.65),
        _ => base,
    }
}

fn skinned_look_color_mean(mean: Color, look: usize) -> Color {
    let target = match look {
        0 => return Color::WHITE,
        1 => mix(mean, pal::LEAF_DRY, 0.45),
        2 => mix(mean, pal::LEAF_DEAD, 0.60),
        3 => mix(mean, pal::LEAF_PALE, 0.42),
        VEIL => return Color::srgba(1.0, 1.0, 1.0, VEIL_ALPHA),
        POISONED => mix(mean, pal::TOXIN, 0.55),
        AUTUMN => mix(mean, pal::LEAF_YELLOW, 0.68),
        _ => return Color::WHITE,
    };
    let t = organs::tint(target, mean);
    Color::linear_rgba(t[0], t[1], t[2], 1.0)
}

/// Ensure a species' optional organ skin (custom Plant Studio override if saved in `plants/<slug>/`,
/// else built-in `OrganCard`) is cached and return its wrapped foliage mesh + materials.
#[allow(clippy::too_many_arguments)]
fn ensure_skin_for(
    assets: &mut FloraAssets,
    binomial: &'static str,
    static_kit: Option<&'static OrganCard>,
    custom_org: Option<&super::custom_tex::DynamicOrgan>,
    plan: BodyPlan,
    variant: usize,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Option<(Handle<Mesh>, Handle<StandardMaterial>, Option<Handle<StandardMaterial>>)> {
    let has_custom_leaf = custom_org.and_then(|o| o.leaf_handle.as_ref()).is_some();
    if !has_custom_leaf && static_kit.is_none() {
        return None;
    }
    let wrap = if let Some(co) = custom_org.filter(|o| o.leaf_handle.is_some()) {
        LeafWrap { blade: co.view.blade, half: co.view.half, leaf_u: co.view.leaf_u }
    } else if let Some(k) = static_kit {
        LeafWrap { blade: k.blade, half: k.half, leaf_u: k.leaf_u }
    } else {
        return None;
    };
    let skin = assets.skins.entry(binomial).or_insert_with(|| {
        let (leaf_img, leaf_normal) = if let Some(co) = custom_org.filter(|o| o.leaf_handle.is_some()) {
            (co.leaf_handle.clone(), co.leaf_normal_handle.clone())
        } else if let Some(k) = static_kit {
            super::paper_leaf::load_leaf_with_normal(images, k.binomial, k.leaf)
        } else {
            (None, None)
        };
        let bark_img = custom_org
            .and_then(|o| o.bark_handle.clone())
            .or_else(|| static_kit.and_then(|k| k.bark).and_then(|b| super::textures::load(images, "bark", b)));
        let mean = if let Some(co) = custom_org.filter(|o| o.leaf_handle.is_some()) {
            co.view.leaf_colour()
        } else {
            static_kit.map(|k| k.leaf_colour()).unwrap_or(Color::srgb(0.35, 0.52, 0.26))
        };
        let leaf_mats = std::array::from_fn(|k| {
            materials.add(StandardMaterial {
                base_color: skinned_look_color_mean(mean, k),
                base_color_texture: leaf_img.clone(),
                normal_map_texture: leaf_normal.clone(),
                alpha_mode: if k == VEIL { AlphaMode::Blend } else { AlphaMode::Mask(0.5) },
                perceptual_roughness: super::paper_leaf::PAPER_LEAF_ROUGHNESS,
                reflectance: super::paper_leaf::PAPER_LEAF_REFLECTANCE,
                double_sided: true,
                cull_mode: None,
                ..default()
            })
        });
        let bark_mat = bark_img.map(|img| {
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(img),
                perceptual_roughness: 0.92,
                ..default()
            })
        });
        SpeciesSkin { leaf_mats, bark_mat, card_meshes: HashMap::new() }
    });
    let mesh = skin
        .card_meshes
        .entry((plan, variant))
        .or_insert_with(|| meshes.add(flora_mesh::build_card_foliage(plan, variant, wrap)))
        .clone();
    Some((mesh, skin.leaf_mats[0].clone(), skin.bark_mat.clone()))
}

/// Ensure a species' optional `OrganCard` skin (materials + wrapped foliage mesh) is cached.
fn ensure_skin(
    assets: &mut FloraAssets,
    kit: &'static OrganCard,
    plan: BodyPlan,
    variant: usize,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> (Handle<Mesh>, Handle<StandardMaterial>, Option<Handle<StandardMaterial>>) {
    ensure_skin_for(assets, kit.binomial, Some(kit), None, plan, variant, meshes, materials, images).expect("static kit")
}

/// Optional static binomial for a rival (from `species_db` or `species::catalog`, decoupled from `FLORA`).
fn binomial_for(r: &Rival, w: &World) -> Option<&'static str> {
    let name = &w.species.get(r.species as usize)?.name;
    if let Some(info) = super::species_db::lookup(name) {
        return Some(info.binomial);
    }
    crate::sim::species::catalog_by_binomial(name).map(|c| c.binomial)
}

fn is_fern_binomial(binomial: &str) -> bool {
    binomial.starts_with("Nephrolepis")
        || binomial.starts_with("Asplenium")
        || binomial.starts_with("Adiantum")
        || binomial.starts_with("Pteris")
        || binomial.starts_with("Platycerium")
}

/// Optional `OrganCard` for a rival, if its binomial has an organ art card.
fn kit_for(r: &Rival, w: &World) -> Option<&'static OrganCard> {
    let name = &w.species.get(r.species as usize)?.name;
    organs::kit(name)
}

/// Choose the 3D `BodyPlan` for a rival purely from its age, `PlantBody`, binomial skin hints, and biome.
fn plan_for(r: &Rival, w: &World, rf: bool) -> BodyPlan {
    use crate::sim::biome::Biome;
    if super::rival_render::seedling_age(r.age) {
        return BodyPlan::Seedling;
    }
    let bin = w.species.get(r.species as usize).map(|s| s.name.as_str());
    match r.body.growth_form {
        GrowthForm::SingleCrown => return BodyPlan::Palm,
        GrowthForm::SingleTip => return BodyPlan::Vine,
        GrowthForm::Rosette => {
            if bin.is_some_and(is_fern_binomial) {
                return BodyPlan::Fern;
            }
            if r.body.nutrients.epiphyte {
                return BodyPlan::AirPlant;
            }
            if r.body.tissue == VectorKind::Succulent {
                return BodyPlan::SucculentRosette;
            }
        }
        GrowthForm::Branching => {}
    }
    let tall = r.body.is_tall();
    let low = r.body.is_low();
    match w.biome() {
        Biome::Desert => {
            if tall { BodyPlan::ColumnarCactus } else if !low { BodyPlan::DesertScrub } else { BodyPlan::SucculentRosette }
        }
        Biome::Wetland => {
            if tall && hash01(r.species, 41) < 0.65 { BodyPlan::CypressTree }
            else if tall { BodyPlan::BroadleafTree }
            else if !low { BodyPlan::Shrub }
            else { BodyPlan::ReedClump }
        }
        Biome::Alpine => {
            if tall && hash01(r.species, 41) < 0.60 { BodyPlan::Krummholz }
            else if tall { BodyPlan::Conifer }
            else if !low { BodyPlan::Krummholz }
            else { BodyPlan::CushionPlant }
        }
        Biome::Rainforest | Biome::Woodland => {
            if tall && rf && hash01(r.species, 41) < 1.0 / 6.0 { BodyPlan::Palm }
            else if tall && !rf && !r.deciduous() { BodyPlan::Conifer }
            else if tall { BodyPlan::BroadleafTree }
            else if !low { BodyPlan::Shrub }
            else { BodyPlan::Herb }
        }
    }
}

/// Deterministic botanical flower colour index per species.
fn flower_idx(seed: u32, binomial: Option<&str>) -> usize {
    if let Some(b) = binomial {
        if b.starts_with("Vanda") { return 4; }
        if b.starts_with("Warszewiczia") || b.starts_with("Vriesea") { return 2; }
        if b.starts_with("Cattleya") || b.starts_with("Couroupita") || b.starts_with("Neoregelia") { return 3; }
        if b.starts_with("Cananga") || b.starts_with("Oncidium") || b.starts_with("Spondias") { return 1; }
        if b.starts_with("Phalaenopsis") || b.starts_with("Gardenia") || b.starts_with("Cinchona") { return 0; }
    }
    ((hash01(seed, 83) * FLOWER_PALETTE.len() as f32) as usize).min(FLOWER_PALETTE.len() - 1)
}

fn fruit_idx(seed: u32, plan: BodyPlan) -> usize {
    match plan {
        BodyPlan::Palm => 2,
        BodyPlan::BroadleafTree if hash01(seed, 89) < 0.45 => 3,
        _ => ((hash01(seed, 91) * FRUIT_PALETTE.len() as f32) as usize).min(FRUIT_PALETTE.len() - 1),
    }
}

fn variant_for(r: &Rival) -> usize {
    ((hash01(r.id, 31) * VARIANTS as f32) as usize).min(VARIANTS - 1)
}

fn hue_bucket(r: &Rival) -> usize {
    ((r.traits.hue * UNSKINNED_HUES as f32) as usize).min(UNSKINNED_HUES - 1)
}

fn look_for(r: &Rival, w: &World, veil: &PaperVeil) -> usize {
    if veil.0.contains(&r.id) {
        return VEIL;
    }
    if super::signals::toxin_harms(w, r) {
        return POISONED;
    }
    let look = r.health.min(r.water_status.clamp(0.0, 1.0) + 0.35);
    if look > 0.7 {
        if r.n_status() < 0.45 {
            3
        } else if r.deciduous() && w.biome() != crate::sim::biome::Biome::Rainforest && w.climate.season() == Season::Autumn {
            AUTUMN
        } else {
            0
        }
    } else if look > 0.35 {
        1
    } else {
        2
    }
}

fn wood_mat_for(assets: &FloraAssets, plan: BodyPlan, skin_key: Option<&'static str>, look: usize) -> Handle<StandardMaterial> {
    if look == VEIL {
        return assets.wood_veil.clone();
    }
    if plan == BodyPlan::ColumnarCactus {
        return assets.wood_cactus.clone();
    }
    if matches!(plan, BodyPlan::Seedling | BodyPlan::Herb | BodyPlan::Fern | BodyPlan::AirPlant | BodyPlan::SucculentRosette | BodyPlan::ReedClump) {
        return assets.wood_stem.clone();
    }
    if let Some(key) = skin_key {
        if let Some(m) = assets.skins.get(key).and_then(|s| s.bark_mat.clone()) {
            return m;
        }
    }
    assets.wood_bark.clone()
}

fn foliage_mat_for(assets: &FloraAssets, r: &Rival, skin_key: Option<&'static str>, look: usize) -> Handle<StandardMaterial> {
    if let Some(key) = skin_key {
        if let Some(s) = assets.skins.get(key) {
            return s.leaf_mats[look].clone();
        }
    }
    assets.unskinned_foliage[hue_bucket(r)][look].clone()
}

/// Compute horizontal and vertical scales for `(wood, foliage)` from a rival's real size.
fn plant_scales(r: &Rival, plan: BodyPlan) -> (Vec3, Vec3, bool) {
    let h = r.height.max(0.08);
    let leafy = if r.deciduous() { r.foliage().clamp(0.0, 1.0) } else { 1.0 };
    let bare = r.deciduous() && leafy < 0.06;
    let rad = match plan {
        BodyPlan::Palm | BodyPlan::ColumnarCactus => (r.crown_r * 0.92).clamp(h * 0.16, h * 0.48),
        BodyPlan::BroadleafTree | BodyPlan::CypressTree => (r.crown_r * 1.05).clamp(h * 0.22, h * 0.85),
        BodyPlan::Conifer | BodyPlan::Krummholz => (r.crown_r * 0.95).clamp(h * 0.18, h * 0.58),
        BodyPlan::Shrub | BodyPlan::DesertScrub => (r.crown_r * 1.10).clamp(h * 0.35, h * 1.05),
        BodyPlan::Herb | BodyPlan::Fern | BodyPlan::AirPlant | BodyPlan::SucculentRosette | BodyPlan::ReedClump | BodyPlan::CushionPlant => (r.crown_r * 1.25).clamp(h * 0.45, h * 1.35),
        BodyPlan::Vine => (r.crown_r * 0.90).clamp(h * 0.16, h * 0.55),
        BodyPlan::Seedling => (r.crown_r * 1.15).clamp(h * 0.45, h * 1.10),
    };
    let wood_rad = match plan {
        BodyPlan::Palm | BodyPlan::ColumnarCactus => (rad * 0.72).clamp(h * 0.12, h * 0.36),
        BodyPlan::BroadleafTree | BodyPlan::Conifer | BodyPlan::CypressTree | BodyPlan::Krummholz => rad.clamp(h * 0.18, h * 0.75),
        _ => rad,
    };
    let fol_w = if bare { 0.0 } else { rad * (0.65 + 0.35 * leafy.sqrt()) };
    (Vec3::new(wood_rad, h, wood_rad), Vec3::new(fol_w, h, fol_w), bare)
}

#[allow(clippy::too_many_arguments)]
fn sync_flora(
    mut commands: Commands,
    sim: Res<Sim>,
    ticked: Res<DayTicked>,
    world_gen: Res<super::saves::WorldGen>,
    (look_res, gaea, veil, bloom_mode): (Res<PaperLook>, Res<GaeaView>, Res<PaperVeil>, Res<super::bloom_split::BloomMode>),
    mut custom_cache: ResMut<super::custom_tex::CustomOrganCache>,
    mut seen: Local<(u64, bool, bool, super::bloom_split::BloomMode, u64)>,
    mut assets: ResMut<FloraAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut tf_q: Query<&mut Transform>,
    mut mat_q: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut vis_q: Query<&mut Visibility>,
) {
    let on = look_res.0;
    let rf = gaea.rainforest;
    let custom_changed = seen.4 != custom_cache.generation;
    let reset = seen.0 != world_gen.0 || seen.1 != on || seen.2 != rf || custom_changed;
    let mode_changed = seen.3 != *bloom_mode;
    if reset || mode_changed {
        *seen = (world_gen.0, on, rf, *bloom_mode, custom_cache.generation);
        if custom_changed {
            assets.skins.clear();
        }
        if reset {
            for (_, sp) in assets.shown.drain() {
                commands.entity(sp.root).despawn();
                commands.entity(sp.shadow).despawn();
            }
        }
    }
    if !on {
        return;
    }
    if !reset && !mode_changed && !ticked.0 && !assets.shown.is_empty() {
        return;
    }

    let w = &sim.0;
    // Keep both living rivals and standing dead snags (`snag_days > 0`) visible so climbing vines
    // never climb thin air.
    let visible: HashSet<u32> = w
        .rivals
        .iter()
        .filter(|r| r.alive || r.snag_days > 0.0)
        .map(|r| r.id)
        .collect();
    assets.shown.retain(|id, sp| {
        if visible.contains(id) {
            true
        } else {
            commands.entity(sp.root).despawn();
            commands.entity(sp.shadow).despawn();
            false
        }
    });

    for r in w.rivals.iter().filter(|r| r.alive || r.snag_days > 0.0) {
        let plan = plan_for(r, w, rf);
        let variant = variant_for(r);
        let binomial = binomial_for(r, w);
        let kit = kit_for(r, w);
        let custom_org = binomial.and_then(|b| {
            let slug = crate::sim::custom::sanitize_slug(b);
            custom_cache.get_or_reload(&slug, &mut images).cloned()
        });
        let has_skin = custom_org.as_ref().and_then(|o| o.leaf_handle.as_ref()).is_some() || kit.is_some();
        let skin_key = if has_skin { binomial.or_else(|| kit.map(|k| k.binomial)) } else { None };
        let lk = look_for(r, w, &veil);
        let ground = super::scene::floor_at(w, r.x, r.z);
        let (wood_scale, fol_scale, base_bare) = plant_scales(r, plan);
        let bare = base_bare || !r.alive;
        let yaw = hash01(r.id, 33) * TAU;
        let lean_x = (hash01(r.id, 37) - 0.5) * 0.05;
        let lean_z = (hash01(r.id, 39) - 0.5) * 0.05;
        let shadow_r = if r.alive { (r.crown_r * 1.15).max(0.12) } else { (r.crown_r * 0.35).max(0.10) };
        let stage = if plan == BodyPlan::Seedling { 0 } else if r.height < 1.2 { 1 } else if r.height < 4.5 { 2 } else { 3 };
        let can_repro = r.alive && !bare && !matches!(plan, BodyPlan::Seedling | BodyPlan::Fern);
        let show_flowers = can_repro && super::bloom_split::rival_blooms(r, w, *bloom_mode, stage);
        let show_fruit = can_repro
            && (*bloom_mode == super::bloom_split::BloomMode::On
                || (*bloom_mode != super::bloom_split::BloomMode::Off && r.seeded_year == w.climate.year() && stage >= 2));

        // Respawn if body plan or skin changed (e.g., seedling -> tree).
        let need_spawn = match assets.shown.get(&r.id) {
            Some(sp) if sp.plan == plan && sp.skin_key == skin_key => false,
            Some(_) => {
                if let Some(old) = assets.shown.remove(&r.id) {
                    commands.entity(old.root).despawn();
                    commands.entity(old.shadow).despawn();
                }
                true
            }
            None => true,
        };

        if need_spawn {
            let fm = assets.frames[&(plan, variant)].clone();
            let fol_mesh = if let Some(b) = skin_key {
                if let Some((card_mesh, _, _)) = ensure_skin_for(&mut assets, b, kit, custom_org.as_ref(), plan, variant, &mut meshes, &mut materials, &mut images) {
                    card_mesh
                } else {
                    fm.foliage_unskinned
                }
            } else {
                fm.foliage_unskinned
            };
            let w_mat = wood_mat_for(&assets, plan, skin_key, lk);
            let f_mat = foliage_mat_for(&assets, r, skin_key, lk);
            let fl_mat = assets.flower_mats[flower_idx(r.species, skin_key)].clone();
            let fr_mat = assets.fruit_mats[fruit_idx(r.species, plan)].clone();
            let rot = Quat::from_euler(EulerRot::YXZ, yaw, lean_x, lean_z);

            let root = commands
                .spawn((
                    Transform::from_xyz(r.x, ground, r.z).with_rotation(rot),
                    Visibility::Inherited,
                    FloraRoot {
                        yaw,
                        lean_x,
                        lean_z,
                        height: r.height,
                        phase: hash01(r.id, 53) * TAU,
                    },
                ))
                .id();
            let wood = commands
                .spawn((
                    Mesh3d(fm.wood),
                    MeshMaterial3d(w_mat),
                    Transform::from_scale(wood_scale),
                    FloraWood,
                    ChildOf(root),
                ))
                .id();
            let foliage = commands
                .spawn((
                    Mesh3d(fol_mesh),
                    MeshMaterial3d(f_mat),
                    Transform::from_scale(fol_scale),
                    if bare { Visibility::Hidden } else { Visibility::Inherited },
                    FloraFoliage,
                    ChildOf(root),
                ))
                .id();
            let flowers = commands
                .spawn((
                    Mesh3d(fm.flowers),
                    MeshMaterial3d(fl_mat),
                    Transform::from_scale(fol_scale),
                    if show_flowers { Visibility::Inherited } else { Visibility::Hidden },
                    FloraFlowers,
                    ChildOf(root),
                ))
                .id();
            let fruit = commands
                .spawn((
                    Mesh3d(fm.fruit),
                    MeshMaterial3d(fr_mat),
                    Transform::from_scale(fol_scale),
                    if show_fruit { Visibility::Inherited } else { Visibility::Hidden },
                    FloraFruit,
                    ChildOf(root),
                ))
                .id();
            let shadow = commands
                .spawn((
                    Mesh3d(assets.shadow_mesh.clone()),
                    MeshMaterial3d(assets.shadow_mat.clone()),
                    Transform::from_xyz(r.x, ground + 0.008, r.z).with_scale(Vec3::new(shadow_r, 1.0, shadow_r)),
                    FloraShadow,
                ))
                .id();
            assets.shown.insert(
                r.id,
                ShownPlant { root, wood, foliage, flowers, fruit, shadow, plan, skin_key, look: lk },
            );
        } else if let Some((root_e, wood_e, fol_e, fl_e, fr_e, shadow_e, prev_look)) =
            assets.shown.get(&r.id).map(|sp| (sp.root, sp.wood, sp.foliage, sp.flowers, sp.fruit, sp.shadow, sp.look))
        {
            if let Ok(mut tf) = tf_q.get_mut(root_e) {
                tf.translation = Vec3::new(r.x, ground, r.z);
            }
            if let Ok(mut tf) = tf_q.get_mut(wood_e) {
                tf.scale = wood_scale;
            }
            for e in [fol_e, fl_e, fr_e] {
                if let Ok(mut tf) = tf_q.get_mut(e) {
                    tf.scale = fol_scale;
                }
            }
            for (e, on_vis) in [(fol_e, !bare), (fl_e, show_flowers), (fr_e, show_fruit)] {
                if let Ok(mut v) = vis_q.get_mut(e) {
                    let want = if on_vis { Visibility::Inherited } else { Visibility::Hidden };
                    if *v != want {
                        *v = want;
                    }
                }
            }
            if let Ok(mut tf) = tf_q.get_mut(shadow_e) {
                tf.translation = Vec3::new(r.x, ground + 0.008, r.z);
                tf.scale = Vec3::new(shadow_r, 1.0, shadow_r);
            }
            if prev_look != lk {
                let w_mat = wood_mat_for(&assets, plan, skin_key, lk);
                let f_mat = foliage_mat_for(&assets, r, skin_key, lk);
                if let Ok(mut m) = mat_q.get_mut(wood_e) {
                    m.0 = w_mat;
                }
                if let Ok(mut m) = mat_q.get_mut(fol_e) {
                    m.0 = f_mat;
                }
                if let Some(sp) = assets.shown.get_mut(&r.id) {
                    sp.look = lk;
                }
            }
        }
    }
}

/// Turn neighbours standing directly between the camera and your plant see-through (`VEIL`),
/// so your hero plant is never buried behind a neighbour's crown.
#[allow(clippy::too_many_arguments)]
fn veil_flora(
    sim: Res<Sim>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    look_res: Res<PaperLook>,
    mut assets: ResMut<FloraAssets>,
    cams: Query<(&Camera, &GlobalTransform)>,
    mut mat_q: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut veil: ResMut<PaperVeil>,
    mut spread: Local<(u64, f32)>,
) {
    if !look_res.0 {
        return;
    }
    let Ok((cam, ct)) = cams.single() else { return };
    let w = &sim.0;
    let p = &w.player;
    let mut now = HashSet::new();
    if *phase == Phase::Playing && *layer == Layer::Above && p.alive {
        if spread.0 != w.version {
            *spread = (w.version, super::marker::leaf_spread(p));
        }
        let ground = w.soil.ground_height(p.origin.x, p.origin.z);
        let foot = Vec3::new(p.origin.x, ground, p.origin.z);
        let back = ct.back().as_vec3();
        let mine = foot.dot(back);
        let pr = spread.1.max(0.15);
        let pts = [
            foot - Vec3::Y * 0.05,
            foot + Vec3::Y * (p.height() + 0.05),
            foot + ct.right().as_vec3() * pr,
            foot - ct.right().as_vec3() * pr,
        ];
        let proj: Vec<Vec2> = pts.iter().filter_map(|q| cam.world_to_viewport(ct, *q).ok()).collect();
        if proj.len() == 4 {
            let (lo, hi) = proj.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
            for rv in w.rivals.iter().filter(|rv| (rv.alive || rv.snag_days > 0.0) && assets.shown.contains_key(&rv.id)) {
                let g = w.soil.ground_height(rv.x, rv.z);
                let base = Vec3::new(rv.x, g, rv.z);
                if base.dot(back) <= mine + 0.05 {
                    continue;
                }
                let (Ok(b), Ok(t)) = (cam.world_to_viewport(ct, base), cam.world_to_viewport(ct, base + Vec3::Y * rv.height)) else {
                    continue;
                };
                let wpx = (b - t).length() / rv.height.max(0.05) * rv.crown_r.max(0.15);
                let (rlo, rhi) = (Vec2::new(b.x.min(t.x) - wpx, b.y.min(t.y)), Vec2::new(b.x.max(t.x) + wpx, b.y.max(t.y)));
                if rhi.x > lo.x && rlo.x < hi.x && rhi.y > lo.y && rlo.y < hi.y {
                    now.insert(rv.id);
                }
            }
        }
    }
    if now == veil.0 {
        return;
    }
    let changed: Vec<u32> = veil.0.symmetric_difference(&now).copied().collect();
    veil.0 = now;
    for id in changed {
        let Some(r) = w.rivals.iter().find(|r| r.id == id && (r.alive || r.snag_days > 0.0)) else { continue };
        let lk = look_for(r, w, &veil);
        let Some(sp) = assets.shown.get(&id) else { continue };
        let (wood, foliage, plan, skin_key) = (sp.wood, sp.foliage, sp.plan, sp.skin_key);
        let w_mat = wood_mat_for(&assets, plan, skin_key, lk);
        let f_mat = foliage_mat_for(&assets, r, skin_key, lk);
        if let Ok(mut m) = mat_q.get_mut(wood) {
            m.0 = w_mat;
        }
        if let Ok(mut m) = mat_q.get_mut(foliage) {
            m.0 = f_mat;
        }
        if let Some(sp) = assets.shown.get_mut(&id) {
            sp.look = lk;
        }
    }
}

/// Gentle real-time breeze sway on every 3D neighbour and understory plant.
fn sway_flora(
    time: Res<Time<Real>>,
    look_res: Res<PaperLook>,
    mut roots: Query<(&mut Transform, &FloraRoot), Without<FloraUnderstory>>,
    mut under: Query<(&mut Transform, &FloraUnderstory), Without<FloraRoot>>,
) {
    if !look_res.0 {
        return;
    }
    let t = time.elapsed_secs();
    for (mut tf, fr) in &mut roots {
        let amp = (0.012 + 0.008 * (fr.height / 6.0).clamp(0.0, 1.0)).min(0.024);
        let wx = (t * 1.15 + fr.phase).sin() * amp;
        let wz = (t * 0.85 + fr.phase * 1.37).cos() * amp * 0.7;
        tf.rotation = Quat::from_euler(EulerRot::YXZ, fr.yaw, fr.lean_x + wx, fr.lean_z + wz);
    }
    for (mut tf, fu) in &mut under {
        let amp = 0.018 * (fu.height / 0.6).clamp(0.5, 1.2);
        let wx = (t * 1.35 + fu.phase).sin() * amp;
        let wz = (t * 1.05 + fu.phase * 1.23).cos() * amp * 0.7;
        tf.rotation = Quat::from_euler(EulerRot::YXZ, fu.yaw, wx, wz);
    }
}

/// In Below view, hide neighbours and shadows standing on the cut-away side of the soil slab.
fn cutaway_flora(
    sim: Res<Sim>,
    look_res: Res<PaperLook>,
    cut: Res<GroundCut>,
    assets: Res<FloraAssets>,
    mut vis_q: Query<&mut Visibility>,
) {
    if !look_res.0 {
        return;
    }
    let w = &sim.0;
    for r in w.rivals.iter().filter(|r| r.alive || r.snag_days > 0.0) {
        let Some(sp) = assets.shown.get(&r.id) else { continue };
        let hidden = cut.removes(Vec3::new(r.x, 0.0, r.z));
        let want = if hidden { Visibility::Hidden } else { Visibility::Inherited };
        for e in [sp.root, sp.shadow] {
            if let Ok(mut v) = vis_q.get_mut(e) {
                if *v != want {
                    *v = want;
                }
            }
        }
    }
}

/// Hide classic `RivalVisual` entities whenever our 3D multi-part flora renderer is active.
fn hide_classic_when_flora(
    look_res: Res<PaperLook>,
    mut q: Query<&mut Visibility, With<super::rival_render::RivalVisual>>,
) {
    if !look_res.0 {
        return;
    }
    for mut v in &mut q {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

/// Scatter grounded 3D understory herbs & ferns on the rainforest floor (wrapped in their
/// `OrganCard` leaf texture where available, and unskinned where not).
#[allow(clippy::too_many_arguments)]
fn place_understory_3d(
    mut commands: Commands,
    sim: Res<Sim>,
    world_gen: Res<super::saves::WorldGen>,
    look_res: Res<PaperLook>,
    gaea: Res<GaeaView>,
    mut assets: ResMut<FloraAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<FloraUnderstory>>,
    mut seen: Local<(u64, bool, bool)>,
) {
    let on = look_res.0 && gaea.rainforest;
    let key = (world_gen.0, on, gaea.rainforest);
    if *seen == key {
        return;
    }
    *seen = key;
    for e in &old {
        commands.entity(e).despawn();
    }
    if !on {
        return;
    }
    use rand::{Rng, SeedableRng};
    let w = &sim.0;
    let pool: Vec<&super::species_db::SpeciesInfo> = super::species_db::SPECIES_DB
        .iter()
        .filter(|info| info.body.growth_form == GrowthForm::Rosette || info.body.is_low())
        .collect();
    if pool.is_empty() {
        return;
    }
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(w.seed ^ 0x9A7E);
    let po = w.player.origin;
    let n = crate::sim::world::GRID;
    for z in 0..n {
        for x in 0..n {
            let i = w.soil.idx(x, z);
            if w.soil.rock[i] {
                continue;
            }
            let (cx, cz) = w.soil.cell_centre(x, z);
            let shade = 1.0 - w.ground_light[i].clamp(0.0, 1.0);
            let damp = (w.soil.capacity[i][0] / 40.0).clamp(0.0, 1.0);
            if rng.random::<f32>() > 0.10 + 0.22 * shade * damp {
                continue;
            }
            let (px, pz) = (cx + rng.random_range(-0.22..0.22), cz + rng.random_range(-0.22..0.22));
            if (px - po.x).powi(2) + (pz - po.z).powi(2) < 0.85 * 0.85 {
                continue;
            }
            let fidx = rng.random_range(0..pool.len());
            let info = pool[fidx];
            let plan = match info.body.growth_form {
                GrowthForm::SingleTip => BodyPlan::Vine,
                GrowthForm::SingleCrown => BodyPlan::Palm,
                GrowthForm::Rosette if is_fern_binomial(info.binomial) => BodyPlan::Fern,
                GrowthForm::Rosette if info.body.nutrients.epiphyte => BodyPlan::AirPlant,
                _ if is_fern_binomial(info.binomial) => BodyPlan::Fern,
                _ => BodyPlan::Herb,
            };
            let variant = rng.random_range(0..VARIANTS);
            let height = rng.random_range(0.24..0.62);
            let rad = height * rng.random_range(0.85..1.25);
            let ground = super::scene::floor_at(w, px, pz);
            let yaw = rng.random_range(0.0..TAU);
            let phase = rng.random_range(0.0..TAU);

            let fm = assets.frames[&(plan, variant)].clone();
            let (fol_mesh, fol_mat) = if let Some(kit) = organs::kit(info.binomial) {
                let (cm, lm, _) = ensure_skin(&mut assets, kit, plan, variant, &mut meshes, &mut materials, &mut images);
                (cm, lm)
            } else {
                let h = rng.random_range(0..UNSKINNED_HUES);
                (fm.foliage_unskinned, assets.unskinned_foliage[h][0].clone())
            };
            let wood_mat = assets.wood_stem.clone();
            let root = commands
                .spawn((
                    Transform::from_xyz(px, ground, pz).with_rotation(Quat::from_rotation_y(yaw)),
                    Visibility::Inherited,
                    FloraUnderstory { yaw, height, phase },
                    super::below::Decor(Vec3::new(px, 0.0, pz)),
                ))
                .id();
            commands.spawn((
                Mesh3d(fm.wood),
                MeshMaterial3d(wood_mat),
                Transform::from_scale(Vec3::new(rad, height, rad)),
                ChildOf(root),
            ));
            commands.spawn((
                Mesh3d(fol_mesh),
                MeshMaterial3d(fol_mat),
                Transform::from_scale(Vec3::new(rad, height, rad)),
                ChildOf(root),
            ));
            if !matches!(plan, BodyPlan::Fern) && rng.random::<f32>() < 0.38 {
                let fl_mat = assets.flower_mats[flower_idx(fidx as u32, Some(info.binomial))].clone();
                commands.spawn((
                    Mesh3d(fm.flowers),
                    MeshMaterial3d(fl_mat),
                    Transform::from_scale(Vec3::new(rad, height, rad)),
                    ChildOf(root),
                ));
            }
        }
    }
}

/// Flat unit-radius disc on the ground for soft contact shadows.
fn shadow_disc() -> Mesh {
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]],
    );
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4]);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    m.insert_indices(bevy::mesh::Indices::U32(vec![0, 2, 1, 0, 3, 2]));
    m
}

/// Radial soft-edged shadow texture (64x64 RGBA8).
fn shadow_image() -> Image {
    let s = 64usize;
    let mut data = vec![0u8; s * s * 4];
    for y in 0..s {
        for x in 0..s {
            let u = (x as f32 + 0.5) / s as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / s as f32 * 2.0 - 1.0;
            let r = (u * u + v * v).sqrt();
            let a = (1.0 - r).clamp(0.0, 1.0).powf(1.8);
            let i = (y * s + x) * 4;
            data[i] = 255;
            data[i + 1] = 255;
            data[i + 2] = 255;
            data[i + 3] = (a * 255.0) as u8;
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: s as u32, height: s as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
