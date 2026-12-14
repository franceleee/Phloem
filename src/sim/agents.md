# src/sim Rules
- Do not import or depend on `src/game/`, `assets/`, `FLORA`, or paper-cutout card files. `species.rs` owns its definitions directly.
- Derive `BaseStructure` deterministically from `Subtype` via a `Subtype::base(&self) -> BaseStructure` method. Never store `base` and `subtype` as two separate fields that could disagree.
- In `lifestyles.rs`, check `Anchor::Epiphyte` for aerial nitrogen and rain catch instead of a body habit. Keep existing `traps` and `parasite` mechanics working.
- Keep existing saves and `plant.json` files loading cleanly using `#[serde(default)]` or serde aliases.