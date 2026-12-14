//! Rival plants, simulated in summary.
//!
//! A rival is a handful of numbers (height, crown, leaf area, wood, roots, stored sugar, health) but it
//! lives by exactly the same rules as the player's plant: it is lit through the same light field,
//! drinks from the same soil cells, pays the same upkeep, and starves or thrives the same way.

use super::biome::Rest;
use super::dna::{Dna, Traits};
use super::light::{LightField, EXTINCTION_K};
use super::physiology::*;
use super::soil::{RootZone, Soil};
use super::structure::{PlantBody, PlantWays, TrunkAnchor};

/// Days a tall dead rival stands as a bare snag supporting climbing vines before rotting away.
pub const DEAD_SNAG_DAYS: f32 = 180.0;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Rival {
    pub id: u32,
    pub species: u32,
    pub x: f32,
    pub z: f32,
    pub dna: Dna,
    pub traits: Traits,
    /// Unified Meristem-First physical body shared identically with `Plant`.
    #[serde(default)]
    pub body: PlantBody,
    /// Ways of living preserved across lineage forking (`Plant -> SoilSeed -> Rival -> Plant`).
    #[serde(default)]
    pub ways: PlantWays,
    /// Remaining days a dead tall trunk stands as a bare snag supporting climbing vines.
    #[serde(default)]
    pub snag_days: f32,
    pub age: f32,
    pub height: f32,
    pub crown_r: f32,
    pub leaf_area: f32,
    /// Stem wood, g C.
    pub stem_c: f32,
    /// Fine roots, g C.
    pub root_c: f32,
    /// Stored sugar, g C.
    pub reserve: f32,
    pub n_pool: f32,
    pub health: f32,
    pub water_status: f32,
    pub light: f32,
    pub alive: bool,
    pub last_update: u32,
    pub root_zone: RootZone,
    pub water_demand: f32,
    pub n_demand: f32,
    pub litter: f32,
    /// Set when the rival produced seed this year.
    pub seeded_year: u32,
    /// Its place in your lineage, when it is one of your plant's offspring (or theirs).
    #[serde(default)]
    pub lineage: Option<super::offspring::Lineage>,
}

impl Rival {
    pub fn new(id: u32, species: u32, x: f32, z: f32, dna: Dna, age_years: f32) -> Self {
        let body = PlantBody::from_traits(&dna.traits());
        Self::new_with_body(body, PlantWays::default(), id, species, x, z, dna, age_years)
    }

    /// A rival with an explicit `PlantBody` and `PlantWays`.
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_body(
        body: PlantBody,
        ways: PlantWays,
        id: u32,
        species: u32,
        x: f32,
        z: f32,
        dna: Dna,
        age_years: f32,
    ) -> Self {
        let traits = dna.traits();
        let mut r = Self {
            id,
            species,
            x,
            z,
            dna,
            traits,
            body,
            ways,
            snag_days: 0.0,
            age: age_years * 365.0,
            height: 0.04,
            crown_r: 0.04,
            leaf_area: 0.01,
            stem_c: 0.05,
            root_c: 0.25,
            reserve: 1.2,
            n_pool: 0.05,
            health: 1.0,
            water_status: 1.0,
            light: 1.0,
            alive: true,
            last_update: 0,
            root_zone: RootZone::default(),
            water_demand: 0.0,
            n_demand: 0.0,
            litter: 0.0,
            seeded_year: 0,
            lineage: None,
        };
        if age_years > 0.0 {
            let fp = r.body.allometry();
            let h = fp.establish_height * (1.0 - (-age_years / fp.establish_years).exp());
            r.set_height(h.max(0.05));
            r.crown_r = r.target_crown();
            r.leaf_area = r.target_leaf_area() * 0.8;
            r.root_c = r.leaf_area * 30.0 + r.stem_c * 0.01;
            r.reserve = r.leaf_area * 20.0 + r.stem_c * 0.04;
            r.n_pool = r.leaf_area * 0.5;
        }
        r
    }

    /// Trunk anchor representation when this rival is tall enough to support a climbing vine
    /// (either alive or standing as a dead snag).
    pub fn trunk_anchor(&self) -> Option<TrunkAnchor> {
        if (!self.alive && self.snag_days <= 0.0) || self.height < 1.0 {
            return None;
        }
        let radius = (0.04 + self.height * 0.025).clamp(0.05, 0.65);
        Some(TrunkAnchor {
            id: self.id,
            x: self.x,
            z: self.z,
            height: self.height,
            radius,
            alive: self.alive,
        })
    }

    fn wood_k(&self) -> f32 {
        // Stem carbon needed per height^2.5: denser wood costs more per metre.
        self.body.allometry().wood_k * (0.5 + self.traits.wood_density)
    }

    fn set_height(&mut self, h: f32) {
        self.height = h;
        self.stem_c = self.wood_k() * h.powf(2.5);
    }

    pub fn target_crown(&self) -> f32 {
        let (a, b, c) = self.body.allometry().crown;
        a + b * if c == 1.0 { self.height } else { self.height.powf(c) }
    }

    pub fn crown_depth(&self) -> f32 {
        self.height * self.body.allometry().crown_depth
    }

    fn crown_area(&self) -> f32 {
        std::f32::consts::PI * self.crown_r * self.crown_r
    }

    fn target_leaf_area(&self) -> f32 {
        self.crown_area() * 3.5
    }

    /// Plants whose leaves live less than this many days drop them all for winter, and in a
    /// biome with a dry season, for the dry season.
    pub fn deciduous(&self) -> bool {
        self.traits.leaf_life < DECIDUOUS_BELOW
    }

    /// How full the crown is, 0..1 of the leaf area it is built for (low in a deciduous winter).
    pub fn foliage(&self) -> f32 {
        (self.leaf_area / self.target_leaf_area().max(1e-6)).clamp(0.0, 1.0)
    }

    /// How well supplied with nitrogen the plant is, 0 (starved) to 1 (plenty): the same ratio that
    /// limits its photosynthesis. Read by the drawing (a starved crown is pale).
    pub fn n_status(&self) -> f32 {
        (self.n_pool / (0.01 + self.leaf_area * LEAF_N_PER_M2 * 0.2)).clamp(0.0, 1.0)
    }

    pub fn lai(&self) -> f32 {
        self.leaf_area / self.crown_area().max(1e-4)
    }

    pub fn deposit(&self, field: &mut LightField) {
        if !self.alive || self.leaf_area <= 0.0 {
            return;
        }
        let bottom = self.height - self.crown_depth();
        field.deposit_crown(self.x, self.z, self.crown_r, bottom, self.height, self.leaf_area);
    }

    pub fn update_light(&mut self, field: &LightField) {
        // Light arriving at the top of the crown, skipping its own top layer.
        let top = [self.x, self.height, self.z];
        let edge = [self.x + self.crown_r * 0.7, self.height - self.crown_depth() * 0.3, self.z];
        self.light = 0.6 * field.daily_light(top, 0.1) + 0.4 * field.daily_light(edge, 0.1);
    }

    /// How far (radius, depth in m) the roots reach.
    pub fn root_reach(&self) -> (f32, f32) {
        (0.1 + self.crown_r * 1.1 + 0.1 * self.root_c.sqrt().min(20.0) * 0.1, (0.1 + 0.12 * self.root_c.sqrt()).min(1.5))
    }

    pub fn compute_demand(&mut self, soil: &Soil, vpd: f32, temp: f32, dt: f32) {
        let (radius, depth) = self.root_reach();
        self.root_zone = RootZone::build(soil, self.x, self.z, radius, depth);
        let g = self.stomata_setting();
        let eff = self.effective_area();
        let mut w = transpiration(eff, effective_stomata(g, self.water_status, self.traits.water_caution), vpd, self.light);
        w *= self.body.tissue.transpiration_mult();
        if self.body.nutrients.carnivorous {
            w *= 1.08;
        }
        let solo_w = self.body.nutrients.soil_water_uptake_factor();
        let solo_n = self.body.nutrients.soil_n_uptake_factor();
        self.water_demand = (w * dt).min((self.root_c * 0.6 * solo_w * dt).max(0.002));
        let n_target = 0.02 + self.leaf_area * LEAF_N_PER_M2 * 0.4;
        let n_cap = self.root_c * 0.02 * temp_factor(temp).max(0.15) * solo_n * dt;
        self.n_demand = (n_target - self.n_pool).max(0.0).min(n_cap);
    }

    /// The rival's own stomata strategy: cautious species close as the soil dries.
    fn stomata_setting(&self) -> f32 {
        1.0 - 0.5 * self.traits.water_caution * (1.0 - self.water_status)
    }

    /// Sunlit-equivalent leaf area of the crown (self-shading inside the crown).
    fn effective_area(&self) -> f32 {
        let lai = self.lai().max(1e-3);
        self.crown_area() * (1.0 - (-EXTINCTION_K * lai).exp()) / EXTINCTION_K
    }

    /// Advance `dt` days with the water and nitrogen the soil gave. `rest`: today's rest cue.
    /// `temp` is the day's mean, `temp_min` the night's low.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, dt: f32, water_got: f32, n_got: f32, par: f32, temp: f32, temp_min: f32, rest: Rest) {
        if !self.alive {
            return;
        }
        self.litter = 0.0;
        self.age += dt;
        self.n_pool += n_got;
        // Alternative-nutrition rivals receive lightweight equivalent passive ambient/trap/host N & water.
        if self.body.nutrients.epiphyte {
            self.n_pool += (0.002 + self.leaf_area * 0.006) * dt;
            if rest == Rest::None {
                self.water_status = (self.water_status + 0.12 * dt.min(2.0)).min(1.0);
            }
        }
        if self.body.nutrients.carnivorous && temp > 14.0 && rest == Rest::None {
            self.n_pool += (0.003 + self.leaf_area * 0.008) * dt;
        }
        if self.body.nutrients.parasitic && rest == Rest::None {
            self.n_pool += 0.0025 * dt;
            self.reserve += 0.02 * dt;
        }
        let ws = if self.water_demand <= 1e-6 { 1.0 } else { (water_got / self.water_demand).clamp(0.0, 1.0) };
        let ws_keep = if self.body.tissue == super::structure::VectorKind::Succulent && ws < self.water_status { 0.72 } else { 0.4 };
        self.water_status = self.water_status * ws_keep + ws * (1.0 - ws_keep);
        let tf = temp_factor(temp);
        let g = effective_stomata(self.stomata_setting(), self.water_status, self.traits.water_caution);
        let n_rel = (self.n_pool / (0.01 + self.leaf_area * LEAF_N_PER_M2 * 0.2)).clamp(0.2, 1.0);
        let half_sat = self.body.light_half_sat();
        let gross = photosynthesis_k(self.effective_area(), self.light, par, self.traits.leaf_capacity, n_rel * self.health.max(0.3), g, temp, half_sat) * dt;
        // Only living sapwood breathes: wood upkeep scales with stem mass^0.75. Resting plants
        // breathe slower: cold slows them, and in the dry season they aestivate.
        let dormancy = if temp < 4.0 { 0.5 } else if rest == Rest::Dry { AESTIVATION_SLOWDOWN } else { 1.0 };
        let leaf_resp_rate = if self.body.growth_form == super::structure::GrowthForm::Rosette || self.body.is_low() { 0.014 } else { 0.018 };
        let resp = (respiration(self.leaf_area * LEAF_COST_PER_M2, temp, leaf_resp_rate)
            + respiration(self.stem_c.powf(0.75), temp, 0.003)
            + respiration(self.root_c, temp, 0.012))
            * dt
            * dormancy;
        self.reserve += gross - resp;

        // Leaf turnover; in frost leaves are lost faster. Resting (hardened) crowns only feel
        // hard frosts; in the growing season a milder frost nips the young leaves.
        let mut loss = self.leaf_area / self.traits.leaf_life * dt;
        let frost_line = if rest == Rest::None { RIVAL_SPRING_FROST } else { RIVAL_HARD_FROST };
        if temp_min < frost_line {
            loss += self.leaf_area * ((frost_line - temp_min) * 0.006).min(0.04) * dt;
        }
        if self.water_status < 0.25 {
            loss += self.leaf_area * 0.03 * dt;
        }
        self.leaf_area = (self.leaf_area - loss).max(0.0);
        self.litter += loss * LEAF_COST_PER_M2;
        self.n_pool += loss * LEAF_N_PER_M2 * 0.4;
        // Deciduous plants drop their leaves as the days shorten and the cold comes, or as the
        // dry season sets in, taking back part of the sugar and much of the nitrogen first.
        // Light then reaches the ground until they leaf out again in spring or with the rains.
        let leaf_fall = match rest {
            Rest::Cold => temp < LEAF_FALL_TEMP,
            Rest::Dry => true,
            Rest::None => false,
        };
        if self.deciduous() && leaf_fall {
            let floor = self.target_leaf_area() * 0.02;
            let fall = ((self.leaf_area - floor).max(0.0)) * (1.0 - (1.0 - LEAF_FALL_RATE).powf(dt));
            self.leaf_area -= fall;
            self.reserve += fall * LEAF_COST_PER_M2 * 0.25;
            self.n_pool += fall * LEAF_N_PER_M2 * 0.5;
            self.litter += fall * LEAF_COST_PER_M2 * 0.75;
        }
        let root_loss = if temp > 3.0 { self.root_c * 0.002 * dt } else { 0.0 };
        self.root_c -= root_loss;
        self.litter += root_loss;

        // Allocation: spend part of the stored sugar on roots, leaves, and height.
        if tf > 0.05 && self.water_status > 0.35 && self.reserve > 0.0 && rest == Rest::None {
            let keep = 0.3 + self.leaf_area * 15.0 + self.stem_c.powf(0.75) * 0.5;
            let spend = ((self.reserve - keep).max(0.0) * 0.25 * tf * dt.min(3.0)).max(0.0);
            if spend > 0.0 {
                self.reserve -= spend;
                let shade = (1.0 - self.light).clamp(0.0, 1.0);
                let to_root = spend * self.traits.root_share;
                self.root_c += to_root / ROOT_COST;
                let left = spend - to_root;
                let leaf_gap = (self.target_leaf_area() - self.leaf_area).max(0.0);
                let leaf_cost = leaf_gap * LEAF_COST_PER_M2;
                let height_bias = 0.25 + 0.5 * self.traits.shade_avoidance * shade;
                let to_leaf = (left * (1.0 - height_bias)).min(leaf_cost);
                let n_needed = to_leaf / LEAF_COST_PER_M2 * LEAF_N_PER_M2;
                let n_frac = if n_needed > 0.0 { (self.n_pool / n_needed).min(1.0) } else { 1.0 };
                self.leaf_area += to_leaf / LEAF_COST_PER_M2 * n_frac;
                self.n_pool -= n_needed * n_frac;
                let to_wood = left - to_leaf * n_frac;
                let cap = self.body.allometry().max_height;
                self.stem_c += to_wood;
                let h = (self.stem_c / self.wood_k()).powf(0.4);
                self.height = h.min(cap);
                let tc = self.target_crown();
                if self.crown_r < tc && self.lai() > 1.5 {
                    self.crown_r = (self.crown_r + 0.01 * dt).min(tc);
                }
            }
        }
        // Debt hurts health; recovery is slow.
        if self.reserve < 0.0 {
            let debt = -self.reserve;
            self.reserve = 0.0;
            self.health -= (0.02 + debt / (1.0 + self.leaf_area * 20.0)) * dt.min(4.0);
            // Shrink: shed leaves to cut upkeep.
            self.leaf_area *= 0.97;
        } else {
            self.health = (self.health + 0.01 * dt).min(1.0);
        }
        if self.health <= 0.0 || (self.leaf_area < 1e-4 && self.reserve < 0.01 && temp > 5.0) {
            self.die();
        }
    }

    pub fn die(&mut self) {
        if !self.alive {
            return;
        }
        self.alive = false;
        self.snag_days = if self.height >= 1.2 { DEAD_SNAG_DAYS } else { 0.0 };
        self.litter += self.leaf_area * LEAF_COST_PER_M2 + self.stem_c * 0.5 + self.root_c;
        self.leaf_area = 0.0;
    }

    pub fn form_name(&self) -> &'static str {
        self.body.ui_label()
    }
}

/// Below this temperature (C) on short days, deciduous leaves fall.
const LEAF_FALL_TEMP: f32 = 12.0;
/// Share of the remaining leaves that falls each day once leaf fall has begun.
const LEAF_FALL_RATE: f32 = 0.08;
/// Night low (C) below which a resting, hardened rival crown loses leaves to frost.
const RIVAL_HARD_FROST: f32 = -6.0;
/// Night low (C) below which a growing rival crown loses young leaves to frost.
const RIVAL_SPRING_FROST: f32 = -2.5;

/// A species name made from its DNA, for flavour ("Velora cantis").
pub fn species_name(dna: &Dna) -> String {
    const A: [&str; 16] = ["Ve", "Ka", "Lu", "Mor", "Sel", "Tha", "Ori", "Bra", "Cen", "Dra", "Fe", "Gal", "Hy", "Ira", "Jun", "Pel"];
    const B: [&str; 8] = ["lo", "ri", "na", "the", "mi", "ca", "do", "ve"];
    const C: [&str; 8] = ["ra", "ia", "um", "is", "ea", "on", "ax", "yx"];
    const D: [&str; 16] = ["can", "ser", "pal", "lum", "dor", "vir", "sylv", "mon", "aqu", "fus", "gran", "hum", "lat", "nig", "ros", "terr"];
    const E: [&str; 8] = ["tis", "ens", "ata", "ifer", "osa", "alis", "ida", "eus"];
    let g = |i: usize, n: usize| ((dna.gene(i) * (n - 1) as f32).round() as usize).min(n - 1);
    let genus = format!("{}{}{}", A[g(0, 16)], B[g(1, 8)], C[g(2, 8)]);
    let sp = format!("{}{}", D[g(3, 16)], E[g(4, 8)]);
    format!("{genus} {sp}")
}