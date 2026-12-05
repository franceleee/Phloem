//! Small living touches, drawn only: grass and ferns sway in the breeze, pollen drifts on
//! spring and summer days, dew glints on damp mornings. Nothing here changes the simulation.
//! They move in real time, so the world still breathes while the game is paused.

use super::palette as pal;
use super::scene::{Dew, Tuft};
use super::{Clock, Sim};
use crate::sim::climate::Season;
use crate::sim::world::{CELL, GRID};
use bevy::prelude::*;
use rand::{Rng, SeedableRng};

pub struct AmbiencePlugin;

impl Plugin for AmbiencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SnowCover>()
            .add_systems(Startup, (spawn_pollen, spawn_precip))
            .add_systems(Update, (sway_tufts, drift_pollen, glint_dew, fall_precip, settle_snow));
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
    let t = time.elapsed_secs();
    let gust = 0.05 + sim.0.climate.cloud * 0.07;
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
fn settle_snow(sim: Res<Sim>, ticked: Res<super::DayTicked>, mut cover: ResMut<SnowCover>) {
    if !ticked.0 {
        return;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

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
