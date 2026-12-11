# Art handoff (graphics work on Phloem)

Written by [Claude] on 2026-12-05 for whoever picks up the art next (Gemini or another AI).
Current branch with all art: **0.0.13** (last commit 8782df7). Old scratch copies live in `workspace\` (git-ignored, see
workspace\README.md): do not work there.

Read first: README.md, AGENTS.md (rules for everyone), VISION.md (section on look: "stylized
low-poly, soft palette: a diorama or terrarium, not photorealism", "lush first"), WORKLOG.md.

## 1. How the art is made
Shapes are built in Rust at start-up (no model files). Since 0.0.20 a few **painted textures** (assets/textures, made from
Franz's botanical paper-collage cards by tools/make_textures.py, embedded with include_bytes!) lie over some of them:
bark, moss and lichen on trunks (`textures::planar_uvs`); leafy crowns (broadleaf, shrub, dipterocarp) are
built of paper-leaf cards (`tree_shapes::leaf_cards`, alpha-cut sprays from leaves.png) instead of faceted blobs.
Art direction (Franz, 2026-12-10): follow those cards as closely as possible. Since 0.0.21 the target is a
shoebox diorama: plants are paper cut-outs from the life-stage cards (src/game/paper.rs, tools/make_paper.py;
cards are named Genus_species_kind.jpg, kind life, hero, macro or habit, and a new species is one row of make_paper.py's SPECIES);
the 3D shapes below are the classic look (`--classic`, Gaea Paper look off) and are being replaced. Every shape is built as a low-poly,
flat-shaded mesh with colours in its vertices, and shared by many entities. "Adding an asset" means
writing a mesh function and spawning or swapping it in.

Key helpers (src/game/scene.rs):
- `tri(pos, nor, col, a, b, c, ca, cb, cc)`: one flat triangle; normal is (b-a)x(c-a).
- `build_mesh(pos, nor, col)`: makes the Mesh (an empty mesh becomes one hidden triangle).
- `lin(Color)`: sRGB colour to the linear vertex colour.
- src/game/tree_shapes.rs has a `Parts` builder with `face` (auto-winds a triangle to face away
  from an inside point, so you never fight winding), `tube` (tapered bark tube) and `blob`
  (faceted foliage ellipsoid). Reuse it for new organic shapes.

Colours: **only from src/game/palette.rs** (one soft palette for the whole diorama), plus
`mix`, `shade`, `hash01` (stable per-item variation that never flickers). Add new named
constants there rather than inline colours.

Tinting trick used everywhere: vertices hold white/grey shading only; the material's
`base_color` gives the hue. That lets one mesh serve many colours and lets seasons/health recolour
a material instead of rebuilding meshes (see rival crown materials, flower materials).

## 2. Where each thing is drawn
| File | What it draws |
|---|---|
| palette.rs | All colours. |
| plant_render.rs | The player's plant: stems with bark ageing, leaves per species shape, aphid colonies (+ lime gizmo ring), shoot-tip buds (growing / hungry / winter), bud gizmos. Rebuilt when the plant changes. |
| rival_render.rs | Neighbouring plants: crown + trunk entities per rival, crown materials by hue x deciduous x health (thirst counts), seasonal colours (rainforest: dry-season yellowing, wet-season flush), snags of dead trees (240 days; storm-killed ones lie flat), rainforest mesh swap, cut-away near the camera. |
| tree_shapes.rs | Crown styles (4 each: broadleaf, conifer, shrub, herb) and branching trunks (broadleaf forks, conifer stem, shrub stems; rainforest buttress, palm, tree fern). A rival picks style by `hash01(id, 31)` and a yaw by `hash01(id, 33)`. Branching trunks are scaled evenly by the bole height. |
| rainforest.rs | Rainforest crowns: emergent umbrella with lianas, palm, tree fern, big-leaf herb, ground leaf tuft. |
| scene.rs | Ground mesh (season grass, moss, wet soil, drought straw, frost, snow, litter from real organic matter, rainforest floor), diorama walls, rocks, decor spawn (tufts, ferns, dew, mushrooms, wildflowers, fallen logs, puddles), sun/sky/heat haze. |
| ambience.rs | Everything that moves or comes and goes: grass sway (storm gusts), pollen, dew glint, rain/snow, settling snow, mushrooms (autumn), wildflower bloom, butterflies, fireflies, puddles filling, birds, ground mist, storm-blown leaves, seed fluff. |
| below.rs | The Below layer (roots, soil cut-away). |
| gaea.rs | Gaea (test) switches, including "Rainforest" (index 6, sets the game's real biome); `GaeaView.rainforest` follows the biome. |
| smoke.rs | Smoke test with screenshot plan. |

## 3. Rules and patterns that matter
- **Follow the simulation's state.** The best art shows something the simulation already knows
  (Franz asked for this explicitly). Read fields from `sim.0` (World, Plant, Rival, Climate, Soil,
  Hazards); never change the simulation for looks. If an idea needs new simulation, ask Franz first.
- **Per-day updates use `sim.0.climate.day`** stored in a `Local<Option<u32>>`, not only the
  `DayTicked` flag: the smoke test steps days without setting it.
- **Real-time motion uses `Time<Real>`** so it keeps moving while the game is paused.
- **Hide by scaling to zero** (`Vec3::ZERO`), and only write a Transform when it changes.
- Decor sitting on the ground gets `Decor(pos)` so the Below cut-away can hide it. Small
  floating things get `bevy::light::NotShadowCaster`.
- **Share meshes and materials**: hundreds of rivals must batch into a few draw calls. Do not
  create a mesh per entity.
- Rainforest: `GaeaView.rainforest` follows `sim.0.biome()` (0.0.15). When it flips, meshes are
  swapped in place via `meshes.get_mut(handle)`; temperate-only effects (snow, frost, seeding)
  are switched off. The rainforest's seasons are `Season::Wet` and `Season::Dry`; dry-season
  looks read `scene::rf_dry_look` (ground, ground cover) and the real leaf area (bare crowns).
- Files use **CRLF** line endings; keep them.
- **The Guide must change in the same commit** (AGENTS.md): describe what the player now sees in
  src/game/guide_text.rs ("ground_life" entry and the What's new line). Tests fail if a tip is over
  60 words or a body over 400 words; the What's new body is near its limit, keep lines short.
- No text hints on screen; tooltips only (Franz's UI language).

## 4. Build, check, stage (laptop)
```
set CARGO_HOME=E:\dev\toolchains\cargo-home      (nothing on C:)
cargo build                 (must have no warnings)
cargo test --lib            (45 tests now; add one for any new timing/amount function)
target\debug\phloem.exe --smoke-test --shots <some folder>
```
Smoke screenshots (look at them; the clock is set per shot):
1_seedling_close, 2_plant_summer (has an aphid colony on purpose), 2b_first_winter,
3_neighbourhood_autumn, 3b_below_ground, 4_whole_plot, 5_light_map, 6_guide, 7_settings,
8_gaea, 9a_rainforest_close, 9b_rainforest_plot, 9_save_as, 10_summer_dawn (6:30),
11_summer_night, 12_storm (storm forced at frame 274).
To add a shot, extend the `plan` array in smoke.rs: (frame, view height, map mode, name, time of day 0..1).

To let Franz play it: `cargo build --release` then `tools\stage.ps1 -Exe target\release\phloem.exe`.
The desktop shortcut runs play\launch.ps1, which swaps the staged build in on the next start.
Never copy over play\Phloem.exe or touch play\saves.

## 5. Branch and commit rules (Franz's)
- `git fetch --all` first; another AI may have pushed. New work goes on the next numbered branch
  (0.0.14 from 0.0.13, or higher if taken), and Cargo.toml version + a What's new line match it.
- Never push to main (the default branch; Franz merges into it). Never force-push, rebase or reset. If a push is rejected: pull,
  merge, push; on a conflict stop and tell Franz.
- Commit messages start with your AI name in brackets, e.g. "[Gemini] Phloem 0.0.14: ...".
- Add a WORKLOG.md entry (newest first) with what changed and what was checked.

## 6. Not yet seen in a screenshot (logic is unit-tested only)
Settling snow on the ground, hoar frost, fallen logs, ground mist, seed fluff, butterflies,
storm-felled trees lying flat, rainforest emergent crowns from above. Worth a shot each.

## 7. Ideas backlog (all use existing simulation state)
1. **Storm-broken limbs of the player's plant**: `Plant::storm` marks phytomers dead and they just
   vanish; draw the fallen branch on the ground for a while (do not draw branches the player pruned).
2. **Rival crowns sway** in wind and harder in storms (they only move once per day now).
3. **Late-frost damage**: blackened young leaves after a LateFrost hazard (check what leaf health
   colouring already shows first).
4. **Nitrogen-starved neighbours** paler (Rival.n_pool) and **shaded, struggling** ones thinner.
5. **Rainforest variety** (done in 0.0.18): palm, tree fern and big-leaf meshes take a style
   parameter (4 styles each, like the dipterocarps). Ground tufts still have one shape.
6. **Epiphytes and moss on old trunks** in the rainforest look; **lichen** on old temperate bark.
7. **Soil strata detail** on the diorama walls showing real soil water per layer (Soil.water).
8. **Seedlings**: new rivals currently appear as small adults; a two-leaf seedling shape for young
   ones (Rival.age small).
9. **Winter rival crowns**: bare deciduous trees still keep a small brown blob (leafiness floor
   0.15); with real limbs now, the floor could drop so winter trees are truly bare.

## 8. Rainforest: resolved (0.0.15)
Franz decided: the rainforest is a real biome, chosen on the seed screen (Place: Woodland or
Rainforest). Its hard season is a dry season with aestivation, not winter. Other growth forms
(lianas, creeping figs, epiphytes, carnivorous plants) come later and need new shapes then.
Smoke shots for it: run `--smoke-test --biome rainforest --shots DIR` (rf1 to rf8, with
rf3_dry_season and rf4_dry_season_plot in the dry season). rf9c_new_plants sets one of each pitcher plant and aroid form round the plant (`props::PropShowcase`).
