//! The player's plant, simulated phytomer by phytomer.
//!
//! A phytomer = node + leaf + axillary bud + internode. Each one is a province: its leaf earns
//! sugar, its internode carries water and sugar, its bud can become a branch. Sugar moves along
//! the stem from rich phytomers to hungry ones (phloem), water is pulled up from the roots
//! through a path whose resistance grows with length and falls with stem thickness (xylem
//! tension). Growth follows the DNA's L-system rules, but only where the simulation can pay for it.

use super::biome::{Rest, SeasonRest};
use super::bloom::{Bloom, Flower};
use super::acclim::Acclim;
use super::dna::{Dna, Traits};
use super::genes::{Gene, MIDDLE};
use super::species::{catalog_by_binomial, closest, common_by_binomial, ways_summary, CatalogSpecies, SpeciesRow, SPECIES};
use super::structure::{GrowthForm, NutrientFlags, PlantBody, PlantWays, TrunkAnchor, VectorKind};
use super::light::LightField;
use super::physiology::*;
use super::soil::{RootZone, Soil};
use bevy::math::{Quat, Vec3};
use rand::Rng;

pub const MAX_PHYTOMERS: usize = 3000;
const MAX_ORDER: u8 = 4;
/// Radius of a brand new internode, metres.
const R0: f32 = 0.0015;
/// A leaf whose daily light stays below this share of the plant's best-lit leaf is let go by the
/// plant itself: self-shading senescence moves its nitrogen to new, better-lit leaves, so lower and
/// inner leaves fall as the crown builds up (Ackerly 1999, Oecologia 119:300-310; Hikosaka 2005,
/// Annals of Botany 95:521-533).
pub const SHADE_SHED_SHARE: f32 = 0.1;
/// Health such a shaded leaf loses a day (it yellows and falls in about five weeks).
const SHADE_SHED_HARM: f32 = 0.03;
/// Days between new fronds of a palm in the wild: about one a month (Tomlinson 1990, The
/// Structural Biology of Palms; coconut 12 to 14 a year). A crown holds about leaf life / this
/// many fronds, and the oldest falls as new ones open (Mauritia flexuosa carries 8 to 20).
pub const PALM_FROND_DAYS: f32 = 30.0;
/// Palms and rosettes carry few, big fronds (Corner's rules: stout axes bear big leaves). A grown
/// plant's frond leaves are this many times the leaf-size gene, so its crown of about a dozen
/// fronds has about the leaf area the many small fronds had before the crown kept its count (0.0.63).
const PALM_FROND_SCALE: f32 = 6.0;
/// The same for a rosette's leaves. Smaller than a palm's: rosette shoots keep opening leaves at
/// the usual pace, and with 6x leaves rosettes in deep shade ran out of sugar in 3-year runs.
const ROSETTE_FROND_SCALE: f32 = 3.0;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bud {
    Dormant,
    /// Grown into a branch.
    Spent,
    /// The player chose to suppress it (pinched).
    Pinched,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Leaf {
    pub area: f32,
    pub max_area: f32,
    pub age: f32,
    /// 0..1: 1 green and whole, toward 0 yellowing and about to fall.
    pub health: f32,
    /// Leaf nitrogen relative to target (0..1+).
    pub n_rel: f32,
    /// Daily light as a fraction of open sky.
    pub light: f32,
    /// Smoothed daily carbon balance, g C (negative = this leaf costs more than it earns).
    pub balance: f32,
    pub last_gain: f32,
    /// Water status reaching this leaf (0..1): low = wilting.
    pub water: f32,
    /// World position of the leaf blade centre.
    #[serde(with = "crate::sim::v3")]
    pub pos: Vec3,
    /// Direction the petiole points (horizontal-ish).
    #[serde(with = "crate::sim::v3")]
    pub out: Vec3,
    /// Share of the full leaf that snails and slugs have eaten (0..0.92). Eaten parts never grow
    /// back; the leaf is drawn with bites out of its edge.
    #[serde(default)]
    pub bitten: f32,
    /// Aphid damage 0..1 from colonies feeding on its shoot: the leaf yellows, curls and, when
    /// bad, shows honeydew and sooty mould. Drawn only; the sugar loss is in the pests' drain.
    #[serde(default)]
    pub sapped: f32,
    /// Share of the full leaf that caterpillars have chewed away (they move on once three
    /// quarters of a leaf is gone, counting snail bites). Eaten parts never grow back; the leaf
    /// is drawn with ragged bays chewed in from the edge, down to the midrib where it was eaten
    /// hardest.
    #[serde(default)]
    pub chewed: f32,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Phytomer {
    pub parent: Option<usize>,
    #[serde(with = "crate::sim::v3")]
    pub base: Vec3,
    #[serde(with = "crate::sim::v3")]
    pub dir: Vec3,
    pub length: f32,
    pub target_len: f32,
    pub radius: f32,
    pub order: u8,
    pub age: f32,
    /// Local sugar pool, g C.
    pub sugar: f32,
    /// Has an active apical meristem (the growing tip of its axis).
    pub tip: bool,
    pub tip_timer: f32,
    pub axil: Bud,
    /// The player asked this bud to grow.
    pub woken: bool,
    pub leaf: Option<Leaf>,
    pub azimuth: f32,
    pub dead: bool,
    /// Hydraulic path resistance from the root collar (relative units).
    pub resist: f32,
    /// Leaf area carried above this internode, m2 (pipe model).
    pub area_above: f32,
    /// Light at the node (0..1).
    pub light: f32,
    /// Days the tip could not grow for lack of sugar.
    pub starved: f32,
    /// Aphid infestation 0..1.
    pub pests: f32,
    /// Days this phytomer has carried no leaf on itself or above it.
    pub bare_days: f32,
    /// Structural strain 0..1: how likely this joint is to snap in a moderate storm (branch
    /// joints and the upper main stem; 0 elsewhere). Set by `refresh_geometry`.
    #[serde(default)]
    pub strain: f32,
    /// A dead frond still hanging from this node (palms whose dead fronds hang as a skirt): drawn
    /// brown and drooping, no longer part of the plant's leaves. See `Plant::skirt_fronds`.
    #[serde(default)]
    pub dead_frond: Option<Leaf>,
}

/// What the player chose for the coming rest (winter or dry season): drop the leaves or keep them.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RestPlan {
    /// Follow the plant's own habit: short-lived leaves fall, long-lived ones stay.
    #[default]
    Auto,
    /// Drop the leaves: take back part of their sugar and nitrogen, pay no leaf upkeep through the rest.
    Drop,
    /// Keep the leaves: they cost upkeep and risk frost or drought, but need not be rebuilt.
    Keep,
}

/// Summary numbers for one branch (a phytomer and everything above it).
#[derive(Clone, Copy, Debug, Default)]
pub struct SubtreeStats {
    pub nodes: usize,
    pub leaves: usize,
    /// Smoothed daily leaf balance minus the stem upkeep of the branch, g C per day.
    pub net_daily: f32,
    /// Chance (0..0.9) that the branch snaps at its base in a storm of strength 1.
    pub storm_risk: f32,
}

impl Phytomer {
    pub fn top(&self) -> Vec3 {
        self.base + self.dir * self.length
    }
    fn stem_mass_c(&self, density: f32) -> f32 {
        std::f32::consts::PI * self.radius * self.radius * self.length * WOOD_C_PER_M3 * density
    }
    fn tissue_mass_c(&self, density: f32, tissue: VectorKind) -> f32 {
        self.stem_mass_c(density) * tissue.wood_k_mult()
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct DayReport {
    pub gross: f32,
    pub respiration: f32,
    pub spent_growth: f32,
    pub water_demand: f32,
    pub water_got: f32,
    pub n_got: f32,
    pub new_phytomers: u32,
    pub leaves_lost: u32,
    /// Leaves harmed by frost tonight.
    #[serde(default)]
    pub frost_damaged: u32,
    /// Of those, young (tender) leaves.
    #[serde(default)]
    pub frost_tender: u32,
    /// Leaves lost today that frost had harmed.
    #[serde(default)]
    pub frost_lost: u32,
}

fn default_hardiness() -> f32 {
    0.5
}

fn default_reserve() -> f32 {
    0.5
}

fn default_flowering() -> f32 {
    0.5
}

/// Foraging reach (-0.5..0.5 around today's behaviour): root radius, root mass and how far
/// below the usual floors it spends to get them.
const REACH_RADIUS: f32 = 0.3;
/// Days root nodules take to grow to full size after Nodules is switched on.
const NODULE_GROW_DAYS: f32 = 21.0;
/// Sugar the nodules spend per gram of nitrogen they fix, g C / g N (real legumes: about 6 to 12).
const NODULE_C_PER_N: f32 = 10.0;
/// Caterpillars move on to the next leaf once this share of a leaf is eaten (by them and snails).
pub const CATERPILLARS_MOVE_ON: f32 = 0.75;
/// Roots spread wide and thin cost more to keep per gram.
const REACH_UPKEEP: f32 = 0.5;
const REACH_SPEND: f32 = 0.8;
const REACH_FLOOR: f32 = 0.4;
/// Reserve margin: how much harder the roots pull sugar down as a store, how much later
/// thrift sets in, and how much more flowers and fruit leave in the stores.
const MARGIN_SINK: f32 = 0.8;
const MARGIN_HOLD: f32 = 0.8;
const MARGIN_FLOOR: f32 = 0.6;

/// Hardening speed (about -0.5..0.5 around today's): how much faster it hardens, and how much
/// slower a quick hardener grows when fully hardened.
const HARDEN_SPEED: f32 = 1.2;
const HARDEN_GROWTH: f32 = 0.35;
/// Ready defence: always-on defence of a plant that keeps it up the most, and how fast defence
/// raised by an attack rises and fades (a day's share).
const INNATE_DEFENCE: f32 = 0.25;
pub const INDUCE_BITE: f32 = 0.3;
pub const INDUCE_FADE: f32 = 0.97;

/// Extra leaf upkeep at full defence (the plant makes bitter, tough leaves).
const DEFENCE_UPKEEP: f32 = 0.5;
/// How much of the aphids' feeding and breeding full defence stops.
const DEFENCE_FEEDING_CUT: f32 = 0.7;
const DEFENCE_BREEDING_CUT: f32 = 0.9;
/// How much full defence cuts the chance that a colony settles on a tip.
const DEFENCE_SETTLE_CUT: f32 = 0.75;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Plant {
    pub dna: Dna,
    pub traits: Traits,
    #[serde(with = "crate::sim::v3")]
    pub origin: Vec3,
    pub phytomers: Vec<Phytomer>,
    /// Fine root mass, g C.
    pub root_mass: f32,
    /// Sugar and starch stored in the roots (its stored sugar), g C.
    pub root_sugar: f32,
    /// Mineral nitrogen held in the plant, g.
    pub n_pool: f32,
    /// Whole-plant water status 0..1 (supply / demand, smoothed).
    pub water_status: f32,
    /// Player setting 0..1: how far the stomata open.
    pub stomata: f32,
    /// Player setting 0..1: priority of roots over shoots (0.5 = the DNA's own balance).
    pub root_priority: f32,
    pub report: DayReport,
    pub root_zone: RootZone,
    pub alive: bool,
    /// Litter (g C) this plant dropped today, returned to the soil by the world.
    pub litter: f32,
    pub water_demand: f32,
    pub n_demand: f32,
    /// Set by the world each day: why the plant rests today, if it does (winter or the dry season).
    /// Saves from before rest cues load as not resting; the next day sets it.
    #[serde(default)]
    pub rest: Rest,
    /// Set by the world: the rest this plant's biome brings each year and its length, for
    /// working out how much sugar the stores need.
    #[serde(default)]
    pub season_rest: SeasonRest,
    /// Sugar taken by aphids today, g C.
    pub pest_drain: f32,
    /// Cold hardiness 0..1: rises on cool days and in the autumn rest, falls on warm growing days.
    /// Hardened leaves survive much colder nights; young leaves stay tender.
    #[serde(default = "default_hardiness")]
    pub hardiness: f32,
    /// The player's choice for the coming rest: drop or keep the leaves.
    #[serde(default)]
    pub rest_plan: RestPlan,
    /// Player setting 0..1: how much sugar goes into making leaves unappetising to aphids.
    /// Costs extra leaf upkeep; 0 (the default, and for older saves) costs nothing.
    #[serde(default)]
    pub defence: f32,
    /// Player setting 0..1: how strongly sugar is sent down to the roots as a store, rather
    /// than kept in the shoots for growth. 0.5 is the usual balance.
    #[serde(default = "default_reserve")]
    pub reserve: f32,
    /// Player setting 0..1: how much sugar the roots spend on toxins that weaken small
    /// neighbours within reach (allelopathy). 0 by default and for older saves.
    #[serde(default)]
    pub toxin: f32,
    /// Player setting 0..1: how much sugar the roots offer the fungal network for nitrogen.
    /// 0 by default and for older saves.
    #[serde(default)]
    pub trade: f32,
    /// Where the player steers the roots (x, z in metres), if anywhere. None by default and for
    /// older saves.
    #[serde(default)]
    pub root_target: Option<[f32; 2]>,
    /// How far the roots have grown out toward the target: the offset (x, z, m) of the far end
    /// of the root zone from the stem. Zero by default and for older saves.
    #[serde(default)]
    pub root_shift: [f32; 2],
    /// What the log has already said about the current root target (see `steer`).
    #[serde(default)]
    pub steer_note: u8,
    /// Defence raised after an attack, 0..1: rises with each bite or colony, fades over weeks.
    /// How much it matters depends on the ready defence in the DNA. None for older saves.
    #[serde(default)]
    pub induced: f32,
    /// It was attacked today (aphids or grazers); read and cleared by the acclimation.
    #[serde(skip)]
    pub attacked: bool,
    /// What the steered roots do today, or what holds them back (not saved; set every day).
    #[serde(skip)]
    pub steer_state: super::steer::SteerState,
    /// Player setting 0..1: how much of the spare stored sugar goes into flowers and fruit once
    /// the plant is old enough to flower. Half by default and for older saves.
    #[serde(default = "default_flowering")]
    pub flowering: f32,
    /// Flowers and fruit on the plant now.
    #[serde(default)]
    pub flowers: Vec<Flower>,
    /// The plant's flowering so far: its firsts and the seeds it made.
    #[serde(default)]
    pub bloom: Bloom,
    /// Days of growth since the last rest ended (0 while resting).
    #[serde(default)]
    pub growing_days: u32,
    /// How its values have shifted in this life (none for older saves).
    #[serde(default)]
    pub acclim: Acclim,
    /// Its species (index into `species::SPECIES`): the one its DNA was closest to when it
    /// sprouted, or its mother's. None in older saves: an unnamed wild plant, its ranges the full
    /// ones, its ways of living those of the closest species.
    #[serde(default)]
    pub species: Option<u16>,
    /// Extrafloral nectaries open: pays daily sugar to recruit mercenary ants against aphids and
    /// snails, at the cost of deterring shy insect pollinators.
    #[serde(default)]
    pub ant_pact: bool,
    /// Symbiotic root nodules (nitrogen fixation): trades heavy daily sugar for atmospheric
    /// nitrogen independent of soil nitrogen, rain washout, or fungal suitors. SHELVED
    /// (Franz, 2026-12-14): no species fixes nitrogen and nothing in the game switches them on.
    #[serde(default)]
    pub nodules: bool,
    /// How far the root nodules have grown (0..1): they take about three weeks to grow after
    /// Nodules is switched on and die back within about ten days after it is switched off.
    #[serde(default)]
    pub nodule_growth: f32,
    /// Optional custom plant design id (`plants/<id>/`) authored in Plant Studio.
    #[serde(default)]
    pub custom_id: Option<String>,
    /// Optional custom binomial name for display and saves (also set for non-starter catalog species).
    #[serde(default)]
    pub custom_binomial: Option<String>,
    /// Optional common name for display and saves (so catalog and custom species show their real name).
    #[serde(default)]
    pub species_common: Option<String>,
    /// Optional custom 3D morphology overrides from Plant Studio.
    #[serde(default)]
    pub custom_morphology: Option<super::custom::Morphology>,
    /// Optional custom colour/surface overrides from Plant Studio.
    #[serde(default)]
    pub custom_surface: Option<super::custom::SurfaceStyle>,
    /// Unified Meristem-First physical body (growth form, tissue, height ceiling, alternative nutrients).
    #[serde(default)]
    pub body: PlantBody,
    /// Fixed ways of living (pollination, seed travel, runners, flowering season) stored directly
    /// on the plant instead of looked up through the 6-entry `SPECIES` index.
    #[serde(default)]
    pub ways: PlantWays,
    /// Host trunk id this `SingleTip` vine is currently anchored to (living tree or standing dead snag).
    #[serde(default)]
    pub anchored_host: Option<u32>,
}

fn perpendicular(d: Vec3) -> Vec3 {
    let a = if d.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    d.cross(a).normalize()
}

impl Plant {
    pub fn new(dna: Dna, origin: Vec3) -> Self {
        let traits = dna.traits();
        let body = PlantBody::from_traits(&traits);
        let first = Phytomer {
            parent: None,
            base: origin,
            dir: Vec3::Y,
            length: 0.01,
            target_len: traits.internode_len * 0.8,
            radius: R0,
            order: 0,
            age: 0.0,
            sugar: 0.3,
            tip: true,
            tip_timer: 0.5,
            axil: Bud::Dormant,
            woken: false,
            leaf: None,
            azimuth: 0.0,
            dead: false,
            resist: 0.0,
            area_above: 0.0,
            light: 1.0,
            starved: 0.0,
            pests: 0.0,
            bare_days: 0.0,
            strain: 0.0,
            dead_frond: None,
        };
        let mut p = Self {
            dna,
            traits,
            origin,
            phytomers: vec![first],
            root_mass: 0.25,
            root_sugar: 1.6, // the seed's reserves
            n_pool: 0.06,
            water_status: 1.0,
            stomata: 0.7,
            root_priority: 0.5,
            report: DayReport::default(),
            root_zone: RootZone::default(),
            alive: true,
            litter: 0.0,
            water_demand: 0.0,
            n_demand: 0.0,
            rest: Rest::None,
            season_rest: SeasonRest::default(),
            pest_drain: 0.0,
            // A seed that came through a winter starts half hardened; it adapts within days.
            hardiness: 0.5,
            rest_plan: RestPlan::Auto,
            defence: 0.0,
            reserve: 0.5,
            toxin: 0.0,
            trade: 0.0,
            root_target: None,
            root_shift: [0.0, 0.0],
            steer_note: 0,
            steer_state: Default::default(),
            induced: 0.0,
            attacked: false,
            flowering: default_flowering(),
            flowers: Vec::new(),
            bloom: Bloom::default(),
            growing_days: 0,
            acclim: Acclim::default(),
            species: None,
            ant_pact: false,
            nodules: false,
            nodule_growth: 0.0,
            custom_id: None,
            custom_binomial: None,
            species_common: None,
            custom_morphology: None,
            custom_surface: None,
            body,
            ways: PlantWays::default(),
            anchored_host: None,
        };
        // Cotyledon-like first leaf.
        p.attach_leaf(0, 0.5);
        p
    }

    /// Apply one of the 6 hand-tuned starter species rows.
    pub fn apply_starter(&mut self, idx: usize) {
        let s = &SPECIES[idx.min(SPECIES.len() - 1)];
        self.species = Some(idx as u16);
        self.custom_id = None;
        self.custom_binomial = None;
        self.species_common = Some(s.common.to_string());
        self.custom_morphology = None;
        self.custom_surface = None;
        self.body = s.body;
        self.ways = s.ways_struct();
        self.refresh_traits();
    }

    /// Apply any species from the simulation-owned catalog (43+ species).
    pub fn apply_catalog(&mut self, cat: &CatalogSpecies) {
        self.species = cat.starter.map(|i| i as u16);
        self.custom_id = None;
        self.custom_binomial = Some(cat.binomial.to_string());
        self.species_common = Some(cat.common.to_string());
        self.custom_morphology = None;
        self.custom_surface = None;
        self.body = cat.body;
        self.ways = cat.ways_struct();
        self.refresh_traits();
    }

    /// Attach a custom Plant Studio design's identity, structure, ecology, 3D morphology, and surface colours.
    pub fn apply_custom(&mut self, cp: &super::custom::CustomPlant) {
        self.species = None;
        self.custom_id = Some(cp.id.clone());
        self.custom_binomial = Some(cp.binomial.clone());
        self.species_common = if cp.common.trim().is_empty() { None } else { Some(cp.common.clone()) };
        self.body = cp.body;
        self.ways = cp.ways;
        self.custom_morphology = Some(cp.morphology.clone());
        self.custom_surface = Some(cp.surface.clone());
        self.refresh_traits();
    }

    /// The plant's species binomial (custom or catalog binomial if set, else built-in starter).
    pub fn display_binomial(&self) -> &str {
        self.custom_binomial.as_deref().unwrap_or(self.kind().binomial)
    }

    /// The plant's species common name (explicit/custom, catalog lookup, or built-in starter).
    pub fn display_common(&self) -> &str {
        if let Some(c) = self.species_common.as_deref().filter(|s| !s.is_empty()) {
            return c;
        }
        if let Some(b) = self.custom_binomial.as_deref() {
            if let Some(c) = common_by_binomial(b) {
                return c;
            }
            if self.custom_id.is_some() {
                return "";
            }
        }
        self.kind().common
    }

    /// Full species label for panels and tooltips ("Alocasia baginda, dragon scale").
    pub fn display_species_label(&self) -> String {
        let bin = self.display_binomial();
        let com = self.display_common();
        if com.is_empty() {
            bin.to_string()
        } else {
            format!("{bin}, {com}")
        }
    }

    /// Plain-English summary of this plant's own `PlantWays`.
    pub fn ways_summary(&self) -> String {
        ways_summary(self.ways)
    }

    /// The nutrient ways this plant may use. Special feeding is shelved (Franz, 2026-12-14), so
    /// every plant, stock or Plant Studio, feeds from the soil.
    pub fn true_nutrients(&self) -> NutrientFlags {
        NutrientFlags::default()
    }

    /// Whether side buds on this plant's growth form can be woken or pinched.
    pub fn can_toggle_bud(&self) -> bool {
        self.body.growth_form != GrowthForm::SingleCrown
    }

    /// Split the seed's starting reserves at sprouting (ROADMAP 0.0.19).
    /// `Balanced` leaves the default seedling unchanged.
    pub fn apply_sprout_start(&mut self, start: super::site::SproutStart) {
        use super::site::SproutStart;
        match start {
            SproutStart::Balanced => {}
            SproutStart::Leaves => {
                self.root_sugar = 1.05;
                self.root_mass = 0.16;
                if let Some(ph) = self.phytomers.get_mut(0) {
                    ph.sugar = 0.50;
                    if let Some(l) = &mut ph.leaf {
                        l.max_area *= 1.15;
                        l.area = l.max_area * 0.95;
                    }
                }
            }
            SproutStart::Stem => {
                self.root_sugar = 1.05;
                self.root_mass = 0.18;
                if let Some(ph) = self.phytomers.get_mut(0) {
                    ph.length = 0.07;
                    ph.target_len = (self.traits.internode_len * 1.25).max(0.08);
                    ph.sugar = 0.45;
                    if let Some(l) = &mut ph.leaf {
                        l.area = l.max_area * 0.35;
                    }
                }
            }
            SproutStart::Roots => {
                self.root_sugar = 1.35;
                self.root_mass = 0.55;
                self.n_pool = 0.08;
                if let Some(ph) = self.phytomers.get_mut(0) {
                    ph.sugar = 0.18;
                    if let Some(l) = &mut ph.leaf {
                        l.area = l.max_area * 0.30;
                    }
                }
            }
        }
    }

    fn attach_leaf(&mut self, i: usize, start_frac: f32) {
        let max_area = self.traits.leaf_area * self.frond_scale();
        self.phytomers[i].dead_frond = None;
        let ph = &self.phytomers[i];
        let out = Quat::from_axis_angle(ph.dir, ph.azimuth) * perpendicular(ph.dir);
        let area = max_area * start_frac;
        let pos = ph.top() + out * (0.4 * area.sqrt() + 0.01);
        self.phytomers[i].leaf = Some(Leaf {
            area,
            max_area,
            age: 0.0,
            health: 1.0,
            n_rel: 1.0,
            light: 1.0,
            balance: 0.0,
            last_gain: 0.0,
            water: 1.0,
            pos,
            out,
            bitten: 0.0,
            sapped: 0.0,
            chewed: 0.0,
        });
    }

    pub fn living(&self) -> impl Iterator<Item = (usize, &Phytomer)> {
        self.phytomers.iter().enumerate().filter(|(_, p)| !p.dead)
    }

    /// Daily light of the plant's best-lit leaf (0 with no leaves).
    pub fn best_leaf_light(&self) -> f32 {
        self.living().filter_map(|(_, ph)| ph.leaf.as_ref().map(|l| l.light)).fold(0.0, f32::max)
    }

    /// How many living fronds a palm keeps: its leaf life in months of frond-making
    /// (`PALM_FROND_DAYS`), at least 3. Leaf life 336 days gives 11. A rosette keeps twice as
    /// many (see `fronds_past_crown`): its basal shoots open faster and each carries few leaves.
    pub fn crown_fronds(&self) -> usize {
        ((self.traits.leaf_life / PALM_FROND_DAYS).round() as usize).max(3)
    }

    /// How many dead fronds a palm whose dead fronds hang keeps below its crown: half as many as
    /// its living ones, at least 2. Older ones fall, so the skirt never covers the whole trunk.
    pub fn skirt_fronds(&self) -> usize {
        (self.crown_fronds() / 2).max(2)
    }

    /// The frond each phytomer belongs to, for plants that keep a set number of fronds: a palm's
    /// every leaf is a frond; a rosette's frond is a basal shoot with all its leaflets (or a single
    /// leaf on the short main stem). Frond ids are phytomer indices, so a newer frond has a higher
    /// id. None for branching plants and vines.
    fn frond_ids(&self) -> Option<Vec<usize>> {
        match self.body.growth_form {
            GrowthForm::SingleCrown => Some((0..self.phytomers.len()).collect()),
            GrowthForm::Rosette => {
                let mut id: Vec<usize> = (0..self.phytomers.len()).collect();
                for i in 0..self.phytomers.len() {
                    let ph = &self.phytomers[i];
                    if let Some(par) = ph.parent {
                        if ph.order > 0 && self.phytomers[par].order > 0 {
                            id[i] = id[par]; // parents come before their children
                        }
                    }
                }
                Some(id)
            }
            _ => None,
        }
    }

    /// How many fronds this plant has made so far (palms and rosettes; see `frond_ids`).
    fn fronds_made(&self) -> usize {
        self.phytomers
            .iter()
            .filter(|ph| ph.order == 0 || ph.parent.is_some_and(|par| self.phytomers[par].order == 0))
            .count()
    }

    /// The frond ids, and the id of the oldest frond still in the crown: the newest
    /// `crown_fronds` fronds of a palm (twice that for a rosette) that carry leaves. Fronds with
    /// a lower id age out. None for branching plants, vines, or no fronds yet.
    fn crown_cut(&self) -> Option<(Vec<usize>, usize)> {
        let ids = self.frond_ids()?;
        let mut fronds: Vec<usize> = self.living().filter(|(_, ph)| ph.leaf.is_some()).map(|(i, _)| ids[i]).collect();
        fronds.sort_unstable();
        fronds.dedup();
        let keep = self.crown_fronds() * if self.body.growth_form == GrowthForm::Rosette { 2 } else { 1 };
        let oldest_kept = *fronds.iter().rev().take(keep).last()?;
        Some((ids, oldest_kept))
    }

    /// For each phytomer: a leaf on a frond older than the crown (see `crown_cut`), which ages
    /// out as new fronds open (all false for other growth forms).
    fn fronds_past_crown(&self) -> Vec<bool> {
        let mut past = vec![false; self.phytomers.len()];
        let Some((ids, oldest_kept)) = self.crown_cut() else { return past };
        for (i, ph) in self.living() {
            if ph.leaf.is_some() && ids[i] < oldest_kept {
                past[i] = true;
            }
        }
        past
    }

    /// How many times the leaf-size gene a new leaf grows to: 1, except for palms and rosettes,
    /// whose fronds grow from 1 to `PALM_FROND_SCALE` over their first fronds (establishment
    /// growth: a seedling's first fronds are small, each new one bigger until the crown is grown).
    fn frond_scale(&self) -> f32 {
        if !matches!(self.body.growth_form, GrowthForm::SingleCrown | GrowthForm::Rosette) {
            return 1.0;
        }
        let grown = (self.fronds_made() as f32 / self.crown_fronds() as f32).clamp(0.0, 1.0);
        let full = if self.body.growth_form == GrowthForm::Rosette { ROSETTE_FROND_SCALE } else { PALM_FROND_SCALE };
        1.0 + (full - 1.0) * grown
    }

    /// Why the leaf on phytomer `i` is on its way out, if it is: the hover says so.
    pub fn leaf_going(&self, i: usize) -> Option<&'static str> {
        let l = self.phytomers.get(i)?.leaf.as_ref()?;
        if self.fronds_past_crown().get(i).copied().unwrap_or(false) {
            Some("Oldest frond: it yellows and falls as new ones open")
        } else if l.age > self.traits.leaf_life {
            Some("Old leaf: past its leaf life, it yellows and falls")
        } else if l.age > 10.0 && l.light < self.best_leaf_light() * SHADE_SHED_SHARE {
            Some("Shaded by its own plant (under a tenth of the best leaf's light): it yellows and falls")
        } else {
            None
        }
    }

    /// Let the oldest hanging dead fronds fall, keeping at most `skirt_fronds`.
    fn trim_skirt(&mut self) {
        let keep = self.skirt_fronds();
        let hanging = self.living().filter(|(_, ph)| ph.dead_frond.is_some()).map(|(i, _)| i).collect::<Vec<_>>();
        for &i in hanging.iter().rev().skip(keep) {
            self.phytomers[i].dead_frond = None;
        }
    }

    pub fn leaf_count(&self) -> usize {
        self.living().filter(|(_, p)| p.leaf.is_some()).count()
    }

    pub fn leaf_area(&self) -> f32 {
        self.living().filter_map(|(_, p)| p.leaf.as_ref()).map(|l| l.area).sum()
    }

    pub fn height(&self) -> f32 {
        self.living().map(|(_, p)| p.top().y - self.origin.y).fold(0.0, f32::max)
    }

    pub fn shoot_sugar(&self) -> f32 {
        self.living().map(|(_, p)| p.sugar).sum()
    }

    pub fn root_radius(&self) -> f32 {
        (0.08 + 0.16 * self.root_mass.sqrt()) * (1.0 + REACH_RADIUS * self.reach_k())
    }

    /// The range a value may take in this plant: resolved from catalog species, custom full range,
    /// or starter species row, always including its own DNA value.
    pub fn range(&self, g: Gene) -> (f32, f32) {
        let own = self.dna.value(g);
        let (lo, hi) = if let Some(b) = self.custom_binomial.as_deref() {
            if let Some(cat) = catalog_by_binomial(b) {
                let (_, lo, hi) = cat.value(g);
                (lo, hi)
            } else {
                (0.0, 1.0)
            }
        } else if self.custom_id.is_some() {
            (0.0, 1.0)
        } else {
            match self.species {
                Some(_) => {
                    let (_, lo, hi) = self.kind().value(g);
                    (lo, hi)
                }
                None => (0.0, 1.0),
            }
        };
        (lo.min(own), hi.max(own))
    }

    /// Its species row: its own, or for a plant of no species the closest to its DNA.
    pub fn kind(&self) -> &'static SpeciesRow {
        &SPECIES[self.kind_index()]
    }

    pub fn kind_index(&self) -> usize {
        match self.species {
            Some(k) if (k as usize) < SPECIES.len() => k as usize,
            _ => closest(|g| self.dna.value(g)),
        }
    }

    /// What a value comes out as today: the DNA value plus this life's acclimation, inside the
    /// plant's range (0..1).
    pub fn value(&self, g: Gene) -> f32 {
        let (lo, hi) = self.range(g);
        (self.dna.value(g) + self.acclim.get(g)).clamp(lo, hi)
    }

    /// Recompute the traits from today's values (after the acclimation moved).
    pub fn refresh_traits(&mut self) {
        self.traits = Traits::from_values(|g| self.value(g));
    }

    /// How fast it grows while hardened: a quick hardener's hardened tissue grows slower.
    pub fn hardened_growth(&self) -> f32 {
        1.0 - HARDEN_GROWTH * self.hardiness * ((self.traits.hardening_speed - MIDDLE) * 2.0).max(0.0)
    }

    /// The defence the leaves have today: the Defence setting, kept up all the time or raised
    /// only after attacks (ready defence), plus some always-on defence for a plant that keeps it
    /// up more than the middle.
    pub fn defence_now(&self) -> f32 {
        let k = self.traits.ready_defence - MIDDLE;
        let kept = (k * 2.0 + 1.0).clamp(0.0, 1.0);
        let innate = INNATE_DEFENCE * (k * 2.0).max(0.0);
        (self.defence.clamp(0.0, 1.0) * (kept + (1.0 - kept) * self.induced) + innate).min(1.0)
    }

    /// Foraging reach and reserve margin as about -0.5..0.5 around today's behaviour (the middle
    /// a DNA string without them reads).
    pub fn reach_k(&self) -> f32 {
        self.traits.foraging_reach - MIDDLE
    }
    pub fn margin_k(&self) -> f32 {
        self.traits.reserve_margin - MIDDLE
    }

    /// Below this much stored sugar new shoots come slowly (thrift): half of what the coming
    /// rest needs, lower for a plant that spends ahead to forage, higher for one that keeps a margin.
    pub fn thrift_line(&self) -> f32 {
        self.rest_need() * 0.5 * (1.0 - REACH_SPEND * self.reach_k()) * (1.0 + MARGIN_HOLD * self.margin_k())
    }

    /// What flowers and fruit leave in the stores: what the coming rest needs, plus the plant's
    /// margin, less what a far-foraging plant spends ahead.
    pub fn store_floor(&self) -> f32 {
        self.rest_need() * (1.0 + MARGIN_FLOOR * self.margin_k()) * (1.0 - REACH_FLOOR * self.reach_k())
    }

    pub fn root_depth(&self) -> f32 {
        (0.08 + 0.14 * self.root_mass.sqrt()).min(1.5)
    }

    /// Recompute geometry that follows from lengths and directions (positions, leaf blades),
    /// the hydraulic path and the pipe-model leaf area carried by every internode.
    pub fn refresh_geometry(&mut self) {
        for i in 0..self.phytomers.len() {
            let (base, presist) = match self.phytomers[i].parent {
                Some(p) => (self.phytomers[p].top(), self.phytomers[p].resist),
                None => (self.origin, 0.0),
            };
            let ph = &mut self.phytomers[i];
            ph.base = base;
            let r = ph.radius.max(R0);
            ph.resist = presist + ph.length / (r.powi(4) * 1.0e11);
            let top = ph.base + ph.dir * ph.length;
            let azimuth = ph.azimuth;
            let dir = ph.dir;
            if let Some(leaf) = &mut ph.leaf {
                let out = Quat::from_axis_angle(dir, azimuth) * perpendicular(dir);
                leaf.out = out;
                let droop = (1.0 - leaf.water).clamp(0.0, 1.0) * 0.6 + (1.0 - leaf.health) * 0.3;
                let sag = Vec3::new(0.0, -droop * 0.5, 0.0);
                leaf.pos = top + (out + sag).normalize() * (0.45 * leaf.area.sqrt() + 0.012);
            }
            ph.area_above = 0.0;
        }
        for i in (0..self.phytomers.len()).rev() {
            if self.phytomers[i].dead {
                continue;
            }
            let own = self.phytomers[i].leaf.as_ref().map(|l| l.area).unwrap_or(0.0);
            self.phytomers[i].area_above += own;
            if let Some(p) = self.phytomers[i].parent {
                let a = self.phytomers[i].area_above;
                self.phytomers[p].area_above += a;
            }
        }
        // Structural strain at the joints a storm can snap, for a moderate storm.
        let height = self.height();
        for i in 0..self.phytomers.len() {
            let s = if !self.phytomers[i].dead && self.storm_joint(i, height) { self.branch_storm_risk(i, 0.7) } else { 0.0 };
            self.phytomers[i].strain = s;
        }
    }

    /// A joint a storm can snap: where a branch leaves its axis, or the top of the main axis.
    /// Never the base, never a `Rosette` basal frond, and never a cut that would destroy the
    /// plant's last recoverable growing tip.
    fn storm_joint(&self, i: usize, height: f32) -> bool {
        let ph = &self.phytomers[i];
        let Some(p) = ph.parent else { return false };
        if i == 0 || self.body.growth_form == GrowthForm::Rosette {
            return false;
        }
        let joint = self.phytomers[p].order != ph.order;
        let crown_top = self.body.growth_form != GrowthForm::SingleCrown
            && ph.order == 0
            && ph.base.y - self.origin.y > height * 0.7;
        (joint || crown_top) && self.can_prune_stem(i)
    }

    /// Structural load ratio at phytomer `i`: lever (carried leaf area × length) divided by
    /// stem bending strength (radius³ × wood density). Flexible tissues (`Fibrous`, `GreenStem`,
    /// `Succulent`) bend under load, and an anchored `SingleTip` vine is supported by its host trunk.
    pub fn branch_static_load(&self, i: usize) -> f32 {
        let Some(ph) = self.phytomers.get(i) else { return 0.0 };
        let lever = ph.area_above * 40.0 * (ph.length + 0.1);
        let wood_factor = (self.traits.wood_density / 0.55).max(0.2);
        let strength_of_stem = (ph.radius / 0.0015).powi(3) * wood_factor;
        let support = if self.body.growth_form == GrowthForm::SingleTip && self.anchored_host.is_some() {
            0.35
        } else {
            1.0
        };
        (lever / strength_of_stem) * self.body.tissue.flexibility() * support
    }

    /// Chance (0..0.9) that phytomer `i` snaps at its base in a storm of `strength`: a long, heavy
    /// limb (leaf area carried times length) on a thin stem is the one that goes; denser wood holds.
    pub fn branch_storm_risk(&self, i: usize, strength: f32) -> f32 {
        (self.branch_static_load(i) * strength).min(0.9)
    }

    /// Allometric stem buckling: a side branch carrying more than 2.2× its safe static load
    /// (long, leafy, thin-stemmed, or soft-wooded) snaps under its own weight. At most one limb
    /// buckles per day, and never the main stem base. Returns the number of buckled branches.
    pub fn buckling_step(&mut self) -> usize {
        if !self.alive || self.body.growth_form == GrowthForm::Rosette {
            return 0;
        }
        let mut worst: Option<(usize, f32)> = None;
        for (i, ph) in self.living() {
            if ph.order == 0 {
                continue;
            }
            let Some(p) = ph.parent else { continue };
            if self.phytomers[p].order == ph.order {
                continue;
            }
            let load = self.branch_static_load(i);
            if load > 2.2 && worst.is_none_or(|(_, l)| load > l) {
                worst = Some((i, load));
            }
        }
        if let Some((i, _)) = worst {
            let mut rep = DayReport::default();
            self.kill_subtree(i, &mut rep);
            self.refresh_geometry();
            return 1;
        }
        0
    }

    /// Stats of the branch rooted at `root` (that phytomer and everything above it).
    pub fn subtree_stats(&self, root: usize) -> SubtreeStats {
        let mut s = SubtreeStats::default();
        if root >= self.phytomers.len() || self.phytomers[root].dead {
            return s;
        }
        let density = self.traits.wood_density;
        let mut in_tree = vec![false; self.phytomers.len()];
        in_tree[root] = true;
        for i in root..self.phytomers.len() {
            if i != root {
                if let Some(p) = self.phytomers[i].parent {
                    in_tree[i] = in_tree[p];
                }
            }
            let ph = &self.phytomers[i];
            if !in_tree[i] || ph.dead {
                continue;
            }
            s.nodes += 1;
            if let Some(l) = &ph.leaf {
                s.leaves += 1;
                s.net_daily += l.balance;
            }
            // Stem upkeep at 20 C, as in the daily step.
            let rate = if ph.radius > 0.0015 * 2.0 { 0.0015 } else { 0.006 };
            s.net_daily -= respiration(ph.tissue_mass_c(density, self.body.tissue) * 0.25, 20.0, rate);
        }
        s.storm_risk = if self.storm_joint(root, self.height()) { self.branch_storm_risk(root, 1.0) } else { 0.0 };
        s
    }

    /// Does the plant drop its leaves for the coming rest (the player's plan, or its habit on Auto)?
    pub fn drops_leaves_for_rest(&self) -> bool {
        match self.rest_plan {
            RestPlan::Auto => self.traits.leaf_life < DECIDUOUS_BELOW,
            RestPlan::Drop => true,
            RestPlan::Keep => false,
        }
    }

    /// Player action: Auto, then Drop, then Keep, then back to Auto.
    pub fn cycle_rest_plan(&mut self) {
        self.rest_plan = match self.rest_plan {
            RestPlan::Auto => RestPlan::Drop,
            RestPlan::Drop => RestPlan::Keep,
            RestPlan::Keep => RestPlan::Auto,
        };
    }

    pub fn rest_plan_label(&self) -> &'static str {
        match self.rest_plan {
            RestPlan::Auto => "Auto",
            RestPlan::Drop => "Drop",
            RestPlan::Keep => "Keep",
        }
    }

    pub fn deposit_leaves(&self, field: &mut LightField) {
        for (_, ph) in self.living() {
            if let Some(l) = &ph.leaf {
                field.deposit_point(l.pos.to_array(), l.area);
            }
        }
    }

    pub fn update_light(&mut self, field: &LightField) {
        for ph in self.phytomers.iter_mut().filter(|p| !p.dead) {
            ph.light = field.daily_light(ph.top().to_array(), 0.15);
            if let Some(l) = &mut ph.leaf {
                l.light = field.daily_light(l.pos.to_array(), 0.15);
            }
        }
    }

    /// Phase 1 of the day: how much water and nitrogen the roots will pull.
    pub fn compute_demand(&mut self, soil: &Soil, vpd: f32, temp: f32) {
        self.root_zone = RootZone::build_toward(soil, self.origin.x, self.origin.z, self.root_radius(), self.root_depth(), self.root_shift);
        let mut w = 0.0;
        let mut leaf_area = 0.0;
        for (_, ph) in self.living() {
            if let Some(l) = &ph.leaf {
                let g = effective_stomata(self.stomata, l.water, self.traits.water_caution);
                w += transpiration(l.area, g, vpd, l.light);
                leaf_area += l.area;
            }
        }
        w *= self.body.tissue.transpiration_mult();
        if self.body.nutrients.carnivorous {
            w *= 1.08;
        }
        // Alternative-nutrition plants (epiphytes, carnivores, parasites) have reduced or near-zero
        // ground-soil root uptake as a real trade-off for their ambient/host nutrient channels.
        let solo_root = self.body.nutrients.soil_water_uptake_factor();
        let solo_n = self.body.nutrients.soil_n_uptake_factor();
        let root_cap = self.root_mass * 0.6 * solo_root;
        self.water_demand = w.min(root_cap.max(0.002));
        self.report.water_demand = w;
        let n_target = 0.02 + leaf_area * LEAF_N_PER_M2 * 0.4;
        let n_cap = self.root_mass * 0.02 * temp_factor(temp).max(0.15) * solo_n;
        self.n_demand = (n_target - self.n_pool).max(0.0).min(n_cap);
    }

    /// Phase 2: live through the day with the water and nitrogen the soil gave (no trunk anchors).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, water_got: f32, n_got: f32, par: f32, temp: f32, temp_min: f32, rest: Rest, rng: &mut impl Rng, field: &LightField) {
        self.step_with_anchors(water_got, n_got, par, temp, temp_min, rest, rng, field, &[]);
    }

    /// Phase 2: live through the day with the water and nitrogen the soil gave, plus nearby
    /// trunk anchors (living trees or standing dead snags) for `SingleTip` climbers.
    #[allow(clippy::too_many_arguments)]
    pub fn step_with_anchors(
        &mut self,
        water_got: f32,
        n_got: f32,
        par: f32,
        temp: f32,
        temp_min: f32,
        rest: Rest,
        rng: &mut impl Rng,
        field: &LightField,
        anchors: &[TrunkAnchor],
    ) {
        if !self.alive {
            return;
        }
        self.rest = rest;
        // Cold hardening: cool days and the autumn rest harden the plant; warm growing days undo it.
        if rest == Rest::Cold || temp < 10.0 {
            let speed = 1.0 + HARDEN_SPEED * (self.traits.hardening_speed - MIDDLE);
            self.hardiness = (self.hardiness + (if temp < 5.0 { 0.04 } else { 0.025 }) * speed).min(1.0);
        } else if rest == Rest::None && temp > 10.0 {
            self.hardiness = (self.hardiness - 0.04).max(0.0);
        }
        let hardiness = self.hardiness;
        // Leaves (by phytomer) that frost harmed tonight, to tell frost losses apart.
        let mut frosted = vec![false; self.phytomers.len()];
        let short_days = rest != Rest::None;
        let mut rep = DayReport { water_demand: self.report.water_demand, water_got, n_got, ..Default::default() };
        self.litter = 0.0;
        self.n_pool += n_got;
        let demand = self.report.water_demand.max(1e-6);
        let ws_today = if self.report.water_demand <= 1e-6 { 1.0 } else { (water_got / demand).clamp(0.0, 1.0) };
        // Succulent tissue stores stem water and buffers drought drying.
        let ws_keep = if self.body.tissue == VectorKind::Succulent && ws_today < self.water_status { 0.72 } else { 0.4 };
        self.water_status = self.water_status * ws_keep + ws_today * (1.0 - ws_keep);
        let tf = temp_factor(temp);
        let density = self.traits.wood_density;
        let tissue = self.body.tissue;
        let half_sat = self.body.light_half_sat();
        let leaf_resp_rate = if self.body.growth_form == GrowthForm::Rosette || self.body.is_low() { 0.014 } else { 0.018 };
        // Winter dormancy and dry-season aestivation slow metabolism.
        let dormancy = if temp < 4.0 { 0.5 } else if rest == Rest::Dry { AESTIVATION_SLOWDOWN } else { 1.0 };
        // Leafless stems in winter or the dry season rest deeply.
        let stem_rest = if (temp < 4.0 || rest == Rest::Dry) && self.leaf_count() == 0 { 0.25 } else { dormancy };

        // 1. Leaves: earn, pay upkeep, age.
        let resist_ref = 2.5e-1;
        // Defence raised by attacks fades over a few weeks.
        self.induced *= INDUCE_FADE;
        let defence_now = self.defence_now();
        let seedling_phytomers = self.phytomers.len();
        // Self-shading: leaves far darker than the plant's best-lit leaf are let go.
        let shade_line = self.best_leaf_light() * SHADE_SHED_SHARE;
        // A palm's crown keeps its newest fronds; older ones age out as new ones open.
        let past_crown = self.fronds_past_crown();
        for (idx, ph) in self.phytomers.iter_mut().enumerate().filter(|(_, p)| !p.dead) {
            let hyd = 1.0 / (1.0 + ph.resist * resist_ref);
            if let Some(l) = &mut ph.leaf {
                l.water = (self.water_status * hyd).clamp(0.0, 1.0);
                let g = effective_stomata(self.stomata, l.water, self.traits.water_caution);
                let trap_lamina = if self.body.nutrients.carnivorous { 0.88 } else { 1.0 };
                let gross = photosynthesis_k(l.area, l.light, par, self.traits.leaf_capacity, l.n_rel * l.health, g, temp, half_sat) * trap_lamina;
                // Stronger leaves (higher leaf_capacity) carry more photosynthetic machinery and pay more upkeep.
                let power_upkeep = 0.6 + 0.4 * self.traits.leaf_capacity;
                let resp = respiration(l.area * LEAF_COST_PER_M2, temp, leaf_resp_rate) * power_upkeep * (1.0 + DEFENCE_UPKEEP * defence_now);
                let net = gross - resp;
                l.last_gain = net;
                l.balance = l.balance * 0.85 + net * 0.15;
                ph.sugar += net;
                rep.gross += gross;
                rep.respiration += resp;
                l.age += 1.0;
                // Health falls when the leaf is old, loses money for weeks, wilts badly, or freezes.
                let mut harm = 0.0;
                if l.age > self.traits.leaf_life || past_crown[idx] {
                    harm += 0.04;
                }
                if l.light < shade_line && l.age > 10.0 {
                    harm += SHADE_SHED_HARM;
                }
                if l.balance < 0.0 && l.age > 10.0 {
                    harm += 0.035;
                }
                if l.water < 0.25 {
                    harm += 0.05 * (0.25 - l.water) / 0.25;
                }
                // Frost, by tonight's low against the plant's hardiness; young leaves are tender,
                // except a newly germinated seedling's first cotyledon leaf.
                let newborn_cotyledon = idx == 0 && l.age < 10.0 && seedling_phytomers <= 2;
                let tender = l.age < TENDER_LEAF_DAYS && !newborn_cotyledon;
                let frost = frost_harm(hardiness, tender, temp_min);
                if frost > 0.0 {
                    harm += frost;
                    frosted[idx] = true;
                    rep.frost_damaged += 1;
                    if tender {
                        rep.frost_tender += 1;
                    }
                }
                l.health = (l.health - harm + if harm == 0.0 { 0.01 } else { 0.0 }).clamp(0.0, 1.0);
            }
        }
        // Leaf fall for the rest: a plant that drops its leaves (its habit, or the player's plan)
        // sheds them through the autumn cold or the dry season, taking back part of the sugar
        // first. A plant that keeps them pays their upkeep and manages its water with stomata and roots.
        let leaf_fall = (rest == Rest::Cold && temp < 10.0) || rest == Rest::Dry;
        let seedling_start = rest == Rest::Cold && self.phytomers.len() <= 2;
        if leaf_fall && !seedling_start && self.drops_leaves_for_rest() {
            for ph in self.phytomers.iter_mut().filter(|p| !p.dead) {
                if let Some(l) = &mut ph.leaf {
                    if l.health > 0.02 && rng.random::<f32>() < DRY_LEAF_FALL_RATE {
                        self.root_sugar += l.area * LEAF_COST_PER_M2 * 0.35;
                        self.litter -= l.area * LEAF_COST_PER_M2 * 0.35; // the dropped leaf below counts its full cost
                        l.health = 0.0;
                    }
                }
            }
        }
        // Drop dead leaves; take back half their nitrogen. A grown palm whose dead fronds hang
        // keeps them on the trunk for a while as a skirt (see `skirt_fronds`).
        let hang = self.body.growth_form == GrowthForm::SingleCrown && self.body.dead_fronds_hang && self.can_flower();
        for (idx, ph) in self.phytomers.iter_mut().enumerate().filter(|(_, p)| !p.dead) {
            if ph.leaf.as_ref().is_some_and(|l| l.health <= 0.02) {
                let l = ph.leaf.take().unwrap();
                // Only fronds that die of age hang (not a whole crown dropped for a rest).
                if hang && (past_crown[idx] || l.age > self.traits.leaf_life) {
                    ph.dead_frond = Some(Leaf { health: 0.0, water: 0.0, light: 0.0, sapped: 0.0, ..l.clone() });
                }
                self.n_pool += l.area * LEAF_N_PER_M2 * l.n_rel * 0.5;
                self.litter += l.area * LEAF_COST_PER_M2;
                rep.leaves_lost += 1;
                if frosted[idx] {
                    rep.frost_lost += 1;
                }
            }
        }
        self.trim_skirt();

        // 2. Upkeep of stems and roots (plus photosynthetic green-stem carbon gain).
        for ph in self.phytomers.iter_mut().filter(|p| !p.dead) {
            // Woody stems (thicker than ~3 mm) are mostly dead heartwood and breathe far less.
            let rate = if ph.radius > 0.0015 * 2.0 { 0.0015 } else { 0.006 };
            let r = respiration(ph.tissue_mass_c(density, tissue) * 0.25, temp, rate) * stem_rest;
            ph.sugar -= r;
            rep.respiration += r;
            // Photosynthetic green stems earn minor sugar directly along lit internodes (especially when leafless).
            if tissue == VectorKind::GreenStem && tf > 0.05 && self.water_status > 0.25 {
                let stem_area = 2.0 * std::f32::consts::PI * ph.radius * ph.length;
                let stem_gross = photosynthesis_k(stem_area, ph.light, par, 0.35, 0.85, self.stomata * self.water_status, temp, half_sat);
                ph.sugar += stem_gross;
                rep.gross += stem_gross;
            }
        }
        let rr = respiration(self.root_mass, temp, 0.012) * dormancy * (1.0 + REACH_UPKEEP * self.reach_k());
        self.root_sugar -= rr;
        rep.respiration += rr;
        // Ant pact: extrafloral nectaries feed patrolling ants from stored sugar on warm growing days.
        if self.ants_active() && temp > 6.0 {
            let nectar = (0.04 + 0.08 * self.leaf_area()).min(self.root_sugar * 0.15);
            self.root_sugar -= nectar;
            rep.respiration += nectar;
        }
        // Nitrogen fixation (root nodules), only in nitrogen-fixing species. The nodules take
        // weeks to grow and cost upkeep every growing day whether they fix or not; they fix only
        // what the soil did not give today (a well-fed plant lets them idle, as real legumes do),
        // at about 10 g of sugar per g of nitrogen, and stop in cold or dry soil.
        if !self.body.nutrients.fixes_nitrogen {
            self.nodules = false;
        }
        let growing = rest == Rest::None && temp > 8.0;
        if self.nodules && growing {
            self.nodule_growth = (self.nodule_growth + 1.0 / NODULE_GROW_DAYS).min(1.0);
        } else if !self.nodules {
            self.nodule_growth = (self.nodule_growth - 0.1).max(0.0);
        }
        if self.nodules && growing && self.nodule_growth > 0.0 {
            let upkeep = ((0.012 + 0.01 * self.root_mass) * self.nodule_growth).min(self.root_sugar * 0.1);
            self.root_sugar -= upkeep;
            rep.respiration += upkeep;
            if self.water_status > 0.35 && self.root_sugar > 0.1 {
                let n_target = 0.02 + self.leaf_area() * LEAF_N_PER_M2 * 0.4;
                let short = (n_target - self.n_pool).max(0.0);
                let can = (0.003 + 0.003 * self.root_mass) * tf * self.water_status * self.nodule_growth;
                let fixed_n = short.min(can).min(self.root_sugar * 0.2 / NODULE_C_PER_N);
                let cost = fixed_n * NODULE_C_PER_N;
                self.root_sugar -= cost;
                rep.respiration += cost;
                self.n_pool += fixed_n;
                rep.n_got += fixed_n;
            }
        }

        // 3. Phloem: sugar flows from rich to poor along the stem, and between stem and roots.
        self.transport();

        // 3b. SingleTip dead-snag check: if our anchored host snag finally rotted away and fell
        // and no tip has bridged onto another anchor, slump unsupported upper segments down.
        if self.body.growth_form == GrowthForm::SingleTip {
            if let Some(hid) = self.anchored_host {
                let still_standing = anchors.iter().any(|a| a.id == hid);
                if !still_standing {
                    // Check if any living tip already reached another standing trunk anchor.
                    let alt = self.living().filter(|(_, p)| p.tip).find_map(|(_, p)| {
                        let top = p.top();
                        anchors.iter().find(|a| {
                            let dx = top.x - a.x;
                            let dz = top.z - a.z;
                            (dx * dx + dz * dz).sqrt() <= a.radius + 0.45 && a.height > top.y - self.origin.y
                        }).map(|a| a.id)
                    });
                    if let Some(new_id) = alt {
                        self.anchored_host = Some(new_id);
                    } else {
                        self.anchored_host = None;
                        for ph in self.phytomers.iter_mut().filter(|p| !p.dead) {
                            if ph.base.y - self.origin.y > 0.35 {
                                ph.dir.y = ph.dir.y.min(0.15);
                                let horiz = Vec3::new(ph.dir.x, 0.0, ph.dir.z);
                                if horiz.length_squared() < 1e-4 {
                                    ph.dir = Vec3::new(1.0, 0.1, 0.0).normalize();
                                } else {
                                    ph.dir = Vec3::new(ph.dir.x, ph.dir.y, ph.dir.z).normalize();
                                }
                            }
                        }
                    }
                }
            }
        }

        // 4. Growth.
        if tf > 0.05 && self.water_status > 0.35 {
            self.grow(tf * self.hardened_growth(), short_days, rng, field, anchors, &mut rep);
        }

        // 5. Roots grow from the stored sugar.
        let root_drive = (self.traits.root_share * 2.0 * self.root_priority).clamp(0.05, 1.5);
        // Functional balance: roots grow toward a size set by the leaf area they must supply,
        // the DNA's root share and the player's priority. A small floor stays as the winter store.
        // A far-foraging plant grows its roots further down into its stores.
        let target_root = 0.3 + self.leaf_area() * LEAF_COST_PER_M2 * root_drive * 0.8;
        let floor = (0.05 + self.leaf_area() * 0.3) * (1.0 - REACH_SPEND * self.reach_k());
        if tf > 0.05 && self.root_sugar > floor && !short_days && self.root_mass < target_root {
            let spend = ((self.root_sugar - floor) * 0.25 * tf).min((target_root - self.root_mass) * ROOT_COST * 0.1).max(0.0);
            if spend > 0.0 {
                self.root_sugar -= spend;
                self.root_mass += spend / ROOT_COST;
                rep.spent_growth += spend;
            }
        }
        // Fine root turnover (roots rest in cold soil).
        let turnover = if temp > 3.0 { self.root_mass * 0.002 } else { 0.0 };
        self.root_mass -= turnover;
        self.litter += turnover;

        // 5b. Self-pruning: in the growing season, a side branch that has carried no leaves for
        // three weeks is dropped (as real plants abandon shaded, bare limbs).
        if !short_days && temp > 6.0 {
            self.self_prune(&mut rep);
        }
        // 5c. Aphids feed on infested phytomers and spread along the stem.
        self.pests_step(temp, rng);

        // 5d. Emergency: in the growing season with no stored sugar and almost no leaves, the plant
        // burns part of its roots to push out new leaves instead of collapsing.
        if !short_days && temp > 5.0 && self.root_sugar < 0.05 && self.leaf_count() < 5 && self.root_mass > 0.2 {
            let burn = self.root_mass * 0.03;
            self.root_mass -= burn;
            self.root_sugar += burn * 0.7;
        }

        // 6. Starvation: a phytomer in debt draws on the roots; if they are empty too, it dies back.
        let mut debt = 0.0;
        for ph in self.phytomers.iter_mut().filter(|p| !p.dead) {
            if ph.sugar < 0.0 {
                debt -= ph.sugar;
                ph.sugar = 0.0;
            }
        }
        self.root_sugar -= debt;
        if self.root_sugar < 0.0 {
            // Bankrupt: the weakest branches are shed and the roots shrink.
            let deficit = -self.root_sugar;
            self.root_sugar = 0.0;
            self.root_mass = (self.root_mass - deficit * 0.2).max(0.0);
            self.shed_worst_branch(&mut rep);
        }
        self.age_phytomers();
        self.refresh_geometry();

        if self.root_mass < 0.01 || self.living().count() == 0 {
            self.alive = false;
        }
        self.report = rep;
    }

    fn transport(&mut self) {
        let n = self.phytomers.len();
        let density = self.traits.wood_density;
        let tissue = self.body.tissue;
        let stem_storage_mult = match tissue {
            VectorKind::Fibrous => 1.8,
            VectorKind::Succulent => 1.4,
            _ => 1.0,
        };
        // Pool sizes: concentration = sugar / size.
        let mut size: Vec<f32> = self
            .phytomers
            .iter()
            .map(|p| if p.dead { 1.0 } else { 0.02 + p.tissue_mass_c(density, tissue) * 0.3 * stem_storage_mult + p.leaf.as_ref().map(|l| l.area * 8.0).unwrap_or(0.0) })
            .collect();
        // Root node at index n. In autumn and in the dry season the roots become a strong sink:
        // sugar is stored for the rest.
        let store = (if self.rest != Rest::None { 5.0 } else { 1.0 }) * (0.4 + 1.2 * self.reserve) * (1.0 + MARGIN_SINK * self.margin_k());
        size.push((0.1 + self.root_mass * 0.8) * store);
        let mut sugar: Vec<f32> = self.phytomers.iter().map(|p| p.sugar.max(0.0)).collect();
        sugar.push(self.root_sugar.max(0.0));
        for _ in 0..10 {
            for i in 0..n {
                if self.phytomers[i].dead {
                    continue;
                }
                let j = self.phytomers[i].parent.unwrap_or(n);
                let r = self.phytomers[i].radius.max(R0);
                let cond = (0.35 * (r / R0).powi(2)).min(4.0);
                let ci = sugar[i] / size[i];
                let cj = sugar[j] / size[j];
                let mut flux = cond * (ci - cj) * size[i].min(size[j]) * 0.5;
                if flux > 0.0 {
                    flux = flux.min(sugar[i] * 0.5);
                } else {
                    flux = flux.max(-sugar[j] * 0.5);
                }
                sugar[i] -= flux;
                sugar[j] += flux;
            }
        }
        for i in 0..n {
            if self.phytomers[i].sugar >= 0.0 {
                self.phytomers[i].sugar = sugar[i];
            }
        }
        self.root_sugar = sugar[n] + self.root_sugar.min(0.0);
    }

    fn grow(&mut self, tf: f32, short_days: bool, rng: &mut impl Rng, field: &LightField, anchors: &[TrunkAnchor], rep: &mut DayReport) {
        let t = self.traits.clone();
        let density = t.wood_density;
        let tissue = self.body.tissue;
        let tissue_mult = tissue.wood_k_mult();
        let elong_mult = tissue.elongation_mult();
        let gform = self.body.growth_form;
        let max_h = self.body.max_height_m.max(0.25);
        let shoot_drive = ((2.0 - 2.0 * self.root_priority) * (1.375 - t.root_share)).clamp(0.2, 2.0);
        let n_now = self.phytomers.len();
        // Thrift: when the stored sugar is below half of what the coming rest needs, new shoots come slowly.
        let thrift = if self.root_sugar < self.thrift_line() { 0.35 } else { 1.0 };

        // Leaf expansion and internode elongation.
        for i in 0..n_now {
            let ph = &mut self.phytomers[i];
            if ph.dead {
                continue;
            }
            if ph.length < ph.target_len && !short_days {
                let add = ((ph.target_len - ph.length) * 0.3 * tf * elong_mult).max(0.0);
                let cost = std::f32::consts::PI * ph.radius * ph.radius * add * WOOD_C_PER_M3 * density * tissue_mult;
                if ph.sugar >= cost {
                    ph.sugar -= cost;
                    ph.length += add;
                    rep.spent_growth += cost;
                }
            }
            if let Some(l) = &mut ph.leaf {
                // Bitten-off and chewed parts do not grow back.
                let full = l.max_area * (1.0 - l.bitten - l.chewed).max(0.08);
                if l.area < full && l.health > 0.5 {
                    let add = (l.max_area * 0.14 * tf * self.water_status).min(full - l.area);
                    // Tough, long-lived leaves cost more carbon (higher LMA).
                    let life_cost = 0.85 + 0.3 * ((t.leaf_life - 90.0) / 310.0).clamp(0.0, 1.0);
                    let cost = add * LEAF_COST_PER_M2 * life_cost;
                    let ncost = add * LEAF_N_PER_M2;
                    if ph.sugar >= cost && add > 0.0 {
                        let n_frac = (self.n_pool / ncost.max(1e-9)).min(1.0);
                        ph.sugar -= cost;
                        self.n_pool -= ncost * n_frac;
                        // Leaf N is averaged over the expanded area.
                        l.n_rel = (l.n_rel * l.area + n_frac * add) / (l.area + add);
                        l.area += add;
                        rep.spent_growth += cost;
                    }
                }
            }
        }

        // Spring re-leafing: buds on the last few nodes of each shoot open new leaves.
        if !short_days {
            let n = self.phytomers.len();
            let mut dist = vec![u16::MAX; n];
            for i in (0..n).rev() {
                if self.phytomers[i].dead {
                    continue;
                }
                if self.phytomers[i].tip {
                    dist[i] = 0;
                }
                if let Some(p) = self.phytomers[i].parent {
                    dist[p] = dist[p].min(dist[i].saturating_add(1));
                }
            }
            let shade_line = self.best_leaf_light() * SHADE_SHED_SHARE;
            // Never on a frond already aging out of the crown.
            let crown = self.crown_cut();
            let leaf_cost = t.leaf_area * self.frond_scale() * 0.15 * LEAF_COST_PER_M2;
            let releaf_light: f32 = match gform {
                GrowthForm::Rosette => 0.04,
                GrowthForm::SingleTip => 0.08,
                _ if self.body.is_low() => 0.07,
                _ => 0.15,
            };
            for i in 0..n {
                let ph = &self.phytomers[i];
                // Rosettes regrow fronds directly from their basal crown after frost or drought,
                // rather than only at the last 4 segments near a tall growing tip.
                let tip_ok = gform == GrowthForm::Rosette || dist[i] <= 4;
                // Never where a leaf would at once be let go for shade.
                let past_crown = crown.as_ref().is_some_and(|(ids, oldest)| ids[i] < *oldest);
                if ph.dead || ph.leaf.is_some() || !tip_ok || past_crown || ph.light < releaf_light.max(shade_line) {
                    continue;
                }
                let cost = leaf_cost;
                if ph.sugar + self.root_sugar * 0.02 > cost && rng.random::<f32>() < 0.08 * tf {
                    let from_local = ph.sugar.min(cost);
                    self.phytomers[i].sugar -= from_local;
                    self.root_sugar -= cost - from_local;
                    self.attach_leaf(i, 0.15);
                    rep.spent_growth += cost;
                }
            }
        }

        // Secondary thickening: woody stems thicken continuously via the pipe model; fibrous
        // palms/bananas/tree ferns establish girth early without continuous cambium thickening.
        let thickens = self.body.tissue.thickens_secondarily();
        for i in 0..n_now {
            let ph = &mut self.phytomers[i];
            if ph.dead {
                continue;
            }
            let cap_r = if thickens { f32::MAX } else { (R0 * 3.2).max(0.008) };
            let target = (R0 * R0 + ph.area_above * 1.6e-4 * (1.2 - 0.4 * density)).sqrt().min(cap_r);
            if ph.radius < target && !short_days {
                let nr = (ph.radius + (target - ph.radius) * 0.08 * tf).min(target);
                let cost = std::f32::consts::PI * (nr * nr - ph.radius * ph.radius) * ph.length * WOOD_C_PER_M3 * density * tissue_mult;
                if ph.sugar > cost * 1.5 {
                    ph.sugar -= cost;
                    ph.radius = nr;
                    rep.spent_growth += cost;
                }
            }
        }

        // Apical meristems: lay down a new phytomer every plastochron, tapering near `max_height_m`.
        let mut births: Vec<(usize, bool)> = Vec::new(); // (parent, is_branch)
        let origin_y = self.origin.y;
        let frond_scale = self.frond_scale();
        for i in 0..n_now {
            let ph = &mut self.phytomers[i];
            if ph.dead || !ph.tip || short_days {
                continue;
            }
            let h_here = (ph.top().y - origin_y).max(0.0);
            // A palm at its full height keeps opening fronds (its crown turns over), it just stops
            // gaining height: see the short internodes in `spawn`.
            let crown_form = gform == GrowthForm::SingleCrown;
            if h_here >= max_h && ph.dir.y > 0.25 && gform != GrowthForm::SingleTip && !crown_form {
                continue;
            }
            let height_taper = if h_here > max_h * 0.85 {
                ((max_h - h_here) / (max_h * 0.15)).clamp(0.15, 1.0)
            } else {
                1.0
            };
            // A palm with big fronds opens them more slowly: the leaf area it adds a day stays the
            // same, and its internodes are longer to match (see `spawn`). (Slowing a rosette's
            // shoots the same way starved Alocasia and Calathea in 3-year runs, so they keep pace.)
            ph.tip_timer += 0.33 * tf * shoot_drive.min(1.5) * thrift * if crown_form { 1.0 / frond_scale } else { height_taper };
            if ph.tip_timer >= 1.0 && ph.length >= ph.target_len * 0.7 {
                let cost = self.new_cost();
                if self.phytomers[i].sugar >= cost.0 && self.n_pool >= cost.1 * 0.3 {
                    births.push((i, false));
                    self.phytomers[i].tip_timer = 0.0;
                    self.phytomers[i].starved = 0.0;
                } else {
                    self.phytomers[i].starved += 1.0;
                }
            }
        }

        // Precompute same-order nodes-to-tip in a single O(N) reverse pass.
        let mut axis_dist = vec![0usize; n_now];
        for i in (0..n_now).rev() {
            if self.phytomers[i].dead {
                continue;
            }
            if let Some(p) = self.phytomers[i].parent {
                if p < n_now && self.phytomers[p].order == self.phytomers[i].order {
                    axis_dist[p] = axis_dist[p].max((axis_dist[i] + 1).min(13));
                }
            }
        }

        // Axillary buds: wake by GrowthForm rule.
        let main_has_tip = self.living().any(|(_, p)| p.order == 0 && p.tip);
        for i in 0..n_now {
            let ph = &self.phytomers[i];
            if short_days || ph.dead || ph.axil != Bud::Dormant || ph.order >= MAX_ORDER || ph.age < 4.0 {
                continue;
            }
            match gform {
                GrowthForm::SingleCrown => {
                    // SingleCrown palms/bananas/tree ferns never wake side buds along the stem.
                    continue;
                }
                GrowthForm::SingleTip => {
                    // SingleTip vines keep side buds dormant automatically while the main tip lives,
                    // UNLESS the player explicitly woke this bud (`ph.woken`) to grow extra tips.
                    if main_has_tip && !ph.woken {
                        continue;
                    }
                }
                GrowthForm::Rosette => {
                    // Rosettes only sprout basal fronds near the crown, never high side limbs.
                    if ph.order > 0 || ph.base.y - origin_y > max_h * 0.5 + 0.15 {
                        continue;
                    }
                }
                GrowthForm::Branching => {}
            }
            let dist = axis_dist[i] as f32;
            let suppression = t.apical_dominance * (-dist / 4.0).exp();
            let mut p = t.branching * ph.light * (1.0 - suppression) * tf * shoot_drive * thrift;
            if ph.woken || (gform == GrowthForm::SingleTip && !main_has_tip) {
                p = 1.0;
            }
            let cost = self.new_cost();
            if rng.random::<f32>() < p && ph.sugar >= cost.0 * 1.2 {
                births.push((i, true));
            }
        }

        for (parent, branch) in births {
            if self.phytomers.len() >= MAX_PHYTOMERS {
                break;
            }
            self.spawn(parent, branch, field, anchors, rng);
            rep.new_phytomers += 1;
            let cost = self.new_cost();
            self.phytomers[parent].sugar -= cost.0;
            self.n_pool = (self.n_pool - cost.1).max(0.0);
            rep.spent_growth += cost.0;
        }
    }

    /// (carbon, nitrogen) cost of a new phytomer with a small leaf.
    fn new_cost(&self) -> (f32, f32) {
        let t = &self.traits;
        let stem = std::f32::consts::PI * R0 * R0 * t.internode_len * 0.3 * WOOD_C_PER_M3 * t.wood_density * self.body.tissue.wood_k_mult();
        // A new leaf starts at 15% of its full size (see `attach_leaf`).
        let leaf = t.leaf_area * self.frond_scale() * 0.15;
        (stem + leaf * LEAF_COST_PER_M2, leaf * LEAF_N_PER_M2)
    }

    fn spawn(&mut self, parent: usize, branch: bool, field: &LightField, anchors: &[TrunkAnchor], rng: &mut impl Rng) {
        let t = self.traits.clone();
        let p = self.phytomers[parent].clone();
        let top = p.top();
        let gform = self.body.growth_form;
        let (dir, order, azimuth) = if branch {
            // Branch leaves along the parent's leaf direction, at the DNA's branch angle.
            let out = Quat::from_axis_angle(p.dir, p.azimuth) * perpendicular(p.dir);
            let d = if gform == GrowthForm::Rosette {
                (Vec3::Y * 0.45 + out * 0.85).normalize()
            } else {
                (p.dir * t.branch_angle.cos() + out * t.branch_angle.sin()).normalize()
            };
            (d, p.order + 1, p.azimuth + std::f32::consts::FRAC_PI_2)
        } else if gform == GrowthForm::SingleTip {
            // Climbing vine: latch onto a nearby trunk anchor to climb vertically; otherwise
            // creep horizontally/low toward the nearest taller trunk anchor or best light.
            let h_here = (top.y - self.origin.y).max(0.0);
            let mut latched: Option<&TrunkAnchor> = None;
            let mut nearest_tall: Option<(&TrunkAnchor, f32)> = None;
            for a in anchors {
                if a.height <= h_here + 0.15 {
                    continue;
                }
                let dx = a.x - top.x;
                let dz = a.z - top.z;
                let dist = (dx * dx + dz * dz).sqrt();
                if dist <= a.radius + 0.45 {
                    if latched.is_none_or(|b| a.height > b.height) {
                        latched = Some(a);
                    }
                } else if dist < 6.0 && nearest_tall.is_none_or(|(_, bd)| dist < bd) {
                    nearest_tall = Some((a, dist));
                }
            }
            let d = if let Some(a) = latched {
                self.anchored_host = Some(a.id);
                let toward = Vec3::new(a.x - top.x, 0.0, a.z - top.z);
                let hug = if toward.length() > a.radius + 0.05 { toward.normalize() * 0.25 } else { Vec3::ZERO };
                let jitter = Vec3::new(rng.random_range(-0.06..0.06), 0.0, rng.random_range(-0.06..0.06));
                (Vec3::Y * 1.4 + hug + jitter).normalize()
            } else if let Some((a, _)) = nearest_tall {
                let toward = Vec3::new(a.x - top.x, 0.0, a.z - top.z).normalize_or_zero();
                let jitter = Vec3::new(rng.random_range(-0.08..0.08), 0.0, rng.random_range(-0.08..0.08));
                (toward * 1.2 + Vec3::Y * 0.15 + jitter).normalize()
            } else {
                let horiz = Vec3::new(p.dir.x, 0.0, p.dir.z).normalize_or_zero();
                let base_h = if horiz.length_squared() < 1e-4 { Vec3::X } else { horiz };
                let jitter = Vec3::new(rng.random_range(-0.18..0.18), 0.0, rng.random_range(-0.18..0.18));
                (base_h + Vec3::Y * 0.12 + jitter).normalize()
            };
            (d, p.order, p.azimuth + t.phyllotaxis)
        } else {
            // Phototropism: bend toward the best light; main axis also wants to stay upright.
            let probe = 0.15;
            let mut best = Vec3::ZERO;
            for d in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                let l = field.daily_light((top + d * probe + Vec3::Y * 0.05).to_array(), 0.1);
                best += d * l;
            }
            let up = if gform == GrowthForm::SingleCrown {
                2.4
            } else if p.order == 0 {
                1.4
            } else {
                0.5
            };
            let jitter = Vec3::new(rng.random_range(-0.08..0.08), 0.0, rng.random_range(-0.08..0.08));
            let d = (p.dir * 2.0 + Vec3::Y * up + best * 0.6 + jitter).normalize();
            (d, p.order, p.azimuth + t.phyllotaxis)
        };
        let shade = (1.0 - p.light).clamp(0.0, 1.0);
        let form_len = match gform {
            GrowthForm::Rosette => 0.35,
            GrowthForm::SingleCrown => 0.80,
            _ => 1.0,
        };
        let mut target_len = t.internode_len * form_len * (1.0 + 1.2 * t.shade_avoidance * shade) * if order > 0 { 0.85 } else { 1.0 };
        if gform == GrowthForm::SingleCrown {
            // A palm opens its big fronds more slowly (see `grow`), with longer internodes, so its
            // trunk rises as fast as before. Near its full height the new fronds sit ever closer
            // together: the crown keeps turning over while the trunk all but stops.
            target_len *= self.frond_scale();
            let max_h = self.body.max_height_m.max(0.25);
            let h = (top.y - self.origin.y).max(0.0);
            if h > max_h * 0.85 {
                target_len = (target_len * ((max_h - h) / (max_h * 0.15)).clamp(0.0, 1.0)).max(0.002);
            }
        }
        if branch {
            self.phytomers[parent].axil = Bud::Spent;
        } else {
            self.phytomers[parent].tip = false;
        }
        self.phytomers.push(Phytomer {
            parent: Some(parent),
            base: top,
            dir,
            length: target_len * 0.25,
            target_len,
            radius: R0,
            order,
            age: 0.0,
            sugar: 0.0,
            tip: true,
            tip_timer: 0.0,
            axil: Bud::Dormant,
            woken: false,
            leaf: None,
            azimuth,
            dead: false,
            resist: p.resist,
            area_above: 0.0,
            light: p.light,
            starved: 0.0,
            pests: 0.0,
            bare_days: 0.0,
            strain: 0.0,
            dead_frond: None,
        });
        let idx = self.phytomers.len() - 1;
        self.attach_leaf(idx, 0.15);
    }

    fn age_phytomers(&mut self) {
        for ph in self.phytomers.iter_mut().filter(|p| !p.dead) {
            ph.age += 1.0;
        }
    }

    /// When the plant cannot pay its upkeep, the branch whose leaves earn least is abandoned.
    fn shed_worst_branch(&mut self, rep: &mut DayReport) {
        let mut worst: Option<(usize, f32)> = None;
        for (i, ph) in self.living() {
            if ph.order == 0 || ph.parent.is_none() {
                continue;
            }
            let parent = ph.parent.unwrap();
            if self.phytomers[parent].order == ph.order {
                continue; // only branch roots (where a branch leaves its parent axis)
            }
            let score = self.subtree_balance(i);
            if worst.is_none_or(|w| score < w.1) {
                worst = Some((i, score));
            }
        }
        if let Some((i, _)) = worst {
            self.kill_subtree(i, rep);
        } else {
            // Unbranched forms (SingleCrown palms, SingleTip vines, young seedlings) have no
            // side branches: shed the oldest / lowest-earning individual leaf instead, never
            // touching the growing tip.
            let worst_leaf = self
                .living()
                .filter_map(|(i, ph)| ph.leaf.as_ref().map(|l| (i, l.balance - l.age * 1e-4)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i);
            if let Some(i) = worst_leaf {
                if let Some(l) = self.phytomers[i].leaf.take() {
                    self.litter += l.area * LEAF_COST_PER_M2;
                    rep.leaves_lost += 1;
                }
            }
        }
    }

    fn subtree_balance(&self, root: usize) -> f32 {
        let mut total = 0.0;
        let mut in_tree = vec![false; self.phytomers.len()];
        in_tree[root] = true;
        for i in root..self.phytomers.len() {
            if i != root {
                if let Some(p) = self.phytomers[i].parent {
                    in_tree[i] = in_tree[p];
                }
            }
            if in_tree[i] {
                total += self.phytomers[i].leaf.as_ref().map(|l| l.balance).unwrap_or(-0.01);
            }
        }
        total
    }

    pub fn kill_subtree(&mut self, root: usize, rep: &mut DayReport) {
        let mut in_tree = vec![false; self.phytomers.len()];
        in_tree[root] = true;
        for i in root..self.phytomers.len() {
            if i != root {
                if let Some(p) = self.phytomers[i].parent {
                    in_tree[i] = in_tree[p];
                }
            }
            if in_tree[i] && !self.phytomers[i].dead {
                let density = self.traits.wood_density;
                let tissue = self.body.tissue;
                let ph = &mut self.phytomers[i];
                ph.dead = true;
                self.litter += ph.tissue_mass_c(density, tissue);
                if let Some(l) = ph.leaf.take() {
                    self.litter += l.area * LEAF_COST_PER_M2;
                    rep.leaves_lost += 1;
                }
                ph.dead_frond = None;
            }
        }
        if let Some(p) = self.phytomers[root].parent {
            if self.phytomers[p].order == self.phytomers[root].order {
                self.phytomers[p].tip = true; // the axis can regrow from the cut
            }
        }
    }

    /// Universal growing-tip safety: returns `true` iff pruning the stem subtree at `root`
    /// is allowed without destroying the plant's last recoverable growing tip (at least one
    /// living active tip or wakeable axillary bud must remain after the cut).
    pub fn can_prune_stem(&self, root: usize) -> bool {
        if root == 0 || root >= self.phytomers.len() || self.phytomers[root].dead {
            return false;
        }
        let n = self.phytomers.len();
        let mut in_tree = vec![false; n];
        in_tree[root] = true;
        for i in root..n {
            if i != root {
                if let Some(p) = self.phytomers[i].parent {
                    in_tree[i] = in_tree[p];
                }
            }
        }
        let buds_can_wake = self.body.growth_form != GrowthForm::SingleCrown;
        let parent_revives = self.phytomers[root].parent.is_some_and(|p| {
            !self.phytomers[p].dead
                && self.phytomers[p].order == self.phytomers[root].order
                && self.body.growth_form != GrowthForm::SingleCrown
        });
        if parent_revives {
            return true;
        }
        for (i, ph) in self.living() {
            if in_tree[i] {
                continue;
            }
            if ph.tip {
                return true;
            }
            if buds_can_wake && ph.axil == Bud::Dormant && ph.order < MAX_ORDER {
                return true;
            }
        }
        false
    }

    /// Player action: prune a phytomer and everything above it.
    pub fn prune(&mut self, i: usize) -> bool {
        if !self.can_prune_stem(i) {
            return false;
        }
        let mut rep = DayReport::default();
        self.kill_subtree(i, &mut rep);
        // Pruning releases the buds just below the cut.
        if let Some(p) = self.phytomers[i].parent {
            self.phytomers[p].woken = true;
        }
        self.refresh_geometry();
        true
    }

    /// Player action: prune a single leaf (and its entire petiole) at node `i`, leaving the
    /// stem node and its axillary bud intact. Works on basal trunk leaves (`order == 0`),
    /// palm fronds (`SingleCrown`), and rosette fronds (`Rosette`).
    pub fn prune_leaf(&mut self, i: usize) -> bool {
        let Some(ph) = self.phytomers.get_mut(i) else { return false };
        if ph.dead {
            return false;
        }
        let Some(l) = ph.leaf.take() else {
            // A hanging dead frond is cut off (its litter was counted when it died).
            return ph.dead_frond.take().is_some();
        };
        self.litter += l.area * LEAF_COST_PER_M2;
        self.refresh_geometry();
        true
    }

    fn self_prune(&mut self, rep: &mut DayReport) {
        let n = self.phytomers.len();
        for i in 0..n {
            if self.phytomers[i].dead {
                continue;
            }
            let bare = self.phytomers[i].area_above <= 0.0;
            let ph = &mut self.phytomers[i];
            ph.bare_days = if bare { ph.bare_days + 1.0 } else { 0.0 };
        }
        // Only whole side branches, where a branch leaves its parent axis.
        let mut victims = Vec::new();
        for (i, ph) in self.living() {
            if ph.bare_days < 21.0 || ph.order == 0 {
                continue;
            }
            if let Some(p) = ph.parent {
                if self.phytomers[p].order != ph.order && self.phytomers[p].area_above > 0.0 {
                    victims.push(i);
                }
            }
        }
        for v in victims {
            if !self.phytomers[v].dead {
                self.kill_subtree(v, rep);
            }
        }
    }

    fn pests_step(&mut self, temp: f32, rng: &mut impl Rng) {
        self.pest_drain = 0.0;
        let defence = self.defence_now();
        let ants = self.ants_active();
        let n = self.phytomers.len();
        // Colonies feeding raise the defence (after today's feeding: the first bites hurt).
        if self.phytomers.iter().any(|p| !p.dead && p.pests > 0.0) {
            self.induced = (self.induced + INDUCE_BITE * 0.5).min(1.0);
            self.attacked = true;
        }
        let mut spread = Vec::new();
        for i in 0..n {
            let ph = &mut self.phytomers[i];
            if ph.dead || ph.pests <= 0.0 {
                ph.pests = 0.0;
                continue;
            }
            // Feeding: aphids tap the phloem, worst on sugary, nitrogen-rich young growth.
            let ant_cut = if ants { 0.30 } else { 1.0 };
            let take = (ph.sugar.max(0.0) * 0.15 * ph.pests).min(0.01 * ph.pests) * (1.0 - DEFENCE_FEEDING_CUT * defence) * ant_cut;
            ph.sugar -= take;
            self.pest_drain += take;
            // Ladybirds, cold, and patrolling ants clear them; they grow in warm weather.
            let ant_clear = if ants { 0.06 } else { 0.0 };
            let growth = if temp > 12.0 { 0.04 * (1.0 - DEFENCE_BREEDING_CUT * defence) * ant_cut } else { -0.05 };
            ph.pests = (ph.pests + growth - 0.025 - ant_clear).clamp(0.0, 1.0);
            // The leaf on a sucked shoot shows it: yellowing and curling build up while the colony
            // feeds and stay after it has gone.
            if let Some(l) = &mut ph.leaf {
                l.sapped = (l.sapped + 0.03 * ph.pests * ant_cut).min(1.0);
            }
            if ph.pests > 0.4 && rng.random::<f32>() < 0.15 {
                if let Some(p) = ph.parent {
                    spread.push(p);
                }
            }
        }
        for i in 0..n {
            if let Some(p) = self.phytomers[i].parent {
                if spread.contains(&p) && rng.random::<f32>() < 0.5 {
                    self.phytomers[i].pests = self.phytomers[i].pests.max(0.15);
                }
            }
        }
        for p in spread {
            self.phytomers[p].pests = self.phytomers[p].pests.max(0.15);
        }
        // Fairness cap: aphids never take more than a tenth of today's sugar.
        let cap = self.report.gross * 0.1 + 0.002;
        if self.pest_drain > cap {
            let refund = self.pest_drain - cap;
            self.root_sugar += refund;
            self.pest_drain = cap;
        }
    }

    /// Infest the youngest, richest growing tips (an aphid colony arrives).
    pub fn infest(&mut self, rng: &mut impl Rng, count: usize) -> usize {
        let mut tips: Vec<usize> = self.living().filter(|(_, p)| p.tip && p.leaf.is_some()).map(|(i, _)| i).collect();
        tips.sort_by(|a, b| {
            let na = self.phytomers[*a].leaf.as_ref().map(|l| l.n_rel).unwrap_or(0.0);
            let nb = self.phytomers[*b].leaf.as_ref().map(|l| l.n_rel).unwrap_or(0.0);
            nb.partial_cmp(&na).unwrap_or(std::cmp::Ordering::Equal)
        });
        let ant_settle = if self.ants_active() { 0.25 } else { 1.0 };
        let mut done = 0;
        for i in tips.into_iter().take(count * 2) {
            if rng.random::<f32>() < 0.6 * (1.0 - DEFENCE_SETTLE_CUT * self.defence_now()) * ant_settle && done < count {
                self.phytomers[i].pests = 0.5;
                done += 1;
            }
        }
        done
    }

    /// Snails and slugs graze the leaves within `reach` metres of the ground, never the last
    /// leaf and never more than a twentieth of the leaf area in a day. Defence puts them off. Returns
    /// the leaf area eaten, m2.
    pub fn graze(&mut self, strength: f32, reach: f32) -> f32 {
        if !self.alive || self.leaf_count() <= 1 {
            return 0.0;
        }
        let ground = self.origin.y;
        let put_off = (1.0 - 0.8 * self.defence_now()) * if self.ants_active() { 0.25 } else { 1.0 };
        // Ground-adapted low/rosette plants live permanently within snail reach; slightly lower
        // daily bite budget keeps snails dangerous without permanently erasing multi-year rosettes.
        let floor_adapt = if self.body.growth_form == GrowthForm::Rosette || self.body.is_low() { 0.65 } else { 1.0 };
        let budget = self.leaf_area() * 0.05 * put_off * floor_adapt;
        let bite = 0.15 * strength * put_off * floor_adapt;
        let mut eaten = 0.0;
        let mut left = self.leaf_count();
        for ph in self.phytomers.iter_mut().filter(|p| !p.dead) {
            let Some(l) = &mut ph.leaf else { continue };
            if l.pos.y - ground > reach || left <= 1 || eaten >= budget {
                continue;
            }
            let take = (l.max_area * bite).min(l.area).min(budget - eaten);
            l.area -= take;
            l.bitten = (l.bitten + take / l.max_area.max(1e-6)).min(0.92);
            eaten += take;
            // Bitten nearly away, the leaf falls: what is left of it is litter, not eaten, so the
            // snails never take more than their day's share.
            if l.area < l.max_area * 0.08 {
                self.litter += l.area * LEAF_COST_PER_M2;
                ph.leaf = None;
                left -= 1;
            }
        }
        // Being bitten raises the defence, for the next bites.
        if eaten > 0.0 {
            self.induced = (self.induced + INDUCE_BITE).min(1.0);
            self.attacked = true;
        }
        eaten
    }

    /// Where caterpillars feed: the leaves of the upper crown (above 45% of the plant's height,
    /// and at least 35 cm up), sunniest first. The animals are drawn on these same leaves.
    pub fn canopy_leaves(&self) -> Vec<usize> {
        let ground = self.origin.y;
        let low = (self.height() * 0.45).max(0.35);
        let mut out: Vec<usize> = self.living().filter(|(_, ph)| ph.leaf.as_ref().is_some_and(|l| l.pos.y - ground >= low)).map(|(i, _)| i).collect();
        let light = |i: &usize| self.phytomers[*i].leaf.as_ref().map(|l| l.light).unwrap_or(0.0);
        out.sort_by(|a, b| light(b).partial_cmp(&light(a)).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(b)));
        out
    }

    /// Caterpillars chew the leaves of the upper crown, sunniest first: never the last leaf and
    /// never more than 3% of the leaf area in a day. Defence and the Ant pact put them off, as
    /// they do snails. Returns the leaf area eaten, m2.
    pub fn graze_canopy(&mut self, strength: f32) -> f32 {
        if !self.alive || self.leaf_count() <= 1 {
            return 0.0;
        }
        let put_off = (1.0 - 0.8 * self.defence_now()) * if self.ants_active() { 0.25 } else { 1.0 };
        let budget = self.leaf_area() * 0.03 * put_off;
        let bite = 0.12 * strength * put_off;
        let mut eaten = 0.0;
        let mut left = self.leaf_count();
        for i in self.canopy_leaves() {
            if left <= 1 || eaten >= budget {
                break;
            }
            let ph = &mut self.phytomers[i];
            let Some(l) = &mut ph.leaf else { continue };
            let room = (CATERPILLARS_MOVE_ON - l.bitten - l.chewed).max(0.0) * l.max_area;
            let take = (l.max_area * bite).min(l.area).min(budget - eaten).min(room);
            if take <= 0.0 {
                continue;
            }
            l.area -= take;
            l.chewed += take / l.max_area.max(1e-6);
            eaten += take;
            // Eaten down to the midrib, the leaf withers and falls: what is left of it is litter,
            // not eaten, so the caterpillars never take more than their day's share.
            if l.area < l.max_area * 0.15 {
                self.litter += l.area * LEAF_COST_PER_M2;
                ph.leaf = None;
                left -= 1;
            }
        }
        if eaten > 0.0 {
            self.induced = (self.induced + INDUCE_BITE).min(1.0);
            self.attacked = true;
        }
        eaten
    }

    /// Whether mercenary ants are currently patrolling the plant (nectaries open, stores above
    /// empty, and not dormant/resting).
    pub fn ants_active(&self) -> bool {
        self.ant_pact && self.root_sugar > 0.05 && self.rest == Rest::None
    }

    /// Whether carnivorous pitcher/dew traps are actively secreting nectar and digesting prey today.
    pub fn traps_active(&self) -> bool {
        self.body.nutrients.carnivorous && self.root_sugar > 0.04 && self.water_status > 0.30 && self.rest == Rest::None
    }

    /// Emergency abscission: intentionally drop up to 30% of living leaves (never the last leaf),
    /// prioritizing aphid-infested, shaded, and oldest leaves. Reclaims 45% of their nitrogen and
    /// 20% of their carbon, immediately lowering water demand and knocking back pests.
    pub fn emergency_shed(&mut self) -> usize {
        let count = self.leaf_count();
        if !self.alive || count <= 1 {
            return 0;
        }
        let target = ((count as f32 * 0.30).ceil() as usize).clamp(1, count - 1);
        let mut ranked: Vec<(usize, bool, f32)> = self
            .phytomers
            .iter()
            .enumerate()
            .filter_map(|(i, ph)| {
                if ph.dead {
                    return None;
                }
                let l = ph.leaf.as_ref()?;
                let infested = ph.pests > 0.05;
                let score = l.balance - l.light * 0.02 - l.age * 0.0005;
                Some((i, infested, score))
            })
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal)));
        let mut dropped = 0;
        for (i, _, _) in ranked.into_iter().take(target) {
            if let Some(l) = self.phytomers[i].leaf.take() {
                self.n_pool += l.area * LEAF_N_PER_M2 * l.n_rel * 0.45;
                self.root_sugar += l.area * LEAF_COST_PER_M2 * 0.20;
                self.litter += l.area * LEAF_COST_PER_M2 * 0.80;
                self.phytomers[i].pests *= 0.30;
                dropped += 1;
            }
        }
        if dropped > 0 {
            self.refresh_geometry();
        }
        dropped
    }

    pub fn infested(&self) -> usize {
        self.living().filter(|(_, p)| p.pests > 0.05).count()
    }

    /// A windstorm. Long, heavy limbs on thin stems are the ones that snap; thick stems hold.
    /// Fairness caps: never the base, never the last recoverable growing tip, never more than 15%
    /// of the plant. `SingleCrown` palms shed mature fronds instead of snapping the apical crown.
    pub fn storm(&mut self, strength: f32, rng: &mut impl Rng) -> usize {
        if self.body.growth_form == GrowthForm::SingleCrown {
            // The wind tears off the dead fronds hanging below the crown first.
            for ph in self.phytomers.iter_mut() {
                ph.dead_frond = None;
            }
            // Flexible palms shed oldest mature fronds under wind load without harming the apex.
            let mut fronds: Vec<(usize, f32)> = self
                .living()
                .filter_map(|(i, ph)| ph.leaf.as_ref().map(|l| (i, l.age)))
                .collect();
            fronds.sort_by(|a, b| b.1.total_cmp(&a.1));
            let cap = ((fronds.len() as f32 * 0.25) as usize).max(1).min(fronds.len().saturating_sub(1));
            let mut shed = 0;
            for (i, _) in fronds.into_iter().take(cap) {
                if rng.random::<f32>() < (strength * 0.45).min(0.8) {
                    if let Some(l) = self.phytomers[i].leaf.take() {
                        self.litter += l.area * LEAF_COST_PER_M2;
                        shed += 1;
                    }
                }
            }
            self.refresh_geometry();
            return shed;
        }
        let living = self.living().count();
        let cap = (living as f32 * 0.15) as usize;
        let mut candidates: Vec<(usize, f32)> = Vec::new();
        let height = self.height();
        for (i, _) in self.living() {
            // Only at joints where a branch leaves its axis, or the top of the main axis.
            if !self.storm_joint(i, height) {
                continue;
            }
            candidates.push((i, self.branch_storm_risk(i, strength)));
        }
        candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut rep = DayReport::default();
        let mut broken = 0;
        let before = living;
        for (i, risk) in candidates {
            if self.phytomers[i].dead || !self.can_prune_stem(i) {
                continue;
            }
            if rng.random::<f32>() < risk {
                self.kill_subtree(i, &mut rep);
                broken += 1;
                if before - self.living().count() >= cap.max(1) {
                    break;
                }
            }
        }
        self.refresh_geometry();
        broken
    }

    /// Sugar the plant will need to get through winter dormancy (rough estimate), g C.
    pub fn winter_need(&self) -> f32 {
        self.winter_need_for(self.drops_leaves_for_rest())
    }

    fn winter_need_for(&self, drops: bool) -> f32 {
        let density = self.traits.wood_density;
        let tissue = self.body.tissue;
        let stems: f32 = self.living().map(|(_, p)| p.tissue_mass_c(density, tissue) * 0.25).sum();
        // ~150 days at about a fifth of summer upkeep, plus a spring flush.
        150.0 * (stems * 0.003 * 0.25 * 0.3 + self.root_mass * 0.012 * 0.5 * 0.3) + 0.5 + self.living().count() as f32 * 0.004 + self.kept_leaf_need(drops, 150.0, 0.1)
    }

    /// Extra sugar kept leaves cost through a rest of `days`, at `scale` of their summer upkeep
    /// (net of what they still earn). Zero when the plant drops its leaves for the rest.
    fn kept_leaf_need(&self, drops: bool, days: f32, scale: f32) -> f32 {
        if drops {
            return 0.0;
        }
        days * self.leaf_area() * LEAF_COST_PER_M2 * 0.018 * scale
    }

    /// Sugar the plant will need to get through a dry season of `days` at rest (rough estimate),
    /// g C. It is warm, so stems and roots keep breathing much faster than in winter, even slowed.
    pub fn aestivation_need(&self, days: f32) -> f32 {
        self.aestivation_need_for(days, self.drops_leaves_for_rest())
    }

    fn aestivation_need_for(&self, days: f32, drops: bool) -> f32 {
        let density = self.traits.wood_density;
        let tissue = self.body.tissue;
        let stems: f32 = self.living().map(|(_, p)| p.tissue_mass_c(density, tissue) * 0.25).sum();
        // About 27 C: upkeep 1.6x that at 20 C, slowed by aestivation.
        let warm = respiration(1.0, 27.0, 1.0) * AESTIVATION_SLOWDOWN;
        days * warm * (stems * 0.003 * 0.5 + self.root_mass * 0.012) * 0.5 + 0.5 + self.living().count() as f32 * 0.004 + self.kept_leaf_need(drops, days, 0.3 * warm)
    }

    /// Sugar needed for the coming rest of this plant's biome: the winter or the dry season,
    /// with the leaves dropped or kept as the rest plan says.
    pub fn rest_need(&self) -> f32 {
        self.rest_need_for(self.drops_leaves_for_rest())
    }

    /// Sugar the coming rest would need if the plant dropped its leaves (`drops`) or kept them.
    pub fn rest_need_for(&self, drops: bool) -> f32 {
        match self.season_rest.kind {
            Rest::Dry => self.aestivation_need_for(self.season_rest.days, drops),
            _ => self.winter_need_for(drops),
        }
    }

    /// Player action: wake or pinch a dormant axillary bud. Blocked on `SingleCrown` forms whose
    /// side buds never wake along the trunk.
    pub fn toggle_bud(&mut self, i: usize) -> Option<&'static str> {
        if !self.can_toggle_bud() {
            return None;
        }
        let ph = self.phytomers.get_mut(i)?;
        if ph.dead {
            return None;
        }
        match ph.axil {
            Bud::Dormant if !ph.woken => {
                ph.woken = true;
                Some("Bud woken: it will grow as soon as sugar allows.")
            }
            Bud::Dormant => {
                ph.woken = false;
                ph.axil = Bud::Pinched;
                Some("Bud pinched: it will stay dormant.")
            }
            Bud::Pinched => {
                ph.axil = Bud::Dormant;
                Some("Bud released.")
            }
            Bud::Spent => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::light::LightField;
    use rand::SeedableRng;

    #[test]
    fn seedling_grows_in_sun() {
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(7);
        let mut p = Plant::new(Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), Vec3::ZERO);
        let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
        let soil = Soil::generate(16, 16, 0.5, 1);
        for _ in 0..60 {
            field.clear();
            p.refresh_geometry();
            p.deposit_leaves(&mut field);
            p.update_light(&field);
            p.compute_demand(&soil, 1.0, 20.0);
            let w = p.water_demand;
            let n = p.n_demand;
            p.step(w, n, 35.0, 20.0, 15.0, Rest::None, &mut rng, &field);
        }
        assert!(p.alive);
        assert!(p.living().count() > 5, "phytomers {}", p.living().count());
        assert!(p.height() > 0.1, "height {}", p.height());
    }

    #[test]
    fn seedling_in_darkness_starves() {
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(7);
        let mut p = Plant::new(Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), Vec3::ZERO);
        let field = LightField::new(16, 16, 0.5, 24, 0.25);
        let soil = Soil::generate(16, 16, 0.5, 1);
        for _ in 0..400 {
            p.refresh_geometry();
            p.update_light(&field);
            p.compute_demand(&soil, 1.0, 20.0);
            let w = p.water_demand;
            let n = p.n_demand;
            p.step(w, n, 0.0, 20.0, 15.0, Rest::None, &mut rng, &field);
        }
        assert!(!p.alive || p.leaf_count() == 0);
    }

    /// A plant grown `days` in mild sun, alone.
    fn grown(days: u32) -> (Plant, LightField, Soil, rand_chacha::ChaCha8Rng) {
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(7);
        let mut p = Plant::new(Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), Vec3::ZERO);
        let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
        let soil = Soil::generate(16, 16, 0.5, 1);
        for _ in 0..days {
            day(&mut p, &mut field, &soil, &mut rng, 20.0, 15.0, Rest::None);
        }
        (p, field, soil, rng)
    }

    fn day(p: &mut Plant, field: &mut LightField, soil: &Soil, rng: &mut rand_chacha::ChaCha8Rng, temp: f32, temp_min: f32, rest: Rest) {
        field.clear();
        p.refresh_geometry();
        p.deposit_leaves(field);
        p.update_light(field);
        p.compute_demand(soil, 1.0, temp);
        let (w, n) = (p.water_demand, p.n_demand);
        p.step(w, n, 35.0, temp, temp_min, rest, rng, field);
    }

    #[test]
    fn cool_days_harden_and_warm_days_undo_it() {
        let (mut p, mut field, soil, mut rng) = grown(20);
        assert_eq!(p.hardiness, 0.0, "warm growing days de-harden");
        for _ in 0..30 {
            day(&mut p, &mut field, &soil, &mut rng, 3.0, 0.0, Rest::Cold);
        }
        assert_eq!(p.hardiness, 1.0);
        for _ in 0..30 {
            day(&mut p, &mut field, &soil, &mut rng, 20.0, 12.0, Rest::None);
        }
        assert_eq!(p.hardiness, 0.0);
    }

    #[test]
    fn late_frost_nips_tender_leaves_but_hardened_leaves_hold() {
        let (p, field, soil, rng) = grown(70);
        let young = p.living().filter_map(|(_, x)| x.leaf.as_ref()).filter(|l| l.age < TENDER_LEAF_DAYS).count();
        let old = p.leaf_count() - young;
        assert!(young > 0 && old > 0, "young {young} old {old}");
        // The same plant on a -5 C night: once soft from warm days, once fully hardened.
        let night = |hardiness: f32| {
            let (mut p, mut field, mut rng) = (p.clone(), field.clone(), rng.clone());
            p.hardiness = hardiness;
            day(&mut p, &mut field, &soil, &mut rng, 6.0, -5.0, Rest::None);
            p
        };
        let soft = night(0.0);
        let hard = night(1.0);
        assert!(soft.report.frost_tender > 0, "tender leaves nipped");
        assert_eq!(soft.report.frost_damaged as usize, young + old, "soft adult leaves freeze too");
        assert_eq!(hard.report.frost_damaged, hard.report.frost_tender, "hardened adult leaves hold");
        assert!(hard.report.frost_tender > 0, "young leaves stay tender even on a hardened plant");
        // Tender leaves take the sharpest harm.
        // (Ages were counted up before the frost, so tender now means younger than the limit.)
        let worst_young = soft.living().filter_map(|(_, x)| x.leaf.as_ref()).filter(|l| l.age < TENDER_LEAF_DAYS).map(|l| l.health).fold(1.0, f32::min);
        let worst_old = soft.living().filter_map(|(_, x)| x.leaf.as_ref()).filter(|l| l.age >= TENDER_LEAF_DAYS).map(|l| l.health).fold(1.0, f32::min);
        assert!(soft.report.frost_lost > 0 || worst_young < worst_old, "young {worst_young} old {worst_old}");
        // A mild night harms nothing.
        let mut calm = p.clone();
        let (mut f2, mut r2) = (field.clone(), rng.clone());
        day(&mut calm, &mut f2, &soil, &mut r2, 12.0, 4.0, Rest::None);
        assert_eq!(calm.report.frost_damaged, 0);
    }

    #[test]
    fn rest_plan_drop_sheds_and_keep_holds() {
        let (p, field, soil, rng) = grown(60);
        let leaves = p.leaf_count();
        assert!(leaves > 4);
        let rest = |plan: RestPlan, kind: Rest, temp: f32| {
            let (mut p, mut field, mut rng) = (p.clone(), field.clone(), rng.clone());
            p.rest_plan = plan;
            p.root_sugar += 50.0;
            let sugar = p.root_sugar;
            for _ in 0..40 {
                day(&mut p, &mut field, &soil, &mut rng, temp, temp - 5.0, kind);
            }
            (p.leaf_count(), p.root_sugar - sugar, p)
        };
        for (kind, temp) in [(Rest::Cold, 8.0), (Rest::Dry, 27.0)] {
            let (dropped, _, pd) = rest(RestPlan::Drop, kind, temp);
            let (kept, _, pk) = rest(RestPlan::Keep, kind, temp);
            assert!(pd.alive && pk.alive);
            assert!(dropped * 4 <= leaves, "{kind:?}: drop leaves {dropped} of {leaves}");
            assert!(kept > dropped * 2 && kept * 2 > leaves, "{kind:?}: kept {kept} vs dropped {dropped} of {leaves}");
        }
        // The plan cycles, and keeping leaves needs more stored sugar than dropping them.
        let mut q = p.clone();
        assert_eq!(q.rest_plan_label(), "Auto");
        q.cycle_rest_plan();
        assert_eq!((q.rest_plan, q.rest_plan_label(), q.drops_leaves_for_rest()), (RestPlan::Drop, "Drop", true));
        q.cycle_rest_plan();
        assert_eq!((q.rest_plan, q.rest_plan_label(), q.drops_leaves_for_rest()), (RestPlan::Keep, "Keep", false));
        q.cycle_rest_plan();
        assert_eq!(q.rest_plan, RestPlan::Auto);
        for kind in [Rest::Cold, Rest::Dry] {
            q.season_rest = SeasonRest { kind, days: 90.0 };
            assert!(q.rest_need_for(false) > q.rest_need_for(true), "{kind:?}");
        }
    }

    #[test]
    fn subtree_stats_and_storm_risk_make_sense() {
        let (mut p, _, _, _) = grown(80);
        let all = p.subtree_stats(0);
        assert_eq!(all.nodes, p.living().count());
        assert_eq!(all.leaves, p.leaf_count());
        assert!(all.net_daily.is_finite());
        assert_eq!(all.storm_risk, 0.0, "the base cannot snap in a storm");
        // A side branch: part of the plant, with a storm risk that thicker wood lowers.
        let height = p.height();
        let branch = p.living().map(|(i, _)| i).filter(|&i| p.storm_joint(i, height)).max_by(|a, b| p.branch_storm_risk(*a, 1.0).partial_cmp(&p.branch_storm_risk(*b, 1.0)).unwrap());
        let b = branch.expect("a storm joint");
        let s = p.subtree_stats(b);
        assert!(s.nodes >= 1 && s.nodes < all.nodes);
        assert!((0.0..=0.9).contains(&s.storm_risk) && s.storm_risk > 0.0);
        assert_eq!(p.branch_storm_risk(b, 0.0), 0.0);
        assert!(p.branch_storm_risk(b, 2.0) >= p.branch_storm_risk(b, 1.0));
        assert!(p.phytomers[b].strain > 0.0, "strain at a storm joint");
        assert_eq!(p.phytomers[0].strain, 0.0, "never the base");
        for ph in &p.phytomers {
            assert!((0.0..=1.0).contains(&ph.strain));
        }
        let before = p.branch_storm_risk(b, 1.0);
        p.phytomers[b].radius *= 2.0;
        assert!(p.branch_storm_risk(b, 1.0) < before, "thicker stems hold");
        assert_eq!(p.subtree_stats(9999).nodes, 0);
    }

    #[test]
    fn defence_blunts_aphids_and_costs_upkeep() {
        let (p, mut field, soil, rng) = grown(80);
        let run = |defence: f32| {
            let mut q = p.clone();
            let mut r = rng.clone();
            q.defence = defence;
            let tips: Vec<usize> = q.living().filter(|(_, ph)| ph.tip && ph.leaf.is_some()).map(|(i, _)| i).collect();
            for &i in &tips {
                q.phytomers[i].pests = 0.5;
            }
            let mut drained = 0.0;
            let mut f = LightField::new(16, 16, 0.5, 24, 0.25);
            for _ in 0..12 {
                day(&mut q, &mut f, &soil, &mut r, 20.0, 15.0, Rest::None);
                drained += q.pest_drain;
            }
            let pests: f32 = q.living().map(|(_, ph)| ph.pests).sum();
            (pests, drained, q.report.respiration / q.report.gross.max(1e-6))
        };
        let _ = &mut field;
        let (p0, d0, r0) = run(0.0);
        let (p1, d1, r1) = run(0.9);
        assert!(p1 < p0, "colonies {p1} with defence against {p0} without");
        assert!(d1 < d0, "sugar taken {d1} against {d0}");
        assert!(r1 > r0, "upkeep share {r1} against {r0}");
        // Nothing to defend against, nothing wasted when it is off: a plant that never touches it is unchanged.
        let mut q = p.clone();
        let mut f = LightField::new(16, 16, 0.5, 24, 0.25);
        let mut r = rng.clone();
        day(&mut q, &mut f, &soil, &mut r, 20.0, 15.0, Rest::None);
        assert_eq!(q.defence, 0.0);
    }

    #[test]
    fn reserve_sends_sugar_to_the_roots() {
        let (p, _, soil, rng) = grown(60);
        let run = |reserve: f32| {
            let mut q = p.clone();
            let mut r = rng.clone();
            q.reserve = reserve;
            let mut f = LightField::new(16, 16, 0.5, 24, 0.25);
            for _ in 0..30 {
                day(&mut q, &mut f, &soil, &mut r, 20.0, 15.0, Rest::None);
            }
            q.root_sugar
        };
        let (low, high) = (run(0.1), run(0.9));
        assert!(high > low, "stored {high} g with a high reserve against {low} g with a low one");
    }

    #[test]
    fn grazers_eat_low_leaves_and_defence_puts_them_off() {
        let (p, _, _, _) = grown(45);
        assert!(p.leaf_count() > 3);
        let eat = |defence: f32, reach: f32| {
            let mut q = p.clone();
            q.defence = defence;
            let before = q.leaf_area();
            let e = q.graze(2.0, reach);
            (e, before - q.leaf_area(), q.leaf_count())
        };
        let (e0, lost0, n0) = eat(0.0, 9.0);
        let (e1, _, _) = eat(1.0, 9.0);
        assert!(e0 > 0.0 && (e0 - lost0).abs() < 1e-4 * lost0.max(1.0) + 1e-4 || e0 >= lost0 - 1e-5, "ate {e0}, lost {lost0}");
        assert!(e1 < e0 * 0.5, "defence: {e1} against {e0}");
        assert!(e0 <= p.leaf_area() * 0.05 + 1e-5, "never more than a twentieth in a day");
        assert!(n0 >= 1);
        let (none, _, _) = eat(0.0, -1.0);
        assert_eq!(none, 0.0, "leaves above their reach are safe");
        // Never the last leaf.
        let mut q = p.clone();
        for ph in q.phytomers.iter_mut().skip(1) {
            ph.leaf = None;
        }
        assert_eq!(q.leaf_count(), 1);
        assert_eq!(q.graze(2.5, 9.0), 0.0);
    }

    #[test]
    fn bites_and_aphid_damage_stay_on_the_leaves() {
        let (p, _, _, mut rng) = grown(45);
        // Snails: the bitten share is remembered and the eaten part does not grow back.
        let mut q = p.clone();
        for _ in 0..6 {
            q.graze(2.0, 9.0);
        }
        let bitten: Vec<f32> = q.phytomers.iter().filter_map(|ph| ph.leaf.as_ref()).map(|l| l.bitten).collect();
        assert!(bitten.iter().any(|b| *b > 0.05), "some leaf shows bites: {bitten:?}");
        assert!(bitten.iter().all(|b| *b <= 0.92));
        for ph in q.phytomers.iter().filter(|ph| !ph.dead) {
            if let Some(l) = &ph.leaf {
                assert!(l.area <= l.max_area * (1.0 - l.bitten) + 1e-5, "eaten part regrew: {} of {} bitten {}", l.area, l.max_area, l.bitten);
            }
        }
        // Aphids: the leaf on a sucked shoot yellows over the days the colony feeds.
        let mut a = p.clone();
        let tips: Vec<usize> = a.living().filter(|(_, ph)| ph.leaf.is_some()).map(|(i, _)| i).take(3).collect();
        assert!(!tips.is_empty());
        for i in tips {
            a.phytomers[i].pests = 0.6;
        }
        for _ in 0..10 {
            a.pests_step(22.0, &mut rng);
        }
        let sapped = a.phytomers.iter().filter(|ph| ph.pests > 0.0).filter_map(|ph| ph.leaf.as_ref()).map(|l| l.sapped).fold(0.0f32, f32::max);
        assert!(sapped > 0.1, "sucked leaves show it: {sapped}");
        assert!(p.phytomers.iter().filter_map(|ph| ph.leaf.as_ref()).all(|l| l.bitten == 0.0 && l.sapped == 0.0), "an untouched plant shows no damage");
    }

    #[test]
    fn ant_pact_cuts_grazers_and_aphids_for_nectar() {
        let (p, _, soil, rng) = grown(55);
        assert!(p.leaf_count() > 4);
        // Snails: ant pact cuts grazing damage sharply.
        let (mut no_ants, mut with_ants) = (p.clone(), p.clone());
        with_ants.ant_pact = true;
        let e0 = no_ants.graze(2.0, 9.0);
        let e1 = with_ants.graze(2.0, 9.0);
        assert!(e1 < e0 * 0.4, "ant pact vs snails: {e1} against {e0}");

        // Aphids & nectar cost: ants clear aphids faster and pay daily nectar from root_sugar.
        let (mut a0, mut a1) = (p.clone(), p.clone());
        a1.ant_pact = true;
        for ph in a0.phytomers.iter_mut().take(4) { ph.pests = 0.6; }
        for ph in a1.phytomers.iter_mut().take(4) { ph.pests = 0.6; }
        let (mut r0, mut r1) = (rng.clone(), rng);
        let mut f = LightField::new(16, 16, 0.5, 24, 0.25);
        let (mut resp0, mut resp1) = (0.0, 0.0);
        for _ in 0..8 {
            day(&mut a0, &mut f, &soil, &mut r0, 22.0, 16.0, Rest::None);
            day(&mut a1, &mut f, &soil, &mut r1, 22.0, 16.0, Rest::None);
            resp0 += a0.report.respiration;
            resp1 += a1.report.respiration;
        }
        assert!(a1.infested() < a0.infested() || a1.pest_drain < a0.pest_drain,
            "ants suppress aphids: infested {} vs {}, drain {} vs {}", a1.infested(), a0.infested(), a1.pest_drain, a0.pest_drain);
        assert!(resp1 > resp0, "nectar costs sugar: {resp1} against {resp0}");
    }

    #[test]
    fn emergency_shed_drops_infested_and_shaded_leaves_and_reclaims_nitrogen() {
        let (mut p, _, soil, _) = grown(60);
        let before_leaves = p.leaf_count();
        assert!(before_leaves >= 6);
        // Infest one specific leaf node and mark it as highest priority.
        let target_node = p.living().find(|(_, ph)| ph.leaf.is_some()).unwrap().0;
        p.phytomers[target_node].pests = 0.8;
        p.compute_demand(&soil, 1.5, 25.0);
        let before_demand = p.water_demand;
        let before_n = p.n_pool;
        let before_sugar = p.root_sugar;

        let dropped = p.emergency_shed();
        assert!(dropped >= 2 && dropped < before_leaves);
        assert!(p.phytomers[target_node].leaf.is_none(), "infested leaf is shed first");
        assert!(p.phytomers[target_node].pests < 0.3, "shedding knocks back pests on that shoot");
        assert!(p.n_pool > before_n, "reclaims nitrogen");
        assert!(p.root_sugar > before_sugar, "reclaims carbon");
        p.compute_demand(&soil, 1.5, 25.0);
        assert!(p.water_demand < before_demand, "water demand drops immediately: {} vs {}", p.water_demand, before_demand);

        // Never drops the last leaf.
        while p.leaf_count() > 1 {
            assert!(p.emergency_shed() > 0);
        }
        assert_eq!(p.leaf_count(), 1);
        assert_eq!(p.emergency_shed(), 0);
    }

    #[test]
    fn caterpillars_chew_the_upper_crown_and_defence_puts_them_off() {
        let (p, _, _, _) = grown(160);
        assert!(p.leaf_count() > 3);
        let high = p.canopy_leaves();
        assert!(!high.is_empty());
        let eat = |defence: f32| {
            let mut q = p.clone();
            q.defence = defence;
            q.induced = 0.0;
            let e = q.graze_canopy(2.0);
            (e, q)
        };
        let (e0, q0) = eat(0.0);
        assert!(e0 > 0.0 && e0 <= p.leaf_area() * 0.03 + 1e-6, "ate {e0} of {}", p.leaf_area());
        // Only high leaves were chewed, and the chewing stays on the leaf.
        for (i, ph) in q0.living() {
            if let Some(l) = &ph.leaf {
                assert!(l.chewed == 0.0 || high.contains(&i), "low leaf {i} chewed");
            }
        }
        assert!(q0.living().any(|(_, ph)| ph.leaf.as_ref().is_some_and(|l| l.chewed > 0.0)));
        let (e1, _) = eat(1.0);
        assert!(e1 < e0 * 0.6, "defence: {e1} against {e0}");
    }

    #[test]
    fn only_nitrogen_fixers_keep_nodules_and_a_fed_plant_lets_them_idle() {
        let (p, _, soil, mut rng) = grown(50);
        let f = LightField::new(16, 16, 0.5, 24, 0.25);
        let day = |q: &mut Plant, n: f32, rng: &mut rand_chacha::ChaCha8Rng| {
            q.refresh_geometry();
            q.update_light(&f);
            q.compute_demand(&soil, 1.0, 24.0);
            q.step(q.water_demand, n, 35.0, 24.0, 18.0, Rest::None, rng, &f);
        };
        // A species that does not fix nitrogen cannot keep nodules.
        let mut not_fixer = p.clone();
        not_fixer.nodules = true;
        day(&mut not_fixer, 0.0, &mut rng);
        assert!(!not_fixer.nodules && not_fixer.nodule_growth == 0.0);
        // A fixer: nodules grow over weeks, and fix nothing while the soil already feeds it.
        let mut fed = p.clone();
        fed.body.nutrients.fixes_nitrogen = true;
        fed.nodules = true;
        for _ in 0..30 {
            day(&mut fed, 1.0, &mut rng);
        }
        assert!(fed.nodule_growth > 0.99, "nodules grown: {}", fed.nodule_growth);
        assert_eq!(fed.report.n_got, 1.0, "well fed: the nodules idle");
    }

    #[test]
    fn root_nodules_fix_nitrogen_from_air_for_sugar() {
        let (p, _, soil, rng) = grown(50);
        let (mut plain, mut nod) = (p.clone(), p.clone());
        nod.body.nutrients.fixes_nitrogen = true;
        nod.nodules = true;
        let (mut r0, mut r1) = (rng.clone(), rng);
        let f = LightField::new(16, 16, 0.5, 24, 0.25);
        // Zero soil nitrogen: only the nodulated plant gains nitrogen.
        for _ in 0..5 {
            plain.refresh_geometry();
            plain.update_light(&f);
            plain.compute_demand(&soil, 1.0, 24.0);
            plain.step(plain.water_demand, 0.0, 35.0, 24.0, 18.0, Rest::None, &mut r0, &f);

            nod.refresh_geometry();
            nod.update_light(&f);
            nod.compute_demand(&soil, 1.0, 24.0);
            nod.step(nod.water_demand, 0.0, 35.0, 24.0, 18.0, Rest::None, &mut r1, &f);
        }
        assert!(nod.report.n_got > 0.0 && plain.report.n_got == 0.0, "nodules fixed N: {} vs {}", nod.report.n_got, plain.report.n_got);
        assert!(nod.n_pool > plain.n_pool, "nodules kept higher N pool: {} vs {}", nod.n_pool, plain.n_pool);
        assert!(nod.report.respiration > plain.report.respiration, "nodules cost sugar: {} vs {}", nod.report.respiration, plain.report.respiration);
    }

    #[test]
    fn overloaded_thin_side_branch_buckles_while_thick_branch_holds() {
        let (mut p, _, _, _) = grown(60);
        // Add a critically overloaded thin side branch (order 1 off node 0).
        let mut thin = p.phytomers[0].clone();
        thin.parent = Some(0);
        thin.order = 1;
        thin.length = 0.25;
        thin.radius = 0.0012;
        thin.area_above = 0.25;
        let idx = p.phytomers.len();
        p.phytomers.push(thin);

        // With dense/thick radius it holds.
        let mut thick = p.clone();
        thick.phytomers[idx].radius = 0.006;
        assert_eq!(thick.buckling_step(), 0, "thick branch holds: load {}", thick.branch_static_load(idx));

        // Thin overloaded limb buckles under its own weight.
        assert!(p.branch_static_load(idx) > 2.2);
        assert_eq!(p.buckling_step(), 1);
        assert!(p.phytomers[idx].dead);
    }
}
