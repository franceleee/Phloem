//! The diorama: ground slab with visible soil strata, rocks, sun, sky and seasons.

use super::below::{Decor, GroundCut};
use super::palette::{self as pal, hash01, shade};
use super::saves::WorldGen;
use super::{Clock, DayTicked, MapMode, Sim};
use crate::sim::climate::Season;
use crate::sim::soil::{LAYERS, LAYER_DEPTH};
use crate::sim::world::{CELL, GRID};
use bevy::asset::RenderAssetUsages;
use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;
use rand::{Rng, SeedableRng};

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(pal::SKY_DAY))
            .insert_resource(GlobalAmbientLight { color: Color::WHITE, brightness: 400.0, ..default() })
            .add_systems(Startup, spawn_scene)
            .add_systems(Update, (regen_scene.after(super::advance_clock), update_sun, update_ground.after(regen_scene), tint_ground_cover.after(regen_scene)));
    }
}

#[derive(Component)]
pub struct Sun;

#[derive(Component)]
pub struct GroundTop;

/// Grass and fern tufts: pure decoration, drawn in bulk, no shadows.
#[derive(Resource)]
pub(super) struct GroundCover {
    mats: Vec<Handle<StandardMaterial>>,
    /// Today's base colours (before the paper look's daylight tint).
    tints: [Color; 4],
}

#[derive(Resource)]
pub(super) struct GroundState {
    mode: MapMode,
    cut: GroundCut,
    handle: Handle<Mesh>,
    walls: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    floor_tex: Option<Handle<Image>>,
    paper_floor_tex: Option<Handle<Image>>,
}

/// Mesh helper: append a flat-shaded triangle with one colour per vertex.
pub fn tri(pos: &mut Vec<[f32; 3]>, nor: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>, a: Vec3, b: Vec3, c: Vec3, ca: [f32; 4], cb: [f32; 4], cc: [f32; 4]) {
    let n = (b - a).cross(c - a).normalize_or_zero();
    pos.extend([a.to_array(), b.to_array(), c.to_array()]);
    nor.extend([n.to_array(); 3]);
    col.extend([ca, cb, cc]);
}

pub fn build_mesh(mut pos: Vec<[f32; 3]>, mut nor: Vec<[f32; 3]>, mut col: Vec<[f32; 4]>) -> Mesh {
    if pos.is_empty() {
        // An empty mesh upsets the renderer; keep one invisible, zero-area triangle far below ground.
        pos = vec![[0.0, -50.0, 0.0]; 3];
        nor = vec![[0.0, 1.0, 0.0]; 3];
        col = vec![[0.0; 4]; 3];
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
}

/// Smooth shading for a flat-shaded mesh (three vertices per triangle): each vertex takes the
/// area-weighted average normal of the faces meeting at its position, except across creases
/// sharper than `crease_deg`, which stay sharp. Positions and colours are untouched.
pub fn smooth(mut mesh: Mesh, crease_deg: f32) -> Mesh {
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return mesh };
    let ps: Vec<Vec3> = ps.iter().map(|p| Vec3::from_array(*p)).collect();
    let mut face = vec![Vec3::Y; ps.len()];
    for t in 0..ps.len() / 3 {
        let n = (ps[t * 3 + 1] - ps[t * 3]).cross(ps[t * 3 + 2] - ps[t * 3]);
        face[t * 3..t * 3 + 3].fill(n);
    }
    let key = |p: Vec3| ((p.x * 1e4).round() as i64, (p.y * 1e4).round() as i64, (p.z * 1e4).round() as i64);
    let mut groups: std::collections::HashMap<(i64, i64, i64), Vec<usize>> = std::collections::HashMap::new();
    for (i, p) in ps.iter().enumerate() {
        groups.entry(key(*p)).or_default().push(i);
    }
    let cos_crease = crease_deg.to_radians().cos();
    let mut out = vec![[0.0f32, 1.0, 0.0]; ps.len()];
    for g in groups.values() {
        for &i in g {
            let ni = face[i].normalize_or_zero();
            let sum: Vec3 = g.iter().map(|&j| face[j]).filter(|nj| ni.dot(nj.normalize_or_zero()) >= cos_crease).sum();
            out[i] = sum.normalize_or(ni).to_array();
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, out);
    mesh
}

pub fn lin(c: Color) -> [f32; 4] {
    c.to_linear().to_f32_array()
}

use pal::mix;

fn spawn_scene(
    mut commands: Commands,
    sim: Res<Sim>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mode: Res<MapMode>,
    mut soft: ResMut<super::room::SoftRoom>,
) {
    let w = &sim.0;
    // Sun: one shadow cascade fitted to what the camera sees (it sits 60 m from its focus, so
    // nothing visible is farther than about 100 m), on a 4096 px shadow map for crisp shadows.
    // The GTX 1080 floor (VISION.md section 8) affords it; MSAA 4x is Bevy's default.
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: 4096 });
    commands.spawn((
        DirectionalLight { illuminance: 9000.0, shadow_maps_enabled: true, color: Color::srgb(1.0, 0.96, 0.88), ..default() },
        Transform::from_xyz(0.0, 10.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: 0.0, maximum_distance: 100.0, first_cascade_far_bound: 100.0, ..default() }.build(),
        Sun,
    ));

    let vertex_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, ..default() });
    // The ground's own material: the soft moss grain from the cards over the floor's colours
    // (swapped to the richer moss-and-litter collage in the rainforest paper look).
    let floor_tex = super::textures::load(&mut images, "floor", super::textures::FLOOR);
    let paper_floor_tex = super::textures::load(&mut images, "paper_floor", super::textures::PAPER_FLOOR);
    let ground_mat = materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: floor_tex.clone(), perceptual_roughness: 0.95, ..default() });

    // Top surface.
    let none = GroundCut(None);
    let top = meshes.add(ground_mesh(&sim, *mode, &none, 0.0, false));
    commands.spawn((Mesh3d(top.clone()), MeshMaterial3d(ground_mat.clone()), GroundTop));

    // Side walls showing the strata, like a cut-away terrarium.
    let walls = meshes.add(walls_mesh(&sim, &none));
    commands.spawn((Mesh3d(walls.clone()), MeshMaterial3d(vertex_mat.clone())));
    commands.insert_resource(GroundState { mode: *mode, cut: none, handle: top, walls, mat: ground_mat, floor_tex, paper_floor_tex });

    // Ground cover and rocks, placed from the soil (rebuilt when another world is loaded).
    let blade = meshes.add(tuft_mesh(false));
    let fern = meshes.add(tuft_mesh(true));
    // Ground cover wears the cut-outs of the leaf atlas (the fern and grass cards, and the veined
    // leaf on the rainforest's leafy tufts), cut along their outline.
    let cover_tex = super::textures::load(&mut images, "leaves", super::textures::LEAVES);
    let cover_mats: Vec<Handle<StandardMaterial>> = (0..4)
        .map(|_| materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: cover_tex.clone(), alpha_mode: AlphaMode::Mask(0.5), perceptual_roughness: 0.9, double_sided: true, cull_mode: None, ..default() }))
        .collect();
    // Rocks wear the painted lichen grain, fallen logs the furrowed bark grain.
    let rock_tex = super::textures::load(&mut images, "lichen", super::textures::LICHEN);
    let log_tex = super::textures::load(&mut images, "bark", super::textures::BARK);
    let rock_mesh = meshes.add(super::textures::planar_uvs(rock_mesh(), 1.8));
    let rock_mat = materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: rock_tex, perceptual_roughness: 1.0, ..default() });
    let log_mat = materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: log_tex, perceptual_roughness: 0.95, ..default() });
    let dew_mesh = meshes.add(Sphere::new(1.0).mesh().ico(0).expect("icosphere"));
    let dew_mat = materials.add(StandardMaterial { base_color: pal::DEW, emissive: LinearRgba::from(pal::DEW) * 0.6, perceptual_roughness: 0.1, ..default() });
    let mushroom_mesh = meshes.add(mushroom_mesh());
    let mushroom_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.8, ..default() });
    let flower_mesh = meshes.add(flower_mesh());
    let flower_mats = pal::FLOWERS.iter().map(|c| materials.add(StandardMaterial { base_color: *c, perceptual_roughness: 0.7, double_sided: true, cull_mode: None, ..default() })).collect();
    let log_mesh = meshes.add(super::textures::planar_uvs(log_mesh(), 2.5));
    let puddle_mesh = meshes.add(puddle_mesh());
    let puddle_mat = materials.add(StandardMaterial { base_color: pal::PUDDLE, perceptual_roughness: 0.06, reflectance: 0.7, ..default() });
    let assets = DecorAssets { blade, fern, rock_mesh, rock_mat, log_mat, dew_mesh, dew_mat, mushroom_mesh, mushroom_mat, flower_mesh, log_mesh, puddle_mesh, puddle_mat, flower_mats };
    spawn_decor(&mut commands, w, &assets, &cover_mats, &mut soft);
    commands.insert_resource(assets);
    commands.insert_resource(GroundCover { mats: cover_mats, tints: [Color::WHITE; 4] });
}

#[derive(Resource)]
pub struct DecorAssets {
    blade: Handle<Mesh>,
    fern: Handle<Mesh>,
    rock_mesh: Handle<Mesh>,
    rock_mat: Handle<StandardMaterial>,
    log_mat: Handle<StandardMaterial>,
    dew_mesh: Handle<Mesh>,
    dew_mat: Handle<StandardMaterial>,
    mushroom_mesh: Handle<Mesh>,
    mushroom_mat: Handle<StandardMaterial>,
    flower_mesh: Handle<Mesh>,
    log_mesh: Handle<Mesh>,
    puddle_mesh: Handle<Mesh>,
    puddle_mat: Handle<StandardMaterial>,
    /// Flower colours; recoloured for the rainforest look.
    pub flower_mats: Vec<Handle<StandardMaterial>>,
}

/// A puddle in a low, damp spot: fills after heavy rain, dries up over the next days.
#[derive(Component)]
pub struct Puddle {
    pub size: f32,
}

/// A wildflower in a sunny, open spot: blooms in spring and early summer.
#[derive(Component)]
pub struct Flower {
    pub size: f32,
    /// 0..1: when in the flowering season this one opens (early or late bloomer).
    pub timing: f32,
}

/// A mushroom in damp shade: shows in autumn (and after soaking rain), gone the rest of the year.
#[derive(Component)]
pub struct Mushroom {
    pub size: f32,
}

/// A grass or fern tuft that sways in the breeze: its resting turn and a phase so neighbours differ.
#[derive(Component)]
pub struct Tuft {
    pub yaw: f32,
    pub phase: f32,
}

/// A dew drop on a tuft tip, shown on damp mornings. Holds its full size.
#[derive(Component)]
pub struct Dew {
    pub size: f32,
    pub phase: f32,
}

/// Grass, fern tufts, logs, pools, flowers, mushrooms and rocks for a world, tuned per biome.
fn spawn_decor(commands: &mut Commands, w: &crate::sim::World, a: &DecorAssets, cover_mats: &[Handle<StandardMaterial>], soft: &mut super::room::SoftRoom) {
    use super::room::{Footprint, Overgrown, Placer};
    use crate::sim::biome::Biome;
    use crate::sim::space::Thing;
    let biome = w.biome();
    soft.clear(Placer::Scene);
    let (blade, fern, rock_mesh, rock_mat) = (&a.blade, &a.fern, &a.rock_mesh, &a.rock_mat);
    let mut crng = rand_chacha::ChaCha8Rng::seed_from_u64(w.seed ^ 0x6A55);
    let po = w.player.origin;
    for z in 0..GRID {
        for x in 0..GRID {
            let i = w.soil.idx(x, z);
            if w.soil.rock[i] {
                continue;
            }
            let moist = w.soil.capacity[i][0] / 40.0;
            let n = match biome {
                Biome::Desert => if crng.random::<f32>() < 0.28 { 1 } else { 0 },
                Biome::Alpine => if crng.random::<f32>() < 0.65 { 1 + crng.random_range(0..2) } else { 0 },
                Biome::Wetland => (1.5 + moist * 3.5) as usize + crng.random_range(0..3),
                _ => (1.0 + moist * 3.0) as usize + crng.random_range(0..3),
            };
            for _ in 0..n {
                let (cx, cz) = w.soil.cell_centre(x, z);
                let px = cx + crng.random_range(-0.25..0.25);
                let pz = cz + crng.random_range(-0.25..0.25);
                if (px - po.x).powi(2) + (pz - po.z).powi(2) < 0.35 * 0.35 {
                    continue;
                }
                let fern_chance = match biome {
                    Biome::Desert | Biome::Alpine => 0.0,
                    Biome::Wetland => 0.42,
                    _ => 0.25,
                };
                let is_fern = crng.random::<f32>() < fern_chance;
                let s = match biome {
                    Biome::Desert => crng.random_range(0.05..0.12),
                    Biome::Alpine => crng.random_range(0.04..0.10),
                    Biome::Wetland => if is_fern { crng.random_range(0.14..0.34) } else { crng.random_range(0.08..0.20) },
                    _ => if is_fern { crng.random_range(0.12..0.3) } else { crng.random_range(0.06..0.16) },
                };
                let yaw = crng.random_range(0.0..6.28);
                let mat = cover_mats[crng.random_range(0..4)].clone();
                let dew = crng.random::<f32>() < 0.35;
                let (size, tx, ty, tz, dphase) = (crng.random_range(0.006..0.011), crng.random_range(-0.3..0.3), crng.random_range(0.5..0.85), crng.random_range(-0.3..0.3), crng.random_range(0.0..6.28));
                // Low cover may grow among the clumps, but not out of a rock, a log or a trunk.
                let r = s * if is_fern { TUFT_FERN_R } else { TUFT_BLADE_R };
                if !soft.take(w, px, pz, r * 0.8, None, false, Placer::Scene) {
                    continue;
                }
                commands.spawn((
                    Decor(Vec3::new(px, 0.0, pz)),
                    Mesh3d(if is_fern { fern.clone() } else { blade.clone() }),
                    MeshMaterial3d(mat),
                    Transform::from_xyz(px, floor_at(w, px, pz), pz).with_scale(Vec3::splat(s)).with_rotation(Quat::from_rotation_y(yaw)),
                    bevy::light::NotShadowCaster,
                    Tuft { yaw, phase: px * 1.3 + pz * 0.7 },
                    Footprint(r, None),
                    Overgrown::default(),
                ));
                // Now and then a dew drop near the tuft's tip (shown on damp mornings only).
                if dew {
                    let tip = Vec3::new(px + tx * s, floor_at(w, px, pz) + s * ty, pz + tz * s);
                    commands.spawn((
                        Decor(Vec3::new(px, 0.0, pz)),
                        Mesh3d(a.dew_mesh.clone()),
                        MeshMaterial3d(a.dew_mat.clone()),
                        Transform::from_translation(tip).with_scale(Vec3::ZERO),
                        bevy::light::NotShadowCaster,
                        Dew { size, phase: dphase },
                        Footprint(r, None),
                        Overgrown::default(),
                    ));
                }
            }
        }
    }
    // The hard things on the ground, exactly where the simulation keeps them (space.rs): stones
    // and fallen logs here; boulders, stumps, mounds, ridges and branches in props.rs.
    for t in &w.ground {
        let (x, z) = (t.x, t.z);
        let rot = Quat::from_rotation_y(t.yaw);
        match t.kind {
            Thing::Rock | Thing::Cobble => {
                let s = t.scale[2];
                commands.spawn((
                    Decor(Vec3::new(x, 0.0, z)),
                    Mesh3d(rock_mesh.clone()),
                    MeshMaterial3d(rock_mat.clone()),
                    super::props::Edged,
                    Transform::from_xyz(x, floor_at(w, x, z) + s * 0.25, z).with_scale(Vec3::from_array(t.scale)).with_rotation(rot),
                ));
            }
            Thing::Log => {
                commands.spawn((
                    Decor(Vec3::new(x, 0.0, z)),
                    Mesh3d(a.log_mesh.clone()),
                    MeshMaterial3d(a.log_mat.clone()), // furrowed bark over the log's vertex colours
                    super::props::Edged,
                    Transform::from_xyz(x, floor_at(w, x, z) + t.r * 0.8, z).with_scale(Vec3::from_array(t.scale)).with_rotation(rot),
                ));
            }
            _ => {}
        }
    }
    // Puddle hollows in the dampest low spots (a puddle may lie against a log or a rock).
    let mut lrng = rand_chacha::ChaCha8Rng::seed_from_u64(w.seed ^ 0x1065 ^ 0x9D1E);
    for z in 1..GRID - 1 {
        for x in 1..GRID - 1 {
            let i = w.soil.idx(x, z);
            let (cx, cz) = w.soil.cell_centre(x, z);
            if w.soil.rock[i] || (cx - po.x).powi(2) + (cz - po.z).powi(2) < 1.2 * 1.2 {
                continue;
            }
            let (puddle_cap, puddle_chance, puddle_min, puddle_max) = match biome {
                Biome::Desert => (999.0, 0.0, 0.0, 0.0),
                Biome::Alpine => (999.0, 0.0, 0.0, 0.0),
                Biome::Wetland => (26.0, 0.38, 0.26, 0.52),
                _ => (32.0, 0.18, 0.18, 0.38),
            };
            if w.soil.capacity[i][0] > puddle_cap && lrng.random::<f32>() < puddle_chance {
                commands.spawn((
                    Decor(Vec3::new(cx, 0.0, cz)),
                    Mesh3d(a.puddle_mesh.clone()),
                    MeshMaterial3d(a.puddle_mat.clone()),
                    Transform::from_xyz(cx + lrng.random_range(-0.1..0.1), w.soil.height[i] + 0.006, cz + lrng.random_range(-0.1..0.1))
                        .with_scale(Vec3::ZERO)
                        .with_rotation(Quat::from_rotation_y(lrng.random_range(0.0..6.28))),
                    bevy::light::NotShadowCaster,
                    Puddle { size: lrng.random_range(puddle_min..puddle_max) },
                ));
            }
        }
    }
    // Wildflowers in patches on sunny, open cells (sized 0 until they bloom): each flower on its
    // own spot, none inside a rock, a log, a trunk or another flower.
    let mut frng = rand_chacha::ChaCha8Rng::seed_from_u64(w.seed ^ 0xF1A0);
    for z in 0..GRID {
        for x in 0..GRID {
            let i = w.soil.idx(x, z);
            if w.soil.rock[i] || w.ground_light[i] < 0.55 || frng.random::<f32>() > 0.12 {
                continue;
            }
            let (cx, cz) = w.soil.cell_centre(x, z);
            if (cx - po.x).powi(2) + (cz - po.z).powi(2) < 0.5 * 0.5 {
                continue;
            }
            // One colour per patch, like real drifts of one species.
            let mat = a.flower_mats[frng.random_range(0..a.flower_mats.len())].clone();
            let timing = frng.random::<f32>();
            for _ in 0..frng.random_range(2..7) {
                let (fx, fz) = (cx + frng.random_range(-0.24..0.24), cz + frng.random_range(-0.24..0.24));
                let (yaw, size) = (frng.random_range(0.0..6.28), frng.random_range(0.1..0.18));
                if !soft.take(w, fx, fz, size * FLOWER_R, None, true, Placer::Scene) {
                    continue;
                }
                let p = Vec3::new(fx, floor_at(w, fx, fz), fz);
                commands.spawn((
                    Decor(Vec3::new(p.x, 0.0, p.z)),
                    Mesh3d(a.flower_mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_translation(p).with_scale(Vec3::ZERO).with_rotation(Quat::from_rotation_y(yaw)),
                    bevy::light::NotShadowCaster,
                    Flower { size, timing },
                    Footprint(size * FLOWER_R, None),
                    Overgrown::default(),
                ));
            }
        }
    }
    // Mushrooms in small clusters on damp, shaded cells (sized 0 until the season comes).
    if biome != Biome::Desert {
        let mut mrng = rand_chacha::ChaCha8Rng::seed_from_u64(w.seed ^ 0xF0F1);
        for z in 0..GRID {
            for x in 0..GRID {
                let i = w.soil.idx(x, z);
                if w.soil.rock[i] || w.soil.capacity[i][0] < 25.0 || mrng.random::<f32>() > 0.06 {
                    continue;
                }
                let (cx, cz) = w.soil.cell_centre(x, z);
                if (cx - po.x).powi(2) + (cz - po.z).powi(2) < 0.5 * 0.5 {
                    continue;
                }
                for _ in 0..mrng.random_range(1..5) {
                    let (mx, mz) = (cx + mrng.random_range(-0.2..0.2), cz + mrng.random_range(-0.2..0.2));
                    let (yaw, size) = (mrng.random_range(0.0..6.28), mrng.random_range(0.025..0.06));
                    if !soft.take(w, mx, mz, size * MUSHROOM_R, None, true, Placer::Scene) {
                        continue;
                    }
                    let p = Vec3::new(mx, floor_at(w, mx, mz), mz);
                    commands.spawn((
                        Decor(Vec3::new(p.x, 0.0, p.z)),
                        Mesh3d(a.mushroom_mesh.clone()),
                        MeshMaterial3d(a.mushroom_mat.clone()),
                        Transform::from_translation(p).with_scale(Vec3::ZERO).with_rotation(Quat::from_rotation_y(yaw)),
                        bevy::light::NotShadowCaster,
                        Mushroom { size },
                        Footprint(size * MUSHROOM_R, None),
                        Overgrown::default(),
                    ));
                }
            }
        }
    }
}

/// Unit sizes of the small decor (radius at scale 1, from their meshes; a test checks them).
const TUFT_BLADE_R: f32 = 0.83;
const TUFT_FERN_R: f32 = 1.03;
const FLOWER_R: f32 = 0.35;
const MUSHROOM_R: f32 = 0.5;

/// Another world was loaded: new ground, walls, tufts and rocks, and the season's grass colour.
#[allow(clippy::too_many_arguments)]
pub(super) fn regen_scene(
    mut commands: Commands,
    world_gen: Res<WorldGen>,
    mut seen: Local<u64>,
    sim: Res<Sim>,
    assets: Option<Res<DecorAssets>>,
    cover: Option<Res<GroundCover>>,
    mut state: ResMut<GroundState>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Decor>>,
    mut ticked: ResMut<DayTicked>,
    mut soft: ResMut<super::room::SoftRoom>,
) {
    if *seen == world_gen.0 {
        return;
    }
    *seen = world_gen.0;
    let (Some(assets), Some(cover)) = (assets, cover) else { return };
    for e in &old {
        commands.entity(e).despawn();
    }
    spawn_decor(&mut commands, &sim.0, &assets, &cover.mats, &mut soft);
    if let Some(mut m) = meshes.get_mut(&state.walls) {
        *m = walls_mesh(&sim, &state.cut);
    }
    state.cut = GroundCut(Some((Vec3::NAN, Vec3::NAN))); // differs from any real cut: forces the ground to rebuild
    ticked.0 = true; // everything drawn per day (rivals, colours) refreshes once
}

/// Corner height: average of the cells touching a grid corner.
/// The drawn floor's height at a point: the same surface as the ground mesh (corner heights,
/// two triangles per cell), not the cell's flat height, so things set on it sit on it.
pub fn floor_height(sim: &Sim, wx: f32, wz: f32) -> f32 {
    floor_at(&sim.0, wx, wz)
}

/// `floor_height` for a world.
pub fn floor_at(w: &crate::sim::world::World, wx: f32, wz: f32) -> f32 {
    let s = &w.soil;
    let corner = |cx: usize, cz: usize| -> f32 {
        let mut h = 0.0f32;
        let mut n = 0.0f32;
        for (dx, dz) in [(0i32, 0i32), (-1, 0), (0, -1), (-1, -1)] {
            let (x, z) = (cx as i32 + dx, cz as i32 + dz);
            if x >= 0 && z >= 0 && (x as usize) < s.nx && (z as usize) < s.nz {
                h += s.height[s.idx(x as usize, z as usize)];
                n += 1.0;
            }
        }
        h / n.max(1.0)
    };
    let half = GRID as f32 * CELL * 0.5;
    let fx = ((wx + half) / CELL).clamp(0.0, s.nx as f32 - 1e-4);
    let fz = ((wz + half) / CELL).clamp(0.0, s.nz as f32 - 1e-4);
    let (x, z) = (fx.floor() as usize, fz.floor() as usize);
    let (u, v) = (fx - x as f32, fz - z as f32);
    let (h00, h10, h01, h11) = (corner(x, z), corner(x + 1, z), corner(x, z + 1), corner(x + 1, z + 1));
    if v >= u {
        h00 + (h11 - h01) * u + (h01 - h00) * v
    } else {
        h00 + (h10 - h00) * u + (h11 - h10) * v
    }
}

fn corner_height(sim: &Sim, cx: usize, cz: usize) -> f32 {
    let s = &sim.0.soil;
    let mut h = 0.0f32;
    let mut n = 0.0f32;
    for (dx, dz) in [(0i32, 0i32), (-1, 0), (0, -1), (-1, -1)] {
        let x = cx as i32 + dx;
        let z = cz as i32 + dz;
        if x >= 0 && z >= 0 && (x as usize) < s.nx && (z as usize) < s.nz {
            h += s.height[s.idx(x as usize, z as usize)];
            n += 1.0;
        }
    }
    h / n.max(1.0)
}

/// A low, faceted boulder: an icosphere with its corners pushed in and out, light top faces, darker sides.
fn rock_mesh() -> Mesh {
    let ico = Sphere::new(1.0).mesh().ico(2).expect("icosphere");
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = ico.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return build_mesh(Vec::new(), Vec::new(), Vec::new());
    };
    let bump = |p: Vec3| -> Vec3 {
        // Same corner, same bump: faces stay joined.
        let k = ((p.x * 7.0).round() as i32 * 73856093 ^ (p.y * 7.0).round() as i32 * 19349663 ^ (p.z * 7.0).round() as i32 * 83492791) as u32;
        p * (0.88 + hash01(k, 7) * 0.18)
    };
    let pts: Vec<Vec3> = ps.iter().map(|p| bump(Vec3::from_array(*p))).collect();
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let tris: Vec<[usize; 3]> = match ico.indices() {
        Some(ix) => ix.iter().collect::<Vec<_>>().chunks(3).map(|c| [c[0], c[1], c[2]]).collect(),
        None => (0..pts.len() / 3).map(|k| [k * 3, k * 3 + 1, k * 3 + 2]).collect(),
    };
    for (f, t) in tris.iter().enumerate() {
        let (a, b, c) = (pts[t[0]], pts[t[1]], pts[t[2]]);
        // Colour by vertex (lighter where the stone faces up), so faces blend instead of showing.
        let tone = |p: Vec3, k: usize| {
            let up = p.normalize_or_zero().y.max(0.0);
            lin(shade(mix(pal::ROCK_DARK, pal::ROCK, 0.3 + up * 0.7), 0.94 + hash01(k as u32, 3) * 0.1))
        };
        let _ = f;
        tri(&mut pos, &mut nor, &mut col, a, b, c, tone(a, t[0]), tone(b, t[1]), tone(c, t[2]));
    }
    // A worn, rounded stone rather than a cut gem.
    smooth(build_mesh(pos, nor, col), 85.0)
}

fn season_grass(sim: &Sim) -> Color {
    let c = &sim.0.climate;
    let (spring, summer, autumn, winter) = (pal::GRASS_SPRING, pal::GRASS_SUMMER, pal::GRASS_AUTUMN, pal::GRASS_WINTER);
    let t = c.season_progress();
    match c.season() {
        Season::Spring => mix(winter, spring, (t * 3.0).min(1.0)),
        Season::Summer => mix(spring, summer, t),
        Season::Autumn => mix(summer, autumn, t),
        Season::Winter => mix(autumn, winter, (t * 3.0).min(1.0)),
        Season::Wet => summer,
        Season::Dry => mix(summer, autumn, t),
    }
}

/// How far the dry season has browned the rainforest floor (0..1): it builds over the first half
/// of the dry season and is gone soon after the rains return.
pub fn rf_dry_look(sim: &Sim) -> f32 {
    let c = &sim.0.climate;
    match c.season() {
        Season::Dry => (c.season_progress() * 2.0).min(1.0),
        Season::Wet => (1.0 - c.season_progress() * 10.0).max(0.0),
        _ => 0.0,
    }
}

fn cell_colour(sim: &Sim, mode: MapMode, i: usize, grass: Color) -> Color {
    let w = &sim.0;
    let s = &w.soil;
    match mode {
        MapMode::Normal => {
            let moist = s.moisture(i);
            let shade = 1.0 - w.ground_light[i];
            let (floor_base, soil_base) = match w.biome() {
                crate::sim::biome::Biome::Desert => (pal::DESERT_FLOOR, pal::DESERT_SOIL),
                crate::sim::biome::Biome::Wetland => (pal::WETLAND_FLOOR, pal::WETLAND_SOIL),
                crate::sim::biome::Biome::Alpine => (pal::ALPINE_FLOOR, pal::ALPINE_SOIL),
                _ => (grass, pal::BARE_SOIL),
            };
            let mut c = mix(floor_base, soil_base, shade * 0.6);
            // Moss in damp shade.
            c = mix(c, pal::MOSS, ((moist - 0.5) * 2.0).clamp(0.0, 1.0) * ((shade - 0.3) * 2.0).clamp(0.0, 1.0) * 0.6);
            c = mix(c, pal::WET_SOIL, (moist - 0.6).max(0.0) * 0.4);
            // Dry soil: the grass turns straw-coloured, most in the open sun.
            c = mix(c, pal::DRY_GRASS, dryness(moist) * (1.0 - shade * 0.5) * 0.75);
            if s.rock[i] {
                c = mix(c, pal::ROCK, 0.6);
            }
            c
        }
        MapMode::Light => {
            let l = w.ground_light[i];
            ramp(&[(0.0, Color::srgb(0.10, 0.06, 0.25)), (0.4, Color::srgb(0.55, 0.20, 0.45)), (0.75, Color::srgb(0.95, 0.55, 0.20)), (1.0, Color::srgb(1.0, 0.95, 0.55))], l)
        }
        // Soil the roots have not felt: a veil of fog over the plain ground, thinner at the edge
        // of what they know, so the map reads as fog of war lifting as the roots explore.
        MapMode::Moisture | MapMode::Nitrogen if !w.is_explored(i) => {
            let g = crate::sim::world::GRID;
            let (x, z) = (i % g, i / g);
            let edge = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dz)| {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                nx >= 0 && nz >= 0 && (nx as usize) < g && (nz as usize) < g && w.is_explored(nz as usize * g + nx as usize)
            });
            mix(cell_colour(sim, MapMode::Normal, i, grass), pal::UNEXPLORED, if edge { 0.5 } else { 0.78 })
        }
        MapMode::Moisture => {
            let m = s.moisture(i);
            ramp(&[(0.0, Color::srgb(0.70, 0.52, 0.30)), (0.5, Color::srgb(0.55, 0.65, 0.55)), (1.0, Color::srgb(0.15, 0.35, 0.75))], m)
        }
        MapMode::Nitrogen => {
            let n = (s.nitrogen_total(i) / 16.0).clamp(0.0, 1.0);
            ramp(&[(0.0, Color::srgb(0.85, 0.82, 0.65)), (0.5, Color::srgb(0.55, 0.70, 0.35)), (1.0, Color::srgb(0.10, 0.40, 0.20))], n)
        }
    }
}

pub fn ramp(stops: &[(f32, Color)], t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    for k in 1..stops.len() {
        if t <= stops[k].0 {
            let (a, ca) = stops[k - 1];
            let (b, cb) = stops[k];
            return mix(ca, cb, (t - a) / (b - a).max(1e-5));
        }
    }
    stops.last().unwrap().1
}

/// How far a point lies on the cut-away side of the plane (positive: removed).
fn cut_side(cut: &GroundCut, p: Vec3) -> f32 {
    match cut.0 {
        Some((o, toward)) => (Vec3::new(p.x, 0.0, p.z) - Vec3::new(o.x, 0.0, o.z)).dot(toward),
        None => -1.0,
    }
}

/// A ground triangle with the part on the cut-away side clipped off at the plane, so the cut
/// edge of the floor runs straight along the cross-section instead of in cell-sized steps.
fn clipped_tri(pos: &mut Vec<[f32; 3]>, nor: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>, cut: &GroundCut, p: [Vec3; 3], c: [[f32; 4]; 3]) {
    let d = p.map(|v| cut_side(cut, v));
    if d.iter().all(|&x| x <= 0.0) {
        tri(pos, nor, col, p[0], p[1], p[2], c[0], c[1], c[2]);
        return;
    }
    // Sutherland-Hodgman against one plane: keep the side where d <= 0.
    let mut poly: Vec<(Vec3, [f32; 4])> = Vec::with_capacity(4);
    for k in 0..3 {
        let (a, b) = (k, (k + 1) % 3);
        if d[a] <= 0.0 {
            poly.push((p[a], c[a]));
        }
        if (d[a] <= 0.0) != (d[b] <= 0.0) {
            let t = d[a] / (d[a] - d[b]);
            let mut cc = [0.0; 4];
            for j in 0..4 {
                cc[j] = c[a][j] + (c[b][j] - c[a][j]) * t;
            }
            poly.push((p[a].lerp(p[b], t), cc));
        }
    }
    for k in 1..poly.len().saturating_sub(1) {
        tri(pos, nor, col, poly[0].0, poly[k].0, poly[k + 1].0, poly[0].1, poly[k].1, poly[k + 1].1);
    }
}

fn ground_mesh(sim: &Sim, mode: MapMode, cut: &GroundCut, snow: f32, rf: bool) -> Mesh {
    let s = &sim.0.soil;
    let half = GRID as f32 * CELL * 0.5;
    // Rainforest look: dark green floor all year, red soil where bare, plenty of litter.
    let grass = if rf { pal::FOREST_FLOOR } else { season_grass(sim) };
    let fall = leaf_fall(sim);
    let dry_look = if rf { rf_dry_look(sim) } else { 0.0 };
    // Where plants actually dropped their leaves and wood (the soil's organic matter), more litter lies.
    let mean_org = (s.organic.iter().sum::<f32>() / s.organic.len().max(1) as f32).max(1e-3);
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    // Each kept cell and its colour; the mesh is built after all are known (corners blend them).
    let mut cells: Vec<(usize, usize, usize, Color)> = Vec::new();
    for z in 0..s.nz {
        for x in 0..s.nx {
            let i = s.idx(x, z);
            let (wx, wz) = s.cell_centre(x, z);
            // A cell wholly on the cut-away side goes; one the plane crosses is clipped below.
            let h = CELL * 0.5;
            if [(-h, -h), (h, -h), (-h, h), (h, h)].iter().all(|(dx, dz)| cut.removes(Vec3::new(wx + dx, 0.0, wz + dz))) {
                continue;
            }
            let mut base = cell_colour(sim, mode, i, grass);
            if rf && mode == MapMode::Normal {
                // Dark green floor, mossier in shade; a little red soil only in sunny gaps; rocks stay grey.
                let shade = 1.0 - sim.0.ground_light[i];
                let moist = s.moisture(i);
                let mut f = mix(pal::FOREST_FLOOR, pal::MOSS, shade * 0.5);
                f = mix(f, pal::LATERITE, ((1.0 - shade) - 0.6).max(0.0) * 0.5);
                f = mix(f, pal::WET_SOIL, (moist - 0.6).max(0.0) * 0.4);
                // The dry season browns the floor, most in the open and where the topsoil is dry.
                let dry = (dry_look * (0.75 + 0.25 * (1.0 - shade)) + dryness(moist) * 0.5).min(1.0);
                f = mix(f, pal::RF_DRY_FLOOR, dry * 0.95);
                base = if s.rock[i] { mix(f, pal::ROCK_DARK, 0.45) } else { f };
            }
            if mode == MapMode::Normal && !rf && snow < 0.3 {
                // Hoar frost after a freezing night, thicker in the open.
                let rime = frost_amount(sim.0.climate.temp_min) * (0.4 + 0.6 * sim.0.ground_light[i].clamp(0.0, 1.0));
                base = mix(base, pal::FROST, rime);
            }
            if mode == MapMode::Normal && snow > 0.0 {
                // Snow lies thinner under trees (the crowns catch some).
                let open = sim.0.ground_light[i].clamp(0.0, 1.0);
                base = mix(base, pal::SNOW_GROUND, (snow * (0.55 + 0.45 * open) * 1.3).min(0.95));
            }
            cells.push((x, z, i, base));
        }
    }
    // Colours blend from cell to cell: each corner takes the mean of the cells around it (with a
    // little stable variation in the normal view), so the floor reads as one painted surface,
    // not a grid of flat tiles.
    let (cx, cz) = (s.nx + 1, s.nz + 1);
    let mut acc = vec![(Vec3::ZERO, 0.0f32); cx * cz];
    for &(x, z, _, base) in &cells {
        let l = base.to_linear();
        let v = Vec3::new(l.red, l.green, l.blue);
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let a = &mut acc[(z + dz) * cx + x + dx];
            a.0 += v;
            a.1 += 1.0;
        }
    }
    let jit = if mode == MapMode::Normal { 0.05 } else { 0.0 };
    let corner = |x: usize, z: usize| -> [f32; 4] {
        let (v, n) = acc[z * cx + x];
        let v = v / n.max(1.0) * (1.0 - jit * 0.5 + hash01((z * cx + x) as u32, 1) * jit);
        [v.x, v.y, v.z, 1.0]
    };
    for &(x, z, _, _) in &cells {
        let x0 = x as f32 * CELL - half;
        let z0 = z as f32 * CELL - half;
        let p00 = Vec3::new(x0, corner_height(sim, x, z), z0);
        let p10 = Vec3::new(x0 + CELL, corner_height(sim, x + 1, z), z0);
        let p01 = Vec3::new(x0, corner_height(sim, x, z + 1), z0 + CELL);
        let p11 = Vec3::new(x0 + CELL, corner_height(sim, x + 1, z + 1), z0 + CELL);
        let (c00, c10, c01, c11) = (corner(x, z), corner(x + 1, z), corner(x, z + 1), corner(x + 1, z + 1));
        clipped_tri(&mut pos, &mut nor, &mut col, cut, [p00, p01, p11], [c00, c01, c11]);
        clipped_tri(&mut pos, &mut nor, &mut col, cut, [p00, p11, p10], [c00, c11, c10]);
    }
    let ground_verts = pos.len();
    for &(x, z, i, _) in &cells {
        let (wx, wz) = s.cell_centre(x, z);
        let h = CELL * 0.5;
        let straddles = [(-h, -h), (h, -h), (-h, h), (h, h)].iter().any(|(dx, dz)| cut.removes(Vec3::new(wx + dx, 0.0, wz + dz)));
        if mode == MapMode::Normal && !s.rock[i] && snow < 0.5 && !straddles {
            let x0 = x as f32 * CELL - half;
            let z0 = z as f32 * CELL - half;
            let p00 = Vec3::new(x0, corner_height(sim, x, z), z0);
            let p10 = Vec3::new(x0 + CELL, corner_height(sim, x + 1, z), z0);
            let p01 = Vec3::new(x0, corner_height(sim, x, z + 1), z0 + CELL);
            let p11 = Vec3::new(x0 + CELL, corner_height(sim, x + 1, z + 1), z0 + CELL);
            litter(&mut pos, &mut nor, &mut col, i, [p00, p10, p01, p11], litter_amount(sim, i, fall, mean_org));
        }
    }
    // Smooth shading over the rolling floor (the litter keeps its own flat leaves).
    let mesh = smooth(build_mesh(pos[..ground_verts].to_vec(), nor[..ground_verts].to_vec(), col[..ground_verts].to_vec()), 50.0);
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(ground_nor)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { return build_mesh(pos, nor, col) };
    nor[..ground_verts].copy_from_slice(ground_nor);
    let mesh = build_mesh(pos, nor, col);
    if mode != MapMode::Normal {
        // The map views stay plain colours (no texture coordinates, so no grain).
        return mesh;
    }
    // The moss grain repeats every 2.5 m, laid flat from above.
    super::textures::planar_uvs(mesh, FLOOR_UV)
}

/// Ground texture repeats per metre.
const FLOOR_UV: f32 = 0.4;

/// How hazy a hot day looks (0 below 27 °C, 1 at 35 °C and up).
pub fn heat_haze(temp: f32) -> f32 {
    ((temp - 27.0) / 8.0).clamp(0.0, 1.0)
}

/// How dry the topsoil looks (0 = fine, 1 = parched).
pub fn dryness(moist: f32) -> f32 {
    ((0.32 - moist) / 0.24).clamp(0.0, 1.0)
}

/// How white the ground is with frost after a night at this low (°C).
pub fn frost_amount(temp_min: f32) -> f32 {
    ((-temp_min - 0.5) * 0.15).clamp(0.0, 0.5)
}

/// How much of the year's leaf fall is still lying on the ground (0..1): builds up through autumn,
/// stays over winter, rots away through spring and summer. In the rainforest there is always
/// plenty; it piles up through the dry season and rots fast once the rains are back.
fn leaf_fall(sim: &Sim) -> f32 {
    let c = &sim.0.climate;
    let t = c.season_progress();
    match c.season() {
        Season::Autumn => 0.25 + 0.75 * t,
        Season::Winter => 1.0,
        Season::Spring => 1.0 - 0.6 * t,
        Season::Summer => 0.4 - 0.15 * t,
        Season::Dry => 0.6 + 0.4 * (t * 1.5).min(1.0),
        Season::Wet => (1.0 - 2.0 * t).max(0.6),
    }
}

/// Fallen leaves on one cell: more under canopy (shade), scaled by the time of year.
fn litter_amount(sim: &Sim, i: usize, fall: f32, mean_org: f32) -> f32 {
    let shade = 1.0 - sim.0.ground_light[i];
    let rich = (sim.0.soil.organic[i] / mean_org).clamp(0.0, 2.0) * 0.5; // 0.5 = average
    ((0.1 + shade * 0.5 + rich * 0.6) * fall).min(1.0)
}

/// Up to four small fallen leaves lying flat on a cell, placed and coloured the same way every day.
fn litter(pos: &mut Vec<[f32; 3]>, nor: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>, i: usize, corners: [Vec3; 4], amount: f32) {
    let [p00, p10, p01, p11] = corners;
    for k in 0..4u32 {
        if hash01(i as u32, 10 + k) > amount * 0.9 {
            continue;
        }
        let u = 0.1 + hash01(i as u32, 20 + k) * 0.8;
        let v = 0.1 + hash01(i as u32, 30 + k) * 0.8;
        let at = p00.lerp(p10, u).lerp(p01.lerp(p11, u), v) + Vec3::Y * 0.006;
        let a = hash01(i as u32, 40 + k) * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let sd = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = 0.05 + hash01(i as u32, 50 + k) * 0.04;
        let c = lin(shade(pal::LITTER[(hash01(i as u32, 60 + k) * 4.0) as usize % 4], 0.9 + hash01(i as u32, 70 + k) * 0.2));
        let tip = at + d * len * 0.5;
        let tail = at - d * len * 0.5;
        let l = at - sd * len * 0.25 + Vec3::Y * 0.002;
        let r = at + sd * len * 0.25 + Vec3::Y * 0.002;
        tri(pos, nor, col, tail, l, tip, c, c, c);
        tri(pos, nor, col, tail, tip, r, c, c, c);
    }
}

fn walls_mesh(sim: &Sim, cut: &GroundCut) -> Mesh {
    let s = &sim.0.soil;
    let half = GRID as f32 * CELL * 0.5;
    let strata = pal::STRATA;
    // Boundaries between layers wave a little (never the bottom), like a real soil profile.
    let wave = |x: f32, z: f32, l: usize| -> f32 {
        if l + 1 >= LAYERS {
            return 0.0;
        }
        ((x * 2.3 + l as f32 * 1.7).sin() * 0.5 + (z * 1.9 - l as f32).cos() * 0.5) * LAYER_DEPTH[l] * 0.18
    };
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    // Each edge: walk along it, drop bands for each layer.
    let edges: [(Box<dyn Fn(usize) -> (f32, f32, usize, usize)>, bool); 4] = [
        (Box::new(move |k| (k as f32 * CELL - half, -half, k, 0)), false),
        (Box::new(move |k| (k as f32 * CELL - half, half, k, GRID)), true),
        (Box::new(move |k| (-half, k as f32 * CELL - half, 0, k)), true),
        (Box::new(move |k| (half, k as f32 * CELL - half, GRID, k)), false),
    ];
    for (f, flip) in edges.iter() {
        for k in 0..GRID {
            let (ax, az, acx, acz) = f(k);
            let (bx, bz, bcx, bcz) = f(k + 1);
            if cut.removes(Vec3::new((ax + bx) * 0.5, 0.0, (az + bz) * 0.5)) {
                continue;
            }
            let ha = corner_height(sim, acx, acz);
            let hb = corner_height(sim, bcx, bcz);
            let mut top_a = ha;
            let mut top_b = hb;
            let mut flat_a = ha;
            let mut flat_b = hb;
            for l in 0..LAYERS {
                let d = LAYER_DEPTH[l];
                flat_a -= d;
                flat_b -= d;
                let bot_a = flat_a + wave(ax, az, l);
                let bot_b = flat_b + wave(bx, bz, l);
                let seg = (k as u32) * 8 + l as u32;
                // Damp layers read darker: the wall shows the real water held in this cell's layer.
                let wet = {
                    let i = s.idx(acx.min(GRID - 1), acz.min(GRID - 1));
                    if s.capacity[i][l] > 0.0 { (s.water[i][l] / s.capacity[i][l]).clamp(0.0, 1.0) } else { 0.0 }
                };
                let c = shade(strata[l], (0.95 + hash01(seg, 5) * 0.1) * (1.1 - 0.3 * wet));
                let ct = lin(shade(c, 1.04));
                let cb = lin(shade(c, 0.88));
                let a0 = Vec3::new(ax, top_a, az);
                let b0 = Vec3::new(bx, top_b, bz);
                let a1 = Vec3::new(ax, bot_a, az);
                let b1 = Vec3::new(bx, bot_b, bz);
                if *flip {
                    tri(&mut pos, &mut nor, &mut col, a0, b0, b1, ct, ct, cb);
                    tri(&mut pos, &mut nor, &mut col, a0, b1, a1, ct, cb, cb);
                } else {
                    tri(&mut pos, &mut nor, &mut col, a0, b1, b0, ct, cb, ct);
                    tri(&mut pos, &mut nor, &mut col, a0, a1, b1, ct, cb, cb);
                }
                top_a = bot_a;
                top_b = bot_b;
            }
        }
    }
    build_mesh(pos, nor, col)
}

/// A fallen log along x (length 1, radius 1 before scaling): bark sides, a mossy top, pale cut ends with rings.
fn log_mesh() -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let sides = 16;
    let ring = |x: f32, k: usize, r: f32| {
        let a = k as f32 / sides as f32 * std::f32::consts::TAU;
        Vec3::new(x, a.sin() * r, a.cos() * r)
    };
    for k in 0..sides {
        let a_mid = (k as f32 + 0.5) / sides as f32 * std::f32::consts::TAU;
        let up = a_mid.sin(); // 1 on top
        let mut c = shade(pal::BARK_OLD, 0.85 + hash01(k as u32, 11) * 0.2);
        if up > 0.3 {
            c = mix(c, pal::MOSS, (up - 0.3) * 1.2);
        }
        let cl = lin(c);
        let (a0, a1, b0, b1) = (ring(-0.5, k, 1.0), ring(-0.5, k + 1, 1.0), ring(0.5, k, 0.9), ring(0.5, k + 1, 0.9));
        tri(&mut pos, &mut nor, &mut col, a0, b0, b1, cl, cl, cl);
        tri(&mut pos, &mut nor, &mut col, a0, b1, a1, cl, cl, cl);
        // Cut ends: pale wood, darker rim.
        let wood = lin(pal::WOOD_END);
        let rim = lin(shade(pal::WOOD_END, 0.75));
        tri(&mut pos, &mut nor, &mut col, Vec3::new(-0.5, 0.0, 0.0), a1, a0, wood, rim, rim);
        tri(&mut pos, &mut nor, &mut col, Vec3::new(0.5, 0.0, 0.0), b0, b1, wood, rim, rim);
    }
    // A round log; the cut ends stay crisp.
    smooth(build_mesh(pos, nor, col), 50.0)
}

/// A flat, irregular puddle (radius about 1 before scaling).
fn puddle_mesh() -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let n = 11;
    let c = [1.0, 1.0, 1.0, 1.0];
    let edge = |k: usize| {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let r = 0.75 + hash01(k as u32 % n as u32, 13) * 0.35;
        Vec3::new(a.cos() * r * 1.2, 0.0, a.sin() * r * 0.85)
    };
    for k in 0..n {
        tri(&mut pos, &mut nor, &mut col, Vec3::ZERO, edge(k + 1), edge(k), c, c, c);
    }
    build_mesh(pos, nor, col)
}

/// A unit-height botanical wildflower: gently curved slender stem, cupped basal leaves, green
/// sepal calyx, and a six-petal cupped bloom with a domed golden stamen centre.
/// Petals are white in vertex colour (tinted by the material per patch); stem, leaves and calyx
/// are shaded darker so they read organically under any petal colour.
fn flower_mesh() -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let stem_bot = lin(shade(pal::FLOWER_STEM, 0.72));
    let stem_top = lin(pal::FLOWER_STEM);
    // Gently arched 3-segment stem (tapered 3-sided tube) instead of flat crossed planes.
    let pts = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.02, 0.30, 0.01), Vec3::new(0.05, 0.60, 0.02), Vec3::new(0.07, 0.86, 0.02)];
    let rads = [0.022f32, 0.018, 0.014, 0.011];
    let ring = |c: Vec3, r: f32, k: usize| {
        let a = k as f32 / 3.0 * std::f32::consts::TAU;
        c + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
    };
    for seg in 0..3 {
        let c0 = if seg == 0 { stem_bot } else { stem_top };
        for k in 0..3 {
            let (a0, a1) = (ring(pts[seg], rads[seg], k), ring(pts[seg], rads[seg], k + 1));
            let (b0, b1) = (ring(pts[seg + 1], rads[seg + 1], k), ring(pts[seg + 1], rads[seg + 1], k + 1));
            tri(&mut pos, &mut nor, &mut col, a0, b0, b1, c0, stem_top, stem_top);
            tri(&mut pos, &mut nor, &mut col, a0, b1, a1, c0, stem_top, c0);
        }
    }
    // Three arching basal leaves around the foot.
    let leaf_tip = lin(shade(pal::FLOWER_STEM, 1.08));
    for k in 0..3 {
        let ang = k as f32 * 2.1 + 0.4;
        let d = Vec3::new(ang.cos(), 0.0, ang.sin());
        let s = Vec3::new(-d.z, 0.0, d.x);
        let base = Vec3::Y * (0.04 + 0.05 * k as f32);
        let mid = base + d * 0.16 + Vec3::Y * 0.12;
        let tip = base + d * 0.30 + Vec3::Y * 0.08;
        tri(&mut pos, &mut nor, &mut col, base, mid + s * 0.07, tip, stem_bot, stem_top, leaf_tip);
        tri(&mut pos, &mut nor, &mut col, base, tip, mid - s * 0.07, stem_bot, leaf_tip, stem_top);
    }
    let top = pts[3];
    // Five small green calyx sepals cradling the underside of the bloom.
    for k in 0..5 {
        let a = k as f32 / 5.0 * std::f32::consts::TAU + 0.3;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let s = Vec3::new(-d.z, 0.0, d.x);
        let b = top - Vec3::Y * 0.025;
        tri(&mut pos, &mut nor, &mut col, b, b + d * 0.10 + s * 0.03 + Vec3::Y * 0.015, b + d * 0.10 - s * 0.03 + Vec3::Y * 0.015, stem_bot, stem_top, stem_top);
    }
    // Six cupped, softly shaded botanical petals (2-stage curve: cup upward, then flare out).
    let p_tip = [1.0, 1.0, 1.0, 1.0];
    let p_mid = lin(shade(Color::WHITE, 0.94));
    let p_in = lin(shade(Color::WHITE, 0.76));
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let s = Vec3::new(-d.z, 0.0, d.x);
        let base = top + d * 0.035;
        let ml = top + d * 0.15 + s * 0.085 + Vec3::Y * 0.065;
        let mr = top + d * 0.15 - s * 0.085 + Vec3::Y * 0.065;
        let mc = top + d * 0.16 + Vec3::Y * 0.045;
        let tip = top + d * 0.27 + Vec3::Y * 0.085;
        tri(&mut pos, &mut nor, &mut col, base, ml, mc, p_in, p_mid, p_mid);
        tri(&mut pos, &mut nor, &mut col, base, mc, mr, p_in, p_mid, p_mid);
        tri(&mut pos, &mut nor, &mut col, mc, ml, tip, p_mid, p_mid, p_tip);
        tri(&mut pos, &mut nor, &mut col, mc, tip, mr, p_mid, p_tip, p_mid);
    }
    // Domed golden stamen centre.
    let c_top = lin(shade(pal::FLOWER_CENTRE, 1.08));
    let c_rim = lin(shade(pal::FLOWER_CENTRE, 0.82));
    for k in 0..6 {
        let a0 = k as f32 / 6.0 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / 6.0 * std::f32::consts::TAU;
        let peak = top + Vec3::Y * 0.07;
        tri(&mut pos, &mut nor, &mut col, peak, top + Vec3::new(a1.cos() * 0.065, 0.025, a1.sin() * 0.065), top + Vec3::new(a0.cos() * 0.065, 0.025, a0.sin() * 0.065), c_top, c_rim, c_rim);
    }
    build_mesh(pos, nor, col)
}

/// A unit-height mushroom: pale stem, domed brown cap with a lighter rim.
fn mushroom_mesh() -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let sides = 7;
    let stem = lin(pal::MUSHROOM_STEM);
    let cap_top = lin(pal::MUSHROOM_CAP);
    let cap_rim = lin(mix(pal::MUSHROOM_CAP, pal::MUSHROOM_STEM, 0.45));
    let gills = lin(shade(pal::MUSHROOM_STEM, 0.75));
    let ring = |r: f32, y: f32, k: usize| {
        let a = k as f32 / sides as f32 * std::f32::consts::TAU;
        Vec3::new(a.cos() * r, y, a.sin() * r)
    };
    for k in 0..sides {
        // Stem
        let (a0, a1, b0, b1) = (ring(0.12, 0.0, k), ring(0.12, 0.0, k + 1), ring(0.09, 0.62, k), ring(0.09, 0.62, k + 1));
        tri(&mut pos, &mut nor, &mut col, a0, b1, b0, stem, stem, stem);
        tri(&mut pos, &mut nor, &mut col, a0, a1, b1, stem, stem, stem);
        // Cap: rim, then dome to the top
        let (r0, r1) = (ring(0.5, 0.55, k), ring(0.5, 0.55, k + 1));
        let (m0, m1) = (ring(0.36, 0.82, k), ring(0.36, 0.82, k + 1));
        let top = Vec3::new(0.0, 0.95, 0.0);
        tri(&mut pos, &mut nor, &mut col, r0, m1, m0, cap_rim, cap_top, cap_top);
        tri(&mut pos, &mut nor, &mut col, r0, r1, m1, cap_rim, cap_rim, cap_top);
        tri(&mut pos, &mut nor, &mut col, m0, m1, top, cap_top, cap_top, cap_top);
        // Underside (gills)
        let under = Vec3::new(0.0, 0.6, 0.0);
        tri(&mut pos, &mut nor, &mut col, r0, under, r1, gills, gills, gills);
    }
    build_mesh(pos, nor, col)
}

/// A ground-cover tuft as crossed cut-out cards (no triangles to see): the sword brake fern
/// (Pteris) or a grassy clump of pleated straps, cut from Franz's cards (the leaf atlas's bottom
/// row). Three upright cards turned 60 degrees apart, leaning a little outward, so the clump has
/// body from any side. Normals point up, so every card is lit like the ground it stands on.
fn tuft_mesh(fern: bool) -> Mesh {
    let (mut pos, mut nor, mut col, mut uv) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // Each atlas cell is square; the plant stands on its bottom edge.
    let size = if fern { 2.0 } else { 1.6 };
    let (u0, u1) = if fern { (0.0, 0.5) } else { (0.5, 1.0) };
    let (v_top, v_bot) = (0.75, 1.0);
    let cards = 3;
    for k in 0..cards {
        let a = k as f32 / cards as f32 * std::f32::consts::PI + if fern { 0.3 } else { 0.0 };
        let across = Vec3::new(a.cos(), 0.0, a.sin()) * (size * 0.5);
        let lean = Vec3::new(-a.sin(), 0.0, a.cos()) * (size * 0.12 * if k % 2 == 0 { 1.0 } else { -1.0 });
        let up = Vec3::Y * size + lean;
        let (bl, br, tr, tl) = (-across, across, across + up, -across + up);
        let low = [0.62, 0.62, 0.62, 1.0];
        let high = [1.0, 1.0, 1.0, 1.0];
        for (p, c, t) in [(bl, low, [u0, v_bot]), (br, low, [u1, v_bot]), (tr, high, [u1, v_top]), (bl, low, [u0, v_bot]), (tr, high, [u1, v_top]), (tl, high, [u0, v_top])] {
            pos.push(p.to_array());
            nor.push([0.0, 1.0, 0.0]);
            col.push(c);
            uv.push(t);
        }
    }
    build_mesh(pos, nor, col).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

pub(super) fn biome_rock_tint(b: crate::sim::biome::Biome) -> Color {
    match b {
        crate::sim::biome::Biome::Desert => pal::DESERT_ROCK_TINT,
        crate::sim::biome::Biome::Alpine => pal::ALPINE_ROCK_TINT,
        _ => Color::WHITE,
    }
}

pub(super) fn biome_flower_palette(b: crate::sim::biome::Biome, rf: bool) -> [Color; 4] {
    if rf || b == crate::sim::biome::Biome::Rainforest {
        return pal::RF_FLOWERS;
    }
    match b {
        crate::sim::biome::Biome::Desert => pal::DESERT_FLOWERS,
        crate::sim::biome::Biome::Wetland => pal::WETLAND_FLOWERS,
        crate::sim::biome::Biome::Alpine => pal::ALPINE_FLOWERS,
        _ => pal::FLOWERS,
    }
}

#[allow(clippy::too_many_arguments)]
fn tint_ground_cover(
    sim: Res<Sim>,
    ticked: Res<DayTicked>,
    cover: Option<ResMut<GroundCover>>,
    decor: Option<Res<DecorAssets>>,
    ground: Option<Res<GroundState>>,
    gaea: Res<super::gaea::GaeaView>,
    paper: Res<super::paper::PaperLook>,
    mut look: Local<(bool, bool, crate::sim::biome::Biome)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut first: Local<bool>,
) {
    let Some(mut cover) = cover else { return };
    let biome = sim.0.biome();
    let rf = gaea.rainforest;
    // The paper look keeps the cut-out grass and ferns in the rainforest too (the 3D leaf tufts
    // read as dark blots among the paper plants).
    let paper_rf = rf && paper.0;
    let look_changed = (rf, paper_rf, biome) != *look;
    if look_changed || !*first {
        // Grass blades become small broad-leaved ground cover in classic rainforest; ferns stay ferns.
        *look = (rf, paper_rf, biome);
        if let Some(d) = &decor {
            if let Some(mut m) = meshes.get_mut(&d.blade) {
                *m = if rf && !paper_rf { super::rainforest::ground_leaf_tuft() } else { tuft_mesh(false) };
            }
            if let Some(mut rm) = mats.get_mut(&d.rock_mat) {
                rm.base_color = biome_rock_tint(biome);
            }
            let fcols = biome_flower_palette(biome, rf);
            for (h, col) in d.flower_mats.iter().zip(fcols) {
                if let Some(mut fm) = mats.get_mut(h) {
                    fm.base_color = col;
                }
            }
            if let Some(mut pm) = mats.get_mut(&d.puddle_mat) {
                if biome == crate::sim::biome::Biome::Wetland {
                    pm.base_color = pal::WETLAND_PUDDLE;
                    pm.perceptual_roughness = 0.08;
                    pm.reflectance = 0.72;
                } else if paper_rf {
                    // Muted tea-water pool (like the flooded base of the botanical habitat cards).
                    pm.base_color = pal::PAPER_PUDDLE;
                    pm.perceptual_roughness = 0.35;
                    pm.reflectance = 0.25;
                } else {
                    pm.base_color = pal::PUDDLE;
                    pm.perceptual_roughness = 0.06;
                    pm.reflectance = 0.7;
                }
            }
        }
        if let Some(g) = &ground {
            if let Some(mut gm) = mats.get_mut(&g.mat) {
                gm.base_color_texture = if paper_rf { g.paper_floor_tex.clone() } else { g.floor_tex.clone() };
            }
        }
        for h in &cover.mats {
            if let Some(mut m) = mats.get_mut(h) {
                // Tufts are unlit (tinted by daylight in update_sun) so SSAO and the shaded backs
                // of the crossed cards do not blacken them into harsh dark blots.
                m.unlit = true;
            }
        }
    }
    if !ticked.0 && *first && !look_changed {
        return;
    }
    *first = true;
    let (tones, grass, k_mix, dry_col) = if paper_rf {
        (pal::PAPER_RF_TUFTS, pal::FOREST_FLOOR, 0.15, pal::PAPER_RF_DRY_TUFTS)
    } else if rf {
        (pal::RF_TUFTS, pal::FOREST_FLOOR, 0.2, pal::RF_DRY_TUFTS)
    } else {
        match biome {
            crate::sim::biome::Biome::Desert => (pal::DESERT_TUFTS, pal::DESERT_FLOOR, 0.35, pal::DESERT_FLOOR),
            crate::sim::biome::Biome::Wetland => (pal::WETLAND_TUFTS, pal::WETLAND_FLOOR, 0.35, pal::RF_DRY_TUFTS),
            crate::sim::biome::Biome::Alpine => (pal::ALPINE_TUFTS, pal::ALPINE_FLOOR, 0.40, pal::RF_DRY_TUFTS),
            _ => (pal::TUFTS, season_grass(&sim), 0.55, pal::RF_DRY_TUFTS),
        }
    };
    let dry = if rf { rf_dry_look(&sim) * 0.9 } else { 0.0 };
    for k in 0..cover.mats.len() {
        let base = mix(mix(tones[k], grass, k_mix), dry_col, dry);
        cover.tints[k] = base;
    }
}

#[allow(clippy::too_many_arguments)]
fn update_ground(sim: Res<Sim>, gaea: Res<super::gaea::GaeaView>, mut look: Local<bool>, mut seen_day: Local<Option<u32>>, snow: Res<super::ambience::SnowCover>, mode: Res<MapMode>, cut: Res<GroundCut>, ticked: Res<DayTicked>, mut state: ResMut<GroundState>, mut meshes: ResMut<Assets<Mesh>>) {
    let cut_changed = state.cut != *cut;
    let rf = gaea.rainforest;
    let look_changed = rf != *look;
    *look = rf;
    // Also once per simulated day however the day moved on (snow and litter change daily).
    let new_day = *seen_day != Some(sim.0.climate.day);
    *seen_day = Some(sim.0.climate.day);
    if !ticked.0 && !new_day && state.mode == *mode && !cut_changed && !look_changed {
        return;
    }
    state.mode = *mode;
    state.cut = *cut;
    if let Some(mut m) = meshes.get_mut(&state.handle) {
        *m = ground_mesh(&sim, *mode, &cut, if rf { 0.0 } else { snow.0 }, rf);
    }
    // Walls follow the soil water, so they are rebuilt with the ground (once per simulated day).
    if cut_changed || new_day || ticked.0 {
        if let Some(mut m) = meshes.get_mut(&state.walls) {
            *m = walls_mesh(&sim, &cut);
        }
    }
}

/// Sun position, colour and strength follow the hour and season; the sky colour follows the sun.
#[allow(clippy::too_many_arguments)]
fn update_sun(
    clock: Res<Clock>,
    gaea: Res<super::gaea::GaeaView>,
    paper: Res<super::paper::PaperLook>,
    sim: Res<Sim>,
    cover: Option<Res<GroundCover>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut sun: Query<(&mut Transform, &mut DirectionalLight), With<Sun>>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    let Ok((mut tf, mut light)) = sun.single_mut() else { return };
    let c = &sim.0.climate;
    let hour = if gaea.noon { 12.0 } else { clock.hour() };
    let paper_rf = paper.0 && gaea.rainforest;
    let (day_sky, dusk_sky, night_sky, overcast_sky, haze_sky) = if paper_rf {
        (pal::PAPER_DAY, pal::PAPER_DUSK, pal::PAPER_NIGHT, pal::PAPER_OVERCAST, pal::PAPER_HAZE)
    } else {
        (pal::SKY_DAY, pal::SKY_DUSK, pal::SKY_NIGHT, pal::SKY_OVERCAST, pal::SKY_HAZE)
    };
    match c.sun_dir(hour) {
        Some(d) => {
            let d = Vec3::from_array(d);
            let el = d.y.asin();
            let low = (1.0 - (el / 0.35)).clamp(0.0, 1.0); // 1 near the horizon
            *tf = Transform::IDENTITY.looking_to(-d, Vec3::Y);
            light.illuminance = (3000.0 + 10000.0 * d.y.max(0.0)) * (1.0 - 0.45 * c.cloud);
            light.color = mix(Color::srgb(1.0, 0.97, 0.9), Color::srgb(1.0, 0.68, 0.42), low);
            light.shadow_maps_enabled = true;
            let sky = mix(day_sky, dusk_sky, low * 0.8);
            clear.0 = mix(sky, overcast_sky, c.cloud * 0.5);
            // Hot days: a pale, hazy sky and harsher, yellower sun.
            let heat = heat_haze(c.temp);
            if heat > 0.0 {
                clear.0 = mix(clear.0, haze_sky, heat * 0.7);
                light.color = mix(light.color, Color::srgb(1.0, 0.92, 0.72), heat * 0.6);
            }
            // A little less flat fill than before: with the occlusion it gives the scene depth.
            ambient.brightness = 380.0 + 560.0 * d.y.max(0.0);
            let day_amb = if paper_rf { Color::srgb(0.96, 0.94, 0.88) } else { Color::srgb(0.85, 0.9, 1.0) };
            ambient.color = mix(day_amb, Color::srgb(1.0, 0.85, 0.75), low);
        }
        None => {
            // Moonlight: dim and blue from a fixed high angle.
            *tf = Transform::IDENTITY.looking_to(Vec3::new(0.3, -1.0, 0.4), Vec3::Y);
            light.illuminance = 350.0;
            light.color = Color::srgb(0.6, 0.7, 1.0);
            light.shadow_maps_enabled = false;
            let sunrise = c.sunrise();
            let sunset = c.sunset();
            let to_edge = (hour - sunset).abs().min((hour - sunrise).abs()).min(24.0 - (hour - sunrise).abs());
            let glow = (1.0 - to_edge / 1.2).clamp(0.0, 1.0);
            clear.0 = mix(night_sky, dusk_sky, glow * 0.6);
            ambient.brightness = 160.0 + 120.0 * glow;
            ambient.color = Color::srgb(0.55, 0.62, 1.0);
        }
    }
    // Tint the unlit ground-cover tufts with the daylight (the same as the paper trees).
    {
        if let Some(cover) = cover {
            let strength = 0.38 + 0.62 * (light.illuminance / 9000.0).clamp(0.0, 1.0);
            let lc = light.color.to_linear();
            for (k, h) in cover.mats.iter().enumerate() {
                if let Some(mut m) = mats.get_mut(h) {
                    let t = cover.tints[k].to_linear();
                    m.base_color = Color::linear_rgb(t.red * lc.red * strength, t.green * lc.green * strength, t.blue * lc.blue * strength);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sizes the spacing uses still cover the meshes as drawn.
    #[test]
    fn small_decor_sizes_cover_their_meshes() {
        let r = |m: Mesh| -> f32 {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no positions") };
            ps.iter().map(|p| p[0].hypot(p[2])).fold(0.0, f32::max)
        };
        assert!(r(tuft_mesh(false)) <= TUFT_BLADE_R + 1e-3);
        assert!(r(tuft_mesh(true)) <= TUFT_FERN_R + 1e-3);
        assert!(r(flower_mesh()) <= FLOWER_R + 1e-3);
        assert!(r(mushroom_mesh()) <= MUSHROOM_R + 1e-3);
        let rock = r(rock_mesh());
        assert!(rock <= crate::sim::space::ROCK_R + 1e-3, "rock {rock}");
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = log_mesh().attribute(Mesh::ATTRIBUTE_POSITION).cloned() else { panic!() };
        assert!(ps.iter().all(|p| p[0].abs() <= 0.5 + 1e-4 && p[1].hypot(p[2]) <= 1.0 + 1e-3), "a log is 1 long and 1 thick at scale 1");
    }

    #[test]
    fn the_cut_clips_ground_triangles_along_the_plane() {
        let cut = GroundCut(Some((Vec3::ZERO, Vec3::X)));
        let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
        let p = [Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 1.0)];
        clipped_tri(&mut pos, &mut nor, &mut col, &cut, p, [[1.0; 4]; 3]);
        assert!(!pos.is_empty());
        assert!(pos.iter().all(|v| v[0] <= 1e-5), "nothing left on the cut-away side");
        assert!(pos.iter().any(|v| v[0].abs() < 1e-5), "the edge runs along the plane");
        let (mut pos2, mut nor2, mut col2) = (Vec::new(), Vec::new(), Vec::new());
        clipped_tri(&mut pos2, &mut nor2, &mut col2, &GroundCut(None), p, [[1.0; 4]; 3]);
        assert_eq!(pos2.len(), 3, "no cut: the whole triangle");
    }

    #[test]
    fn floor_height_meets_the_cell_corners() {
        let sim = Sim(crate::sim::world::World::new_in(5, crate::sim::biome::Biome::Rainforest));
        let half = GRID as f32 * CELL * 0.5;
        for (x, z) in [(3usize, 4usize), (10, 7)] {
            let (wx, wz) = (x as f32 * CELL - half, z as f32 * CELL - half);
            assert!((floor_height(&sim, wx + 1e-4, wz + 1e-4) - corner_height(&sim, x, z)).abs() < 1e-3);
        }
    }
}
