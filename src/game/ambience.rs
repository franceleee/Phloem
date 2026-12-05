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
        app.add_systems(Startup, spawn_pollen).add_systems(Update, (sway_tufts, drift_pollen, glint_dew));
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

#[cfg(test)]
mod tests {
    use super::*;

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
