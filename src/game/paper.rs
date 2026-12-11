//! The shoebox-diorama look (prototype, rainforest only): the neighbouring plants are paper
//! cut-outs from Franz's life-stage cards instead of 3D crowns and trunks. Each species has a strip
//! of four stages (seedling, sapling, juvenile, mature, see `paper_cards`, made by
//! tools/make_paper.py); a plant stands in the stage selected by its age and height, scaled to its real
//! height, turned to face the camera, tinted by its health and the season. The simulation is not
//! touched. Gaea's "Paper look" switch (on by default) or the `--classic` argument turn it off.

use super::below::GroundCut;
use super::camera::CameraRig;
use super::gaea::GaeaView;
use super::palette::{self as pal, hash01, mix};
use super::paper_cards::CARDS;
use super::rival_render::RivalVisual;
use super::{DayTicked, Sim};
use crate::sim::climate::Season;
use crate::sim::flora::{FloraForm as PaperForm, FLORA};
use crate::sim::rival::{Form, Rival};
use crate::sim::World;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// A species' paper cut-outs (the species of `FLORA` at the same index).
pub struct PaperCard {
    /// PNG: four square cells side by side, the plant standing on each cell's bottom edge.
    pub strip: &'static [u8],
    /// Per stage, the share of its cell the cut-out fills (width, height).
    pub fill: [(f32, f32); 4],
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
        app.insert_resource(PaperLook(!CLASSIC.load(Ordering::Relaxed)))
            .add_systems(Startup, setup_paper)
            .add_systems(Update, (sync_paper, place_understory, face_camera.after(sync_paper).after(place_understory), paper_cutaway.after(sync_paper), paper_daylight.after(sync_paper), hide_classic));
    }
}

/// Health and look buckets (as the 3D crowns): healthy, thirsty, failing, short of nitrogen.
const LOOKS: usize = 4;

#[derive(Resource)]
struct PaperAssets {
    /// One quad per stage, its texture coordinates on that stage's cell; unit height and width,
    /// standing on y = 0, facing +z.
    stages: [Handle<Mesh>; 4],
    /// Per card, per look.
    mats: Vec<[Handle<StandardMaterial>; LOOKS]>,
    /// Per plant: its entity and what it shows (card, stage).
    shown: HashMap<u32, (Entity, usize, usize)>,
    /// Per look, today's tint (health and season); the daylight is laid over it every frame.
    tints: [Color; LOOKS],
    /// The soft contact shadow under each cut-out (one shared disc and material).
    shadow_mesh: Handle<Mesh>,
    shadow_mat: Handle<StandardMaterial>,
    shadows: HashMap<u32, Entity>,
}

/// A soft round shadow on the ground under a paper plant, like a standee on a table.
#[derive(Component)]
struct PaperShadow;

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

/// A paper plant standing for a neighbour.
#[derive(Component)]
struct PaperPlant;

fn stage_quad(stage: usize) -> Mesh {
    let (u0, u1) = (stage as f32 / 4.0, (stage + 1) as f32 / 4.0);
    // Lit as if facing up and toward the camera: flat, even light like the cards, never black
    // with the sun behind.
    let n = Vec3::new(0.0, 0.75, 0.66).normalize().to_array();
    let pos = vec![[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], [0.5, 1.0, 0.0], [-0.5, 0.0, 0.0], [0.5, 1.0, 0.0], [-0.5, 1.0, 0.0]];
    let uv = vec![[u0, 1.0], [u1, 1.0], [u1, 0.0], [u0, 1.0], [u1, 0.0], [u0, 0.0]];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![n; 6])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

fn setup_paper(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let stages = [0, 1, 2, 3].map(|s| meshes.add(stage_quad(s)));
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
    let mats = CARDS
        .iter()
        .zip(FLORA)
        .map(|(c, s)| {
            let tex = super::textures::load(&mut images, s.binomial, c.strip);
            [0; LOOKS].map(|_| {
                materials.add(StandardMaterial {
                    base_color: Color::WHITE,
                    base_color_texture: tex.clone(),
                    alpha_mode: AlphaMode::Mask(0.5),
                    // The cards have their light painted in: unlit, tinted by the daylight instead
                    // (`paper_daylight`), so they keep the cards' colours at noon and dim at night.
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                })
            })
        })
        .collect();
    commands.insert_resource(PaperAssets { stages, mats, shown: HashMap::new(), tints: [Color::WHITE; LOOKS], shadow_mesh, shadow_mat, shadows: HashMap::new() });
}

/// Which card a plant wears: its species' real species (see `World::assign_flora`), or for a
/// species without one (other biomes), by species among the cards of its growth form (about one
/// tree species in six a palm, as in the 3D look).
fn card_for(r: &Rival, w: &World) -> usize {
    if let Some(f) = w.species.get(r.species as usize).and_then(|s| s.flora) {
        if (f as usize) < CARDS.len() {
            return f as usize;
        }
    }
    let want = match r.form {
        Form::Tree if hash01(r.species, 41) < 1.0 / 6.0 => PaperForm::Palm,
        Form::Tree => PaperForm::Tree,
        Form::Shrub => PaperForm::Shrub,
        Form::Herb => PaperForm::Herb,
    };
    let pool: Vec<usize> = FLORA.iter().enumerate().filter(|(_, f)| f.form == want).map(|(i, _)| i).collect();
    if pool.is_empty() {
        return 0;
    }
    pool[((hash01(r.species, 43) * pool.len() as f32) as usize).min(pool.len() - 1)]
}

/// The seedling card stays through the first six months; height then selects later stages.
fn stage_for(r: &Rival) -> usize {
    if super::rival_render::seedling_age(r.age) {
        return 0;
    }
    let [a, b, c] = match r.form {
        Form::Tree => [0.3, 2.0, 8.0],
        Form::Shrub => [0.3, 0.8, 1.6],
        Form::Herb => [0.15, 0.35, 0.7],
    };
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

/// Where the plant stands and how big its quad is: the cut-out's height matches the plant's.
fn place(r: &Rival, ground: f32, card: usize, stage: usize) -> Transform {
    let fill = CARDS[card].fill[stage].1.max(0.2);
    let h = r.height.max(0.05) / fill;
    // A little stable variety, and a tiny lift so the paper base does not fight the ground.
    let s = 0.92 + 0.16 * hash01(r.id, 47);
    Transform::from_xyz(r.x, ground - 0.01 * h, r.z).with_scale(Vec3::new(h * s * if hash01(r.id, 48) < 0.5 { -1.0 } else { 1.0 }, h * s, 1.0))
}

#[allow(clippy::too_many_arguments)]
fn sync_paper(
    mut commands: Commands,
    sim: Res<Sim>,
    ticked: Res<DayTicked>,
    look: Res<PaperLook>,
    gaea: Res<GaeaView>,
    assets: Option<ResMut<PaperAssets>>,
    mut q: Query<(&mut Transform, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>), (With<PaperPlant>, Without<PaperShadow>)>,
    mut sq: Query<&mut Transform, (With<PaperShadow>, Without<PaperPlant>)>,
    mut drawn: Local<Option<(u32, bool)>>,
) {
    let Some(mut a) = assets else { return };
    let on = look.0 && gaea.rainforest;
    let day = sim.0.climate.day;
    if *drawn == Some((day, on)) && !ticked.0 {
        return;
    }
    *drawn = Some((day, on));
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
    let dry = if c.season() == Season::Dry { 0.3 * (c.season_progress() * 2.0).min(1.0) } else { 0.0 };
    let tint = [Color::WHITE, mix(Color::WHITE, pal::LEAF_YELLOW, 0.4), mix(Color::WHITE, pal::LEAF_DEAD, 0.65), mix(Color::WHITE, pal::LEAF_STARVED, 0.45)];
    a.tints = tint.map(|t| mix(t, pal::RF_DRY_CROWN, dry));
    let w = &sim.0;
    let mut alive = std::collections::HashSet::new();
    for r in w.rivals.iter().filter(|r| r.alive) {
        alive.insert(r.id);
        let (card, stage) = (card_for(r, &sim.0), stage_for(r));
        let ground = w.soil.ground_height(r.x, r.z);
        let tf = place(r, ground, card, stage);
        // The shadow: about as wide as the cut-out's base mound, a little wider for big crowns.
        let width = tf.scale.y * CARDS[card].fill[stage].0;
        let sr = (width * if stage == 3 { 0.32 } else { 0.24 }).max(0.03);
        let stf = Transform::from_xyz(r.x, ground + 0.004, r.z).with_scale(Vec3::new(sr, 1.0, sr * 0.75));
        match a.shadows.get(&r.id).copied() {
            Some(se) => {
                if let Ok(mut st) = sq.get_mut(se) {
                    if *st != stf {
                        *st = stf;
                    }
                }
            }
            None => {
                let se = commands.spawn((Mesh3d(a.shadow_mesh.clone()), MeshMaterial3d(a.shadow_mat.clone()), stf, PaperShadow, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver)).id();
                a.shadows.insert(r.id, se);
            }
        }
        let mat = a.mats[card][look_for(r)].clone();
        match a.shown.get(&r.id).copied() {
            Some((e, _, _)) => {
                if let Ok((mut t, mut mesh, mut m)) = q.get_mut(e) {
                    if t.translation != tf.translation || t.scale != tf.scale {
                        t.translation = tf.translation;
                        t.scale = tf.scale;
                    }
                    if mesh.0 != a.stages[stage] {
                        mesh.0 = a.stages[stage].clone();
                    }
                    if m.0 != mat {
                        m.0 = mat;
                    }
                }
                a.shown.insert(r.id, (e, card, stage));
            }
            None => {
                let e = commands.spawn((Mesh3d(a.stages[stage].clone()), MeshMaterial3d(mat), tf, PaperPlant)).id();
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
    for per_card in &a.mats {
        for (k, h) in per_card.iter().enumerate() {
            if let Some(mut m) = materials.get_mut(h) {
                let t = a.tints[k].to_linear();
                m.base_color = Color::linear_rgb(t.red * day[0], t.green * day[1], t.blue * day[2]);
            }
        }
    }
    // Your plant joins the paper: lit the same way, so it does not read as a pale 3D model among
    // the cut-outs (its own colours, health and season, stay in its vertices). A touch brighter
    // than the cards, so the eye finds it first.
    if let Some(p) = plant {
        for h in [&p.leaf, &p.stem] {
            if let Some(mut m) = materials.get_mut(h) {
                m.unlit = on;
                m.base_color = if on { Color::linear_rgb(day[0] * 1.08, day[1] * 1.08, day[2] * 1.08) } else { Color::WHITE };
            }
        }
    }
}

/// Every paper plant turns to face the camera (they all share its turn: the camera is
/// orthographic). Only when the camera turns.
fn face_camera(cam: Query<&CameraRig>, mut q: Query<&mut Transform, With<PaperPlant>>, added: Query<(), Added<PaperPlant>>, mut last: Local<Option<f32>>) {
    let Ok(rig) = cam.single() else { return };
    if *last == Some(rig.yaw) && added.is_empty() {
        return;
    }
    *last = Some(rig.yaw);
    let rot = Quat::from_rotation_y(rig.yaw);
    for mut t in &mut q {
        t.rotation = rot;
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
    mut seen: Local<Option<(u64, bool)>>,
) {
    let Some(a) = assets else { return };
    let on = look.0 && gaea.rainforest;
    if *seen == Some((wg.0, on)) {
        return;
    }
    *seen = Some((wg.0, on));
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
            let ground = w.soil.ground_height(px, pz);
            let flip = if rng.random::<bool>() { -1.0 } else { 1.0 };
            commands.spawn((
                Mesh3d(a.stages[stage].clone()),
                MeshMaterial3d(a.mats[card][0].clone()),
                Transform::from_xyz(px, ground - 0.01 * h, pz).with_scale(Vec3::new(h * flip, h, 1.0)),
                PaperPlant,
                Understory,
                super::below::Decor(Vec3::new(px, 0.0, pz)),
                bevy::light::NotShadowCaster,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
