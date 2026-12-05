# Phloem

A cozy-looking plant grand strategy game: you are one plant in a lush woodland edge, and underneath the calm diorama runs a 4X-depth simulation of real plant physiology.

See [VISION.md](VISION.md) for the design, [ROADMAP.md](ROADMAP.md) for milestones and [WORKLOG.md](WORKLOG.md) for what changed.

## Install
Double-click `install.cmd`: it asks only for the install folder, then downloads what it needs, builds the game and makes a desktop shortcut. Details and the manual route: [INSTALL.md](INSTALL.md).

## Build and run
- Rust (stable, 2024 edition) and Bevy 0.20.1.
- `cargo run` to play (first build takes 15-20 minutes; later builds about 30 seconds).
- `cargo test --lib` runs the simulation unit tests.
- `phloem --sim-days 730 --seed 5` runs the simulation only, no window, and prints a summary every 30 days.
- `phloem --smoke-test [--shots DIR]` runs off-screen for about two simulated years and exits 0 if healthy; with `--shots` it saves screenshots.

## Controls
- Space: pause. 1-5: speed (speed 3 is about 2 seconds per day).
- Q/E or right-drag: rotate. Wheel: zoom. WASD or middle-drag: pan. F: follow your plant.
- Tab, L, M, N: map modes (light, moisture, nitrogen).
- `[` `]`: stomata. `;` `'`: roots vs shoots. Or drag the sliders.
- Click a node: wake or pinch its bud. Ctrl+click: prune there.
- Hover leaves, nodes and rivals for details. H: hide help.
