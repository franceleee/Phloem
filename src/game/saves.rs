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
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use std::io::{Read, Write};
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
    biome: &'a str,
    species: &'a str,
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
    #[serde(default)]
    pub biome: String,
    #[serde(default)]
    pub species: String,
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
    format!("{clean} {y:04}-{m:02}-{d:02} {h:02}-{mi:02}.save")
}

/// Short readable timestamp like "12-12 13:49" so identically named saves stay distinguishable.
pub fn stamp(secs: u64) -> String {
    let (_, m, d, h, mi) = civil(secs);
    format!("{m:02}-{d:02} {h:02}:{mi:02}")
}

/// Every named manual save (`Save as`) across all games in `dir`, newest first.
pub fn all_manual_saves(dir: &Path) -> Vec<(u64, String, PathBuf)> {
    let mut out = Vec::new();
    for g in list(dir) {
        if let Listed::Game(h) = g {
            out.extend(manual_saves(&h.path));
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

/// Delete a saved game file and its history/manual-saves folder (if any).
pub fn delete_game(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| format!("Could not delete save: {e}"))?;
    let folder = path.with_extension("");
    if folder.is_dir() {
        let _ = std::fs::remove_dir_all(&folder);
    }
    Ok(())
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
        biome: world.biome().name(),
        species: world.player.kind().common,
        year: world.climate.year(),
        season: world.climate.season().name(),
        created,
        saved_at: now(),
        day_frac,
        world,
    };
    let mut gz = GzEncoder::new(Vec::new(), flate2::Compression::fast());
    serde_json::to_writer(&mut gz, &out).map_err(|e| format!("Could not save the game: {e}"))?;
    let bytes = gz.finish().map_err(|e| format!("Could not save the game: {e}"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not make the saves folder: {e}"))?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::File::create(&tmp).and_then(|mut f| f.write_all(&bytes)).map_err(|e| format!("Could not save the game: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("Could not save the game: {e}"))?;
    Ok(())
}

/// Read a game. Returns the world, how far into the day (0..1) and when it was first planted.
/// A save file's text: compressed (0.0.5 on) or plain JSON (0.0.3, 0.0.4).
fn read_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("could not be read: {e}"))?;
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut text = String::new();
        GzDecoder::new(&bytes[..]).read_to_string(&mut text).map_err(|e| format!("is damaged: {e}"))?;
        Ok(text)
    } else {
        String::from_utf8(bytes).map_err(|_| "is not a Phloem save".to_string())
    }
}

fn is_save(path: &Path) -> bool {
    matches!(path.extension().and_then(|e| e.to_str()), Some("save") | Some("json"))
}

pub fn read_save(path: &Path) -> Result<(World, f32, u64), String> {
    let text = read_text(path)?;
    let s: SaveIn = serde_json::from_str(&text).map_err(|e| format!("is damaged or from another version: {e}"))?;
    if s.format > FORMAT {
        return Err("was saved by a newer Phloem".into());
    }
    let mut world = s.world;
    // A rainforest save from before the real species: its species get theirs now.
    world.assign_flora();
    // The hard things on the ground are not saved: lay them again, and move any neighbour of a
    // game saved before plants took up room off them and out of each other (space.rs).
    world.refresh_ground();
    world.settle_plants();
    Ok((world, s.day_frac, s.created))
}

/// Every game in the folder, newest first; unreadable files at the end.
pub fn list(dir: &Path) -> Vec<Listed> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() }; // no saves folder yet: no games
    let mut games = Vec::new();
    let mut bad = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() || !is_save(&path) {
            continue;
        }
        match read_text(&path).and_then(|t| serde_json::from_str::<SaveHead>(&t).map_err(|e| e.to_string())) {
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

/// How many earlier points each game keeps, besides its normal save (a setting, for all games).
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum History {
    #[default]
    SeasonsThenYears,
    MonthsThenYears,
    Years,
    MonthsNoLimit,
    LatestOnly,
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

impl History {
    pub const ALL: [History; 5] = [History::SeasonsThenYears, History::MonthsThenYears, History::Years, History::MonthsNoLimit, History::LatestOnly];

    pub fn key(self) -> &'static str {
        match self {
            History::SeasonsThenYears => "seasons",
            History::MonthsThenYears => "months",
            History::Years => "years",
            History::MonthsNoLimit => "every-month",
            History::LatestOnly => "off",
        }
    }
    pub fn from_key(k: &str) -> Self {
        History::ALL.into_iter().find(|h| h.key() == k).unwrap_or_default()
    }
    pub fn label(self) -> &'static str {
        match self {
            History::SeasonsThenYears => "Seasons, then years",
            History::MonthsThenYears => "Months, then years",
            History::Years => "Every year",
            History::MonthsNoLimit => "Every month, no limit",
            History::LatestOnly => "Latest only",
        }
    }
    pub fn describe(self) -> &'static str {
        match self {
            History::SeasonsThenYears => "One point per season for the latest year, then one per year. 10 points at most; the oldest go first.",
            History::MonthsThenYears => "One point per month for the latest year, then one per year. 16 points at most; the oldest go first.",
            History::Years => "One point per year. The 10 latest are kept.",
            History::MonthsNoLimit => "One point per month, never deleted. Uses the most space.",
            History::LatestOnly => "Only the normal save, no earlier points.",
        }
    }
    fn cap(self) -> Option<usize> {
        match self {
            History::SeasonsThenYears | History::Years => Some(10),
            History::MonthsThenYears => Some(16),
            History::MonthsNoLimit => None,
            History::LatestOnly => Some(0),
        }
    }
    /// Which step of the calendar a day falls in at this setting's finest step. A new point is
    /// written whenever this changes.
    fn period(self, day: u32) -> Option<u32> {
        let (y, doy) = crate::sim::climate::Climate::date_of(day);
        match self {
            // Late December is the same winter as the January after it: one point, not two.
            History::SeasonsThenYears if season_part(doy) == 4 => Some((y + 1) * 5),
            History::SeasonsThenYears => Some(y * 5 + season_part(doy)),
            History::MonthsThenYears | History::MonthsNoLimit => Some(y * 12 + month(doy)),
            History::Years => Some(y),
            History::LatestOnly => None,
        }
    }
    /// The points to delete from `days` (the days of a game's points), keeping the latest year at
    /// the fine step, earlier years one each, within the cap.
    pub fn to_remove(self, days: &[u32]) -> Vec<u32> {
        let mut days = days.to_vec();
        days.sort_unstable();
        let Some(&newest) = days.last() else { return Vec::new() };
        let latest_year = crate::sim::climate::Climate::date_of(newest).0;
        let mut seen = std::collections::HashSet::new();
        let mut keep = Vec::new();
        for &d in &days {
            let y = crate::sim::climate::Climate::date_of(d).0;
            let group = match self {
                History::LatestOnly => continue,
                History::Years => y as u64,
                History::MonthsNoLimit => 1_000_000 + self.period(d).unwrap_or(0) as u64,
                _ if y == latest_year => 1_000_000 + self.period(d).unwrap_or(0) as u64,
                _ => y as u64,
            };
            if seen.insert(group) {
                keep.push(d); // the earliest point of each group stays
            }
        }
        if let Some(cap) = self.cap() {
            while keep.len() > cap {
                keep.remove(0);
            }
        }
        days.into_iter().filter(|d| !keep.contains(d)).collect()
    }
}

fn season_part(doy: u32) -> u32 {
    match doy {
        0..=78 => 0,
        79..=171 => 1,
        172..=264 => 2,
        265..=354 => 3,
        _ => 4,
    }
}

fn month(doy: u32) -> u32 {
    (doy * 12 / crate::sim::climate::DAYS_PER_YEAR).min(11)
}

/// "Year 3, Spring (April)".
pub fn point_label(day: u32) -> String {
    let (y, doy) = crate::sim::climate::Climate::date_of(day);
    let season = ["Winter", "Spring", "Summer", "Autumn", "Winter"][season_part(doy) as usize];
    format!("Year {y}, {season} ({})", MONTHS[month(doy) as usize])
}

/// The folder with a game's earlier points: next to its save, named like it.
pub fn history_dir(save: &Path) -> PathBuf {
    save.with_extension("")
}

/// A game's earlier points, newest first: (day, file).
pub fn points(save: &Path) -> Vec<(u32, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(history_dir(save)) else { return Vec::new() }; // no points yet
    let mut out: Vec<(u32, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let day = p.file_stem()?.to_str()?.strip_prefix("day-")?.parse().ok()?;
            (p.extension()?.to_str()? == "save").then_some((day, p))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

/// Delete the points a setting does not keep. Returns how many were (or would be) removed.
pub fn prune(save: &Path, mode: History, dry_run: bool) -> usize {
    let pts = points(save);
    let days: Vec<u32> = pts.iter().map(|p| p.0).collect();
    let gone = mode.to_remove(&days);
    if !dry_run {
        for (d, p) in pts.iter().filter(|(d, _)| gone.contains(d)) {
            if let Err(e) = std::fs::remove_file(p) {
                files::log_line(&files::anonymize(&format!("Could not remove the earlier point for day {d}: {e}")));
            }
        }
    }
    gone.len()
}

/// A game's manual saves, newest first: (when, name, file). They live with the earlier points
/// as "manual-<unix seconds> <name>.save" and are never removed by the history setting.
pub fn manual_saves(save: &Path) -> Vec<(u64, String, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(history_dir(save)) else { return Vec::new() }; // none yet
    let mut out: Vec<(u64, String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()?.to_str()? != "save" {
                return None;
            }
            let rest = p.file_stem()?.to_str()?.strip_prefix("manual-")?.to_string();
            let (secs, name) = rest.split_once(' ').unwrap_or((rest.as_str(), ""));
            Some((secs.parse().ok()?, name.to_string(), p.clone()))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

/// A name made safe for a file name.
fn safe_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || " ,()-'".contains(c) { c } else { '-' }).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "Manual save".into() } else { s }
}

/// Write a manual save of `world` next to the game file `save`.
pub fn write_manual(save: &Path, name: &str, world: &World, day_frac: f32, created: u64) -> Result<PathBuf, String> {
    let dir = history_dir(save);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make the folder for manual saves: {e}"))?;
    let path = dir.join(format!("manual-{} {}.save", now(), safe_name(name)));
    write_save(&path, world, day_frac, created)?;
    Ok(path)
}

/// Every game's save file in the folder (readable or not).
pub fn all_saves(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && is_save(p)).collect()).unwrap_or_default()
}

pub struct SavesPlugin;

impl Plugin for SavesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CurrentGame>().init_resource::<WorldGen>().init_resource::<History>().add_systems(Update, (save_on_request, save_each_season)).add_systems(Last, save_on_exit);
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
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let asked = pressed.read().any(|p| p.0 == Action::Save) || (ctrl && !shift && keys.just_pressed(KeyCode::KeyS));
    if asked && *phase == Phase::Playing {
        save_now(&dir, &mut current, &sim.0, &clock, &mut toast);
    }
}

/// Saves at each new season, and writes an earlier point whenever the history setting's step
/// (season, month or year) changes, then removes the points the setting no longer keeps.
#[allow(clippy::too_many_arguments)]
fn save_each_season(
    ticked: Res<DayTicked>,
    phase: Res<Phase>,
    dir: Res<SaveDir>,
    history: Res<History>,
    mut current: ResMut<CurrentGame>,
    sim: Res<Sim>,
    clock: Res<Clock>,
    mut toast: ResMut<Toast>,
    mut last: Local<Option<(Option<PathBuf>, crate::sim::climate::Season, Option<u32>)>>,
) {
    if !ticked.0 || *phase != Phase::Playing {
        return;
    }
    let day = sim.0.climate.day;
    let season = sim.0.climate.season();
    let period = history.period(day);
    let before = last.take();
    *last = Some((current.path.clone(), season, period));
    // First day seen for this game: nothing to compare with yet.
    let Some((path, old_season, old_period)) = before else { return };
    if path != current.path {
        return;
    }
    let new_point = period.is_some() && old_period.is_some() && period != old_period;
    if (season != old_season || new_point) && save_now(&dir, &mut current, &sim.0, &clock, &mut toast) && new_point {
        let Some(save) = current.path.clone() else { return };
        let point = history_dir(&save).join(format!("day-{day:05}.save"));
        match write_save(&point, &sim.0, clock.into_day / clock.day_seconds(), current.created) {
            Ok(()) => {
                prune(&save, *history, false);
            }
            Err(e) => {
                files::log_line(&files::anonymize(&e));
                toast.text = e;
                toast.timer = 6.0;
            }
        }
    }
    let _ = path;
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
        assert_eq!(file_name("Fern: 2", 0), "Fern_ 2 1970-01-01 00-00.save");
        assert_eq!(file_name("", 0), "Plant 1970-01-01 00-00.save");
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
        // An uncompressed save from 0.0.3 / 0.0.4 still loads.
        let text = read_text(&path).unwrap();
        std::fs::write(dir.join("old.json"), &text).unwrap();
        assert!(read_save(&dir.join("old.json")).is_ok());
        std::fs::remove_file(dir.join("old.json")).unwrap();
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

    /// Days for "year y, day of year doy".
    fn d(y: u32, doy: u32) -> u32 {
        (y - 1) * 365 + doy - crate::sim::climate::START_DOY
    }

    #[test]
    fn history_tiers() {
        // A point at every season start over four years (as Seasons, then years writes them).
        let mut days = Vec::new();
        for y in 1..=4 {
            for doy in [0, 79, 172, 265, 355] {
                if y > 1 || doy >= crate::sim::climate::START_DOY {
                    days.push(d(y, doy));
                }
            }
        }
        let keep = |h: History| -> Vec<u32> {
            let gone = h.to_remove(&days);
            days.iter().copied().filter(|x| !gone.contains(x)).collect()
        };
        let s = keep(History::SeasonsThenYears);
        assert_eq!(s.len(), 8); // year 4: 5 points; years 1-3: one each
        assert!(s.contains(&d(4, 355)) && s.contains(&d(2, 0)));
        assert!(!s.contains(&d(3, 79)));
        assert_eq!(keep(History::Years).len(), 4);
        assert_eq!(keep(History::MonthsNoLimit).len(), days.len());
        assert!(keep(History::LatestOnly).is_empty());
        // The cap drops the oldest first.
        let many: Vec<u32> = (2..=16).map(|y| d(y, 0)).collect();
        let gone = History::Years.to_remove(&many);
        assert_eq!(gone, many[..5].to_vec());
        assert_eq!(point_label(d(3, 100)), "Year 3, Spring (April)");
    }
}
