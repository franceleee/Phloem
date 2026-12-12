//! Small living touches, drawn only: grass and ferns sway in the breeze, pollen drifts on
//! spring and summer days, dew glints on damp mornings. Nothing here changes the simulation.
//! They move in real time, so the world still breathes while the game is paused.

use super::palette as pal;
use super::scene::{Dew, Flower, Mushroom, Puddle, Tuft};
use super::{Clock, Sim};
use crate::sim::climate::Season;
use crate::sim::world::{CELL, GRID};
use bevy::prelude::*;
use rand::{Rng, SeedableRng};

pub struct AmbiencePlugin;

impl Plugin for AmbiencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SnowCover>()
            .add_systems(Startup, (spawn_pollen, spawn_precip, spawn_critters, spawn_snails, spawn_birds, spawn_mist, spawn_blown, spawn_fluff))
            .add_systems(Update, (sway_tufts, drift_pollen, glint_dew, fall_precip, settle_snow, grow_mushrooms, bloom_flowers, fly_butterflies, blink_fireflies, crawl_snails, fill_puddles, glide_birds, drift_mist, blow_leaves, drift_fluff));
    }
}

/// Pollen motes in the air.
const POLLEN_COUNT: usize = 80;

#[derive(Component)]
struct Pollen {
    home: Vec3,
    speed: f32,
    phase: f32,
}

/// Gentle breeze: a slow wave across the ground, stronger on cloudy (windier) days.
fn sway_tufts(time: Res<Time<Real>>, sim: Res<Sim>, mut q: Query<(&mut Transform, &Tuft)>) {
    let storm = storm_now(&sim);
    let t = time.elapsed_secs() * (1.0 + storm * 1.2);
    let gust = 0.05 + sim.0.climate.cloud * 0.07 + storm * 0.35;
    let wind_axis = Vec3::new(0.6, 0.0, -0.8).normalize();
    for (mut tf, tuft) in &mut q {
        let w = (t * 1.4 + tuft.phase).sin() * 0.7 + (t * 2.3 + tuft.phase * 1.7).sin() * 0.3;
        tf.rotation = Quat::from_axis_angle(wind_axis, w * gust) * Quat::from_rotation_y(tuft.yaw);
    }
}

fn spawn_pollen(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(Sphere::new(1.0).mesh().ico(0).expect("icosphere"));
    let mat = materials.add(StandardMaterial { base_color: pal::POLLEN, emissive: LinearRgba::from(pal::POLLEN) * 0.8, unlit: true, ..default() });
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x9011E);
    for _ in 0..POLLEN_COUNT {
        let home = Vec3::new(rng.random_range(-half..half), rng.random_range(0.1..1.4), rng.random_range(-half..half));
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(home).with_scale(Vec3::ZERO),
            bevy::light::NotShadowCaster,
            Pollen { home, speed: rng.random_range(0.6..1.4), phase: rng.random_range(0.0..100.0) },
        ));
    }
}

/// How much pollen is in the air (0..1): late spring and early summer, in daylight.
fn pollen_amount(season: Season, progress: f32, hour: f32, rain: f32) -> f32 {
    let by_season = match season {
        Season::Spring => 0.3 + 0.7 * progress,
        Season::Summer => 1.0 - 0.8 * progress,
        _ => 0.0,
    };
    let day = ((hour - 6.5) / 2.0).clamp(0.0, 1.0) * ((19.5 - hour) / 2.0).clamp(0.0, 1.0);
    by_season * day * (1.0 - rain.min(1.0))
}

fn drift_pollen(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, mut q: Query<(&mut Transform, &Pollen)>) {
    let c = &sim.0.climate;
    let amount = pollen_amount(c.season(), c.season_progress(), clock.hour(), c.rain);
    let t = time.elapsed_secs();
    let half = GRID as f32 * CELL * 0.5;
    for (k, (mut tf, p)) in q.iter_mut().enumerate() {
        // Only part of the motes show when there is little pollen about.
        let on = (k as f32 + 0.5) / POLLEN_COUNT as f32 <= amount;
        if !on {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        }
        let s = t * 0.12 * p.speed + p.phase;
        // Drift downwind and wrap around the diorama; bob and swirl a little.
        let mut x = p.home.x + s * 0.9;
        x = (x + half).rem_euclid(2.0 * half) - half;
        let pos = Vec3::new(x, p.home.y + (s * 3.1).sin() * 0.08, p.home.z + (s * 2.3).cos() * 0.25);
        let twinkle = 0.8 + 0.2 * (t * 3.0 + p.phase).sin();
        tf.translation = pos;
        tf.scale = Vec3::splat(0.007 * twinkle);
    }
}

/// How strong the dew is (0..1): damp, clear-ish mornings outside winter, gone by mid-morning.
fn dew_amount(season: Season, hour: f32, moisture: f32, cloud: f32) -> f32 {
    if season == Season::Winter {
        return 0.0;
    }
    let morning = ((hour - 4.5) / 1.0).clamp(0.0, 1.0) * ((9.5 - hour) / 2.0).clamp(0.0, 1.0);
    morning * ((moisture - 0.25) / 0.35).clamp(0.0, 1.0) * (1.0 - cloud * 0.6)
}

fn glint_dew(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, mut q: Query<(&mut Transform, &Dew)>) {
    let w = &sim.0;
    let s = &w.soil;
    let mean_moist = (0..s.nx * s.nz).map(|i| s.moisture(i)).sum::<f32>() / (s.nx * s.nz).max(1) as f32;
    let amount = dew_amount(w.climate.season(), clock.hour(), mean_moist, w.climate.cloud);
    let t = time.elapsed_secs();
    for (mut tf, d) in &mut q {
        let target = if amount <= 0.0 { 0.0 } else { d.size * amount * (0.75 + 0.25 * (t * 2.5 + d.phase).sin()) };
        if tf.scale.x != target {
            tf.scale = Vec3::splat(target);
        }
    }
}

/// Rain streaks and snowflakes in the air.
const RAIN_COUNT: usize = 420;
const SNOW_COUNT: usize = 360;
/// Height the rain and snow fall from (metres above the ground).
const FALL_TOP: f32 = 7.0;

#[derive(Component)]
struct Precip {
    snow: bool,
    x: f32,
    z: f32,
    phase: f32,
    speed: f32,
}

/// How much snow lies on the ground (0..1). Drawing only: the simulation has no snowpack.
#[derive(Resource, Default)]
pub struct SnowCover(pub f32);

/// Snow instead of rain when the day is this cold (deg C).
const SNOW_BELOW: f32 = 1.0;

fn spawn_precip(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let streak = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let flake = meshes.add(Sphere::new(1.0).mesh().ico(0).expect("icosphere"));
    let rain_mat = materials.add(StandardMaterial { base_color: pal::RAIN, unlit: true, ..default() });
    let snow_mat = materials.add(StandardMaterial { base_color: pal::SNOW, unlit: true, ..default() });
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x5A1F);
    for k in 0..RAIN_COUNT + SNOW_COUNT {
        let snow = k >= RAIN_COUNT;
        commands.spawn((
            Mesh3d(if snow { flake.clone() } else { streak.clone() }),
            MeshMaterial3d(if snow { snow_mat.clone() } else { rain_mat.clone() }),
            Transform::from_xyz(0.0, -50.0, 0.0).with_scale(Vec3::ZERO),
            bevy::light::NotShadowCaster,
            Precip {
                snow,
                x: rng.random_range(-half..half),
                z: rng.random_range(-half..half),
                phase: rng.random_range(0.0..FALL_TOP),
                speed: if snow { rng.random_range(0.5..0.9) } else { rng.random_range(5.5..7.5) },
            },
        ));
    }
}

/// Share of the drops shown (0..1) for a day's rain in mm: a drizzle shows a few, 15 mm and more all of them.
fn precip_amount(rain_mm: f32) -> f32 {
    if rain_mm < 0.3 {
        0.0
    } else {
        (0.15 + rain_mm / 15.0).min(1.0)
    }
}

fn fall_precip(time: Res<Time<Real>>, sim: Res<Sim>, gaea: Res<super::gaea::GaeaView>, mut q: Query<(&mut Transform, &Precip)>) {
    let c = &sim.0.climate;
    let amount = precip_amount(c.rain);
    let snowing = c.temp < SNOW_BELOW && !gaea.rainforest;
    let t = time.elapsed_secs();
    let half = GRID as f32 * CELL * 0.5;
    let (mut rain_k, mut snow_k) = (0usize, 0usize);
    for (mut tf, p) in &mut q {
        let (k, count) = if p.snow {
            snow_k += 1;
            (snow_k, SNOW_COUNT)
        } else {
            rain_k += 1;
            (rain_k, RAIN_COUNT)
        };
        let on = p.snow == snowing && (k as f32 - 0.5) / count as f32 <= amount;
        if !on {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        }
        let fallen = (t * p.speed + p.phase).rem_euclid(FALL_TOP);
        let y = FALL_TOP - fallen;
        let (mut x, z) = if p.snow {
            // Flakes drift and swirl.
            (p.x + (t * 0.7 + p.phase * 3.0).sin() * 0.25 + fallen * 0.15, p.z + (t * 0.5 + p.phase * 2.0).cos() * 0.25)
        } else {
            // Rain slants a little with the wind.
            (p.x + fallen * 0.18, p.z)
        };
        x = (x + half).rem_euclid(2.0 * half) - half;
        tf.translation = Vec3::new(x, y, z);
        if p.snow {
            tf.scale = Vec3::splat(0.022);
        } else {
            tf.scale = Vec3::new(0.006, 0.16, 0.006);
            tf.rotation = Quat::from_rotation_z(0.18);
        }
    }
}

/// Snow settles on snowy days, stays while it freezes and melts in the warmth (once per simulated day).
fn settle_snow(sim: Res<Sim>, mut seen_day: Local<Option<u32>>, mut cover: ResMut<SnowCover>) {
    // Once per simulated day, however the day moved on.
    let day = sim.0.climate.day;
    if *seen_day == Some(day) {
        return;
    }
    *seen_day = Some(day);
    let c = &sim.0.climate;
    cover.0 = next_snow_cover(cover.0, c.temp, c.rain);
}

fn next_snow_cover(cover: f32, temp: f32, rain_mm: f32) -> f32 {
    let mut s = cover;
    if temp < SNOW_BELOW && rain_mm >= 0.3 {
        s += (rain_mm / 8.0).clamp(0.15, 0.6);
    }
    if temp > 0.0 {
        s -= 0.08 * temp; // warm days melt it
    }
    s.clamp(0.0, 1.0)
}

/// How big the mushrooms are (0..1): they come up through autumn, mostly after rain, and are gone by winter.
fn mushroom_amount(season: Season, progress: f32, rain_mm: f32, rainforest: bool) -> f32 {
    let wet = if rain_mm > 3.0 { 0.3 } else { 0.0 };
    if rainforest {
        // Always some in the wet tropics; none in the dry season.
        return if season == Season::Dry { 0.0 } else { 0.6 + wet };
    }
    let by_season = match season {
        Season::Autumn => (progress * 2.5).min(1.0) * (1.0 - ((progress - 0.85) * 6.0).max(0.0)),
        Season::Summer => wet * 0.5,
        _ => 0.0,
    };
    (by_season + if by_season > 0.0 { wet } else { 0.0 }).min(1.0)
}

/// Re-sized once per simulated day (however the day moved on), when the look changes, or when a world loads.
fn grow_mushrooms(sim: Res<Sim>, gaea: Res<super::gaea::GaeaView>, mut seen: Local<Option<(u32, bool)>>, mut q: Query<(&mut Transform, &Mushroom)>, added: Query<(), Added<Mushroom>>) {
    let rf = gaea.rainforest;
    let key = (sim.0.climate.day, rf);
    if *seen == Some(key) && added.is_empty() {
        return;
    }
    *seen = Some(key);
    let c = &sim.0.climate;
    let amount = mushroom_amount(c.season(), c.season_progress(), c.rain, rf);
    for (k, (mut tf, m)) in q.iter_mut().enumerate() {
        // Not all at once: each mushroom shows above its own threshold.
        let own = ((k * 37) % 100) as f32 / 100.0;
        let s = if amount > own { m.size * ((amount - own) * 3.0).min(1.0) } else { 0.0 };
        if tf.scale.x != s {
            tf.scale = Vec3::splat(s);
        }
    }
}

/// How open a flower is (0..1) on a day of its season: each opens at its own time in the spring-to-summer
/// window (timing 0 = early, 1 = late) and stays about a third of the window. Always in bloom in the rainforest look.
fn bloom(season: Season, progress: f32, timing: f32, rainforest: bool) -> f32 {
    if rainforest {
        return 1.0;
    }
    // 0..1 across late spring and summer.
    let t = match season {
        Season::Spring => (progress - 0.3) / 1.7,
        Season::Summer => (progress + 0.7) / 1.7,
        _ => return 0.0,
    };
    let open_at = timing * 0.65;
    let x = (t - open_at) / 0.35; // 0..1 while this one is in flower
    if !(0.0..=1.0).contains(&x) {
        return 0.0;
    }
    ((x * std::f32::consts::PI).sin() * 1.6).min(1.0)
}

fn bloom_flowers(
    sim: Res<Sim>,
    gaea: Res<super::gaea::GaeaView>,
    mut seen: Local<Option<(u32, bool)>>,
    mut q: Query<(&mut Transform, &Flower)>,
    added: Query<(), Added<Flower>>,
    decor: Option<Res<super::scene::DecorAssets>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let rf = gaea.rainforest;
    let key = (sim.0.climate.day, rf);
    if *seen == Some(key) && added.is_empty() {
        return;
    }
    if seen.map(|(_, r)| r) != Some(rf) {
        if let Some(d) = &decor {
            let colours = if rf { pal::RF_FLOWERS } else { pal::FLOWERS };
            for (h, c) in d.flower_mats.iter().zip(colours) {
                if let Some(mut m) = mats.get_mut(h) {
                    m.base_color = c;
                }
            }
        }
    }
    *seen = Some(key);
    let c = &sim.0.climate;
    for (mut tf, f) in &mut q {
        let s = f.size * bloom(c.season(), c.season_progress(), f.timing, rf);
        if tf.scale.x != s {
            tf.scale = Vec3::splat(s);
        }
    }
}

/// How full the puddles are (0..1), from today's rain and how wet the last days were.
fn next_wetness(wet: f32, rain_mm: f32) -> f32 {
    (wet * 0.6 + rain_mm / 12.0).clamp(0.0, 1.0)
}

fn fill_puddles(sim: Res<Sim>, gaea: Res<super::gaea::GaeaView>, mut state: Local<(Option<u32>, f32)>, mut q: Query<(&mut Transform, &Puddle)>, added: Query<(), Added<Puddle>>) {
    let day = sim.0.climate.day;
    let new_day = state.0 != Some(day);
    if !new_day && added.is_empty() {
        return;
    }
    if new_day {
        state.1 = next_wetness(state.1, sim.0.climate.rain);
        state.0 = Some(day);
    }
    // Frozen puddles stay as they are; the rainforest always has a few, except in the dry season.
    let wet = if gaea.rainforest && sim.0.climate.season() != Season::Dry { state.1.max(0.45) } else { state.1 };
    let fill = ((wet - 0.15) / 0.6).clamp(0.0, 1.0);
    for (mut tf, p) in &mut q {
        let s = p.size * fill;
        let v = Vec3::new(s, 1.0, s);
        if tf.scale != v {
            tf.scale = if s > 0.0 { v } else { Vec3::ZERO };
        }
    }
}

/// How hard a storm is blowing right now (0 = none).
pub fn storm_now(sim: &Sim) -> f32 {
    let w = &sim.0;
    match &w.hazards.current {
        Some(h) if h.kind == crate::sim::events::HazardKind::Storm && h.active(w.climate.day) => h.strength.clamp(0.3, 1.0),
        _ => 0.0,
    }
}

const FLUFF_COUNT: usize = 90;

#[derive(Component)]
struct Fluff {
    home: Vec3,
    phase: f32,
}

fn spawn_fluff(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(Sphere::new(1.0).mesh().ico(0).expect("icosphere"));
    let mat = materials.add(StandardMaterial { base_color: pal::SEED_FLUFF, emissive: LinearRgba::from(pal::SEED_FLUFF) * 0.4, unlit: true, ..default() });
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0xF1FF);
    for _ in 0..FLUFF_COUNT {
        let home = Vec3::new(rng.random_range(-half..half), rng.random_range(0.4..4.0), rng.random_range(-half..half));
        commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(home).with_scale(Vec3::ZERO), bevy::light::NotShadowCaster, Fluff { home, phase: rng.random_range(0.0..100.0) }));
    }
}

/// The neighbours scatter seed in late summer (the simulation's seeding days): fluff drifts on the air.
fn seeding_now(doy: u32, rainforest: bool) -> bool {
    !rainforest && (228..=252).contains(&doy)
}

fn drift_fluff(time: Res<Time<Real>>, sim: Res<Sim>, gaea: Res<super::gaea::GaeaView>, mut q: Query<(&mut Transform, &Fluff)>) {
    let on = seeding_now(sim.0.climate.day_of_year(), gaea.rainforest) && sim.0.climate.rain < 2.0;
    let t = time.elapsed_secs();
    let half = GRID as f32 * CELL * 0.5;
    for (mut tf, f) in &mut q {
        if !on {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        }
        let mut x = f.home.x + t * 0.25 + (t * 0.3 + f.phase).sin() * 0.6;
        x = (x + half).rem_euclid(2.0 * half) - half;
        let z = f.home.z + (t * 0.21 + f.phase * 1.3).cos() * 0.6;
        let y = f.home.y + (t * 0.4 + f.phase).sin() * 0.3;
        tf.translation = Vec3::new(x, y, z);
        tf.scale = Vec3::splat(0.022);
    }
}

const BLOWN_COUNT: usize = 120;

#[derive(Component)]
struct Blown {
    lane: Vec3,
    speed: f32,
    phase: f32,
}

fn spawn_blown(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(Rectangle::new(1.0, 0.7));
    let mats: Vec<_> = pal::LITTER.iter().map(|c| materials.add(StandardMaterial { base_color: *c, double_sided: true, cull_mode: None, perceptual_roughness: 0.9, ..default() })).collect();
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0xB10B);
    for k in 0..BLOWN_COUNT {
        let lane = Vec3::new(rng.random_range(-half..half), rng.random_range(0.2..2.5), rng.random_range(-half..half));
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mats[k % mats.len()].clone()),
            Transform::from_translation(lane).with_scale(Vec3::ZERO),
            bevy::light::NotShadowCaster,
            Blown { lane, speed: rng.random_range(2.0..4.5), phase: rng.random_range(0.0..100.0) },
        ));
    }
}

/// How many loose leaves are in the air (0..1): a storm fills it; a few on breezy autumn days.
fn blown_amount(storm: f32, autumn: bool, cloud: f32) -> f32 {
    storm.max(if autumn { ((cloud - 0.5) * 0.6).clamp(0.0, 0.25) } else { 0.0 })
}

fn blow_leaves(time: Res<Time<Real>>, sim: Res<Sim>, gaea: Res<super::gaea::GaeaView>, mut q: Query<(&mut Transform, &Blown)>) {
    let c = &sim.0.climate;
    // Leaves blow about in storms, and on breezy days of the leaf-dropping season (autumn, or the rainforest's dry season).
    let falling = if gaea.rainforest { c.season() == Season::Dry } else { c.season() == Season::Autumn };
    let amount = blown_amount(storm_now(&sim), falling, c.cloud);
    let shown = (amount * BLOWN_COUNT as f32) as usize;
    let t = time.elapsed_secs();
    let half = GRID as f32 * CELL * 0.5;
    let wind = Vec3::new(0.6, 0.0, -0.8).normalize();
    for (k, (mut tf, b)) in q.iter_mut().enumerate() {
        if k >= shown {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        }
        let d = (t * b.speed * (0.4 + amount) + b.phase * 3.0).rem_euclid(2.0 * half);
        let mut p = b.lane + wind * d;
        p.x = (p.x + half).rem_euclid(2.0 * half) - half;
        p.z = (p.z + half).rem_euclid(2.0 * half) - half;
        p.y = b.lane.y + (t * 2.0 + b.phase).sin() * 0.4;
        tf.translation = p;
        tf.rotation = Quat::from_euler(EulerRot::XYZ, t * 3.0 + b.phase, t * 2.1 + b.phase * 0.5, t * 4.3);
        tf.scale = Vec3::splat(0.1);
    }
}

const BIRD_COUNT: usize = 7;

#[derive(Component)]
struct Bird {
    centre: Vec3,
    radius: f32,
    phase: f32,
    speed: f32,
}

/// A small gliding bird: two swept wings in a shallow V. Points along +z.
fn bird_mesh() -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let c = [1.0, 1.0, 1.0, 1.0];
    for s in [-1.0f32, 1.0] {
        let root_f = Vec3::new(0.0, 0.0, 0.25);
        let root_b = Vec3::new(0.0, 0.0, -0.25);
        let tip = Vec3::new(s * 1.0, 0.18, -0.35);
        super::scene::tri(&mut pos, &mut nor, &mut col, root_f, tip, root_b, c, c, c);
    }
    // Body and tail.
    super::scene::tri(&mut pos, &mut nor, &mut col, Vec3::new(0.0, 0.0, 0.45), Vec3::new(0.08, 0.0, -0.3), Vec3::new(-0.08, 0.0, -0.3), c, c, c);
    super::scene::tri(&mut pos, &mut nor, &mut col, Vec3::new(0.0, 0.0, -0.3), Vec3::new(0.14, 0.0, -0.6), Vec3::new(-0.14, 0.0, -0.6), c, c, c);
    super::scene::build_mesh(pos, nor, col)
}

fn spawn_birds(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(bird_mesh());
    let mat = materials.add(StandardMaterial { base_color: pal::BIRD, double_sided: true, cull_mode: None, perceptual_roughness: 0.9, ..default() });
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0xB1BD);
    for _ in 0..BIRD_COUNT {
        let centre = Vec3::new(rng.random_range(-half * 0.6..half * 0.6), rng.random_range(7.0..10.0), rng.random_range(-half * 0.6..half * 0.6));
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(centre).with_scale(Vec3::ZERO),
            bevy::light::NotShadowCaster,
            Bird { centre, radius: rng.random_range(2.0..5.0), phase: rng.random_range(0.0..6.28), speed: rng.random_range(0.12..0.22) },
        ));
    }
}

/// Birds circle high over the canopy by day, except in heavy rain.
fn birds_out(hour: f32, rain_mm: f32) -> bool {
    (6.0..20.0).contains(&hour) && rain_mm < 6.0
}

fn glide_birds(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, mut q: Query<(&mut Transform, &Bird)>) {
    let out = birds_out(clock.hour(), sim.0.climate.rain);
    let t = time.elapsed_secs();
    for (mut tf, b) in &mut q {
        if !out {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        }
        let a = t * b.speed + b.phase;
        let p = b.centre + Vec3::new(a.cos() * b.radius, (a * 2.3).sin() * 0.4, a.sin() * b.radius);
        // Flying counter-clockwise: heading is the tangent; bank into the turn; a few flaps now and then.
        let heading = Vec3::new(-a.sin(), 0.0, a.cos());
        let flap = if (t * 0.5 + b.phase).sin() > 0.7 { (t * 12.0).sin() * 0.35 } else { 0.0 };
        tf.translation = p;
        tf.rotation = Quat::from_rotation_y(heading.x.atan2(heading.z)) * Quat::from_rotation_z(-0.25);
        tf.scale = Vec3::new(0.16, 0.16 * (1.0 + flap), 0.16);
    }
}

const MIST_COUNT: usize = 22;

/// Ground mist: wide, soft-edged sheets lying low over the floor on damp mornings and after
/// rain. They part round your plant and thin out when you zoom in close, so they never hide
/// what you are looking at (Franz, 0.0.23: the old round, hard-edged sheets read as blobs).
#[derive(Component)]
struct Mist {
    home: Vec3,
    phase: f32,
    mat: Handle<StandardMaterial>,
}

/// The mist keeps this far (m) from your plant's stem, and is full strength from twice as far.
const MIST_CLEAR: f32 = 1.6;
/// Zoomed in closer than this (view height, m), the mist fades away.
const MIST_CLOSE_VIEW: f32 = 4.0;

/// A soft round puff of mist: white, densest in the middle, fading smoothly to nothing.
fn mist_image() -> Image {
    let n = 64usize;
    let mut px = vec![255u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0, (y as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            let r2 = (dx * dx + dy * dy).min(1.0);
            let a = (1.0 - r2).powi(3);
            px[(y * n + x) * 4 + 3] = (a * 255.0) as u8;
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        px,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    )
}

fn spawn_mist(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let mesh = meshes.add(Rectangle::new(2.0, 2.0).mesh());
    let tex = images.add(mist_image());
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x3157);
    for _ in 0..MIST_COUNT {
        let home = Vec3::new(rng.random_range(-half..half), rng.random_range(0.04..0.22), rng.random_range(-half..half));
        let s = rng.random_range(2.5..4.5);
        let mat = materials.add(StandardMaterial {
            base_color: pal::MIST.with_alpha(0.0),
            base_color_texture: Some(tex.clone()),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        });
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(home).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(s * 1.6, s, 1.0)),
            bevy::light::NotShadowCaster,
            bevy::light::NotShadowReceiver,
            Visibility::Hidden,
            Mist { home, phase: rng.random_range(0.0..100.0), mat },
        ));
    }
}

/// How thick the ground mist is (0..1): humid mornings and after rain, in every biome. It lifts
/// by mid-morning.
fn mist_amount(hour: f32, humidity: f32, rain_mm: f32) -> f32 {
    let morning = ((hour - 4.0) / 1.5).clamp(0.0, 1.0) * ((10.0 - hour) / 2.5).clamp(0.0, 1.0);
    let damp = ((humidity - 0.7) / 0.25).clamp(0.0, 1.0).max((rain_mm / 10.0).min(1.0) * 0.6);
    morning * damp
}

/// How much of the mist shows at a distance (m) from your plant's stem.
fn mist_clearing(d: f32) -> f32 {
    ((d - MIST_CLEAR) / MIST_CLEAR).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn drift_mist(
    time: Res<Time<Real>>,
    clock: Res<Clock>,
    sim: Res<Sim>,
    layer: Res<super::Layer>,
    rig: Query<&super::camera::CameraRig>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(&mut Transform, &mut Visibility, &Mist)>,
) {
    let c = &sim.0.climate;
    let close = rig.single().map(|r| ((r.view_height - MIST_CLOSE_VIEW * 0.5) / (MIST_CLOSE_VIEW * 0.5)).clamp(0.0, 1.0)).unwrap_or(1.0);
    let amount = if *layer == super::Layer::Below { 0.0 } else { mist_amount(clock.hour(), c.humidity, c.rain) * close };
    let t = time.elapsed_secs();
    let half = GRID as f32 * CELL * 0.5;
    let o = sim.0.player.origin;
    for (mut tf, mut vis, m) in &mut q {
        let mut x = m.home.x + t * 0.05 + (t * 0.1 + m.phase).sin() * 0.4;
        x = (x + half).rem_euclid(2.0 * half) - half;
        let at = Vec3::new(x, m.home.y + (t * 0.2 + m.phase).sin() * 0.02, m.home.z);
        let a = pal::MIST.alpha() * amount * mist_clearing((at.x - o.x).hypot(at.z - o.z));
        let want = if a > 0.003 { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        if a <= 0.003 {
            continue;
        }
        tf.translation = at;
        if mats.get(&m.mat).is_some_and(|mm| (mm.base_color.alpha() - a).abs() > 0.004) {
            if let Some(mut mm) = mats.get_mut(&m.mat) {
                mm.base_color = pal::MIST.with_alpha(a);
            }
        }
    }
}

const BUTTERFLY_COUNT: usize = 24;
const FIREFLY_COUNT: usize = 110;

#[derive(Component)]
struct Butterfly {
    centre: Vec3,
    phase: f32,
    range: f32,
}

#[derive(Component)]
struct Firefly {
    centre: Vec3,
    phase: f32,
}

/// Two wings meeting at the body, in the xz plane; flapping folds them up around z.
fn wings_mesh() -> Mesh {
    let (mut pos, mut nor, mut col) = (Vec::new(), Vec::new(), Vec::new());
    let c = [1.0, 1.0, 1.0, 1.0];
    let d = [0.7, 0.7, 0.7, 1.0];
    for s in [-1.0f32, 1.0] {
        let fore = Vec3::new(s * 1.0, 0.0, 0.55);
        let mid = Vec3::new(s * 0.9, 0.0, -0.1);
        let hind = Vec3::new(s * 0.6, 0.0, -0.7);
        super::scene::tri(&mut pos, &mut nor, &mut col, Vec3::new(0.0, 0.0, 0.3), fore, mid, d, c, c);
        super::scene::tri(&mut pos, &mut nor, &mut col, Vec3::new(0.0, 0.0, 0.3), mid, hind, d, c, c);
        super::scene::tri(&mut pos, &mut nor, &mut col, Vec3::new(0.0, 0.0, 0.3), hind, Vec3::new(0.0, 0.0, -0.4), d, c, d);
    }
    super::scene::build_mesh(pos, nor, col)
}

fn spawn_critters(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let half = GRID as f32 * CELL * 0.5;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0xB077);
    let wings = meshes.add(wings_mesh());
    let wing_mats: Vec<_> = pal::BUTTERFLY.iter().map(|c| materials.add(StandardMaterial { base_color: *c, double_sided: true, cull_mode: None, perceptual_roughness: 0.6, ..default() })).collect();
    for k in 0..BUTTERFLY_COUNT {
        let centre = Vec3::new(rng.random_range(-half * 0.8..half * 0.8), rng.random_range(0.3..1.2), rng.random_range(-half * 0.8..half * 0.8));
        commands.spawn((
            Mesh3d(wings.clone()),
            MeshMaterial3d(wing_mats[k % wing_mats.len()].clone()),
            Transform::from_translation(centre).with_scale(Vec3::ZERO),
            bevy::light::NotShadowCaster,
            Butterfly { centre, phase: rng.random_range(0.0..100.0), range: rng.random_range(0.8..2.5) },
        ));
    }
    let dot = meshes.add(Sphere::new(1.0).mesh().ico(0).expect("icosphere"));
    let glow = materials.add(StandardMaterial { base_color: pal::FIREFLY, emissive: LinearRgba::from(pal::FIREFLY) * 8.0, unlit: true, ..default() });
    for _ in 0..FIREFLY_COUNT {
        let centre = Vec3::new(rng.random_range(-half..half), rng.random_range(0.15..1.0), rng.random_range(-half..half));
        commands.spawn((
            Mesh3d(dot.clone()),
            MeshMaterial3d(glow.clone()),
            Transform::from_translation(centre).with_scale(Vec3::ZERO),
            bevy::light::NotShadowCaster,
            Firefly { centre, phase: rng.random_range(0.0..100.0) },
        ));
    }
}

const SNAIL_COUNT: usize = 6;

#[derive(Component)]
struct Snail {
    angle: f32,
    phase: f32,
}

/// Snails: a flat body with a shell on its back, small and slow. Shown only while the snails
/// event runs; they crawl in from the edge of your plant's patch toward its stem.
fn spawn_snails(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let ball = meshes.add(Sphere::new(1.0).mesh().ico(1).expect("icosphere"));
    let body = materials.add(StandardMaterial { base_color: pal::SNAIL_BODY, perceptual_roughness: 0.7, ..default() });
    let shell = materials.add(StandardMaterial { base_color: pal::SNAIL_SHELL, perceptual_roughness: 0.6, ..default() });
    for k in 0..SNAIL_COUNT {
        let angle = k as f32 / SNAIL_COUNT as f32 * std::f32::consts::TAU + 0.4;
        commands
            .spawn((Transform::default().with_scale(Vec3::ZERO), Visibility::default(), Snail { angle, phase: k as f32 * 1.7 }))
            .with_children(|p| {
                p.spawn((Mesh3d(ball.clone()), MeshMaterial3d(body.clone()), Transform::from_xyz(0.0, 0.006, 0.0).with_scale(Vec3::new(0.012, 0.006, 0.028)), bevy::light::NotShadowCaster));
                p.spawn((Mesh3d(ball.clone()), MeshMaterial3d(shell.clone()), Transform::from_xyz(0.0, 0.02, -0.006).with_scale(Vec3::splat(0.014)), bevy::light::NotShadowCaster));
            });
    }
}

/// Where along its crawl the snails are: 0 at the start of the event, 1 at the end.
fn snail_progress(day: u32, hour: f32, start: u32, days: u32) -> f32 {
    ((day.saturating_sub(start)) as f32 + hour / 24.0) / days.max(1) as f32
}

fn crawl_snails(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, cut: Res<super::below::GroundCut>, mut q: Query<(&mut Transform, &Snail)>) {
    let w = &sim.0;
    let here = w.hazards.current.as_ref().filter(|h| h.kind == crate::sim::events::HazardKind::Grazers);
    let t = time.elapsed_secs();
    for (mut tf, s) in &mut q {
        let Some(h) = here else {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        };
        let f = snail_progress(w.climate.day, clock.hour(), h.start, h.days).clamp(0.0, 1.0);
        let d = 1.8 + (0.12 - 1.8) * f + (t * 0.5 + s.phase).sin() * 0.04;
        let o = w.player.origin;
        let (x, z) = (o.x + s.angle.cos() * d, o.z + s.angle.sin() * d);
        let toward = Vec3::new(o.x - x, 0.0, o.z - z).normalize_or(Vec3::Z);
        tf.translation = Vec3::new(x, super::scene::floor_at(w, x, z), z);
        tf.rotation = Quat::from_rotation_y(toward.x.atan2(toward.z));
        // In Below, none crawl on the ground that is cut away.
        tf.scale = if cut.removes(tf.translation) { Vec3::ZERO } else { Vec3::splat(1.8) };
    }
}

/// Butterflies on warm, dry days from late spring to early autumn.
fn butterflies_out(season: Season, progress: f32, hour: f32, rain_mm: f32, temp: f32) -> bool {
    let warm_part = match season {
        Season::Spring => progress > 0.4,
        Season::Summer => true,
        Season::Autumn => progress < 0.3,
        Season::Winter => false,
        Season::Wet | Season::Dry => true,
    };
    warm_part && (8.5..18.5).contains(&hour) && rain_mm < 1.0 && temp > 12.0
}

fn fly_butterflies(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, mut q: Query<(&mut Transform, &Butterfly)>) {
    let c = &sim.0.climate;
    let out = butterflies_out(c.season(), c.season_progress(), clock.hour(), c.rain, c.temp);
    let t = time.elapsed_secs();
    for (mut tf, b) in &mut q {
        if !out {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        }
        let s = t * 0.35 + b.phase;
        // A wandering loop with little hops up and down.
        let p = b.centre + Vec3::new((s * 1.1).sin() * b.range, (s * 3.7).sin().abs() * 0.25, (s * 0.8).cos() * b.range * 0.7);
        let ahead = b.centre + Vec3::new(((s + 0.05) * 1.1).sin() * b.range, 0.0, ((s + 0.05) * 0.8).cos() * b.range * 0.7);
        let dir = Vec3::new(ahead.x - p.x, 0.0, ahead.z - p.z).normalize_or(Vec3::Z);
        let flap = (t * 14.0 + b.phase).sin();
        tf.translation = p;
        tf.rotation = Quat::from_rotation_y(dir.x.atan2(dir.z)) * Quat::from_rotation_z(0.0);
        // Folding the wings: squash the width, lift a little.
        tf.scale = Vec3::new(0.035 * (0.25 + 0.75 * flap.abs()), 0.035, 0.035);
    }
}

/// Fireflies on warm summer nights.
fn fireflies_out(season: Season, hour: f32, rain_mm: f32, temp: f32) -> bool {
    matches!(season, Season::Summer | Season::Wet) && (hour > 21.5 || hour < 3.5) && rain_mm < 2.0 && temp > 14.0
}

fn blink_fireflies(time: Res<Time<Real>>, clock: Res<Clock>, sim: Res<Sim>, mut q: Query<(&mut Transform, &Firefly)>) {
    let c = &sim.0.climate;
    let out = fireflies_out(c.season(), clock.hour(), c.rain, c.temp);
    let t = time.elapsed_secs();
    for (mut tf, f) in &mut q {
        if !out {
            if tf.scale != Vec3::ZERO {
                tf.scale = Vec3::ZERO;
            }
            continue;
        }
        let s = t * 0.25 + f.phase;
        tf.translation = f.centre + Vec3::new((s * 1.3).sin() * 0.5, (s * 0.9).sin() * 0.15, (s * 1.1).cos() * 0.5);
        // Each one glows for a moment, then rests.
        let blink = ((t * 0.9 + f.phase).sin() * 3.0 - 2.0).clamp(0.0, 1.0);
        tf.scale = Vec3::splat(0.03 * blink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn critters_keep_their_hours() {
        assert!(butterflies_out(Season::Summer, 0.5, 12.0, 0.0, 22.0));
        assert!(!butterflies_out(Season::Summer, 0.5, 23.0, 0.0, 22.0));
        assert!(!butterflies_out(Season::Winter, 0.5, 12.0, 0.0, 22.0));
        assert!(!butterflies_out(Season::Summer, 0.5, 12.0, 8.0, 22.0));
        assert!(fireflies_out(Season::Summer, 23.0, 0.0, 18.0));
        assert!(!fireflies_out(Season::Summer, 13.0, 0.0, 18.0));
        assert!(!fireflies_out(Season::Spring, 23.0, 0.0, 18.0));
    }

    #[test]
    fn flowers_bloom_in_their_season() {
        assert_eq!(bloom(Season::Winter, 0.5, 0.5, false), 0.0);
        assert_eq!(bloom(Season::Autumn, 0.5, 0.5, false), 0.0);
        // An early bloomer is out in late spring, a late one in late summer.
        assert!(bloom(Season::Spring, 0.6, 0.0, false) > 0.5);
        assert_eq!(bloom(Season::Spring, 0.6, 1.0, false), 0.0);
        assert!(bloom(Season::Summer, 0.85, 1.0, false) > 0.5);
        assert_eq!(bloom(Season::Spring, 0.1, 0.0, true), 1.0);
    }

    #[test]
    fn storms_drought_and_frost_show() {
        assert!(seeding_now(240, false) && !seeding_now(100, false) && !seeding_now(240, true));
        assert_eq!(blown_amount(0.0, false, 0.9), 0.0);
        assert!(blown_amount(0.8, false, 0.0) > 0.7);
        assert!(blown_amount(0.0, true, 0.9) > 0.1);
        use super::super::scene::{dryness, frost_amount};
        assert_eq!(dryness(0.6), 0.0);
        assert!(dryness(0.1) > 0.8);
        assert_eq!(frost_amount(2.0), 0.0);
        assert_eq!(super::super::scene::heat_haze(20.0), 0.0);
        assert!(super::super::scene::heat_haze(34.0) > 0.8);
        assert!(frost_amount(-4.0) > 0.4);
    }

    #[test]
    fn puddles_birds_and_mist() {
        let mut w = 0.0;
        w = next_wetness(w, 15.0);
        assert!(w > 0.9);
        for _ in 0..4 {
            w = next_wetness(w, 0.0);
        }
        assert!(w < 0.15, "dries in a few days: {w}");
        assert!(birds_out(12.0, 0.0) && !birds_out(23.0, 0.0) && !birds_out(12.0, 20.0));
        assert!(mist_amount(6.5, 0.95, 0.0) > 0.5);
        assert_eq!(mist_amount(14.0, 0.95, 0.0), 0.0);
        assert_eq!(mist_amount(6.5, 0.4, 0.0), 0.0);
        // No mist hangs all day any more, and it parts round your plant.
        assert_eq!(mist_amount(14.0, 0.95, 20.0), 0.0);
        assert_eq!(mist_clearing(0.5), 0.0);
        assert_eq!(mist_clearing(5.0), 1.0);
    }

    #[test]
    fn mushrooms_in_autumn() {
        assert_eq!(mushroom_amount(Season::Spring, 0.5, 0.0, false), 0.0);
        assert_eq!(mushroom_amount(Season::Winter, 0.5, 10.0, false), 0.0);
        assert!(mushroom_amount(Season::Autumn, 0.5, 0.0, false) > 0.9);
        assert!(mushroom_amount(Season::Autumn, 0.99, 0.0, false) < 0.3);
        assert!(mushroom_amount(Season::Spring, 0.5, 0.0, true) > 0.5);
    }

    #[test]
    fn snow_settles_and_melts() {
        let mut s = 0.0;
        for _ in 0..3 {
            s = next_snow_cover(s, -3.0, 6.0);
        }
        assert!(s > 0.8);
        s = next_snow_cover(s, -5.0, 0.0);
        assert!(s > 0.8, "stays while it freezes");
        for _ in 0..4 {
            s = next_snow_cover(s, 6.0, 0.0);
        }
        assert_eq!(s, 0.0);
        assert_eq!(next_snow_cover(0.0, 10.0, 20.0), 0.0, "warm rain is not snow");
    }

    #[test]
    fn precipitation_follows_the_rain() {
        assert_eq!(precip_amount(0.0), 0.0);
        assert!(precip_amount(2.0) < precip_amount(10.0));
        assert_eq!(precip_amount(40.0), 1.0);
    }

    #[test]
    fn pollen_only_on_spring_and_summer_days() {
        assert_eq!(pollen_amount(Season::Winter, 0.5, 12.0, 0.0), 0.0);
        assert_eq!(pollen_amount(Season::Autumn, 0.5, 12.0, 0.0), 0.0);
        assert_eq!(pollen_amount(Season::Spring, 0.9, 2.0, 0.0), 0.0); // night
        assert!(pollen_amount(Season::Spring, 0.9, 12.0, 0.0) > 0.8);
        assert_eq!(pollen_amount(Season::Summer, 0.1, 12.0, 1.0), 0.0); // rain washes it out
    }

    #[test]
    fn dew_only_on_damp_mornings() {
        assert!(dew_amount(Season::Spring, 6.5, 0.8, 0.0) > 0.5);
        assert_eq!(dew_amount(Season::Spring, 13.0, 0.8, 0.0), 0.0);
        assert_eq!(dew_amount(Season::Summer, 6.5, 0.1, 0.0), 0.0);
        assert_eq!(dew_amount(Season::Winter, 6.5, 0.9, 0.0), 0.0);
    }
}
