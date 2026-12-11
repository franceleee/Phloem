# Adding a New Species to Phloem

This is the step-by-step workflow for adding a new plant species to the cardboard-diorama look and species database.

## Main Growth Habits (Per Species, Regardless of Genus)
Each species is assigned its own habit independently of its genus (since a single genus can contain trees, vines, and herbs):

- **Tree types:** woody trees and palms.
- **Vining types:** lianas, climbing figs, vanilla, and other climbers.
- **Herbaceous types:** aroids, calatheas, shrubs, and forest-floor herbs.
- **Air types:** epiphytes, ferns, orchids, parasitic plants, and carnivorous plants (plants that take nitrogen from sources other than the soil itself).

## Steps to Add a Species

1. **Add the life-stage card image**
   - Place `<Genus>_<species>_life.jpg` (or `_life_p2.jpg` if there are multiple) in `workspace\flow assets 2k` (or the folder pointed to by `PHLOEM_CARDS`).
   - Plants should stand left-to-right from youngest to mature with clear gaps between stages.

2. **Add the species row in `tools/make_paper.py` and `src/game/species_db.rs`**
   - Append `(binomial, common_name, form, kind, expected_stages)` to `SPECIES` in `tools/make_paper.py`.
   - If any stage doesn't cut cleanly (e.g. a pale stem or overlapping label), map its replacement index in `USE`.
   - Add the species' accepted binomial, common name, family, per-species `GrowthHabit` (`Tree`, `Vining`, `Herbaceous`, or `Air`), literature `min_height_m` / `max_height_m`, and field-guide note to `SPECIES_DB` in `src/game/species_db.rs` (`cargo test --lib` verifies every `FLORA` species has a valid entry).

3. **Run the paper-cutout generator**
   ```powershell
   $env:PHLOEM_CARDS="E:\dev\Programs\Phloem\workspace\flow assets 2k"
   python -I tools/make_paper.py
   ```
   This automatically:
   - Cuts the last four stages (`seedling`, `sapling`, `juvenile`, `mature`).
   - Bakes the 2–3 px die-cut kraft/cream cardboard edge with directional bevel lighting.
   - Writes the 2048×512 PNG strip to `assets/paper/<Genus>_<species>.png`.
   - Regenerates `src/sim/flora.rs` and `src/game/paper_cards.rs` in matching order.

4. **Verify & stage**
   - `cargo build` (must compile with 0 warnings).
   - `cargo test --lib` (verifies every strip reads cleanly and every growth form has cards).
   - `phloem --smoke-test --shots DIR` (inspect the new species in-game).
   - `tools\stage.ps1` to stage the build.
