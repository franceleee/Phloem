//! Files the game keeps next to Phloem.exe: the log (phloem.log), the settings
//! (phloem-settings.txt) and a marker that tells the next start whether this session ended
//! normally. Everything written to the log goes through `anonymize` first, so it never
//! holds the user's name, computer name or folder names.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

const LOG_FILE: &str = "phloem.log";
const SETTINGS_FILE: &str = "phloem-settings.txt";
const RUNNING_FILE: &str = "phloem.running";
/// The log starts fresh when it grows past this.
const LOG_MAX_BYTES: u64 = 1_000_000;

/// The folder Phloem.exe is in.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.to_path_buf())
}

/// The `plants/` folder next to Phloem.exe where custom Plant Studio designs live,
/// falling back to `./plants` in the working directory for dev/cargo runs.
pub fn plants_dir() -> Option<PathBuf> {
    if let Some(d) = exe_dir().map(|d| d.join("plants")) {
        if d.is_dir() {
            return Some(d);
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let local = cwd.join("plants");
        if local.is_dir() {
            return Some(local);
        }
    }
    exe_dir().map(|d| d.join("plants"))
}

fn path(name: &str) -> Option<PathBuf> {
    exe_dir().map(|d| d.join(name))
}

/// Replace private names (user folder, game folder, user name, computer name) with placeholders.
pub fn anonymize(text: &str) -> String {
    let mut needles: Vec<(String, &str)> = Vec::new();
    if let Some(d) = exe_dir() {
        needles.push((d.to_string_lossy().to_string(), "<game folder>"));
    }
    for (var, label) in [("USERPROFILE", "<user folder>"), ("USERNAME", "<user>"), ("COMPUTERNAME", "<computer>")] {
        if let Ok(v) = std::env::var(var) {
            needles.push((v, label));
        }
    }
    let mut out = text.to_string();
    for (needle, label) in needles {
        if needle.len() < 3 {
            continue;
        }
        for form in [needle.clone(), needle.replace('\\', "/")] {
            out = replace_ignore_case(&out, &form, label);
        }
    }
    out
}

fn replace_ignore_case(hay: &str, needle: &str, with: &str) -> String {
    let lower_hay = hay.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(hay.len());
    let mut last = 0;
    let mut from = 0;
    while let Some(pos) = lower_hay[from..].find(&lower_needle) {
        let start = from + pos;
        out.push_str(&hay[last..start]);
        out.push_str(with);
        last = start + needle.len();
        from = last;
    }
    out.push_str(&hay[last..]);
    out
}

/// A writer for the log file that anonymizes everything written through it.
pub struct LogWriter {
    file: fs::File,
}

impl LogWriter {
    pub fn open() -> Option<Self> {
        let p = path(LOG_FILE)?;
        if fs::metadata(&p).map(|m| m.len() > LOG_MAX_BYTES).unwrap_or(false) {
            let _ = fs::remove_file(&p); // too big: start fresh (the old text is only a log)
        }
        let file = OpenOptions::new().create(true).append(true).open(p).ok()?;
        Some(Self { file })
    }
}

impl Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let text = anonymize(&String::from_utf8_lossy(buf));
        self.file.write_all(text.as_bytes())?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// Append one line to phloem.log. Returns false if the log could not be written.
pub fn log_line(text: &str) -> bool {
    let Some(mut w) = LogWriter::open() else { return false };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    writeln!(w, "[{stamp}] {text}").is_ok()
}

/// Write panics (crashes) to phloem.log as well as to the usual place.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let mut text = format!("CRASH: {info}");
        let bt = std::backtrace::Backtrace::force_capture();
        text.push_str(&format!("\n{bt}"));
        log_line(&text);
        previous(info);
    }));
}

/// Start of a played session. Returns true if the previous session did not end normally.
/// Errors are written to the log; they never stop the game.
pub fn begin_session() -> bool {
    let Some(p) = path(RUNNING_FILE) else { return false };
    let crashed = p.exists();
    if let Err(e) = fs::write(&p, b"running") {
        log_line(&format!("Could not write the session marker: {e}"));
    }
    log_line(&format!("Session started (Phloem {}).", env!("CARGO_PKG_VERSION")));
    crashed
}

/// Normal end of a played session.
pub fn end_session() {
    if let Some(p) = path(RUNNING_FILE) {
        if let Err(e) = fs::remove_file(&p) {
            log_line(&format!("Could not remove the session marker: {e}"));
        }
    }
    log_line("Session ended normally.");
}

/// Saved settings. Only what the player expects to be remembered.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub autopilot: bool,
    /// How many earlier points each game keeps (a key from the game's save-history choices;
    /// empty: the default).
    pub history: String,
    pub sound_muted: bool,
    pub sound_volume: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self { autopilot: false, history: String::new(), sound_muted: false, sound_volume: 60 }
    }
}

pub fn load_settings() -> Settings {
    let mut s = Settings::default();
    let Some(p) = path(SETTINGS_FILE) else { return s };
    let Ok(text) = fs::read_to_string(&p) else { return s }; // no file yet: defaults
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "autopilot" => s.autopilot = v.trim() == "on",
                "history" => s.history = v.trim().to_string(),
                "sound_muted" => s.sound_muted = v.trim() == "on",
                "sound_volume" => {
                    if let Ok(vol) = v.trim().parse::<u8>() {
                        s.sound_volume = vol.min(100);
                    }
                }
                _ => {}
            }
        }
    }
    s
}

pub fn save_settings(s: &Settings) -> Result<(), String> {
    let p = path(SETTINGS_FILE).ok_or("the game folder could not be found")?;
    let text = format!(
        "autopilot={}\nhistory={}\nsound_muted={}\nsound_volume={}\n",
        if s.autopilot { "on" } else { "off" },
        s.history,
        if s.sound_muted { "on" } else { "off" },
        s.sound_volume,
    );
    fs::write(&p, text).map_err(|e| {
        let msg = format!("Could not save the settings: {e}");
        log_line(&msg);
        msg
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_ignoring_case() {
        assert_eq!(replace_ignore_case("C:\\Users\\Bob\\x", "c:\\users\\bob", "<u>"), "<u>\\x");
        assert_eq!(replace_ignore_case("abc", "zz", "<u>"), "abc");
    }

    #[test]
    fn anonymize_hides_the_user_folder() {
        if let Ok(home) = std::env::var("USERPROFILE") {
            let out = anonymize(&format!("panic at {home}\\x.rs"));
            assert!(!out.to_ascii_lowercase().contains(&home.to_ascii_lowercase()), "{out}");
        }
    }
}
