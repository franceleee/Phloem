# Phloem: Work log

Newer entries first. Each entry: date, who, branch, what changed, what was checked.

## 2026-12-16 [Antigravity], branch 0.0.65 (version 0.0.65): Procedural paper-craft leaf system + Cinchona practice model (GLB trunk + paper-craft leaves)
Shell: PowerShell in E:\dev\ai_clones\Phloem\workspace\agy-0.0.65 (branch 0.0.65 from origin/0.0.64 2b51fe8 with origin/main 7e2081d fast-forwarded), CARGO_HOME=E:\dev\toolchains\cargo-home, CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target.
- **Shared procedural paper-craft leaf system (`src/game/paper_leaf.rs`, `src/game/plant_render.rs`, `src/game/flora_mesh.rs`, `src/game/flora_render.rs`, `src/game/custom_tex.rs`)**:
  - Built a single procedural paper-craft heightfield (`sample_paper_leaf`: raised tapered midrib strip, 7-8 pairs of arched pinnate lateral veins with crisp micro-shadow grooves, inter-vein paper-fold facets, and multi-angle handmade paper fiber grain) that generates a shared neutral albedo + linear mipmapped tangent-space normal map (`build_shared_paper_leaf_textures`) once at startup.
  - Applied a dry matte paper finish (`PAPER_LEAF_ROUGHNESS = 0.94`, `PAPER_LEAF_REFLECTANCE = 0.14`), tangent-space `Mesh::ATTRIBUTE_TANGENT` attributes, and normal maps across every leaf renderer: player `leaf_blade` & `card_leaf`, neighbour `unskinned_foliage` & `SpeciesSkin::leaf_mats`, and custom Plant Studio textures (`normal_map_from_rgba` automatically derives vein/fold + paper-fiber normal maps from any `OrganCard` or imported `leaf.png` with zero manual work).
  - Upgraded `leaf_blade` outline from 7 to 11 smooth steps with a fuller ovate-acuminate curve, updated `flora_mesh::add_unskinned_leaf` to 7 steps with aligned V coordinates and tangents, and upgraded `custom_tex::generate_leaf_png` to use the same paper-craft heightfield and silhouette.
- **Rendered Cinchona trunk GLB + procedural paper-craft leaves practice model (`src/game/glb_trunk.rs`, `src/sim/custom.rs`, `src/files.rs`, `plants/cinchona_practice/`)**:
  - Added optional `#[serde(default)] pub trunk_model: Option<String>` to `SurfaceStyle` (backward-compatible with all saves and `plant.json` files).
  - Implemented pure-Rust glTF 2.0 `.glb` loader (`glb_trunk::load_trunk_glb`) that loads `plants/<id>/trunk.glb`, automatically detects and strips artificial circular dirt/rock pedestals (`strip_pedestal_base`) so the real flared root collar emerges cleanly out of the diorama soil, normalizes height to `1.0`, extracts embedded base-color & normal textures, and automatically extracts ~88 outer/upper crown twig anchors (`TwigAnchor`) where `plant_render::build_trunk_model_leaves` places opposite/decussate clusters of procedural paper-craft leaves (hiding procedural stem tubes while the GLB trunk is active).
  - Wired `plants/cinchona_practice/plant.json` + `trunk.glb` (from `E:\comfyui\plants\cinchona hero leafless.jpeg_00001.glb`) as the playable/Studio `Cinchona practice` model.
  - Added `./plants` working-directory fallback to `files::plants_dir()` when `exe_dir()/plants` does not exist so dev/cargo runs load custom plants reliably.
- **Gaea mode quick-grow (`src/sim/gaea.rs`, `src/game/gaea.rs`, `src/game/widgets.rs`)**: added `World::gaea_grow_days(days)` and **Grow 1 year** / **Grow 3 years** buttons under Gaea mode (`F2`) → Your plant to jump any planted seedling straight to a healthy mature tree in one click.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`, `src/game/smoke.rs`)**: bumped to `0.0.65`, updated `gaea` and `whats_new`, and added `s1e_cinchona_practice` to `--smoke-test --studio`.
### Checked
- `cargo build`: 0 warnings, 0 errors.
- `cargo test --lib`: 220 passed, 0 failed, 1 ignored (including 4 new tests: `paper_leaf::tests::shared_paper_leaf_builds_albedo_and_linear_normal_with_vein_relief`, `paper_leaf::tests::normal_map_from_rgba_handles_transparent_borders_cleanly`, `glb_trunk::tests::cinchona_practice_trunk_glb_loads_normalizes_and_finds_twigs`, and `sim::gaea::tests::gaea_grow_days_produces_a_healthy_mature_plant_in_one_call`).
- `--smoke-test --studio --shots`, `--smoke-test --shots --saves` (Pass 1), and `--smoke-test --saves` (Pass 2, Continue): all exited 0.
- Visual check (Rule 5): inspected `s1e_cinchona_practice.png`, `s3a_look_leaves.png`, `1_seedling_close.png`, and `2_plant_summer.png` — caught and fixed `files::plants_dir()` missing repo `plants/` in dev builds; verified `Cinchona practice` renders grounded on the diorama floor with procedural paper-craft leaves clustered cleanly on the GLB trunk's twigs and crisp raised veins on gameplay leaves.
- Not checked: live mouse play in a real window.

## 2026-12-15 [Claude], branch 0.0.64 (version 0.0.64): leaves age and fall as in life, in the game and the Studio preview
Shell: Git Bash through Claude Code's REPL, in E:\dev\ai_clones\Phloem\workspace\claude-studio (branch 0.0.64 from 0.0.63 829c070), CARGO_HOME=E:\dev\toolchains\cargo-home, CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target.
- Franz: the Studio preview showed every leaf a plant ever made (palms with fronds all down the trunk, branching plants full to the ground, rosettes as blobs). The preview already runs the game's own rules; the rules kept too many leaves, so the fix is in the simulation and shows in both.
- Probe first (preview, rainforest): Mauritia at 1 year had 84 small fronds spread evenly down a 4.5 m trunk; Alocasia about 900 leaves, 90% under a tenth of its best leaf's light; Licuala at its height ceiling stopped making fronds and fell to 5 (a game bug: a palm at full height went bare).
- Self-shading leaf fall (plant.rs SHADE_SHED_SHARE 0.1; Ackerly 1999, Hikosaka 2005): a leaf under a tenth of the light of the plant's best-lit leaf loses 0.03 health a day and falls in about five weeks; re-leafing skips such spots.
- Palms (single crown): keep their newest leaf life / PALM_FROND_DAYS (30, Tomlinson 1990) fronds, 11 for 336 days (Mauritia has 8 to 20 in the wild); older ones age out. Fronds grow from 1x to PALM_FROND_SCALE (6x) the leaf-size gene over the first crown's worth of fronds, open 6x more slowly on 6x longer internodes, so leaf area added a day and trunk pace stay as before. At the height ceiling new internodes shrink to 2 mm, so the crown keeps turning over while the trunk all but stops.
- Rosettes: the same rule per frond (a basal shoot with its leaflets), keeping twice as many, leaves up to ROSETTE_FROND_SCALE (3x). Tried and dropped: 6x leaves (rosettes in deep shade, seed 2, fell to 0 to 1 leaves), and slowing rosette shoots like palms (starved Alocasia and Calathea).
- Leaf start cost: new_cost and re-leafing now pay for the scaled leaf (advisor review found the first 15% was charged at 1x).
- Dead-frond skirt: PlantBody::dead_fronds_hang (serde default false; Licuala grandis true, NTBG: old dry leaves stay on the trunk). Once old enough to flower, a frond that dies of age stays as Phytomer::dead_frond (serde default), drawn brown and hanging; at most skirt_fronds (half the crown) hang, older ones fall; storms tear them off; hover says so and Ctrl+click cuts one. Studio Structure page: Dead fronds (Fall clean / Hang as a skirt) for single crowns, greyed with the reason for others.
- Leaf hover says when a leaf is on its way out and why (oldest frond, past leaf life, or shaded by its own plant).
- Same-kind fix found by a failing test: caterpillars and snails counted the rest of a leaf they withered as eaten, so they could take more than their daily share; the rest now goes to litter.
- Guide: Leaves (new body), Growth forms, Plant Studio; What's new 0.0.64. Studio smoke test also shoots s1c_palm_skirt_2y (Licuala at 2 years; fails with no skirt) and s1d_rosette_1y.
- New tests: palms keep their fronds in the crown and keep making them at full height; only palms that keep dead fronds show a short skirt; rosettes and trees let old and shaded leaves go.
### Checked
- cargo build: 0 warnings. cargo test --lib: 216 passed, 0 failed, 1 ignored.
- Preview (rainforest): Mauritia 12 to 13 fronds, all in the top fifth from 2 years on; Licuala 12 to 13 fronds at 1 to 4 years plus 5 hanging; Alocasia 30 to 330 leaves (900 before); Hura and mango 10 to 20% fewer leaves, mostly low ones.
- Game, 3 years, seeds 1 to 3, rainforest: Mauritia and Socratea 3 of 3 alive at 13.5 to 14.6 m with 300+ g stored in most runs (before: Mauritia 2 of 3 died, 4 to 6 m); Licuala 11 to 12 fronds (before 5); Alocasia, Calathea, Nephrolepis alive with leaves in all runs (before, Nephrolepis seed 2 died). Earlier run with trees in both biomes: Hura and mango as before. Palms now grow faster than before (they used to starve). Probe code in workspace\probes.
- --smoke-test --studio --shots: SMOKE OK; pictures looked at: Licuala at 2 years with a crown and a brown skirt; Alocasia at 1 year as a crown on a short stem. --smoke-test --shots (woodland), --saves twice, --biome rainforest --shots: SMOKE OK (run before the last balance changes; rerun below).
- Still wrong, next change (0.0.65): a young palm (Socratea at 6 months) has its few big fronds spread down a 2.8 m trunk, because its trunk rises metres a year; a real young palm has no trunk until its stem is wide (establishment growth). Trunks are also pencil thin.
- Seen, not from this change: the rainforest close-up shot rf5 has the camera inside a neighbour's leaves (same in 0.0.61's shots).
- Not checked: mouse play in a real window.

## 2026-12-14 [Claude], branch 0.0.63: root nodules shelved, not deleted
Shell: Git Bash through Claude Code's REPL, in E:\dev\ai_clones\Phloem\workspace\claude-studio.
- Correction (Franz: "I said shelve them"): the earlier 0.0.63 commit deleted the nodule code. It is back as in 0.0.62 (Plant::nodules and nodule_growth, NODULE_GROW_DAYS, NODULE_C_PER_N, the daily nodule step, NutrientFlags::fixes_nitrogen, its 2 tests), switched off like the other shelved feeding: no species fixes nitrogen, no Nodules button, no Guide entry, and a loaded save has nodules turned off. ROADMAP.md and src/sim/agents.md say shelved, code kept.
### Checked
- cargo build: 0 warnings. cargo test --lib: 213 passed, 0 failed, 1 ignored.
- --smoke-test --studio --shots, --shots --saves (woodland) then --saves again, --biome rainforest --shots: SMOKE OK all; plant panel picture looked at (no Nodules button).

## 2026-12-14 [Claude], branch 0.0.63: why GitHub kept showing conflicts, and the fix
Shell: Git Bash through Claude Code's REPL, in E:\dev\ai_clones\Phloem\workspace\claude-studio.
- Cause: numbered branches were started side by side from an older main, and every version changes the same lines (Cargo version, WORKLOG top, What's new), so each merge into main conflicted. Main on GitHub had also merged 0.0.61 and 0.0.62 its own way (Cargo.toml there reads 0.0.60) plus Franz's plants/custom_plant_1, so 0.0.63 conflicted with it.
- Fix: merged origin/main into 0.0.63 keeping 0.0.63's side; the only change it brought is plants/custom_plant_1. Main is now an ancestor of 0.0.63, so main takes it as a fast-forward with no conflicts. Workflow.md and AGENTS.md now say to start from the newest numbered branch and merge origin/main in before pushing; .gitattributes marks WORKLOG.md merge=union.
- Checked: git merge-base says origin/main is an ancestor of 0.0.63; the tree differs from the earlier 0.0.63 only by plants/custom_plant_1 (its plant.json is a single-crown fibrous design with soil feeding, which loads as before).

## 2026-12-14 [Claude], branch 0.0.63 (version 0.0.63): 0.0.61 and 0.0.62 merged; root nodules removed; special feeding shelved
Shell: Git Bash through Claude Code's REPL on Franz's desktop PC, in E:\dev\ai_clones\Phloem\workspace\claude-studio (branch 0.0.63 from 0.0.62 c2fce42, with 0.0.61 dcaa0c7 merged in), CARGO_HOME=E:\dev\toolchains\cargo-home, CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target.
- Merge: 0.0.62 had been branched from main 0.0.60, so it lacked the 0.0.61 Plant Studio rebuild. Both are now in 0.0.63 (conflicts only in the version, WORKLOG and the What's new entry).
- Root nodules taken out of the game (Franz: shelve nitrogen fixers): the Nodules button, Action::Nodules, the nodule step and fields on Plant, NutrientFlags::fixes_nitrogen, the Guide entry and the two nodule tests are gone. Old saves still load (serde ignores the old fields).
- Special feeding shelved (Franz: carnivorous, parasitic and epiphyte plants are left out on purpose): Plant::true_nutrients returns all flags off, CustomPlant::normalize clears them, the Studio Feeding switches (Action::StudioToggleFeeding) and the Guide entries Carnivorous traps and Root parasitism are removed, Asplenium nidus feeds from the soil, the ledger's traps section, the feeding word on the start screen and neighbour card are gone. A save with feeding on is set right on load (player, neighbours, seed bank) with one log line. The simulation code in lifestyles.rs stays, unused.
- Docs: AGENTS.md, src/sim/agents.md, SPECIES_WORKFLOW.md say the flags are shelved; ROADMAP.md has a Shelved section with the last nodule design. Guide: growth_forms, choose_seed, plant_studio updated; What's new 0.0.63.
### Checked
- cargo build: 0 warnings. cargo test --lib: 211 passed, 0 failed, 1 ignored (213 before, less the 2 nodule tests).
- --smoke-test --studio --shots: SMOKE OK (12 pictures; Structure page looked at: no feeding section). --smoke-test --shots --saves (woodland) then --saves again (Continue): SMOKE OK both; plant panel looked at (no Nodules button, Ants and Shed row intact); start screen looked at (Structure line without feeding, version 0.0.63). --smoke-test --biome rainforest --shots: SMOKE OK.
- Not checked: mouse play in a real window.

## 2026-12-14 [Claude], branch 0.0.62 (version 0.0.62): caterpillars, snails that keep apart, traps/parasitism/nodules only for the species that have them, nodules rebalanced
Shell: Git Bash through Claude Code's REPL on Franz's desktop PC, in E:\dev\ai_clones\Phloem\workspace\claude-critters (worktree from origin/main e80ca59), CARGO_HOME=E:\dev\toolchains\cargo-home, CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target. 0.0.61 is another session's (Plant Studio), so this is 0.0.62.
- Caterpillars (Gemini's 0.0.22 design from workspace\probes\gemini-0.0.22-caterpillars-uncommitted.patch, finished; only its caterpillar part, not the unused hooks): new event HazardKind::Caterpillars in every biome's pest window (woodland from day 100). Only forecast for a plant taller than 60 cm (world::CATERPILLAR_HEIGHT; Hazards::roll takes a `crown` flag). Plant::canopy_leaves (upper 45% of the plant, at least 35 cm up, sunniest first) and Plant::graze_canopy: at most 3% of leaf area a day, never the last leaf, Defence and the Ant pact put them off as for snails; they move on once 75% of a leaf is gone (CATERPILLARS_MOVE_ON). New saved field Leaf::chewed (#[serde(default)]); chewed parts never grow back. Log lines at hatch and when they leave. HazardKind::is_pest() replaces the repeated Aphids|Grazers matches (Pests switch, autopilot Defence). Gaea Weather tomorrow has Caterpillars; milestone "came through its first caterpillars".
- Drawn: plant_render::chew_keep cuts wide ragged bays with a toothed floor in from one side of the leaf, then the other (different from the snails' round notches); leaf_keep combines bites and chewing for the blade and card leaves. critters.rs: 3D caterpillars (green segments, pale flank stripe, dark back spots, brown head with jaws, prolegs, tail horn), on the leaves the simulation is eating, at what is left of the blade, inching; count from strength and put-off; gone in the last 8% of the visit. Palette CATERPILLAR*.
- Snails sharing a leaf no longer sit on the same spot (alternate sides, then places along the leaf).
- Birds: fruit perches are marked; the smoke test prints when a bird lands at your ripe fruit.
- Traps, root parasitism and root nodules (Franz): only species that really are carnivorous, parasitic or nitrogen-fixing have them. Traps and Parasite buttons removed (actions gone); NutrientFlags::fixes_nitrogen (new, serde default); Nodules shows only for nitrogen fixers (none of the playable species is one yet). Plant::true_nutrients and World::keep_true_nutrients set an older save right and log what the plant lost and why. Rival::is_parasite is now only the parasitic species flag (before, any neighbour with thin, far-reaching roots leeched).
- Root nodules rebalanced (Franz: "sounds pretty OP"): they grow over 21 days and die back in 10, cost upkeep every growing day, fix only what the soil did not give that day, at 10 g sugar per g N. Probe (3 years, 2 seeds per biome, forced fixer): the old rule let stored nitrogen run away (150 to 180 against 10 to 17 without nodules) and made one rainforest plant 1 m taller; the new one ends within about 0.1 m of nodules off and removes the nitrogen-short days.
- Guide: Weather events, Animals and damage, Defence, Ant pact, Root nodules, Carnivorous traps and Root parasitism (now World topic, explain who has them); What's new 0.0.62.
### Checked
- cargo build: 0 warnings. cargo test --lib: 213 passed, 0 failed, 1 ignored (new: caterpillars chew the upper crown and Defence puts them off; only nitrogen fixers keep nodules and a fed plant lets them idle; fewer caterpillars shown with Defence and ants; leech test now needs a parasitic species).
- --smoke-test --shots (woodland) and --biome rainforest --shots: SMOKE OK; new shots 20_caterpillars / rf20_caterpillars (a hatch at frame 300, camera on the eaten leaves). Looked at and zoomed: caterpillars on the high leaves, ragged chewed bays, snail on a leaf, showcase. First tries showed midrib-only leaves as dark spikes and caterpillars floating beside them; fixed by moving on at 75% and placing them on what is left of the blade.
- --smoke-test --saves twice in a row: SMOKE OK both.
- --sim-days 1095 (woodland, rainforest, rainforest --autopilot): ran. Probe over 8 seeds x 2 biomes with and without caterpillars: no deaths from them (rainforest seed 5 dies on day ~650 either way), heights within about 10%.
- Frame time: woodland 47 to 98 ms, rainforest 51 to 193 ms average across runs; another session was compiling during most runs, and each run plays a random species, so these are not a fair before/after comparison.
- Not checked: mouse play in a real window; a bird actually landing at ripe fruit (no run had ripe fruit on an animal-carried species); rf20_caterpillars was hidden behind a neighbour's leaf in one run (rainforest close-ups get blocked by foliage near the camera, as before).

## 2026-12-14 [Claude], branch 0.0.61 (version 0.0.61): Plant Studio rebuilt on the Meristem-First model, and a start screen to match
Shell: Git Bash through Claude Code on Franz's desktop PC, in E:\dev\ai_clones\Phloem\workspace\claude-studio (new worktree from origin/main e80ca59), CARGO_HOME=E:\dev\toolchains\cargo-home, CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target.
- Plant Studio (src/game/studio.rs): one page per stage of building a plant, chosen from a page bar along the bottom (like an editing suite's page bar): Library, 1 Structure, 2 Life, 3 Look, then Level. The three building pages follow the 3-layer model in AGENTS.md. Structure (PlantBody): growth form (meristem rule), stem tissue, height ceiling (new control), stem drawing (thickness, gnarliness, root flare), feeding (epiphyte, carnivorous, parasitic: new toggles) and the shape genes (internode, leaf arrangement, branching, branch angle, leader, wood density). Genes the growth form does not use are greyed with the reason (single crown; climbing vine). Life (PlantWays and DNA), four sub-panels: Flowers & seeds, Spread (seed travel and runners with their real distances, intervals and costs), Habitat (biomes, survival test), DNA (the physiology genes, copy and paste, Match genes to looks). Look (visual skin): Leaves (picture, Leaf size gene, width, stalk, arch, cupping, droop), Bark, Colours (and Hue), Neighbours (3D skeleton, crown width, wind lean). Each gene appears on exactly one page. The plant's name, Save, Delete, Playable and Wild sit at the top of every page.
- Planned settings (not built in the game yet) show as "(planned)" rows in their panel, and clicking one says so: plant group (flowering or cone-bearing), flower types (tepals, florets in a head, spathe and spadix, catkins), flower stalk length, flowers per head, pollinator lure, fruit type, runner style (clumping or spreading), leaf outline designer, spines and needles, stem thickness in the simulation. Listed in ROADMAP.md under "Plant Studio: planned settings", with Franz's rule for their defaults: the published literature for the species, else genus (or family) generalities.
- Start screen (src/game/choose.rs) laid out like the Studio: 1 Choose a species from a filtered list on the left (All, Trees, Shrubs, Palms, Rosettes, Vines, Ferns; Any species; your Studio plants; every stock species), with the chosen species' Structure and Life shown at the top of the list; 2 Where it grows (Place, Site, Start); 3 Pick a seed (three individuals, Reroll, Name, Plant in the same row so Plant is always in view). The old separate "All 43 species" picker and the six quick-starter buttons are gone (the starters are in the list).
- Studio smoke test: `phloem --smoke-test --studio --shots DIR` opens the Studio off-screen, visits every page and sub-panel with a picture of each, checks page switching, a planned row's message, the height and feeding controls, and a single-crown palm's greyed genes. The main smoke test now also picks a palm from the species list (shot 0c_species_chosen) before planting.
- Missing-glyph boxes fixed where found: the middle dot, degree and plus-minus signs in the Studio (Library and Level), and em dashes in the Guide, the seed screen and the neighbour card. Level's temperature swing could read 0.0 then jump to 1.0 on save; the clamp now allows 0.
- Guide: plant_studio rewritten; choose_seed, getting_started and species updated; What's new 0.0.61.
### Checked
- cargo build: 0 warnings. cargo test --lib: 210 passed, 0 failed, 1 ignored.
- --smoke-test --studio --shots: SMOKE OK, 12 pictures looked at (every page and sub-panel, palm Structure).
- --smoke-test --shots --saves (woodland) then --saves again (Continue): SMOKE OK both. --smoke-test --biome rainforest --shots: SMOKE OK. Start screen pictures 0a_choose_seed and 0c_species_chosen looked at.
- Not checked: mouse play in a real window (typing names, scrolling the lists, importing pictures).

## 2026-12-14 [Antigravity], branch 0.0.60 (version 0.0.60): Full Meristem-First codebase sweep (simulation, lineage, UI, renderers, Guide, docs)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\agy-0.0.60` (branched from `origin/main` `88404d2`). Plant Studio intentionally skipped per Franz (separate rework planned; 1-line `Flower { took_tip }` compile fix only).
- **Species identity off the 6-starter lock-in (`src/sim/species.rs`, `src/sim/plant.rs`, `src/game/choose.rs`, `src/game/ui.rs`, `src/game/saves.rs`, `src/game/critters.rs`, `src/game/plant_render.rs`, `src/game/mod.rs`)**:
  - Cached `species::catalog()` (`OnceLock`) + `catalog_by_binomial()` + `common_by_binomial()` + `ways_summary()`.
  - Added `Plant::species_common` (`#[serde(default)]`), `apply_starter()`, `apply_catalog()`, `display_common()`, `display_species_label()`, `ways_summary()`, `can_toggle_bud()`, and updated `Plant::range()` to resolve gene ranges from the catalog/custom species rather than falling back to the 6 starters.
  - Seed screen (`choose.rs`): added per-card `CardIdentity` so kept cards, catalog picks, and custom plants display their real binomial/common/`PlantBody`/`PlantWays`, preview using `grow_preview_body()` instead of always-branching `grow_preview()`, and plant their exact selected `PlantBody` and `PlantWays`.
  - Replaced all remaining `p.kind()` reads in HUD (`ui.rs`), save headers (`saves.rs`), headless summary (`game/mod.rs`), butterfly/bird triggers (`critters.rs`), and `wanted_kit()` (`plant_render.rs` no longer falls back to a starter's art card for custom binomials).
- **Reproduction, lineage, and decoupling `src/sim/` from `FLORA` (`src/sim/bloom.rs`, `src/sim/offspring.rs`, `src/sim/world.rs`)**:
  - `bloom.rs`: reads `p.ways.*` and `p.display_common()` instead of `p.kind()`; growth-form-aware maturity (`flowering_min_nodes()` and `flowering_age()`) so shrubs, palms, vines, and rosettes actually flower/spore; lateral crown/basal flowering (`Flower::took_tip`, `#[serde(default = "default_true")]`) so `SingleCrown` palms never lose their sole apex; pollination-accurate log and hover messages.
  - `offspring.rs` & `world.rs`: removed all `FLORA`/`FloraForm` imports from `src/sim/`; rainforest rival species are now assigned directly from `species::catalog()` with real `PlantBody`/`PlantWays`/`common`; `SoilSeed`, `Lineage`, and `LineageBook` preserve full binomial, common name, `PlantBody`, `PlantWays`, and custom visual overrides across seeds, spores, runners (`p.ways.runners`), cuttings, and `play_as_offspring()`; fixed day-30 cleanup (`rivals.retain(|r| r.alive || r.snag_days > 0.0)`) so standing dead snags persist 180 days for `SingleTip` climbers.
- **Meristem physics, understory balance, Autopilot, interaction & milestones (`src/sim/structure.rs`, `src/sim/physiology.rs`, `src/sim/plant.rs`, `src/sim/rival.rs`, `src/sim/autopilot.rs`, `src/game/interact.rs`, `src/game/milestones.rs`)**:
  - Wired `VectorKind` physics: tissue-scaled stem mass (`wood_k_mult`), `GreenStem` stem photosynthesis, `Succulent` lower transpiration & drought water buffer & slower vertical elongation, `Fibrous` wind flexibility & trunk sugar storage, and anchored `SingleTip` vine load reduction.
  - Added `photosynthesis_k(..., half_sat)` for forest-floor shade adaptation (`Rosette`, `SingleTip`, low `SingleCrown`), lower dark leaf respiration and re-leafing light floor for rosettes, gentler low-stature snail grazing budget, and rival `NutrientFlags` soil-uptake reduction + ambient N recovery.
  - Blocked `toggle_bud` on `SingleCrown` (with toast in `interact.rs` and node hover text in `ui.rs`); updated `autopilot.rs` to skip side-bud waking on `SingleCrown`/`SingleTip`, check `can_prune_stem()`, and fall back to `prune_leaf()` on unbranched forms; added 25 cm height mark for low plants and vine-latch/rosette milestones in `milestones.rs`.
- **Renderers & species database (`src/game/species_db.rs`, `src/game/flora_render.rs`, `src/game/neighbours.rs`, `src/game/paper.rs`)**:
  - Removed legacy `GrowthHabit` enum from `species_db.rs`, replacing it with `PlantBody` across all 59 entries; removed `FloraForm`/`GrowthHabit` branching in `flora_render.rs` and `neighbours.rs`; rendered standing dead snags (`!r.alive && r.snag_days > 0.0`) as bare trunks in `flora_render.rs`; matched `paper.rs` cards by binomial first.
- **Guide, version & stale docs (`Cargo.toml`, `src/game/guide_text.rs`, `AGENTS.md`, `src/sim/agents.md`, `src/game/agents.md`, `SPECIES_WORKFLOW.md`, `ROADMAP.md`)**:
  - Bumped to `0.0.60`; added `growth_forms` Guide entry, updated `choose_seed`, `species`, `flowering`, `buds`, `species_card`, `log`, `parasite`, and `whats_new` (`0.0.60:`).
  - Removed duplicate old 3-layer (`BaseStructure`/`Subtype`/`Anchor`) and `GrowthHabit` sections across `AGENTS.md`, `src/sim/agents.md`, `src/game/agents.md`, `SPECIES_WORKFLOW.md`, and `ROADMAP.md` (`CLAUDE.md` left untouched).
### Checked
- `cargo build`: 0 warnings, 0 errors.
- `cargo test --lib`: 210 passed, 0 failed, 1 ignored (including 4 new regression tests in `sim::structure::tests`: non-starter catalog lineage/runners/forking, palm/rosette flowering without locking palm apex, `VectorKind` physics & dead snag day-30 retention, and `SingleCrown` bud/autopilot safety).
- `--smoke-test --shots --saves` (Pass 1) + `--smoke-test --saves` (Pass 2, Continue): both `EXIT=0`, 34 screenshots each.
- Visual check (Rule 5): inspected `0a_choose_seed.png`, `0b_start_paused_home.png`, `9a_rainforest_close.png`, `14_neighbours.png`, and `6_guide.png`; caught and fixed two UI polish faults (left-panel `Traps`/`Parasite` touching the Event Log box when species wrapped, and missing-glyph tofu boxes for `·` in Bevy's default font), then rebuilt, re-tested, and re-verified `0a_choose_seed.png` and `0b_start_paused_home.png`.
- Not checked: live mouse clicking of species cards and bud/leaf pruning in a desktop window; Plant Studio (intentionally skipped for Franz's upcoming rework).

## 2026-12-14 [Antigravity], branch 0.0.59 (version 0.0.59): Meristem-First plant architecture rework
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\agy-0.0.59` (branched from `origin/0.0.58`).
- **Unified `PlantBody` & `PlantWays` (`src/sim/structure.rs`, `src/sim/plant.rs`, `src/sim/rival.rs`, `src/sim/offspring.rs`, `src/sim/world.rs`)**: replaced five disconnected form/habit enums (`Form`, `Habit`, `FloraForm` sim reads, `GrowthHabit` sim reads, duplicate `VectorKind`) with one compact `PlantBody` (`GrowthForm`: `Branching`, `SingleCrown`, `SingleTip`, `Rosette`; `VectorKind` tissue; explicit `max_height_m`; additive `NutrientFlags`: `epiphyte`, `carnivorous`, `parasitic`) and `PlantWays` shared identically by `Plant` and `Rival` (preserving structure and dispersal across lineage forking).
- **4 mechanical meristem rules (`src/sim/plant.rs`, `src/sim/preview.rs`, `src/sim/rival.rs`)**:
  - `Branching`: axillary bud waking bounded by `max_height_m`, O(N) reverse-pass `nodes_to_tip`.
  - `SingleCrown`: suppresses side buds, sheds mature fronds in storms and oldest leaf in bankruptcy, protects apex.
  - `SingleTip`: lateral buds stay dormant automatically unless the main tip is cut or the player explicitly wakes a bud (`woken == true`) to grow extra vine tips; latches onto nearby living trunks or standing dead snags (`DEAD_SNAG_DAYS = 180`), slumping only if the snag falls without bridging to another host (with a trellis post in previews).
  - `Rosette`: short basal internodes, basal spring re-leafing exempt from the `dist <= 4` tip cap, exempt from buckling/storm-joint trunk snaps.
- **Universal last-tip protection & petiole-handle leaf pruning (`src/sim/plant.rs`, `src/game/interact.rs`, `src/game/plant_render.rs`, `src/game/ui.rs`)**: `can_prune_stem()` blocks any stem cut that would leave zero active tips and zero wakeable buds; `prune_leaf()` + outward petiole cut handle lets Ctrl+click on any leaf strip the entire leaf and petiole cleanly back to the stem node (including lower `order == 0` trunk leaves against snails, palm fronds, and rosettes).
- **Additive alternative nutrition (`src/sim/lifestyles.rs`, `src/sim/plant.rs`)**: `epiphyte`, `carnivorous`, and `parasitic` evaluate independently (fixing the mutual-exclusion bug) and scale down solo ground-soil nitrogen/water uptake (`soil_n_uptake_factor` / `soil_water_uptake_factor`).
- **Simulation decoupled from `FLORA` art + Plant Studio visual split + saves (`src/sim/species.rs`, `src/sim/custom.rs`, `src/game/studio.rs`, `src/game/saves.rs`)**: 43-species `standard_catalog()` is now defined directly in `src/sim/species.rs` without reading art-generated `FLORA`; `CustomPlant::apply_custom` now applies `PlantBody` and `PlantWays`; Plant Studio splits `visual_dirty` from `preview_dirty` so pure colour/morphology tweaks update instantly without re-running 4-year simulations; save `FORMAT` bumped to `2` (older saves cleanly reported without modifying/deleting).
- **Guide & docs (`Cargo.toml`, `src/game/guide_text.rs`, `AGENTS.md`)**: version bumped to `0.0.59`, `pruning` and `whats_new` updated, `AGENTS.md` updated to the Meristem-First rule.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 206 passed, 0 failed, 1 ignored (including 4 new `sim::structure::tests::*` and Guide checks).
- `--smoke-test --shots --saves` (Run 1) + `--smoke-test --saves` (Run 2, Continue to Year 4): both `EXIT=0`, 34 screenshots generated; inspected `0a_choose_seed.png`, `2_plant_summer.png`, `9a_rainforest_close.png`, and `14_neighbours.png` (clean UI, version 0.0.59, Neighbourhood labels, and Below cut-away).
- Not checked: live interactive mouse clicking of petiole leaf pruning in a desktop window; `SingleTip` dead-snag slump over 180+ in-game days in a full UI session.

## 2026-12-14 [Claude], branch 0.0.58 (version stays 0.0.55): open plant work closed before the classification rework
Shell: Git Bash through Claude Code, in E:\dev\ai_clones\Phloem (new worktree workspace\claude-close from origin/main).
Franz is about to rework how plants are classified and how each class works (the 3-layer model: Body, Anchor, Traits). Every open thread about what a plant is, or how it behaves, looks or grows, is closed here, not finished. Pick one up again only if it still applies after the rework. Work that does not touch plants (GUI, insects, birds) carries on as normal. Nothing below is merged into main.
- 0.0.56 (origin/0.0.56, WIP): all 43 species live as themselves; growth-form rows for maturity, shade, storms, snails, natural height, side shoots, leaf crown, internode and leaf size. Open when closed: one-bud forms (herb, fern, palm) never regrow when their tip dies; herbs lose about 25 g of stored sugar a day in the dry season (Amorphophallus dies on day 1040); tests and the 43-species runs were not repeated after the crown and side-shoot change. It answers Gemini's HANDOFF_43_SPECIES_AND_NON_TREE_BALANCE.md (in Franz's folder only, never committed), which is closed with it.
- 0.0.57 (origin/0.0.57, pushed today; branched from 0.0.55, not from 0.0.56): one spacing rule for everything (src/sim/space.rs, src/game/room.rs): plants have a width at the ground by form, self-thinning, trunks held at rocks and logs, decor kept out of rocks and trunks, animals keep apart. The animal and decor spacing asks space.rs for plant widths by growth form, so it cannot be lifted out without the plant part. Open when closed: room.rs overgrow never notices slow growth; snails on neighbouring leaves can overlap; about 25 to 35% fewer trees after 3 years (Franz to judge); no Guide entry, What's new or version; rainforest smoke and --saves twice not run.
- Gemini's 0.0.22 canopy caterpillars: uncommitted in the clone's own folder (on branch 0.0.23) since 2026-12-11: Leaf::chewed, graze_canopy, caterpillar hazard, and hooks (Rival::toxin_hit, root_is_rock_blocked, day_length_delta_mins). Never merged. Saved to workspace\probes\gemini-0.0.22-caterpillars-uncommitted.patch; the working copy is left as it is.
- Gemini's 0.0.52 leftovers in workspace\claude-organs: already merged in 0.0.55 (patch in workspace\probes). Working copy left as it is.
- Stash "wip-liana-epiphyte-from-0.0.40" (on 0.0.43): lianas and epiphytes as neighbour forms. Saved to workspace\probes\stash-liana-epiphyte-0.0.43.patch; stash kept. The new Anchor layer will replace it.
- workspace\probes\height_physics_wip.diff (2026-12-11): height physics work, never applied. Closed.
- DNA value tests (worktrees claude-vt-a to claude-vt-d, from 0.0.27): only empty placeholder files, never written. Closed; the worktrees are left in place.
- HANDOFF_RAINFOREST.md: item 5 (dry-season balance proposal) and item 6 (art backlog) closed. Item 4's last part (a screenshot that fails to write still gives SMOKE OK) is not plant work and stays open.
Still open and not affected: the smoke-test screenshot check above; the birds' fruit visits were never seen in a smoke run (0.0.55).
Checked against Gemini's plant_architecture_report.md (Franz's Downloads folder): all the closed threads hang on Form / Habit / the SPECIES index, which that report replaces. Worth reusing: 0.0.56 puts pollination, seed travel, runners and season on the plant itself (the report's step 2); its unsolved "a dead single tip never regrows" is the report's SingleCrown / SingleTip rule. The caterpillars and 0.0.57's animal spacing could count as insect work rather than plant work, and could come back without waiting for the rework.
Checked: documentation only, no code changed, nothing built.

## 2026-12-13 [Claude], branch 0.0.55 (version 0.0.55): animals that live in the world, and the damage they leave
Shell: Git Bash and PowerShell on Franz's desktop PC, same worktree and build settings as the entry below.
- Why it was not done before: on 2026-12-13 Franz asked for insects, pests and birds that look good and are part of the world, with the snails' damage shown on the leaves. That Claude session proposed the plan and collected the reference pictures (workspace\critter-textures), then ended waiting for a go. Gemini had started on the same request the night before, but hit the usage limit first.
- Leaves remember damage (src/sim/plant.rs): new saved fields Leaf::bitten (share eaten by snails, 0 to 0.92) and Leaf::sapped (aphid damage, 0 to 1), both #[serde(default)]. graze() adds to bitten; a bitten leaf no longer regrows its eaten part (it grows only to max_area x (1 - bitten)). pests_step() adds to sapped on the infested shoot's leaf. New test bites_and_aphid_damage_stay_on_the_leaves.
- Damage drawn on your plant (src/game/plant_render.rs): bites are round notches cut out of the leaf edge (geometry and picture together, so a card leaf's edge is bitten off, not squeezed), with a browned rim; badly eaten leaves lose their tip. Aphid damage yellows and curls the leaf, then adds honeydew drops and black sooty mould spots. Crowded aphid colonies show winged aphids. New LeafRibs resource: where each leaf is drawn, so animals sit on the drawn blade.
- Animals (src/game/critters.rs, new; the old birds, butterflies and snails moved out of ambience.rs): snails are 3D (banded spiral shell, foot, eye stalks), crawl in leaving silvery slime trails that fade over 6 days, then climb onto the low leaves they are eating (fewer with Defence or the Ant pact, as in the simulation; with no leaf in reach they wait at the stem). Ants (Ant pact, which had no visuals before) walk the stems, patrol the sunlit leaves and slow down at aphid colonies. Butterflies have bodies, patterned wings with eyespots that really flap, and fly to open wildflowers and your open flowers (only for insect-pollinated species; the Ant pact chases most off), sit and bask. Birds (two kinds) have bodies, beaks, tails and flapping wings; they soar, land on tall neighbours' crowns, hop and peck on the ground, perch on your plant once it is over 1.2 m and come to ripe fruit when animals carry its seeds. Colours from palette.rs (new critter and damage colours).
- Guide: new entry Animals and damage; Life on the ground and Ant pact updated; What's new 0.0.55 extended.
- Smoke test: new shots 1c_snails_on_leaves, 2c_ants_and_aphids, 15b_butterflies and 19_critter_showcase / rf19_critter_showcase (one of each animal posed round the plant, some leaves bitten and sucked), the close-ups taken from a steeper angle; a SMOKE critters line counts what the showcase showed.
### Checked
- cargo build: 0 warnings. cargo test --lib: 202 passed, 0 failed, 1 ignored.
- --smoke-test --shots (woodland) and --biome rainforest --shots: SMOKE OK; screenshots looked at, cropped and zoomed (snails on the ground and on a leaf, slime trails, ants on the crown, butterflies, both birds perched and flying, bitten and yellowed leaves with honeydew).
- --smoke-test --saves twice in a row: SMOKE OK both. --sim-days 1095 --biome rainforest: plant alive.
- Frame time (debug build, smoke): woodland 45 ms average against 46 ms before the change; rainforest within its usual spread.
- Not checked: mouse play in a real window; the birds' fruit visits (no ripe fruit on an animal-carried species during the shots).

## 2026-12-13 [Claude], branch 0.0.55 (version 0.0.55): Gemini's unfinished 0.0.52 (carnivorous traps, root parasitism) finished and merged onto 0.0.54
Shell: Git Bash and PowerShell on Franz's desktop PC, in E:\dev\ai_clones\Phloem\workspace\claude-wt (worktree from origin/main b9b3f28), CARGO_HOME=E:\dev\toolchains\cargo-home, CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target.
- Why it was left: Gemini wrote it on 2026-12-12 in workspace\claude-organs (on 0.0.51) and its unit tests passed, but the session hit Franz's usage limit before it was committed. The next Gemini session numbered the Plant Studio 0.0.53, so 0.0.52 was never pushed. A copy of the original diff is in workspace\probes\gemini-0.0.52-uncommitted.patch.
- Applied onto 0.0.54 with a three-way merge. Conflicts: the version (now 0.0.55), What's new (0.0.55 line added, 0.0.54 kept) and two new saved fields in Plant (Gemini's traps and parasite kept beside Plant Studio's custom_* fields, all #[serde(default)]). Em dashes removed from the new Guide and tooltip text.
- What it adds (src/sim/lifestyles.rs and hooks): aerial nitrogen from dust and raindrops on every leaf; Traps (pitcher cups on leaf tips, insect and aphid nitrogen, 12% less photosynthesis); Parasite (haustoria into neighbour roots, backfires on Chemical Bullies); wild root leeches, countered by steering or Toxin. Guide entries: Carnivorous traps, Root parasitism.
### Checked
- cargo build: 0 warnings. cargo test --lib: 198 passed, 0 failed, 1 ignored.
- --smoke-test --shots: SMOKE OK. --smoke-test --saves twice in a row: SMOKE OK both.

## 2026-12-13 [Gemini], branch 0.0.54 (version 0.0.54): All 43 standard FLORA species playable & editable + art-status badges + in-place neighbour overrides
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\plant-studio`, branched from `0.0.53`.
- **Full 43-species standard catalog (`src/sim/species.rs`, `src/sim/custom.rs`)**: added `standard_catalog()` and `CatalogSpecies` covering all 43 standard-lifestyle `FLORA` species (14 trees, 5 palms, 3 shrubs, 17 herbs, 4 ferns) using Phloem's existing 6 seed-dispersal and runner mechanics, while keeping retired *Coffea arabica* and the 15 special-lifestyle species (carnivores, parasites, epiphytic orchids/bromeliads, climbing *Vanilla*) cleanly separated in `EXPANSION_ONLY` for future expansions. Added `CustomPlant::from_catalog()`.
- **Plant Studio Stock Species browser & texture-readiness badges (`src/game/studio.rs`, `src/game/widgets.rs`)**: added the scrollable `Stock (43)` tab with live art badges (`[Custom]`, `[Art ready]`, `[Needs bark]`, `[Needs leaf + bark]`, `[Needs leaf]`) and filter bar (`All`, `Needs art`, `Trees`, `Palms`, `Shrubs`, `Herbs`, `Ferns`). Clicking any species loads it under its real binomial so saving overrides it in-place.
- **In-place texture overrides for player AND wild neighbours (`src/game/plant_render.rs`, `src/game/flora_render.rs`)**: both `plant_render` and `flora_render` check `CustomOrganCache` by `sanitize_slug(binomial)` before falling back to stock `OrganCard`s or generic 3D meshes, and automatically refresh when custom PNGs are saved or hot-reloaded.
- **Playable on the seed screen (`src/game/choose.rs`)**: added `All 43 species...` opening a scrollable catalog picker with art badges so any of the 43 standard species can be played directly.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.54` and added the `0.0.54` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 194 passed, 0 failed, 1 ignored (including `standard_catalog_covers_all_non_expansion_flora`).
- Smoke: `--smoke-test --shots` (`exit=0`) and `--smoke-test --saves` twice (save + Continue, `exit=0` each).

## 2026-12-12 [Gemini], branch 0.0.53 (version 0.0.53): Phloem Plant & Environment Studio (custom plants, vectors, textures, Add/Replace packs & level designer)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\plant-studio`, branched from `origin/main` (leaving `workspace/claude-organs` `0.0.52` untouched).
- **Custom Plant & Environment schema + runtime loader (`src/sim/custom.rs`, `src/sim/species.rs`, `src/sim/plant.rs`, `src/files.rs`)**:
  - Two-layer form-equals-function model: `Morphology` (stem thickness, gnarliness, root flare, leaf width/arch/cupping/droop, petiole length, flower petal count & size, fruit size, rival crown ratio & wind lean, typed tissue `VectorKind` — `Woody`, `GreenStem`, `Succulent`, `Fibrous`) + `SurfaceStyle` (leaf/bark/petal/stamen/fruit/autumn colours & custom PNG filenames) + all 21 DNA genes with typical/range values, `sync_dna_from_vectors()`, and 5-biome `test_biome_survival()`.
  - `CustomEnvironment` level designer data (`plants/environments/<id>.json`) for custom latitude, temperature, rainfall, soil fertility/moisture/rockiness, floor/soil colours, and ground cover density.
  - `CustomRegistry` + `PackConfig` (`plants/pack.json`) supporting global or per-biome **Add to built-in** vs. **Replace built-in**, plus portable per-plant folders (`plants/<slug>/plant.json`, `leaf.png`, `bark.png`) ready to share.
  - Added `#[serde(default)]` `custom_id`, `custom_binomial`, `custom_morphology`, and `custom_surface` to `Plant` for full save backwards compatibility.
- **Runtime texture cutout, procedural generator & hot-reload (`src/game/custom_tex.rs`)**:
  - Automatic solid/paper background flood-fill cutout, tight crop, and white-patch appender for imported leaf PNG/JPG images, plus bark PNG/JPG import, procedural leaf/bark PNG generators (pure-Rust PNG writer via `flate2`), automatic 1-second file-mtime hot-reload (`CustomOrganCache`), Windows native file picker (`GetOpenFileNameW`), Explorer folder opener, and clipboard copy/paste (`user32`).
- **Live 3D Plant & Environment Studio (`src/game/studio.rs`, `src/game/plant_render.rs`, `src/game/choose.rs`, `src/game/camera.rs`, `src/game/widgets.rs`, `src/game/mod.rs`, `src/main.rs`)**:
  - Accessible from the seed screen (`Plant Studio` button) or `--studio`.
  - Live Bevy 3D turntable (free orbit/zoom/pan), growth timeline scrubber (`15d`, `60d`, `6m`, `1y`, `2y`, `4y`), all 5 biome backdrops, `Dawn` / `Noon` / `Dusk` lighting, live bloom/fruit and stress previews, 5-tab scrollable inspector (`Identity`, `Vectors`, `Surface`, `DNA (21)`, `Level`), one-click `Play this plant`, and custom species picker on the seed screen honoring `Add` / `Replace`.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.53`, added `plant_studio` Guide entry and `0.0.53` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 193 passed, 0 failed, 1 ignored (including `sim::custom::tests::*` and `game::custom_tex::tests::*`).
- Smoke: `--smoke-test --shots` (`exit=0`, 31 screenshots) and `--smoke-test --saves` twice (save + Continue, `exit=0` each).

## 2026-12-12 [Gemini], branch 0.0.51 (version 0.0.51): Expanded mycorrhizal diplomacy (`FungusDeal`: Nitrogen, Water, Kin, Intel)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.50`.
- **Negotiable fungal contract terms (`src/sim/fungus.rs`)**: added `FungusDeal` (`#[serde(default)]` on `Fungus`, defaulting to `Nitrogen` for full backwards compatibility):
  - `Nitrogen`: full nitrogen return (`1.0× N`).
  - `Water`: siphons network moisture to buffer `water_status` during dry spells (`0.65× N`).
  - `Kin`: routes nitrogen (`0.45× got`) and sugar (`0.35× paid`) through the hyphae to living lineage offspring within `radius + 1.5 m` (`0.70× N`).
  - `Intel`: widens soil scouting radius by `1.45×` and reports the rival suitor's reserves and health in trade summaries (`0.75× N`).
- **HUD & Guide (`src/game/ui.rs`, `src/game/widgets.rs`, `src/game/mod.rs`, `src/game/guide.rs`, `src/game/guide_text.rs`, `Cargo.toml`)**: added `Deal [Nitrogen/Water/Kin/Intel]` (`Action::FungusDeal`) beside `Rest` on the plant panel, the `fungus_deal` Guide entry, bumped to `0.0.51`, and added the `0.0.51` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 189 passed, 0 failed, 1 ignored (including `fungus_deals_shift_water_kin_and_intel_with_real_tradeoffs`).
- Smoke: `--smoke-test --shots` (`exit=0`) and `--smoke-test --saves` twice (save + Continue, `exit=0` each).

## 2026-12-12 [Gemini], branch 0.0.50 (version 0.0.50): Biome-specific diorama ground cover, rocks, bog pools & wildflowers (Desert, Wetland, Alpine)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.49`.
- **Biome diorama ground & prop palettes (`src/game/palette.rs`, `src/game/scene.rs`)**:
  - **Desert:** sparse golden/sage tussock tufts (~28% density, no ferns), warm sandstone rock tint (`DESERT_ROCK_TINT`) with scattered sandstone cobbles, marigold/coral/cream desert wildflowers (`DESERT_FLOWERS`), no damp logs, puddles, or mushrooms.
  - **Wetland:** dense lush emerald sedge/fern cover (~42% ferns), abundant wide reflective peat-bog pools (`WETLAND_PUDDLE`), mossy logs, and marsh wildflowers (`WETLAND_FLOWERS`).
  - **Alpine:** low wind-hugging olive tussocks (no ferns), abundant cool granite scree boulders (`ALPINE_ROCK_TINT`), gentian/edelweiss/alpine-rose wildflowers (`ALPINE_FLOWERS`), and no bog puddles.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.50` and added the `0.0.50` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 188 passed, 0 failed, 1 ignored.
- Smoke: Desert (`exit=0`), Wetland (`exit=0`), Alpine (`exit=0`), and `--saves` twice (save + Continue, `exit=0` each). Visually inspected `10_summer_dawn.png` across all three biomes.

## 2026-12-12 [Gemini], branch 0.0.49 (version 0.0.49): Player plant 3D cupped flowers, hanging fruit/pods, and palm/fern silhouettes
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.48`.
- **Sculpted 3D player flowers & fruit (`src/game/plant_render.rs`)**: upgraded `flower_mesh` to match the 0.0.44 3D botanical quality — swelling petal-tinted buds in 5-sepal green calyxes, 5-petal 2-segment cupped 3D blossoms with domed golden stamen hearts, and hanging pedicel-mounted plump 3D fruit/pods shaped by `SeedTravel` (`Pods`/`Animals` elongated, `Drop` stout nut capsule, `Water`/`Wind` plump drupe), all shaded with `bake_shade`.
- **Species-specific palm & fern player silhouettes (`src/game/plant_render.rs`)**:
  - `Habit::Palm` (*Mauritia flexuosa*): ringed palm trunk leaf-scar banding + gracefully arched, pleated fan-frond camber in `card_leaf`.
  - `Habit::Fern` (*Nephrolepis exaltata*): sculpted dark fibrous `fern_rhizome` soil mound in place of a woody tree root flare, coiled green `fiddlehead_tip` croziers on growing shoot tips, and arching frond geometry.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.49` and added the `0.0.49` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 188 passed, 0 failed, 1 ignored (including `sculpted_flowers_fruit_and_palm_fern_habits_build_cleanly`).
- Smoke: `--smoke-test --shots` (`exit=0`) and `--smoke-test --saves` twice (save + Continue, `exit=0` each). Visually inspected `rf1_seedling_close.png`.

## 2026-12-12 [Gemini], branch 0.0.48 (version 0.0.48): Fix 0.0.47 startup audio crash (`UnrecognizedFormat`) via native `Decodable` PCM
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.47`.
- **Root cause (`phloem.log`)**: Bevy's default audio features enable `.ogg` (`vorbis`) but not `wav`, so `AudioSource` panicked on startup with `UnrecognizedFormat` when `SoundEnabled(true)` ran in real play.
- **Fix (`src/game/sound.rs`)**: replaced WAV encoding + `AudioSource` with a native `PcmBed` asset implementing `bevy::audio::Decodable` + `Source` directly (`app.add_audio_source::<PcmBed>()`), streaming raw `f32` PCM samples with zero codec dependency and zero risk of `UnrecognizedFormat`. Updated `procedural_beds_decode_cleanly_and_stay_bounded` to exercise `PcmBed::decoder()` directly.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.48` and added the `0.0.48` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 187 passed, 0 failed, 1 ignored.
- Live launch check with audio ON: ran cleanly for 4s and closed cleanly (`LIVE_OK`).
- Smoke: `--smoke-test --saves` twice (save + Continue): both exited 0.

## 2026-12-12 [Gemini], branch 0.0.47 (version 0.0.47): Dynamic ambient soundscape (breeze, rain, birds, cicadas, night crickets & frogs)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.46`.
- **Procedural 5-layer ambient soundscape (`src/game/sound.rs`)**: synthesized seamless loopable 16-bit PCM WAV beds in memory (`wind`, `rain`, `birds`, `cicadas`, `night`) played via Bevy's native `bevy_audio` (`AudioPlayer` + `AudioSink`, zero new crates). Mixes smoothly from time of day (dawn chorus, daytime birds/cicadas, night crickets & frogs), weather (rain & storms), biome (Rainforest, Woodland, Desert, Wetland, Alpine), and Above/Below (muffled earthen hush underground). Silent in `--smoke-test` / headless runs (`SoundEnabled(false)`). Ready to swap any bed to AI-generated or recorded WAV/OGG files later, plus a clean Music slot for Franz's own theme.
- **Audio controls & persistence (`src/game/settings.rs`, `src/game/widgets.rs`, `src/game/mod.rs`, `src/files.rs`)**: added **Audio** section in Settings (`Ambience: On / Muted`, `25% / 50% / 75% / 100%`) plus `M` key mute toggle, saved in `phloem-settings.txt`.
- **Guide & version (`Cargo.toml`, `src/game/guide.rs`, `src/game/guide_text.rs`)**: added `ambience_sound` Guide entry, bumped to `0.0.47`, and added the `0.0.47` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 187 passed, 0 failed, 1 ignored (including `procedural_beds_are_finite_bounded_and_valid_wav` and `soundscape_mix_responds_to_day_night_rain_and_below`).
- Smoke: rainforest `--shots` (`exit=0`) and `--saves` twice (save + Continue, `exit=0` each). Visually inspected `7_settings.png`.

## 2026-12-12 [Gemini], branch 0.0.46 (version 0.0.46): Biome-specific 3D botanical frameworks (Desert, Wetland, Alpine)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.45`.
- **7 new biome-specific 3D `BodyPlan`s (`src/game/flora_mesh.rs`, `src/game/flora_render.rs`)**:
  - **Desert:** `ColumnarCactus` (fluted 6-ribbed saguaro/cardón column via `add_ribbed_tube`, curving upward arms, apical crown blossoms/fruit, sage-green cactus material), `SucculentRosette` (spiral agave/yucca fleshy blades + central flower stalk), and `DesertScrub` (gnarled multi-stemmed creosote/acacia silhouette).
  - **Wetland:** `CypressTree` (dramatic flared swamp buttress trunk ringed with 6 emerging 3D cypress knees + wide feathery canopy) and `ReedClump` (arching sedges/reeds + upright stalks with 3D cattail heads).
  - **Alpine:** `Krummholz` (wind-sculpted, leeward-leaning gnarled timberline pine) and `CushionPlant` (compact rock-hugging dome dotted with bright alpine blossoms).
  - All 7 operate completely unskinned with baked hemisphere/sun/AO shading and automatically accept organ skins when textures are added later.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.46` and added the `0.0.46` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 185 passed, 0 failed, 1 ignored (all 16 `BodyPlan`s × 4 variants verified).
- Smoke: Desert `--shots` (`exit=0`), Wetland `--shots` (`exit=0`), Alpine `--shots` (`exit=0`), and `--saves` twice (save + Continue, `exit=0` each). Visually inspected `10_summer_dawn.png` across all three biomes.

## 2026-12-12 [Gemini], branch 0.0.45 (version 0.0.45): Save/Load overhaul + full UI scroll & Escape audit
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.44`.
- **In-game `Load` (`Ctrl+L`) & Load screen overhaul (`src/game/choose.rs`, `src/game/saves.rs`, `src/game/ui.rs`, `src/game/widgets.rs`)**:
  - Added a `Load` button right next to `Save as` in the top bar (plus `Ctrl+L`) so you can load any save mid-game (auto-saves and pauses your current plant first; `Back` / `Esc` returns straight to it).
  - Surfaced all named `Save as` snapshots (`saves::all_manual_saves`) in their own **Named saves (Save as)** section right at the top of `Load` so they are never hidden inside `"Your plant"` subfolders.
  - Wrapped both `Load game` and `Saves of ...` in `scroll_area` + `scroll_bar` so nothing is ever cut off at the bottom.
  - Added `#[serde(default)]` `biome` and `species` fields to `SaveHead` + readable timestamps (`saves::stamp`) so every game row clearly shows species, biome, year/season, and timestamp.
  - Added two-click `Delete` (`saves::delete_game`) on both named saves and regular saved games.
- **Full UI scroll, Escape & QoL audit (`src/game/ui.rs`, `src/game/settings.rs`, `src/game/gaea.rs`, `src/game/neighbours.rs`, `src/game/manual.rs`)**:
  - Made the bottom-left Event Log scrollable (`scroll_area` + `scroll_bar`, up to 60 recent events).
  - Added `Display → Fullscreen / Windowed` (`F11`) and `Game → New seed | Quit` (auto-saving before leaving) in `Settings`.
  - Wrapped `Gaea mode` (`max_height: 82%`) and `Neighbourhood` ledger (`max_height: 440px`) in scrollable containers and wired `Esc` to close `Gaea`, `Neighbourhood`, `SpeciesCard`, and `Load`.
  - Added a confirmation toast `"Saved as '<name>'."` on `Save as`.
- **Guide & version (`Cargo.toml`, `src/game/guide.rs`, `src/game/guide_text.rs`)**: bumped to `0.0.45`, added Guide entries (`new_seed`, `quit_game`, `fullscreen`), updated `load` and `settings`, and added the `0.0.45` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 0 warnings, 185 passed, 0 failed, 1 ignored.
- Smoke: rainforest `--shots` (`exit=0`) and `--saves` twice (save + Continue, `exit=0` each). Visually inspected `7_settings.png`, `8_gaea.png`, `rf10_neighbours.png`, and `rf1_seedling_close.png`.

## 2026-12-12 [Gemini], branch 0.0.44 (version 0.0.44): 3D flower & fruit part slots + Vine and AirPlant body plans
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.43`.
- **Dedicated 3D flower & fruit parts (`src/game/flora_mesh.rs`, `src/game/flora_render.rs`)**: added `BloomAnchor`, `build_flowers`, and `build_fruit` generating 3D 5-petal cupped blossoms and plump hanging fruit/pod clusters anchored to each `BodyPlan`'s real branch tips, crownshafts, and flower spikes (oblate-calibrated in normalized space so tall tree height scaling keeps fruit plump). Wired `FloraFlowers` and `FloraFruit` child entities on every neighbour and flowering understory plant, responding live to seasonal flowering/seeding and Gaea's `Blooms: Auto / On / Off` switch, working cleanly unskinned now and ready for future flower/fruit textures.
- **New 3D body plans (`src/game/flora_mesh.rs`, `src/game/flora_render.rs`)**: added `BodyPlan::Vine` (helical climbing stem + outward 3D cupped leaf sprays) and `BodyPlan::AirPlant` (epiphytic pseudobulb/rosette with dangling aerial roots, arching strap leaves, and arching orchid/bromeliad flower spike), routed automatically from `species_db::GrowthHabit`.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.44` and added the `0.0.44` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 185 passed, 0 failed, 1 ignored (all 9 `BodyPlan`s × 4 variants verified across wood, unskinned foliage, card foliage, flowers, and fruit).
- Smoke: rainforest `--shots` (`exit=0`), woodland `--shots` (`exit=0`), and `--saves` twice (save + Continue, `exit=0` each). Visually inspected `rf18_blooms_on.png` and `rf6_wet_season_plot.png`.

## 2026-12-12 [Gemini], branch 0.0.43 (version 0.0.43): 3D multi-part botanical framework + optional organ-skin wrapping for all non-player plants
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched cleanly from `origin/0.0.42` (adhering to Franz's Master roadmap graphics timeline).
- **Standalone 3D botanical frameworks (`src/game/flora_mesh.rs`)**: built 7 multi-part `BodyPlan` skeletons (`Seedling`, `BroadleafTree`, `Conifer`, `Palm`, `Shrub`, `Herb`, `Fern`, 4 structural variants each) with grounded 5-lobe 3D root flares, tapered branching trunks/boughs/petioles, and 3D cupped leaf/frond sprays using the hero plant's baked hemisphere/sun/AO shading (`bake_shade`). Works completely **unskinned** with sculpted 3D leaf blades (`build_unskinned`) and also generates matching UV-mapped `foliage_card` meshes (`build_card_foliage`) on the exact same skeleton.
- **Optional organ-skin wrapping & instanced renderer (`src/game/flora_render.rs`, `src/game/mod.rs`, `src/game/paper.rs`, `src/game/rival_render.rs`)**: replaced flat 2D billboard neighbour/understory standees with `FloraRenderPlugin` across all biomes whenever `PaperLook` is on (`--classic` keeps `rival_render.rs`). Species with an `OrganCard` automatically wrap their leaf cutout and bark strip onto their 3D skeleton via `organs::tint()`; species without textures yet render cleanly unskinned on the same 3D frame. Includes lazy per-species GPU caching, bare deciduous branches, seasonal autumn colours, health/thirst/nitrogen/toxin tinting, `PaperVeil` translucency in front of your plant, breeze sway, contact shadows, Below cutaway, and 3D rainforest understory flora.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.43` and added the `0.0.43` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 185 passed, 0 failed, 1 ignored (including `game::flora_mesh::tests::every_body_plan_builds_valid_unskinned_and_wrapped_3d_meshes`).
- Smoke: rainforest `--shots` (`exit=0`), woodland `--shots` (`exit=0`), and `--saves` twice (save + Continue, `exit=0` each). Visually inspected `rf1_seedling_close.png`, `rf6_wet_season_plot.png`, `rf10_neighbours.png`, `2_plant_summer.png`, and `14_neighbours.png`.

## 2026-12-12 [Gemini], branch 0.0.42 (version 0.0.42): Alpine biome + distinct ground/soil palettes for all 5 biomes
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.41`.
- **Alpine biome (`src/sim/biome.rs`, `src/sim/preview.rs`, `src/sim/world.rs`)**: added `Biome::Alpine` (46°N high ridge, cool 8.5°C mean ± 11.5°C, short summer, 175-day cold winter rest, rocky scree soil, compact cold-hardy rivals, frequent late frosts and ridge storms) — completing all 5 planned biomes (`Rainforest`, `Woodland`, `Desert`, `Wetland`, `Alpine`).
- **Biome diorama palettes (`src/game/palette.rs`, `src/game/scene.rs`, `src/game/below.rs`)**: added named floor and deep-soil constants (`DESERT_FLOOR`/`DESERT_SOIL`, `WETLAND_FLOOR`/`WETLAND_SOIL`, `ALPINE_FLOOR`/`ALPINE_SOIL`) so each biome renders with its own unmistakable ground and Below cross-section colour.
- **Guide & version (`src/game/widgets.rs`, `src/game/guide.rs`, `src/game/guide_text.rs`, `Cargo.toml`)**: added the `alpine` Guide entry, bumped to `0.0.42`, and updated `What's new`.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 184 passed, 0 failed, 1 ignored (all 5 biomes pass `rest_plan_decides_leaf_fall_in_both_biomes`).
- Smoke: `--smoke-test --shots` and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.41 (version 0.0.41): Two new data-driven biomes — Desert & Wetland
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.40`.
- **New biomes (`src/sim/biome.rs`, `src/sim/preview.rs`, `src/sim/world.rs`)**: added `Biome::Desert` (arid warm edge, 28°N, wide day/night swings, 130-day dry-summer aestivation, sandy/rocky soil over deep aquifer, cautious/deep-rooted rivals, no frost) and `Biome::Wetland` (temperate bog, 42°N, abundant rain, rich peat/muck soil with almost no rock, fast broad-leaved rivals, cold winter rest).
- **Seed screen & Guide (`src/game/choose.rs`, `src/game/widgets.rs`, `src/game/guide.rs`, `src/game/guide_text.rs`, `Cargo.toml`)**: exposed all 4 biomes under `Place` on the seed screen (with `Start` on its own clean row), added `desert` and `wetland` Guide entries, bumped to `0.0.41`, and updated `What's new`.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 184 passed, 0 failed, 1 ignored (`rest_plan_decides_leaf_fall_in_both_biomes` now verifies all 4 biomes).
- Smoke: `--smoke-test --shots` (inspected `0a_choose_seed.png`) and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.40 (version 0.0.40): Allometric stem buckling (structural weight limits)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.39`.
- **Allometric stem buckling (`src/sim/plant.rs`, `src/sim/world.rs`)**: factored out `Plant::branch_static_load(i)` (lever divided by `radius³ × wood_density`) and added `Plant::buckling_step()`. Critically overloaded thin side branches (`load > 2.2`, never the main stem base, capped at 1 limb per day) can now buckle and snap under their own weight even without wind, logging a clear note and rewarding denser wood or pruning lanky limbs.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.40` and added the `0.0.40` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 184 passed, 0 failed, 1 ignored (including `overloaded_thin_side_branch_buckles_while_thick_branch_holds`).
- Smoke: `--smoke-test --shots` and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.39 (version 0.0.39): Stem cuttings (asexual propagation on prune)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.38`.
- **Stem cuttings (`src/sim/offspring.rs`, `src/game/interact.rs`)**: added `World::prune_and_root_cutting(node)`. Pruning a leafy living branch (`>= 3` nodes, `>= 2` leaves) during a warm growing season (`temp > 12 C`, `Rest::None`) onto damp, open, non-rocky soil within `0.8..2.2 m` roots it as a clonal cutting of your lineage (exact same DNA, starting more mature at 0.25 yr, wearing the warm lineage halo, and playable via **Play as this plant**).
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: updated the `pruning` Guide entry, bumped to `0.0.39`, and added the `0.0.39` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 183 passed, 0 failed, 1 ignored (including `pruning_a_leafy_branch_in_growing_season_roots_a_cutting`).
- Smoke: `--smoke-test --shots` and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.38 (version 0.0.38): Nitrogen fixation (symbiotic root nodules)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.37`.
- **Nitrogen fixation (`src/sim/plant.rs`)**: added `Plant::nodules` (`#[serde(default)]`). On warm growing days (`temp > 8 C`, `water_status > 0.35`, `root_sugar > 0.1`), root nodules trade heavy daily sugar (`0.05 + 0.035 * root_mass`, capped at 20% of `root_sugar`) for atmospheric nitrogen (`0.085 g N / g C` scaled by temperature and moisture) — roughly 3.5× costlier in sugar than a fungal network, but completely independent of leached soil, root toxins, or rival suitors.
- **HUD & Guide (`src/game/ui.rs`, `src/game/widgets.rs`, `src/game/mod.rs`, `src/game/guide.rs`, `src/game/guide_text.rs`, `Cargo.toml`)**: compacted the bottom plant-panel dilemma row to `[Ants] [Nodules] [Shed]`, added `Action::Nodules`, the `nodules` Guide entry, and the `0.0.38` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 182 passed, 0 failed, 1 ignored (including `root_nodules_fix_nitrogen_from_air_for_sugar`).
- Smoke: `--smoke-test --shots` (inspected `9a_rainforest_close.png`) and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.37 (version 0.0.37): Chemical Bully rivals & clonal runner supply lines
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.36`.
- **Chemical Bully rivals (`src/sim/moniker.rs`, `src/sim/world.rs`)**: added the `Chemical Bully` moniker (`ToxinStrength` + `RootShare`, 10 monikers total). Living non-lineage rivals with `ToxinStrength > 0.65` and spare reserves now secrete allelopathic toxins into the shared `Soil::toxin` grid around their roots; if your roots sit in rival-poisoned topsoil (while your own `Toxin` is off), extra root detox upkeep nudges you to steer around them.
- **Clonal runner supply lines (`src/sim/offspring.rs`)**: nearby living clonal runners of your species (within 2.5 m) now share sugar (up to `0.06 g/day` from richer to poorer patch) and equalize water stress (`water_status`) with your plant across wet/sunny and dry/shaded micro-patches.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.37` and added the `0.0.37` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 181 passed, 0 failed, 1 ignored (including `random_seeds_meet_every_moniker` with Chemical Bully and `clonal_runners_share_sugar_and_water_across_patches`).
- Smoke: `--smoke-test --shots` and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.36 (version 0.0.36): Soil toxin tile layer & Storm nutrient pulse
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.35`.
- **Soil toxin tile layer (`src/sim/soil.rs`, `src/sim/world.rs`, `src/sim/offspring.rs`, `src/sim/fungus.rs`)**: added `Soil::toxin` (`#[serde(default)]`, 0..1 per cell) with daily decay that accelerates in heavy rain. `allelopathy_step` writes root toxins into the soil cells of your `root_zone`; waking seeds in `seed_bank_step` suffer up to 75% lower germination on toxic tiles (making seed travel distance matter strategically); fungal networks gather less nitrogen from poisoned soil tiles.
- **Storm nutrient pulse (`src/sim/soil.rs`, `src/sim/world.rs`)**: added `Soil::add_wood_pulse(wx, wz, height)` which deposits decaying wood organic matter across a fallen tall tree's footprint and immediate neighbours, naturally mineralizing into a 1–2 year nitrogen hotspot right under the new light gap (triggered both on storm-toppled rivals and natural deaths of trees >= 3 m).
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.36` and added the `0.0.36` What's new line.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 180 passed, 0 failed, 1 ignored (including `soil_toxin_decays_faster_in_heavy_rain` and `wood_pulse_enriches_organic_matter_and_mineralizes_nitrogen`).
- Smoke: `--smoke-test --shots` and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.35 (version 0.0.35): Play on as one of your seedlings (propagation as a fork)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.34`.
- **Propagation as a fork (`src/sim/offspring.rs`, `src/sim/world.rs`)**: added `World::play_as_offspring(rival_id)` so you can take over any living seedling or runner of your lineage in the plot, controlling it at its spot with its own DNA, species, carried acclimation (a quarter from the mother for seedlings, full for runners), and generation (carried forward into future seeds/runners) while your previous plant stays alive in the plot as a lineage neighbour (so you can return to it later if your seedling dies or whenever you wish).
- **UI, Guide & Roadmap (`src/game/neighbours.rs`, `src/game/mod.rs`, `src/game/widgets.rs`, `src/game/guide.rs`, `src/game/guide_text.rs`, `ROADMAP.md`, `Cargo.toml`)**: clicking any plant of your lineage opens its card with a **Play as this plant** button (`Action::PlayOffspring(u32)`) that forks the campaign and glides the camera to the new plant; added the `play_offspring` Guide entry, `0.0.35` What's new line, and ticked the final unchecked item in the `0.0.21` milestone on `ROADMAP.md`.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 178 passed, 0 failed, 1 ignored (including `play_as_offspring_forks_and_keeps_original_alive`).
- Smoke: `--smoke-test --shots` (`exit=0`) and `--smoke-test --saves` twice (save + Continue, `exit=0` each).

## 2026-12-12 [Gemini], branch 0.0.34 (version 0.0.34): biological dilemmas — Ant pact & Emergency leaf drop
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.33`.
- **Ant pact (`src/sim/plant.rs`, `src/sim/bloom.rs`)**: added `Plant::ant_pact` (`#[serde(default)]`) and `Plant::ants_active()`. When active on warm growing days (with stored sugar above 0.05 g), extrafloral nectaries pay a daily sugar tribute (`0.04 + 0.08 * leaf_area`, capped at 15% of `root_sugar`) to recruit mercenary ants that cut snail grazing by 75%, aphid settling by 75%, aphid feeding/breeding by 70%, and clear existing colonies (`-0.06/day`) without raising leaf upkeep. Cross-system trade-off: active ants deter shy insect pollinators during flowering (`visit *= 0.65` for `Pollination::Insects`, leaving wind/self-pollinated species unaffected).
- **Emergency leaf drop (`src/sim/plant.rs`)**: added `Plant::emergency_shed()`, which drops up to 30% of living leaves (never the last leaf), prioritizing aphid-infested, shaded, and oldest leaves, reclaiming 45% nitrogen into `n_pool` and 20% carbon into `root_sugar`, knocking back pests on shed shoots by 70%, and immediately reducing transpiration water demand.
- **HUD, Guide & Roadmap (`src/game/ui.rs`, `src/game/widgets.rs`, `src/game/mod.rs`, `src/game/guide.rs`, `src/game/guide_text.rs`, `ROADMAP.md`, `Cargo.toml`)**: added `[Ant pact]` and `[Shed leaves]` buttons on a compact row at the bottom of the left plant panel, Guide entries (`ant_pact`, `emergency_shed`), `What's new` (`0.0.34`), and ticked the dilemmas item on `ROADMAP.md`.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 177 passed, 0 failed, 1 ignored (including `ant_pact_cuts_grazers_and_aphids_for_nectar` and `emergency_shed_drops_infested_and_shaded_leaves_and_reclaims_nitrogen`).
- Smoke: `--smoke-test --shots` (inspected `9a_rainforest_close.png`: new buttons sit cleanly above the event log) and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.33 (version 0.0.33): seedling start split (spend the seed's reserves at sprouting)
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.32`.
- **Seedling start split (`src/sim/site.rs`, `src/sim/plant.rs`, `src/sim/world.rs`)**: added `SproutStart` (`Balanced`, `Leaves`, `Stem`, `Roots`), `Plant::apply_sprout_start`, and `World::plant_player_with_start`. Spending the seed's initial sugar shifts starting resources without creating free carbon: `Broad leaves` opens a large cotyledon with extra shoot sugar at the cost of thinner roots; `Tall stem` stretches the first shoot above snails/litter with smaller cotyledons and lighter roots; `Deep roots` doubles starting taproot mass and adds nitrogen at the cost of smaller first leaves. Non-balanced starts log their opening choice on day 1; `plant_player` stays `Balanced` for backwards compatibility.
- **Seed screen & Guide (`src/game/choose.rs`, `src/game/widgets.rs`, `src/game/guide_text.rs`, `ROADMAP.md`, `Cargo.toml`)**: added the `Start` button row (`Balanced`, `Broad leaves`, `Tall stem`, `Deep roots`) aligned right beside `Place` and `Site` on the seed screen, added `Action::Start(usize)` and four Guide entries (`start_balanced`, `start_leaves`, `start_stem`, `start_roots`), updated `What's new` (`0.0.33`), and ticked the item on `ROADMAP.md`.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 175 passed, 0 failed, 1 ignored (including `sprout_start_splits_reserves_with_real_tradeoffs`).
- Smoke: `--smoke-test --shots` (inspected `0a_choose_seed.png`: `Place` + `Site` + `Start` align cleanly on one row at 1600x900) and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.32 (version 0.0.32): two payoff/cost tests for every older DNA value + missing trade-offs wired
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.31`.
- **Two tests per older DNA value (`src/sim/acclim.rs`)**: added 18 payoff/cost unit tests covering all 9 older values listed on `ROADMAP.md` (`RootShare`, `ShadeStretch`, `LeafPower`, `LeafLife`, `InternodeLength`, `Branching`, `Leader`, `WoodDensity`, `SeedNumber`), verifying one condition where high wins and one where high loses.
- **Wired 4 missing midpoint-neutral trade-offs (`src/sim/plant.rs`)**:
  - `WoodDensity`: `branch_storm_risk` now scales stem strength by `wood_density / 0.55` (neutral at midpoint 0.55) so dense wood genuinely resists storms.
  - `LeafPower`: leaf maintenance respiration scales by `0.6 + 0.4 * leaf_capacity` (neutral at 1.0) so high-capacity sun leaves lose sugar in deep shade.
  - `LeafLife`: leaf carbon construction cost scales by `0.85 + 0.3 * ((leaf_life - 90) / 310)` (neutral at midpoint 245 days) so tough long-lived leaves cost more sugar to build.
  - `RootShare`: `shoot_drive` scales by `1.375 - root_share` (neutral at midpoint 0.375) so roots-first genuinely slows shoot growth in rich open sun.
- **Housekeeping**: removed tracked `tools/__pycache__`, ticked the DNA tests item in `ROADMAP.md`, bumped `Cargo.toml` to `0.0.32`, and added the `0.0.32` What's new line in `src/game/guide_text.rs`.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 174 passed, 0 failed, 1 ignored.
- Smoke: `--smoke-test --shots` and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.31 (version 0.0.31): 10 new/updated mature hero & habit cards + mango life-stage strip
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, branched from `origin/0.0.30`.
- **New mature hero & habit cards (`tools/make_paper.py`, `assets/paper/`, `assets/paper/plain/`, `assets/paper/split/`, `src/game/paper_cards.rs`)**: cut 9 newly added hero/habit pairs (`Anacardium occidentale`, `Cananga odorata`, `Hura crepitans`, `Macaranga gigantea`, `Mangifera indica`, `Mauritia flexuosa`, `Roystonea regia`, `Socratea exorrhiza`, `Spondias mombin`) plus a matched flowering/plain pair for `Cinchona officinalis` (split from `cinchona_officinalis_habit(1).png`), bringing the game to 22 species with matched mature hero and habit cards. Swapped in the new 4-stage `mangifera_indica_life.png` for mango's younger stages (and skipped `psychotria_viridis_habit.png` until it has a hero/life card). Regenerated and repacked all 118 split cards in `assets/paper/split/`.
- **Pale-bark & bottom-caption cutout fixes (`tools/make_paper.py`)**: updated `main_plant` to detect cool/textured pale grey trunks (`Roystonea`, `Socratea`, `Cananga`, `Hura`, `Macaranga`) against each card's border paper tone, tightened `refine_cutout` shadow rejection so smooth bark and bronze seedling leaves stay solid, and tightened bottom-caption trimming + largest-component filtering so Latin captions under root mounds are cleanly stripped.
- **Guide & version (`Cargo.toml`, `src/game/guide_text.rs`)**: bumped to `0.0.31` and added the `0.0.31` What's new line.
### Checked
- Visually audited all 10 new/updated hero|habit pairs on a cream contact sheet (`workspace\review_0_0_31_mature.png`) and the 4-stage `Mangifera_indica.png` strip.
- `cargo build`: 0 warnings.
- `cargo test --lib`: 156 passed, 0 failed, 1 ignored.
- Smoke: `--smoke-test --shots` (inspected `9a_rainforest_close.png`, `9b_rainforest_plot.png`) and `--smoke-test --saves` twice (save + Continue): all exited 0.

## 2026-12-12 [Gemini], branch 0.0.30 (version 0.0.30): Mauritia flexuosa organ kit (all 6 starter species), slender tall trees, sculpted wildflowers & Woodland 3D plant
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`.
- **All 6 starter species have bespoke organ kits (`tools/make_organs.py`, `src/game/organs.rs`, `src/game/organ_cards.rs`)**: added `Mauritia flexuosa` (fan-leaf frond + ringed palm bark cut from `Mauritia_flexuosa_hero.jpg`), bringing the library to 48 kits; updated `organs::tests::every_starter_species_has_a_kit` to verify every species in `SPECIES`.
- **Grounded 3D textured player plant in Woodland too (`src/game/plant_render.rs`)**: `wanted_kit` now activates whenever `PaperLook` is on (both Rainforest and Woodland), while `--classic` / Paper Look Off keeps the drawn leaves.
- **Slender tall tree proportions (`src/game/paper.rs`)**: `place()` gently nudges horizontal `scale.x` on tall `Form::Tree` neighbours (`stage >= 2`) toward their real simulated `crown_r / height` slenderness (clamped to `0.76..1.12`) so emergent trunks read as tall and graceful instead of squat.
- **Sculpted botanical wildflowers (`src/game/scene.rs`)**: replaced flat geometric 5-point stars on crossed planes with gently curved 3-sided stems, arching basal leaves, green sepal calyxes, and 6 cupped, shaded botanical petals with domed golden centres.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 156 passed, 0 failed, 1 ignored.
- Smoke: rainforest `--shots`, woodland `--shots`, and rainforest `--saves` twice (save + Continue): all exited 0. Inspected `Mauritia_flexuosa_leaf.png`, `Mauritia_flexuosa_bark.png`, `rf1_seedling_close.png`, `rf6_wet_season_plot.png`, and woodland `2_plant_summer.png`.

## 2026-12-12 [Gemini], branch 0.0.29 (version 0.0.29): grounded 3D textured player plant, clean de-papered cutouts, cohesive swaying neighbours, Rainforest first & species picker
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`.
- **Clean de-papered, de-fringed cutouts (`tools/make_paper.py`, `tools/make_organs.py`)**: removed the destructive `MaxFilter(7)`/`MinFilter(7)` closing that bridged narrow cream-paper gaps between fine twigs, leaflets, and palm pinnae; added bark-safe interior cream-paper pocket removal (`std < 0.025` so pale textured bark like *Hevea* stays solid), distance-transform RGB edge decontamination (eliminating white/cream halos on both paper neighbours and organ leaves), and slimmed `add_cardboard_edge` to a subtle 1 px exterior-only bevel (flood-filled so interior branch gaps stay transparent). Regenerated all 59 paper strips, 13 mature hero/habit strips, and 47 organ leaf kits.
- **Cohesive, seam-free paper neighbours (`tools/make_paper.py`, `src/game/paper.rs`)**: replaced misaligned 2x2 rectangular canopy slices and per-block random scales with uniform `1.0` scale, single whole-plant cards for herbs/understory/seedlings, and trunk + 1 unified organic crown pivoted at the true trunk fork/crownshaft neck (with 14 px overlap) for trees/shrubs/palms. Upgraded `block_mesh` to a 4x4 smooth dome camber with base AO and coordinated, gentle crown sway (zero horizontal white bars or scissor seams).
- **Grounded 3D textured player plant (`src/game/plant_render.rs`, `src/game/marker.rs`)**: solved the floaty/sticker look with a Metroid Prime 3-style low-poly textured 3D frame: sculpted 5-lobe 3D root flare and buttress collar anchored into the soil with ground-contact AO; soft directional contact shadow under your plant in `marker.rs`; real 3D tapered 3-sided petioles connecting stem-to-leaf with zero gap; 5-column cupped/cambered 3D leaf meshes with baked hemisphere + key-light + crown-depth AO shading; and painted bark wrapped onto all woody stems (`textures::BARK` fallback when a species has no macro bark).
- **Rainforest first & species picker (`src/sim/biome.rs`, `src/sim/species.rs`, `src/game/mod.rs`, `src/game/choose.rs`, `src/game/widgets.rs`, `src/game/smoke.rs`, `src/game/guide_text.rs`)**: moved Rainforest to `Biome::ALL[0]` and made it the default starting biome (pre-0.0.15 saves still deserialize as Woodland); added a compact `Species` row (`Any` or any of the 6 species, backed by `SpeciesRow::random_dna`) and species labels on every seed card. Updated Guide (`health_colours`, `whats_new`) and removed accidental `tools/__pycache__`.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 156 passed, 0 failed, 1 ignored (added `random_dna_for_a_species_stays_in_its_ranges_and_resolves_to_it`).
- Smoke: rainforest `--shots`, woodland `--shots`, and rainforest `--saves` twice (save + Continue): all exited 0. Inspected `0a_choose_seed.png`, `rf1_seedling_close.png`, `rf2_wet_season.png`, `rf5_wet_again_close.png`, and `rf6_wet_season_plot.png`: Rainforest first/default and species picker fit cleanly at 1600x900; player plant shows grounded root flare, contact shadow, 3D petioles, and sculpted cupped leaves; all horizontal tree seams and trapped cream blobs are gone.

## 2026-12-12 [Gemini] (finishing [Claude]'s WIP), branch 0.0.28 (version 0.0.28): species organ cards (leaves and bark) for your plant
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_TARGET_DIR=E:\dev\ai_clones\Phloem\target`, `CARGO_BUILD_JOBS=4`), in `E:\dev\ai_clones\Phloem\workspace\claude-organs`, fast-forwarded onto `origin/0.0.27` (`711e758`).
- Took over Claude's partially completed organ-card work (`tools/make_organs.py`, `src/game/organs.rs`, `src/game/organ_cards.rs`, `assets/organs/`, and integration in `plant_render.rs`, `paper.rs`, `signals.rs`, `gaea.rs`, `guide_text.rs`).
- Audited all 47 generated species kits visually via `--review` contact sheets: fixed `Bertholletia excelsa` and `Lecythis pisonis` bark boxes (auto-pick had selected fruit/nut pods instead of their bark panels), tightened `Coffea arabica` bark crop to remove a left cream sliver, added 10 missing bark panels (`Hura crepitans`, `Mangifera indica`, `Cinchona officinalis`, `Annona reticulata`, `Couroupita guianensis`, `Dracontomelon dao`, `Macaranga gigantea`, `Manihot glaziovii`, `Spondias mombin`, `Tetracera scandens`) so all four woody playable species wear their own real bark, and fixed upside-down/sideways leaf orientations on `Goeppertia insignis` and `Tetracera scandens`.
- Merged `origin/0.0.27` cleanly (resolved `guide_text.rs` What's new).
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib`: 155 passed, 0 failed, 1 ignored (including `organs::tests::*`, `guide::tests::*`, and `paper::tests::*`).
- Smoke: rainforest `--shots`, woodland `--shots`, and rainforest `--saves` twice (save + Continue): all exited 0. Inspected `rf1_seedling_close.png`, `rf2_wet_season.png`, `rf5_wet_again_close.png`, and `rf6_wet_season_plot.png`: real `Hura crepitans` spiny bark and veined leaves confirmed in-game.

## 2026-12-12 [Claude], branch 0.0.27 (version 0.0.27): DNA values, acclimation, species and offspring (DNA_DESIGN.md)
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home), in the worktree workspace\claude-wt (another AI still has uncommitted sim edits in the clone). Franz: "continue with the roadmap: work on the seed and DNA implementation now"; built in DNA_DESIGN.md's order of work.
- Step 1, gene table and read-by-name (src/sim/genes.rs): every value has a stable id, name, group, codon slot, low and high words, payoff, cost and what acclimates it. Systems read `dna.value(Gene::X)`; the old `gene(11)`/`gene(13)` reads (flowering age, seeds per fruit), the moniker readings, the biome species pools, the fungus suitor and the flower colours moved over. Two new values in slots 14 and 15: Foraging reach and Reserve margin; a string without them reads their middle, which is today's behaviour. Random DNA still draws only the first 14 genes from the random stream (the new ones are spun from those letters), so a world seed offers the same seeds as before. Seed screen: two new tendencies, Reach and Stores.
- Step 2, acclimation (src/sim/acclim.rs): each plant carries a small shift per value (saved, `#[serde(default)]`), capped at 0.15 of the range, building up over years and fading by half in about two years. `Plant::value(gene)` is the DNA value plus the shift; the traits are refreshed from it daily. Water caution: dry growing days raise it, wet ones lower it a little. Foraging reach: days the steered roots grow out and finds made out there raise it; a rest begun short lowers it. Reserve margin: a rest that ran short raises it; one that ended with more than its whole need left lowers it. What the values do: foraging reach widens the root zone (x0.85..1.15), lets steered roots go further and faster (x0.7..1.3), and lets the plant spend further into its stores (lower thrift line, root floor and fruit floor) while wide, thin roots cost more upkeep; reserve margin pulls sugar down harder as a store and raises the thrift line and the floor fruit leaves. At 0.5 every number is today's. Rare log lines tell when a shift has built up (what the plant does, never the value). Two tests per value (where high wins, where it loses), all passing. Guide: new topic Lineage with "Hardening over the years".
- Step 3, species table (src/sim/species.rs): Franz's first six species by binomial, each with its ways of living as rows of data (pollination: insects, wind, own pollen, spores; seed travel: animals, heavy drop with some carried off and buried, wind, bursting pods, water, ants; runners: none, stolons, rhizomes, corms; habit; flowering season) and a typical setting and range per value. Hura crepitans (pods), Mangifera indica (animals), Bertholletia excelsa (drop), Cinchona officinalis (wind), Mauritia flexuosa (water), Nephrolepis exaltata (spores and runners). Your plant's species is the one its DNA is closest to when it sprouts (saved as `Plant::species`; older saves have none and use the closest for their ways, with full ranges). The species range holds the acclimation; its own DNA value always stays inside. Flowers now follow the species' pollination (insects as before; wind and own pollen need no warmth) and flowering season; a fern makes no flowers and says so once. The left panel shows the species under the plant's name (tooltip: Guide "Species").
- Step 4, offspring (src/sim/offspring.rs), watch only: when your plant's ripe fruit falls (pods and winged seeds wait for a dry day), its seeds travel by the species' way (pods 2-11 m all round, animals 3-12 m, heavy drop under the crown with a quarter carried 2-8 m and buried, wind downwind of the plot's prevailing wind, water to the dampest of a few spots, ants to the richest); seeds off the plot, on rock or eaten (by the way's survival share) are lost. Each seed's DNA takes each value from the mother or the father (one copy), then moves up to 0.03, inside the species range widened to the parents' values. Father: the nearest grown plant of your line of the species within 15 m, else wild pollen from beyond the plot (the species' typical values give or take 0.15); own-pollen species are their own father. Seeds lie in the soil (`World::seed_bank`, saved) until a warm (over 12 C), damp growing-season day wakes them (4% a day); they take by light, seed size (big seeds more surely), burial and room, or are lost; they rot after 200-540 days by size. Sprouts become neighbours of your line (`Rival::lineage`: generation, mother, day, runner), drawn as their species (rainforest: its card) and grown as its habit. Grown plants of your line (over two years and a third of their form's established height) put their seeds through the same soil in the seeding window, fathered within the line where they can be. Runners: a species with them (Nephrolepis: stolons) roots a new plant with the same DNA a little established, every month or two in a growing season from its second year when it has sugar to spare; plants of your line do too. A fern makes no flowers: it sheds spores (weak seeds) on the wind once a season. Neighbourhood ledger: a "Your lineage" section (growing from seed and runners, tallest, generation; seeds in the soil, shed, sprouted, lost, died). Hover a plant of your line for its generation and origin; each wears a small warm halo (palette LINEAGE_HALO). Log: what each fall of seeds did, the first sprout and runner, sprouts after that, deaths of plants of your line over 1 m. Headless runs print a lineage line and the plant's species. Guide: Offspring, Runners, Species; Flowering and Neighbourhood ledger updated.
### Checked
- `cargo build`: no warnings. `cargo test --lib`: 141 passed, 1 ignored; the ignored a_world_plant_flowers_in_its_second_to_fourth_year also passes. New: gene table (2), DNA (2), acclimation (8, two per value), species (2), offspring (5).
- Hands-off 6 years: rainforest seed 3 (Hura crepitans) shed 474 seeds, 67 sprouted, 30 of your line growing, generation 2 reached; woodland seed 11 (Hura crepitans) 351 shed, 47 sprouted, 45 growing. Rainforest seed 8 (Cinchona officinalis, with and without autopilot) made no seed in 6 years (it did not flower; not looked into). Plants alive in all.
- Smoke: woodland and rainforest with --shots, and --saves twice (the second run continued day 744 and made its first seeds): all SMOKE OK. Looked at the seed screen (the two new rows fit), the rainforest plot with the Neighbourhood ledger (lineage section) and the species line under the name.
- Step 5 (first part), three more values with two tests each (slots 16 to 18, middle = before): Flowering eagerness (flowers younger, x0.7..1.3 of the age; more flowers and a bigger share of the spare sugar; fruit may draw further below the floor; a season whose fruit all ripened raises it, one that dropped most lowers it), Fungus terms (offers x0.4..1.6 the sugar for the same Fungus setting: a bigger share against a suitor, wasted sugar when the network has no more; nitrogen shortage raises it, plenty lowers it), Toxin strength (harm x0.5..1.5 and cost x0.6..1.4 a day; stronger than the middle leaks into its own soil and cuts the fungus's nitrogen by up to 60% at full Toxin; using Toxin raises it). Missing values read the neutral codon (32/63), now named `genes::MIDDLE`, and every new value's effect is measured from it, so older plants behave exactly as before. Seed screen: Flowering, Fungus and Toxins rows (fits at 1600x900). Guide: Tendencies and Hardening updated. 147 tests pass.
- Seen once each on two fresh exe copies: the very first smoke screenshot (the seed screen) came out black; the same exe's next run was fine. Looks like a cold start, not this change; worth watching.
- Root steering, after Franz's test ("it resists when I turn it, and nothing explains why"): a new direction no longer drags the far end straight across at 2 cm a day. The roots swing round the stem at the reach they have, about 14 degrees a day (a quarter turn in about a week), for a little sugar; only growing further out stays slow (2 cm a day, paid from the stores). Rock in the spot's direction stops them short of it. `Plant::steer_state` (not saved) names what they do or what holds them back (turning, growing out, at the spot, at the reach, resting, cold, short of sugar and how much, rock and how far); the soil's hover in Below shows it as "Roots now: ..." and the log says each hold-up once per spot. Guide "Steering roots" lists every rule. New test: a quarter turn keeps the reach and takes at most 10 days.
- Step 5 (second part), the last two new values with two tests each (slots 19 and 20, middle = before): Hardening speed (hardens to the cold x0.4..1.6 as fast; above the middle, hardened tissue grows up to 35% slower; no acclimation, as designed) and Ready defence (at and above the middle the Defence setting is kept up all the time, above it some always-on defence up to 0.25 too; below the middle only part of the setting is there until an attack: each colony or bite raises `Plant::induced`, saved, which fades about 3% a day; attacks raise the value, quiet growing days lower it). Seed screen: Hardening and Defence rows (16 rows fit at 1600x900). Guide: Defence explains what ready defence does to the setting; Tendencies and Hardening updated. 152 tests pass.
- Guide scrolling (Franz: "fix the scroll thing with the Guide"): the page used to clip anything past the panel. Now a reusable scroll area and scroll bar (widgets.rs `scroll_area`, `scroll_bar`): mouse wheel over it, Page Up / Page Down, Ctrl+Home / Ctrl+End, drag the thumb, click the track for a page; the bar hides when everything fits. The Guide's page and its entry list both scroll (so a topic may hold any number of entries), and the panel is 82% of the window high. Tests: body limit raised from 400 to 3000 words, the 14-entries-per-topic cap removed (tooltips keep their 60). Choosing an entry now also shows its own topic's list. Ctrl+Home no longer also sends the camera Home. Smoke: a long entry (Steering roots) shot at its top (6_guide) and scrolled to its end (6b_guide_scrolled), checked.
- Not tested: real mouse play; a fern player's runners in a full game (only in the unit test); the halos of your line on screen (no offspring in the smoke runs' shots).

## 2026-12-12 [Claude], branch 0.0.26 (version 0.0.26): Franz's hero and habit cards as the mature stage
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home), in the worktree workspace\claude-wt. Franz added single-plant cards in workspace\new flow assets: genus_species_hero.png (the plain mature plant) and genus_species_habit.png (the same plant flowering and fruiting, drawn at the same size and place, often with labels and inset sketches to cut away). More are coming, then the younger stages.
- tools/make_paper.py --mature (also run at the end of a full run): for each species with a hero card, the mature stage of a new plain strip (assets/paper/plain/) is the hero; with a habit card, the painted strip's mature stage is the habit. Both are cut with one box and one scale so the plant does not jump when it flowers. The plant is the biggest group of plant pixels (labels, titles and inset sketches stand apart); grey lettering rows under the mound are trimmed. The mature stage's fill and blocks are planned on both outlines together. PHLOEM_NEW_CARDS points at the folder (default workspace\new flow assets).
- Game: PaperCard.plain; the plain texture starts from the drawn plain strip, and the runtime split still cleans its younger stages. The blooms export keeps the habit's mature stage whole.
- This run: 13 species (12 hero and habit, Cinchona hero only). assets/paper/split regenerated.
- Smoke: new shot rf18_blooms_on (Blooms forced On at frame 326 to 334).
- Coffee stays retired (Franz: remove it); its slot in the table can go to the first new shrub, which keeps saved games loading.
### Checked
- --mature run, looked at hero against habit for Hevea, Annona muricata, Couroupita, Euterpe, Amorphophallus, Gardenia, Lecythis, Licuala on a paper background: labels and the loose sprig gone, pairs the same size.
- Rainforest smoke with --shots: SMOKE OK; rf6 (plain) and rf18 (blooms on) look right.

## 2026-12-12 [Claude], branch 0.0.25 (version 0.0.25): plain paper cards, flowers and fruit in season
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home), in the worktree workspace\claude-wt (another AI still has uncommitted sim edits in the clone). Franz: on the cardboard plants other than the player, take the flowers and fruit off and keep them as separate art; the plain form is the neutral one; the numbers adjustable in developer mode. Then: drop the coffee plant (too garish; understory species are coming instead).
- src/game/bloom_split.rs: each card strip is split by colour into the plain plant and its blooms. Blooms: reds and pinks, oranges and yellows (bright and saturated, so not bark), blues and violets, and cream petals thick enough (petal size) not to be a leaf's paper edge; never inside the cut-out's paper edge, specks ignored, a bloom widened to its outline and taking its own paper outline; only from the young stage on. Each cut patch is filled with real texture copied from the nearest clean spot (leaves stay leaves); fruit hanging in the open becomes air, and small floating bits left beside it go too. A stage that is mostly bloom (Rafflesia, a flowering Amorphophallus) keeps its art; species whose colour is their leaves or traps (sundews, pitcher plants, blushing bromeliad, caladium, copper and Amazonian Alocasia, peacock Calathea, Goeppertia) are never split.
- In the game the split runs on a worker thread at the start and whenever a number changes; neighbours wear the plain card, and the painted card (with blooms) in the six weeks before their species sets seed (old and healthy enough) and from seeding to the year's end in a year they seeded; seedlings and saplings never. The understory flowers in the wet season, a third of it at a time.
- Gaea: Paper flowers and fruit: Blooms Auto/On/Off, minus/plus for all 13 numbers (cards recut at once, "Cutting cards n/59"), Defaults, Save cards (every card plain and blooms-only as PNG, plus the numbers, into "card art" next to the game).
- Art: assets/paper/split/ holds every card plain and blooms-only at the default numbers (Genus_species_plain.png, _blooms.png, split.txt), packed like the strips by the new tools/pack_split.py. New command line: `phloem --split-cards DIR`.
- Coffee: retired, not deleted (saved games refer to cards by position): flora.rs RETIRED list (also written by make_paper.py); new neighbours never get it, and a species wearing it is given another shrub when a game loads.
- Parked (not committed): Franz's earlier "no 14 m limit" work, at workspace\probes\height_physics_wip.diff in the clone: a taller light grid (fine to 15 m, 1 m layers to 125 m, rays stop at the highest leaf), hydraulic and buckling limits instead of max_height, pipe-model sapwood upkeep, recalibrated wood costs. A 60-year probe showed trees could not pass ~8 m even with the cap gone (carbon-starved), which the recalibration addresses; not yet balanced.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: see the commit.
- `--split-cards` on all 59 cards; looked at mango, cannonball tree, ylang-ylang, Phalaenopsis, gardenia, wild poinsettia, Licuala, Calathea, Vanda on a paper background. Known: gardenia's tan-shaded white stars and green or black berries stay (same colours as leaves or edges); the Vanda loses its flower spike entirely.
- Rainforest smoke with --shots: SMOKE OK; the plot shows plain cards, the Gaea panel shows the new section.

## 2026-12-12 [Claude], branch 0.0.24 (version 0.0.24): copy text, light gaps
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home), in the worktree workspace\claude-wt (another AI still has uncommitted sim edits in the clone). Franz: "continue on the other stuff", working through the open items until he says stop.
- Ctrl+V pastes (first line, up to the length limit) and Ctrl+C copies in the seed screen's Name box and the Save as box; other Ctrl keys no longer type into the seed name.
- Right-click copies text (src/game/copy.rs, his standing rule against uncopyable text): over any panel (log, Neighbourhood ledger, Guide, Settings, Gaea) the whole panel's text, laid out as on screen; over a seed card its text; elsewhere what the hover box shows (leaf, node, neighbour, soil). A right-drag still turns the camera (only a click that moves under 6 px copies). Uses Bevy's own clipboard (bevy_clipboard, already in the build). A toast says what was copied. Guide entry "Copying text".
- Light gaps (src/game/gaps.rs): when a neighbour at least 3 m tall dies on the plot, a warm sunfleck lies on the floor where its crown was and a soft shaft leans toward the sun. Brightness comes from the light field at the floor there, so it dims on cloudy days, fades as other crowns close the hole and goes after about 400 days; up to 8, nearest first; Above only, daytime only. Hovering the sunlit floor of a gap (Above) shows when the tree fell and how much sun reaches the floor there. Guide entry "Light gaps". Note for later: a textured material rewritten every frame was never drawn, so alphas change only in visible steps.
- First-season milestones (src/game/milestones.rs, ROADMAP 0.0.19): log lines for the first true leaves, the first branch, the first time a young plant (first 400 days) comes through each kind of weather, height marks (50 cm, 1, 2, 5, 10, 20 m) and each shading neighbour it grows past. Read from the plant's state day by day, so nothing new is saved; after a load the watch starts fresh and repeats nothing. Game-side only, so no clash with the sim work in progress. Guide: Event log entry.
- Paper look (art item 2, the 3D rocks next to paper cards): stone and wood pieces of the ground (scene rocks and logs; prop boulders, pebbles, termite mounds, stumps, branches, root ridges) get a cream die-cut edge like the cards: an inverted hull 3 cm wider, unlit PAPER_EDGE, front faces culled, only while the paper look is on. Checked that the cream zigzag seen in Below was already there without the edges.
- Below: the ground was cut away by whole cells, so a zigzag of backdrop showed between the cut face and the floor (cream in the paper look); ground triangles are now clipped at the cut plane, and the cut face follows the drawn floor (new `scene::floor_height` / `floor_at`, the same two-triangle surface as the ground mesh) instead of the flat cell height. The halo, toxin/fungus/root signs, gap pools, paper cut-outs and their shadows, the understory cards and snails now stand on that same surface. Snails no longer crawl on the cut-away ground in Below.
- Ground cover (art item 2, "dark confetti"): grass and fern tufts are unlit and tinted by the daylight in every look, as the paper look already did, so ambient occlusion and the shaded backs of the crossed cards no longer turn them into dark blots across the woodland plot. Trade-off: tufts no longer darken in tree shadows.
- Below: the cut-away half of the box had no floor, so the roots drawn in front of the cut (yours and the neighbours') hung over the backdrop; the cross-section now carries a plain deep-soil floor at the slab's bottom out to the plot's edge (laterite in the rainforest, bare soil in the woodland, no map colours or fog).
- The halo glows softer at night (its unlit glow was the brightest thing in a dark plot). The event log is capped at 186 px high and shows only as many whole entries as fit (a word-wrap estimate, 56 characters by 10 lines), so long lines no longer push it up over the plant panel or end cut in half.
- Smoke: a shot's zoom and time are set 8 frames ahead but never before the previous shot is taken; 3c_fruit_a's setup had turned 11_summer_night into a noon shot.
- Smoke: the woodland 17_fungus_trading shot moved from frame 240 (winter, nothing traded) to 326, with trading switched on for it.
- Paper look: a cut-out at the very front of a close view (taller than 40% of the screen, its foot in the bottom fifth) turns see-through like those in front of your plant, so the floor stays readable.
- Storm-broken limbs (ART_HANDOFF backlog 1, src/game/fallen.rs): branches a storm snaps off your plant lie on the ground at its foot, wood and withering leaves, for 30 days, sinking away over the last 6; read game-side from phytomers that died while a storm blew (nothing saved). Smoke: the storm breaks branches at frame 287 and a close shot (18_storm_branches / rf17_storm_branches) at 291, plus a "SMOKE storm-broken branches lying=" line.
- Milestones: "first true leaves" only in a plant's first 90 days (it fired again when leaves came back in the second spring).
- Smoke: the inner view now turns off at frame 148, so 2_plant_summer no longer shows it.
- Smoke: new shot rf16_light_gap (rainforest, frame 322, centred on the nearest lit gap) and a "SMOKE light gaps open= lit=" line.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 116 passed, 0 failed, 1 ignored.
- Smoke: rainforest seed 7 with --shots and woodland with --shots both SMOKE OK (7 and 8 lit gaps). Looked at rf16_light_gap, rf6_wet_season_plot and 4_whole_plot: the sunfleck reads as a warm patch, shafts are faint, nothing stands outside the plot.
- Not tried with a real mouse: right-click copy (the clipboard needs a real desktop session).

## 2026-12-11 [Claude], branch 0.0.23 (version 0.0.23): graphics from Franz's play feedback
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home). Another AI was editing src/sim in the clone E:\dev\ai_clones\Phloem at the same time, so this work was done in a git worktree inside it (workspace\claude-wt, git-ignored, same target folder) and only game files were touched. Franz: eight graphics points plus the fog.
- Merge: Gemini's cardboard diorama (origin/0.0.21, never merged to main) merged into main's 0.0.22. paper.rs keeps the seedling card for six months, then species-scaled stages; What's new shortened under the word limit; two rival tests given an age past the seedling look.
- Meters and sliders: every meter and slider carries its value, 0 to 100, written on the bar (meters now as tall as the sliders). Tooltips no longer end in "Key: ..." (the keys stay in the Guide).
- Your plant stands out: a soft green halo on the ground under it, as wide as its leaves spread, at every zoom (the old UI ring sat off the base on raised ground and faded when zoomed in); a dark ink outline under every leaf; paper cut-outs softened a little toward the paper; cut-outs standing in front of your plant on screen turn see-through (`PaperVeil`).
- Below, steering by sight (signals.rs): a dashed ring for how far the roots reach, a reticle and path to the target, a red cross where rock blocks the way, a preview under the mouse (gold, amber beyond reach, red for rock), red crosses on rocky cells, and blue and green rings on the few dampest and richest cells the roots have felt.
- Inner view (button on the plant panel, key I, or while Ctrl is held): your leaves fade to see-through and each shoot with aphids gets a red outline and pin.
- Fungus: the network's threads on the ground (in the soil in Below), a bundle from your roots to it, brighter while you trade with gold and green beads running along it, and the suitor's rose threads, glowing when it outbids you.
- Day length: a strip of 26 fortnight bars in the top bar (today's gold) and "12.3 h, longer".
- Toxin: a pulsing violet ring and dashes; neighbours being weakened turn violet (paper look) with wisps rising; a violet cross for 40 days where one died. New shoots: green pins for their first six months, pulsing while only days old (24 nearest within 10 m).
- Dry season: drought-deciduous paper trees drop their canopy blocks with their real leaf area; the blocks lie browned at their foot and go back up with the rains. (Shrinking the evergreen ones was tried and dropped: it opened white seams between the blocks.)
- Fog: the mist is soft-edged, lies lower, only on damp mornings and after rain (no all-day haze in the rainforest any more), parts round your plant and fades when zoomed in. Unexplored soil on the Water and Nitrogen maps is a grey fog over the ground, thinner at the edge of what the roots know.
- Guide: marker, meters, stomata, Below, Inner view (new), Day length (new), fungus, toxin, other plants, dry season, moving the view, life on the ground, What's new 0.0.23. Version 0.0.23.
- Checks: `cargo build` 0 warnings; `cargo test --lib` 111 passed, 1 ignored (new: gauge numbers, day length, canopy blocks fall and lie at the foot, toxin signs only on small neighbours in reach, rock on the way). Smoke: rainforest and woodland `--shots` OK (looked at the new shots: inner view, fungus trading, toxin, Below, dry season, halo and outline); rainforest `--saves` twice OK (continued at day 772). Not tested: real mouse play (hover preview in Below, the Inner view button, Ctrl), only through the smoke test.

## 2026-12-11 [ChatGPT], branch 0.0.22 (version 0.0.22): rival seedlings
- `tree_shapes.rs`: the shared classic seedling crown now has exactly two opposite cotyledon leaves; its four shared variants differ only slightly in angle and size.
- `rival_render.rs`: new rivals keep that look for the first 180 days, regardless of height or growth form. The age rule has a boundary unit test; the existing renderer test now checks that a tall but young rival remains a seedling.
- `paper.rs`: for the same first 180 days, a rival wears the seedling stage of its own species card; after that, the existing height-based sapling, juvenile and mature stages apply. The simulation is unchanged.
- Guide: explained the two-leaf start and the paper life-stage cards; added the 0.0.22 What's new line.
- Checks: not built or tested, as instructed. Source was reviewed against the Bevy 0.20.1 mesh and material patterns already used in the project. The new unit tests are committed but have not been run.

## 2026-12-11 [Gemini], branch 0.0.21 (version 0.0.21): cardboard diorama Phase 4 (botanical species database + clickable field-guide cards)
Shell: PowerShell in the clone E:\dev\ai_clones\Phloem (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_BUILD_JOBS=4`). Franz: continue to Phase 4.
- `src/game/species_db.rs` (new): botanical database covering all 59 `FLORA` species with accepted binomial, common name, family, per-species `GrowthHabit` (`Tree`, `Vining`, `Herbaceous`, `Air` for epiphytes/ferns/orchids/parasites/carnivores taking nitrogen outside soil) regardless of genus, literature `min_height_m` / `max_height_m`, and short field-guide notes.
- `src/game/paper.rs`: `stage_thresholds` now scales life-stage height thresholds proportionally to each species' literature `max_height_m` when present.
- `src/game/interact.rs`, `src/game/neighbours.rs`, `src/game/widgets.rs`: left-clicking a neighbour opens `SpeciesCardPanel` (`SelectedSpeciesCard`, `Action::CloseSpeciesCard`) showing its binomial, common name, family, growth habit, literature height range vs. current height, moniker, and note.
- `SPECIES_WORKFLOW.md`, `ROADMAP.md`, `src/game/guide_text.rs`: ticked Phase 4, added `species_card` Guide entry, updated `What's new` 0.0.21, and linked `species_db.rs` in the new-species workflow.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib game::`: 31 passed, 0 failed (including `every_flora_species_has_valid_db_entry` and Guide word-limit checks).
- Smoke: `cargo run -- --smoke-test --shots workspace\paper_phase4` -> `SMOKE OK` (420 frames, avg 59.65 ms including 2 simulated days/frame).

## 2026-12-11 [Claude], branch 0.0.21 (version 0.0.21): the nitrogen pinch
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home), in the clone E:\dev\ai_clones\Phloem (shared with Gemini, who works on the graphics: only my files committed). Franz: step 1 of his build order, nitrogen as a real bottleneck.
- bloom.rs: a flower bud costs 0.004 g nitrogen, a fruit 0.05 g over its seven weeks (seeds are rich in protein). Flowers and fruit only use nitrogen above `Plant::n_floor`, 80% of what the leaves need; how many buds form is limited by the spare nitrogen as well as the spare sugar, and young fruit short of nitrogen is dropped like fruit short of sugar (`Bloom::dropped_n`, saved, `#[serde(default)]`). Log: when nitrogen holds the flowers back, when a ready plant is too short of nitrogen to flower, and whether dropped fruit lacked sugar or nitrogen. Leaves already cost nitrogen (regrowth after snails, storms or leaf fall included).
- soil.rs: drainage leaches up to three times as much nitrogen on very wet days (60 mm and more) as before; what leaves the deepest layer is lost.
- world.rs: during soaking rain and early rains the nitrogen in the litter and topsoil of your root zone is tracked (`World::washout`, saved); when the rain ends the log says how much was washed out (from 5%).
- Guide: Flowering explains the nitrogen; What's new.
- Probe (20 games, 5 years, release; saved as workspace\probes\nitrogen_pinch_probe.rs): rainforest heavy rains wash out 5 to 12% of the root zone's top nitrogen each; nitrogen now limits the flower count there (seeds per game fell, for example 105 to 35 and 66 to 12), first seeds at the same ages as before; the woodland's soil and leaf resorption keep it rich, little change (one game dropped 3 fruit for nitrogen).
- Checks: `cargo build` 0 warnings; `cargo test --lib` 104 passed, 2 ignored (new: fruit needs nitrogen beyond the leaves' floor; a soaking day washes more out of the top than the same rain over three days). Smoke: rainforest `--shots` OK, `--saves` twice OK (continued day 803 to 1633), woodland OK. Two Phloem windows were open (Franz or Gemini), so the running target\debug\phloem.exe was renamed aside to build; frame times are inflated by them.

## 2026-12-11 [Gemini], branch 0.0.21 (version 0.0.21): cardboard diorama Phase 3 (shape-guided modular blocks + stop-motion growth)
Shell: PowerShell in the clone E:\dev\ai_clones\Phloem (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_BUILD_JOBS=4`). Franz: continue to Phase 3.
- `tools/make_paper.py`, `src/game/paper_cards.rs`: added `plan_blocks` (plus `--blocks-only` fast mode) to analyse each cut-out's silhouette and export shape-guided `PaperBlock` cut-plans (`rect`, stem/branch `pivot`, `z` depth layer, `role`, `order`) per stage: 2-3 petiole/leaf blocks for broad-leaved herbs/understory, trunk + frond-fan blocks for palms, and stage-scaled leaf/twig/branch/canopy blocks for trees and shrubs.
- `src/game/paper.rs`: replaced single-quad `stages` with pre-built curved/V-folded `block_meshes` centred at each block's `pivot`. `PaperPlant` and `Understory` act as invisible root anchors holding `PaperBlockNode` children; `block_growth_scale` pops and scales canopy/branch blocks in 6 discrete stop-motion steps with per-individual variation, and `animate_paper` adds independent secondary sway per block around its pivot.
- `ROADMAP.md`, `src/game/guide_text.rs`: ticked Phase 3 and updated `What's new` 0.0.21.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib game::`: 30 passed, 0 failed.
- Smoke: `cargo run -- --smoke-test --shots workspace\paper_phase3` -> `SMOKE OK` (420 frames, avg 84.46 ms including 2 simulated days/frame). Inspected `9a_rainforest_close.png` and `9b_rainforest_plot.png`.

## 2026-12-11 [Gemini], branch 0.0.21 (version 0.0.21): cardboard diorama Phase 2 (breeze sway + cursor rustle)
Shell: PowerShell in the clone E:\dev\ai_clones\Phloem (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_BUILD_JOBS=4`). Franz: continue to Phase 2.
- `src/game/paper.rs`: added `PaperSway` (weight scaled by plant height so understory ferns/herbs move briskly and tall canopy trees sway gently) and replaced `face_camera` with `animate_paper`. Each cutout pivots from its ground base (`y = 0`) in travelling world-space breeze waves (stronger on cloudy days) and springs away/wobbles back when the cursor sweeps nearby (`Hover::cursor` raycast onto the focus plane).
- `ROADMAP.md`, `src/game/guide_text.rs`: ticked Phase 2 and noted breeze sway and cursor rustle in `What's new` 0.0.21.
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib game::`: 30 passed, 0 failed.
- Smoke: `cargo run -- --smoke-test --shots workspace\paper_phase2` -> `SMOKE OK` (420 frames).

## 2026-12-11 [Gemini], branch 0.0.21 (version 0.0.21): cardboard diorama Phase 1 (die-cut edges, folded cards, sun-stretched shadows) + species workflow
Shell: PowerShell in the clone E:\dev\ai_clones\Phloem (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_BUILD_JOBS=4`). Franz: work on the graphics portion (1080p 60 fps target) while Claude continues on gameplay/nitrogen; document the species workflow and four per-species habits (Tree, Vining, Herbaceous, Air) regardless of genus.
- `tools/make_paper.py`: added `add_cardboard_edge` to bake a 2-3 px warm kraft/cream die-cut rim with top-left bevel highlight and bottom-right shadow edge into all 59 regenerated species strips (`assets/paper/*.png`). `src/sim/flora.rs` unchanged (`git diff src/sim/flora.rs` empty).
- `src/game/paper.rs`: upgraded `stage_quad` from a flat 2-triangle quad to a shared 4x4 curved/V-folded card mesh (32 triangles) with warm/cool facet vertex shading (`ATTRIBUTE_COLOR`); added `PaperLean` for subtle hand-placed standee tilt; added `PaperShadowBase` + `paper_shadows` so floor shadows stretch and offset along the sun's ground direction.
- `SPECIES_WORKFLOW.md` (new), `ROADMAP.md`, `src/game/guide_text.rs`: documented the 4-phase cardboard diorama plan, the four per-species growth habits regardless of genus, and the step-by-step workflow for adding new species; updated `What's new` 0.0.21 (under 400 words).
### Checked
- `cargo build`: 0 warnings.
- `cargo test --lib game::`: 30 passed, 0 failed (including `entries_are_unique_and_short` and `every_form_has_a_card_and_strips_read`). (Note: in a full `cargo test --lib`, 99 passed; 2 pre-existing `sim::bloom` failures are from Claude's uncommitted `src/sim/*` WIP left untouched.)
- Smoke: `cargo run -- --smoke-test --shots workspace\paper_phase1` -> `SMOKE OK` (420 frames, avg 54.54 ms including 2 simulated days/frame on RTX 2080 Ti). Inspected `9a_rainforest_close.png` and `9b_rainforest_plot.png`: crisp die-cut cardboard edges, subtle folded-card shading, and grounded floor shadows confirmed.

## 2026-12-11 [Claude], branch 0.0.21 (version 0.0.21): the cards by binomial; rainforest neighbours are real species
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home), code in the clone E:\dev\ai_clones\Phloem; the cards renamed in place in Franz's Phloem folder (workspace\flow assets 2k, git-ignored). Franz: get the cards working with what we have, named Genus_species_kind.jpg.
- Cards: all 314 in workspace\flow assets 2k renamed to `Genus_species_kind.jpg` (kind life, hero, macro or habit; more of a kind `_p2`, `_p3`), the binomial read from the title printed on each card; mixed moss and lichen charts are `Mixed_mosses_lichens_macro`. Seven byte-identical copies moved to `_duplicates`.
- tools/make_paper.py: species listed by binomial with a common name and growth form; finds `{binomial}_life.jpg`; reads the cards from `PHLOEM_CARDS` (default workspace\flow assets 2k); strips are `assets/paper/{binomial}.png` with a 256-colour palette (looks the same, 13 MB for 59 species instead of 53 MB); writes src/sim/flora.rs (binomial, common name, form) and src/game/paper_cards.rs (strips, same order). 59 species cut (30 before): 16 trees, 5 palms, 4 shrubs, 17 herbs, 17 understory. Stage remaps where a first stage is only seeds or soil, a stage has a caption or is faded. Left out until reshot: Dracontomelon dao, Anthurium crystallinum, Platycerium bifurcatum, Sapria himalayana, Balanophora fungosa; no life card that cuts: Alocasia zebrina, Maranta leuconeura, Guzmania lingulata, Tillandsia cyanea. Lianas wait for a climbing form.
- Simulation: `Species::flora` (saved, `#[serde(default)]`): in the rainforest each neighbour species is a real one of its DNA's growth form (about one tree species in six a palm), a different one each, chosen from the world's seed (not the random stream), named by its binomial. Its plants grow in that form (`Rival::new_as`, seedlings too). Older rainforest saves get theirs on loading (`World::assign_flora`). The woodland keeps its made-up names (no cards yet).
- Game: each neighbour wears its species' card (paper.rs `card_for`); tooltips, the Neighbourhood ledger and fungus lines read "Hura crepitans, sandbox tree"; the log says "An Annona squamosa tree". Guide (Neighbours) and What's new updated.
- Checks: `cargo build` 0 warnings; `cargo test --lib` 102 passed, 1 ignored (new: rainforest neighbours are real species of their form, distinct, the same per seed, old saves get them, woodland none; every strip has a binomial). Smoke: rainforest `--shots` OK (looked at rf6: the cards and binomials in the log), woodland OK, rainforest `--saves` twice OK (continued day 758 to 1533).

## 2026-12-11 [Claude], branch 0.0.21 (version 0.0.21): DNA design draft
Shell: Git Bash through Claude Code on Franz's desktop PC, in the clone E:\dev\ai_clones\Phloem. Franz: offspring next (seeds and runners, watch only, playing as a seedling later as a choice); how seeds travel depends on the plant (wind, animals, exploding pods); DNA as values, each deciding how the plant responds to its surroundings with a payoff and a cost, so small decisions build up over time.
- DNA_DESIGN.md (new, draft for Franz to mark up, no code yet): three layers (species, DNA, expression); a catalogue of values, each with what it does, its payoff, its cost and what acclimates it (today's genes mapped in; new: foraging reach, reserve margin, flowering eagerness, hardening speed, ready defence, toxin strength, fungus terms); ways of living fixed per species (pollination, seed travel, runners, growth form, flowering season); acclimation within one life (capped, slow, fades); inheritance (two parents of the same species, small mutation inside the species range, a share of the mother's acclimation, runners as exact copies); build rules (one gene table, append-only codon slots, read by name, two tests per value: one where high wins, one where it loses); order of work; open questions.
- ROADMAP: DNA design added before offspring; offspring line now seeds and runners with travel from the species; the 0.0.19 early fungus item ticked (done as the 0.0.21 fungus contract).
- Checks: docs only, no build needed. No em dashes; line endings kept (new doc CRLF like the other docs).

## 2026-12-11 [Claude], branch 0.0.21 (version 0.0.21): steering the roots; first flower and seed
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs), in the clone E:\dev\ai_clones\Phloem. Franz: do the root steering and the early-game flower (ROADMAP 0.0.21 list).
- Root steering (src/sim/steer.rs, new): in Below, left click the soil to steer the roots there, click the same spot again to stop. `Plant::root_target` and `root_shift` (saved, `#[serde(default)]`): the far end of the roots grows toward the spot 2 cm a day while the plant grows, out to 0.3 m + 2.5 x root radius, for 0.2 g sugar per m per g of root, plus a small upkeep for stretched roots (0.002 g per g root per m a day); rock stops it (logged once); with no target the roots draw back for free. soil.rs `RootZone::build_toward`: the zone is a band from the stem to the far end, densest at the far end (no shift gives exactly the old disc, tested). Exploring, meeting the fungus and the toxin's reach now measure from the band. Log: arrived, as far as it can for now, rock. Autopilot: once a month while water or nitrogen is short, steers toward the richest (or dampest) explored soil in reach that clearly beats the soil at the stem, skipping cells behind rock.
- Below: steered roots lean out with a lead root to the far end; the cut plane moves back to keep them in view. A gold ring marks the spot, a faint line runs from the stem, a bead shows how far the roots have got (palette ROOT_TARGET). Soil tooltip: "Click to steer your roots here (d m from the stem; they reach r m for now)".
- Flowering (src/sim/bloom.rs, new): a plant flowers from an age set by its DNA (360 days for soft wood and many seeds to 900 for dense wood and few), with 300+ living nodes, 3 to 14 weeks into a growing season, if its stores exceed what the coming rest needs. Buds form at side tips in the best light (the leader only if there is no side tip); those tips stop growing and grow on again once the flower or fruit is gone. Count: up to (4 + 36 x fecundity) x Flowers, limited by 30% of the spare stores. Bud 10 days, open up to 10 days (insects on warm, dry days), fruit 50 days at 0.4 g sugar each (never drawing the stores below the rest's need; hungry fruit is dropped), ripe 12 days, then the seeds (1 to 8 a fruit) fall. Seeds are counted (`bloom.seeds`); they do not grow into plants yet. Old saves start counting seasons at the next real start. Flowers setting (saved, default 50%); Flowering line in the plant panel; node tooltips name the stage; log lines for the firsts and a season summary. Drawn on your plant: green bud, five petals in one of five DNA colours round a golden heart, round fruit green then one of four ripe colours (palette).
- Guide: new entries Steering roots, Flowers, Flowering; Below and Autopilot mention steering; What's new 0.0.21 (older lines shortened to stay under 400 words). ROADMAP: both items ticked, offspring from seeds added as the next step.
- Smoke test: steers the roots at frame 120 and prints the shift; puts flowers in every stage on the plant near the end for a close shot (15_flowers_close, rf11_flowers_close); prints the flowering state.
- An advisor review of the diff found: flowered tips never regrew (side branches went bare and were self-pruned), fruit could draw the stores down to 30% of the rest's need, old saves would flower late in the season, a wrong "rain and cold" summary after pruning, the autopilot aiming behind rock, and "arrived" never logged after "as far as it can". All fixed before the checks below.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 101 passed, 1 ignored (new: an unsteered zone equals the old disc; roots grow toward a target, pay, reach only so far, stop at rock, draw back free; old saves load unsteered with Flowers 50%; flowers open, set fruit and ripen into seeds; cold wet weather sets none; hungry fruit is dropped; pruning removes a flower; the log tells each first once; Flowers 0 makes none; flowering age by DNA; save round trip). The ignored `a_world_plant_flowers_in_its_second_to_fourth_year` (woodland seed 11, rainforest seed 3, 4 years) passes in release.
- Probe (workspace\probes\first_flowers_probe.rs, not committed), 5 years, seeds 3, 7, 11, 23, 42, both places, with and without autopilot: first seeds at age 1.3 to 4.8 years in 19 of 20 games (woodland mostly 2.2 years, rainforest 1.8 to 4.8); one struggling rainforest game on autopilot (seed 23) had not flowered by year 5 (stores thin). 21 to 427 seeds made. Ran before the review fixes (they change fruit dropping and late-season starts, not when plants first flower).
- Smoke: woodland `--shots` SMOKE OK (roots steered 1.0 m out), rainforest `--shots` SMOKE OK, rainforest `--saves` twice SMOKE OK (second continued from day 733 to 1494). Frame times this round are higher (74 to 116 ms) because a release build ran alongside. Looked at 3b_below_ground (woodland and rainforest: the steered roots, lead root and ring) and the flower close shots (rainforest: an open white flower; woodland: the run ends in winter, so the shot shows bare shoots).
- Not checked: clicking the soil in Below and dragging Flowers by mouse (Franz's part); a real woodland summer flower close-up in the smoke run.

## 2026-12-10 [Claude], branch 0.0.21 (version 0.0.21): early fungus contract
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: continue and follow the list (ROADMAP 0.0.21: early fungus contract next). Worked in the clone E:\dev\ai_clones\Phloem: the desktop folder is download-only since the autobuilder took Phloem on (vault AI\Autobuilder.md, pre-commit hook); the previous entry was pushed from the clone too.
- src/sim/fungus.rs: one fungal network per game (saved, `#[serde(default)]`; an older save lays it out the next day). It lies 3 to 4 m from the stem in a direction from the world's seed, grows 1.5 cm a day (1 to 3.5 m radius) and meets the roots in the first year (day 109 to 132 in the seeds tried). The log announces it and names the neighbour whose roots come closest as its suitor (a new one if it dies).
- Fungus setting (Plant::trade, `#[serde(default)]`): at full the roots offer what buys all the nitrogen the network gathers in a day (0.004 g + 0.003 g per m of radius, at 0.3 g N per g sugar), a small plant at most 0.05 g sugar per g of root; only what the stores can pay, nothing while resting. The suitor pays 0.01 to 0.03 g a day (more for roots-first plants). When both want more than the network gathers, it shares by payment. The nitrogen comes out of the network's soil. While you trade, the soil under the network counts as explored (Water and Nitrogen maps). A trade summary goes in the log every 30 days.
- Balance probe (workspace\probes\fungus_probe.rs, not committed): the first draft charged by root mass and big plants paid up to 130 g sugar a month; capped as above it costs about 1 g a year in the woodland, 6 to 7 g in the rainforest, and lifts the lowest Nitrogen reading in lean spells (one rainforest seed 0.11 to 0.33). Nitrogen is seldom short in these soils, so it is a choice, not a must.
- Autopilot: Fungus 60% while the Nitrogen meter is under 0.6 and the stores hold 1.2 times the rest's need; back to 0 above 0.9 or when the stores thin.
- HUD: Fungus slider under Toxin. A pale ring on the ground marks the network once met (brighter, with a thread to the stem, while trading). Neighbourhood ledger: a "Your fungus" section (today's sugar for nitrogen, the suitor's moniker and deal; panel 400 px wide). Rival tooltip: "Courts your fungus".
- Guide: new World entry Fungus (also the slider's tooltip); Neighbourhood ledger and Autopilot mention it; What's new 0.0.21 (older lines shortened to stay under 400 words).
- Smoke test trades with the fungus for the ledger shot and prints the trade.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 92 passed (new: the network meets the roots in year 1 in two woodland and two rainforest seeds; trading pays sugar for nitrogen, shows soil, stops in rest; a suitor's share follows what each pays and never exceeds what the network gathers; old saves lay it out and it survives a save).
- Smoke: rainforest `--shots` SMOKE OK (met day 128, trading 39 mg sugar a day for 9 mg nitrogen against a Wide Sprawler's 20 for 5), woodland `--shots` SMOKE OK (met day 109; winter at the shot, so no trade), rainforest `--saves` twice SMOKE OK. Looked at rf10_neighbours (fungus section) and rf6_wet_season_plot (the ring, faint between the trees).
- Not checked: dragging the Fungus slider and hovering by mouse (Franz's part).

## 2026-12-10 [Claude], branch 0.0.21 (version 0.0.21): neighbour monikers, Neighbourhood ledger, monikers on the seeds
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: continue and follow the list (ROADMAP 0.0.21: the art pass was done, so rival personalities and seed monikers next).
- src/sim/moniker.rs: a plant's character read from its DNA. Nine monikers: Fast Pioneer, Deep Drinker, Shade Lurker, Sky Racer, Slow Fortress, Careful Saver, Wide Sprawler, Root Miser, Steady Generalist (nothing stands out). Each scores the mean of the genes it names; it is never given when one of those genes leans the other way (below 0.4, where the seed screen names the opposite tendency), so a Deep Drinker is never cautious with water. In 2000 random seeds each turns up 114 to 372 times. Chemical Bully left out: neighbours have no root toxins yet.
- world.rs: `pressure` (saved, `#[serde(default)]`): per neighbour, week and month running averages of the shade it casts on your plant and its share of the water drawn from your root cells (root shares only on days that neighbour updated). `World::ledger` lists the top three of each with a trend (rising, steady, falling: week against month). Dead or faded neighbours drop out.
- src/game/neighbours.rs: Neighbours button at the bottom right opens the Neighbourhood ledger (name, form, moniker, share, trend; hover a line for what the moniker means). The top bar had no room: a button there pushed Guide off a 1600 px screen.
- Rival tooltip: moniker and its meaning under the name. Seed screen: each card is titled "The <moniker>" (tooltip explains), the two-tendency summary below it.
- Guide: new entries Neighbourhood ledger and Monikers; Seeds and Other plants mention them; What's new 0.0.21 (0.0.20 line shortened to stay under 400 words).
- Smoke test opens the ledger once (14_neighbours, rf10_neighbours).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 88 passed (new: monikers for neutral and extreme DNA, no moniker contradicts its genes, every moniker occurs; ledger names a new shader as rising, then steady, forgets it when it dies, survives a save).
- Smoke: rainforest `--shots` SMOKE OK, woodland `--shots` SMOKE OK, rainforest `--saves` twice SMOKE OK (second continued to day 1427). Looked at rf10_neighbours, 14_neighbours, rf2_wet_season (button in the corner, Guide visible again) and 0a_choose_seed (rainforest run; the woodland run's seed-screen shot came out all black once, the known one-off capture glitch).
- Not checked: clicking the button and hovering ledger lines by mouse (Franz's part).

## 2026-12-10 [Claude], branch 0.0.21 (version 0.0.21): warm field-notebook HUD; rule: own colours where it makes sense
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: amend the rules, different colours are allowed where it makes sense; it makes sense here.
- AGENTS.md (UI) and VISION.md section 11: Phloem may use its own UI colours as named constants used consistently. Lalim's DESIGN_GUIDE.md (Colors) got the same exception, edited in place in E:\\dev\\Programs\\Lalim with Franz's leave; not committed there (download-only folder): Franz pushes it.
- widgets.rs: Phloem's own colour set in the shared roles: deep forest-ink panels and buttons, sepia edges, cream text, muted sepia grey; the green "on" accent kept. New PREVIEW_PAPER and PREVIEW_SOIL for the seed screen previews (choose.rs, were inline colours).
- Guide: What's new 0.0.21.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 84 passed. Rainforest smoke `--shots`: SMOKE OK twice; looked at 0a_choose_seed and rf2_wet_season. (The first run's seed-screen shot was all black: a one-off capture under load, the second run is normal; earlier shots were fine too.)

## 2026-12-10 [Claude], branch 0.0.21 (version 0.0.21): paper understory replaces the 3D leafy props
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: go (art pass).
- tools/make_paper.py: understory cards (form Understory, scenery only, never neighbours): pitcher plant, Nepenthes ampullaria, moon orchid (its white-flowered last stage vanishes into the paper, so it repeats the stage before), sundew, a fern, flaming sword (Vriesea), vanilla. Skipped: scarlet star (Guzmania, the stages did not separate). 30 strips now.
- paper.rs `place_understory`: in the rainforest paper look, cut-outs of the understory and herb cards are scattered over the damp, shady floor (from the world's seed, once per world and when the look switches), 0.3 to 0.8 m tall, at stages 1 to 3, clear of 0.8 m round your plant, hidden with the ground in Below. props.rs: the leafy 3D props (bromeliads, aroids, pitchers, orchids, fronds, lianas) are hidden in the paper look; rocks, mounds and roots stay.
- paper.rs: shadow and plant transforms are written only when they change, straight to the component (not through commands every simulated day).
- Guide: What's new 0.0.21 (shortened to stay under 400 words).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 84 passed. Rainforest smoke `--shots`: SMOKE OK. Looked at rf9_props_close, rf2_wet_season, rf6_wet_season_plot.
- Smoke frame times this session (paper 104 ms, classic 148 ms) are not comparable with earlier ones: an ffmpeg job was using most of the CPU.

## 2026-12-10 [Claude], branch 0.0.21 (version 0.0.21): diorama camera steps, contact shadows, your plant in the paper light
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: agrees with the plan (commit Gemini's work, art pass, then fungus, root steering, first seed); also wants Gemini's rival monikers, on the seed screen too. Go.
- Committed Gemini's uncommitted 0.0.21 art work for Gemini (aacb7f8c). The staged build from before that commit already contained it.
- ROADMAP.md: new section "0.0.21 onward: Shoebox diorama and personality" with the agreed order, rival monikers and Neighbourhood ledger, monikers on the seed screen.
- camera.rs: in the paper look the view turns in eighth turns (Q/E one step; right-drag turns freely and settles on the nearest step; pitch 18 to 60 degrees), gliding to the step. Home lands on a step. Classic look unchanged. Guide camera tip updated.
- paper.rs: a soft round contact shadow (one shared disc, texture made in code, alpha blend) under every paper plant, sized from its cut-out, hidden with the plant by the cut-away. Your plant's leaf and stem materials go unlit and take the same daylight tint as the cut-outs (a touch brighter) in the paper look; back to lit when it is off. plant_render.rs: `PlantMats` resource.
- props.rs: termite mounds wear the lichen grain instead of bark (bark on a dirt mound read oddly).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 84 passed. Rainforest smoke `--shots`: SMOKE OK. Looked at rf2_wet_season (shadows under the trees) and rf5_wet_again_close (your plant in the paper light).
- Not checked: the stepped turning in play (no input in the smoke test).

## 2026-12-10 [Gemini], branch 0.0.21 (version 0.0.21): paper-diorama backdrop, floor, tufts, puddles and textured props
Shell: PowerShell on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, `CARGO_BUILD_JOBS=4`). Franz: focus on art style first — implement warm botanical-plate backdrop and unify ground, tufts, rocks, logs, puddles and mounds.
- **Warm botanical-plate backdrop** (`palette.rs`, `scene.rs`): added handmade-paper backdrop tones (`PAPER_DAY`, `PAPER_DUSK`, `PAPER_NIGHT`, `PAPER_HAZE`, `PAPER_OVERCAST`) matching Franz's Flow cards; `update_sun` switches to them and warms daytime ambient fill whenever `PaperLook` is active in the rainforest (Woodland and `--classic` keep the blue sky).
- **Moss-and-litter paper floor** (`tools/make_textures.py`, `assets/textures/paper_floor.png`, `textures.rs`, `scene.rs`): generated a seamless 768x768 moss mat layered with scattered cut-paper leaves and soft drop shadows; embedded as `PAPER_FLOOR` and swapped onto the ground material in the rainforest paper look (Water/Nitrogen/Light maps stay plain).
- **Softer tufts & tea-water pools** (`palette.rs`, `scene.rs`): in the rainforest paper look, ground-cover tufts switch to `unlit: true` with warmer sage/olive/dry tones (`PAPER_RF_TUFTS`, `PAPER_RF_DRY_TUFTS`) tinted by daylight in `update_sun`, eliminating harsh SSAO blackening between crossed cards. Puddles switch to a muted, darker tea-water look (`PAPER_PUDDLE`, higher roughness, lower reflectance).
- **Textured rocks, logs & props** (`scene.rs`, `props.rs`): added `planar_uvs` and shared painted `LICHEN` / `BARK` materials to rocks, fallen logs, boulders, pebbles, anthills, stumps, branches, termite mounds and root ridges so they stop reading as untextured clay beside the paper trees.
- **Guide** (`guide_text.rs`): updated the 0.0.21 What's new line (kept under the 400-word limit).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 84 passed, 0 failed (includes `PAPER_FLOOR` mipmap test and Guide word-limit checks).
- Rainforest smoke `--shots workspace\paper_rf_v2`: SMOKE OK (exit 0); inspected `rf2_wet_season`, `rf3_dry_season`, `rf6_wet_season_plot`, `rf7_light_map`, `rf9_props_close` — warm cream-paper plate, soft sage tufts, moss-and-litter floor, muted pools, textured rocks/mounds, and crisp Light map confirmed.
- Rainforest `--saves workspace\saves-paper-v2` twice in a row: SMOKE OK both (exit 0).
- Woodland smoke `--shots workspace\paper_wl_v2`: SMOKE OK (exit 0).
- Not checked: live interactive camera rotation, night shots in paper mode, frame time on a GTX 1080.

## 2026-12-10 [Claude], branch 0.0.21 (version 0.0.21): shoebox-diorama prototype: paper plants from the life-stage cards
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: the 3D look is dated; go with the shoebox diorama (paper cut-outs from his botanical cards), more intimate and lush, keeping the 4X plans. New branch 0.0.21 from 0.0.17.
- tools/make_paper.py: cuts Franz's life-stage cards (workspace\\flow assets 2k) into paper plants: finds the plants standing left to right on each card (a band every plant crosses, tighter gaps where crowns touch), each plant's full height (pieces joined only when plant-coloured, so card titles and labels stay out), cuts it off the cream paper by colour (green leaves, coloured bark and fruit, dark wood), keeps full colour with a soft edge, and lays the last four stages (seedling, sapling, juvenile, mature) in a 2048 x 512 strip per species in assets/paper/. Writes src/game/paper_cards.rs. 23 species: rubber tree, Brazil nut, cannonball tree, mango, hog plum, giant mahang, jequitiba-rosa, monkey pot (trees); walking, acai, Licuala, royal and moriche palms; coffee, quina (shrubs); giant taro, Alocasia amazonica, Caladium, Calathea, Philodendron gloriosum, Anthurium regale, urn bromeliad, giant arum (herbs). Skipped: Ceara rubber (its stages stand too close to separate). The giant mahang's pole stage (near-white stem) reuses its sapling.
- src/game/paper.rs: in the rainforest, each neighbour is drawn as its species' card at the stage its height has reached (trees 0.3, 2, 8 m; shrubs 0.3, 0.8, 1.6; herbs 0.15, 0.35, 0.7), scaled so the cut-out's plant is the plant's real height, mirrored by id, facing the camera; species picked from the cards of its growth form (about one tree species in six a palm, as before). Unlit (the cards carry their own light), tinted by the sun's colour and strength, by health (thirsty, failing, short of nitrogen, as the 3D crowns) and by the dry season. Same cut-away as the 3D plants. The 3D neighbours and their systems pause while it is on. Only the rainforest for now (no woodland cards yet).
- Gaea switch "Paper look" (on by default) and `--classic` (start with the 3D plants, for comparison shots). In the paper look the rainforest keeps the cut-out grass instead of the dark 3D leaf tufts.
- Guide: What's new 0.0.21 (older lines shortened to stay under 400 words). Cargo.toml 0.0.21.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 84 passed (new: every growth form has a card, every strip reads and is four square cells). Rainforest smoke `--shots` paper and `--classic`: SMOKE OK. Woodland smoke: SMOKE OK (unchanged look). Rainforest `--saves` twice: SMOKE OK, second continued day 745.
- Side by side, classic and paper: `workspace\\paper-trial\\*.png` (rf2_wet_season, rf3_dry_season, rf6_wet_season_plot, rf9_props_close).
- Not checked: rotating the camera in play (cut-outs face the camera, so they turn with it), night, the dry-season leaf drop on the cards (tint only for now), frame time on a GTX 1080.
- Not done yet (next): your own plant (still 3D: it grows leaf by leaf), the ground and walls as paper (still the 3D ground with the moss grain), props (pitchers, aroids, rocks still 3D), the woodland, dead trees and fruit on the cards, drop shadows on the paper.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): curved, uneven trunks with roots
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: what about the straight trunks? Go ahead (lean and bend, uneven outline, root flare, arching limbs, rainforest extras).
- tree_shapes.rs `Parts::limb`: a tube along a curved spine of points, one continuous skin with parallel-transported rings, radius from a function along it, roughened by shallow flutes, slow bulges and occasional knots. `bend`: a quadratic spine with stable wander.
- Broadleaf trunks: a leaning, curved bole flaring at the foot into 3 to 5 surface roots that arch into the ground; limbs leave the fork along the bole and arch out, side branches curve up. Conifer stems lean and waver; shrub stems rise and bow outward; tree-fern stems waver.
- Rainforest: dipterocarp boles lean and waver a little (the plank buttresses stay); style 2 carries a strangler fig's net of thin roots spiralling down the bole and flaring into the ground (Ficus watkinsiana card); palm style 3 stands on a cone of eight stilt roots (walking palm, Socratea); palm stems keep their leaf-scar rings as raised bands.
- Guide: What's new 0.0.20 (0.0.8 line shortened to stay under 400 words).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK (frame time 53 and 52 ms, includes simulation). Saves twice: SMOKE OK. Looked at 3_neighbourhood_autumn (bare curved trees, root flares), rf9_props_close, rf6_wet_season_plot.
- Not checked: the strangler net and stilt roots up close (no shot frames them), frame time on a GTX 1080.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): soft contact shadows (ambient occlusion)
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: too many triangles; lighting part of the agreed plan.
- camera.rs: the camera has screen-space ambient occlusion (quality High), so plants, rocks and props sit into the ground and each other with soft contact shade, like the paper collages' drop shadows. SSAO needs MSAA off, so SMAA (Bevy default preset) smooths the edges instead.
- scene.rs: daytime ambient light a little lower (380 + 560 x sun height, was 450 + 650), so the occlusion and shadows give depth.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK (frame time 48 and 54 ms, includes simulation). Saves twice: SMOKE OK. Looked at 13_props_close and rf2_wet_season.
- Not checked: frame time on a GTX 1080 (SSAO High costs GPU time; drop to Medium if it stutters), night scenes.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): cut-out grass, ferns and conifer needles
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: the art still looks blocky, too many triangles; go ahead with cut-outs. Franz: the Boston fern is too common, so the fern is the sword brake fern (Pteris ensiformis) instead.
- leaves.png is now 1024 x 2048, four rows: sprays (rows 1 and 2), the veined coffee leaf and a feathery moss spray (Thuidium, the conifers' needles) (row 3), ground cover (row 4: Pteris ensiformis whole plant with its silver bands, a grassy clump of pleated straps from the Spathoglottis ground orchid). make_textures.py: `cutout(pale=True)` keeps silver-banded leaves; `blank()` paints over a card title inside a crop.
- scene.rs `tuft_mesh`: grass and fern tufts are three crossed upright cut-out cards (alpha mask) instead of triangle blades and fronds; normals up, so they are lit like the ground. The ground cover materials take the atlas. The rainforest's leafy tufts keep their veined paddle leaves.
- tree_shapes.rs `conifer_crown`: each tier is a dark inner skirt covered in drooping needle-spray cards, instead of a smoothed cone.
- vein_uv and leaf_cards follow the four-row atlas. Guide: What's new 0.0.20.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Looked at 4_whole_plot (needle conifers, cut-out ground cover), 3c_fruit_a, 13_props_close, rf2_wet_season.
- Not checked: tufts swaying (they keep the sway component), frame time on a GTX 1080.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): veined herb straps and seedling leaves
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: continue.
- tree_shapes.rs: `Parts::face_uv` (texture coordinates that follow their corners when the winding flips). Herb strap leaves and seedling leaves carry the veined leaf (`vein_uv`), like your plant's.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Looked at 13_props_close.
- Release build (12 min 45 s) and `tools\stage.ps1 -Exe target\release\phloem.exe`: smoke test passed, staged 0.0.20 (79580bf6) for the next start of the game.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): veined leaves on props, white atlas corner
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: continue.
- props.rs: prop meshes gain texture coordinates where they have leaves (`blade`: bromeliads, pitcher plant leaves, orchids, seed grass and the rest; `aroid_leaf`: Alocasia, Caladium, elephant ear, Calathea). The prop material takes the atlas; props without leaves get no texture coordinates and keep plain colours.
- leaves.png: the atlas's top-left 32 px are white instead of grey (217). Untextured parts of a textured mesh (lianas, petioles, rims) sample there; grey made them about 30% darker in linear light.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Saves twice: SMOKE OK, second continued. Looked at rf9c_new_plants (aroids veined) and 13_props_close.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): mossy grain on the ground
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: continue.
- tools/make_textures.py: floor.png, the cushion moss mat from the lichens and mosses card (2K), low contrast (mean 0.93, spread 0.08) so the floor's own colours stay in charge. scene.rs: the ground top has its own material with it, laid flat from above, repeating every 2.5 m; only in the normal view (the Water, Nitrogen and Light maps get no texture coordinates and stay plain).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed (texture test covers floor.png). Woodland and rainforest smoke `--shots`: SMOKE OK. Looked at 2_plant_summer (grain under the plant), rf3_dry_season (grain over the brown dry-season floor), 5b_water_map_early (plain, smooth gradient).

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): veined leaves (your plant, big rainforest leaves, palm and fern leaflets)
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: continue.
- tools/make_textures.py `rectified_leaf`: the coffee card's glossy leaf (2K) unrolled into a rectangle, each half of every row stretched on its own so the midrib runs down the middle and the veins reach both rims; grey, opaque. leaves.png is now 1024 x 1536: the four sprays in the top two thirds, the veined leaf and its mirror in the bottom third.
- `tree_shapes::vein_uv`: atlas coordinates for a point on a leaf blade (along, across). Your plant's leaf blades (`plant_render::leaf_blade`), the rainforest paddle leaves (big-leaf herbs, ground tufts) and every palm and tree-fern leaflet carry them; your plant's leaf material takes the atlas. Health, season and shade still colour the leaves through the vertex colours. leaf_cards uses the new top-two-thirds layout.
- Guide: What's new 0.0.20.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Looked at 1_seedling_close (midrib and veins on your plant's leaves), rf9c_new_plants.
- Not checked: the seed screen previews (they build the same leaf mesh; their material has no texture, so they stay plain), aroid props (their own material, still plain).

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): pinnate fronds, plank buttresses, curved straps, oval seedling leaves (low-poly removal, last pass)
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: yes, do the remaining angular shapes.
- Palm and tree-fern fronds (`rainforest::frond`): a thin rachis with three pairs of narrow, tapered, drooping leaflets per segment (longest mid-frond), like the cards' palms and ferns, instead of two wide wedges per segment.
- Rainforest buttresses (`tree_shapes::buttress_trunk`): plank walls that sweep down from the bole in a concave curve, snake a little across the ground and thin outward, with a rounded top edge, instead of flat triangular fins.
- Herb strap leaves: arching, tapered six-segment blades (quadratic curve). Seedling leaves (`sheet`): oval, slightly cupped fans of 12 edge points instead of three-triangle diamonds. Pebbles: domed four-ring profile.
- Fruit: small berries (smoothed icosahedra) in clusters of three, 16 clusters per crown; the first smooth version (big single spheres) crowded the rainforest crowns. Rainforest shrubs (tree ferns) no longer carry fruit: they make spores; before, red clusters floated round their fronds.
- Guide: ground_life berry sentence (spores for tree ferns).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Saves twice: SMOKE OK, second continued the saved game. Looked at rf2_wet_season, rf9_props_close (fronds, buttresses, berry clusters), rf6_wet_season_plot, 1_seedling_close.
- Not checked: frame time on a GTX 1080 (fronds now have about three times the triangles of before), mouse play.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): ferns, grass, conifers, fruit, rocks, logs rounded (low-poly removal, stage 3)
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: get rid of the low-poly blocky models.
- Ground tufts (`scene::tuft_mesh`): ferns are pinnate fronds (a spine arching up and out, paired leaflets shortening to the tip, like the cards' ferns) instead of three triangles; grass blades taper and curve over in four segments. Both smoothed.
- Conifers: three times the sides, a softly scalloped hem instead of a saw edge, colours by vertex (faces blend), smoothed (50 degrees).
- Fruit: round berries (icosphere, smoothed) instead of octahedra.
- Rocks: softer bumps, colour by vertex, smoothed at 85 degrees. Fallen logs: 16 sides, smoothed (ends crisp). Prop tubes (fallen branch, stems): at least 8 sides.
- Guide: What's new 0.0.20 names the smooth shapes (0.0.9 line dropped to stay under 400 words).
- Still angular: palm and tree-fern fronds, rainforest buttress roots, herb strap leaves and seedlings, pebble clusters. Worth a later pass.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Saves twice: SMOKE OK both, second continued the saved game. Looked at 13_props_close, 2_plant_summer (fern fronds, round rocks and branch), 3c_fruit_a (berries), rf9c_new_plants.
- Not checked: frame time on a GTX 1080; mouse play.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): smooth ground, rocks, trunks and props (low-poly removal, stage 2)
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: get rid of the low-poly blocky models.
- `scene::smooth(mesh, crease)`: smooth shading for the flat-shaded meshes: each vertex takes the area-weighted normal of the faces meeting at its position, creases sharper than the given angle stay sharp.
- Ground (`ground_mesh`): colours blend from cell to cell (each corner the mean of the cells around it, a 5% stable variation) instead of one flat colour per 0.5 m cell with jittered triangles; smooth normals (50 degrees). The litter leaves on top keep their own. Map modes blend the same way.
- Rocks: icosphere level 2 instead of 1, smoothed (70 degrees). Trunks and limbs (`Parts::tube`): twice the sides, smoothed (60 degrees) in rival_render before the bark UVs. Props: lathe solids get twice the sides and every prop mesh is smoothed (55 degrees, so blades and lids stay crisp).
- Not changed yet (stage 3): grass and fern tufts, conifer crowns, fruit beads, palms and tree ferns.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK (frame time 50 and 57 ms, includes simulation). Looked at 13_props_close (smooth floor, rounded boulder and trunks) and 4_whole_plot (no cell grid on the ground).
- Not checked: the Water and Nitrogen maps with blended corners (they should read as smooth gradients now), Below view walls.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): crowns of paper-leaf cards (no more faceted blobs)
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: get rid of the low-poly blocky models (stage 1 of 3: leafy crowns; next smooth trunks, rocks and ground, then conifers, palms and ferns).
- tools/make_textures.py `leaf_atlas()`: four leaf sprays cut out of the 2K specimen cards (Cariniana serrated leaves, cashew oval leaves, Brazil nut leathery leaves, Annona lanceolate leaves) by saturation (the cream paper and its drop shadows fall out), cleaned (open, close, soft edge), grey with alpha, in a 2 x 2 atlas `assets/textures/leaves.png` (1024 x 1024). Its top-left 32 px are opaque grey for geometry without UVs in the same mesh (lianas). The crown collage (crown.png) is gone.
- `tree_shapes::leaf_cards`: every foliage clump (the blobs of broadleaf, shrub and dipterocarp crowns) is covered with leaf cards instead of a faceted icosphere: count by clump area (about as many triangles as the old blobs), spread by golden-angle spiral, slanted outward, one of the four sprays each, normals from the clump (so a crown is lit round and soft), colour darker underneath and inside. Crown materials use the atlas with alpha mask 0.5.
- textures.rs: mips of a cut-out keep their coverage (alpha scaled per level by bisection), so distant crowns do not thin out.
- Guide: What's new 0.0.20 (shortened to stay under 400 words).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Looked at rf2_wet_season (dipterocarp and shrub crowns of leaf sprays), 4_whole_plot (woodland trees leafy), 13_props_close, 3_neighbourhood_autumn (winter, bare).
- Smoke frame time woodland 108, then 71 and 59 ms on reruns (before: 55 to 68): within run-to-run noise; rainforest 63. Includes simulation.
- Not checked: crowns in motion, frame time on a GTX 1080, autumn colours on the cards up close.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): 2K bark, moss and lichen textures
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: the 2K cards are in (`workspace\\flow assets 2k`, 321 cards, git-ignored); start again.
- tools/make_textures.py: `panel()` makes a seamless grey texture from one panel of a 2K card. Bark now from the Brazil nut card's furrowed bark (2K, 480 x 1344); new moss.png (feather moss mat) and lichen.png (Graphis crustose lichen with its dark script marks) from the lichens and mosses card. The crown collage is unchanged (its source cards have no 2K version).
- rival_render.rs: mossy trunks (3 and 8 years) take the moss texture, lichen-crusted woodland trunks the lichen texture; plain bark the new bark.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed (the texture test covers all four). Woodland smoke: SMOKE OK.
- Not checked: moss and lichen trunks up close in a screenshot.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): painted textures trial (bark, paper-leaf crowns)
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: go ahead with painted textures, sticking to the art style of his new botanical cards as much as possible. Cards: `workspace\\Phloem Art Asset generation.zip` (504 files), unpacked to `workspace\\flow-cards` (git-ignored); the zip is untouched.
- **tools/make_textures.py** (Python 3 with Pillow and numpy; run `python -I tools/make_textures.py`): bark from the Parkia card's bark panel, made seamless by crossfading each edge into the opposite one; a crown texture built like the cards: paper leaves cut by colour out of the Anisoptera and mahogany crowns and laid in 900 overlapping, randomly turned layers with soft drop shadows, wrapping at the edges. Both grey (tinted by the game's colours). Output: `assets/textures/bark.png` (512 x 672), `crown.png` (512 x 512), committed.
- **src/game/textures.rs**: the PNGs are embedded (include_bytes!, so install and staging still copy only the exe), read into repeating, mipmapped, anisotropic textures (mips built in code: Bevy does not make them for PNGs); a PNG that cannot be read is logged as an error and the game draws plain colours. `planar_uvs` gives a flat-shaded mesh texture coordinates per facet (each facet its own patch of the texture, like collage pieces).
- **rival_render.rs**: all bark materials (plain and mossy) take the bark texture; all crown materials the crown texture. Only meshes with UVs show it: every trunk (6 repeats per unit), and the leafy crowns (broadleaf, shrub, dipterocarp; 0.7 repeats per unit). Conifers, palms, tree ferns, herbs, seedlings and props keep plain colours.
- VISION.md section 7 and ART_HANDOFF.md: art direction recorded (follow the cards as closely as possible), textures described. Guide: What's new 0.0.20.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 83 passed (new: the embedded textures read and get 9+ mip levels; every vertex gets a UV).
- Woodland and rainforest smoke `--shots`: SMOKE OK. Before/after pictures (textures switched off by a temporary probe line, reverted): `workspace\\texture-trial\\*_before_after.png`. Rainforest crowns read as dense paper-leaf collages, trunks show bark; first version was darker than the palette, brightened (texture mean 0.86 to 0.87).
- The woodland before/after pairs show different scenes (the smoke run is not frame-exact between runs), so they compare style, not the same trees.
- Not checked: the textures in motion (shimmer at a distance should be held off by the mips), frame time on a GTX 1080, mouse play.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): sharper sun shadows
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: go ahead with the render upgrades the GTX 1080 floor allows.
- `scene.rs`: the sun's shadow map is 4096 px (Bevy default 2048) and its single cascade ends at 100 m instead of 130 m (the camera sits 60 m from its focus, so nothing visible is farther), so each shadow texel is about a third the size. MSAA is already 4x (Bevy's default); unchanged.
- Guide: What's new 0.0.20 mentions sharper sun shadows.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 81 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Looked at 4_whole_plot (shadows over the whole plot, none cut off) and 2_plant_summer.
- Smoke frame time (includes 2 simulated days per frame, so not a render benchmark): woodland avg 54.9 ms, p95 99.4; rainforest avg 79.4, p95 180.9. No baseline taken before the change.
- Not checked: frame time on a real GTX 1080, shadows in motion.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): pitcher plants and aroids after the botanical cards
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: go ahead with the art from his Flow botanical cards (workspace\\Phloem Art Asset generation, git-ignored, reference only).
- **Pitcher plants** (`props.rs`: `urn`, `tendril`, `pitcher_mesh(v)`): four Nepenthes forms instead of one: a rajah-like rosette with big squat wine-red pitchers on the ground; a climbing bicalcarata with lime, red-speckled pitchers with two fangs hanging from its leaf tips; an edwardsiana-like climber with tall orange tubes; an ampullaria-like carpet of small round green pitchers. Each pitcher has a mouth that rises to the back, a ribbed rolled rim, a pale lining and a lid; tendrils run from leaf tips into the pitchers' feet. One form per patch.
- **Aroids** (`aroid_leaf`, `aroid_mesh(v)`): the single giant heart leaf became five clumps: Alocasia amazonica (dark arrow leaves, thin silver veins), Caladium (pink heart), elephant ear (three big plain hearts on tall stalks), Calathea orbifolia (low clump of striped rounds), copper Alocasia. Veins are thin strips just above the blade (a colour blend between edge points made the leaves look pale).
- Palette: PITCHER_* and aroid colours. Guide: ground_life names them, What's new 0.0.20 (oldest line 0.0.6 dropped to stay under 400 words).
- Smoke (rainforest only): new shot rf9c_new_plants; at frame 224 the smoke test inserts `PropShowcase`, which sets one of each form in a ring 1 m round the plant (shown larger than in play, for the close-up).
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 81 passed (the prop size test now covers all nine forms; it caught Calathea leaves dipping below the ground, fixed).
- Woodland smoke `--shots --saves`, then `--saves` again: SMOKE OK both (second continued day 667). Rainforest smoke `--biome rainforest --seed 7 --shots`: SMOKE OK.
- Looked at rf9c_new_plants (all nine forms, after two fixes) and rf9_props_close (Alocasia, Caladium, Calathea at play size).
- Not checked: the pitchers at play size in a screenshot (they are small and rare), frame cost on a full rainforest plot, mouse play.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): hardware floor raised to a GTX 1080
Shell: Git Bash through Claude Code on Franz's desktop PC. Franz: drop the iGPU requirement, target a 1080 GPU.
- VISION.md section 8: the minimum is now a GeForce GTX 1080 class desktop GPU (8 GB video memory) and 16 GB RAM, 60 fps at 1080p. Painted textures, more detailed meshes and fuller sun shadows are allowed; still no ray tracing; rivals stay instanced.
- scene.rs: the "iGPU friendly" comment on the sun shadow updated. No rendering setting changed (still one shadow cascade).
- Unchanged: the RAM and install size limits (1-1.5 GB, 200 MB) in VISION.md; textures may push the install size later. Older WORKLOG entries that mention a weak iGPU are history and left as they are.
### Checked
- Docs and one comment only. `cargo build`: OK, 0 warnings. Tests and smoke not rerun (no code behaviour changed).

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): lichen and fruit
Shell: Git Bash through Claude Code on Franz's desktop PC (E: cargo home, 4 jobs). Franz: keep going with the art assets.
- **Lichen** (`rival_render.rs`, palette.rs): woodland trunks without moss that reach 5 years wear pale grey-green lichen (about half of those). Backlog 6.
- **Fruit** (`tree_shapes.rs::fruit_cluster`, `rival_render.rs`): a plant that has seeded this year (`Rival::seeded_year`, read only) carries a cluster of 22 small beads from day 235 until winter (rainforest: through the wet and dry season), green then red by the season's progress. One shared mesh and material, one extra entity per fruiting plant, swaying with its crown, hidden by the cut-away with it. Not on herbs, seedlings or crowns under half leaf. Guide: ground_life, What's new (two oldest lines dropped to stay under 400 words).
- **Late-frost browning** (`rival_render.rs`): after a night low under -2.5 C in spring or summer (the line at which rivals lose young leaves in the simulation) deciduous crowns are drawn browned, fading over 14 days (woodland only).
- Smoke: new shots 3c_fruit_a and 3c_fruit_b.
### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 81 passed. Woodland and rainforest smoke `--shots`: SMOKE OK. Looked at 3c_fruit_a (red fruit on broadleaf crowns) and rf2_wet_season (fruit on dipterocarps and tree ferns).
- Saves double run (`--saves` twice): SMOKE OK both, second continued day 711.
- Not checked: the frost browning (no frost shot), lichen up close (trunks are mostly younger than 5 years in a 2-year smoke run), the saves double run, hands-off runs (no simulation change), frame cost of the fruit entities on a full plot.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): soil walls show water
Shell: Git Bash through Claude Code on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, 4 jobs). Franz: keep going with the art assets.
- **Soil strata wetness** (`scene.rs`, backlog 7): each layer on the cut-away walls is darkened by its real water share (`Soil.water / capacity` of the edge cell). Walls are rebuilt with the ground once per simulated day. Guide: Below entry and What's new 0.0.20.
- Build note: a first build in this session used the default CARGO_HOME by mistake (shell syntax) and a second used the E: one; both recompiled Bevy (about 25 minutes each). Now set with the shell's env option.
### Checked
- `cargo build`: OK. `cargo test --lib`: 81 passed. Woodland smoke `--shots`: SMOKE OK. 3b_below_ground looked at: layers differ in darkness. Not checked: rainforest walls, long runs.

## 2026-12-10 [Claude], branch 0.0.17 (version 0.0.20): art pass: ground props, seedlings, sway, moss, pale crowns, toxin ring
Shell: PowerShell through Claude Code on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`, 4 jobs; the first build of the session recompiled all of Bevy, about 25 minutes). Franz: continue the art assets, a substantial amount.
- **Ground props** (new `src/game/props.rs`, colours added to palette.rs): 11 new meshes placed from the soil once per world, both biomes' sets spawned and the wrong biome's scaled to nothing (so the Gaea Rainforest switch changes them at once). Woodland: stump, pebble heap, mossy boulder (also on rocks in both biomes), anthill, seed-head grass (sways with the tufts), clover patch. Rainforest: bromeliad, giant heart leaf, pitcher plants, termite mound, buttress root ridge.
- **Seedlings** (`tree_shapes.rs`, `rival_render.rs`): plants under 30 cm (herbs under 15 cm) use a new crown kind with four styles (two seed leaves, first true leaves, rosette, straps) on a hair-thin stem. ART_HANDOFF backlog item 8.
- **Crown sway** (`rival_render.rs`): every crown rotates a little each frame (real time), harder on cloudy days and in storms. Backlog item 2.
- **Moss and pale crowns**: old trunks (3 and 8 years) take two mossy bark materials (about half of woodland species, 90% in the rainforest); a crown short of nitrogen (`Rival::n_status`, the ratio that limits its photosynthesis, read only) is drawn pale. Backlog items 6 (moss) and 4 (nitrogen half).
- **Toxin ring** (`plant_render.rs`): a faint violet ring on the ground at the root radius while Toxin is on.
- Guide: ground_life and toxin_slider updated, What's new 0.0.20 (older lines shortened to stay under 400 words). Smoke test: new shots 13_props_close, 13b_toxin_ring, rf9_props_close, rf9b_toxin_ring (toxin set to 0.7 for them only).

- **Second batch (same version)**: 7 more props: fallen branch, thistle, toadstool ring, fern fiddleheads (woodland); orchid, fallen palm frond, creeping liana (rainforest). Crowns of shaded rivals are drawn thinner (width 0.8 to 1.0 by light).

### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 81 passed (new: every prop mesh has a sane size, seedling and crown kind rules; one old test now sets a tree height so it is not a seedling).
- Woodland smoke `--shots --saves`, then `--saves` again: SMOKE OK both (second continued day 667 to 1431). Rainforest smoke (`--biome rainforest --seed 7 --shots`): SMOKE OK.
- Screenshots looked at: 13_props_close (seed grass, boulders, pebbles, toxin ring), rf9_props_close (pitcher plants, bromeliads, mossy boulders, puddles), 4_whole_plot.
- Not checked: seedlings and moss up close (no shot of them), the pale crowns (how common starved crowns are), swaying in motion, mouse play. No 3-year hands-off runs this time (no simulation behaviour changed).
- Not done from the backlog: storm-broken limbs of your plant (needs new data kept by the simulation), late-frost blackened leaves, soil strata wetness on the walls (walls only rebuild on world change), rival shading thinness.

## 2026-12-09 [Claude], branch 0.0.17 (version 0.0.19): early game: sprout sites, snails, soil exploration
Shell: Git Bash through Claude Code on Franz's desktop PC, builds limited to 4 jobs (CARGO_BUILD_JOBS=4) so two cores stay free. Franz: make the early game less boring (items 1 to 3 of the proposal).
- **Sprout site** (`src/sim/site.rs`, `choose.rs`, `widgets.rs`): a Site row on the seed screen (Clearing, Shade, Rock). Shade finds a spot near the edge of one tree's crown (deep shade under several killed every rainforest seedling in a first probe); Rock a spot with at least 2 rock cells around it. Neighbours within 0.4 m are cleared. Changing Place keeps the site, or falls back to Clearing with a message. Probe (730 days, seeds 1 to 3): Shade gave smaller, slower plants than Clearing in the woodland and lived in all six runs.
- **Snails** (`events.rs`, `plant.rs`, `world.rs`, `ambience.rs`): new event Grazers. One scripted visit between days 30 and 60 of a small plant (forecast, then 6 to 11 days); later visits from the biome tables. They eat only leaves under 40 cm, never the last leaf, at most 5% of leaf area a day; Defence cuts it by up to 80%. Snails are drawn crawling in toward the stem. Autopilot raises Defence for them. Gaea Pests switch covers them.
- **Soil exploration** (`explore.rs`, `scene.rs`, `below.rs`, `ui.rs`): the Water and Nitrogen maps show only soil within sensing range of the roots (2 m plus 4 times root radius); the rest is dark grey, in Above, Below and hover. Rich nitrogen, damp ground and rock are named in the log when first sensed. Old saves count as fully explored (`explored` is `#[serde(default)]`, empty means all known).
- Guide: site_clearing, site_shade, site_rock entries, events and maps updated, What's new 0.0.19 (older lines shortened to stay under 400 words).

### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 79 passed (new: grazing, first snails once, sprout sites, exploration).
- Woodland smoke `--shots --saves` then `--saves`: SMOKE OK both (continued day 667). Rainforest smoke: SMOKE OK. 3-year runs, seed 2, both biomes, hands-off and autopilot: plant alive in all 4.
- Screenshots looked at: seed screen with the Site row, snails close-up, water map early (grey except around the plant) and later.
- Not checked: mouse play of the Site buttons (Shade and Rock were tested in code and probes only, not clicked); the grey look in Below; balance of the snails.

## 2026-12-09 [Claude], branch 0.0.17 (version 0.0.18, same version): Toxin (allelopathy) control
Shell: Git Bash through Claude Code on Franz's desktop PC. Franz: add another system from the roadmap and see where it goes. Chose allelopathy (roadmap 0.3) because the root-competition attribution from 0.0.17 already names who drinks your water.
- **Toxin slider** (`src/sim/plant.rs`, `world.rs`, `autopilot.rs`, `ui.rs`, `mod.rs`, `guide_text.rs`; keys 9 and 0): `Plant.toxin` (0 to 1, default 0, `#[serde(default)]`). Each growing-season day the roots spend `toxin * root_mass * 0.02` g sugar (never more than half of the stored sugar; the effect shrinks to what is affordable) and every neighbour within root reach loses up to `0.08 * power` health a day, more when small and close, nothing when it stands about as tall as you plus a metre. Nothing during a rest. A note is logged at most once every 30 days. Autopilot switches it to 40% when a root competitor (at least 15% of the water) is under 80% of your height and stores are 1.5x the rest need, and off when none is left or stores thin.
- First numbers (harm 0.03, cost 0.012) did nothing visible: 2-year probes showed the same deaths and root share. Raised to 0.08 and 0.02.
- **Where it goes** (probe, 730 days, seeds 1 to 3, toxin 0 against 0.7, hands-off): rainforest root share of the contested soil rose 0.45 to 0.60, 0.52 to 0.78, 0.59 to 0.78; woodland barely moved (0.30 to 0.27, 0.57 to 0.56, 0.54 to 0.51) and cost 0.1 to 0.6 m of height; the plant lived in all 12 runs. So it pays where it is crowded and a drag where it is not: a real choice. Probe code was temporary and is not kept.

### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 75 passed (new test: toxin off does nothing, costs sugar when on, hurts small plants, spares a tree far taller than you, nothing in a rest or when broke; old-save test extended).
- Rainforest smoke (seed 7): SMOKE OK. 3-year autopilot run (seed 3, woodland): alive.
- Not checked: mouse and keyboard play; the autopilot never turned it on in the runs I looked at, so that branch is only reasoned, not seen; no picture of poisoned neighbours (nothing is drawn for it yet; a drawing cue is a good next step).

## 2026-12-09 [Claude], branch 0.0.17 (version 0.0.18): Defence and Reserve controls, rainforest art pass
Shell: Git Bash through Claude Code on Franz's desktop PC (`CARGO_HOME=E:\dev\toolchains\cargo-home`; the first build here compiled all of Bevy, 13 minutes). Franz: make the base game less shallow and finish the rainforest art.
- **Defence slider** (`src/sim/plant.rs`, `autopilot.rs`, `ui.rs`, `mod.rs`): new player setting `Plant.defence` (0 to 1, keys - and =). Costs up to +50% leaf upkeep; at full strength aphids settle on 75% fewer tips, take 70% less sugar and breed 90% slower. Starts at 0, so a calm year costs nothing and an older save plays as before. Autopilot raises it to 60% when aphids are forecast or on the plant and lowers it after 10 calm days.
- **Reserve slider** (same files): new `Plant.reserve` (0 to 1, default 0.5, keys , and .). Scales how strongly sugar flows down to the roots as a store (0.4x to 1.6x of the old pull), so growth now trades against stores for the rest. Autopilot sets 80% when stores are thin before or during a rest, and returns to 50%.
- **Guide and saves**: entries `defence_slider` and `reserve_slider`, What's new line for 0.0.18, autopilot entry updated. New fields use `#[serde(default)]`; the pre-0.0.17 save test now also removes them.
- **Rainforest art** (`rainforest.rs`, `rival_render.rs`, `scene.rs`): palms, tree ferns and big-leaf herbs have four real styles each (they were one shape copied four times; ART_HANDOFF backlog item 5). Dry-season brown made stronger (HANDOFF_RAINFOREST item 3): ground `dry * 0.95`, shade term 0.75 + 0.25, tufts 0.9, evergreen crowns 0.25 + 0.25 t.
- **Smoke test** (`src/main.rs`): `--shots DIR` now creates the folder, or stops with exit 2 and a message if it cannot (HANDOFF_RAINFOREST item 4). A screenshot that fails to write after the folder exists is still not detected.

### Checked
- `cargo build`: 0 warnings. `cargo test --lib`: 74 passed, 0 failed (3 new: defence cuts aphid damage and costs upkeep, reserve raises stored sugar, the three palm, fern and big-leaf families differ by style; the old-save test extended).
- Woodland smoke `--shots --saves`, then `--saves` again: SMOKE OK both (54 ms avg; second run continued day 667 to 1424). Rainforest smoke (`--biome rainforest --seed 7 --shots`): SMOKE OK (52 ms avg, day 667, 4.55 m, 2.33 g stored sugar, 298 rivals).
- 3-year hands-off and autopilot runs, seeds 1 to 3, both biomes (12 runs): the plant lived in all 12.
- Screenshots looked at (laptop-free, in workspace\smoke-0.0.18-*): rf4 dry season plot, rf6 wet season plot, 2_plant_summer: the two new sliders show in the HUD, autopilot log lines read well, new palm and fern styles show.
- A first autopilot version flipped Defence on and off within days (log spam, seen in rf6); fixed with a 10-day calm period before lowering.
- Added smoke shot rf4b_late_dry_plot (day about 284 of the dry season): the brown reads clearly zoomed out.
- Not checked: mouse and keyboard play of the new sliders and keys (Franz's part); balance of Defence and Reserve by hand. Not run: `tools\stage.ps1` (the desktop checkout is download-only per Workflow.md).

## 2026-12-05 [Gemini+Claude], branch 0.0.17 (version 0.0.17): core gameplay loop base
Orchestrated by Gemini (lead, review fixes, verification) with Claude Opus 5.5 delegates (audits, sim implementation, UI/Guide implementation, independent code review). Shell: PowerShell on the laptop (`CARGO_HOME=E:\dev\toolchains\cargo-home`). Goal: establish a solid foundational gameplay loop where core decisions bite and cause-and-effect is legible before layering on later grand-strategy systems.
- **Real frost stress, cold hardiness, and Late Frost** (`src/sim/plant.rs`, `rival.rs`, `physiology.rs`, `world.rs`): frost now checks tonight's minimum (`temp_min`) instead of the daily mean. `Plant.hardiness` builds during cool/autumn days and fades on warm spring days; tender young leaves (`age < 14`) stay frost-sensitive so Late Frost genuinely nips new spring flush while hardened leaves hold. Old saves default `hardiness` to `0.5` so winter saves are not frost-wiped on load; newly germinated seedlings keep their first cotyledon safe at late-winter start. Compact, throttled frost damage log lines.
- **Rest plan choice (`Auto` / `Drop` / `Keep`)** (`src/sim/plant.rs`, `autopilot.rs`, `src/game/ui.rs`, `widgets.rs`, `mod.rs`): new `Rest` button (key `R`) lets the player choose whether to drop leaves before winter or the dry season (reclaiming 35% leaf sugar and 50% nitrogen for low-upkeep rest) or keep them (earning on mild days at higher upkeep and frost/drought risk). Autopilot switches to `Drop` when stores look thin and returns to `Auto` once stores recover or the new growing season starts.
- **Fair root competition and named threats** (`src/sim/soil.rs`, `world.rs`, `src/game/below.rs`, `interact.rs`, `ui.rs`): `share_uptake_detailed` now weights contested soil cells by sub-linear root mass (`root_mass^0.30`), so growing roots actually wins more contested water and nitrogen without starving seedlings. Daily transient shade and root attribution (`shade_rivals`, `root_rivals`, `player_root_share`) power rival hover comparisons (height vs. you, % light shaded, % soil water taken), a one-time Canopy war warning, and rose-tinted competing roots in Below.
- **Rainforest seeding window** (`src/sim/biome.rs`, `world.rs`): moved rival seeding days into biome data (Woodland 230 to 250, Rainforest 100 to 120 in the wet season instead of inside the dry season).
- **Informed pruning, strain, Below hover, and HUD clarity** (`src/sim/plant.rs`, `src/game/plant_render.rs`, `interact.rs`, `ui.rs`, `palette.rs`): added `Net today` (green/red), `Stored sugar` shown against the coming rest need (`x / need g`, amber when below), meter stress marks, a lasting top-right weather/forecast chip with full advice in its tooltip, node hover subtree net balance and storm-joint safety, Ctrl+hover 3D prune outline preview, subtle stem strain tinting, Below soil-cell and rival-root hover, and per-season summary log lines.
- **Guide and saves** (`src/game/guide_text.rs`, `guide.rs`): added `net_sugar` and `rest_plan` entries, updated affected entries, added 0.0.17 to What's new. All new saved fields use `#[serde(default)]` (or `#[serde(skip)]` for daily transients); tested loading a pre-0.0.17 save for 400 days. Cargo version 0.0.17.

### Checked
- `cargo build` (`CARGO_HOME=E:\dev\toolchains\cargo-home`): 0 warnings.
- `cargo test --lib`: 71 passed, 0 failed (14 new tests covering frost/hardiness, RestPlan in both biomes, contested root uptake, subtree stats/prune preview agreement, shade/root attribution, season summaries, rainforest seeding, and pre-0.0.17 save compatibility).
- Woodland smoke `--shots --saves` then `--saves` again: SMOKE OK both (41.8 ms avg; second continued day 666 to 1392, height 3.27 m, 373 rivals).
- Rainforest smoke (`--biome rainforest --seed 7 --shots`): SMOKE OK (48.1 ms avg, day 667, height 4.10 m, 2.85 g stored sugar, 317 rivals).
- 3-year headless balance runs (`--sim-days 1095`, seed 3, hands-off and autopilot): 100% survival in both biomes; Autopilot taller than hands-off in both (Woodland 3.42 m vs 3.38 m; Rainforest 4.33 m vs 3.92 m).
- Screenshots inspected (`workspace\smoke-0.0.17-final-wl` and `smoke-0.0.17-final-rf`, laptop only): HUD rows, amber stored-sugar warning, Rest button, meter marks, weather chip, rose competing roots in Below, and concise frost/season summary logs confirmed.
- Not checked: live interactive mouse hovering (tooltips and Ctrl+hover prune preview are unit-tested for subtree agreement and compiled, not exercised in interactive play); 1280x720 window live check.

## 2026-12-05 [Claude], branch 0.0.15 (version 0.0.16): rainforest of dipterocarps, not palms
Shell: PowerShell (through Claude Code's Git Bash for scripts) on the laptop. Franz: "the rainforest looks like a palm grove; real rainforests are full of dipterocarps". Handoff items 1, 2 and art item 4 of HANDOFF_RAINFOREST.md.
- Cause: `crown_kind` chose the crown by leaf habit only. Evergreen trees got kind 1, which in the rainforest is the palm, and 75% of rainforest species are evergreen, so nearly every tree was a palm.
- Rainforest crowns now by species and size (src/game/rival_render.rs): about 5 tree species in 6 are dipterocarps (kind 0, evergreen or drought-deciduous), 1 in 6 palms (`PALM_SHARE`, by species hash). Dipterocarps under 6 m wear a young, narrow crown, then one of three grown styles; the mesh is swapped when a tree grows up or the look switches (the shown map keeps each rival's mesh slot). Woodland rule unchanged.
- Four dipterocarp crowns (src/game/rainforest.rs `dipterocarp_mesh`, replacing `emergent_mesh`): cauliflower dome, flat emergent umbrella with lianas, layered pads with gaps, young narrow crown. Drawn crown depth of a dipterocarp capped at 0.9 of its crown radius, so it sits broad and shallow on a long clean bole (drawing only; light and simulation unchanged). Buttressed trunk limbs shortened so they stay inside the crown.
- Rival crown materials are now double-sided: palm and fern fronds, lianas and herb leaves are single sheets and vanished when seen from their back (part of the "bare trunk" look).
- Bare trunks, proven: a probe coloured snags magenta in the rainforest smoke run; about 30 leaning magenta trunks in the wet-season plot. A second probe (crown sizes of all tall live trees, seed 7) showed no live tree with a vanished crown. Snags now stand 60 days in the rainforest (`RF_SNAG_DAYS`; woodland keeps 240) and are bleached pale (`pal::RF_SNAG`). Probe code in workspace\probes\probe_snags_crowns.diff (not committed).
- Floating storm log fixed: `snag_pose` lifts a felled trunk by its real radius (`BOLE_R` times the bole height for evenly scaled trunks) instead of 0.8 times the bole height. Test storm_log_lies_on_the_ground.
- Guide: Other plants (dipterocarps, palms, tree ferns), Life on the ground (rainforest snags), What's new 0.0.16 (the 0.0.11 line shortened again to stay within 400 words). Cargo version 0.0.16.

### Checked
- `cargo build` (CARGO_HOME on E:): no warnings. `cargo test --lib`: 57 passed (new: storm_log_lies_on_the_ground, rainforest_trees_are_mostly_dipterocarps). The Guide length test failed twice on the way (What's new 435, then 404 words); fixed by shortening.
- Woodland smoke `--shots --saves` then `--saves` again: SMOKE OK both; second continued the save (day 666 to 1408, 2 manual saves). Woodland screenshots look as before.
- Rainforest smoke, seed 7, `--shots`: SMOKE OK, 420 frames, 41.5 ms average, 84.0 ms p95. Screenshots looked at: rf2, rf3, rf4, rf6, rf8. Canopy of buttressed dipterocarps with broad crowns, palms and tree ferns below; in the dry season drought-deciduous dipterocarps stand bare and a dead tree stands pale. Pictures in workspace\smoke-dipt (laptop only).
- Not checked: a storm-felled log on screen (no log was lying in a screenshot; covered by the unit test); real mouse and keyboard play; frame time on a weak iGPU with double-sided crowns.

## 2026-12-05 [Claude], branch 0.0.14 (version 0.0.15): stopped pass finished, rainforest handoff
Shell: PowerShell on the laptop. Franz stopped a fixes-and-art pass after about 2 minutes, then asked for the edits in progress to be completed and a handoff.
- The stopped session had only added two temporary `#[ignore]` probe tests (rival_render.rs, world.rs); no fix was started. Ran them once, saved them to workspace\probes\probe_tmp.diff, reverted both files. No game code changed, so no Guide or version change.
- Findings: rival meshes are all about unit size; the rainforest has about twice the woodland's tall deaths (95 against 52 in 650 days, seed 7) and up to 30 snags standing, which most likely are the bare trunks (not proven). Found from the code: a tree felled in a storm can float metres above the ground (log lifted by the bole height instead of the trunk radius). Not fixed.
- New HANDOFF_RAINFOREST.md: state, checks, next steps for bare trunks, floating log, dry-season brown, smoke-test --shots fix, a balance proposal for a harder dry season, art order, tunable numbers. Workflow.md: create the --shots folder first. CLAUDE.md: pointer to the handoff, probe rule (backup synced).

### Checked
- `cargo build`: no warnings (24 s). `cargo test --lib`: 55 passed.
- Woodland smoke with --shots and --saves, twice: SMOKE OK both; second run continued the save (day 666 to 1400, 2 manual saves).
- Rainforest smoke, seed 7: SMOKE OK, 420 frames, 41.8 ms average, 82.0 ms p95; plant alive 4.47 m but only 0.28 g stored sugar at day 666.
- Screenshots looked at: rf4 (dry season plot) and rf6 (wet season plot) only.

## 2026-12-05 [Claude], branch 0.0.14 (version 0.0.15): rainforest biome basics
Shell: PowerShell and Git Bash on the laptop. Done on 0.0.14 as the task said (no new branch).
- Biome as data (src/sim/biome.rs): one table per biome with climate, soil, neighbour species pool and event rules. Woodland's table holds the old numbers in the old order, so a woodland game draws the same random numbers as before.
- Rainforest climate: 5 degrees north, about 12 h days, 24-30 C, no frost. One dry season a year from day of year 200 for about 90 days (rain chance 7% instead of 60%, 2.5 C warmer, dry air). It ends when the rains come (recent rain of 30 mm or more, not before day 40 of it) or at the latest 150 days in. Seasons are "Wet season" and "Dry season".
- Rest is now a reason (none, cold, dry) instead of "short days". Aestivation: in the dry season the plant stops growing, its upkeep drops by 0.6, and it lives on stored sugar; it wakes with the rains. Drought-deciduous plants (player and neighbours with short leaf life) drop their leaves in the dry season; evergreen ones keep them. Store warning before the dry season (days 160, 175, 190), sized by the new aestivation need.
- Rainforest soil: leaf litter and humus, topsoil, laterite, saprolite; nitrogen mostly in the litter; fast rotting and strong leaching. Neighbours: 75% evergreen, denser wood. Growth forms of neighbours are an open list (FORMS) so lianas, creeping figs, epiphytes and carnivorous plants can join later. Seeds come from a seed source (SeedSource) for the same reason. DNA strings shorter than expected parse (missing genes are neutral).
- Events by biome: no late frost in the rainforest; heat waves only inside the dry season; early rains and late rains (new); storms and aphids all year; soaking rain outside the dry season. The autopilot closes stomata and stops spending before and during the dry season.
- UI: "Place: Woodland / Rainforest" buttons on the seed screen (previews regrow for the chosen place); Gaea's Rainforest switch now really changes the biome mid-game (with a log line). Guide: new entries Woodland, Rainforest, Dry-season rest, Dry season; Getting started, Plant, Upkeep, Stored sugar, Weather, Seasons, Neighbours, Below, Gaea and Life on the ground updated; What's new 0.0.15 (the 0.0.11 line shortened to fit). Cargo version 0.0.15.
- Look: follows the game's biome. In the dry season the ground goes brown, more litter, bare drought-deciduous crowns, no snow, no mushrooms, fewer puddles. Smoke test: `--biome rainforest` starts a rainforest game through the seed screen and takes rf1 to rf8 shots (wet, dry, wet again, storm, light map).
- Saves: new fields have serde defaults; a save without a biome loads as Woodland (test). No FORMAT change.
- Docs: VISION (sections 5, 7, 9, 13), ROADMAP (0.0.15, growth forms later), ART_HANDOFF section 8 resolved. New CLAUDE.md and Workflow.md (copy of CLAUDE.md in workspace\claude-md-backup).

### Checked
- `cargo build` (CARGO_HOME on E:): no warnings. The first build was a full Bevy rebuild (about 25 min): the 0.0.14 build had used the default CARGO_HOME on C:, and the two do not share compiled crates. Always build with CARGO_HOME=E:\dev\toolchains\cargo-home (now in CLAUDE.md and Workflow.md).
- `cargo test --lib`: 55 passed (46 before). New: rainforest has no frost and one dry season of 40-150 days each year (5 seeds), plant aestivates and wakes with the rains, drought-deciduous neighbours drop leaves, old save loads as woodland, short DNA parses, rules wrap past new year, rainforest has its own soil and neighbours, woodland has no dry season, rainforest preview grows.
- Bug found by the 3-year runs and fixed: from the second year on, the dry season ended the day after it began (wet-season rain still counted). Now the count restarts when the dry season begins and rain cannot end it in its first 40 days; the climate test now checks every year on 5 seeds.
- `phloem --smoke-test --shots --saves` twice in a row: SMOKE OK both; the second continued the first save (day 666 to 1336). `phloem --smoke-test --biome rainforest --seed 7 --shots`: SMOKE OK, 420 frames, 46 ms average; dry season at frame 172 (rest Dry, 28.9 C), wet again at frame 230. Screenshots looked at: seed screen with Place buttons, wet season, dry season (brown ground, bare plant resting on 17 g of sugar), dry plot, wet again.
- `phloem --sim-days 1095 --biome rainforest`, seeds 1 to 3, with and without autopilot: the plant lives in all 6 runs and the dry season comes each year. Pressure: water falls to 19-35% for evergreen plants in the dry season; drought-deciduous plants drop to 1-2 leaves and live on 30-40 g of sugar in year one. Final heights 2.6-5.0 m. About 27-30 ms per simulated day. No balance change made beyond the bug fix.
- Not checked: real mouse and keyboard play; the zoomed-out dry-season tint is subtle; smoke runs are not exactly repeatable between runs (frame timing), so woodland numbers differ run to run. A smoke run with a --shots folder that does not exist takes no pictures and still says OK (old behaviour, not changed).

## 2026-12-05 [Claude], branch 0.0.14: bare winter trees
- Backlog item 9 of ART_HANDOFF.md. Deciduous neighbours kept a small brown crown blob in winter (crown fullness floor 0.15). The floor is gone: the crown follows the real leaf share, and below 6% (winter keeps about 2%) it is not drawn at all, so the tree shows only trunk and forked limbs. It comes back as the leaves grow in spring. Test winter_crowns_are_bare. Guide: "Life on the ground" and What's new 0.0.14. Cargo version 0.0.14.
- Build cache had been deleted (target\ folders, 2026-12-05 12:44 UTC), so this is the one full rebuild: cargo build 18.6 min, no warnings; a second cargo build was a no-op (9 s). cargo test --lib: 46 passed. phloem --smoke-test --shots --saves twice in a row: SMOKE OK both (second run continued from the first save); screenshots checked (bare deciduous neighbours show limbs only). One folder, one target dir, no scratch clones: parallel clones each paid a full Bevy build.
- Staged the dev build (target\debug), not a release build: a release build is a second full Bevy compile (about 13 min).

## 2026-12-05 [Claude], branch 0.0.13: art merged with the version display
- At Franz's request: default branch itsura fast-forwarded to 0.0.13 (9c89b86) and renamed to main on GitHub; main is now the default, so a plain download or install.cmd gets the full game with art.
- ART_HANDOFF.md: full handoff for the next AI doing art (how the art is made, where each thing is drawn, rules, build/stage, branch rules, unseen items, backlog). 0.0.13 release build staged for the launcher (play\staged, 8782df7).
- New tree_shapes.rs, replacing the single blob, cone, mound and clump in rival_render. Four crown styles per kind: broadleaf round, tall oval, spreading flat-topped and loose lobed; conifer spruce, narrow column, drooping pine and tidy fir; shrubs and herbs varied in count and spread. Trunks now branch: broadleaf boles with a root flare fork into 2 to 4 limbs with side branches (bare in winter, they show as real branching trees); conifers have a tapering stem with low dead stubs; shrubs have several fanning stems. Rainforest look swaps these for buttressed giants, curved banded palm stems and shaggy tree-fern stems. Each plant picks a style and a turn by its id, so shared shapes never line up; still a handful of shared meshes, so drawing stays cheap. Test that every shape builds without NaNs at a sane size. Checked: build OK, tests OK, smoke OK; screenshots show forked limbs, varied crowns and bare winter branches.
- The simulation's late-summer seeding (rivals scatter seed, days 230 to 250) now shows: 90 white seed-fluff motes drifting on the air in that window, not in rain, not in the rainforest look. Test for the window. Checked: build OK, smoke OK.
- Fallen leaves on the ground now follow where plants actually shed leaves and wood (the soil's organic matter per cell, relative to the plot average), still scaled by the time of year. Hot days (27 A���C and up) give a pale, hazy sky and a yellower sun. A tree that dies in a storm lies flat on the ground as a log instead of standing as a snag. What's new line for 0.0.13 shortened to fit the Guide's limit. Checked: build OK, smoke OK.
- Shoot tips were not drawn; now each tip has a small bud from the simulation's own state: fresh green point while growing, brown and shrivelled after 3+ days without the sugar to grow, a fat red-brown winter bud once the plant has set for short days. Checked: build OK, smoke OK, aphid colonies clearly visible in 2_plant_summer.
- Things that were simulated but not shown, now drawn: dry topsoil turns the ground straw-coloured (most in the open); hoar frost whitens the ground after a night below freezing; an active storm makes the grass whip and blows up to 120 leaves across the plot (a few on breezy autumn days too); a neighbour short of water gets the dull, yellowed crown before its health drops; a dead tree stays as a grey, leaning snag for 240 days instead of vanishing. Smoke test calls a storm for a 12_storm shot. Test for drought, frost and blown-leaf amounts. Checked: build OK, smoke OK, storm shot shows rain and blown leaves.
- Aphids were only in the simulation; now drawn: a colony of small pale-green bodies (a few dark) crowding each infested shoot below the node, 4 to 22 by how bad it is, drawn larger than life, plus a lime ring around it so it can be found zoomed out. Fireflies bigger, brighter and more of them. Smoke test: dawn (6:30) and summer-night shots, and an aphid colony placed before the close summer shot. Checked: build OK, smoke OK, aphids seen in 2_plant_summer.
- Puddles in the dampest low spots fill after heavy rain and dry over a few days (wetness carried day to day; a few always in the rainforest look). Fallen logs (bark, mossy top, pale cut ends) on about 1% of shaded cells. Ground mist: large soft see-through discs drifting low on humid mornings and after rain, a light haze all day in the rainforest look (one shared material, its opacity follows the mist). Seven birds circle high over the canopy by day, banking, with a few flaps now and then. Tests for wetness, birds and mist timing. Checked: build OK, smoke OK, puddles seen in screenshots; logs, mist and birds not seen in the 13:00 shots.
The other session finished 0.0.12 (version in the window title and on the seed screen). Merged origin/0.0.11 (all the art so far) into it; one conflict in What's new, resolved by keeping both. (First merge used a stale local copy of 0.0.11 and missed the rainforest, critters and flowers; merged again from the fetched 0.0.11.) Cargo version 0.0.13. Art work continues on this branch in the real folder.

## 2026-12-05 [Claude], branch 0.0.12: version shown
Franz asked how to tell which version he is on. Done in a git worktree (E:\dev\Programs\Phloem-v12) from origin/0.0.11, because another session had uncommitted graphics work in the main folder (Franz OK'd working around it).
- Window title: "Phloem <version>". Seed screen: muted "Version <version>" at the right of the title.
- What's new 0.0.12. Cargo version 0.0.12.

### Checked
- `cargo build` no warnings; `cargo test --lib` 38 passed; smoke SMOKE OK; seed-screen screenshot shows "Version 0.0.12".

## 2026-12-05 [Claude], branch 0.0.11: art assets
- Wildflowers (scene.rs, ambience.rs): patches of one colour (white, yellow, violet, pink) on sunny open cells; each patch opens at its own time between late spring and late summer and lasts about a third of that window; in the rainforest look always in bloom, recoloured red, orange, magenta and gold. Test for the bloom timing. Checked: build OK, smoke OK; rainforest screenshot shows the flowers.
- Mushrooms (scene.rs, ambience.rs): small clusters on damp, shaded cells; come up through autumn (more after rain), gone by winter; always some in the rainforest look. Butterflies (24, four wing colours, flapping, wandering loops) on warm dry days from late spring to early autumn, 8:30-18:30. Fireflies (60, blinking) on warm summer nights. Tests for their timing.
- Snow cover, mushrooms and the ground mesh now update once per simulated day however the day moved on (the smoke test steps days directly), not only on the clock's day tick.
- Checked: build OK no warnings, smoke OK (82-110 ms/frame in smoke, which includes 2 simulated days per frame; the laptop was busy). Not seen in screenshots: butterflies, fireflies, settled snow (the shots are at 13:00 and these runs had no snowy day); Franz's part in play.
- Fix: paddle leaves had NaN points at the tip (sin(PI) a hair below zero raised to a power), so the rainforest herbs and ground cover could draw broken; the mesh test caught it, but the previous commit (025375f) was pushed before the test result was checked. The commit helper now refuses to push when a test fails.
- Rainforest art (rainforest.rs, new): emergent canopy tree (broad flat umbrella of blobs with lianas hanging below), palm (long arching pinnate fronds), tree fern (dense rosette of finer fronds), understory herb with big paddle leaves (banana/aroid), small broad-leaved ground cover; palette FOREST_FLOOR, LATERITE, RF_TUFTS. Shown with the new Gaea switch "Rainforest look" (look only: climate and species stay the woodland's): crowns swap shape in place (deciduous tree -> canopy tree, evergreen -> palm, shrub -> tree fern, herb -> big-leaf), evergreen colours all year, dark green mossy floor with a little red soil in sunny gaps, broad-leaved ground cover, no snow. Smoke test takes 9a_rainforest_close and 9b_rainforest_plot. Mesh test keeps them finite and near unit size. Checked: build OK no warnings, smoke OK, screenshots checked and tuned once (floor was too sandy, fronds too thin).
- Open question for Franz: a real rainforest biome (own climate, no winter, own species pool) vs. the look only; asked, not answered yet.
- Rival crowns by kind (rival_render.rs): evergreen trees are tiered conifers, deciduous trees keep the blob crowns, shrubs are low mounds of small blobs, herbs a clump of strap leaves. Checked: build OK no warnings, smoke OK (37 ms/frame), screenshots look right.
Franz freed the other session and asked for as many art assets as possible until he says stop; each piece is committed and pushed as it lands. Real folder, branch 0.0.11 from origin/0.0.10.

## 2026-12-05 [Claude], branch 0.0.10: real winter, better autopilot, manual saves
- Simulation: deciduous rivals (leaf life under 300 days) drop their leaves on short days below 12 C (8% of what is left per day, down to 2%), taking back a quarter of the leaf sugar and half the leaf nitrogen; they leaf out again in spring through normal growth. Light reaches the ground in winter and early spring. `Rival::deciduous` and `Rival::foliage` are shared with the drawing, which now follows the real leaf area. Test: deciduous_rivals_drop_leaves_for_winter. 3-year runs: rival numbers and the plant's results in the same range as before.
- Autopilot: measured which of its actions cost height (3 years, 4 seeds): waking side buds did. It now wakes one only with stored sugar over 3x the winter need, at most once in 9 days. Result: as tall as or taller than a plant left alone (1.7-4.4 m, was 1.5-3.3 m).
- Manual saves (Franz asked): Save as button and Ctrl+Shift+S open a name box (default: the game date). Saved as saves/<game>/manual-<unix secs> <name>.save next to the history points; the history setting never removes them. While the box is open every key types (ButtonInput is reset in PreUpdate). Load: the game's button is now "Saves (n)"; its list shows Manual saves (Load as a separate copy, Delete asks once more) above Earlier points. Errors go to the toast and the log.
- Top bar: the weather moved to a second line under the date so all buttons fit.
- Guide: save_as entry, history wording, What's new 0.0.10.

Made in the main folder on a local 0.0.8 while another session pushed 0.0.8 (art pass) and 0.0.9 (leaf sway); the push was rejected, so it became 0.0.10 from origin/0.0.9 (merged; conflicts only in the version, What's new, WORKLOG, ROADMAP and Cargo.lock, resolved by keeping both).

### Checked
- `cargo build` no warnings; `cargo test --lib` 32 passed; smoke SMOKE OK twice (opens Save as, screenshot, saves; checks a manual file was written).
- Not tested by mouse: typing a name, the Load list of manual saves, Delete.

## 2026-12-05 [Claude], branch 0.0.9: your plant's leaves sway
Franz said go on the next art item after 0.0.8. Done in E:\dev\Programs\Phloem-art again, from origin/0.0.8.
- plant_render.rs: the leaf mesh keeps each point's resting position and how far it may swing (zero at the node, most at tips and edges, a phase per leaf). Up to 30 times a second the points are moved by the same breeze as the grass (real time, so also while paused; stronger on cloudy days). On the CPU because Bevy 0.20.1's shader sources were not available to build a vertex shader from.
- Zoomed out past 8 m of view height, the leaves are put back at rest once and left alone (no work, no upload).
- After each rebuild of the plant the new leaves move on the next step, so nothing jumps.
- Guide: "Life on the ground" mentions your leaves; What's new 0.0.9. Cargo version 0.0.9.

### Checked
- `cargo build` OK, no warnings; `cargo test --lib` 35 passed (new: the breeze stays small).
- Smoke test: SMOKE OK; screenshots show whole, normal leaves. Frame time (smoke, includes 2 simulated days per frame): 0.0.8 measured 71 and 43 ms on two runs, this build 41 ms with the zoom-out rest (98 and 56 ms before it). The laptop was busy with another session, so these numbers are noisy.
- Not checked: the motion itself (screenshots are still pictures; Franz's part), a weak iGPU.

## 2026-12-05 [Claude], branch 0.0.8: art pass
Franz asked for graphics work. Done in a separate clone (E:\dev\Programs\Phloem-art) because another session had uncommitted 0.0.5 work in the main folder; started from 0.0.4; the other session pushed 0.0.5 and 0.0.6 meanwhile, and then 0.0.7 while I merged, so this became 0.0.8 on top of 0.0.7 (merged; conflicts in ROADMAP, WORKLOG, What's new, the sky colours and the rival crown colours resolved by keeping both; 0.0.7's deciduous crown logic kept as is, now drawn with the new faceted crown mesh).
- src/game/palette.rs (new): one soft palette for foliage, bark, ground, strata, tufts, litter, sky, pollen and dew; shared mix/shade and a stable hash for colour variation.
- Plant (plant_render.rs): leaf blades with a curved, slightly folded midrib and an outline per species (oval, narrow, heart, lobed; from the hue gene, cosmetic only); stems go green, then tan, then grey-brown bark with dark furrows and darker node rings.
- Ground (scene.rs): faceted per-triangle shading, moss in damp shade, fallen leaves that build up in autumn, stay over winter and rot away by summer (more under canopy), wavy strata on the walls, faceted two-tone rocks, olive (not sand-coloured) dormant grass.
- Rivals (rival_render.rs): crowns made of five faceted blobs, lighter on top; autumn turns some hues red, some orange.
- src/game/ambience.rs (new): grass and ferns sway (real time, so also while paused, more on cloudy days); 80 pollen motes on spring and summer days; dew drops on tufts on damp mornings outside winter.
- Guide: new entry "Life on the ground", leaf shapes added to "Reading the plant", What's new 0.0.8. Cargo version 0.0.8.

### Checked
- `cargo build` OK, no warnings; `cargo test --lib` 32 passed (new: palette hash, pollen and dew timing).
- `phloem --smoke-test --shots`: SMOKE OK. Screenshots compared with an unchanged 0.0.4 build: leaf shapes, bark, rocks, crowns, litter and pollen show; ground no longer looks like sand in early spring.
- Not checked: frame time with sway on a weak iGPU (sway touches every tuft each frame, a few thousand transforms); dew seen in a screenshot (the smoke shots are all at 12:57); real play (Franz's part). Not staged to play\ (separate folder).

### Known issues and next
- Your own plant's leaves do not sway yet (needs a vertex shader or a cheaper rebuild).
## 2026-12-05 [Claude], branch 0.0.7: improvements chosen by Claude
Franz invited improvements toward the game's goal. Three items from the known-issues list:
- No messages for the player's own actions (Franz's rule): waking, pinching and pruning no longer show a message (the bud colour and the plant show it). Messages stay for what could not be done (spent bud, seedling base, nothing there).
- Below: the roots of up to 12 nearby rivals (roots within 2 m of your stem) are drawn in grey next to your cream roots, so the competition underground can be seen. Same root drawing as the player (`root_system`), from `Rival::root_reach` (now shared with the simulation) and part of the rival's root mass.
- Rivals through the year: plants with leaf life under 300 days are deciduous (most trees and shrubs in practice): autumn orange-red, a small grey-brown knot in winter with the trunk showing, light green leaf-out in spring. Evergreens darken slightly in winter. Rival visuals now redraw whenever the simulated day changes, not only on clock ticks.
- Guide: Below and Other plants entries, What's new 0.0.7.

### Checked
- `cargo build` OK, no warnings; `cargo test --lib` 31 passed. Smoke SMOKE OK; screenshots checked: winter plot (bare deciduous, green evergreens), Below with a neighbour's grey roots.
- Visual only: the simulation is unchanged (rivals still keep their leaf area in winter; only the drawing changed).
- Not tested by mouse: Franz's part.

## 2026-12-05 [Claude], branch 0.0.6: Gaea mode and Keep on seeds
Franz asked for a developer mode ("Gaea mode") to switch things on and off for testing, and a way to keep a good seed when rerolling.
- Gaea mode (src/game/gaea.rs, src/sim/gaea.rs; Gaea button in the top bar, F2): switches for Weather events, Pests, Rivals (off: they stand still), Seasons (off: the day of the year is held), Always noon (sun only) and Light grid (gizmo lines per light cell holding leaves, purple to yellow); Fill water / sugar / nitrogen; speeds 6 (0.15 s a day) and 7 (0.05 s; up to 8 days per frame); Weather tomorrow for each of the six events. Nothing is saved; switches start on. No log lines for these (Franz's own actions).
- Sim: World.gaea (not saved), Climate.locked_doy, Hazards.roll takes the weather / pest switches, events::make shared by roll and Gaea.
- Seed screen: a Keep button on each seed (green when kept); Reroll replaces only the others and is greyed out when all three are kept.
- Guide: Gaea mode and Keep entries, Reroll rewritten, What's new 0.0.6.

### Checked
- `cargo build` OK, no warnings; `cargo test --lib` 31 passed (new: Gaea switches freeze rivals and the calendar, stop events, a called storm arrives, fills work).
- Smoke with --shots and --saves: SMOKE OK; it keeps seed 1, rerolls and checks the kept seed stayed and another changed; opens Gaea with the light grid (screenshot checked), the Guide and Settings.
- Not tested by mouse: the Gaea buttons, speeds 6 and 7 in a real session (Franz's part).

## 2026-12-05 [Claude], branch 0.0.5: save history and smaller saves
Franz asked for earlier points per game in tiers (frequent for the latest year, yearly before), a limit on how many are kept, and a setting so the player chooses.
- Settings window (src/game/settings.rs; Settings button in the top bar and on the seed screen, Esc closes): Save history with five choices: Seasons, then years (default, 10 at most), Months, then years (16), Every year (10), Every month, no limit, Latest only. Remembered in phloem-settings.txt (history=...). A choice that would delete points says how many (across all games) and waits for Apply or Cancel; nothing is deleted without it.
- Points (src/game/saves.rs): written in saves\<game>\day-NNNNN.save whenever the setting's step (season, month or year) changes, together with the normal save; then trimmed: the latest year keeps one point per step, earlier years the first point of each year, the oldest go first past the cap. Late December counts as the following winter. A failed write shows a message and goes to phloem.log.
- Load: each game with earlier points has a History (n) button listing them ("Year 3, Spring (April)"). Playing from a point starts a separate copy with its own save; the original game and its history stay unchanged.
- Saves are gzip-compressed JSON (.save). Plain .json saves from 0.0.3 / 0.0.4 still load (test). Size about a third of before (2.0 MB to 0.65 MB for a 2-year game), not the tenth I estimated.
- Guide: Settings and Save history entries, What's new 0.0.5. Smoke test opens Settings once (7_settings).

### Checked
- `cargo build` OK, no warnings; `cargo test --lib` 30 passed (new: history tiers and caps, point labels, old saves still load).
- Smoke with --saves, twice on one folder: SMOKE OK both; the second run continued the game; points written and trimmed as designed (one per earlier year, the latest year by season). Screenshot of the Settings window checked.
- Not tested: clicking History, playing from a point and the Apply / Cancel step by mouse (Franz's part).

## 2026-12-05 [Claude], branch 0.0.4: updates without touching the open game (dev tool)
Franz asked that the copy he plays be separate from the builds Claude makes, so updates can land while he plays and are used the next time he starts the game. A dev tool, not part of the game.
- tools/launch.ps1: the shortcut runs it (hidden PowerShell, minimized). If play\staged\Phloem.exe exists and the game is not open, it replaces Phloem.exe (copy to .new, then move), moves version.txt, logs "Updated to ..." in launcher.log (anonymized), then starts the game. A failed swap is logged and the previous version starts. Saves and settings are never touched.
- tools/stage.ps1: smoke-tests the newest build off-screen (-NoTest skips), then stages it with a version line (Cargo version, branch, commit); the first time it places the game directly. Also refreshes launch.ps1.
- install.ps1: uses stage.ps1 instead of copying over Phloem.exe; the shortcut now points to the launcher.
- Laptop: play folder E:\dev\Programs\Phloem\play (git-ignored), set up with 0.0.4; phloem-settings.txt copied from target\debug; the desktop shortcut now runs the launcher.
- Guide: What's new line for 0.0.4. Cargo version 0.0.4.

### Checked
- `cargo build` OK, no warnings; `cargo test --lib` 29 passed.
- In a throwaway folder: stage (smoke test passed, game placed), stage again (staged), `launch.ps1 -NoStart` swapped the staged build in and logged "Updated to ...". Folder deleted afterwards.
- Not tested: starting the game through the shortcut (would open a window on screen; Franz's part), the "game is already open" path, install.cmd end to end.

## 2026-12-05 [Claude], branch 0.0.3: saving and the Guide
Franz asked for one ongoing save per game that feels like a single save, the ability to load other games, and an in-game Guide that grows with the game and is updated with every change.
- Saving the world: serde on every simulation struct (Vec3 as [x, y, z]; the light field is rebuilt, not saved). A saved world continues exactly like the original (test).
- Save files (src/game/saves.rs): one JSON file per game in saves\ next to Phloem.exe, named after the plant and the time it was planted (UTC). Written to a .tmp file first, then renamed over the old one. Saved on planting, at each new season, on Save (button or Ctrl+S) and when the window closes. A failed save shows a message and goes to phloem.log.
- Seed screen: Continue (the latest game, greyed out until there is one; its tooltip names the game) and Load (all games, newest first, with name, year, season and how long ago; unreadable files greyed out with the reason and never touched). Loading another world rebuilds the ground, walls, grass, rocks, rivals and the plant (WorldGen).
- Guide (src/game/guide.rs, guide_text.rs): F1, H (in the game) or the Guide buttons; six topics, 43 entries, What's new. All HUD and seed-screen tooltips now come from the Guide text. AGENTS.md (new) makes updating the Guide part of every change; tests fail if a control has no entry, an entry is too long, or What's new has no line for the version in Cargo.toml.
- Buttons never wrap their label (no-wrap, no shrink).
- Smoke test: `--saves DIR` saves there; if a game is already there, the run presses Continue instead of planting. Also opens the Guide once (screenshot 6_guide).

### Checked
- `cargo build`: OK, no warnings. `cargo test --lib`: 29 passed (new: save round trip with a broken file left untouched, file names and dates, Guide completeness and limits, What's new).
- Smoke, 3 runs on one saves folder (seeds 9, 33, 77): run 1 planted and saved on exit (one 2.0 MB file); runs 2 and 3 pressed Continue and carried on from day 627 and day 1326 in a world with a different start seed; same file updated each time. All SMOKE OK. Screenshots checked: seed screen with Guide / Continue / Load, a continued game drawn correctly, the Guide panel.
- Not tested: Load list clicks and the Save button by mouse (Franz's part), a disk-full or read-only save folder.

### Known issues and next
- Save files are about 2-3 MB (larger than the "few hundred KB" estimated): plain JSON of every phytomer, rival and soil cell. Fine for now; compress later if needed.
- File names use UTC time.
- Games can only be continued from the seed screen; there is no "back to the seed screen" during play yet.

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


