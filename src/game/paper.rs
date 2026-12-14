#![allow(dead_code)] // 2D paper billboard standees superseded by 3D multi-part flora_render.rs; kept for CardImages/tests.
//! The shoebox-diorama look (prototype, rainforest only): the neighbouring plants are paper
//! cut-outs from Franz's life-stage cards instead of 3D crowns and trunks. Each species has a strip
//! of four stages (seedling, sapling, juvenile, mature, see `paper_cards`, made by
//! tools/make_paper.py); a plant stands in the stage selected by its age and height, scaled to its real
//! height, turned to face the camera, tinted by its health and the season. The simulation is not
//! touched. Gaea's "Paper look" switch (on by default) or the `--classic` argument turn it off.

use super::below::GroundCut;
use super::camera::CameraRig;
use super::gaea::GaeaView;
use super::interact::Hover;
use super::palette::{self as pal, hash01, mix};
use super::paper_cards::CARDS;
use super::rival_render::RivalVisual;
use super::ui::PointerOverUi;
use super::{DayTicked, Layer, Phase, Sim};
use crate::sim::climate::Season;
use crate::sim::flora::{FloraForm as PaperForm, FLORA};
use crate::sim::rival::Rival;
use crate::sim::structure::GrowthForm;
use crate::sim::World;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// A single shape-guided cutout block within one life stage, anchored at `pivot`.
#[derive(Clone, Copy)]
pub struct PaperBlock {
    /// Bounding box in cell space: [x0, y0, x1, y1] where x in -0.5..0.5 and y in 0..1.
    pub rect: [f32; 4],
    /// Anchor point on the invisible stem/branch skeleton in cell space: [px, py].
    pub pivot: [f32; 2],
    /// Front-to-back depth layer offset.
    pub z: f32,
    /// 0 = trunk/base, 1 = leaf/twig/branch/canopy block.
    pub role: u8,
    /// Stop-motion growth order within the stage.
    pub order: u8,
}

/// A species' paper cut-outs (the species of `FLORA` at the same index).
pub struct PaperCard {
    /// PNG: four square cells side by side, the plant standing on each cell's bottom edge.
    pub strip: &'static [u8],
    /// The plain strip (no flowers or fruit) where Franz drew one (the mature stage from a hero
    /// card, tools/make_paper.py --mature); else the plain card is split from `strip`.
    pub plain: Option<&'static [u8]>,
    /// Per stage, the share of its cell the cut-out fills (width, height).
    pub fill: [(f32, f32); 4],
    /// Per stage, shape-guided modular blocks exported by tools/make_paper.py.
    pub blocks: [&'static [PaperBlock]; 4],
}

static CLASSIC: AtomicBool = AtomicBool::new(false);

/// Start with the classic 3D look (`--classic`, for comparison shots).
pub fn start_classic() {
    CLASSIC.store(true, Ordering::Relaxed);
}

/// Whether the paper look is wanted (Gaea switch). It shows only in the rainforest for now.
#[derive(Resource)]
pub struct PaperLook(pub bool);

/// The paper look is drawing right now.
pub fn paper_active(look: Res<PaperLook>, gaea: Res<GaeaView>) -> bool {
    look.0 && gaea.rainforest
}

pub struct PaperPlugin;

impl Plugin for PaperPlugin {
    fn build(&self, app: &mut App) {
        // PaperLook and PaperVeil stay active for the diorama aesthetic, hero plant organ wrapping,
        // and FloraRenderPlugin's 3D multi-part neighbours (replacing the flat 2D billboard standees).
        app.insert_resource(PaperLook(!CLASSIC.load(Ordering::Relaxed)))
            .init_resource::<PaperVeil>();
    }
}

/// Health and look buckets (as the 3D crowns): healthy, thirsty, failing, short of nitrogen;
/// then two more: see-through (`VEIL`, standing in front of your plant) and poisoned (`POISONED`,
/// weakened by your root toxins).
const LOOKS: usize = 6;
const VEIL: usize = 4;
const POISONED: usize = 5;
/// A cut-out in front of your plant is drawn this see-through.
const VEIL_ALPHA: f32 = 0.28;
/// Every card is softened a little toward the paper, so your plant (full colour) stands out.
const CARD_SOFTEN: f32 = 0.14;

#[derive(Resource)]
struct PaperAssets {
    /// Pre-built curved/V-folded meshes per (card, stage, block_idx), each centred at its pivot.
    block_meshes: Vec<[Vec<Handle<Mesh>>; 4]>,
    /// Per card, per look: the plain card (no flowers or fruit), worn most of the year.
    mats: Vec<[Handle<StandardMaterial>; LOOKS]>,
    /// Per card, per look: the card as painted, flowers and fruit included (see bloom_split.rs).
    bloom_mats: Vec<[Handle<StandardMaterial>; LOOKS]>,
    /// Per plant: its entity and what it shows (card, stage).
    shown: HashMap<u32, (Entity, usize, usize)>,
    /// Per look, today's tint (health and season); the daylight is laid over it every frame.
    tints: [Color; LOOKS],
    /// The soft contact shadow under each cut-out (one shared disc and material).
    shadow_mesh: Handle<Mesh>,
    shadow_mat: Handle<StandardMaterial>,
    shadows: HashMap<u32, Entity>,
}

/// A soft shadow on the ground under a paper plant, stretching along the sun.
#[derive(Component)]
struct PaperShadow;

#[derive(Component, Clone, Copy)]
struct PaperShadowBase {
    x: f32,
    y: f32,
    z: f32,
    r: f32,
}

/// A flat disc of radius 1 on the ground, its texture a soft round shadow.
fn shadow_disc() -> Mesh {
    let pos = vec![[-1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [1.0, 0.0, -1.0], [-1.0, 0.0, -1.0], [-1.0, 0.0, 1.0], [1.0, 0.0, 1.0]];
    let uv = vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 6])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

/// The shadow's picture: dark in the middle, fading to nothing at the edge (64 x 64, made here).
fn shadow_image() -> Image {
    let n = 64usize;
    let mut px = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0, (y as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            let r2 = (dx * dx + dy * dy).min(1.0);
            let a = (1.0 - r2).powi(2);
            px[(y * n + x) * 4 + 3] = (a * 255.0) as u8;
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        px,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// A paper plant's invisible root anchor (holds `PaperBlockNode` children).
#[derive(Component)]
struct PaperPlant;

/// A single modular cardboard cutout block attached to a `PaperPlant` anchor.
#[derive(Component, Clone, Copy)]
struct PaperBlockNode {
    role: u8,
    phase: f32,
    /// A canopy block dropped in the dry season, lying browned on the ground at the plant's foot.
    fallen: bool,
}

/// Subtle hand-placed standee lean (pitch, roll in radians) so cutouts aren't stiffly parallel.
#[derive(Component, Clone, Copy)]
struct PaperLean(f32, f32);

/// Per-cutout sway weight (bigger for understory/small plants, gentler for tall canopy trees)
/// and spring-damped cursor-hover rustle state.
#[derive(Component, Clone, Copy)]
struct PaperSway {
    weight: f32,
    phase: f32,
    angle: Vec2,
    vel: Vec2,
}

impl PaperSway {
    fn new(height: f32, seed: u32) -> Self {
        // Small herbs/understory (~0.5 m) sway briskly; tall canopy trees (~20 m) sway gently.
        let weight = (1.15 / (0.65 + height.max(0.1).powf(0.55))).clamp(0.22, 1.35);
        Self { weight, phase: hash01(seed, 51) * std::f32::consts::TAU, angle: Vec2::ZERO, vel: Vec2::ZERO }
    }
}

/// A 4x4 smoothly curved dome sub-card mesh for a single cohesive piece, centred around
/// `b.pivot` so swaying pivots cleanly at the stem/trunk-fork anchor without creasing or seams.
fn block_mesh(stage: usize, b: &PaperBlock) -> Mesh {
    let (u0, u1) = (stage as f32 / 4.0, (stage + 1) as f32 / 4.0);
    const COLS: usize = 4;
    const ROWS: usize = 4;
    let mut pos = Vec::with_capacity(COLS * ROWS * 6);
    let mut nrm = Vec::with_capacity(COLS * ROWS * 6);
    let mut uv = Vec::with_capacity(COLS * ROWS * 6);
    let mut col = Vec::with_capacity(COLS * ROWS * 6);

    let [rx0, ry0, rx1, ry1] = b.rect;
    let [px, py] = b.pivot;
    let pt = |ix: usize, iy: usize| -> (Vec3, Vec3, [f32; 2], [f32; 4]) {
        let sx = ix as f32 / COLS as f32;
        let sy = iy as f32 / ROWS as f32;
        let x = rx0 + (rx1 - rx0) * sx;
        let y = ry0 + (ry1 - ry0) * sy;
        let tx = x + 0.5;
        let arch = (std::f32::consts::PI * y).sin() * 0.7 + y * 0.3;
        // Smooth cylindrical dome camber instead of a sharp crease.
        let dome = (1.0 - 4.0 * x * x).max(0.0);
        let z = 0.045 * dome * arch;
        let facet = -x * 1.6;
        // Subtle ground-contact AO near the base (y=0) and warm top-left light on the crown.
        let ao = 0.88 + 0.12 * (y / 0.18).clamp(0.0, 1.0);
        let shade = ao * (1.0 + 0.065 * facet * (0.35 + 0.65 * y));
        let c = [shade * (1.0 + 0.015 * facet), shade, shade * (1.0 - 0.02 * facet), 1.0];
        let dz_dx = -0.36 * x * arch;
        let n = Vec3::new(-dz_dx, 0.72, 0.66).normalize();
        (Vec3::new(x - px, y - py, z), n, [u0 + (u1 - u0) * tx, 1.0 - y], c)
    };

    for iy in 0..ROWS {
        for ix in 0..COLS {
            let (p00, n00, uv00, c00) = pt(ix, iy);
            let (p10, n10, uv10, c10) = pt(ix + 1, iy);
            let (p11, n11, uv11, c11) = pt(ix + 1, iy + 1);
            let (p01, n01, uv01, c01) = pt(ix, iy + 1);
            for (p, n, t, c) in [(p00, n00, uv00, c00), (p10, n10, uv10, c10), (p11, n11, uv11, c11), (p00, n00, uv00, c00), (p11, n11, uv11, c11), (p01, n01, uv01, c01)] {
                pos.push(p.to_array());
                nrm.push(n.to_array());
                uv.push(t);
                col.push(c);
            }
        }
    }

    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
}

fn setup_paper(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut cards: ResMut<super::bloom_split::CardImages>) {
    let block_meshes: Vec<[Vec<Handle<Mesh>>; 4]> = CARDS
        .iter()
        .map(|c| std::array::from_fn(|s| c.blocks[s].iter().map(|b| meshes.add(block_mesh(s, b))).collect()))
        .collect();
    let shadow_mesh = meshes.add(shadow_disc());
    let shadow_tex = images.add(shadow_image());
    let shadow_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.16, 0.13, 0.08, 0.55),
        base_color_texture: Some(shadow_tex),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        depth_bias: 50.0,
        ..default()
    });
    // Each card twice: as painted (blooms), and plain, which starts as a copy and is replaced by
    // the split card as soon as the split (bloom_split.rs) has cut it.
    let mut card_mats = |tex: Option<Handle<Image>>| {
        std::array::from_fn::<_, LOOKS, _>(|k| {
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: tex.clone(),
                alpha_mode: if k == VEIL { AlphaMode::Blend } else { AlphaMode::Mask(0.5) },
                // The cards have their light painted in: unlit, tinted by the daylight instead
                // (`paper_daylight`), so they keep the cards' colours at noon and dim at night.
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            })
        })
    };
    let mut mats = Vec::new();
    let mut bloom_mats = Vec::new();
    cards.plain.clear();
    for (c, s) in CARDS.iter().zip(FLORA) {
        let tex = super::textures::load(&mut images, s.binomial, c.strip);
        let plain = match c.plain {
            Some(bytes) => super::textures::load(&mut images, s.binomial, bytes),
            None if super::bloom_split::splits(s.binomial) => tex.as_ref().and_then(|t| images.get(t).cloned()).map(|img| images.add(img)),
            None => None,
        };
        cards.plain.push(plain.clone());
        mats.push(card_mats(plain.or(tex.clone())));
        bloom_mats.push(card_mats(tex));
    }
    commands.insert_resource(PaperAssets { block_meshes, mats, bloom_mats, shown: HashMap::new(), tints: [Color::WHITE; LOOKS], shadow_mesh, shadow_mat, shadows: HashMap::new() });
}

/// Which card a plant wears: matched by its species binomial against `FLORA` (or legacy `s.flora`),
/// falling back by `PlantBody` among non-retired cards.
fn card_for(r: &Rival, w: &World) -> usize {
    if let Some(s) = w.species.get(r.species as usize) {
        if let Some(i) = FLORA.iter().position(|f| f.binomial == s.name) {
            if i < CARDS.len() {
                return i;
            }
        }
        if let Some(f) = s.flora {
            if (f as usize) < CARDS.len() {
                return f as usize;
            }
        }
    }
    let want = if r.body.growth_form == GrowthForm::SingleCrown {
        PaperForm::Palm
    } else if r.body.is_tall() {
        if hash01(r.species, 41) < 1.0 / 6.0 { PaperForm::Palm } else { PaperForm::Tree }
    } else if !r.body.is_low() {
        PaperForm::Shrub
    } else {
        PaperForm::Herb
    };
    let pool: Vec<usize> = FLORA.iter().enumerate().filter(|(i, f)| f.form == want && !crate::sim::flora::retired(*i)).map(|(i, _)| i).collect();
    if pool.is_empty() {
        return 0;
    }
    pool[((hash01(r.species, 43) * pool.len() as f32) as usize).min(pool.len() - 1)]
}

/// Height thresholds [seedling->sapling, sapling->juvenile, juvenile->mature] scaled to the
/// species' literature max height when known, else generic growth-form defaults.
fn stage_thresholds(r: &Rival, card: usize) -> [f32; 3] {
    if let Some(info) = FLORA.get(card).and_then(|f| super::species_db::lookup(f.binomial)) {
        let max_h = info.max_height_m.max(0.3);
        return [(max_h * 0.04).clamp(0.08, 0.45), (max_h * 0.18).clamp(0.25, 3.0), (max_h * 0.48).clamp(0.55, 10.0)];
    }
    let max_h = r.body.max_height_m.max(0.3);
    [(max_h * 0.04).clamp(0.08, 0.45), (max_h * 0.18).clamp(0.25, 3.0), (max_h * 0.48).clamp(0.55, 10.0)]
}

/// Life stage: the seedling card through the first six months, then from height: sapling,
/// juvenile, mature (metres, by species habit).
fn stage_for(r: &Rival, card: usize) -> usize {
    if super::rival_render::seedling_age(r.age) {
        return 0;
    }
    let [a, b, c] = stage_thresholds(r, card);
    (r.height >= a) as usize + (r.height >= b) as usize + (r.height >= c) as usize
}

/// Health bucket, as the 3D crowns read it: thirst shows before it does harm.
fn look_for(r: &Rival) -> usize {
    let look = r.health.min(r.water_status.clamp(0.0, 1.0) + 0.35);
    if look > 0.7 {
        if r.n_status() < 0.45 { 3 } else { 0 }
    } else if look > 0.35 {
        1
    } else {
        2
    }
}

/// The material a neighbour wears: its card plain, or with its flowers and fruit in season.
fn card_mat(a: &PaperAssets, card: usize, look: usize, blooms: bool) -> Handle<StandardMaterial> {
    if blooms { a.bloom_mats[card][look].clone() } else { a.mats[card][look].clone() }
}

/// The material look a neighbour wears: see-through in front of your plant, violet while your
/// root toxins weaken it, else by its health.
fn paper_look(r: &Rival, w: &World, veil: &PaperVeil) -> usize {
    if veil.0.contains(&r.id) {
        VEIL
    } else if super::signals::toxin_harms(w, r) {
        POISONED
    } else {
        look_for(r)
    }
}

/// The neighbours drawn see-through because they stand between the camera and your plant.
#[derive(Resource, Default)]
pub struct PaperVeil(pub std::collections::HashSet<u32>);

/// Each frame: which cut-outs stand in front of your plant on screen. They turn see-through, so
/// your plant is never hidden behind a paper neighbour; they turn back as soon as they are clear.
#[allow(clippy::too_many_arguments)]
fn veil_paper(
    sim: Res<Sim>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    a: Option<Res<PaperAssets>>,
    cams: Query<(&Camera, &GlobalTransform)>,
    children_q: Query<&Children, With<PaperPlant>>,
    mut bq: Query<(&mut MeshMaterial3d<StandardMaterial>, &PaperBlockNode)>,
    mut veil: ResMut<PaperVeil>,
    mut spread: Local<(u64, f32)>,
    mode: Res<super::bloom_split::BloomMode>,
) {
    let Some(a) = a else { return };
    let Ok((cam, ct)) = cams.single() else { return };
    let w = &sim.0;
    let p = &w.player;
    let mut now = std::collections::HashSet::new();
    if *phase == Phase::Playing && *layer == Layer::Above && p.alive {
        if spread.0 != w.version {
            *spread = (w.version, super::marker::leaf_spread(p));
        }
        let ground = w.soil.ground_height(p.origin.x, p.origin.z);
        let foot = Vec3::new(p.origin.x, ground, p.origin.z);
        let back = ct.back().as_vec3();
        let mine = foot.dot(back);
        let r = spread.1.max(0.15);
        // Your plant's box on screen: from a little below its foot to its top, as wide as its leaves.
        let pts = [foot - Vec3::Y * 0.05, foot + Vec3::Y * (p.height() + 0.05), foot + ct.right().as_vec3() * r, foot - ct.right().as_vec3() * r];
        let proj: Vec<Vec2> = pts.iter().filter_map(|q| cam.world_to_viewport(ct, *q).ok()).collect();
        let vh = cam.logical_viewport_size().map_or(900.0, |s| s.y);
        if proj.len() == 4 {
            let (lo, hi) = proj.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
            for rv in w.rivals.iter().filter(|rv| rv.alive && a.shown.contains_key(&rv.id)) {
                let g = w.soil.ground_height(rv.x, rv.z);
                let base = Vec3::new(rv.x, g, rv.z);
                // Only what stands nearer the camera than your plant can hide it.
                if base.dot(back) <= mine + 0.05 {
                    continue;
                }
                let Some(&(_, card, stage)) = a.shown.get(&rv.id) else { continue };
                let half = rv.height.max(0.05) / CARDS[card].fill[stage].1.max(0.2) * CARDS[card].fill[stage].0 * 0.5;
                let (Ok(b), Ok(t)) = (cam.world_to_viewport(ct, base), cam.world_to_viewport(ct, base + Vec3::Y * rv.height)) else { continue };
                let wpx = (b - t).length() / rv.height.max(0.05) * half;
                let (rlo, rhi) = (Vec2::new(b.x.min(t.x) - wpx, b.y.min(t.y)), Vec2::new(b.x.max(t.x) + wpx, b.y.max(t.y)));
                // Also a cut-out standing right at the front of a close view, filling the bottom of
                // the screen: it hides the floor the player is looking at.
                let looming = (b - t).length() > vh * 0.4 && b.y > vh * 0.78;
                if looming || (rlo.x < hi.x && rhi.x > lo.x && rlo.y < hi.y && rhi.y > lo.y) {
                    now.insert(rv.id);
                }
            }
        }
    }
    if now == veil.0 {
        return;
    }
    let changed: Vec<u32> = now.symmetric_difference(&veil.0).copied().collect();
    veil.0 = now;
    for id in changed {
        let (Some(&(e, card, stage)), Some(r)) = (a.shown.get(&id), w.rivals.iter().find(|r| r.id == id)) else { continue };
        let mat = card_mat(&a, card, paper_look(r, w, &veil), super::bloom_split::rival_blooms(r, w, *mode, stage));
        if let Ok(ch) = children_q.get(e) {
            for c in ch.iter() {
                if let Ok((mut m, node)) = bq.get_mut(c) {
                    if !node.fallen && m.0 != mat {
                        m.0 = mat.clone();
                    }
                }
            }
        }
    }
}

/// Where the plant stands and how big its quad is: the cut-out's height matches the plant's,
/// and tall trees gently follow their real simulated slenderness so emergent trunks don't look squat.
fn place(r: &Rival, ground: f32, card: usize, stage: usize) -> Transform {
    let (fw, fh) = CARDS[card].fill[stage];
    let fill = fh.max(0.2);
    let h = r.height.max(0.05) / fill;
    // A little stable variety, and a tiny lift so the paper base does not fight the ground.
    let s = 0.92 + 0.16 * hash01(r.id, 47);
    let slender = if r.body.is_tall() && stage >= 2 {
        let card_aspect = (fw / fill).max(0.28);
        let real_aspect = (r.crown_r * 2.0 / r.height.max(0.1)).clamp(0.28, 1.5);
        (real_aspect / card_aspect).powf(0.42).clamp(0.76, 1.12)
    } else {
        1.0
    };
    let flip = if hash01(r.id, 48) < 0.5 { -1.0 } else { 1.0 };
    Transform::from_xyz(r.x, ground - 0.01 * h, r.z).with_scale(Vec3::new(h * s * slender * flip, h * s, 1.0))
}

/// Progress (0..1) within the current life stage, driving stop-motion modular block growth.
fn stage_progress(r: &Rival, card: usize) -> f32 {
    let [a, b, c] = stage_thresholds(r, card);
    let (lo, hi) = if r.height < a {
        (0.0, a)
    } else if r.height < b {
        (a, b)
    } else if r.height < c {
        (b, c)
    } else {
        (c, c * 2.0)
    };
    ((r.height - lo) / (hi - lo).max(0.05)).clamp(0.0, 1.0)
}

/// Keep trunk and crown locked at uniform scale (1.0) so pieces always read as one cohesive
/// whole plant with zero misaligned seams.
fn block_growth_scale(_b: &PaperBlock, _progress: f32, _seed: u32) -> f32 {
    1.0
}

/// A paper plant's canopy: (share of its canopy blocks still up, size of the ones up). A plant
/// that sheds its leaves (in the dry season in the rainforest) follows its real leaf area: it
/// drops its canopy blocks one by one, they lie browned at its foot, and it stands bare until the
/// rains, when they go back up. An evergreen one keeps them (shrinking them would open the seams
/// between the blocks).
fn paper_canopy(r: &Rival, _dry: f32) -> (f32, f32) {
    if r.deciduous() {
        let f = r.foliage().clamp(0.0, 1.0);
        (if f < BARE_BELOW { 0.0 } else { f }, 1.0)
    } else {
        (1.0, 1.0)
    }
}

/// Where a dropped canopy block lies: flat on the ground in front of the plant's foot, half size.
/// `parent`: the plant's scale (its height in x and y, 1 in z), made up for so the block keeps
/// its shape.
fn fallen_tf(b: &PaperBlock, i: usize, seed: u32, parent: Vec3) -> Transform {
    let h = parent.y.abs().max(0.05);
    let jx = (hash01(seed, 90 + i as u32) - 0.5) * 0.5;
    let jz = 0.1 + hash01(seed, 91 + i as u32) * 0.3;
    let s = 0.5;
    Transform::from_xyz(b.pivot[0] + jx, (0.01 * h + 0.012 + 0.002 * i as f32) / h, jz)
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        .with_scale(Vec3::new(s, s * h, 1.0))
}

/// How a block stands this day: its transform, material and whether it has fallen.
#[allow(clippy::too_many_arguments)]
fn block_pose(b: &PaperBlock, i: usize, seed: u32, progress: f32, kept: u8, shrink: f32, parent: Vec3, mat: &Handle<StandardMaterial>, dry_mat: &Handle<StandardMaterial>) -> (Transform, Handle<StandardMaterial>, bool) {
    if block_kept(b, kept) {
        let sc = block_growth_scale(b, progress, seed) * if b.role == 1 { shrink } else { 1.0 };
        (Transform::from_xyz(b.pivot[0], b.pivot[1], b.z).with_scale(Vec3::splat(sc)), mat.clone(), false)
    } else {
        (fallen_tf(b, i, seed, parent), dry_mat.clone(), true)
    }
}

/// Below this share of its leaves a drought-deciduous paper plant shows no canopy blocks at all.
const BARE_BELOW: f32 = 0.06;

/// How many canopy blocks (role 1) of a stage stay up with this much leaf (0..1).
fn canopy_kept(blocks: &[PaperBlock], leafy: f32) -> u8 {
    let n = blocks.iter().filter(|b| b.role == 1).count();
    (n as f32 * leafy.clamp(0.0, 1.0)).round() as u8
}

/// A block stays up when it is trunk, or among the first `kept` canopy blocks (the outer,
/// highest ones fall first).
fn block_kept(b: &PaperBlock, kept: u8) -> bool {
    b.role == 0 || b.order <= kept
}

#[allow(clippy::too_many_arguments)]
fn spawn_block_children(
    commands: &mut Commands,
    parent: Entity,
    card: usize,
    stage: usize,
    mat: &Handle<StandardMaterial>,
    a: &PaperAssets,
    progress: f32,
    seed: u32,
    no_shadow: bool,
    canopy: (f32, f32),
    parent_scale: Vec3,
) {
    let blocks = CARDS[card].blocks[stage];
    let meshes = &a.block_meshes[card][stage];
    let kept = canopy_kept(blocks, canopy.0);
    let dry_mat = a.mats[card][2].clone();
    commands.entity(parent).with_children(|p| {
        for (i, (b, mesh)) in blocks.iter().zip(meshes.iter()).enumerate() {
            let (tf, m, fallen) = block_pose(b, i, seed, progress, kept, canopy.1, parent_scale, mat, &dry_mat);
            let node = PaperBlockNode { role: b.role, phase: hash01(seed, 80 + i as u32) * std::f32::consts::TAU, fallen };
            let mut ec = p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m), tf, node));
            if no_shadow {
                ec.insert(bevy::light::NotShadowCaster);
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn sync_paper(
    mut commands: Commands,
    sim: Res<Sim>,
    ticked: Res<DayTicked>,
    look: Res<PaperLook>,
    gaea: Res<GaeaView>,
    assets: Option<ResMut<PaperAssets>>,
    mut q: Query<&mut Transform, (With<PaperPlant>, Without<PaperShadow>, Without<PaperBlockNode>)>,
    children_q: Query<&Children, With<PaperPlant>>,
    mut bq: Query<(&mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut PaperBlockNode), (Without<PaperPlant>, Without<PaperShadow>)>,
    mut sq: Query<&mut PaperShadowBase, (With<PaperShadow>, Without<PaperPlant>, Without<PaperBlockNode>)>,
    mut drawn: Local<Option<(u32, bool, super::bloom_split::BloomMode)>>,
    veil: Res<PaperVeil>,
    mode: Res<super::bloom_split::BloomMode>,
) {
    let Some(mut a) = assets else { return };
    let on = look.0 && gaea.rainforest;
    let day = sim.0.climate.day;
    if *drawn == Some((day, on, *mode)) && !ticked.0 {
        return;
    }
    *drawn = Some((day, on, *mode));
    if !on {
        for (_, (e, _, _)) in a.shown.drain() {
            commands.entity(e).despawn();
        }
        for (_, e) in a.shadows.drain() {
            commands.entity(e).despawn();
        }
        return;
    }
    // Season tints, shared by every card: the dry season yellows and dulls the paper a little.
    let c = &sim.0.climate;
    let dry_t = if c.season() == Season::Dry { (c.season_progress() * 2.0).min(1.0) } else { 0.0 };
    let dry = 0.3 * dry_t;
    let soft = mix(Color::WHITE, pal::PAPER_HAZE, CARD_SOFTEN);
    let tint = [soft, mix(soft, pal::LEAF_YELLOW, 0.4), mix(soft, pal::LEAF_DEAD, 0.65), mix(soft, pal::LEAF_STARVED, 0.45), mix(Color::WHITE, pal::PAPER_HAZE, 0.3), mix(mix(soft, pal::TOXIN, 0.5), pal::LEAF_DEAD, 0.25)];
    a.tints = tint.map(|t| mix(t, pal::RF_DRY_CROWN, dry));
    let w = &sim.0;
    let mut alive = std::collections::HashSet::new();
    for r in w.rivals.iter().filter(|r| r.alive) {
        alive.insert(r.id);
        let card = card_for(r, &sim.0);
        let stage = stage_for(r, card);
        let ground = super::scene::floor_at(w, r.x, r.z);
        let tf = place(r, ground, card, stage);
        // The shadow: about as wide as the cut-out's base mound, a little wider for big crowns.
        let width = tf.scale.y * CARDS[card].fill[stage].0;
        let sr = (width * if stage == 3 { 0.32 } else { 0.24 }).max(0.03);
        let base = PaperShadowBase { x: r.x, y: ground + 0.004, z: r.z, r: sr };
        match a.shadows.get(&r.id).copied() {
            Some(se) => {
                if let Ok(mut sb) = sq.get_mut(se) {
                    if sb.x != base.x || sb.y != base.y || sb.z != base.z || sb.r != base.r {
                        *sb = base;
                    }
                }
            }
            None => {
                let stf = Transform::from_xyz(base.x, base.y, base.z).with_scale(Vec3::new(sr, 1.0, sr * 0.75));
                let se = commands.spawn((Mesh3d(a.shadow_mesh.clone()), MeshMaterial3d(a.shadow_mat.clone()), stf, PaperShadow, base, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver)).id();
                a.shadows.insert(r.id, se);
            }
        }
        let mat = card_mat(&a, card, paper_look(r, w, &veil), super::bloom_split::rival_blooms(r, w, *mode, stage));
        let prog = stage_progress(r, card);
        let canopy = paper_canopy(r, dry_t);
        let kept = canopy_kept(CARDS[card].blocks[stage], canopy.0);
        let dry_mat = a.mats[card][2].clone();
        match a.shown.get(&r.id).copied() {
            Some((e, old_card, old_stage)) => {
                if let Ok(mut t) = q.get_mut(e) {
                    if t.translation != tf.translation || t.scale != tf.scale {
                        t.translation = tf.translation;
                        t.scale = tf.scale;
                    }
                }
                if old_card != card || old_stage != stage {
                    if let Ok(ch) = children_q.get(e) {
                        for c in ch.iter() {
                            commands.entity(c).despawn();
                        }
                    }
                    spawn_block_children(&mut commands, e, card, stage, &mat, &a, prog, r.id, false, canopy, tf.scale);
                } else if let Ok(ch) = children_q.get(e) {
                    let blocks = CARDS[card].blocks[stage];
                    for (i, (c, b)) in ch.iter().zip(blocks.iter()).enumerate() {
                        if let Ok((mut bt, mut bm, mut node)) = bq.get_mut(c) {
                            let (want, m, fallen) = block_pose(b, i, r.id, prog, kept, canopy.1, tf.scale, &mat, &dry_mat);
                            if node.fallen != fallen {
                                node.fallen = fallen;
                                *bt = want;
                            } else if fallen {
                                if bt.translation != want.translation || bt.scale != want.scale {
                                    *bt = want;
                                }
                            } else if bt.scale != want.scale {
                                bt.scale = want.scale;
                            }
                            if bm.0 != m {
                                bm.0 = m;
                            }
                        }
                    }
                }
                a.shown.insert(r.id, (e, card, stage));
            }
            None => {
                let lean = PaperLean((hash01(r.id, 49) - 0.5) * 0.05, (hash01(r.id, 50) - 0.5) * 0.05);
                let e = commands.spawn((tf, Visibility::Inherited, PaperPlant, lean, PaperSway::new(r.height, r.id))).id();
                spawn_block_children(&mut commands, e, card, stage, &mat, &a, prog, r.id, false, canopy, tf.scale);
                a.shown.insert(r.id, (e, card, stage));
            }
        }
    }
    let gone: Vec<u32> = a.shown.keys().filter(|id| !alive.contains(id)).copied().collect();
    for id in gone {
        if let Some((e, _, _)) = a.shown.remove(&id) {
            commands.entity(e).despawn();
        }
        if let Some(e) = a.shadows.remove(&id) {
            commands.entity(e).despawn();
        }
    }
}

/// The daylight on the paper: the sun's colour and strength over a floor of ambient light, so the
/// cut-outs warm at dawn and dusk and dim at night like everything else. Checked every frame (the
/// sun moves with the clock); only a few dozen materials, and only when the light changed.
fn paper_daylight(
    a: Option<Res<PaperAssets>>,
    plant: Option<Res<super::plant_render::PlantMats>>,
    look: Res<PaperLook>,
    gaea: Res<GaeaView>,
    sun: Query<&DirectionalLight, With<super::scene::Sun>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Option<[f32; 5]>>,
) {
    let Some(a) = a else { return };
    let Ok(light) = sun.single() else { return };
    let strength = 0.38 + 0.62 * (light.illuminance / 9000.0).clamp(0.0, 1.0);
    let c = light.color.to_linear();
    let day = [c.red * strength, c.green * strength, c.blue * strength];
    let on = look.0 && gaea.rainforest;
    let key = [day[0], day[1], day[2], a.tints.iter().map(|t| t.to_linear().red + t.to_linear().blue).sum::<f32>(), on as u8 as f32];
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    for per_card in a.mats.iter().chain(&a.bloom_mats) {
        for (k, h) in per_card.iter().enumerate() {
            if let Some(mut m) = materials.get_mut(h) {
                let t = a.tints[k].to_linear();
                m.base_color = Color::linear_rgba(t.red * day[0], t.green * day[1], t.blue * day[2], if k == VEIL { VEIL_ALPHA } else { 1.0 });
            }
        }
    }
    // Your plant joins the paper: lit the same way, so it does not read as a pale 3D model among
    // the cut-outs (its own colours, health and season, stay in its vertices). A touch brighter
    // than the cards, so the eye finds it first.
    if let Some(p) = plant {
        for h in [&p.leaf, &p.stem, &p.bark] {
            if let Some(mut m) = materials.get_mut(h) {
                m.unlit = on;
                m.base_color = if on { Color::linear_rgb(day[0] * 1.14, day[1] * 1.14, day[2] * 1.14) } else { Color::WHITE };
            }
        }
    }
}

/// Every paper plant turns to face the camera, rocks gently on its base in travelling breeze
/// waves, and springs away when the cursor brushes past it.
#[allow(clippy::too_many_arguments)]
fn animate_paper(
    time: Res<Time<Real>>,
    sim: Res<Sim>,
    look: Res<PaperLook>,
    gaea: Res<GaeaView>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    over_ui: Res<PointerOverUi>,
    hover: Res<Hover>,
    cams: Query<(&Camera, &GlobalTransform, &CameraRig)>,
    mut q: Query<(&mut Transform, Option<&PaperLean>, Option<&mut PaperSway>), (With<PaperPlant>, Without<PaperBlockNode>)>,
    mut bq: Query<(&mut Transform, &PaperBlockNode), Without<PaperPlant>>,
    mut last_cursor_world: Local<Option<Vec2>>,
) {
    if !(look.0 && gaea.rainforest) {
        return;
    }
    let Ok((cam, ct, rig)) = cams.single() else { return };
    let base_rot = Quat::from_rotation_y(rig.yaw);
    let far = rig.view_height > 45.0;
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let breeze_amp = (0.022 + 0.024 * sim.0.climate.cloud) * if far { 0.35 } else { 1.0 };

    // Intersect the cursor ray with the horizontal plane at the camera's focus height.
    let cursor_world = if !over_ui.0 && *phase == Phase::Playing && *layer == Layer::Above {
        cam.viewport_to_world(ct, hover.cursor).ok().and_then(|ray| {
            if ray.direction.y.abs() > 1e-4 {
                let d = (rig.focus.y - ray.origin.y) / ray.direction.y;
                (d > 0.0).then(|| {
                    let hit = ray.origin + ray.direction * d;
                    Vec2::new(hit.x, hit.z)
                })
            } else {
                None
            }
        })
    } else {
        None
    };
    let cursor_vel = match (cursor_world, *last_cursor_world) {
        (Some(cur), Some(prev)) if dt > 1e-4 => ((cur - prev) / dt).clamp_length_max(18.0),
        _ => Vec2::ZERO,
    };
    *last_cursor_world = cursor_world;

    // Precompute camera-local axes in XZ so cursor push tilts cleanly in screen/cardboard space.
    let cam_right = Vec2::new(rig.yaw.cos(), -rig.yaw.sin());
    let cam_fwd = Vec2::new(-rig.yaw.sin(), -rig.yaw.cos());

    for (mut tf, lean, sway) in &mut q {
        let p = tf.translation;
        let (lx, lz) = lean.map(|l| (l.0, l.1)).unwrap_or((0.0, 0.0));
        let (sx, sz) = if let Some(mut s) = sway {
            // Travelling breeze wave across the forest floor.
            let wave_a = (t * 1.35 + p.x * 0.42 - p.z * 0.52 + s.phase * 0.25).sin();
            let wave_b = (t * 2.25 + p.x * 0.85 + p.z * 0.35 + s.phase * 0.5).sin();
            let bx = (wave_a * 0.65 + wave_b * 0.35) * breeze_amp * s.weight;
            let bz = (wave_a * 0.45 - wave_b * 0.45) * breeze_amp * 0.7 * s.weight;

            // Spring-damped cursor rustle when the pointer sweeps near this cutout.
            if let Some(cw) = cursor_world {
                let delta = Vec2::new(p.x, p.z) - cw;
                let dist = delta.length();
                let reach = (tf.scale.y * 0.45).clamp(0.9, 2.2);
                if dist < reach {
                    let falloff = 1.0 - dist / reach;
                    let push_dir = if dist > 0.05 { delta / dist } else { Vec2::Y };
                    let speed_boost = 0.25 + 0.12 * cursor_vel.length();
                    let impulse = (push_dir * speed_boost + cursor_vel * 0.04) * falloff * s.weight * 0.65;
                    // Map world XZ impulse into card-local pitch (X) and roll (Z).
                    s.vel.x += impulse.dot(cam_fwd) * dt * 18.0;
                    s.vel.y -= impulse.dot(cam_right) * dt * 18.0;
                }
            }
            // Spring back to rest.
            let k = 38.0;
            let damp = 6.5;
            let acc = -s.angle * k - s.vel * damp;
            s.vel += acc * dt;
            s.angle = (s.angle + s.vel * dt).clamp(Vec2::splat(-0.22), Vec2::splat(0.22));
            (bx + s.angle.x, bz + s.angle.y)
        } else {
            (0.0, 0.0)
        };
        tf.rotation = base_rot * Quat::from_euler(EulerRot::XYZ, lx + sx, 0.0, lz + sz);
    }

    // Subtle, cohesive secondary flex on the crown around its trunk-fork pivot so the upper
    // canopy breathes naturally as part of the whole tree without opening seams.
    if !far {
        let micro_amp = 0.015 + 0.014 * sim.0.climate.cloud;
        for (mut btf, node) in &mut bq {
            if node.role == 0 || node.fallen {
                continue;
            }
            let w1 = (t * 1.7 + node.phase).sin();
            let w2 = (t * 2.5 + node.phase * 1.3).cos();
            btf.rotation = Quat::from_euler(EulerRot::XYZ, w2 * micro_amp * 0.45, 0.0, w1 * micro_amp);
        }
    }
}

/// Stretch and offset each cut-out's floor shadow along the sun's ground direction so morning
/// and evening shadows lengthen naturally across the moss.
fn paper_shadows(
    sun: Query<&Transform, (With<super::scene::Sun>, Without<PaperShadow>)>,
    mut q: Query<(&mut Transform, &PaperShadowBase), With<PaperShadow>>,
    added: Query<(), Added<PaperShadow>>,
    mut last: Local<Option<Vec3>>,
) {
    let Ok(stf) = sun.single() else { return };
    let dir = stf.forward().as_vec3();
    if *last == Some(dir) && added.is_empty() {
        return;
    }
    *last = Some(dir);
    let sun_y = (-dir.y).clamp(0.05, 1.0);
    let horiz = Vec2::new(dir.x, dir.z);
    let len = horiz.length();
    let (ux, uz, yaw) = if len > 1e-4 {
        let h = horiz / len;
        (h.x, h.y, h.x.atan2(h.y))
    } else {
        (0.0, 1.0, 0.0)
    };
    let stretch = 1.0 + (1.0 - sun_y).powi(2) * 1.45;
    let rot = Quat::from_rotation_y(yaw);
    for (mut t, b) in &mut q {
        let shift = b.r * (stretch - 1.0) * 0.42;
        t.translation = Vec3::new(b.x + ux * shift, b.y, b.z + uz * shift);
        t.rotation = rot;
        t.scale = Vec3::new(b.r * 0.82, 1.0, b.r * stretch);
    }
}

/// As the 3D plants: a paper plant standing between the camera and its focus is hidden, and in
/// the Below layer the ones on the cut-away side go with their ground.
fn paper_cutaway(sim: Res<Sim>, assets: Option<Res<PaperAssets>>, cam: Query<(&GlobalTransform, &CameraRig)>, cut: Res<GroundCut>, mut vis: Query<&mut Visibility, Or<(With<PaperPlant>, With<PaperShadow>)>>) {
    let Some(a) = assets else { return };
    let Ok((ct, rig)) = cam.single() else { return };
    let back = ct.back().as_vec3();
    for r in sim.0.rivals.iter().filter(|r| r.alive) {
        let Some(&(e, _, _)) = a.shown.get(&r.id) else { continue };
        let ground = sim.0.soil.ground_height(r.x, r.z);
        let rel = Vec3::new(r.x, ground + r.height * 0.5, r.z) - rig.focus;
        let along = rel.dot(back);
        let perp = (rel - back * along).length();
        let blocking = (along > 0.0 && perp < r.crown_r.max(r.height * 0.3) + rig.view_height * 0.18) || cut.removes(Vec3::new(r.x, 0.0, r.z));
        let v = if blocking { Visibility::Hidden } else { Visibility::Inherited };
        for e in [Some(e), a.shadows.get(&r.id).copied()].into_iter().flatten() {
            if let Ok(mut cur) = vis.get_mut(e) {
                if *cur != v {
                    *cur = v;
                }
            }
        }
    }
}

/// While the paper look is on, the 3D neighbours (crowns, trunks, fruit, snags) are hidden. The
/// rival renderer's own systems are paused meanwhile (`paper_active`).
fn hide_classic(look: Res<PaperLook>, gaea: Res<GaeaView>, mut q: Query<&mut Visibility, With<RivalVisual>>) {
    if !(look.0 && gaea.rainforest) {
        return;
    }
    for mut v in &mut q {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

/// A paper plant of the forest floor, scenery only (not a neighbour of the simulation).
#[derive(Component)]
struct Understory;

/// The paper understory: pitcher plants, sundews, orchids, ferns, bromeliads, vanilla and the
/// herb cards, scattered over the damp and shady floor of a rainforest world, standing in for the
/// 3D leafy props. Placed once per world (and when the look is switched), from the world's seed.
#[allow(clippy::too_many_arguments)]
fn place_understory(
    mut commands: Commands,
    sim: Res<Sim>,
    wg: Res<super::saves::WorldGen>,
    look: Res<PaperLook>,
    gaea: Res<GaeaView>,
    assets: Option<Res<PaperAssets>>,
    old: Query<Entity, With<Understory>>,
    mut seen: Local<Option<(u64, bool, bool)>>,
    mode: Res<super::bloom_split::BloomMode>,
) {
    let Some(a) = assets else { return };
    let on = look.0 && gaea.rainforest;
    // The floor flowers in the wet season, a third of its plants at a time (Auto), or as Gaea says.
    let flowering = match *mode {
        super::bloom_split::BloomMode::On => true,
        super::bloom_split::BloomMode::Off => false,
        super::bloom_split::BloomMode::Auto => sim.0.climate.season() == crate::sim::climate::Season::Wet,
    };
    if *seen == Some((wg.0, on, flowering)) {
        return;
    }
    *seen = Some((wg.0, on, flowering));
    for e in &old {
        commands.entity(e).despawn();
    }
    if !on {
        return;
    }
    use rand::{Rng, SeedableRng};
    let w = &sim.0;
    let pool: Vec<usize> = FLORA.iter().enumerate().filter(|(_, f)| matches!(f.form, PaperForm::Understory | PaperForm::Herb)).map(|(i, _)| i).collect();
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
            if rng.random::<f32>() > 0.14 + 0.3 * shade * damp {
                continue;
            }
            let (px, pz) = (cx + rng.random_range(-0.22..0.22), cz + rng.random_range(-0.22..0.22));
            if (px - po.x).powi(2) + (pz - po.z).powi(2) < 0.8 * 0.8 {
                continue;
            }
            let card = pool[rng.random_range(0..pool.len())];
            let stage = rng.random_range(1..4usize);
            let height = rng.random_range(0.3..0.8);
            let h = height / CARDS[card].fill[stage].1.max(0.2);
            let ground = super::scene::floor_at(w, px, pz);
            let flip = if rng.random::<bool>() { -1.0 } else { 1.0 };
            let lean = PaperLean(rng.random_range(-0.04..0.04), rng.random_range(-0.04..0.04));
            let seed = ((x as u32) << 16) ^ (z as u32) ^ (card as u32 * 97);
            let blooms = flowering && (*mode == super::bloom_split::BloomMode::On || hash01(seed, 61) < 0.35);
            let mat = card_mat(&a, card, 0, blooms);
            let e = commands
                .spawn((
                    Transform::from_xyz(px, ground - 0.01 * h, pz).with_scale(Vec3::new(h * flip, h, 1.0)),
                    Visibility::Inherited,
                    PaperPlant,
                    lean,
                    PaperSway::new(height, seed),
                    Understory,
                    super::below::Decor(Vec3::new(px, 0.0, pz)),
                ))
                .id();
            spawn_block_children(&mut commands, e, card, stage, &mat, &a, 1.0, seed, true, (1.0, 1.0), Vec3::new(h, h, 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_trees_drop_their_canopy_blocks_and_keep_the_trunk() {
        let b = |role: u8, order: u8| PaperBlock { rect: [0.0; 4], pivot: [0.0; 2], z: 0.0, role, order };
        let blocks = [b(0, 0), b(1, 1), b(1, 2), b(1, 3), b(1, 4)];
        assert_eq!(canopy_kept(&blocks, 1.0), 4);
        assert_eq!(canopy_kept(&blocks, 0.5), 2);
        assert_eq!(canopy_kept(&blocks, 0.0), 0);
        let kept = canopy_kept(&blocks, 0.5);
        assert!(block_kept(&blocks[0], 0), "the trunk always stands");
        assert!(block_kept(&blocks[1], kept) && block_kept(&blocks[2], kept));
        assert!(!block_kept(&blocks[3], kept) && !block_kept(&blocks[4], kept), "the top blocks fall first");
        // A fallen block lies at the foot, whatever the plant's height.
        for h in [0.5, 4.0, 20.0] {
            let t = fallen_tf(&blocks[4], 4, 7, Vec3::new(h, h, 1.0));
            let world_y = t.translation.y * h - 0.01 * h;
            assert!(world_y > 0.0 && world_y < 0.03, "{h}: {world_y}");
        }
    }

    #[test]
    fn every_form_has_a_card_and_strips_read() {
        assert_eq!(CARDS.len(), FLORA.len(), "one strip per species");
        for f in [PaperForm::Tree, PaperForm::Palm, PaperForm::Shrub, PaperForm::Herb, PaperForm::Understory] {
            assert!(FLORA.iter().any(|s| s.form == f), "no card for {f:?}");
        }
        for (c, s) in CARDS.iter().zip(FLORA) {
            let img = Image::from_buffer(c.strip, bevy::image::ImageType::Extension("png"), bevy::image::CompressedImageFormats::NONE, true, bevy::image::ImageSampler::Default, RenderAssetUsages::default()).expect(s.binomial);
            assert_eq!(img.texture_descriptor.size.width, img.texture_descriptor.size.height * 4, "{}: four square cells", s.binomial);
            assert!(c.fill.iter().all(|(w, h)| *w > 0.1 && *h > 0.1 && *w <= 1.0 && *h <= 1.0), "{}", s.binomial);
            let mut parts = s.binomial.split(' ');
            let (g, sp) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            assert!(g.chars().next().is_some_and(char::is_uppercase) && sp.chars().all(|c| c.is_ascii_lowercase() || c == '-') && parts.next().is_none(), "{}: a binomial", s.binomial);
        }
    }
}
