//! Custom plant designs authored in Phloem Plant Studio and loaded at runtime from `plants/`
//! next to `Phloem.exe`.
//!
//! Architecture follows Franz's two-layer form-equals-function model:
//! 1. **Vectors & Morphology (`Morphology`)**: physical geometry levers (stem taper/gnarliness,
//!    root flare, leaf width/arch/cupping/droop/petiole, flowers/fruit, rival silhouette, and
//!    typed tissue `VectorKind`) that directly drive the 3D meshes and can derive coherent DNA.
//! 2. **Surface & Material (`SurfaceStyle`)**: "painted on" properties (leaf/bark/petal/stamen/
//!    fruit/autumn colours and custom PNG texture filenames) layered onto the geometry.
//! 3. **DNA & Ecology**: all 21 simulation genes (typical + variation range), ways of living
//!    (`Habit`, `Pollination`, `SeedTravel`, `Runners`, `Season`), biome assignments, and
//!    Add-or-Replace pack rules.

use super::biome::Biome;
use super::dna::Dna;
use super::genes::Gene;
use super::preview::grow_preview_as;
use super::species::{Habit, Pollination, Runners, Season, SeedTravel, SPECIES};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Typed tissue role of the plant's stem/support vectors.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VectorKind {
    /// Standard lignified wood (strongest in storms, highest carbon construction cost).
    #[default]
    Woody,
    /// Photosynthetic green stem (lighter wood, earns a little sugar even when leaves drop).
    GreenStem,
    /// Water-storing succulent tissue (buffers drought water loss, slower vertical race).
    Succulent,
    /// Fibrous palm/fern bundle (flexible in wind, moderate weight).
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
}

/// Serializable mirror of the 16 3D rival skeletons (`flora_mesh::BodyPlan`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BodyPlanKind {
    Seedling,
    #[default]
    BroadleafTree,
    Conifer,
    Palm,
    Shrub,
    Herb,
    Fern,
    Vine,
    AirPlant,
    ColumnarCactus,
    SucculentRosette,
    DesertScrub,
    CypressTree,
    ReedClump,
    Krummholz,
    CushionPlant,
}

impl BodyPlanKind {
    pub const ALL: [BodyPlanKind; 16] = [
        BodyPlanKind::BroadleafTree,
        BodyPlanKind::Conifer,
        BodyPlanKind::Palm,
        BodyPlanKind::Shrub,
        BodyPlanKind::Herb,
        BodyPlanKind::Fern,
        BodyPlanKind::Vine,
        BodyPlanKind::AirPlant,
        BodyPlanKind::ColumnarCactus,
        BodyPlanKind::SucculentRosette,
        BodyPlanKind::DesertScrub,
        BodyPlanKind::CypressTree,
        BodyPlanKind::ReedClump,
        BodyPlanKind::Krummholz,
        BodyPlanKind::CushionPlant,
        BodyPlanKind::Seedling,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BodyPlanKind::Seedling => "Seedling",
            BodyPlanKind::BroadleafTree => "Broadleaf tree",
            BodyPlanKind::Conifer => "Conifer",
            BodyPlanKind::Palm => "Palm",
            BodyPlanKind::Shrub => "Shrub",
            BodyPlanKind::Herb => "Herb",
            BodyPlanKind::Fern => "Fern",
            BodyPlanKind::Vine => "Vine / Liana",
            BodyPlanKind::AirPlant => "Air plant",
            BodyPlanKind::ColumnarCactus => "Columnar cactus",
            BodyPlanKind::SucculentRosette => "Succulent rosette",
            BodyPlanKind::DesertScrub => "Desert scrub",
            BodyPlanKind::CypressTree => "Swamp cypress",
            BodyPlanKind::ReedClump => "Reed clump",
            BodyPlanKind::Krummholz => "Alpine krummholz",
            BodyPlanKind::CushionPlant => "Alpine cushion",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&k| k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn from_habit(h: Habit) -> Self {
        match h {
            Habit::Tree => BodyPlanKind::BroadleafTree,
            Habit::Shrub => BodyPlanKind::Shrub,
            Habit::Herb => BodyPlanKind::Herb,
            Habit::Palm => BodyPlanKind::Palm,
            Habit::Climber => BodyPlanKind::Vine,
            Habit::Epiphyte => BodyPlanKind::AirPlant,
            Habit::Fern => BodyPlanKind::Fern,
        }
    }
}

/// Physical 3D geometry & vector levers (Layer 1: Form equals Function).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Morphology {
    /// Stem thickness multiplier (0.4..1.8; 1.0 = default).
    pub stem_taper: f32,
    /// Stem organic crookedness / gnarliness (0.0..1.0).
    pub stem_gnarl: f32,
    /// Base root-flare buttress spread (0.0..1.6; 1.0 = default).
    pub root_flare: f32,
    /// Leaf width multiplier relative to midrib length (0.35..2.0; 1.0 = default).
    pub leaf_width: f32,
    /// Longitudinal arch / camber along the blade (0.0..1.0).
    pub leaf_arch: f32,
    /// Transverse V-cupping across the blade (0.0..1.0).
    pub leaf_cup: f32,
    /// Resting tip droop (0.0..1.0).
    pub leaf_droop: f32,
    /// Petiole (leaf stalk) length multiplier (0.3..2.0; 1.0 = default).
    pub petiole_len: f32,
    /// Number of petals per sculpted 3D flower (3..=10).
    pub flower_petals: u8,
    /// 3D flower size multiplier (0.4..2.2).
    pub flower_size: f32,
    /// 3D fruit / pod size multiplier (0.4..2.2).
    pub fruit_size: f32,
    /// Rival 3D crown width-to-height multiplier (0.5..1.8).
    pub rival_crown_ratio: f32,
    /// Rival 3D wind-swept lean (0.0..1.0).
    pub rival_lean: f32,
    /// Typed stem tissue role.
    pub vector_kind: VectorKind,
}

impl Default for Morphology {
    fn default() -> Self {
        Self {
            stem_taper: 1.0,
            stem_gnarl: 0.25,
            root_flare: 1.0,
            leaf_width: 1.0,
            leaf_arch: 0.35,
            leaf_cup: 0.35,
            leaf_droop: 0.25,
            petiole_len: 1.0,
            flower_petals: 5,
            flower_size: 1.0,
            fruit_size: 1.0,
            rival_crown_ratio: 1.0,
            rival_lean: 0.15,
            vector_kind: VectorKind::Woody,
        }
    }
}

impl Morphology {
    /// Clamp every field to sane physical limits.
    pub fn clamp(&mut self) {
        self.stem_taper = self.stem_taper.clamp(0.4, 1.8);
        self.stem_gnarl = self.stem_gnarl.clamp(0.0, 1.0);
        self.root_flare = self.root_flare.clamp(0.0, 1.6);
        self.leaf_width = self.leaf_width.clamp(0.35, 2.0);
        self.leaf_arch = self.leaf_arch.clamp(0.0, 1.0);
        self.leaf_cup = self.leaf_cup.clamp(0.0, 1.0);
        self.leaf_droop = self.leaf_droop.clamp(0.0, 1.0);
        self.petiole_len = self.petiole_len.clamp(0.3, 2.0);
        self.flower_petals = self.flower_petals.clamp(3, 10);
        self.flower_size = self.flower_size.clamp(0.4, 2.2);
        self.fruit_size = self.fruit_size.clamp(0.4, 2.2);
        self.rival_crown_ratio = self.rival_crown_ratio.clamp(0.5, 1.8);
        self.rival_lean = self.rival_lean.clamp(0.0, 1.0);
    }

    /// Physical light-catch multiplier from leaf droop/arch/cupping relative to overhead sun.
    /// Steeply drooping/cupped leaves catch less harsh overhead midday sun (good in desert)
    /// and more angled light; flat wide leaves maximize overhead light interception.
    pub fn overhead_sun_factor(&self) -> f32 {
        let tilt = (self.leaf_droop * 0.55 + self.leaf_arch * 0.25 + self.leaf_cup * 0.2).clamp(0.0, 1.0);
        (1.12 - tilt * 0.42).clamp(0.65, 1.15)
    }

    /// Relative water-loss exposure from leaf width and flatness.
    pub fn transpiration_factor(&self) -> f32 {
        (self.leaf_width * 0.65 + (1.0 - self.leaf_cup * 0.4) * 0.35).clamp(0.45, 1.8)
    }

    /// Relative structural storm-resistance factor from stem taper and tissue kind.
    pub fn stem_strength_factor(&self) -> f32 {
        let kind = match self.vector_kind {
            VectorKind::Woody => 1.10,
            VectorKind::Fibrous => 1.05,
            VectorKind::GreenStem => 0.82,
            VectorKind::Succulent => 0.90,
        };
        (self.stem_taper * kind * (1.0 - self.stem_gnarl * 0.12)).clamp(0.4, 2.2)
    }
}

/// Surface & material ("painted on") properties (Layer 2: Colour, Contrast & Art).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct SurfaceStyle {
    /// Primary healthy leaf colour (sRGB 0..1).
    pub leaf_tint: [f32; 3],
    /// Primary bark / woody stem colour (sRGB 0..1).
    pub bark_tint: [f32; 3],
    /// Sculpted flower petal colour (sRGB 0..1).
    pub petal_color: [f32; 3],
    /// Flower stamen heart colour (sRGB 0..1).
    pub stamen_color: [f32; 3],
    /// Ripening fruit / pod colour (sRGB 0..1).
    pub fruit_color: [f32; 3],
    /// Autumn / dry-season foliage colour (sRGB 0..1).
    pub autumn_tint: [f32; 3],
    /// Optional custom leaf PNG filename inside the plant's folder (e.g. `"leaf.png"`).
    pub leaf_texture: Option<String>,
    /// Optional custom bark PNG filename inside the plant's folder (e.g. `"bark.png"`).
    pub bark_texture: Option<String>,
}

impl Default for SurfaceStyle {
    fn default() -> Self {
        Self {
            leaf_tint: [0.30, 0.56, 0.24],
            bark_tint: [0.42, 0.32, 0.23],
            petal_color: [0.95, 0.78, 0.42],
            stamen_color: [0.96, 0.82, 0.22],
            fruit_color: [0.76, 0.30, 0.22],
            autumn_tint: [0.80, 0.46, 0.18],
            leaf_texture: None,
            bark_texture: None,
        }
    }
}

impl SurfaceStyle {
    pub fn clamp(&mut self) {
        for c in [&mut self.leaf_tint, &mut self.bark_tint, &mut self.petal_color, &mut self.stamen_color, &mut self.fruit_color, &mut self.autumn_tint] {
            for ch in c.iter_mut() {
                *ch = ch.clamp(0.0, 1.0);
            }
        }
    }
}

/// Typical value and natural variation range for one gene.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct GeneRange {
    pub gene: Gene,
    pub typical: f32,
    pub low: f32,
    pub high: f32,
}

impl GeneRange {
    pub fn new(gene: Gene, typical: f32, low: f32, high: f32) -> Self {
        let t = typical.clamp(0.0, 1.0);
        let lo = low.clamp(0.0, t);
        let hi = high.clamp(t, 1.0);
        Self { gene, typical: t, low: lo, high: hi }
    }
}

/// One complete user-designed plant character.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct CustomPlant {
    /// Folder slug identifier (unique within `plants/`).
    pub id: String,
    /// Botanical / character name (e.g. `"Solis frondosa"`).
    pub binomial: String,
    /// Common name (e.g. `"suncrest fern"`).
    pub common: String,
    /// Designer credit.
    pub author: String,
    /// Field-guide lore / design notes.
    pub notes: String,
    /// Can be chosen as your playable seed.
    pub playable: bool,
    /// Can appear as a wild neighbour / rival.
    pub rival: bool,
    /// Biomes this species is tagged for. Empty = open natural-selection pool (all biomes).
    pub biomes: Vec<Biome>,
    pub habit: Habit,
    pub pollination: Pollination,
    pub travel: SeedTravel,
    pub runners: Runners,
    pub season: Season,
    pub body_plan: BodyPlanKind,
    /// Typical mature canopy height, m (used for rival scaling and field-guide info).
    pub max_height: f32,
    /// Layer 1: Vector & 3D morphology controls.
    pub morphology: Morphology,
    /// Layer 2: Colour, contrast, and texture filenames.
    pub surface: SurfaceStyle,
    /// All 21 simulation genes (typical + allowed spread).
    pub genes: Vec<GeneRange>,
}

impl Default for CustomPlant {
    fn default() -> Self {
        Self::new_blank("custom_plant")
    }
}

impl CustomPlant {
    /// Create a clean starter plant with all 21 genes at neutral defaults.
    pub fn new_blank(id: &str) -> Self {
        let genes = Gene::ALL.iter().map(|&g| GeneRange::new(g, 0.5, 0.25, 0.75)).collect();
        Self {
            id: sanitize_slug(id),
            binomial: "Novum flora".to_string(),
            common: "custom plant".to_string(),
            author: "Franz".to_string(),
            notes: "Hand-designed in Phloem Plant Studio.".to_string(),
            playable: true,
            rival: true,
            biomes: Vec::new(),
            habit: Habit::Tree,
            pollination: Pollination::Insects,
            travel: SeedTravel::Animals,
            runners: Runners::None,
            season: Season::Growing,
            body_plan: BodyPlanKind::BroadleafTree,
            max_height: 18.0,
            morphology: Morphology::default(),
            surface: SurfaceStyle::default(),
            genes,
        }
    }

    /// Load any standard-lifestyle `CatalogSpecies` into an editable `CustomPlant` under its real
    /// binomial so saving it overrides that species in-place (both playable and wild neighbours).
    pub fn from_catalog(cat: &super::species::CatalogSpecies) -> Self {
        let mut p = Self::new_blank(cat.binomial);
        p.binomial = cat.binomial.to_string();
        p.common = cat.common.to_string();
        p.habit = cat.habit;
        p.pollination = cat.pollination;
        p.travel = cat.travel;
        p.runners = cat.runners;
        p.season = cat.season;
        p.body_plan = BodyPlanKind::from_habit(cat.habit);
        p.max_height = cat.profile().max_height();
        for &(g, t, lo, hi) in &cat.values {
            p.set_gene(g, t, lo, hi);
        }
        p
    }

    /// Clone any built-in starter species (`SPECIES[index]`) as an editable starting point.
    pub fn clone_from_builtin(index: usize) -> Self {
        let sp = &SPECIES[index.min(SPECIES.len().saturating_sub(1))];
        let mut p = Self::new_blank(&format!("{}_custom", sp.binomial));
        p.binomial = format!("{} (Custom)", sp.binomial);
        p.common = sp.common.to_string();
        p.habit = sp.habit;
        p.pollination = sp.pollination;
        p.travel = sp.travel;
        p.runners = sp.runners;
        p.season = sp.season;
        p.body_plan = BodyPlanKind::from_habit(sp.habit);
        p.max_height = sp.profile().max_height();
        for &(g, t, lo, hi) in sp.values {
            p.set_gene(g, t, lo, hi);
        }
        p
    }

    /// This design as a species profile: its ways of living, growth form, natural height and
    /// gene ranges, so a plant of it lives and reproduces as this species.
    pub fn profile(&self) -> super::species::Profile {
        super::species::Profile {
            binomial: self.binomial.clone(),
            common: self.common.clone(),
            habit: self.habit,
            pollination: self.pollination,
            travel: self.travel,
            runners: self.runners,
            season: self.season,
            values: self.genes.iter().map(|r| (r.gene, r.typical, r.low, r.high)).collect(),
            max_height: self.max_height,
        }
    }

    /// Ensure all 21 genes exist and every number is within valid bounds.
    pub fn normalize(&mut self) {
        if self.id.trim().is_empty() {
            self.id = sanitize_slug(&self.binomial);
        } else {
            self.id = sanitize_slug(&self.id);
        }
        if self.binomial.trim().is_empty() {
            self.binomial = "Novum flora".to_string();
        }
        self.max_height = self.max_height.clamp(0.4, 65.0);
        self.morphology.clamp();
        self.surface.clamp();
        for g in Gene::ALL {
            if !self.genes.iter().any(|r| r.gene == g) {
                self.genes.push(GeneRange::new(g, 0.5, 0.25, 0.75));
            }
        }
        for r in &mut self.genes {
            r.typical = r.typical.clamp(0.0, 1.0);
            r.low = r.low.clamp(0.0, r.typical);
            r.high = r.high.clamp(r.typical, 1.0);
        }
    }

    /// Read one gene's typical setting and range.
    pub fn gene(&self, g: Gene) -> GeneRange {
        self.genes.iter().copied().find(|r| r.gene == g).unwrap_or_else(|| GeneRange::new(g, 0.5, 0.25, 0.75))
    }

    /// Set one gene's typical setting and range.
    pub fn set_gene(&mut self, g: Gene, typical: f32, low: f32, high: f32) {
        let range = GeneRange::new(g, typical, low, high);
        if let Some(existing) = self.genes.iter_mut().find(|r| r.gene == g) {
            *existing = range;
        } else {
            self.genes.push(range);
        }
    }

    /// Shift one gene's typical setting while keeping its variation spread.
    pub fn set_gene_typical(&mut self, g: Gene, typical: f32) {
        let cur = self.gene(g);
        let half = ((cur.high - cur.low) * 0.5).clamp(0.05, 0.35);
        let t = typical.clamp(0.0, 1.0);
        self.set_gene(g, t, (t - half).max(0.0), (t + half).min(1.0));
    }

    /// Form-equals-function sync: derive physical DNA values coherently from the current
    /// `Morphology` vectors (leaf width, stem taper, tissue kind, root flare, crown ratio).
    pub fn sync_dna_from_vectors(&mut self) {
        let m = self.morphology.clone();
        // Wider blades -> larger LeafSize gene.
        let leaf_size = ((m.leaf_width - 0.35) / 1.65).clamp(0.05, 0.95);
        self.set_gene_typical(Gene::LeafSize, leaf_size);

        // Thicker woody stems -> higher WoodDensity; succulent/green stems lighter.
        let base_wood = match m.vector_kind {
            VectorKind::Woody => 0.55,
            VectorKind::Fibrous => 0.45,
            VectorKind::Succulent => 0.28,
            VectorKind::GreenStem => 0.22,
        };
        let wood = (base_wood + (m.stem_taper - 1.0) * 0.35).clamp(0.05, 0.95);
        self.set_gene_typical(Gene::WoodDensity, wood);

        // Bigger root flare -> stronger RootShare; succulent tissue -> higher WaterCaution & ReserveMargin.
        let root_share = (0.35 + m.root_flare * 0.28).clamp(0.15, 0.85);
        self.set_gene_typical(Gene::RootShare, root_share);

        if m.vector_kind == VectorKind::Succulent {
            self.set_gene_typical(Gene::WaterCaution, 0.82);
            self.set_gene_typical(Gene::ReserveMargin, 0.78);
        } else if m.leaf_cup > 0.65 || m.leaf_droop > 0.65 {
            self.set_gene_typical(Gene::WaterCaution, (0.55 + m.leaf_cup * 0.3).clamp(0.2, 0.92));
        }

        // Wider rival crown ratio -> wider BranchAngle.
        let branch_angle = ((m.rival_crown_ratio - 0.5) / 1.3).clamp(0.1, 0.9);
        self.set_gene_typical(Gene::BranchAngle, branch_angle);

        // Derive Hue gene from leaf_tint green/yellow balance.
        let hue = ((self.surface.leaf_tint[0] - self.surface.leaf_tint[2] + 0.5) * 0.75).clamp(0.0, 1.0);
        self.set_gene_typical(Gene::Hue, hue);
    }

    /// Build the species' typical `Dna`.
    pub fn typical_dna(&self) -> Dna {
        let mut d = Dna::from_str("");
        for g in Gene::ALL {
            let r = self.gene(g);
            d = d.with(g, r.typical);
        }
        d
    }

    /// Draw a distinct individual of this custom species within its gene ranges.
    pub fn random_dna(&self, rng: &mut impl rand::Rng) -> Dna {
        let mut d = Dna::random(rng);
        for r in &self.genes {
            let spread = (r.high - r.low) * 0.38;
            let v = (r.typical + rng.random_range(-spread..=spread)).clamp(r.low, r.high);
            d = d.with(r.gene, v);
        }
        d
    }

    /// Import a DNA string into this species' typical gene values.
    pub fn apply_dna_code(&mut self, code: &str) -> bool {
        let trimmed = code.trim();
        if trimmed.len() < 3 {
            return false;
        }
        let d = Dna::from_str(trimmed);
        for g in Gene::ALL {
            self.set_gene_typical(g, d.value(g));
        }
        true
    }

    /// Whether this species is tagged for the given biome (empty `biomes` = open pool, matches all).
    pub fn matches_biome(&self, b: Biome) -> bool {
        self.biomes.is_empty() || self.biomes.contains(&b)
    }
}

/// Global and per-biome Add-or-Replace pack settings (`plants/pack.json`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct PackConfig {
    /// When true, custom plants completely replace built-in species in every biome that has at
    /// least one custom plant available.
    pub replace_builtin: bool,
    /// Optional per-biome replace overrides (even when global `replace_builtin` is false).
    pub biome_replace: Vec<Biome>,
}

/// A custom Environment / Level designed in Plant & Environment Studio (`plants/environments/<id>.json`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct CustomEnvironment {
    pub id: String,
    pub name: String,
    pub author: String,
    pub notes: String,
    /// Base biome whose event table and seasonal rhythm this environment builds on.
    pub base_biome: Biome,
    /// Latitude in degrees north (0 = equator, 60 = subarctic): sets sun angle & day length.
    pub latitude: f32,
    /// Mean annual temperature, deg C (-2..34).
    pub temp_mean: f32,
    /// Seasonal temperature swing, deg C (1..18).
    pub temp_amp: f32,
    /// Daily rain probability (0.02..0.85).
    pub rain_chance: f32,
    /// Soil fertility multiplier (0.25..2.0).
    pub fertility: f32,
    /// Soil moisture capacity multiplier (0.25..2.0).
    pub moisture: f32,
    /// Rockiness 0..1 (higher = more buried boulders).
    pub rockiness: f32,
    /// Diorama ground floor colour (sRGB 0..1).
    pub floor_color: [f32; 3],
    /// Diorama deep soil cross-section colour (sRGB 0..1).
    pub soil_color: [f32; 3],
    /// Ground cover density multiplier (0.0..1.5).
    pub grass_density: f32,
}

impl Default for CustomEnvironment {
    fn default() -> Self {
        Self::from_biome(Biome::Rainforest)
    }
}

impl CustomEnvironment {
    pub fn from_biome(b: Biome) -> Self {
        let p = b.params();
        let (floor, soil) = match b {
            Biome::Rainforest => ([0.28, 0.34, 0.18], [0.46, 0.27, 0.17]),
            Biome::Woodland => ([0.34, 0.42, 0.22], [0.36, 0.26, 0.18]),
            Biome::Desert => ([0.72, 0.58, 0.38], [0.60, 0.44, 0.28]),
            Biome::Wetland => ([0.24, 0.36, 0.20], [0.22, 0.18, 0.14]),
            Biome::Alpine => ([0.44, 0.46, 0.36], [0.38, 0.37, 0.35]),
        };
        Self {
            id: sanitize_slug(&format!("{}_custom", b.name())),
            name: format!("Custom {}", b.name()),
            author: "Franz".to_string(),
            notes: "Hand-tuned environment level.".to_string(),
            base_biome: b,
            latitude: p.climate.latitude,
            temp_mean: p.climate.temp_mean,
            temp_amp: p.climate.temp_amp,
            rain_chance: p.climate.rain_chance,
            fertility: 1.0,
            moisture: 1.0,
            rockiness: (1.0 - p.soil.rock_above).clamp(0.0, 0.9),
            floor_color: floor,
            soil_color: soil,
            grass_density: match b {
                Biome::Desert => 0.30,
                Biome::Alpine => 0.55,
                _ => 1.0,
            },
        }
    }

    pub fn normalize(&mut self) {
        if self.id.trim().is_empty() {
            self.id = sanitize_slug(&self.name);
        } else {
            self.id = sanitize_slug(&self.id);
        }
        if self.name.trim().is_empty() {
            self.name = "Custom Level".to_string();
        }
        self.latitude = self.latitude.clamp(0.0, 65.0);
        self.temp_mean = self.temp_mean.clamp(-2.0, 34.0);
        self.temp_amp = self.temp_amp.clamp(1.0, 18.0);
        self.rain_chance = self.rain_chance.clamp(0.02, 0.85);
        self.fertility = self.fertility.clamp(0.25, 2.0);
        self.moisture = self.moisture.clamp(0.25, 2.0);
        self.rockiness = self.rockiness.clamp(0.0, 0.95);
        self.grass_density = self.grass_density.clamp(0.0, 1.5);
        for c in [&mut self.floor_color, &mut self.soil_color] {
            for ch in c.iter_mut() {
                *ch = ch.clamp(0.0, 1.0);
            }
        }
    }
}

impl PackConfig {
    pub fn replaces(&self, biome: Biome) -> bool {
        self.replace_builtin || self.biome_replace.contains(&biome)
    }

    pub fn toggle_biome_replace(&mut self, biome: Biome) {
        if let Some(pos) = self.biome_replace.iter().position(|&b| b == biome) {
            self.biome_replace.remove(pos);
        } else {
            self.biome_replace.push(biome);
        }
    }
}

/// All custom plants and environments loaded from `plants/` at runtime.
#[derive(Clone, Debug, Default)]
pub struct CustomRegistry {
    pub dir: Option<PathBuf>,
    pub pack: PackConfig,
    pub plants: Vec<CustomPlant>,
    pub environments: Vec<CustomEnvironment>,
}

impl CustomRegistry {
    /// Load `pack.json`, every `plants/<slug>/plant.json`, and every `plants/environments/<id>.json`.
    /// Unreadable files are skipped (never crash the game).
    pub fn load_from_dir(dir: &Path) -> Self {
        let mut reg = Self { dir: Some(dir.to_path_buf()), pack: PackConfig::default(), plants: Vec::new(), environments: Vec::new() };
        let pack_path = dir.join("pack.json");
        if let Ok(text) = fs::read_to_string(&pack_path) {
            if let Ok(pack) = serde_json::from_str::<PackConfig>(&text) {
                reg.pack = pack;
            }
        }
        let Ok(entries) = fs::read_dir(dir) else { return reg };
        let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for sub in dirs {
            let file = sub.join("plant.json");
            let Ok(text) = fs::read_to_string(&file) else { continue };
            let Ok(mut plant) = serde_json::from_str::<CustomPlant>(&text) else { continue };
            if let Some(folder_name) = sub.file_name().and_then(|s| s.to_str()) {
                if plant.id.trim().is_empty() {
                    plant.id = sanitize_slug(folder_name);
                }
            }
            plant.normalize();
            reg.plants.push(plant);
        }
        let env_dir = dir.join("environments");
        if let Ok(env_entries) = fs::read_dir(&env_dir) {
            let mut files: Vec<PathBuf> = env_entries.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json")).collect();
            files.sort();
            for f in files {
                if let Ok(text) = fs::read_to_string(&f) {
                    if let Ok(mut env) = serde_json::from_str::<CustomEnvironment>(&text) {
                        env.normalize();
                        reg.environments.push(env);
                    }
                }
            }
        }
        reg
    }

    /// Save (or update) a custom environment level to `plants/environments/<id>.json`.
    pub fn save_environment(&mut self, mut env: CustomEnvironment) -> Result<PathBuf, String> {
        env.normalize();
        let root = self.dir.clone().ok_or_else(|| "plants folder not configured".to_string())?;
        let folder = root.join("environments");
        fs::create_dir_all(&folder).map_err(|e| format!("could not create environments folder: {e}"))?;
        let file = folder.join(format!("{}.json", env.id));
        let json = serde_json::to_string_pretty(&env).map_err(|e| format!("serialize environment: {e}"))?;
        fs::write(&file, json).map_err(|e| format!("could not write environment json: {e}"))?;
        if let Some(slot) = self.environments.iter_mut().find(|e| e.id == env.id) {
            *slot = env;
        } else {
            self.environments.push(env);
            self.environments.sort_by(|a, b| a.name.cmp(&b.name));
        }
        Ok(file)
    }

    /// Delete a custom environment level.
    pub fn delete_environment(&mut self, id: &str) -> Result<(), String> {
        let slug = sanitize_slug(id);
        if let Some(root) = &self.dir {
            let file = root.join("environments").join(format!("{slug}.json"));
            if file.exists() {
                fs::remove_file(&file).map_err(|e| format!("could not delete environment: {e}"))?;
            }
        }
        self.environments.retain(|e| e.id != slug);
        Ok(())
    }

    /// Folder path for one plant's files (`plants/<id>/`).
    pub fn plant_dir(&self, id: &str) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(sanitize_slug(id)))
    }

    /// Save (or update) a custom plant to `plants/<id>/plant.json` and in memory.
    pub fn save_plant(&mut self, mut plant: CustomPlant) -> Result<PathBuf, String> {
        plant.normalize();
        let root = self.dir.clone().ok_or_else(|| "plants folder not configured".to_string())?;
        let folder = root.join(&plant.id);
        fs::create_dir_all(&folder).map_err(|e| format!("could not create plant folder: {e}"))?;
        let file = folder.join("plant.json");
        let json = serde_json::to_string_pretty(&plant).map_err(|e| format!("serialize plant: {e}"))?;
        fs::write(&file, json).map_err(|e| format!("could not write plant.json: {e}"))?;
        if let Some(slot) = self.plants.iter_mut().find(|p| p.id == plant.id) {
            *slot = plant;
        } else {
            self.plants.push(plant);
            self.plants.sort_by(|a, b| a.binomial.cmp(&b.binomial));
        }
        Ok(file)
    }

    /// Delete a custom plant folder and remove it from memory.
    pub fn delete_plant(&mut self, id: &str) -> Result<(), String> {
        let slug = sanitize_slug(id);
        if let Some(folder) = self.plant_dir(&slug) {
            if folder.exists() {
                fs::remove_dir_all(&folder).map_err(|e| format!("could not delete plant folder: {e}"))?;
            }
        }
        self.plants.retain(|p| p.id != slug);
        Ok(())
    }

    /// Persist `plants/pack.json`.
    pub fn save_pack(&self) -> Result<PathBuf, String> {
        let root = self.dir.clone().ok_or_else(|| "plants folder not configured".to_string())?;
        fs::create_dir_all(&root).map_err(|e| format!("could not create plants folder: {e}"))?;
        let file = root.join("pack.json");
        let json = serde_json::to_string_pretty(&self.pack).map_err(|e| format!("serialize pack: {e}"))?;
        fs::write(&file, json).map_err(|e| format!("could not write pack.json: {e}"))?;
        Ok(file)
    }

    pub fn by_id(&self, id: &str) -> Option<&CustomPlant> {
        self.plants.iter().find(|p| p.id == id)
    }

    /// Playable custom plants for `biome` (or all playable custom plants when `include_all` is true).
    pub fn playable_for(&self, biome: Biome, include_all: bool) -> Vec<&CustomPlant> {
        self.plants.iter().filter(|p| p.playable && (include_all || p.matches_biome(biome))).collect()
    }

    /// Rival custom plants for `biome`.
    pub fn rivals_for(&self, biome: Biome) -> Vec<&CustomPlant> {
        self.plants.iter().filter(|p| p.rival && p.matches_biome(biome)).collect()
    }

    /// True when built-in species should be hidden in `biome` (only when at least one custom
    /// playable plant exists so the game never ends up with zero species).
    pub fn replaces_builtin_playable(&self, biome: Biome) -> bool {
        self.pack.replaces(biome) && !self.playable_for(biome, true).is_empty()
    }

    /// True when built-in rivals should be replaced in `biome`.
    pub fn replaces_builtin_rivals(&self, biome: Biome) -> bool {
        self.pack.replaces(biome) && !self.rivals_for(biome).is_empty()
    }
}

/// Summary of how a custom plant fared in a headless biome survival test.
#[derive(Clone, Debug)]
pub struct BiomeSurvival {
    pub biome: Biome,
    pub alive: bool,
    pub height: f32,
    pub leaves: usize,
    pub verdict: &'static str,
}

/// Run Phloem's real physiology simulation on `plant` across all 5 biomes so the designer can
/// see where their creation naturally thrives, survives, struggles, or dies.
pub fn test_biome_survival(plant: &CustomPlant, days: u32) -> Vec<BiomeSurvival> {
    let dna = plant.typical_dna();
    let profile = plant.profile();
    Biome::ALL
        .iter()
        .map(|&biome| {
            let p = grow_preview_as(&dna, days, biome, Some(&profile));
            let leaves = p.living().filter(|(_, ph)| ph.leaf.is_some()).count();
            let height = p.height();
            let verdict = if !p.alive || leaves == 0 {
                "Dies"
            } else if height >= 0.45 && leaves >= 8 && p.water_status >= 0.55 {
                "Thrives"
            } else if height >= 0.20 && leaves >= 3 {
                "Survives"
            } else {
                "Struggles"
            };
            BiomeSurvival { biome, alive: p.alive, height, leaves, verdict }
        })
        .collect()
}

/// Turn any name into a safe lowercase folder slug (`a-z`, `0-9`, `_`).
pub fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "custom_plant".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_plant_round_trips_and_syncs_dna_from_vectors() {
        let mut p = CustomPlant::clone_from_builtin(0);
        p.morphology.leaf_width = 1.75;
        p.morphology.stem_taper = 1.5;
        p.morphology.vector_kind = VectorKind::Succulent;
        p.sync_dna_from_vectors();

        let dna = p.typical_dna();
        assert!(dna.value(Gene::LeafSize) > 0.7, "wide leaf should raise LeafSize");
        assert!(dna.value(Gene::WaterCaution) > 0.7, "succulent tissue should raise WaterCaution");

        let json = serde_json::to_string_pretty(&p).unwrap();
        let back: CustomPlant = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn registry_saves_loads_and_replaces_cleanly() {
        let dir = std::env::temp_dir().join(format!("phloem_custom_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut reg = CustomRegistry { dir: Some(dir.clone()), ..Default::default() };

        let mut p = CustomPlant::new_blank("Solaris aurea");
        p.binomial = "Solaris aurea".into();
        p.biomes = vec![Biome::Desert];
        reg.save_plant(p).unwrap();
        reg.pack.replace_builtin = true;
        reg.save_pack().unwrap();

        let loaded = CustomRegistry::load_from_dir(&dir);
        assert_eq!(loaded.plants.len(), 1);
        assert_eq!(loaded.plants[0].binomial, "Solaris aurea");
        assert!(loaded.replaces_builtin_playable(Biome::Desert));
        assert!(loaded.rivals_for(Biome::Desert).len() == 1);
        assert!(loaded.rivals_for(Biome::Alpine).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn biome_survival_test_runs_across_all_five_biomes() {
        let p = CustomPlant::clone_from_builtin(0);
        let results = test_biome_survival(&p, 90);
        assert_eq!(results.len(), Biome::ALL.len());
        assert!(results.iter().any(|r| r.alive));
    }
}
