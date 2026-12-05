# Phloem: Work log

Newest first. Each entry: date, who, branch, what changed, what was checked.

## Open items for the next session (2026-12-05)
- Franz to play 0.0.1 and give feedback (visuals, feel, pacing, balance).
- Decision pending: faster first install. Options: (1) prebuilt Phloem.exe on GitHub Releases, installer just downloads it (recommended); (2) lighter release settings (drop lto/codegen-units=1); (3) both.
- Gemini: CLI installed at E:\dev\toolchains\gemini-cli, Franz has not logged in yet. Plan: Claude drives Gemini directly (no Linear), Gemini also for image assets.
- Engine: stay on Rust + Bevy; keep all rules in src/sim so a Godot front end stays possible later.
- Laptop desktop shortcut "Phloem" points to target\debug\phloem.exe (dev build).

## 2026-12-05 [Claude], branch 0.0.1: one-click installer
- Added install.cmd / install.ps1: asks only for the install folder (remembered in .install-dir, git-ignored), installs the C++ build tools if missing, downloads Rust into <folder>\tools, builds into <folder>\build, copies Phloem.exe, makes a desktop shortcut. Progress shown as percentages.
- Checked on this laptop: full from-scratch run into a throwaway folder on E: (Rust 1.100.1 downloaded, release build 13m 27s, exit 0); the installed Phloem.exe passed the smoke test (SMOKE OK). Test folder deleted afterwards. Not tested: the build-tools install path (this laptop already has them) and the desktop shortcut (skipped with -NoShortcut so nothing was put on the desktop).

## 2026-12-05 [Claude], branch 0.0.1: install instructions
- Added INSTALL.md (Windows: Build Tools, rustup, drivers, optional CARGO_HOME, clone, `cargo run --release`, checks, updating, troubleshooting) and linked it from README.md.
- Checked: documentation only; no code changed.

## 2026-12-05 [Claude], branch 0.0.1: playable base
- Created the private repo franceleee/Phloem (default branch `itsura`, from the account default) and branch 0.0.1.
- Wrote VISION.md (agreed design: cozy surface, 4X depth, player in detail and rivals in summary, pacing, look and sound, iGPU minimum spec, fair randomness, progression from survival to fungal diplomacy to lineage forks, lush first, biomes later), ROADMAP.md, README.md, this log.
- Engine: Rust 1.100 + Bevy 0.20.1. Build caches on E: (CARGO_HOME=E:\dev\toolchains\cargo-home).
- Simulation (src/sim): climate and sun path; soil grid with 4 strata, noise texture, rocks, nitrogen and organic matter; shared Beer-Lambert light voxel grid; player plant phytomer by phytomer (DNA L-system, phloem sugar flow, xylem path resistance, pipe-model thickening, leaf aging and shedding, roots by functional balance, autumn bud set and storage, winter dormancy, self-pruning, thrift, spring re-leafing); summarized rivals (herb, shrub, tree) on the same rules with seeding and death; fair events (forecast dry spell, heat wave, late frost, storm, aphids, soaking rain; capped damage; autumn store warning).
- Front end (src/game): orthographic isometric camera, diorama slab with strata walls, rocks, grass and fern tufts, day/night sun and sky, seasons, detailed plant mesh with health colours and droop, instanced rivals with season tints and cut-away, HUD (date, ledger, meters, stomata and root sliders, event log, hover info, map-mode legend, help), bud wake/pinch and pruning.
- Gemini CLI 0.72.0 installed at E:\dev\toolchains\gemini-cli for later use (not logged in yet; Claude did all work today at Franz's request).

### Checked
- `cargo build`: OK. `cargo test --lib`: 15 passed.
- `phloem --sim-days 2190 --seed 5` (6 years, hands-off): plant survives, about 2.2 m and 2,200 phytomers, about 400 rivals, 15-22 ms per simulated day.
- `phloem --smoke-test --shots ...` (off-screen window): SMOKE OK, 360 frames, about 2 years simulated, frame time ~37 ms including 2 simulated days per frame. Screenshots looked right (lighting, plant, rivals, light map).
- Not measured: game memory use (tasklist polling failed in the test script). Not tested: real mouse and keyboard play (Franz's part).

### Known issues and next
- Rival crowns stay green in winter (they thin only through leaf turnover); deciduous look to do.
- A hands-off plant plateaus around 2,000-2,500 phytomers; the hard cap is 3,000. Large plants will need mesh LOD.
- Balance numbers are first guesses; tune from play.
