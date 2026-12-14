# Adding a New Species to Phloem

Phloem is **simulation-first, art-optional**: you can add and play any species in `src/sim/species.rs` without generating or requiring PNG art. Optional botanical art cards wrap onto the 3D meshes by binomial whenever present.

## Meristem-First Structure (`PlantBody` + `PlantWays`)
Every species is defined by one shared structural profile in `src/sim/structure.rs` (no separate habit enums):

- **`GrowthForm`:** `Branching` (trees, woody shrubs, branching herbs), `SingleCrown` (palms, bananas, tree ferns), `SingleTip` (climbing or creeping vines), `Rosette` (forest-floor herbs, ferns, basal rosettes).
- **`VectorKind`:** `Woody`, `GreenStem`, `Succulent`, or `Fibrous`.
- **`max_height_m`:** explicit physical height ceiling in metres.
- **`NutrientFlags`:** additive `epiphyte`, `carnivorous`, and `parasitic` channels (each scaling down solo soil-root draw).
- **`PlantWays`:** `Pollination`, `SeedTravel`, `Runners`, and `Season`.

## Steps to Add a Playable Species

1. **Add the simulation definition in `src/sim/species.rs`**
   - Add `(binomial, common, PlantBody)` to `CATALOG_BASE` and its `PlantWays` + gene ranges to `build_standard_catalog()`.
   - Optionally add field-guide metadata (family, wild height range, note) in `src/game/species_db.rs`.
   - At this point the species is already playable on the seed screen, spawns with its real meristem physics, reproduces faithfully across generations, and renders cleanly unskinned in 3D.

2. **Optional: add botanical card art**
   - Place `<Genus>_<species>_life.jpg` in `workspace\flow assets 2k` (or `PHLOEM_CARDS`), add the entry in `tools/make_paper.py`, and run:
     ```powershell
     $env:PHLOEM_CARDS="E:\dev\Programs\Phloem\workspace\flow assets 2k"
     python -I tools/make_paper.py
     ```
   - Or add custom `leaf.png` / `bark.png` under `plants/<slug>/`.

3. **Verify & stage**
   - `cargo build` (must compile with 0 warnings).
   - `cargo test --lib` (all simulation, species, and Guide tests passing).
   - `phloem --smoke-test --shots DIR --saves SDIR` (run twice to verify Save & Continue).
   - `tools\stage.ps1` to stage the build.
