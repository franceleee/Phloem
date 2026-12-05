//! Smoke test: the game runs off-screen for a few hundred frames while the simulation is pushed
//! through about two years, then prints a report and exits (0 = healthy).

use super::camera::CameraRig;
use super::{Clock, MapMode, Sim};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

/// Folder for smoke-test screenshots (from --shots DIR).
#[derive(Resource, Clone)]
pub struct ShotDir(pub Option<String>);

pub struct SmokePlugin;

impl Plugin for SmokePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SmokeState::default()).add_systems(Update, smoke_drive);
    }
}

#[derive(Resource, Default)]
struct SmokeState {
    frames: u32,
    frame_ms: Vec<f32>,
    started: Option<std::time::Instant>,
}

const FRAMES: u32 = 360;

#[allow(clippy::too_many_arguments)]
fn smoke_drive(
    mut commands: Commands,
    time: Res<Time>,
    shots: Res<ShotDir>,
    mut st: ResMut<SmokeState>,
    mut sim: ResMut<Sim>,
    mut clock: ResMut<Clock>,
    mut mode: ResMut<MapMode>,
    mut rig: Query<&mut CameraRig>,
    mut exit: MessageWriter<AppExit>,
) {
    if st.started.is_none() {
        st.started = Some(std::time::Instant::now());
    }
    st.frames += 1;
    if st.frames > 30 {
        st.frame_ms.push(time.delta_secs() * 1000.0);
    }
    clock.speed = 5;
    // Screenshots from the off-screen window at a few moments and zoom levels.
    if let Some(dir) = &shots.0 {
        let plan: [(u32, f32, MapMode, &str); 5] = [
            (70, 0.6, MapMode::Normal, "1_seedling_close"),
            (150, 1.5, MapMode::Normal, "2_plant_summer"),
            (230, 6.0, MapMode::Normal, "3_neighbourhood_autumn"),
            (300, 22.0, MapMode::Normal, "4_whole_plot"),
            (340, 22.0, MapMode::Light, "5_light_map"),
        ];
        for (frame, zoom, m, name) in plan {
            if st.frames == frame - 8 {
                if let Ok(mut r) = rig.single_mut() {
                    r.view_height = zoom;
                }
                *mode = m;
                clock.paused = true;
                clock.into_day = clock.day_seconds() * 0.54; // about 1 pm
            }
            if st.frames == frame {
                let path = format!("{dir}/{name}.png");
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            }
        }
    }
    // Push the simulation along: two extra days per frame.
    for _ in 0..2 {
        sim.0.step_day();
    }
    if st.frames < FRAMES {
        return;
    }
    let w = &sim.0;
    let p = &w.player;
    let mut ms = st.frame_ms.clone();
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let avg = ms.iter().sum::<f32>() / ms.len().max(1) as f32;
    let p95 = ms.get(ms.len() * 95 / 100).copied().unwrap_or(0.0);
    println!("SMOKE frames={} wall={:.1}s", st.frames, st.started.unwrap().elapsed().as_secs_f32());
    println!("SMOKE frame_ms avg={avg:.2} p95={p95:.2} (includes 2 simulated days per frame)");
    println!("SMOKE day={} year={} season={}", w.climate.day, w.climate.year(), w.climate.season().name());
    println!(
        "SMOKE plant alive={} height={:.2}m phytomers={} leaves={} roots={:.2}g treasury={:.2}g",
        p.alive,
        p.height(),
        p.living().count(),
        p.leaf_count(),
        p.root_mass,
        p.root_sugar
    );
    println!("SMOKE rivals alive={} events={}", w.alive_rivals(), w.events.len());
    let healthy = p.height().is_finite() && w.rivals.iter().all(|r| r.height.is_finite() && r.reserve.is_finite()) && w.alive_rivals() > 0;
    if healthy {
        println!("SMOKE OK");
        exit.write(AppExit::Success);
    } else {
        println!("SMOKE FAILED: NaN or empty world");
        exit.write(AppExit::error());
    }
}
