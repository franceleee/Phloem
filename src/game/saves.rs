//! Saved games. Each game (each planted seed) is one file in the saves folder next to
//! Phloem.exe. It saves itself when the game closes, at the start of each season, and on Save,
//! so it feels like one ongoing save; Load lists every game and Continue opens the latest.
//! Files are written to a temporary file first and only then replace the old one, so a failed
//! save never damages a good one. An unreadable file is reported and never changed.

use super::widgets::{Action, Pressed};
use super::{Clock, DayTicked, Phase, Sim, Toast};
use crate::files;
use crate::sim::World;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

const FORMAT: u32 = 1;

/// Where saves go (None: saving is off).
#[derive(Resource, Clone)]
pub struct SaveDir(pub Option<PathBuf>);

/// The file of the game being played.
#[derive(Resource, Default)]
pub struct CurrentGame {
    pub path: Option<PathBuf>,
    pub created: u64,
}

/// A different world was loaded: the scene, rivals and camera rebuild for it.
#[derive(Resource, Default)]
pub struct WorldGen(pub u64);

#[derive(serde::Serialize)]
struct SaveOut<'a> {
    format: u32,
    game_version: &'static str,
    name: &'a str,
    year: u32,
    season: &'static str,
    created: u64,
    saved_at: u64,
    /// How far into the day, 0..1.
    day_frac: f32,
    world: &'a World,
}

#[derive(serde::Deserialize)]
struct SaveIn {
    format: u32,
    created: u64,
    day_frac: f32,
    world: World,
}

/// What Load shows for a file, read without loading the whole world.
#[derive(serde::Deserialize, Clone, Debug)]
pub struct SaveHead {
    pub name: String,
    pub year: u32,
    pub season: String,
    pub saved_at: u64,
    #[serde(skip)]
    pub path: PathBuf,
}

/// One line of the Load list: a readable game, or a file that could not be read and why.
#[derive(Clone, Debug)]
pub enum Listed {
    Game(SaveHead),
    Unreadable { path: PathBuf, why: String },
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Year, month, day, hour, minute from Unix seconds (UTC).
fn civil(secs: u64) -> (i64, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d, (rem / 3600) as u32, ((rem % 3600) / 60) as u32)
}

/// A file name the player can read in Explorer: the plant's name and when it was planted.
pub fn file_name(name: &str, created: u64) -> String {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    let clean = clean.trim();
    let clean = if clean.is_empty() { "Plant" } else { clean };
    let (y, m, d, h, mi) = civil(created);
    format!("{clean} {y:04}-{m:02}-{d:02} {h:02}-{mi:02}.json")
}

/// "just now", "5 minutes ago", "3 days ago".
pub fn ago(then: u64) -> String {
    let s = now().saturating_sub(then);
    let (n, unit) = if s < 60 {
        return "just now".into();
    } else if s < 3600 {
        (s / 60, "minute")
    } else if s < 86_400 {
        (s / 3600, "hour")
    } else {
        (s / 86_400, "day")
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// Write a game to `path` safely: a temporary file first, then it replaces the old one.
pub fn write_save(path: &Path, world: &World, day_frac: f32, created: u64) -> Result<(), String> {
    let out = SaveOut {
        format: FORMAT,
        game_version: env!("CARGO_PKG_VERSION"),
        name: &world.player_name,
        year: world.climate.year(),
        season: world.climate.season().name(),
        created,
        saved_at: now(),
        day_frac,
        world,
    };
    let text = serde_json::to_string(&out).map_err(|e| format!("Could not save the game: {e}"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not make the saves folder: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("Could not save the game: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("Could not save the game: {e}"))?;
    Ok(())
}

/// Read a game. Returns the world, how far into the day (0..1) and when it was first planted.
pub fn read_save(path: &Path) -> Result<(World, f32, u64), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not be read: {e}"))?;
    let s: SaveIn = serde_json::from_str(&text).map_err(|e| format!("is damaged or from another version: {e}"))?;
    if s.format > FORMAT {
        return Err("was saved by a newer Phloem".into());
    }
    Ok((s.world, s.day_frac, s.created))
}

/// Every game in the folder, newest first; unreadable files at the end.
pub fn list(dir: &Path) -> Vec<Listed> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() }; // no saves folder yet: no games
    let mut games = Vec::new();
    let mut bad = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<SaveHead>(&t).map_err(|e| e.to_string())) {
            Ok(mut h) => {
                h.path = path;
                games.push(h);
            }
            Err(why) => bad.push(Listed::Unreadable { path, why }),
        }
    }
    games.sort_by(|a, b| b.saved_at.cmp(&a.saved_at));
    let mut out: Vec<Listed> = games.into_iter().map(Listed::Game).collect();
    out.extend(bad);
    out
}

pub struct SavesPlugin;

impl Plugin for SavesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CurrentGame>().init_resource::<WorldGen>().add_systems(Update, (save_on_request, save_each_season)).add_systems(Last, save_on_exit);
    }
}

/// Save the game being played. Problems go to the toast and the log, never silently.
pub fn save_now(dir: &SaveDir, current: &mut CurrentGame, world: &World, clock: &Clock, toast: &mut Toast) -> bool {
    let Some(d) = &dir.0 else { return false };
    if current.path.is_none() {
        if current.created == 0 {
            current.created = now();
        }
        current.path = Some(d.join(file_name(&world.player_name, current.created)));
    }
    let path = current.path.clone().unwrap_or_default();
    match write_save(&path, world, clock.into_day / clock.day_seconds(), current.created) {
        Ok(()) => true,
        Err(e) => {
            files::log_line(&files::anonymize(&e));
            toast.text = e;
            toast.timer = 6.0;
            false
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn save_on_request(
    keys: Res<ButtonInput<KeyCode>>,
    mut pressed: MessageReader<Pressed>,
    phase: Res<Phase>,
    dir: Res<SaveDir>,
    mut current: ResMut<CurrentGame>,
    sim: Res<Sim>,
    clock: Res<Clock>,
    mut toast: ResMut<Toast>,
) {
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let asked = pressed.read().any(|p| p.0 == Action::Save) || (ctrl && keys.just_pressed(KeyCode::KeyS));
    if asked && *phase == Phase::Playing {
        save_now(&dir, &mut current, &sim.0, &clock, &mut toast);
    }
}

#[allow(clippy::too_many_arguments)]
fn save_each_season(
    ticked: Res<DayTicked>,
    phase: Res<Phase>,
    dir: Res<SaveDir>,
    mut current: ResMut<CurrentGame>,
    sim: Res<Sim>,
    clock: Res<Clock>,
    mut toast: ResMut<Toast>,
    mut last: Local<Option<crate::sim::climate::Season>>,
) {
    if !ticked.0 || *phase != Phase::Playing {
        return;
    }
    let season = sim.0.climate.season();
    if last.is_some_and(|s| s != season) {
        save_now(&dir, &mut current, &sim.0, &clock, &mut toast);
    }
    *last = Some(season);
}

fn save_on_exit(mut exit: MessageReader<AppExit>, phase: Res<Phase>, dir: Res<SaveDir>, mut current: ResMut<CurrentGame>, sim: Res<Sim>, clock: Res<Clock>, mut toast: ResMut<Toast>) {
    if exit.read().next().is_some() && *phase == Phase::Playing {
        save_now(&dir, &mut current, &sim.0, &clock, &mut toast);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_names() {
        assert_eq!(civil(0), (1970, 1, 1, 0, 0));
        assert_eq!(civil(1_764_892_800), (2025, 12, 5, 0, 0));
        assert_eq!(file_name("Fern: 2", 0), "Fern_ 2 1970-01-01 00-00.json");
        assert_eq!(file_name("", 0), "Plant 1970-01-01 00-00.json");
    }

    #[test]
    fn save_list_and_load_round_trip() {
        let dir = std::env::current_dir().unwrap().join("target").join("test-saves");
        let _ = std::fs::remove_dir_all(&dir);
        let mut w = World::new(4);
        for _ in 0..10 {
            w.step_day();
        }
        let path = dir.join(file_name("Test", 1));
        write_save(&path, &w, 0.5, 1).expect("save");
        std::fs::write(dir.join("broken.json"), "{ not a save").unwrap();
        let listed = list(&dir);
        assert_eq!(listed.len(), 2);
        assert!(matches!(&listed[0], Listed::Game(h) if h.name == "Your plant"));
        assert!(matches!(&listed[1], Listed::Unreadable { .. }));
        let (back, into_day, created) = read_save(&path).expect("load");
        assert_eq!(back.climate.day, w.climate.day);
        assert_eq!((into_day, created), (0.5, 1));
        assert_eq!(std::fs::read_to_string(dir.join("broken.json")).unwrap(), "{ not a save");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
