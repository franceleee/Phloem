# src/game Rules
- Treat organ cards and paper cutouts (`assets/paper/`, `organs.rs`, `paper_cards.rs`) as an optional visual skin looked up by species binomial.
- If a species has no drawn card, fall back cleanly to the procedural 3D renderer derived from its `PlantBody` (`GrowthForm`, `VectorKind`, `max_height_m`, `NutrientFlags`) without errors or warnings.