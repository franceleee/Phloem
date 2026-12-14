# Phloem Handoff: Wire All 43 Standard Species & Balance Non-Tree Habits

**Current version:** `0.0.55` (43-species catalog was added in `0.0.54`, `0.0.55` added traps/parasitism and critters).  
**Repo / Workflow rules (IMPORTANT):**
- Read `README.md`, `VISION.md`, `ROADMAP.md`, `WORKLOG.md`, and `AGENTS.md` first.
- Never edit, commit, or push in Franz's local checkout (`E:\dev\Programs\Phloem`). Work in the AI clone (`E:\dev\ai_clones\Phloem`) on the next numbered branch (e.g., `0.0.56`), and wait for Franz's explicit `"go"` before editing files.
- Follow `AGENTS.md`: update `src/game/guide_text.rs` (including a new `What's new` line for the bumped version), keep saves backwards-compatible (`#[serde(default)]` on any new `Plant` fields), and verify with `cargo build` (0 warnings), `cargo test --lib`, and `phloem --smoke-test --shots DIR` + `--saves DIR` twice.

---

## 1. Problem Summary

When the 43 standard `FLORA` species were made selectable in `0.0.54`, only **DNA rolling** and **visual overrides** (`CustomPlant` / `apply_custom()`) were hooked up. The rest of the UI and simulation still resolves the player's species through `Plant::kind()`, which only searches the original **6 starter `SPECIES`** (3 trees, 1 shrub, 1 palm, 1 fern — **zero herbs**).

Additionally, the core gameplay math was originally tuned for a branching woody tree racing into the canopy, so non-tree habits (`Herb`, `Fern`, `Palm`, `Shrub`) are either misclassified as trees or penalized by tree-only thresholds.

---

## 2. Exact Bugs & Half-Wired Locations

### A. Species Identity & Ways of Living Still Locked to the 6 Starters
1. **Seed choice cards** — [choose.rs](file:///e:/dev/Programs/Phloem/src/game/choose.rs#L484-L491):
   - `spawn_card()` ignores `st.catalog_species` and `st.custom_species` and always calls:
     ```rust
     let sp = &crate::sim::species::SPECIES[crate::sim::species::closest(|g| dna.value(g))];
     ```
   - Result: picking e.g. *Alocasia baginda* rolls *Alocasia* DNA, updates the top button to `All 43 (Alocasia baginda)`, but labels the 3 seed cards as `Hura crepitans, sandbox tree` or `Mangifera indica, mango` with those starters' tooltips.
2. **In-game HUD plant panel** — [ui.rs](file:///e:/dev/Programs/Phloem/src/game/ui.rs#L655-L658):
   - Uses `let k = p.kind(); format!("{}, {}", k.binomial, k.common)` instead of the real catalog/custom species.
3. **Save headers** — [saves.rs](file:///e:/dev/Programs/Phloem/src/game/saves.rs#L160):
   - Stores `world.player.kind().common` instead of the actual species.
4. **Core `Plant::kind()` resolution** — [plant.rs](file:///e:/dev/Programs/Phloem/src/sim/plant.rs#L539-L548):
   - `Plant::kind()` returns `&'static SpeciesRow` indexed into `SPECIES[0..6]`.
   - `Plant::apply_custom()` ([plant.rs](file:///e:/dev/Programs/Phloem/src/sim/plant.rs#L422-L427)) only sets `custom_id`, `custom_binomial`, `custom_morphology`, and `custom_surface`. It does **not** set habit, pollination, seed travel, runners, flowering season, common name, or acclimation gene ranges.
5. **Downstream callers broken by `p.kind()`**:
   - **Flowering / pollination / spores** — [bloom.rs](file:///e:/dev/Programs/Phloem/src/sim/bloom.rs#L196-L197), [bloom.rs](file:///e:/dev/Programs/Phloem/src/sim/bloom.rs#L318-L320): reads `p.kind().pollination`, `p.kind().travel.row().dry_only`, `p.kind().season.window()`.
   - **Offspring, runners, and lineage** — [offspring.rs](file:///e:/dev/Programs/Phloem/src/sim/offspring.rs#L106-L160) (and throughout `offspring.rs`):
     - `SoilSeed::species` and `Lineage::species` are `u16` indices into the 6-element `SPECIES`, and `lineage_species()` indexes `SPECIES[k]`.
     - Result: an *Alocasia* loses its `Runners::Rhizomes` and `SeedTravel::Ants`, and its offspring spawn as `Form::Tree` (mango/sandbox tree) instead of `Form::Herb` using its own flora card.
   - **Acclimation ranges** — [plant.rs](file:///e:/dev/Programs/Phloem/src/sim/plant.rs#L530): `self.kind().value(g)` clamps acclimation to a starter species' ranges instead of the chosen catalog/custom species' ranges.
   - **Player 3D rendering** — [plant_render.rs](file:///e:/dev/Programs/Phloem/src/game/plant_render.rs#L720-L812): reads `let kind = p.kind()` for `Habit::Palm` (ringed trunk, fan-frond camber) and `Habit::Fern` (fibrous rhizome mound, fiddlehead croziers). Non-starter palms and ferns miss these if `closest()` resolves to a tree.
   - **Critters** — [critters.rs](file:///e:/dev/Programs/Phloem/src/game/critters.rs#L694), [critters.rs](file:///e:/dev/Programs/Phloem/src/game/critters.rs#L926): butterflies and fruit-eating birds check `p.kind().pollination` and `p.kind().travel`.
   - **Lifestyle / HUD checks** — [lifestyles.rs](file:///e:/dev/Programs/Phloem/src/sim/lifestyles.rs#L99), [neighbours.rs](file:///e:/dev/Programs/Phloem/src/game/neighbours.rs#L116).

---

### B. Tree-Centric Gameplay & Balance Issues (Must Not Treat Non-Trees as Trees)

Audit and rebalance the simulation so `Tree`, `Palm`, `Shrub`, `Herb`, and `Fern` each play genuinely like their growth form rather than broken trees:

1. **Flowering / reproduction maturity thresholds** ([bloom.rs](file:///e:/dev/Programs/Phloem/src/sim/bloom.rs#L19-L22), [bloom.rs](file:///e:/dev/Programs/Phloem/src/sim/bloom.rs#L99-L115)):
   - Currently hardcoded to `MIN_NODES = 300`, `AGE_FAST = 360.0`, `AGE_SLOW = 900.0`.
   - A single-stemmed **Palm** (`Branching ~ 0.05–0.10`), a compact **Herb** (e.g., *Alocasia*, *Calathea*, *Amorphophallus*), or a **Fern** cannot reasonably hit 300 living branch nodes.
   - **Required:** Make maturity age and size threshold habit-aware (e.g., `Herb`/`Fern` mature younger and at modest node count or leaf area; `Palm` matures by crown/leaf area and trunk age rather than 300 branch nodes; `Shrub` intermediate; `Tree` keeps current scale).
2. **Understory shade viability** ([physiology.rs](file:///e:/dev/Programs/Phloem/src/sim/physiology.rs#L30-L47), [plant.rs](file:///e:/dev/Programs/Phloem/src/sim/plant.rs#L976)):
   - Currently one tree-calibrated light curve (`light_resp = i / (i + 14.0)`) and uniform leaf respiration / shade-drop rules.
   - Forest-floor herbs and ferns are supposed to survive and thrive *under* the canopy, not outgrow it.
   - **Required:** Give shade-adapted habits (`Herb`, `Fern`) a lower light half-saturation point, lower maintenance respiration, and more tolerant shaded-leaf retention — balanced by their inability to build a tall woody canopy.
3. **Natural height ceiling & carbon allocation** ([plant.rs](file:///e:/dev/Programs/Phloem/src/sim/plant.rs)):
   - Currently nothing stops an herb or fern from growing vertically indefinitely over a multi-year run like a tree.
   - **Required:** Apply a soft height ceiling appropriate to the species/habit (can reference `CustomPlant::max_height_m` / habit defaults in [custom.rs](file:///e:/dev/Programs/Phloem/src/sim/custom.rs#L384-L390): Tree ~26 m, Palm ~20 m, Shrub ~6 m, Herb/Fern ~2 m). Near max height, redirect surplus sugar into broader foliage, underground storage (corms/rhizomes/roots), flowering, and runners instead of tall vertical stems.
4. **Storms & structural buckling** ([plant.rs](file:///e:/dev/Programs/Phloem/src/sim/plant.rs#L637-L680), [plant.rs](file:///e:/dev/Programs/Phloem/src/sim/plant.rs#L1578-L1620)):
   - Flexible herbaceous, fern, and fibrous palm stems should not snap like rigid woody tree branches under storm/weight strain.
5. **Ground grazers (snails)** ([plant.rs](file:///e:/dev/Programs/Phloem/src/sim/plant.rs#L1487-L1530)):
   - Tree saplings outgrow snail reach (`reach` metres from ground); low-growing herbs and ferns *never* leave snail reach. Ensure ground-level habits are not permanently crippled by snails (tune grazing impact / defence scaling for low habits).
6. **Milestones & Autopilot** ([milestones.rs](file:///e:/dev/Programs/Phloem/src/game/milestones.rs#L27-L89), [autopilot.rs](file:///e:/dev/Programs/Phloem/src/sim/autopilot.rs)):
   - Height milestones (`[0.5, 1.0, 2.0, 5.0, 10.0, 20.0]`) and "first branch" shouldn't assume every plant is a branching 20 m tree (e.g., add smaller milestones like 25 cm for herbs/ferns, and verify autopilot handles non-tree habits sensibly without starving or over-pruning them).

---

## 3. Suggested Architecture

- Introduce a clean, save-compatible species profile on `Plant` (or make `standard_catalog()` / a unified `SPECIES_CATALOG` backed by `OnceLock` or `const` so `Plant::species_profile()` resolves: custom Plant Studio species → catalog species by binomial → legacy `SPECIES[k]` fallback).
- Keep `#[serde(default)]` on any new `Plant` / `SoilSeed` / `Lineage` fields so all pre-`0.0.56` saves load without errors.
- Ensure `Lineage` / `SoilSeed` can represent any of the 43 catalog species (and custom species) by binomial or unified catalog index, spawning offspring with the correct `Form` (`Tree` / `Shrub` / `Herb`), `SeedTravel`, `Runners`, and flora card.

---

## 4. Verification Criteria

Before handing back to Franz:
1. **Seed screen UI check:** Selecting any of the 43 species (test *Alocasia baginda*, a non-starter palm like *Socratea exorrhiza*, a non-starter fern like *Asplenium nidus*, and a custom Plant Studio plant) shows its real binomial, common name, and ways of living on all 3 seed cards, in the in-game HUD, and in Save/Load headers.
2. **Multi-year balance tests (unit tests + headless `--sim-days 1095`):**
   - Run 3-year simulations for all 5 habits (`Tree`, `Palm`, `Shrub`, `Herb` e.g. *Alocasia baginda*, `Fern` e.g. *Asplenium nidus*) in Rainforest (and Woodland where applicable).
   - Verify each habit:
     - Survives under realistic competition/shade without starving.
     - Stays within its natural height/form (herbs/ferns don't turn into tall trees).
     - Reaches maturity and actually flowers/spores and produces seeds/runners of its own species and growth form (`Form::Herb`, rhizomes/stolons/corms, ant/wind/water/animal/pod dispersal).
3. **Standard Phloem checks (`AGENTS.md`):**
   - `cargo build` (0 warnings)
   - `cargo test --lib` (all passing, including new unit tests for catalog species resolution & non-tree balance)
   - `phloem --smoke-test --shots DIR` and `--saves DIR` twice in a row (save + Continue)
   - Update `src/game/guide_text.rs` + version bump in `Cargo.toml` + entry in `WORKLOG.md`.
