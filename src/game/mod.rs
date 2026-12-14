//! The Bevy front end: camera, scene, plant and rival drawing, UI, input.

pub mod ambience;
pub mod bloom_split;
mod below;
mod camera;
mod choose;
mod copy;
mod critters;
pub mod custom_tex;
mod gaea;
mod fallen;
mod flora_mesh;
mod flora_render;
mod gaps;
mod guide;
pub mod guide_text;
mod interact;
mod manual;
mod milestones;
mod marker;
mod neighbours;
mod organ_cards;
mod organs;
pub mod palette;
pub mod paper;
mod paper_cards;
mod rainforest;
mod tree_shapes;
mod plant_render;
mod props;
mod rival_render;
mod saves;
mod scene;
mod settings;
mod signals;
mod smoke;
mod sound;
pub mod species_db;
mod studio;
mod textures;
mod ui;
mod widgets;

pub use below::Layer;
use crate::files;
use crate::sim::biome::Biome;
use crate::sim::World;
use widgets::{Action, Pressed};
use bevy::prelude::*;
use bevy::window::{PresentMode, WindowPosition, WindowResolution};

pub enum RunMode {
    Play,
    /// Open directly into Phloem Plant & Environment Studio.
    Studio,
    /// `biome`: the smoke test picks this biome on the seed screen before planting.
    Smoke { shots: Option<String>, saves: Option<String>, biome: Biome, species: Option<String> },
    /// `species`: play as this catalog species (by binomial) instead of a random seed.
    Headless { days: u32, autopilot: bool, biome: Biome, species: Option<String> },
}

/// Choosing a seed first, designing in Plant Studio, or playing.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Choosing,
    Studio,
    Playing,
}

/// The camera should glide back to the home view (Home button or key).
#[derive(Resource, Default)]
pub struct HomeRequest(pub bool);

/// Settings are saved only in a real game (not in the smoke test), and only when they change.
#[derive(Resource)]
struct SettingsSync {
    enabled: bool,
    saved: files::Settings,
}

/// The previous session did not end normally: say so in the log once the seed is planted.
#[derive(Resource, Default)]
pub struct CrashNote(pub bool);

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

/// The game starts at this fraction of the first day (about 8 in the morning), in daylight.
pub const MORNING: f32 = 0.34;

/// Real seconds per in-game day for speeds 1..=5, and 6 and 7 in Gaea mode.
pub const DAY_SECONDS: [f32; 7] = [4.0, 3.0, 2.0, 1.0, 0.4, 0.15, 0.05];

impl Clock {
    pub fn day_seconds(&self) -> f32 {
        DAY_SECONDS[self.speed.clamp(1, 7) - 1]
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

/// In a real game, warnings and errors also go to phloem.log (anonymized): there is no console.
fn file_log_layer(_app: &mut App) -> Option<bevy::log::BoxedLayer> {
    use bevy::log::tracing_subscriber::{filter::LevelFilter, fmt, Layer};
    let w = files::LogWriter::open()?;
    Some(fmt::layer().with_ansi(false).with_writer(std::sync::Mutex::new(w)).with_filter(LevelFilter::WARN).boxed())
}

pub fn run(mode: RunMode, seed: u64) -> i32 {
    if let RunMode::Headless { days, autopilot, biome, species } = &mode {
        return headless(*days, seed, *autopilot, *biome, species.as_deref());
    }
    let (shots, smoke_saves, smoke_biome, smoke_species) = if let RunMode::Smoke { shots, saves, biome, species } = &mode { (shots.clone(), saves.clone(), *biome, species.clone()) } else { (None, None, Biome::Woodland, None) };
    let smoke = matches!(mode, RunMode::Smoke { .. });
    let start_studio = matches!(mode, RunMode::Studio);
    let mut window = Window {
        title: format!("Phloem {}", env!("CARGO_PKG_VERSION")),
        resolution: WindowResolution::new(1600, 900),
        present_mode: PresentMode::AutoVsync,
        ..default()
    };
    if smoke {
        // Never show a test window over the user's work: off-screen and not focused.
        window.position = WindowPosition::At(IVec2::new(-6000, -6000));
        window.focused = false;
        window.resolution = WindowResolution::new(1600, 900);
        window.title = "Phloem smoke test".into();
    }
    // A real game remembers its settings and notices a session that ended badly.
    let (settings, crashed) = if smoke { (files::Settings::default(), false) } else { (files::load_settings(), files::begin_session()) };
    let mut world = World::new_in(seed, Biome::Rainforest);
    world.autopilot = settings.autopilot;
    let mut plugins = DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() });
    if !smoke {
        plugins = plugins.set(bevy::log::LogPlugin { custom_layer: file_log_layer, ..default() });
    }
    let mut app = App::new();
    app.add_plugins(plugins)
        .insert_resource(Sim(world))
        // Start paused at the slowest speed: the player starts time when ready.
        .insert_resource(Clock { paused: true, speed: 1, into_day: DAY_SECONDS[0] * MORNING })
        .insert_resource(if start_studio { Phase::Studio } else { Phase::Choosing })
        .insert_resource(custom_tex::CustomOrganCache::load_default())
        .insert_resource(saves::History::from_key(&settings.history))
        .insert_resource(sound::SoundEnabled(!smoke))
        .insert_resource(sound::SoundSettings { muted: settings.sound_muted, volume: settings.sound_volume })
        .insert_resource(SettingsSync { enabled: !smoke, saved: settings })
        .insert_resource(CrashNote(crashed))
        .init_resource::<MapMode>()
        .init_resource::<Layer>()
        .init_resource::<DayTicked>()
        .init_resource::<Toast>()
        .init_resource::<HomeRequest>()
        // Saved games live next to Phloem.exe; the smoke test saves only into a folder it is given.
        .insert_resource(saves::SaveDir(if smoke { smoke_saves.map(std::path::PathBuf::from) } else { files::exe_dir().map(|d| d.join("saves")) }))
        .add_plugins((
            widgets::WidgetsPlugin,
            camera::CameraPlugin,
            scene::ScenePlugin,
            plant_render::PlantRenderPlugin,
            rival_render::RivalRenderPlugin,
            ambience::AmbiencePlugin,
            below::BelowPlugin,
            ui::UiPlugin,
            interact::InteractPlugin,
            choose::ChoosePlugin,
            marker::MarkerPlugin,
            guide::GuidePlugin,
            saves::SavesPlugin,
            settings::SettingsPlugin,
            gaea::GaeaPlugin,
        ))
        .add_plugins(critters::CrittersPlugin)
        .add_plugins(signals::SignalsPlugin)
        .add_plugins((copy::CopyPlugin, gaps::GapsPlugin, milestones::MilestonesPlugin, fallen::FallenPlugin, bloom_split::BloomSplitPlugin))
        .add_plugins((manual::ManualPlugin, props::PropsPlugin, paper::PaperPlugin, flora_render::FloraRenderPlugin, sound::SoundPlugin, neighbours::NeighboursPlugin, studio::StudioPlugin))
        .add_systems(Update, (keyboard_controls, button_actions, advance_clock.after(keyboard_controls).after(button_actions), save_settings));
    if smoke {
        app.insert_resource(smoke::ShotDir(shots)).insert_resource(smoke::SmokeBiome(smoke_biome)).insert_resource(smoke::SmokeSpecies(smoke_species)).add_plugins(smoke::SmokePlugin);
    }
    let code = match app.run() {
        AppExit::Success => 0,
        AppExit::Error(code) => code.get() as i32,
    };
    if !smoke {
        files::end_session();
    }
    code
}

/// Save the settings the player expects to be remembered (autopilot, history, audio) whenever they change.
fn save_settings(sim: Res<Sim>, history: Res<saves::History>, sound: Res<sound::SoundSettings>, mut sync: ResMut<SettingsSync>, mut toast: ResMut<Toast>) {
    let s = files::Settings { autopilot: sim.0.autopilot, history: history.key().to_string(), sound_muted: sound.muted, sound_volume: sound.volume };
    if !sync.enabled || sync.saved == s {
        return;
    }
    if let Err(e) = files::save_settings(&s) {
        toast.text = e;
        toast.timer = 5.0;
    }
    sync.saved = s; // do not retry every frame; the log has the error
}

fn toggle_pause(clock: &mut Clock) {
    clock.paused = !clock.paused;
}

fn set_speed(clock: &mut Clock, n: usize) {
    let frac = clock.into_day / clock.day_seconds();
    clock.speed = n.clamp(1, 7);
    clock.into_day = frac * clock.day_seconds();
    clock.paused = false;
}

fn button_actions(
    mut pressed: MessageReader<Pressed>,
    phase: Res<Phase>,
    mut clock: ResMut<Clock>,
    mut mode: ResMut<MapMode>,
    mut layer: ResMut<Layer>,
    mut sim: ResMut<Sim>,
    mut home: ResMut<HomeRequest>,
    mut inner: ResMut<signals::InnerView>,
) {
    for Pressed(a) in pressed.read() {
        if *phase != Phase::Playing {
            continue;
        }
        match *a {
            Action::Pause => toggle_pause(&mut clock),
            Action::Speed(n) => set_speed(&mut clock, n),
            Action::Map(m) => *mode = m,
            Action::Layer(l) => *layer = l,
            Action::Home => home.0 = true,
            Action::Autopilot => sim.0.autopilot = !sim.0.autopilot,
            Action::RestPlan => cycle_rest_plan(&mut sim),
            Action::FungusDeal => cycle_fungus_deal(&mut sim),
            Action::InnerView => inner.0 = !inner.0,
            Action::AntPact => toggle_ant_pact(&mut sim),
            Action::Nodules => toggle_nodules(&mut sim),
            Action::Carnivory => toggle_carnivory(&mut sim),
            Action::Parasite => toggle_parasite(&mut sim),
            Action::EmergencyShed => emergency_shed(&mut sim),
            Action::PlayOffspring(rid) => {
                if sim.0.play_as_offspring(rid) {
                    sim.0.autopilot = false;
                    home.0 = true;
                }
            }
            _ => {}
        }
    }
}

/// The Rest button and key: Auto, Drop, Keep. Touching a control yourself hands the plant back to you.
fn cycle_rest_plan(sim: &mut Sim) {
    let w = &mut sim.0;
    w.player.cycle_rest_plan();
    w.version += 1;
    w.autopilot = false;
}

/// Cycle the fungal contract focus: Nitrogen, Water, Kin, Intel.
fn cycle_fungus_deal(sim: &mut Sim) {
    let w = &mut sim.0;
    w.fungus.deal = w.fungus.deal.next();
    let msg = match w.fungus.deal {
        crate::sim::fungus::FungusDeal::Nitrogen => "Fungus contract set to Nitrogen: full nitrogen return for your sugar.",
        crate::sim::fungus::FungusDeal::Water => "Fungus contract set to Water: hyphae siphon soil moisture to buffer drought (less nitrogen).",
        crate::sim::fungus::FungusDeal::Kin => "Fungus contract set to Kin: hyphae route nitrogen and sugar to nearby seedlings of your lineage.",
        crate::sim::fungus::FungusDeal::Intel => "Fungus contract set to Intel: wider soil scouting and reports on the rival suitor's reserves.",
    };
    w.log(msg.to_string());
    w.version += 1;
    w.autopilot = false;
}

fn toggle_ant_pact(sim: &mut Sim) {
    let w = &mut sim.0;
    w.player.ant_pact = !w.player.ant_pact;
    let msg = if w.player.ant_pact {
        "You open extrafloral nectaries for mercenary ants: they patrol against aphids and snails for daily sugar, but shy insect pollinators keep their distance."
    } else {
        "You close the extrafloral nectaries; the patrolling ants drift back to the floor."
    };
    w.log(msg.to_string());
    w.version += 1;
    w.autopilot = false;
}

fn toggle_nodules(sim: &mut Sim) {
    let w = &mut sim.0;
    w.player.nodules = !w.player.nodules;
    let msg = if w.player.nodules {
        "You host nitrogen-fixing bacteria in root nodules: costly in daily sugar, but they make nitrogen straight from the air regardless of soil or rivals."
    } else {
        "You shut down the root nodules, saving sugar."
    };
    w.log(msg.to_string());
    w.version += 1;
    w.autopilot = false;
}

fn toggle_carnivory(sim: &mut Sim) {
    let w = &mut sim.0;
    w.player.traps = !w.player.traps;
    let msg = if w.player.traps {
        "You grow digestive pitcher traps on your leaf tips: they catch extra rainwash and lure insects and aphids for rich nitrogen, trading off 12% flat-leaf photosynthesis."
    } else {
        "You stop growing pitcher traps; new leaf energy returns to flat photosynthetic blades."
    };
    w.log(msg.to_string());
    w.version += 1;
    w.autopilot = false;
}

fn toggle_parasite(sim: &mut Sim) {
    let w = &mut sim.0;
    w.player.parasite = !w.player.parasite;
    let msg = if w.player.parasite {
        "Your roots extend parasitic haustoria to tap overlapping neighbours for sugar, nitrogen and water (solo soil foraging drops 25%; beware Chemical Bullies!)."
    } else {
        "You withdraw your parasitic haustoria and rely on your own soil roots again."
    };
    w.log(msg.to_string());
    w.version += 1;
    w.autopilot = false;
}

fn emergency_shed(sim: &mut Sim) {
    let w = &mut sim.0;
    let dropped = w.player.emergency_shed();
    if dropped > 0 {
        w.log(format!("Emergency leaf drop: shed {dropped} shaded or infested {}, reclaiming nitrogen and easing water demand.", if dropped == 1 { "leaf" } else { "leaves" }));
        w.version += 1;
        w.autopilot = false;
    } else {
        w.log("Only one leaf left: cannot shed it.".to_string());
    }
}

fn advance_clock(time: Res<Time>, phase: Res<Phase>, mut clock: ResMut<Clock>, mut sim: ResMut<Sim>, mut ticked: ResMut<DayTicked>) {
    ticked.0 = false;
    if clock.paused || *phase != Phase::Playing {
        return;
    }
    clock.into_day += time.delta_secs();
    let mut steps = 0;
    while clock.into_day >= clock.day_seconds() && steps < 8 {
        clock.into_day -= clock.day_seconds();
        sim.0.step_day();
        ticked.0 = true;
        steps += 1;
    }
    if clock.into_day >= clock.day_seconds() {
        clock.into_day = 0.0; // the computer is too slow for this speed; never spiral
    }
}

#[allow(clippy::too_many_arguments)]
fn keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<Phase>,
    mut clock: ResMut<Clock>,
    mut mode: ResMut<MapMode>,
    mut layer: ResMut<Layer>,
    mut sim: ResMut<Sim>,
    mut home: ResMut<HomeRequest>,
    mut inner: ResMut<signals::InnerView>,
) {
    if *phase != Phase::Playing {
        return;
    }
    if keys.just_pressed(KeyCode::KeyI) {
        inner.0 = !inner.0;
    }
    if keys.just_pressed(KeyCode::Space) {
        toggle_pause(&mut clock);
    }
    let speeds = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
    for (i, k) in speeds.iter().enumerate() {
        if keys.just_pressed(*k) {
            set_speed(&mut clock, i + 1);
        }
    }
    // Ctrl+Home is "to the top" in a scrolled page (the Guide), not the camera's Home.
    let ctrl_held = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    if keys.just_pressed(KeyCode::Home) && !ctrl_held {
        home.0 = true;
    }
    if keys.just_pressed(KeyCode::KeyP) {
        sim.0.autopilot = !sim.0.autopilot;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        cycle_rest_plan(&mut sim);
    }
    if keys.just_pressed(KeyCode::KeyG) {
        *layer = if *layer == Layer::Above { Layer::Below } else { Layer::Above };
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
    let manual = [KeyCode::BracketLeft, KeyCode::BracketRight, KeyCode::Semicolon, KeyCode::Quote, KeyCode::Minus, KeyCode::Equal, KeyCode::Comma, KeyCode::Period, KeyCode::Digit9, KeyCode::Digit0].iter().any(|k| keys.just_pressed(*k));
    if manual && sim.0.autopilot {
        sim.0.autopilot = false; // touching a control yourself hands the plant back to you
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
    if keys.just_pressed(KeyCode::Minus) {
        p.defence = (p.defence - 0.05).max(0.0);
    }
    if keys.just_pressed(KeyCode::Equal) {
        p.defence = (p.defence + 0.05).min(1.0);
    }
    if keys.just_pressed(KeyCode::Comma) {
        p.reserve = (p.reserve - 0.05).max(0.0);
    }
    if keys.just_pressed(KeyCode::Period) {
        p.reserve = (p.reserve + 0.05).min(1.0);
    }
    if keys.just_pressed(KeyCode::Digit9) {
        p.toxin = (p.toxin - 0.05).max(0.0);
    }
    if keys.just_pressed(KeyCode::Digit0) {
        p.toxin = (p.toxin + 0.05).min(1.0);
    }
}

/// Simulation only, no window: for quick balance checks and tests.
fn headless(days: u32, seed: u64, autopilot: bool, biome: Biome, species: Option<&str>) -> i32 {
    let mut w = World::new_in(seed, biome);
    w.autopilot = autopilot;
    if let Some(name) = species {
        let Some(profile) = crate::sim::species::profile_by_binomial(name) else {
            eprintln!("Unknown species: {name} (give a binomial from the catalog, e.g. \"Alocasia baginda\")");
            return 2;
        };
        use rand::SeedableRng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed ^ 0x5EED);
        let dna = profile.random_dna(&mut rng);
        w.plant_player(dna, "");
        w.player.set_profile(profile.clone());
    }
    let start = std::time::Instant::now();
    let k = w.player.kind();
    println!("seed {seed}, biome {}, player dna {} ({}, a {} of {:.1} m at most), autopilot {}", biome.name(), w.player.dna.code, k.binomial, k.habit.row().name, k.max_height(), if autopilot { "on" } else { "off" });
    let mut died_on = None;
    for d in 1..=days {
        w.step_day();
        if died_on.is_none() && !w.player.alive {
            died_on = Some(d);
            println!("day {:>5} the plant died ({}), stored sugar {:.2} gC, roots {:.2} gC", d, w.climate.season().name(), w.player.root_sugar, w.player.root_mass);
        }
        if d % 30 == 0 || d == days {
            let p = &w.player;
            println!(
                "day {:>5} y{} {:<10} | plant: alive {} h {:.2} m, phytomers {}, leaves {}, area {:.3} m2, roots {:.2} gC, stored sugar {:.2} gC, N {:.3} g, water {:.0}% | rivals {}",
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
            let (seeded, runners, tall, top) = w.lineage_alive();
            let b = &w.lineage;
            if b.shed + b.runners > 0 {
                println!("          lineage ({}): growing {seeded} from seed, {runners} from runners, tallest {tall:.1} m, generation {top}; in soil {}, shed {}, sprouted {}, lost {}, died {}", w.player.kind().binomial, w.seed_bank.len(), b.shed, b.sprouted, b.lost, b.died);
            }
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / days.max(1) as f64;
    println!("average {:.2} ms per simulated day", ms);
    let warnings = w.events.iter().filter(|e| e.text.contains("look thin")).count();
    println!("plant {} after {} days{}; store warnings in the last log lines: {warnings}", if w.player.alive { "alive" } else { "dead" }, days, died_on.map(|d| format!(" (died on day {d})")).unwrap_or_default());
    // Its life as its own species: did it come of age, reproduce, and does its line grow in its form?
    let p = &w.player;
    let b = &p.bloom;
    let day = |d: Option<u32>| d.map(|d| format!("day {d}")).unwrap_or_else(|| "never".into());
    println!(
        "life ({}): height {:.2} of {:.1} m, nodes {}, leaf area {:.2} m2, flowering age {:.0} d, big enough {}; first bud {}, first fruit {}, first seed {}, seeds {}; spores/seeds shed {}, runners {}",
        p.kind().binomial,
        p.height(),
        p.max_height(),
        p.living().count(),
        p.leaf_area(),
        p.flowering_age(),
        p.big_enough_to_flower(),
        day(b.first_bud),
        day(b.first_fruit),
        day(b.first_seed),
        b.seeds,
        w.lineage.shed,
        w.lineage.runners
    );
    let mut forms: Vec<String> = Vec::new();
    for r in w.rivals.iter().filter(|r| r.alive) {
        let Some(l) = &r.lineage else { continue };
        let s = format!("{} as {:?}", w.kind_at(l.kind.unwrap_or(0)).binomial, r.form);
        if !forms.contains(&s) {
            forms.push(s);
        }
    }
    if !forms.is_empty() {
        println!("line: {}", forms.join("; "));
    }
    let bad = w.rivals.iter().any(|r| !r.height.is_finite() || !r.reserve.is_finite()) || !w.player.height().is_finite();
    if bad {
        eprintln!("NaN detected in the simulation");
        return 2;
    }
    0
}
