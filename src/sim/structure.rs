//! Unified Meristem-First plant structure (v1.0.0).
//!
//! One compact structural model (`PlantBody` + `PlantWays`) shared by `Plant`, `Rival`,
//! `SpeciesRow`, `CatalogSpecies`, and `CustomPlant`. Visual skins (`BodyPlanKind`, `Morphology`,
//! `SurfaceStyle`, `FLORA` art cards) sit strictly above this layer.

use super::dna::Traits;
use super::species::{Pollination, Runners, Season, SeedTravel};
use serde::{Deserialize, Serialize};

/// The 4 mechanical meristem / bud-waking rules in `plant.rs`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GrowthForm {
    /// Normal branching: axillary buds wake from light, Branching, and Leader DNA.
    /// Covers trees, woody shrubs, and branching herbs via `max_height_m` + `VectorKind`.
    #[default]
    Branching,
    /// Single apical crown: side buds never wake along the main stem; leaves/fronds radiate
    /// from the top crown. Covers palms, bananas, and tree ferns via `max_height_m` + `VectorKind`.
    SingleCrown,
    /// One dominant extending tip: lateral buds stay dormant automatically unless the main tip
    /// is cut/damaged OR the player explicitly wakes a bud (`woken == true`) to grow extra tips.
    /// Climbs when a tip reaches a nearby trunk anchor point.
    SingleTip,
    /// Basal crown / rhizome: leaves and fronds emerge from the base rather than a tall
    /// branching stem, regrowing from the base after frost or drought.
    Rosette,
}

impl GrowthForm {
    pub const ALL: [GrowthForm; 4] = [
        GrowthForm::Branching,
        GrowthForm::SingleCrown,
        GrowthForm::SingleTip,
        GrowthForm::Rosette,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GrowthForm::Branching => "Branching",
            GrowthForm::SingleCrown => "Single crown",
            GrowthForm::SingleTip => "Climbing vine",
            GrowthForm::Rosette => "Basal rosette",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&k| k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

/// Typed stem/support tissue role.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VectorKind {
    /// Standard lignified wood (strongest in storms, continuous secondary girth thickening).
    #[default]
    Woody,
    /// Photosynthetic green stem (lighter construction, earns minor sugar when leaves drop).
    GreenStem,
    /// Water-storing succulent tissue (buffers drought water loss, slower vertical race).
    Succulent,
    /// Fibrous palm / banana / tree-fern bundle (flexible in wind, early fixed girth, trunk storage).
    Fibrous,
}

impl VectorKind {
    pub const ALL: [VectorKind; 4] = [
        VectorKind::Woody,
        VectorKind::GreenStem,
        VectorKind::Succulent,
        VectorKind::Fibrous,
    ];

    pub fn name(self) -> &'static str {
        match self {
            VectorKind::Woody => "Woody",
            VectorKind::GreenStem => "Green stem",
            VectorKind::Succulent => "Succulent",
            VectorKind::Fibrous => "Fibrous",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&k| k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Whether this tissue undergoes continuous secondary pipe-model wood thickening.
    pub fn thickens_secondarily(self) -> bool {
        matches!(self, VectorKind::Woody)
    }

    /// Relative stem carbon construction factor for rival allometry.
    pub fn wood_k_mult(self) -> f32 {
        match self {
            VectorKind::Woody => 1.0,
            VectorKind::Fibrous => 0.62,
            VectorKind::Succulent => 0.45,
            VectorKind::GreenStem => 0.22,
        }
    }
}

/// Additive alternative-nutrition channels. Each active flag provides its own non-soil nutrient
/// source while scaling down normal ground-soil root uptake as a real ecological trade-off.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct NutrientFlags {
    /// Air plant / epiphyte: passive raindrop & airborne nitrogen buildup; near-zero soil root draw.
    pub epiphyte: bool,
    /// Carnivorous traps: nitrogen from insect visits on warm days; reduced soil-root nitrogen draw.
    pub carnivorous: bool,
    /// Parasitic haustoria: absorbs sugar/nitrogen/water from nearby host roots or trunks; reduced solo soil draw.
    pub parasitic: bool,
}

impl NutrientFlags {
    /// Multiplier on normal soil-root nitrogen uptake (1.0 for standard soil plants).
    pub fn soil_n_uptake_factor(self) -> f32 {
        let mut f = 1.0f32;
        if self.epiphyte {
            f *= 0.05;
        }
        if self.carnivorous {
            f *= 0.35;
        }
        if self.parasitic {
            f *= 0.20;
        }
        f
    }

    /// Multiplier on normal ground-soil water uptake (1.0 for standard soil plants).
    pub fn soil_water_uptake_factor(self) -> f32 {
        let mut f = 1.0f32;
        if self.epiphyte {
            f *= 0.25;
        }
        if self.parasitic {
            f *= 0.65;
        }
        f
    }

    pub fn any(self) -> bool {
        self.epiphyte || self.carnivorous || self.parasitic
    }
}

/// Compact structural profile shared by `Plant`, `Rival`, `SpeciesRow`, `CatalogSpecies`,
/// and `CustomPlant`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct PlantBody {
    pub growth_form: GrowthForm,
    pub tissue: VectorKind,
    /// Intentional height ceiling in metres (supports 0.3 m rosettes, 2 m dwarf palms,
    /// 6 m bananas, 10 m tree ferns, 3 m woody shrubs, and 35 m emergent trees).
    pub max_height_m: f32,
    pub nutrients: NutrientFlags,
}

impl Default for PlantBody {
    fn default() -> Self {
        Self {
            growth_form: GrowthForm::Branching,
            tissue: VectorKind::Woody,
            max_height_m: 14.0,
            nutrients: NutrientFlags::default(),
        }
    }
}

/// Compact parametric allometry derived from `PlantBody` for summary `Rival` simulation.
#[derive(Clone, Copy, Debug)]
pub struct RivalAllometry {
    pub establish_height: f32,
    pub establish_years: f32,
    pub max_height: f32,
    pub wood_k: f32,
    pub crown: (f32, f32, f32),
    pub crown_depth: f32,
}

impl PlantBody {
    pub const fn new(
        growth_form: GrowthForm,
        tissue: VectorKind,
        max_height_m: f32,
        nutrients: NutrientFlags,
    ) -> Self {
        Self {
            growth_form,
            tissue,
            max_height_m,
            nutrients,
        }
    }

    /// Derive a sensible open-ended `PlantBody` from DNA traits when no species preset is given.
    pub fn from_traits(t: &Traits) -> Self {
        if t.wood_density > 0.6 && t.leaf_life > 200.0 {
            Self::new(GrowthForm::Branching, VectorKind::Woody, 14.0, NutrientFlags::default())
        } else if t.wood_density > 0.4 {
            Self::new(GrowthForm::Branching, VectorKind::Woody, 3.2, NutrientFlags::default())
        } else {
            Self::new(GrowthForm::Branching, VectorKind::GreenStem, 1.0, NutrientFlags::default())
        }
    }

    /// Whether this body behaves like a tall canopy stature (> 6 m) for spacing/visual defaults.
    pub fn is_tall(self) -> bool {
        self.max_height_m >= 6.0
    }

    /// Whether this body is low ground stature (<= 1.5 m).
    pub fn is_low(self) -> bool {
        self.max_height_m <= 1.5
    }

    /// Plain-English player-facing label computed from structure + tissue + height.
    pub fn ui_label(self) -> &'static str {
        match self.growth_form {
            GrowthForm::Branching => match (self.tissue, self.max_height_m) {
                (VectorKind::Woody, h) if h >= 6.0 => "Branching tree",
                (VectorKind::Woody, _) => "Woody shrub",
                (VectorKind::Succulent, _) => "Succulent",
                _ if self.max_height_m >= 6.0 => "Soft-stemmed tree",
                _ => "Branching herb",
            },
            GrowthForm::SingleCrown => {
                if self.max_height_m >= 4.0 {
                    "Single crown (palm / tall)"
                } else {
                    "Single crown (low)"
                }
            }
            GrowthForm::SingleTip => "Climbing vine",
            GrowthForm::Rosette => {
                if self.max_height_m >= 2.0 {
                    "Tall rosette"
                } else {
                    "Basal rosette"
                }
            }
        }
    }

    /// Parametric allometry for lightweight `Rival` simulation.
    pub fn allometry(self) -> RivalAllometry {
        let h = self.max_height_m.clamp(0.25, 45.0);
        let establish_height = (h * 0.80).max(0.2);
        let establish_years = (2.0 + h * 1.1).clamp(2.5, 22.0);
        let base_wood = if h >= 6.0 {
            900.0
        } else if h >= 2.0 {
            250.0
        } else {
            25.0
        };
        let form_wood = match self.growth_form {
            GrowthForm::Branching => 1.0,
            GrowthForm::SingleCrown => 0.72,
            GrowthForm::SingleTip => 0.20,
            GrowthForm::Rosette => 0.35,
        };
        let wood_k = (base_wood * self.tissue.wood_k_mult() * form_wood).max(8.0);
        let (crown, crown_depth) = match self.growth_form {
            GrowthForm::SingleCrown => ((0.12, 0.22, 0.80), 0.28),
            GrowthForm::SingleTip => ((0.10, 0.25, 0.85), 0.45),
            GrowthForm::Rosette => ((0.12, 0.55, 0.90), 0.85),
            GrowthForm::Branching => {
                if h >= 6.0 {
                    ((0.10, 0.30, 0.90), 0.55)
                } else if h >= 2.0 {
                    ((0.08, 0.45, 0.90), 0.75)
                } else {
                    ((0.05, 0.35, 1.00), 0.80)
                }
            }
        };
        RivalAllometry {
            establish_height,
            establish_years,
            max_height: h,
            wood_k,
            crown,
            crown_depth,
        }
    }
}

/// Reproductive & dispersal ways of living stored directly on `Plant`, `SoilSeed`, and `Rival`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct PlantWays {
    pub pollination: Pollination,
    pub travel: SeedTravel,
    pub runners: Runners,
    pub season: Season,
}

/// Lightweight trunk anchor passed into `Plant::step()` so `SingleTip` climbers can latch onto
/// neighbouring living trunks (or standing dead snags).
#[derive(Clone, Copy, Debug)]
pub struct TrunkAnchor {
    pub id: u32,
    pub x: f32,
    pub z: f32,
    pub height: f32,
    pub radius: f32,
    pub alive: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::biome::{Biome, Rest};
    use crate::sim::dna::Dna;
    use crate::sim::light::LightField;
    use crate::sim::plant::{Bud, Plant};
    use crate::sim::soil::Soil;
    use bevy::math::Vec3;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn single_crown_never_wakes_side_buds_and_protects_apex() {
        let mut rng = ChaCha8Rng::seed_from_u64(42);
        let mut p = Plant::new(Dna::from_str(""), Vec3::ZERO);
        p.body = PlantBody::new(GrowthForm::SingleCrown, VectorKind::Fibrous, 12.0, NutrientFlags::default());
        let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
        let soil = Soil::generate_with(16, 16, 0.5, 1, &Biome::Rainforest.params().soil);
        for _ in 0..120 {
            field.clear();
            p.refresh_geometry();
            p.deposit_leaves(&mut field);
            p.update_light(&field);
            p.compute_demand(&soil, 0.8, 26.0);
            let (w, n) = (p.water_demand, p.n_demand);
            p.step(w, n, 32.0, 26.0, 21.0, Rest::None, &mut rng, &field);
        }
        assert!(p.living().all(|(_, ph)| ph.order == 0), "SingleCrown never wakes side branches");
        let tip_idx = p.living().find(|(_, ph)| ph.tip).map(|(i, _)| i).unwrap();
        assert!(!p.can_prune_stem(tip_idx), "universal last-tip rule blocks cutting SingleCrown apex");
        assert!(!p.prune(tip_idx));
        // Storms shed fronds without destroying the apical tip.
        p.storm(1.0, &mut rng);
        assert!(p.living().any(|(_, ph)| ph.tip), "SingleCrown apex survives storms");
    }

    #[test]
    fn petiole_leaf_pruning_works_on_basal_trunk_leaves_without_killing_stem() {
        let mut p = Plant::new(Dna::from_str(""), Vec3::ZERO);
        assert!(p.phytomers[0].leaf.is_some());
        assert!(!p.can_prune_stem(0), "base stem cannot be pruned");
        assert!(p.prune_leaf(0), "basal leaf can be pruned cleanly");
        assert!(p.phytomers[0].leaf.is_none());
        assert!(!p.phytomers[0].dead && p.phytomers[0].tip, "stem and tip stay alive");
    }

    #[test]
    fn single_tip_climbs_trunk_anchor_and_allows_player_woken_buds() {
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let mut p = Plant::new(Dna::from_str(""), Vec3::ZERO);
        p.body = PlantBody::new(GrowthForm::SingleTip, VectorKind::GreenStem, 8.0, NutrientFlags::default());
        let anchors = [TrunkAnchor { id: 99, x: 0.15, z: 0.0, height: 6.0, radius: 0.12, alive: true }];
        let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
        let soil = Soil::generate_with(16, 16, 0.5, 1, &Biome::Rainforest.params().soil);
        for day in 0..90 {
            if day == 45 && p.phytomers.len() > 2 {
                // Player explicitly wakes a dormant bud to grow an extra vine tip.
                p.phytomers[1].woken = true;
            }
            field.clear();
            p.refresh_geometry();
            p.deposit_leaves(&mut field);
            p.update_light(&field);
            p.compute_demand(&soil, 0.8, 26.0);
            let (w, n) = (p.water_demand, p.n_demand);
            p.step_with_anchors(w, n, 32.0, 26.0, 21.0, Rest::None, &mut rng, &field, &anchors);
        }
        assert_eq!(p.anchored_host, Some(99), "SingleTip latched onto nearby trunk anchor");
        assert!(p.height() > 0.4, "anchored vine climbed upward: {}", p.height());
        let tips = p.living().filter(|(_, ph)| ph.tip).count();
        assert!(tips >= 2 || p.phytomers[1].axil == Bud::Spent, "player-woken vine bud can grow an extra tip");
    }

    #[test]
    fn alternative_nutrient_flags_reduce_soil_nitrogen_uptake() {
        let soil = Soil::generate_with(16, 16, 0.5, 1, &Biome::Rainforest.params().soil);
        let mut normal = Plant::new(Dna::from_str(""), Vec3::ZERO);
        normal.n_pool = 0.0;
        normal.compute_demand(&soil, 0.8, 25.0);

        let mut epi = normal.clone();
        epi.body.nutrients.epiphyte = true;
        epi.compute_demand(&soil, 0.8, 25.0);
        assert!(epi.n_demand < normal.n_demand * 0.2, "epiphyte has near-zero soil N demand: {} vs {}", epi.n_demand, normal.n_demand);

        let mut carn = normal.clone();
        carn.body.nutrients.carnivorous = true;
        carn.compute_demand(&soil, 0.8, 25.0);
        assert!(carn.n_demand < normal.n_demand * 0.5, "carnivore has reduced soil N demand: {} vs {}", carn.n_demand, normal.n_demand);
    }
}
