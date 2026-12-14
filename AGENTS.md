# Phloem: rules for anyone changing the game (people and AIs)

Read README.md, VISION.md, ROADMAP.md, the end of WORKLOG.md, and any AGENTS.md inside folders you edit.

## Plant Architecture & Art Rule
- Build with `CARGO_HOME=E:\dev\toolchains\cargo-home`. Never delete `target`.
- Simulation first, art is optional: `src/sim/` owns all plant shapes, anchors, traits, and species without depending on PNGs, `assets/`, or art-generated files. Never require or generate art to add or test plants.
- Use one 3-layer model everywhere (no duplicate category enums):
  1. **Body (`BaseStructure` + `Subtype`), physical shape only:** `Tree` (`BroadleafTree`, `Conifer`, `Palm`, `Columnar`), `Shrub` (`WoodyShrub`, `Scrub`), `Herbaceous` (`BroadleafHerb`, `Fern`, `Graminoid`, `Succulent`), `Vining` (`Liana`, `Creeper`), and later `Mat` (`Moss`, `Lichen`).
  2. **Anchor (`Anchor`), where it attaches:** `Soil`, `Epiphyte`, `Aquatic`, `Parasitic` (never put these inside Body).
  3. **Traits & DNA:** `Pollination`, `SeedTravel`, `Runners`, `Season`, `traps`, and gene values.

## Plant Architecture & Art Rule
- Build with `CARGO_HOME=E:\dev\toolchains\cargo-home`. Never delete `target`.
- Simulation first, art is optional: `src/sim/` owns all plant shapes, heights, traits, and species without depending on PNGs, `assets/`, or art-generated `FLORA`. Never require or generate art to add or test plants.
- Use one Meristem-First model everywhere (`src/sim/structure.rs`, no duplicate form/habit enums):
  1. **`PlantBody` (shared by `Plant`, `Rival`, `SpeciesRow`, `CatalogSpecies`, and `CustomPlant`):** `GrowthForm` (`Branching`, `SingleCrown`, `SingleTip`, `Rosette`), `VectorKind` (`Woody`, `GreenStem`, `Succulent`, `Fibrous`), explicit `max_height_m`, and additive `NutrientFlags` (`epiphyte`, `carnivorous`, `parasitic`, each reducing solo soil-root uptake).
  2. **`PlantWays` & DNA:** `Pollination`, `SeedTravel`, `Runners`, `Season`, and the 21 gene values.
  3. **Visual Skin (strictly optional in `src/game/`):** `BodyPlanKind`, `Morphology`, `SurfaceStyle`, and `FLORA` art cards keyed by binomial.

## The Guide grows with the game
The in-game Guide (src/game/guide_text.rs) explains every control, number and idea. Tooltips are taken from it, so the Guide and the controls never disagree.
- Any change to what the player sees or how the game works updates the Guide **in the same change**: add an entry for a new control or idea, rewrite entries whose behaviour changed, remove entries for things that are gone.
- Every version adds a line at the top of the "What's new" entry (a test fails if the version in Cargo.toml has no line).
- New buttons use `gbutton(label, action)` and give their `Action` a Guide key in `Action::guide_key`; other tooltips use `guide_text::tip("key")`. Tests in src/game/guide.rs fail if a control has no entry or an entry is too long (tip 60 words, body 400).
- Same language as the rest of the UI: plain words, short sentences, no jargon without an explanation.

## UI
Follow the design language of Franz's other apps (Lalim's DESIGN_GUIDE.md): real buttons, a tooltip on every control, no hint text on panels, square corners. See VISION.md section 11.
Colours: different colours from the shared ones are allowed where it makes sense (Franz, 2026-12-10). Phloem may use its own panel, button and text colours to match its paper-diorama look, as long as they are named constants used consistently across Phloem's whole UI (never a one-off colour for the same job) and text stays easy to read.

## Saves
Saved games (saves\ next to Phloem.exe) must keep loading. When a saved struct changes, give new fields a `#[serde(default)]` or raise `FORMAT` in src/game/saves.rs and convert old files. Never change or delete a save file the game cannot read; report it instead.

## Updating the copy Franz plays (dev tool)
After a change passes its checks on the laptop, run `tools\stage.ps1` (it smoke-tests the newest build and stages it in play\staged\). Never copy over play\Phloem.exe or touch play\saves directly: the launcher swaps the staged build in when Franz next starts the game.

## Checks before handing back
`cargo build` (no warnings), `cargo test --lib`, and `phloem --smoke-test --shots DIR` (add `--saves DIR` twice in a row to test saving and Continue). Record the results in WORKLOG.md.