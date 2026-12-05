//! The Bevy front end: camera, scene, plant and rival drawing, UI, input.

mod camera;
mod interact;
mod plant_render;
mod rival_render;
mod scene;
mod smoke;
mod ui;

use crate::sim::World;
use bevy::prelude::*;
use bevy::window::{PresentMode, WindowPosition, WindowResolution};

pub enum RunMode {
    Play,
    Smoke { shots: Option<String> },
    Headless { days: u32 },
}

/// The simulated world, owned by Bevy as a resource.
#[derive(Resource)]
pub struct Sim(pub World);

/// Game clock: pause, speeds 1-5, and how far we are into the current day.
#[derive(Resource)]
pub struct Clock {
    pub paused: bool,
    pub speed: usize,
    /// Seconds elapsed in the current in-game day.
    pub into_day: f32,
}

/// Real seconds per in-game day for speeds 1..=5.
pub const DAY_SECONDS: [f32; 5] = [4.0, 3.0, 2.0, 1.0, 0.4];

impl Clock {
    pub fn day_seconds(&self) -> f32 {
        DAY_SECONDS[self.speed.clamp(1, 5) - 1]
    }
    /// Hour of the visual day, 0..24. Days start at midnight.
    pub fn hour(&self) -> f32 {
        (self.into_day / self.day_seconds() * 24.0).clamp(0.0, 23.999)
    }
}

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapMode {
    #[default]
    Normal,
    Light,
    Moisture,
    Nitrogen,
}

impl MapMode {
    pub fn next(self) -> Self {
        match self {
            MapMode::Normal => MapMode::Light,
            MapMode::Light => MapMode::Moisture,
            MapMode::Moisture => MapMode::Nitrogen,
            MapMode::Nitrogen => MapMode::Normal,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            MapMode::Normal => "Normal",
            MapMode::Light => "Light",
            MapMode::Moisture => "Moisture",
            MapMode::Nitrogen => "Nitrogen",
        }
    }
}

/// A day passed in the simulation this frame.
#[derive(Resource, Default)]
pub struct DayTicked(pub bool);

/// Short message shown to the player for an action they could not take, or a notable result.
#[derive(Resource, Default)]
pub struct Toast {
    pub text: String,
    pub timer: f32,
}

pub fn run(mode: RunMode, seed: u64) -> i32 {
    if let RunMode::Headless { days } = mode {
        return headless(days, seed);
    }
    let shots = if let RunMode::Smoke { shots } = &mode { shots.clone() } else { None };
    let smoke = matches!(mode, RunMode::Smoke { .. });
    let mut window = Window {
        title: "Phloem".into(),
        resolution: WindowResolution::new(1600, 900),
        present_mode: PresentMode::AutoVsync,
        ..default()
    };
    if smoke {
        // Never show a test window over the user's work: off-screen and not focused.
        window.position = WindowPosition::At(IVec2::new(-6000, -6000));
        window.focused = false;
        window.resolution = WindowResolution::new(960, 540);
        window.title = "Phloem smoke test".into();
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .insert_resource(Sim(World::new(seed)))
        .insert_resource(Clock { paused: false, speed: 3, into_day: 0.0 })
        .init_resource::<MapMode>()
        .init_resource::<DayTicked>()
        .init_resource::<Toast>()
        .add_plugins((
            camera::CameraPlugin,
            scene::ScenePlugin,
            plant_render::PlantRenderPlugin,
            rival_render::RivalRenderPlugin,
            ui::UiPlugin,
            interact::InteractPlugin,
        ))
        .add_systems(Update, (keyboard_controls, advance_clock.after(keyboard_controls)));
    if smoke {
        app.insert_resource(smoke::ShotDir(shots)).add_plugins(smoke::SmokePlugin);
    }
    match app.run() {
        AppExit::Success => 0,
        AppExit::Error(code) => code.get() as i32,
    }
}

fn advance_clock(time: Res<Time>, mut clock: ResMut<Clock>, mut sim: ResMut<Sim>, mut ticked: ResMut<DayTicked>) {
    ticked.0 = false;
    if clock.paused {
        return;
    }
    clock.into_day += time.delta_secs();
    let mut steps = 0;
    while clock.into_day >= clock.day_seconds() && steps < 3 {
        clock.into_day -= clock.day_seconds();
        sim.0.step_day();
        ticked.0 = true;
        steps += 1;
    }
    if clock.into_day >= clock.day_seconds() {
        clock.into_day = 0.0; // the computer is too slow for this speed; never spiral
    }
}

fn keyboard_controls(keys: Res<ButtonInput<KeyCode>>, mut clock: ResMut<Clock>, mut mode: ResMut<MapMode>, mut sim: ResMut<Sim>) {
    if keys.just_pressed(KeyCode::Space) {
        clock.paused = !clock.paused;
    }
    let speeds = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
    for (i, k) in speeds.iter().enumerate() {
        if keys.just_pressed(*k) {
            let frac = clock.into_day / clock.day_seconds();
            clock.speed = i + 1;
            clock.into_day = frac * clock.day_seconds();
            clock.paused = false;
        }
    }
    if keys.just_pressed(KeyCode::Tab) {
        *mode = mode.next();
    }
    if keys.just_pressed(KeyCode::KeyL) {
        *mode = if *mode == MapMode::Light { MapMode::Normal } else { MapMode::Light };
    }
    if keys.just_pressed(KeyCode::KeyM) {
        *mode = if *mode == MapMode::Moisture { MapMode::Normal } else { MapMode::Moisture };
    }
    if keys.just_pressed(KeyCode::KeyN) {
        *mode = if *mode == MapMode::Nitrogen { MapMode::Normal } else { MapMode::Nitrogen };
    }
    let p = &mut sim.0.player;
    if keys.just_pressed(KeyCode::BracketLeft) {
        p.stomata = (p.stomata - 0.05).max(0.0);
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        p.stomata = (p.stomata + 0.05).min(1.0);
    }
    if keys.just_pressed(KeyCode::Semicolon) {
        p.root_priority = (p.root_priority - 0.05).max(0.0);
    }
    if keys.just_pressed(KeyCode::Quote) {
        p.root_priority = (p.root_priority + 0.05).min(1.0);
    }
}

/// Simulation only, no window: for quick balance checks and tests.
fn headless(days: u32, seed: u64) -> i32 {
    let mut w = World::new(seed);
    let start = std::time::Instant::now();
    println!("seed {seed}, player species {}", w.player_species);
    for d in 1..=days {
        w.step_day();
        if d % 30 == 0 || d == days {
            let p = &w.player;
            println!(
                "day {:>5} y{} {:<6} | plant: alive {} h {:.2} m, phytomers {}, leaves {}, area {:.3} m2, roots {:.2} gC, treasury {:.2} gC, N {:.3} g, water {:.0}% | rivals {}",
                w.climate.day,
                w.climate.year(),
                w.climate.season().name(),
                p.alive,
                p.height(),
                p.living().count(),
                p.leaf_count(),
                p.leaf_area(),
                p.root_mass,
                p.root_sugar,
                p.n_pool,
                p.water_status * 100.0,
                w.alive_rivals()
            );
            let trees = w.rivals.iter().filter(|r| r.alive && r.form == crate::sim::rival::Form::Tree).count();
            let shrubs = w.rivals.iter().filter(|r| r.alive && r.form == crate::sim::rival::Form::Shrub).count();
            let tallest = w.rivals.iter().filter(|r| r.alive).map(|r| r.height).fold(0.0, f32::max);
            println!("          rivals: trees {trees}, shrubs {shrubs}, herbs {}, tallest {tallest:.1} m", w.alive_rivals() - trees - shrubs);
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / days.max(1) as f64;
    println!("average {:.2} ms per simulated day", ms);
    let bad = w.rivals.iter().any(|r| !r.height.is_finite() || !r.reserve.is_finite()) || !w.player.height().is_finite();
    if bad {
        eprintln!("NaN detected in the simulation");
        return 2;
    }
    0
}
