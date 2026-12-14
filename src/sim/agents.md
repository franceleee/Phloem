# src/sim Rules
- Do not import or depend on `src/game/`, `assets/`, `FLORA`, or paper-cutout card files. `species.rs` owns the simulation species catalog directly.
- Use the single Meristem-First model (`PlantBody` + `PlantWays` in `src/sim/structure.rs`) everywhere across `Plant`, `Rival`, `SoilSeed`, `Species`, `SpeciesRow`, `CatalogSpecies`, and `CustomPlant`. Never introduce duplicate form or habit enums.
- In `lifestyles.rs`, `plant.rs`, and `rival.rs`, read `body.nutrients` (`epiphyte`, `carnivorous`, `parasitic`) for aerial nitrogen, traps, and root parasitism, and apply the corresponding soil-uptake reductions uniformly.
- Keep existing saves and `plant.json` files loading cleanly using `#[serde(default)]` or serde aliases.