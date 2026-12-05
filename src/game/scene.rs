//! The diorama: ground slab with visible soil strata, rocks, sun, sky and seasons.

use super::below::{Decor, GroundCut};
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
        app.insert_resource(ClearColor(Color::srgb(0.62, 0.76, 0.84)))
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
struct GroundCover {
    mats: Vec<Handle<StandardMaterial>>,
}

#[derive(Resource)]
struct GroundState {
    mode: MapMode,
    cut: GroundCut,
    handle: Handle<Mesh>,
    walls: Handle<Mesh>,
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

pub fn lin(c: Color) -> [f32; 4] {
    c.to_linear().to_f32_array()
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let a = a.to_srgba();
    let b = b.to_srgba();
    let t = t.clamp(0.0, 1.0);
    Color::srgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

fn spawn_scene(
    mut commands: Commands,
    sim: Res<Sim>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mode: Res<MapMode>,
) {
    let w = &sim.0;
    // Sun with one modest shadow cascade (iGPU friendly).
    commands.spawn((
        DirectionalLight { illuminance: 9000.0, shadow_maps_enabled: true, color: Color::srgb(1.0, 0.96, 0.88), ..default() },
        Transform::from_xyz(0.0, 10.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: 0.0, maximum_distance: 130.0, first_cascade_far_bound: 130.0, ..default() }.build(),
        Sun,
    ));

    let vertex_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, ..default() });

    // Top surface.
    let none = GroundCut(None);
    let top = meshes.add(ground_mesh(&sim, *mode, &none));
    commands.spawn((Mesh3d(top.clone()), MeshMaterial3d(vertex_mat.clone()), GroundTop));

    // Side walls showing the strata, like a cut-away terrarium.
    let walls = meshes.add(walls_mesh(&sim, &none));
    commands.spawn((Mesh3d(walls.clone()), MeshMaterial3d(vertex_mat.clone())));
    commands.insert_resource(GroundState { mode: *mode, cut: none, handle: top, walls });

    // Ground cover and rocks, placed from the soil (rebuilt when another world is loaded).
    let blade = meshes.add(tuft_mesh(false));
    let fern = meshes.add(tuft_mesh(true));
    let cover_mats: Vec<Handle<StandardMaterial>> = (0..4)
        .map(|_| materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, double_sided: true, cull_mode: None, ..default() }))
        .collect();
    let rock_mesh = meshes.add(Sphere::new(1.0).mesh().ico(0).expect("icosphere"));
    let rock_mat = materials.add(StandardMaterial { base_color: Color::srgb(0.55, 0.54, 0.5), perceptual_roughness: 1.0, ..default() });
    let assets = DecorAssets { blade, fern, rock_mesh, rock_mat };
    spawn_decor(&mut commands, w, &assets, &cover_mats);
    commands.insert_resource(assets);
    commands.insert_resource(GroundCover { mats: cover_mats });
}

#[derive(Resource)]
struct DecorAssets {
    blade: Handle<Mesh>,
    fern: Handle<Mesh>,
    rock_mesh: Handle<Mesh>,
    rock_mat: Handle<StandardMaterial>,
}

/// Grass, fern tufts and rocks for a world. Tufts avoid the player's clearing.
fn spawn_decor(commands: &mut Commands, w: &crate::sim::World, a: &DecorAssets, cover_mats: &[Handle<StandardMaterial>]) {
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
            let n = (1.0 + moist * 3.0) as usize + crng.random_range(0..3);
            for _ in 0..n {
                let (cx, cz) = w.soil.cell_centre(x, z);
                let px = cx + crng.random_range(-0.25..0.25);
                let pz = cz + crng.random_range(-0.25..0.25);
                if (px - po.x).powi(2) + (pz - po.z).powi(2) < 0.35 * 0.35 {
                    continue;
                }
                let is_fern = crng.random::<f32>() < 0.25;
                let s = if is_fern { crng.random_range(0.12..0.3) } else { crng.random_range(0.06..0.16) };
                commands.spawn((
                    Decor(Vec3::new(px, 0.0, pz)),
                    Mesh3d(if is_fern { fern.clone() } else { blade.clone() }),
                    MeshMaterial3d(cover_mats[crng.random_range(0..4)].clone()),
                    Transform::from_xyz(px, w.soil.height[i], pz)
                        .with_scale(Vec3::splat(s))
                        .with_rotation(Quat::from_rotation_y(crng.random_range(0.0..6.28))),
                    bevy::light::NotShadowCaster,
                ));
            }
        }
    }
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(w.seed ^ 0xA11CE);
    for z in 0..GRID {
        for x in 0..GRID {
            let i = w.soil.idx(x, z);
            if !w.soil.rock[i] || rng.random::<f32>() < 0.55 {
                continue;
            }
            let (cx, cz) = w.soil.cell_centre(x, z);
            let s = rng.random_range(0.08..0.24);
            let jitter = Vec3::new(rng.random_range(-0.15..0.15), 0.0, rng.random_range(-0.15..0.15));
            commands.spawn((
                Decor(Vec3::new(cx, 0.0, cz) + jitter),
                Mesh3d(rock_mesh.clone()),
                MeshMaterial3d(rock_mat.clone()),
                Transform::from_translation(Vec3::new(cx, w.soil.height[i] + s * 0.25, cz) + jitter)
                    .with_scale(Vec3::new(s * rng.random_range(0.9..1.5), s * 0.6, s))
                    .with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28))),
            ));
        }
    }
}

/// Another world was loaded: new ground, walls, tufts and rocks, and the season's grass colour.
#[allow(clippy::too_many_arguments)]
fn regen_scene(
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
) {
    if *seen == world_gen.0 {
        return;
    }
    *seen = world_gen.0;
    let (Some(assets), Some(cover)) = (assets, cover) else { return };
    for e in &old {
        commands.entity(e).despawn();
    }
    spawn_decor(&mut commands, &sim.0, &assets, &cover.mats);
    if let Some(mut m) = meshes.get_mut(&state.walls) {
        *m = walls_mesh(&sim, &state.cut);
    }
    state.cut = GroundCut(Some((Vec3::NAN, Vec3::NAN))); // differs from any real cut: forces the ground to rebuild
    ticked.0 = true; // everything drawn per day (rivals, colours) refreshes once
}

/// Corner height: average of the cells touching a grid corner.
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

fn season_grass(sim: &Sim) -> Color {
    let c = &sim.0.climate;
    let spring = Color::srgb(0.42, 0.62, 0.30);
    let summer = Color::srgb(0.50, 0.60, 0.26);
    let autumn = Color::srgb(0.62, 0.52, 0.27);
    let winter = Color::srgb(0.66, 0.66, 0.60);
    let t = c.season_progress();
    match c.season() {
        Season::Spring => mix(winter, spring, (t * 3.0).min(1.0)),
        Season::Summer => mix(spring, summer, t),
        Season::Autumn => mix(summer, autumn, t),
        Season::Winter => mix(autumn, winter, (t * 3.0).min(1.0)),
    }
}

fn cell_colour(sim: &Sim, mode: MapMode, i: usize, grass: Color) -> Color {
    let w = &sim.0;
    let s = &w.soil;
    match mode {
        MapMode::Normal => {
            let moist = s.moisture(i);
            let shade = 1.0 - w.ground_light[i];
            let mut c = mix(grass, Color::srgb(0.40, 0.30, 0.20), shade * 0.65);
            c = mix(c, Color::srgb(0.22, 0.24, 0.16), (moist - 0.5).max(0.0) * 0.4);
            if s.rock[i] {
                c = mix(c, Color::srgb(0.58, 0.56, 0.52), 0.6);
            }
            c
        }
        MapMode::Light => {
            let l = w.ground_light[i];
            ramp(&[(0.0, Color::srgb(0.10, 0.06, 0.25)), (0.4, Color::srgb(0.55, 0.20, 0.45)), (0.75, Color::srgb(0.95, 0.55, 0.20)), (1.0, Color::srgb(1.0, 0.95, 0.55))], l)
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

fn ground_mesh(sim: &Sim, mode: MapMode, cut: &GroundCut) -> Mesh {
    let s = &sim.0.soil;
    let half = GRID as f32 * CELL * 0.5;
    let grass = season_grass(sim);
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    for z in 0..s.nz {
        for x in 0..s.nx {
            let i = s.idx(x, z);
            let (wx, wz) = s.cell_centre(x, z);
            if cut.removes(Vec3::new(wx, 0.0, wz)) {
                continue;
            }
            let c = lin(cell_colour(sim, mode, i, grass));
            let x0 = x as f32 * CELL - half;
            let z0 = z as f32 * CELL - half;
            let p00 = Vec3::new(x0, corner_height(sim, x, z), z0);
            let p10 = Vec3::new(x0 + CELL, corner_height(sim, x + 1, z), z0);
            let p01 = Vec3::new(x0, corner_height(sim, x, z + 1), z0 + CELL);
            let p11 = Vec3::new(x0 + CELL, corner_height(sim, x + 1, z + 1), z0 + CELL);
            tri(&mut pos, &mut nor, &mut col, p00, p01, p11, c, c, c);
            tri(&mut pos, &mut nor, &mut col, p00, p11, p10, c, c, c);
        }
    }
    build_mesh(pos, nor, col)
}

fn walls_mesh(sim: &Sim, cut: &GroundCut) -> Mesh {
    let s = &sim.0.soil;
    let half = GRID as f32 * CELL * 0.5;
    let strata = [Color::srgb(0.36, 0.26, 0.17), Color::srgb(0.48, 0.36, 0.24), Color::srgb(0.58, 0.44, 0.33), Color::srgb(0.44, 0.42, 0.40)];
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
            for l in 0..LAYERS {
                let d = LAYER_DEPTH[l];
                let c = lin(strata[l]);
                let a0 = Vec3::new(ax, top_a, az);
                let b0 = Vec3::new(bx, top_b, bz);
                let a1 = Vec3::new(ax, top_a - d, az);
                let b1 = Vec3::new(bx, top_b - d, bz);
                if *flip {
                    tri(&mut pos, &mut nor, &mut col, a0, b0, b1, c, c, c);
                    tri(&mut pos, &mut nor, &mut col, a0, b1, a1, c, c, c);
                } else {
                    tri(&mut pos, &mut nor, &mut col, a0, b1, b0, c, c, c);
                    tri(&mut pos, &mut nor, &mut col, a0, a1, b1, c, c, c);
                }
                top_a -= d;
                top_b -= d;
            }
        }
    }
    let _ = s;
    build_mesh(pos, nor, col)
}

/// A unit-height tuft: thin grass blades, or broader arching fern fronds.
fn tuft_mesh(fern: bool) -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let base = [0.55, 0.55, 0.55, 1.0];
    let tip = [1.0, 1.0, 1.0, 1.0];
    let blades = if fern { 5 } else { 7 };
    for k in 0..blades {
        let a = k as f32 / blades as f32 * std::f32::consts::TAU + (k as f32 * 1.7).sin() * 0.3;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        if fern {
            // Arching frond: two segments bending outward.
            let w = 0.18;
            let p0 = Vec3::ZERO;
            let p1 = dir * 0.45 + Vec3::Y * 0.75;
            let p2 = dir * 1.0 + Vec3::Y * 0.55;
            tri(&mut pos, &mut nor, &mut col, p0 - side * w * 0.3, p1 - side * w, p1 + side * w, base, tip, tip);
            tri(&mut pos, &mut nor, &mut col, p0 - side * w * 0.3, p1 + side * w, p0 + side * w * 0.3, base, tip, base);
            tri(&mut pos, &mut nor, &mut col, p1 - side * w, p2, p1 + side * w, tip, tip, tip);
        } else {
            let lean = 0.25 + (k as f32 * 2.3).sin().abs() * 0.3;
            let w = 0.05;
            let top = dir * lean + Vec3::Y * (0.7 + (k as f32 * 3.1).cos().abs() * 0.3);
            tri(&mut pos, &mut nor, &mut col, -side * w, top, side * w, base, tip, base);
        }
    }
    build_mesh(pos, nor, col)
}

fn tint_ground_cover(sim: Res<Sim>, ticked: Res<DayTicked>, cover: Option<Res<GroundCover>>, mut mats: ResMut<Assets<StandardMaterial>>, mut first: Local<bool>) {
    let Some(cover) = cover else { return };
    if !ticked.0 && *first {
        return;
    }
    *first = true;
    let grass = season_grass(&sim);
    let tones = [Color::srgb(0.30, 0.55, 0.22), Color::srgb(0.40, 0.62, 0.25), Color::srgb(0.25, 0.48, 0.28), Color::srgb(0.48, 0.60, 0.22)];
    for (k, h) in cover.mats.iter().enumerate() {
        if let Some(mut m) = mats.get_mut(h) {
            m.base_color = mix(tones[k], grass, 0.55);
        }
    }
}

fn update_ground(sim: Res<Sim>, mode: Res<MapMode>, cut: Res<GroundCut>, ticked: Res<DayTicked>, mut state: ResMut<GroundState>, mut meshes: ResMut<Assets<Mesh>>) {
    let cut_changed = state.cut != *cut;
    if !ticked.0 && state.mode == *mode && !cut_changed {
        return;
    }
    state.mode = *mode;
    state.cut = *cut;
    if let Some(mut m) = meshes.get_mut(&state.handle) {
        *m = ground_mesh(&sim, *mode, &cut);
    }
    if cut_changed {
        if let Some(mut m) = meshes.get_mut(&state.walls) {
            *m = walls_mesh(&sim, &cut);
        }
    }
}

/// Sun position, colour and strength follow the hour and season; the sky colour follows the sun.
fn update_sun(
    clock: Res<Clock>,
    gaea: Res<super::gaea::GaeaView>,
    sim: Res<Sim>,
    mut sun: Query<(&mut Transform, &mut DirectionalLight), With<Sun>>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    let Ok((mut tf, mut light)) = sun.single_mut() else { return };
    let c = &sim.0.climate;
    let hour = if gaea.noon { 12.0 } else { clock.hour() };
    let day_sky = Color::srgb(0.62, 0.78, 0.88);
    let dusk_sky = Color::srgb(0.95, 0.66, 0.45);
    let night_sky = Color::srgb(0.06, 0.08, 0.17);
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
            clear.0 = mix(sky, Color::srgb(0.7, 0.72, 0.74), c.cloud * 0.5);
            ambient.brightness = 450.0 + 650.0 * d.y.max(0.0);
            ambient.color = mix(Color::srgb(0.85, 0.9, 1.0), Color::srgb(1.0, 0.85, 0.75), low);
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
}
