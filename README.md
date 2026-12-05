# Phloem

A cozy-looking plant grand strategy game: you are one plant in a lush woodland edge, and underneath the calm diorama runs a 4X-depth simulation of real plant physiology.

See [VISION.md](VISION.md) for the design, [ROADMAP.md](ROADMAP.md) for milestones and [WORKLOG.md](WORKLOG.md) for what changed.

## Install
Double-click `install.cmd`: it asks only for the install folder, then downloads what it needs, builds the game and makes a desktop shortcut. Details and the manual route: [INSTALL.md](INSTALL.md).

## Updating while you play (dev tool)
The desktop shortcut starts `launch.ps1` in the play folder, not Phloem.exe directly. New builds are never copied over the game you are playing: `tools\stage.ps1` smoke-tests a build and puts it in `staged\` (install.cmd does the same when updating). The next time you start the game, the launcher swaps it in and writes a line to `launcher.log`; saves and settings stay. If the game is still open, the update waits for the next start. On the laptop the play folder is `play\` in the repo (git-ignored); with install.cmd it is the install folder.

## Build and run
- Rust (stable, 2024 edition) and Bevy 0.20.1.
- `cargo run` to play (first build takes 15-20 minutes; later builds about 30 seconds).
- `cargo test --lib` runs the simulation unit tests.
- `phloem --sim-days 730 --seed 5 [--autopilot]` runs the simulation only, no window, and prints a summary every 30 days; `--autopilot` lets the autopilot play.
- `phloem --smoke-test [--shots DIR] [--saves DIR]` runs off-screen for about two simulated years and exits 0 if healthy; with `--shots` it saves screenshots; with `--saves` it saves there on exit, and a second run continues that game.

## Playing
The game opens on the seed choice: three seeds, each with a preview of a season's growth and its tendencies. Pick one, name it if you like, and Plant it. The game then starts paused at the slowest speed, looking at your plant (a green ring and its name mark where it is).

Every control is a button or slider in the HUD with a tooltip that says what it does and its key:
- Top bar: Play (Space), speeds 1-5 (keys 1-5), Home (Home key), Autopilot (P), Save (Ctrl+S), Save as (Ctrl+Shift+S: a named manual save, never deleted for you), Above / Below (G), map views Normal / Light / Water / Nitrogen (Tab, L, M, N), Gaea mode (F2, developer controls for testing), Settings, Guide (F1 or H).
- Left panel: your plant's numbers, the Water / Sugar / Nitrogen meters, and the Stomata and Roots sliders (also `[` `]` and `;` `'`).
- Camera: Q/E or right-drag rotate, wheel zooms, WASD or middle-drag pans, F follows your plant.
- In the world: click a node to wake or pinch its bud, Ctrl+click to prune there; hover leaves, nodes and rivals for details.

Saving: each game (each seed you plant) is one file in `saves` next to Phloem.exe. It saves itself when you close the game, at each new season and when you press Save. On the seed screen, Continue opens the game you played last and Load lists all of them. Each game also keeps earlier points (History in Load); how many is chosen in Settings.

The Guide (F1, H or the Guide button) explains every control, number and idea; it is updated with every version (see AGENTS.md).

The game has no console window. Warnings, errors and crashes go to `phloem.log` next to Phloem.exe (with user and folder names removed); the autopilot setting is kept in `phloem-settings.txt` there.
