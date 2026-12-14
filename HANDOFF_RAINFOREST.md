# Phloem handoff: rainforest follow-ups (2026-12-05, [Claude])

## Closed 2026-12-14 ([Claude])
Items 5 (dry-season balance) and 6 (art backlog) are closed before Franz's plant classification rework; revisit only if they still apply after it. Item 4's last part (a screenshot that fails to write still gives SMOKE OK) stays open. See WORKLOG.md, 2026-12-14.

Branch 0.0.14, game version 0.0.15 (Cargo.toml). Nothing player-visible changed in this pass, so the version stays 0.0.15.

## Update 2026-12-05, branch 0.0.15, version 0.0.16 ([Claude])
Done: items 1 (bare trunks), 2 (floating log) and art item 4 (rainforest crowns). Rainforest trees are now mostly dipterocarps (four crown styles, buttressed trunks), about 1 species in 6 a palm; the bare trunks were proven to be snags, which now stand 60 days in the rainforest and are bleached pale; crowns are double-sided so palm fronds no longer vanish; storm logs lie on the ground. Details in WORKLOG.md. Still open: items 3 (dry-season brown), 4 (smoke test with a missing --shots folder), 5 (balance), item 1 step 3 (why rainforest trees die about twice as often) and the ART_HANDOFF backlog. Possible next art step: rainforest trees reach only 14 m (the tree form's max height in src/sim/rival.rs); real dipterocarps reach 45 to 60 m. Raising it changes shading and balance, so it needs Franz's decision.

## State before 0.0.16
- 0.0.15 (commit b147a42) is the rainforest biome: own climate with one dry season a year, aestivation (dry-season rest), drought-deciduous plants, own soil, own neighbour species, own events, Place buttons on the seed screen, Gaea switch. Details in WORKLOG.md (entry "rainforest biome basics").
- This pass: a fixes-and-art pass was planned (smoke test fails loudly on a missing --shots folder, rainforest bare trunks, stronger dry-season brown zoomed out, a balance proposal, the art backlog). Franz stopped it after about 2 minutes, then asked for the edits in progress to be completed and a handoff.

## What was done in this pass
- The stopped session had changed only two files, and only by adding temporary `#[ignore]` probe tests (`mod probe_tmp` in src/game/rival_render.rs and src/sim/world.rs). No fix had been started. I ran both probes once, kept the numbers (below), saved the probe code to workspace\probes\probe_tmp.diff (git-ignored, laptop only) and reverted both files. No game code changed.
- Workflow.md: note to create the --shots folder before a smoke run (a missing folder still gives SMOKE OK with no pictures).
- This handoff file and a WORKLOG entry.

## Check results (this pass, laptop, PowerShell, CARGO_HOME=E:\dev\toolchains\cargo-home)
- `cargo build`: finished in 24 s, no warnings.
- `cargo test --lib`: 55 passed, 0 failed.
- Woodland smoke run 1 (`--smoke-test --shots --saves`): SMOKE OK, exit 0. Day 666, year 3, winter; plant alive, 3.23 m, 1,785 phytomers, 1,123 leaves, 373.8 g stored sugar; 395 rivals; 1 manual save. 18 screenshots.
- Woodland smoke run 2 (`--saves`, same folder): SMOKE OK, exit 0. Continued the save: day 1400, year 5; plant alive, 3.31 m, 1,821 phytomers, 439.6 g stored sugar; 2 manual saves.
- Rainforest smoke run (`--biome rainforest --seed 7 --shots`): SMOKE OK, exit 0. 420 frames in 16.1 s, 41.8 ms average, 82.0 ms p95 (includes 2 simulated days per frame). Day 666, year 3, wet season; plant alive, 4.47 m, 911 phytomers, 861 leaves, only 0.28 g stored sugar; 336 rivals. 15 screenshots.
- Screenshots looked at: rf4_dry_season_plot and rf6_wet_season_plot. Pictures are in workspace\smoke-20261205 (laptop only).
- Probe 1, mesh sizes: every crown and trunk mesh is about unit size (crowns within about -1.9..1.2, trunks -0.5..0.8 in height). The meshes are not the cause of the bare trunks.
- Probe 2, 700 days, seed 7, counts of trees:

| | Rainforest | Woodland |
|---|---|---|
| Trees alive | 91 to 161 | 119 to 203 |
| Deciduous trees | 0 to 2 | 79 to 123 |
| Thin evergreens (foliage under 0.1) | up to 14 (dry season, day 200) | 0 |
| Snags standing (tall deaths in last 240 days) | up to 30 (day 300) | up to 37 (day 550) |
| Tall deaths by day 650 | 95 | 52 |

## Open items, with exact next steps

### 1. Rainforest bare trunks (done in 0.0.16, except step 3)
What it looks like: in both wet and dry season the rainforest plot shows many dark trunks with no crown, many leaning slightly.
Most likely cause (from the probe and the code, not yet proven): they are snags. A dead tree stands as a bare snag for 240 days (`SNAG_DAYS`, src/game/rival_render.rs line 115) and leans 0.06 to 0.14 rad, which matches the slight lean. The rainforest has almost twice the tall deaths of the woodland, so about 30 snags stand among 90 to 130 live trees. Drought-deciduous trees are not the cause (only 0 to 2 in the rainforest).
Next steps:
1. Prove it: in a rainforest smoke shot, colour snags a loud test colour (or skip drawing them) and see whether the bare trunks go.
2. If they are snags: make snags rot faster in the rainforest (for example 60 days there, 240 in the woodland; real tropical wood decays fast), and/or give snags a paler grey so they read as dead wood, not bare live trees.
3. Separately check why rainforest trees die so often (95 tall deaths in 650 days against 52): neighbour mortality in src/sim/rival.rs and the rainforest species table in src/sim/biome.rs.
4. Second, smaller cause: evergreen crowns thin to under 0.1 foliage in the dry season (up to 14 trees). Evergreen crown width uses `(lai / 3).clamp(0.35, 1.0).sqrt()` (rival_render.rs `transforms`), so they shrink but should not vanish.

### 2. Floating log bug (fixed in 0.0.16)
A tree that dies in a storm is laid flat, but its log can float metres up in the air (seen top right in rf4_dry_season_plot). Cause in rival_render.rs, `sync_rivals`, the snag block (about line 328): the log is lifted by `t.scale.x * 0.8`, meant as the trunk radius. Branching trunks are scaled evenly by the whole bole height (`Vec3::splat(trunk_h)`), so `scale.x` is several metres. Fix: lift by the real trunk radius (for example `0.03 + 0.022 * height` as in `transforms`, or `t.scale.x * 0.03` for evenly scaled trunks), and add a test that a storm log lies within about 0.5 m of the ground.

### 1b. Why rainforest trees die (probe, 2026-12-09, seed 7, 700 days, weather events off, trees over 3 m)
Woodland 21 deaths, rainforest 19: the "about twice as often" gap did not show with this count. Rainforest deaths are carbon starvation (reserve 0, health falling, big leaf area, warm all year so upkeep is high), not drought (1) or deep shade (1). Probe code: workspace\probes\probe_deaths_0.0.18.rs.txt (laptop and desktop, git-ignored). No code changed.

### 3. Dry-season brown zoomed out (done in 0.0.18; checked in the new rf4b_late_dry_plot shot: floor, crowns and tufts read clearly brown)
The dry-season tint is subtle when zoomed out. Where it is made:
- Ground: src/game/scene.rs line 504 to 505: `dry = (dry_look * (0.55 + 0.45 * (1 - shade)) + dryness(moist) * 0.5).min(1.0)`, then `mix(f, RF_DRY_FLOOR, dry * 0.8)`.
- How fast it builds: `rf_dry_look` (scene.rs line 424): full after half the dry season (`season_progress * 2`).
- Tufts: scene.rs line 838: `rf_dry_look * 0.7` toward `RF_DRY_TUFTS`.
- Evergreen crowns: rival_render.rs line 271: `mix(col, LEAF_DRY, 0.15 + 0.15 * t)`.
- Colours: src/game/palette.rs `RF_DRY_FLOOR (0.50, 0.40, 0.26)`, `RF_DRY_TUFTS (0.52, 0.50, 0.30)`, `RF_DRY_CROWN (0.70, 0.56, 0.26)`, `LEAF_DRY (0.47, 0.49, 0.37)`.
Suggested first try: floor mix `dry * 0.8` to `dry * 0.95`; the shade term `0.55 + 0.45` to `0.75 + 0.25`; tufts `0.7` to `0.9`; evergreen crowns `0.15 + 0.15 * t` to `0.25 + 0.25 * t`. Then compare rf4_dry_season_plot with rf6_wet_season_plot. Colours only from palette.rs.

### 4. Smoke test with a missing --shots folder (fixed in 0.0.18 for the folder; a screenshot that fails to write is still not detected)
Still says SMOKE OK and takes no pictures. Workaround written into Workflow.md: create the folder first. Fix: in src/game/smoke.rs, where the shot folder is used (line 64 and line 203), or in src/main.rs where `--shots` is read (line 48), either create the folder or stop with an error and a non-zero exit, and fail the run if a screenshot did not get written.

### 5. Balance proposal for a harder dry season (proposal only, nothing changed)
Today the player's plant lived in all 6 three-year runs (seeds 1 to 3, with and without autopilot). Evergreen water fell to 19 to 35%; drought-deciduous plants lived on 30 to 40 g of sugar. Numbers today and a proposed first step:

| Number | File | Now | Proposed |
|---|---|---|---|
| Dry-season rain chance | src/sim/biome.rs line 216 `rain_chance` | 0.07 | 0.04 |
| Dry-season rain amount | biome.rs line 216 `rain_mm` | 0.5 to 5.0 mm | 0.3 to 3.0 mm |
| Dry-season extra heat | biome.rs line 216 `temp_rise` | 2.5 C | 3.5 C |
| Dry-season air humidity | biome.rs line 216 `humidity_base` | 0.3 | 0.22 |
| Upkeep while resting | src/sim/physiology.rs line 58 `AESTIVATION_SLOWDOWN` | 0.6 (upkeep times 0.6) | 0.7 |
| Dry season length | biome.rs line 200 `RF_DRY_DAYS` | 90 days | keep |

Goal to test against: with `--sim-days 1095 --biome rainforest`, seeds 1 to 6, hands-off, the plant should come out of a dry season low on sugar in most runs and die in about 1 run in 6; with autopilot it should live in all. Change one number at a time. Note the rainforest smoke run already ended with only 0.28 g stored sugar (wet season, year 3), so the margin may be smaller than the 3-year runs suggested; check before making it harder.

### 6. Art backlog order (not started)
ART_HANDOFF.md has the full backlog. Suggested order for the rainforest: (1) bare trunks / snags, item 1 above; (2) floating log, item 2; (3) dry-season brown, item 3; (4) rainforest crowns (done in 0.0.16): almost every rainforest tree is evergreen and so drawn as a palm (crown kind 1), and the emergent giant crown (kind 0) is only used for the 0 to 2 deciduous trees, so the canopy reads as a palm grove; choose the rainforest crown by size or species instead of by leaf habit; (5) the remaining ART_HANDOFF backlog items in their listed order.

## Tunable numbers and where they are
- Snag time: `SNAG_DAYS` 240, src/game/rival_render.rs line 115. Snag lean 0.06 to 0.14 rad, line 326.
- Bare crown threshold: `BARE_BELOW` 0.06, rival_render.rs line 132.
- Dry season start and length: `RF_DRY_START` 200, `RF_DRY_DAYS` 90, src/sim/biome.rs lines 199 to 200; dry-season weather line 216; store warnings 40, 25 and 10 days before, line 218.
- Aestivation upkeep: `AESTIVATION_SLOWDOWN` 0.6, src/sim/physiology.rs line 58.
- Dry-season look: src/game/scene.rs lines 424 to 427, 504 to 505, 564, 838; colours in src/game/palette.rs lines 17 and 56 to 60.

## Known issues and unverified things
- Bare trunks being snags is a likely explanation, not a proven one.
- Floating storm log: cause read from the code, not tested.
- The balance proposal is untested.
- Smoke runs are not exactly repeatable (frame timing), so numbers differ run to run.
- Not played with mouse and keyboard (Franz's part).
- Only rf4 and rf6 screenshots were looked at in this pass.
- Probe code is only on the laptop (workspace\probes\probe_tmp.diff).
