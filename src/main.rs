// A normal windowed program: no console window opens behind the game. The test commands
// (--help, --sim-days, --smoke-test) still print to the terminal they were started from.
#![cfg_attr(windows, windows_subsystem = "windows")]

use phloem::game::{run, RunMode};
use phloem::sim::biome::Biome;

/// Let a windowed program print to the terminal that started it (when not already piped).
#[cfg(windows)]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(which: u32) -> *mut core::ffi::c_void;
    }
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: plain Win32 calls with constant arguments.
    unsafe {
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        attach_parent_console();
    }
    phloem::files::install_panic_hook();
    let mut mode = RunMode::Play;
    let mut seed: u64 = 0;
    let mut autopilot = false;
    let mut smoke_saves: Option<String> = None;
    let mut biome = Biome::Woodland;
    let mut studio = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--smoke-test" => {
                if !matches!(mode, RunMode::Smoke { .. }) {
                    mode = RunMode::Smoke { shots: None, saves: None, biome: Biome::Woodland };
                }
            }
            "--shots" => {
                let dir = args.get(i + 1).cloned();
                // A missing folder used to give "SMOKE OK" and no pictures: make it, or stop.
                if let Some(d) = &dir {
                    if let Err(e) = std::fs::create_dir_all(d) {
                        eprintln!("phloem: cannot create the --shots folder: {e}");
                        std::process::exit(2);
                    }
                } else {
                    eprintln!("phloem: --shots needs a folder");
                    std::process::exit(2);
                }
                mode = RunMode::Smoke { shots: dir, saves: None, biome: Biome::Woodland };
                i += 1;
            }
            "--biome" => {
                let name = args.get(i + 1).map(|s| s.to_lowercase()).unwrap_or_default();
                match Biome::ALL.iter().find(|b| b.name().to_lowercase() == name) {
                    Some(b) => biome = *b,
                    None => {
                        eprintln!("Unknown biome: {name} (woodland or rainforest)");
                        std::process::exit(2);
                    }
                }
                i += 1;
            }
            "--saves" => {
                smoke_saves = args.get(i + 1).cloned();
                i += 1;
            }
            "--sim-days" => {
                let days = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(365);
                mode = RunMode::Headless { days, autopilot: false, biome: Biome::Woodland };
                i += 1;
            }
            "--autopilot" => autopilot = true,
            "--classic" => phloem::game::paper::start_classic(),
            "--studio" => {
                studio = true;
                if !matches!(mode, RunMode::Smoke { .. }) {
                    mode = RunMode::Studio;
                }
            }
            "--split-cards" => {
                // Write every paper card's plain and blooms-only strips, then stop.
                let Some(dir) = args.get(i + 1) else {
                    eprintln!("phloem: --split-cards needs a folder");
                    std::process::exit(2);
                };
                let p = phloem::game::bloom_split::SplitParams::default();
                match phloem::game::bloom_split::export_all(std::path::Path::new(dir), &p) {
                    Ok(n) => {
                        println!("Split {n} cards into {dir}");
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("phloem: --split-cards: {e}");
                        std::process::exit(1);
                    }
                }
            }
            "--seed" => {
                seed = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0);
                i += 1;
            }
            "--help" | "-h" => {
                println!("phloem [--seed N] [--biome woodland|rainforest] [--smoke-test [--shots DIR] [--saves DIR]] [--sim-days N [--autopilot]]");
                println!("  --biome B      with --smoke-test or --sim-days: start in this biome (default woodland)");
                println!("  --split-cards DIR  write each paper card plain and as blooms only (PNG), then stop");
                println!("  --smoke-test   run hidden off-screen, simulate ~2 years, print a report, exit 0 if healthy");
                println!("  --saves DIR    with --smoke-test: save there on exit; if a game is there, continue it first");
                println!("  --sim-days N   run the simulation only (no window) for N days and print a summary");
                println!("  --autopilot    with --sim-days: the autopilot makes the player's choices");
                println!("  --classic      draw the rainforest neighbours in 3D instead of the paper look");
                println!("  --studio       open directly into Phloem Plant & Environment Studio");
                println!("  --smoke-test --studio [--shots DIR]  test Plant Studio off-screen: every page, a picture of each");
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                phloem::files::log_line(&format!("Unknown argument: {}", phloem::files::anonymize(other)));
            }
        }
        i += 1;
    }
    if studio {
        if let RunMode::Smoke { shots, .. } = &mode {
            mode = RunMode::StudioSmoke { shots: shots.clone() };
        }
    }
    if let RunMode::Headless { autopilot: a, biome: b, .. } = &mut mode {
        *a = autopilot;
        *b = biome;
    }
    if let RunMode::Smoke { saves, biome: b, .. } = &mut mode {
        *saves = smoke_saves;
        *b = biome;
    }
    if seed == 0 {
        seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1);
    }
    std::process::exit(run(mode, seed));
}
