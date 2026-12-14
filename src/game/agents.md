# src/game Rules
- Treat paper cutouts (`assets/paper/`, `paper_cards.rs`) as an optional skin looked up by species binomial.
- If a species has no drawn card, fall back cleanly to the generic procedural renderer for its `(BaseStructure, Subtype)` without errors or warnings.