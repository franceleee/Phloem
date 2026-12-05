# Phloem: Work log

Newest first. Each entry: date, who, branch, what changed, what was checked.

## 2026-12-05 [Claude], branch 0.0.3: save and Guide (work in progress, stopped at the usage limit)
Franz asked for: one ongoing save per game that feels like a single save (autosave on close, each season, and a Save button; Continue on the seed screen), Load to pick any earlier game (one file per game in saves\ next to Phloem.exe), and an in-game Guide that grows with the game and is updated with every change.
- Done: the whole simulation can be saved and loaded (serde on every sim struct, Vec3 as [x, y, z], the light field rebuilt instead of saved). Test a_saved_world_continues_exactly: a world saved after 40 days and loaded runs the next 40 days the same as the original. `cargo test --lib`: 24 passed.
- Left: save files, autosave, Save / Continue / Load buttons, rebuilding the scene after loading another world, the Guide (entries in one file, tooltips taken from it, a test that every control has an entry), AGENTS.md rule that every change updates the Guide.

## 2026-12-05 [Claude], branch 0.0.2: first contact
Franz's first play: lost on entering the game, it started running fast, he could not find his seed. He asked for a start paused at the slowest speed, a way to find his plant, Home, autopilot, a seed choice screen with previews and an open species, no console window, the UI approach of his other apps, a Below layer for roots, and no "treasury".
- Seed choice (src/game/choose.rs): three seeds from `World::seed_offers` (own random stream, so the world is the same whatever is picked), previews from `sim::preview::grow_preview` (120 days alone in good weather, drawn as a side view with roots, one scale for all three), `Dna::tendencies` / `summary` in plain words, Reroll, name box (typed straight in, Enter plants). `World::plant_player` swaps in the chosen seed on day 0. `player_species` is gone; `player_name` defaults to "Your plant".
- Start: `Phase` (Choosing / Playing); the clock starts paused at speed 1 at about 8 am.
- Marker (src/game/marker.rs): green ring and name over your plant, constant size on screen, fades when zoomed in close.
- Camera: Home (button and key) glides back to the starting angle and a zoom that fits the plant; any manual camera move stops the glide. F still only follows.
- Below layer (src/game/below.rs): G or the Above / Below buttons. A cut plane just behind your roots, facing the camera (3 degree steps), removes the near half of the ground, walls, grass, rocks and rivals; the soil cross-section shows the four layers (plain, or coloured per layer by the Water / Nitrogen map views); roots drawn from root mass, spread and depth with a DNA-seeded layout that grows steadily. Rivals' roots are not drawn yet.
- Autopilot (src/sim/autopilot.rs): stomata, roots or shoots, waking buds in good light, pinching buds in deep shade, pruning aphid-infested shoots and branches that lost sugar for weeks (every two weeks). Logs only changes, with the reason. Any slider, key or click on the plant turns it off. Saved in phloem-settings.txt next to the exe (not in the smoke test).
- HUD (src/game/ui.rs, widgets.rs): Lalim's colours, type scale and square corners; real buttons (Play, 1-5, Home, Autopilot, Above, Below, map views) lit green when on; tooltip on every control with its key; the help panel and the "[ ] ; '" hint lines are gone; Stored sugar replaces Treasury (also in comments, headless and smoke output).
- No console (src/main.rs `windows_subsystem`; the test commands attach to the starting terminal). src/files.rs: phloem.log (warnings and errors from Bevy, crashes with backtrace, all anonymized: user folder, game folder, user and computer names replaced), phloem.running marker for "the last session ended unexpectedly" in the log at the next start.

### Checked
- `cargo build`: OK, no warnings. `cargo test --lib`: 23 passed (new: autopilot, preview, seed choice/planting, tendencies, roots, anonymizer).
- `phloem --smoke-test --shots` (off-screen, now 1600x900): SMOKE OK, 400 frames, seed screen planted through the Plant button, autopilot on, Below layer shown once. Screenshots checked: seed screen with previews, start view paused with ring and name, Below cross-section with roots, HUD buttons.
- Autopilot against hands-off, 3 years, 6 seeds (5, 7, 11, 23, 31, 42): all plants alive both ways. With autopilot the plants end shorter (1.6-3.3 m against 1.8-4.1 m); stored sugar higher on 3 seeds, lower on 3. A first version pruned almost weekly and starved the plant (7 g stored against 68 g); fixed by pruning every two weeks only clear losers and milder settings.
- Not tested: real mouse and keyboard play of the new screens (Franz's part); that the console stays hidden when started by double-click (the build is a windowed program; the test commands still printed through pipes); a real crash writing to phloem.log.

### Known issues and next
- Rivals have no roots drawn in Below.
- The autopilot plays safe; its plants grow less tall than hands-off ones.
- The toast messages after waking, pinching or pruning a bud are still shown (Franz's other apps show no message for the player's own actions); not changed in this task.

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
