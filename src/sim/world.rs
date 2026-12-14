//! The world: climate, soil, light, the player's plant and the rivals, stepped one day at a time.

use super::biome::{Biome, Rest};
use super::climate::Climate;
use super::dna::Dna;
use super::events::{HazardKind, Hazards};
use super::light::LightField;
use super::plant::Plant;
use super::autopilot::AutopilotState;
use super::rival::{species_name, Rival};
use super::species::{body_by_binomial, catalog, catalog_by_binomial, common_by_binomial, CatalogSpecies, Pollination};
use super::structure::{GrowthForm, PlantBody, PlantWays, TrunkAnchor};
use super::seeds::SeedSource;
use super::light::EXTINCTION_K;
use super::soil::{share_uptake_detailed, RootZone, Soil, LAYERS};
use bevy::math::Vec3;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

pub const GRID: usize = 48;
pub const CELL: f32 = 0.5;
pub const LIGHT_LAYERS: usize = 60;
pub const LIGHT_DY: f32 = 0.25;
fn default_light() -> LightField {
    LightField::new(GRID, GRID, CELL, LIGHT_LAYERS, LIGHT_DY)
}

pub const MAX_RIVALS: usize = 400;
/// The log tells of a heavy rain's washout when it took at least this share of the nitrogen.
const WASHOUT_NOTE: f32 = 0.05;

/// "An Annona squamosa", "a Hura crepitans".
fn starts_with_vowel(name: &str) -> bool {
    name.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c))
}

/// A well-mixed number from a seed (splitmix64), for choices that must not draw on the world's
/// random stream.
fn flora_hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
/// The player's plant has no species name: what it becomes is open.
pub const DEFAULT_NAME: &str = "Your plant";

fn germination_text(name: &str) -> String {
    if name == DEFAULT_NAME { "Your seed germinates in a clearing.".to_string() } else { format!("{name} germinates in a clearing.") }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Species {
    /// The binomial of the real species ("Hura crepitans"), or a made-up name in non-rainforest biomes.
    pub name: String,
    /// Common name when assigned from the simulation catalog ("sandbox tree").
    #[serde(default)]
    pub common: String,
    pub dna: Dna,
    /// Simulation-owned `PlantBody` assigned from `species::catalog()` (rainforest / lineage).
    #[serde(default)]
    pub body: Option<PlantBody>,
    /// Simulation-owned `PlantWays` assigned from `species::catalog()` (rainforest / lineage).
    #[serde(default)]
    pub ways: Option<PlantWays>,
    /// Legacy art index kept only for backwards-compatible deserialization of older saves.
    #[serde(default)]
    pub flora: Option<u16>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Event {
    pub day: u32,
    pub text: String,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct World {
    pub seed: u64,
    pub rng: ChaCha8Rng,
    pub climate: Climate,
    pub soil: Soil,
    /// Rebuilt every day from the leaves; not saved.
    #[serde(skip, default = "default_light")]
    pub light: LightField,
    pub player: Plant,
    pub rivals: Vec<Rival>,
    pub species: Vec<Species>,
    pub next_id: u32,
    /// Fraction of open-sky light reaching the ground, per soil cell (for the light map mode).
    pub ground_light: Vec<f32>,
    pub events: Vec<Event>,
    /// What the player calls their plant ("Your plant" unless they named it).
    pub player_name: String,
    /// The autopilot makes the player's daily choices while this is on.
    pub autopilot: bool,
    pub autopilot_state: AutopilotState,
    /// Bumped whenever the player plant changed shape (render rebuild hint).
    pub version: u64,
    pub hazards: Hazards,
    /// Developer switches (Gaea mode). Not saved.
    #[serde(skip)]
    pub gaea: super::gaea::Gaea,
    /// Today: share (0..1) of the water drawn from the soil cells your roots reach that went to
    /// your plant (1 when nobody else drinks there). Not saved; set every day.
    #[serde(skip, default = "one")]
    pub player_root_share: f32,
    /// Neighbours weakened by the player's root toxins today (not saved).
    #[serde(skip)]
    pub poisoned: usize,
    /// Day the toxin note was last logged.
    #[serde(default)]
    pub toxin_note_day: u32,
    /// Soil cells the player's roots have felt (empty: older saves, everything known).
    #[serde(default)]
    pub explored: Vec<bool>,
    /// Day each kind of find (rich patch, damp ground, rock) was last noted.
    #[serde(default)]
    pub explore_note_days: [u32; 3],
    /// The open patch the seed starts in unless another site is chosen (not saved).
    #[serde(skip)]
    pub clearing: Vec3,
    /// Where the seed sprouts (not saved: only the seed screen cares).
    #[serde(skip)]
    pub site: super::site::Site,
    /// Leaf area snails ate during the running event, m2.
    #[serde(default)]
    pub grazed: f32,
    /// During heavy rain: nitrogen in the root zone's litter and topsoil when it began, and how
    /// much the rain has washed out since (g/m2).
    #[serde(default)]
    pub washout: [f32; 2],
    /// The scripted first visit of the snails has happened (or is no longer fitting).
    #[serde(default)]
    pub early_grazers_done: bool,
    /// Today: rivals drinking from your root cells, (rival id, share 0..1 of the water drawn
    /// there), largest first, only those above 1%. Not saved; set every day.
    #[serde(skip)]
    pub root_rivals: Vec<(u32, f32)>,
    /// Today: rivals shading your plant, (rival id, shade 0..1), strongest first. Not saved.
    #[serde(skip)]
    pub shade_rivals: Vec<(u32, f32)>,
    /// The first time a taller rival casts real shade on the plant, the game says so once.
    #[serde(default)]
    pub canopy_war_announced: bool,
    /// Running totals for the current season, summed up in the log when it ends.
    #[serde(default)]
    pub season_stats: SeasonStats,
    /// The neighbours pressing on your plant lately (shade and root water), for the
    /// Neighbourhood ledger and its trends.
    #[serde(default)]
    pub pressure: Vec<Pressure>,
    /// The fungal network that meets the player's roots in the first year, and the trade with it.
    #[serde(default)]
    pub fungus: super::fungus::Fungus,
    /// Seeds and spores of your line lying in the soil.
    #[serde(default)]
    pub seed_bank: Vec<super::offspring::SoilSeed>,
    /// Your lineage so far.
    #[serde(default)]
    pub lineage: super::offspring::LineageBook,
    /// Aerial dust/raindrop nitrogen catch, carnivorous traps, and root parasitism state.
    #[serde(default)]
    pub lifestyles: super::lifestyles::Lifestyles,
}

/// How hard one neighbour has pressed on your plant lately: running averages of the shade it
/// casts and the share of your soil water it takes. Saved, so the trends survive a reload.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Pressure {
    pub id: u32,
    /// Shade it casts on your plant, averaged over about the last week (0..1).
    pub shade: f32,
    /// The same over about the last month.
    pub shade_slow: f32,
    /// Share of the water drawn from your root cells that it takes, about the last week.
    pub root: f32,
    pub root_slow: f32,
}

/// Which way a neighbour's pressure is going: its last week against its last month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    Rising,
    Steady,
    Falling,
}

impl Trend {
    fn of(fast: f32, slow: f32) -> Trend {
        let d = fast - slow;
        if d > PRESSURE_TREND && d > slow * 0.15 {
            Trend::Rising
        } else if -d > PRESSURE_TREND && -d > slow * 0.15 {
            Trend::Falling
        } else {
            Trend::Steady
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Trend::Rising => "rising",
            Trend::Steady => "steady",
            Trend::Falling => "falling",
        }
    }
}

/// One line of the Neighbourhood ledger.
#[derive(Clone, Debug)]
pub struct LedgerRow {
    pub id: u32,
    /// Shade (or water share) over about the last week, 0..1.
    pub now: f32,
    pub trend: Trend,
}

/// Weight of today in the week-long and month-long running averages.
const PRESSURE_FAST: f32 = 1.0 / 7.0;
const PRESSURE_SLOW: f32 = 1.0 / 30.0;
/// A neighbour whose pressure fell below this (both averages) leaves the ledger's memory.
const PRESSURE_GONE: f32 = 0.003;
/// The ledger lists neighbours from this much shade or water share.
const LEDGER_MIN: f32 = 0.01;
/// The week must differ from the month by this much (and by 15%) to count as a trend.
const PRESSURE_TREND: f32 = 0.01;
/// The ledger lists this many neighbours per kind of pressure.
pub const LEDGER_ROWS: usize = 3;

fn one() -> f32 {
    1.0
}

/// What the player's plant did this season (reset when the season changes).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SeasonStats {
    /// False in saves from before season summaries: the next day starts counting.
    pub started: bool,
    /// Plant height when the season began, m.
    pub start_height: f32,
    /// Sugar earned minus upkeep paid this season, g C.
    pub net_sugar: f32,
    pub new_phytomers: u32,
    pub branches_snapped: u32,
    pub leaves_lost: u32,
}

impl SeasonStats {
    pub(super) fn begin(height: f32) -> Self {
        SeasonStats { started: true, start_height: height, ..Default::default() }
    }
}

/// Shade below this (0..1) is not worth naming a rival for.
/// Sugar per day, per gram of fine root, at full Toxin.
const TOXIN_COST_PER_ROOT: f32 = 0.02;
/// Daily health a small neighbour at your roots loses at full Toxin.
const TOXIN_HARM: f32 = 0.08;
/// Toxin strength (-0.5..0.5 around today's): how much more each day's toxins cost and harm.
const TOXIN_STRENGTH_COST: f32 = 0.8;
const TOXIN_STRENGTH_HARM: f32 = 1.0;
/// Snails reach leaves up to this high above the ground, m.
pub const GRAZE_REACH: f32 = 0.4;
/// Caterpillars only come to a plant taller than this, m: smaller ones have no crown to hatch in.
pub const CATERPILLAR_HEIGHT: f32 = 0.6;
const SHADE_NOTE: f32 = 0.02;
/// A rival this much shade (and taller than the plant) starts the canopy war.
const CANOPY_WAR_SHADE: f32 = 0.25;

impl World {
    /// A new woodland world.
    pub fn new(seed: u64) -> Self {
        Self::new_in(seed, Biome::Woodland)
    }

    /// A new world in a biome: its climate, soil, species and events.
    pub fn new_in(seed: u64, biome: Biome) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let soil = Soil::generate_with(GRID, GRID, CELL, rng.random(), &biome.params().soil);
        let light = LightField::new(GRID, GRID, CELL, LIGHT_LAYERS, LIGHT_DY);
        let player_dna = Dna::random(&mut rng);
        // Find a non-rocky spot near the centre for the player.
        let mut origin = Vec3::ZERO;
        for k in 0..20 {
            let (x, z) = (k as f32 * 0.37 % 1.5 - 0.75, k as f32 * 0.61 % 1.5 - 0.75);
            if let Some((cx, cz)) = soil.cell_at(x, z) {
                if !soil.rock[soil.idx(cx, cz)] {
                    origin = Vec3::new(x, soil.ground_height(x, z), z);
                    break;
                }
            }
        }
        let mut player = Plant::new(player_dna, origin);
        let sp_idx = player.kind_index();
        player.apply_starter(sp_idx);
        let mut w = Self {
            gaea: Default::default(),
            seed,
            rng,
            climate: Climate::new_in(biome),
            soil,
            light,
            player,
            rivals: Vec::new(),
            species: Vec::new(),
            next_id: 1,
            ground_light: vec![1.0; GRID * GRID],
            events: Vec::new(),
            player_name: DEFAULT_NAME.to_string(),
            autopilot: false,
            autopilot_state: AutopilotState::default(),
            version: 0,
            hazards: Hazards::default(),
            player_root_share: 1.0,
            root_rivals: Vec::new(),
            poisoned: 0,
            toxin_note_day: 0,
            explored: vec![false; GRID * GRID],
            explore_note_days: [0; 3],
            clearing: origin,
            site: super::site::Site::Clearing,
            grazed: 0.0,
            washout: [0.0, 0.0],
            early_grazers_done: false,
            shade_rivals: Vec::new(),
            canopy_war_announced: false,
            season_stats: SeasonStats::default(),
            pressure: Vec::new(),
            fungus: Default::default(),
            seed_bank: Vec::new(),
            lineage: Default::default(),
            lifestyles: Default::default(),
        };
        w.populate();
        w.player.season_rest = biome.params().climate.rest;
        w.player.refresh_geometry();
        w.season_stats = SeasonStats::begin(w.player.height());
        w.explore_step();
        w.log(germination_text(&w.player_name));
        w
    }

    /// Three seeds the player can choose from. `round` counts rerolls. The world itself stays
    /// the same whatever the player picks.
    pub fn seed_offers(&self, round: u32) -> Vec<Dna> {
        SeedSource::default().offers(self.seed, round, 3)
    }

    pub fn biome(&self) -> Biome {
        self.climate.biome
    }

    /// Names of the soil strata in this biome, top first.
    pub fn layer_names(&self) -> [&'static str; 4] {
        self.biome().params().soil.names
    }

    /// Change the biome of a running world (Gaea mode). From the next day on, the climate,
    /// the events and how the soil weathers follow the new biome; the soil's layers, the plants
    /// and the stores stay as they are.
    pub fn set_biome(&mut self, biome: Biome) {
        if biome == self.biome() {
            return;
        }
        self.climate.biome = biome;
        self.climate.dry_season = false;
        self.climate.dry_year = self.climate.year();
        self.player.season_rest = biome.params().climate.rest;
        // A forecast made for the old climate may not fit the new one.
        self.hazards.upcoming = None;
        self.log(format!("The climate is now the {}'s, from tomorrow on.", biome.name().to_lowercase()));
    }

    /// Put the chosen seed in the ground (balanced start). Only meant for day 0, before the first step.
    pub fn plant_player(&mut self, dna: Dna, name: &str) {
        self.plant_player_with_start(dna, name, super::site::SproutStart::Balanced);
    }

    /// Put the chosen seed in the ground, splitting its starting reserves according to `start`.
    pub fn plant_player_with_start(&mut self, dna: Dna, name: &str, start: super::site::SproutStart) {
        let origin = self.player.origin;
        self.player = Plant::new(dna, origin);
        self.player.apply_sprout_start(start);
        let sp_idx = self.player.kind_index();
        self.player.apply_starter(sp_idx);
        self.finish_plant_player(name, start);
    }

    /// Put a specific starter species seed in the ground (explicitly keeping that starter's body & ways).
    pub fn plant_player_starter(&mut self, idx: usize, dna: Dna, name: &str, start: super::site::SproutStart) {
        let origin = self.player.origin;
        self.player = Plant::new(dna, origin);
        self.player.apply_sprout_start(start);
        self.player.apply_starter(idx);
        self.finish_plant_player(name, start);
    }

    /// Put any simulation catalog species (all 43+ species) in the ground.
    pub fn plant_player_catalog(&mut self, cat: &CatalogSpecies, dna: Dna, name: &str, start: super::site::SproutStart) {
        let origin = self.player.origin;
        self.player = Plant::new(dna, origin);
        self.player.apply_sprout_start(start);
        self.player.apply_catalog(cat);
        self.finish_plant_player(name, start);
    }

    /// Put a custom Plant Studio species in the ground.
    pub fn plant_player_custom(&mut self, cp: &super::custom::CustomPlant, dna: Dna, name: &str, start: super::site::SproutStart) {
        let origin = self.player.origin;
        self.player = Plant::new(dna, origin);
        self.player.apply_sprout_start(start);
        self.player.apply_custom(cp);
        self.finish_plant_player(name, start);
    }

    fn finish_plant_player(&mut self, name: &str, start: super::site::SproutStart) {
        self.player.season_rest = self.biome().params().climate.rest;
        self.player.refresh_geometry();
        self.season_stats = SeasonStats::begin(self.player.height());
        self.canopy_war_announced = false;
        self.explored = vec![false; GRID * GRID];
        self.explore_step();
        let name = name.trim();
        self.player_name = if name.is_empty() { DEFAULT_NAME.to_string() } else { name.to_string() };
        self.events.clear();
        let text = germination_text(&self.player_name);
        self.log(text);
        if let Some(note) = start.note() {
            self.log(note.to_string());
        }
        self.version += 1;
    }

    /// Add a line to the event log.
    pub fn log(&mut self, text: String) {
        self.events.push(Event { day: self.climate.day, text });
        if self.events.len() > 60 {
            self.events.remove(0);
        }
    }

    pub fn half_extent(&self) -> f32 {
        GRID as f32 * CELL * 0.5
    }

    fn populate(&mut self) {
        // A handful of species, each a lineage of mutated individuals, drawn from the biome's pool.
        let pool = &self.biome().params().rivals;
        for _ in 0..7 {
            let mut dna = Dna::random(&mut self.rng);
            if let Some(share) = pool.evergreen_share {
                let (lo, hi) = if self.rng.random::<f32>() < share { pool.evergreen_leaf_gene } else { pool.deciduous_leaf_gene };
                dna = dna.with(super::genes::Gene::LeafLife, self.rng.random_range(lo..hi));
            }
            for &(gene, lo, hi) in pool.genes {
                dna = dna.with(gene, self.rng.random_range(lo..hi));
            }
            let name = species_name(&dna);
            self.species.push(Species { name, common: String::new(), dna, body: None, ways: None, flora: None });
        }
        self.assign_flora();
        let h = self.half_extent() - 0.3;
        let p = self.player.origin;
        let mut placed = 0;
        let mut tries = 0;
        while placed < 220 && tries < 6000 {
            tries += 1;
            let x = self.rng.random_range(-h..h);
            let z = self.rng.random_range(-h..h);
            let d = ((x - p.x).powi(2) + (z - p.z).powi(2)).sqrt();
            if d < 1.2 {
                continue; // the clearing the player starts in
            }
            let Some((cx, cz)) = self.soil.cell_at(x, z) else { continue };
            if self.soil.rock[self.soil.idx(cx, cz)] && self.rng.random::<f32>() < 0.8 {
                continue;
            }
            let sp = self.rng.random_range(0..self.species.len());
            let dna = self.species[sp].dna.mutated(0.03, &mut self.rng);
            // Older plants further from the clearing.
            let age = if self.rng.random::<f32>() < 0.4 { 0.0 } else { self.rng.random_range(0.3..(1.0 + d * 1.6)) };
            let id = self.next_id;
            self.next_id += 1;
            let mut r = self.new_rival(id, sp as u32, x, z, dna, age);
            r.last_update = 0;
            self.rivals.push(r);
            placed += 1;
        }
    }

    /// Assign each species of a rainforest world a real species from the simulation-owned catalog
    /// (`species::catalog()`, decoupled from `FLORA` art) matching its height/structure tier.
    /// About one tall species in six is a `SingleCrown` palm, and one in eight is a `SingleTip` climber.
    pub fn assign_flora(&mut self) {
        if self.biome() != Biome::Rainforest {
            return;
        }
        let cat = catalog();
        // Hydrate older saves that already had a real catalog binomial name but lacked `body`/`ways`.
        for s in self.species.iter_mut() {
            if s.body.is_none() {
                if let Some(c) = catalog_by_binomial(&s.name) {
                    s.common = c.common.to_string();
                    s.body = Some(c.body);
                    s.ways = Some(c.ways_struct());
                }
            }
        }
        let mut used: Vec<String> = self
            .species
            .iter()
            .filter(|s| s.body.is_some())
            .map(|s| s.name.clone())
            .collect();
        for k in 0..self.species.len() {
            if self.species[k].body.is_some() {
                continue;
            }
            // From the world's seed, not its random stream: the plot grows the same either way.
            let h = flora_hash(self.seed ^ (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let base = PlantBody::from_traits(&self.species[k].dna.traits());
            let pool: Vec<&CatalogSpecies> = if base.is_tall() {
                if h % 6 == 0 {
                    cat.iter().filter(|c| c.body.growth_form == GrowthForm::SingleCrown && c.body.is_tall()).collect()
                } else if h % 8 == 1 {
                    cat.iter().filter(|c| c.body.growth_form == GrowthForm::SingleTip && c.body.is_tall()).collect()
                } else {
                    cat.iter().filter(|c| c.body.growth_form == GrowthForm::Branching && c.body.is_tall()).collect()
                }
            } else if !base.is_low() {
                cat.iter().filter(|c| !c.body.is_tall() && !c.body.is_low()).collect()
            } else {
                cat.iter().filter(|c| c.body.is_low()).collect()
            };
            let fresh: Vec<&CatalogSpecies> = pool.iter().copied().filter(|c| !used.iter().any(|u| u == c.binomial)).collect();
            let from = if fresh.is_empty() { &pool } else { &fresh };
            if from.is_empty() {
                continue;
            }
            let pick = from[((h >> 8) % from.len() as u64) as usize];
            used.push(pick.binomial.to_string());
            self.species[k].name = pick.binomial.to_string();
            self.species[k].common = pick.common.to_string();
            self.species[k].body = Some(pick.body);
            self.species[k].ways = Some(pick.ways_struct());
        }
    }

    /// The `PlantBody` every plant of a species takes when it is assigned from the catalog.
    pub fn species_body(&self, sp: u32) -> Option<PlantBody> {
        let s = self.species.get(sp as usize)?;
        s.body.or_else(|| body_by_binomial(&s.name))
    }

    /// The `PlantWays` of a neighbour species when assigned from the catalog.
    pub fn species_ways(&self, sp: u32) -> PlantWays {
        self.species
            .get(sp as usize)
            .and_then(|s| s.ways.or_else(|| catalog_by_binomial(&s.name).map(|c| c.ways_struct())))
            .unwrap_or_default()
    }

    /// A new neighbour of species `sp`, in its species' `PlantBody` & `PlantWays` where it has one.
    fn new_rival(&self, id: u32, sp: u32, x: f32, z: f32, dna: Dna, age: f32) -> Rival {
        match self.species_body(sp) {
            Some(body) => Rival::new_with_body(body, self.species_ways(sp), id, sp, x, z, dna, age),
            None => Rival::new(id, sp, x, z, dna, age),
        }
    }

    /// A neighbour's species for panels and the log: "Hura crepitans, sandbox tree", or the
    /// made-up name of a species without a real common name.
    pub fn species_title(&self, r: &Rival) -> String {
        match self.species.get(r.species as usize) {
            Some(s) => {
                let common = if !s.common.is_empty() {
                    Some(s.common.as_str())
                } else {
                    common_by_binomial(&s.name)
                };
                match common {
                    Some(c) if !c.is_empty() => format!("{}, {c}", s.name),
                    _ => s.name.clone(),
                }
            }
            None => species_name(&r.dna),
        }
    }

    pub fn day(&self) -> u32 {
        self.climate.day
    }

    /// Advance one day.
    pub fn step_day(&mut self) {
        if self.autopilot {
            self.autopilot_day();
        }
        // Gaea: with seasons off, the day of the year stays put.
        self.climate.locked_doy = if self.gaea.seasons { None } else { Some(self.climate.locked_doy.unwrap_or_else(|| self.climate.day_of_year())) };
        let season_before = self.climate.season();
        if !self.season_stats.started {
            self.season_stats = SeasonStats::begin(self.player.height());
        }
        self.climate.advance(&mut self.rng);
        let day = self.climate.day;
        let first_day = self.hazards.advance(day, &mut self.rng);
        self.apply_weather_events();
        self.climate.settle_day();
        let c = self.climate.clone();
        let rest = c.rest();
        let biome = self.biome().params();
        self.player.season_rest = biome.climate.rest;

        // Today's sun path: a few samples between sunrise and sunset, weighted by sun height.
        let mut samples = Vec::new();
        let (rise, set) = (c.sunrise(), c.sunset());
        for k in 0..5 {
            let hour = rise + (set - rise) * (k as f32 + 0.5) / 5.0;
            if let Some(d) = c.sun_dir(hour) {
                samples.push((d, d[1].max(0.0)));
            }
        }
        self.light.set_sun(samples);

        // Everyone writes their leaves into the shared light field.
        self.light.clear();
        self.player.deposit_leaves(&mut self.light);
        for r in &self.rivals {
            r.deposit(&mut self.light);
        }
        for z in 0..GRID {
            for x in 0..GRID {
                let (wx, wz) = self.soil.cell_centre(x, z);
                self.ground_light[z * GRID + x] = self.light.daily_light([wx, 0.02, wz], 0.0);
            }
        }

        let before = self.root_zone_n();
        self.soil.step(c.rain, c.temp, c.vpd, &self.ground_light, &biome.soil);
        self.washout_step(before);

        // Who updates today: near rivals every day, distant ones less often (they catch up with dt).
        let p = self.player.origin;
        let mut due: Vec<usize> = Vec::new();
        for (i, r) in self.rivals.iter().enumerate() {
            if !r.alive {
                continue;
            }
            let d = ((r.x - p.x).powi(2) + (r.z - p.z).powi(2)).sqrt();
            let every = if d < 5.0 { 1 } else if d < 9.0 { 2 } else { 4 };
            if self.gaea.rivals && day - r.last_update >= every {
                due.push(i);
            }
        }

        self.player.update_light(&self.light);
        self.keep_true_nutrients();
        self.player.compute_demand(&self.soil, c.vpd, c.temp);
        for &i in &due {
            let dt = (day - self.rivals[i].last_update) as f32;
            self.rivals[i].update_light(&self.light);
            self.rivals[i].compute_demand(&self.soil, c.vpd, c.temp, dt);
        }

        // Shared root competition.
        let mut requests = Vec::with_capacity(due.len() + 1);
        requests.push((self.player.root_zone.clone(), self.player.water_demand, self.player.n_demand, self.player.root_mass));
        for &i in &due {
            let r = &self.rivals[i];
            requests.push((r.root_zone.clone(), r.water_demand, r.n_demand, r.root_c));
        }
        let detail = share_uptake_detailed(&mut self.soil, &requests);
        let got: Vec<(f32, f32)> = detail.iter().map(|cells| cells.iter().fold((0.0, 0.0), |a, t| (a.0 + t.0, a.1 + t.1))).collect();
        self.attribute_roots(&requests, &detail, &due);

        let was_alive = self.player.alive;
        let before = self.player.living().count();
        // Dead snags decay over ~2 seasons while still offering trunk anchors to climbing vines.
        for r in self.rivals.iter_mut() {
            if !r.alive && r.snag_days > 0.0 {
                r.snag_days = (r.snag_days - 1.0).max(0.0);
            }
        }
        let anchors: Vec<TrunkAnchor> = self.rivals.iter().filter_map(|r| r.trunk_anchor()).collect();
        self.player.step_with_anchors(got[0].0, got[0].1, c.par, c.temp, c.temp_min, rest, &mut self.rng, &self.light, &anchors);
        self.lifestyles_step(rest, c.rain, c.temp);
        self.allelopathy_step(rest);
        let reach_before = self.player.root_shift[0].hypot(self.player.root_shift[1]);
        self.steer_step(rest, c.temp);
        let steered_out = self.player.root_target.is_some() && self.player.root_shift[0].hypot(self.player.root_shift[1]) > reach_before + 1e-5;
        let notes_before = self.explore_note_days;
        self.explore_step();
        let found = self.player.root_shift != [0.0, 0.0] && (0..2).any(|k| self.explore_note_days[k] != notes_before[k]);
        self.fungus_step(rest);
        self.bloom_step(rest, c.rain, c.temp);
        self.acclim_step(rest, c.temp, steered_out, found);
        self.seed_bank_step(rest, c.temp);
        self.runner_step(rest);
        if self.player.living().count() != before || self.player.report.new_phytomers > 0 {
            self.version += 1;
        }
        self.version += 1; // leaf colours and sizes change daily
        if self.player.buckling_step() > 0 {
            self.season_stats.branches_snapped += 1;
            self.log("A long, overloaded side branch buckled under its own weight. Pruning lanky limbs or denser wood prevents snapping.".into());
        }
        self.return_litter(p.x, p.z, self.player.litter);
        if was_alive && !self.player.alive {
            self.log("Your plant has died.".into());
        }
        if was_alive {
            let r = &self.player.report;
            let s = &mut self.season_stats;
            s.net_sugar += r.gross - r.respiration;
            s.new_phytomers += r.new_phytomers;
            s.leaves_lost += r.leaves_lost;
            self.frost_note(c.temp_min);
        }

        for (k, &i) in due.iter().enumerate() {
            let dt = (day - self.rivals[i].last_update) as f32;
            let (wg, ng) = got[k + 1];
            let r = &mut self.rivals[i];
            r.step(dt, wg, ng, c.par, c.temp, c.temp_min, rest);
            r.last_update = day;
            let (x, z, lit, dead, hgt) = (r.x, r.z, r.litter, !r.alive, r.height);
            self.return_litter(x, z, lit);
            if dead && hgt >= 3.0 {
                self.soil.add_wood_pulse(x, z, hgt);
            }
            if dead && self.rivals[i].lineage.is_some() {
                self.lineage.died += 1;
                let r = &self.rivals[i];
                if r.height > 1.0 {
                    let msg = format!("A plant of your line has died ({:.1} m tall, {:.0} m away).", r.height, ((x - p.x).powi(2) + (z - p.z).powi(2)).sqrt());
                    self.log(msg);
                }
            } else if dead {
                let name = &self.species[self.rivals[i].species as usize].name;
                let form = self.rivals[i].form_name();
                let d = ((x - p.x).powi(2) + (z - p.z).powi(2)).sqrt();
                if d < 4.0 || self.rivals[i].height > 2.0 {
                    let msg = format!("{} {} {form} ({:.1} m tall, {:.0} m away) has died.", if starts_with_vowel(name) { "An" } else { "A" }, name, self.rivals[i].height, d);
                    self.log(msg);
                }
            }
        }

        self.event_effects(first_day);
        self.grazers_step();
        self.caterpillars_step();
        self.update_shade_rivals();
        self.update_pressure();
        // Gaea: switched-off events end now.
        let off = |k: HazardKind, g: &super::gaea::Gaea| if k.is_pest() { !g.pests } else { !g.weather_events };
        let g = self.gaea;
        if self.hazards.current.as_ref().is_some_and(|h| off(h.kind, &g)) {
            self.hazards.current = None;
        }
        if self.hazards.upcoming.as_ref().is_some_and(|h| off(h.kind, &g)) {
            self.hazards.upcoming = None;
        }
        let crown = self.player.alive && self.player.height() > CATERPILLAR_HEIGHT;
        if let Some(text) = self.hazards.roll(day, c.day_of_year(), c.dry_season, biome.events, &mut self.rng, g.weather_events, g.pests, crown) {
            self.log(text);
        }
        self.schedule_early_grazers();
        self.rest_warning();
        if self.gaea.rivals {
            self.reproduce();
        }
        // Season change notes. The first dry season explains the plant's dry rest.
        let season = c.season();
        if season != season_before {
            if self.player.alive && self.season_stats.started {
                let text = self.season_summary(season_before.name());
                self.log(text);
            }
            self.season_stats = SeasonStats::begin(self.player.height());
            let text = match season {
                super::climate::Season::Dry => "Dry season begins. Rain will be rare for about three months: plants stop growing and rest on their stored sugar (aestivation) until the rains return; those with short-lived leaves drop them.".to_string(),
                super::climate::Season::Wet => "Wet season begins: the rains are back, and plants wake and grow.".to_string(),
                s => format!("{} begins.", s.name()),
            };
            self.log(text);
        }
        if c.temp_min < -2.0 && self.events.last().is_none_or(|e| !e.text.starts_with("Frost")) {
            self.log(format!("Frost: {:.0} C tonight.", c.temp_min));
        }
        // Remove long-dead rivals occasionally, keeping standing dead snags until they rot away.
        if day % 30 == 0 {
            self.rivals.retain(|r| r.alive || r.snag_days > 0.0);
        }
    }

    fn apply_weather_events(&mut self) {
        let Some(h) = self.hazards.current.clone() else { return };
        match h.kind {
            HazardKind::DrySpell => self.climate.modify(2.0, Some(0.0), None, 0.7),
            HazardKind::HeatWave => self.climate.modify(h.strength, Some(0.0), None, 0.6),
            HazardKind::LateFrost => self.climate.modify(0.0, None, Some(h.strength), 1.0),
            HazardKind::Storm => self.climate.modify(-2.0, Some(22.0), None, 1.2),
            HazardKind::SoakingRain => self.climate.modify(-1.0, Some(h.strength), None, 1.2),
            HazardKind::LateRains => self.climate.modify(1.5, Some(0.0), None, 0.7),
            HazardKind::EarlyRains => self.climate.modify(-1.0, Some(h.strength), None, 1.25),
            HazardKind::Aphids | HazardKind::Grazers | HazardKind::Caterpillars => {}
        }
    }

    /// Mineral nitrogen in the litter and topsoil (the top two layers) where the player's roots
    /// draw, g per m2 averaged over the root zone.
    fn root_zone_n(&self) -> f32 {
        let z = &self.player.root_zone;
        let total: f32 = z.cells.iter().map(|c| c.2).sum();
        if total <= 0.0 {
            return 0.0;
        }
        z.cells.iter().filter(|c| c.1 < 2).map(|c| self.soil.nitrogen[c.0][c.1] * c.2).sum::<f32>() / total
    }

    /// Soaking rain (and early rains) wash nitrogen out of the litter and topsoil: count what
    /// leaves the player's root zone over the event and say so when it ends.
    fn washout_step(&mut self, before: f32) {
        let Some(h) = self.hazards.current.clone() else { return };
        if !matches!(h.kind, HazardKind::SoakingRain | HazardKind::EarlyRains) {
            return;
        }
        let day = self.climate.day;
        if day == h.start {
            self.washout = [before, 0.0];
        }
        self.washout[1] += (before - self.root_zone_n()).max(0.0);
        if day + 1 == h.start + h.days {
            let [start, lost] = self.washout;
            self.washout = [0.0, 0.0];
            if start > 1e-6 && lost / start >= WASHOUT_NOTE {
                self.log(format!(
                    "The heavy rain washed about {:.0}% of the nitrogen out of the litter and topsoil where your roots draw. Good for water, hard on nitrogen: the fungus (Fungus) and roots steered to richer soil make up for it.",
                    lost / start * 100.0
                ));
            }
        }
    }

    /// While snails are about: they eat the low leaves of a small plant, a little each day.
    fn grazers_step(&mut self) {
        let Some(h) = self.hazards.current.clone() else { return };
        if h.kind != HazardKind::Grazers {
            return;
        }
        let day = self.climate.day;
        let eaten = self.player.graze(h.strength, GRAZE_REACH);
        self.grazed += eaten;
        if eaten > 0.0 {
            self.version += 1;
        }
        if day == h.start {
            let low = self.player.living().filter(|(_, p)| p.leaf.as_ref().is_some_and(|l| l.pos.y - self.player.origin.y <= GRAZE_REACH)).count();
            let text = if low == 0 {
                "Snails have found your plant, but every leaf is above their reach.".to_string()
            } else {
                format!("Snails are crawling up to your plant. {low} low leaves are within their reach.")
            };
            self.log(text);
        } else if day + 1 == h.start + h.days {
            let text = if self.grazed > 1e-4 {
                format!("The snails have moved on. They ate {:.0} cm2 of your low leaves.", self.grazed * 1e4)
            } else {
                "The snails have moved on without eating anything.".to_string()
            };
            self.grazed = 0.0;
            self.log(text);
        }
    }

    /// Traps, haustoria and root nodules belong to carnivorous, parasitic and nitrogen-fixing
    /// species only. A game saved when any plant could switch them on is set right, and told.
    fn keep_true_nutrients(&mut self) {
        let real = self.player.true_nutrients();
        let had = self.player.body.nutrients;
        let mut lost = Vec::new();
        if had.carnivorous && !real.carnivorous {
            lost.push("its traps (only carnivorous species grow them)");
        }
        if had.parasitic && !real.parasitic {
            lost.push("its root haustoria (only parasitic species grow them)");
        }
        if self.player.nodules && !real.fixes_nitrogen {
            lost.push("its root nodules (only nitrogen-fixing species such as legumes grow them)");
            self.player.nodules = false;
        }
        self.player.body.nutrients = real;
        if !lost.is_empty() {
            self.log(format!("{} has lost {}.", self.player.display_species_label(), lost.join(" and ")));
            self.version += 1;
        }
    }

    /// While caterpillars are about: they chew the high, sunlit leaves, a little each day.
    fn caterpillars_step(&mut self) {
        let Some(h) = self.hazards.current.clone() else { return };
        if h.kind != HazardKind::Caterpillars {
            return;
        }
        let day = self.climate.day;
        let eaten = self.player.graze_canopy(h.strength);
        self.grazed += eaten;
        if eaten > 0.0 {
            self.version += 1;
        }
        if day == h.start {
            let high = self.player.canopy_leaves().len();
            let text = if high == 0 {
                "Caterpillars have hatched, but your plant has no leaves high in its crown for them.".to_string()
            } else {
                format!("Caterpillars have hatched in your crown. {high} high leaves are within their reach.")
            };
            self.log(text);
        } else if day + 1 == h.start + h.days {
            let text = if self.grazed > 1e-4 {
                format!("The caterpillars have gone off to pupate. They chewed {:.0} cm2 of your high leaves.", self.grazed * 1e4)
            } else {
                "The caterpillars have gone off to pupate without eating anything.".to_string()
            };
            self.grazed = 0.0;
            self.log(text);
        }
    }

    /// The first weeks: a small plant meets its first grazers once, between days 30 and 60.
    fn schedule_early_grazers(&mut self) {
        if self.early_grazers_done || !self.gaea.pests {
            return;
        }
        let day = self.climate.day;
        if day < 30 {
            return;
        }
        if day > 60 || self.player.height() > 0.6 || !self.player.alive {
            self.early_grazers_done = true;
            return;
        }
        if self.hazards.upcoming.is_some() || self.hazards.current.is_some() {
            return;
        }
        let (days, strength) = super::events::make(HazardKind::Grazers, &mut self.rng);
        let h = super::events::Hazard { kind: HazardKind::Grazers, start: day + 4, days, strength };
        let text = h.forecast();
        self.hazards.upcoming = Some(h);
        self.early_grazers_done = true;
        self.log(text);
    }

    fn event_effects(&mut self, first_day: bool) {
        let Some(h) = self.hazards.current.clone() else { return };
        if !first_day {
            return;
        }
        match h.kind {
            HazardKind::Storm => {
                let broken = self.player.storm(h.strength, &mut self.rng);
                self.season_stats.branches_snapped += broken as u32;
                self.version += 1;
                let msg = if broken == 0 {
                    "The storm passed. Your stems held.".to_string()
                } else {
                    format!("The storm snapped {broken} of your branches. Thicker stems would have held.")
                };
                self.log(msg);
                // Tall, weakened rivals may topple, opening gaps in the canopy and feeding a wood nutrient pulse.
                let mut fell = Vec::new();
                for r in self.rivals.iter_mut().filter(|r| r.alive && r.height > 2.0) {
                    let p = 0.08 * h.strength * (1.3 - r.health).max(0.0);
                    if self.rng.random::<f32>() < p {
                        r.die();
                        fell.push((r.x, r.z, r.height, ((r.x - self.player.origin.x).powi(2) + (r.z - self.player.origin.z).powi(2)).sqrt()));
                    }
                }
                for (rx, rz, hgt, d) in fell {
                    self.soil.add_wood_pulse(rx, rz, hgt);
                    self.log(format!("A {:.1} m rival toppled in the storm, {:.0} m from you. Light floods the gap and the rotting trunk enriches the soil.", hgt, d));
                }
            }
            HazardKind::Aphids => {
                let n = self.player.infest(&mut self.rng, h.strength as usize);
                self.version += 1;
                if n > 0 {
                    self.log(format!("Aphids have settled on {n} of your growing tips."));
                } else {
                    self.log("The aphids found nothing to their taste on your plant.".into());
                }
            }
            HazardKind::LateFrost => self.log("Frost tonight.".into()),
            HazardKind::DrySpell => self.log("The dry spell has begun.".into()),
            HazardKind::HeatWave => self.log("The heat wave has arrived.".into()),
            HazardKind::SoakingRain => self.log("Soaking rain is falling.".into()),
            HazardKind::LateRains => self.log("The rains are late: the dry season goes on.".into()),
            HazardKind::EarlyRains => self.log("The first rains are falling early.".into()),
            HazardKind::Grazers | HazardKind::Caterpillars => {} // grazers_step and caterpillars_step log them
        }
    }

    /// Before the biome's rest (autumn before winter, the weeks before the dry season), warn if
    /// the stores look too thin for it: the player still has time to act.
    fn rest_warning(&mut self) {
        let doy = self.climate.day_of_year();
        let p = self.biome().params();
        if !p.climate.warn_doys.contains(&doy) || !self.player.alive {
            return;
        }
        let have = self.player.root_sugar + self.player.shoot_sugar();
        let need = self.player.rest_need();
        if have < need {
            let text = match p.climate.rest.kind {
                Rest::Dry => format!(
                    "Your stores ({:.1} g sugar) look thin for the dry season (about {:.1} g needed). It is warm, so a resting plant still burns sugar. Pruning bare or shaded branches cuts upkeep; deeper roots reach water longer.",
                    have, need
                ),
                _ => format!("Your stores ({:.1} g sugar) look thin for winter (about {:.1} g needed). Pruning bare or shaded branches cuts upkeep.", have, need),
            };
            self.log(text);
        }
    }

    /// Allelopathy: with the Toxin setting up, the roots spend sugar on chemicals that weaken
    /// neighbours growing within reach of them. Small plants suffer most; plants well taller than
    /// you shrug it off. Nothing is made during a rest, and only as much as the roots can pay for.
    fn allelopathy_step(&mut self, rest: Rest) {
        self.poisoned = 0;
        // Chemical Bully neighbours poison the topsoil around their own roots during growing days.
        if rest == Rest::None {
            let mut rival_tox = Vec::new();
            for r in self.rivals.iter_mut().filter(|r| r.alive && r.lineage.is_none()) {
                let ts = r.dna.value(super::genes::Gene::ToxinStrength);
                if ts > 0.65 && r.reserve > r.root_c * 0.2 {
                    let cost = r.root_c * 0.008 * (ts - 0.5);
                    r.reserve -= cost;
                    rival_tox.push((r.x, r.z, (ts - 0.5) * 0.22));
                }
            }
            for (rx, rz, amt) in rival_tox {
                if let Some((cx, cz)) = self.soil.cell_at(rx, rz) {
                    let c = self.soil.idx(cx, cz);
                    self.soil.add_toxin(c, amt);
                    for (dx, dz) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
                        let (nx, nz) = (cx as i32 + dx, cz as i32 + dz);
                        if nx >= 0 && nz >= 0 && nx < self.soil.nx as i32 && nz < self.soil.nz as i32 {
                            let ni = self.soil.idx(nx as usize, nz as usize);
                            self.soil.add_toxin(ni, amt * 0.45);
                        }
                    }
                }
            }
            // If your roots sit in rival-poisoned soil (while your own Toxin is off), extra root
            // detox upkeep nudges you to steer your roots away.
            if self.player.alive && self.player.toxin < 0.05 && !self.player.root_zone.cells.is_empty() {
                let mut tsum = 0.0;
                for &(c, _, _) in &self.player.root_zone.cells {
                    tsum += self.soil.toxin_at(c);
                }
                let avg = tsum / self.player.root_zone.cells.len() as f32;
                if avg > 0.12 {
                    let stress = self.player.root_mass * 0.006 * avg;
                    self.player.root_sugar -= stress;
                    self.player.report.respiration += stress;
                }
            }
        }
        let p = &mut self.player;
        let want = p.toxin.clamp(0.0, 1.0);
        if !p.alive || want < 0.01 || rest != Rest::None {
            return;
        }
        // Strong toxins cost more per day, mild ones less (toxin strength, middle as before).
        let strength = p.traits.toxin_strength - super::genes::MIDDLE;
        let cost = want * p.root_mass * TOXIN_COST_PER_ROOT * (1.0 + TOXIN_STRENGTH_COST * strength);
        let afford = if cost > 1e-9 { (p.root_sugar.max(0.0) * 0.5 / cost).min(1.0) } else { 0.0 };
        let power = want * afford;
        p.root_sugar -= cost * afford;
        p.report.respiration += cost * afford;
        if power < 0.01 {
            return;
        }
        let (reach, height) = (p.root_radius(), p.height());
        let power = power * (1.0 + TOXIN_STRENGTH_HARM * strength);
        // Write allelopathic toxin into the shared soil grid across your root zone.
        let zone_cells: Vec<(usize, f32)> = p.root_zone.cells.iter().map(|&(c, _, w)| (c, w)).collect();
        for (c, w) in zone_cells {
            self.soil.add_toxin(c, (0.12 * power * (0.4 + w)).min(0.35));
        }
        let p = &self.player;
        let dists: Vec<f32> = self.rivals.iter().map(|r| p.root_distance(r.x, r.z)).collect();
        for (r, &d) in self.rivals.iter_mut().zip(&dists).filter(|(r, _)| r.alive) {
            let range = reach + r.root_reach().0 * 0.5;
            if d > range {
                continue;
            }
            let size = ((height + 1.0 - r.height) / (height + 1.0)).clamp(0.0, 1.0);
            let near = 1.0 - d / range;
            let harm = TOXIN_HARM * power * size * (0.4 + 0.6 * near);
            if harm > 1e-4 {
                r.health = (r.health - harm).max(0.0);
                self.poisoned += 1;
            }
        }
        if self.poisoned > 0 && self.climate.day >= self.toxin_note_day + 30 {
            self.toxin_note_day = self.climate.day;
            let n = self.poisoned;
            self.log(format!("Your root toxins are weakening {n} neighbour{}. They cost sugar every day; lower Toxin when the small ones are gone.", if n == 1 { "" } else { "s" }));
        }
    }

    /// Who drank from the soil the player's roots reach today. `requests[0]` is the player,
    /// `requests[k + 1]` is `self.rivals[due[k]]`; `detail` is what each took per root-zone entry.
    fn attribute_roots(&mut self, requests: &[(RootZone, f32, f32, f32)], detail: &[Vec<(f32, f32)>], due: &[usize]) {
        self.root_rivals.clear();
        self.player_root_share = 1.0;
        let Some((own, _, _, _)) = requests.first() else { return };
        let mut mine = vec![false; self.soil.nx * self.soil.nz * LAYERS];
        for &(i, l, _) in &own.cells {
            mine[i * LAYERS + l] = true;
        }
        let drawn: Vec<f32> = requests
            .iter()
            .zip(detail)
            .map(|((zone, _, _, _), t)| zone.cells.iter().zip(t).filter(|((i, l, _), _)| mine[i * LAYERS + l]).map(|(_, w)| w.0).sum())
            .collect();
        let total: f32 = drawn.iter().sum();
        if total <= 1e-9 {
            return;
        }
        self.player_root_share = (drawn[0] / total).clamp(0.0, 1.0);
        for (k, &i) in due.iter().enumerate() {
            let share = drawn[k + 1] / total;
            if share > 0.01 {
                self.root_rivals.push((self.rivals[i].id, share));
            }
        }
        self.root_rivals.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    }

    /// Log frost damage to the player's leaves: always on a LateFrost event, otherwise at most
    /// once every six days when young leaves were nipped or leaves were lost.
    fn frost_note(&mut self, temp_min: f32) {
        let r = self.player.report.clone();
        if r.frost_tender == 0 && r.frost_lost == 0 {
            return;
        }
        let day = self.climate.day;
        let late_frost = self.hazards.current.as_ref().is_some_and(|h| h.kind == HazardKind::LateFrost);
        if !late_frost && self.events.iter().rev().take_while(|e| e.day + 6 > day).any(|e| e.text.starts_with("Frost damaged")) {
            return;
        }
        let young = if r.frost_tender > 0 { format!(" ({} tender)", r.frost_tender) } else { String::new() };
        let lost = if r.frost_lost > 0 { format!("; {} fell", r.frost_lost) } else { String::new() };
        let noun = if r.frost_damaged == 1 { "leaf" } else { "leaves" };
        self.log(format!("Frost damaged {} {noun} at {:.0} C{young}{lost}.", r.frost_damaged, temp_min));
    }

    /// Which taller rivals shade the player's plant today, and the canopy-war warning the first
    /// time one does so seriously. Cheap geometry: crown overlap overhead, or the crown's noon
    /// shadow falling onto the plant from the south, scaled by how dense the crown is.
    fn update_shade_rivals(&mut self) {
        self.shade_rivals.clear();
        if !self.player.alive {
            return;
        }
        let p = &self.player;
        let o = p.origin;
        let ph = p.height();
        // Reach of the plant's own canopy around its stem.
        let pr = p.living().filter_map(|(_, x)| x.leaf.as_ref()).map(|l| ((l.pos.x - o.x).powi(2) + (l.pos.z - o.z).powi(2)).sqrt()).fold(0.15f32, f32::max);
        let elev = self.climate.noon_elevation.clamp(0.2, 1.5);
        for r in self.rivals.iter().filter(|r| r.alive && r.leaf_area > 0.0 && r.height > ph * 0.7) {
            let reach = r.crown_r + pr;
            let (dx, dz) = (r.x - o.x, r.z - o.z);
            // Shadows fall north (toward -z) by how high the crown stands above the plant's middle.
            let above = (r.height - r.crown_depth() * 0.5 - ph * 0.5).max(0.0);
            let shift = above / elev.tan();
            let overhead = (dx * dx + dz * dz).sqrt();
            let shadow = (dx * dx + (dz - shift).powi(2)).sqrt();
            let overlap = (1.0 - overhead.min(shadow) / reach).clamp(0.0, 1.0);
            let shade = overlap * (1.0 - (-EXTINCTION_K * r.lai()).exp());
            if shade > SHADE_NOTE {
                self.shade_rivals.push((r.id, shade));
            }
        }
        self.shade_rivals.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        self.shade_rivals.truncate(5);
        if self.canopy_war_announced {
            return;
        }
        let war = self.shade_rivals.iter().filter(|(_, s)| *s >= CANOPY_WAR_SHADE).find_map(|&(id, s)| self.rivals.iter().find(|r| r.id == id && r.height > ph + 0.5).map(|r| (r, s)));
        if let Some((r, s)) = war {
            let name = self.species.get(r.species as usize).map(|sp| sp.name.clone()).unwrap_or_default();
            let text = format!(
                "Canopy war: {} {name} {} ({:.1} m tall, you are {:.1} m) is shading your plant, taking about {:.0}% of its light. Outgrow it, reach sideways into the light, or learn to live in its shade.",
                if starts_with_vowel(&name) { "an" } else { "a" },
                r.form_name(),
                r.height,
                ph,
                s * 100.0
            );
            self.canopy_war_announced = true;
            self.log(text);
        }
    }

    /// Fold today's shade and root sharing into each neighbour's running averages. Root shares
    /// are only known for neighbours that updated today (distant ones skip days), so the others
    /// keep their averages until they do.
    fn update_pressure(&mut self) {
        if !self.player.alive {
            self.pressure.clear();
            return;
        }
        let day = self.climate.day;
        for &(id, _) in self.shade_rivals.iter().chain(self.root_rivals.iter()) {
            if !self.pressure.iter().any(|p| p.id == id) {
                self.pressure.push(Pressure { id, ..Default::default() });
            }
        }
        let today = |list: &[(u32, f32)], id: u32| list.iter().find(|x| x.0 == id).map_or(0.0, |x| x.1);
        let rivals = &self.rivals;
        let (shade, roots) = (&self.shade_rivals, &self.root_rivals);
        self.pressure.retain_mut(|p| {
            let Some(r) = rivals.iter().find(|r| r.id == p.id && r.alive) else { return false };
            let s = today(shade, p.id);
            p.shade += (s - p.shade) * PRESSURE_FAST;
            p.shade_slow += (s - p.shade_slow) * PRESSURE_SLOW;
            if r.last_update == day {
                let w = today(roots, p.id);
                p.root += (w - p.root) * PRESSURE_FAST;
                p.root_slow += (w - p.root_slow) * PRESSURE_SLOW;
            }
            p.shade.max(p.shade_slow).max(p.root).max(p.root_slow) >= PRESSURE_GONE
        });
    }

    /// The Neighbourhood ledger: the neighbours shading your plant most over the last week
    /// (`roots` false), or taking most of your soil water (`roots` true), with their trend.
    pub fn ledger(&self, roots: bool) -> Vec<LedgerRow> {
        let mut rows: Vec<LedgerRow> = self
            .pressure
            .iter()
            .map(|p| if roots { (p.id, p.root, p.root_slow) } else { (p.id, p.shade, p.shade_slow) })
            .filter(|&(_, now, _)| now >= LEDGER_MIN)
            .map(|(id, now, slow)| LedgerRow { id, now, trend: Trend::of(now, slow) })
            .collect();
        rows.sort_by(|a, b| b.now.partial_cmp(&a.now).unwrap_or(std::cmp::Ordering::Equal));
        rows.truncate(LEDGER_ROWS);
        rows
    }

    /// One line on what the plant did in the season that just ended.
    fn season_summary(&self, season: &str) -> String {
        let s = &self.season_stats;
        let p = &self.player;
        let mut text = format!(
            "{season} summary: {:+.2} m tall, {:+.1} g net sugar, {} new phytomers, {} leaves lost",
            p.height() - s.start_height,
            s.net_sugar,
            s.new_phytomers,
            s.leaves_lost
        );
        if s.branches_snapped > 0 {
            text += &format!(", {} branches snapped", s.branches_snapped);
        }
        text += &format!(", stores {:.1} / {:.1} g needed.", p.root_sugar + p.shoot_sugar(), p.rest_need());
        text
    }

    fn return_litter(&mut self, x: f32, z: f32, grams_c: f32) {
        if grams_c <= 0.0 {
            return;
        }
        if let Some((cx, cz)) = self.soil.cell_at(x, z) {
            let i = self.soil.idx(cx, cz);
            self.soil.organic[i] += grams_c / (CELL * CELL);
        }
    }

    /// Seeding (late summer in the woodland, the early wet season in the rainforest): healthy,
    /// mature rivals scatter seed; seedlings appear in the gaps.
    fn reproduce(&mut self) {
        let doy = self.climate.day_of_year();
        let (from, to) = self.biome().params().rivals.seed_doys;
        if !(from..=to).contains(&doy) {
            return;
        }
        let alive = self.rivals.iter().filter(|r| r.alive).count();
        if alive >= MAX_RIVALS {
            return;
        }
        let year = self.climate.year();
        let mut babies = Vec::new();
        let mut line = Vec::new();
        for r in self.rivals.iter_mut() {
            if !r.alive || r.seeded_year == year || r.age < 200.0 || r.health < 0.7 || r.reserve < 0.5 {
                continue;
            }
            r.seeded_year = year;
            let n = (r.traits.fecundity * (1.0 + r.leaf_area * 0.5)).min(4.0) as usize + 1;
            if let Some(l) = &r.lineage {
                // Your line seeds once grown (a seedling makes no seed), and its seeds travel its species' way and lie in the soil like yours.
                let min_age = if r.body.is_low() { 365.0 } else { 730.0 };
                if r.age > min_age && r.height >= r.body.allometry().establish_height * 0.3 {
                    let profile = super::offspring::ParentProfile::from_rival(r, l, &self.species);
                    line.push((profile, r.dna.clone(), r.id, l.generation, Vec3::new(r.x, r.height, r.z), r.crown_r, n as u32 * 3));
                }
                continue;
            }
            for _ in 0..n {
                babies.push((r.x, r.z, r.species, r.dna.clone(), r.crown_r));
            }
        }
        for (profile, dna, id, generation, at, crown, n) in line {
            let spores = profile.ways.pollination == Pollination::Spores;
            self.shed_seeds_for(&profile, &dna, id, generation, at, crown, n, spores);
        }
        let h = self.half_extent() - 0.2;
        let mut made = 0;
        for (x, z, sp, dna, cr) in babies {
            if alive + made >= MAX_RIVALS {
                break;
            }
            let dist = self.rng.random_range(0.3..(1.5 + cr * 2.0));
            let ang: f32 = self.rng.random_range(0.0..std::f32::consts::TAU);
            let (nx, nz) = ((x + ang.cos() * dist).clamp(-h, h), (z + ang.sin() * dist).clamp(-h, h));
            // Most seeds fail; only those landing in some light survive to sprout.
            let Some((cx, cz)) = self.soil.cell_at(nx, nz) else { continue };
            let gl = self.ground_light[self.soil.idx(cx, cz)];
            if self.rng.random::<f32>() > gl * 0.6 {
                continue;
            }
            let pd = ((nx - self.player.origin.x).powi(2) + (nz - self.player.origin.z).powi(2)).sqrt();
            if pd < 0.15 {
                continue;
            }
            let child = dna.mutated(0.02, &mut self.rng);
            let id = self.next_id;
            self.next_id += 1;
            let mut r = self.new_rival(id, sp, nx, nz, child, 0.0);
            r.last_update = self.climate.day;
            self.rivals.push(r);
            made += 1;
        }
        if made > 0 {
            self.log(format!("{made} rival seedlings sprouted around the plot."));
        }
    }

    pub fn alive_rivals(&self) -> usize {
        self.rivals.iter().filter(|r| r.alive).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::plant::RestPlan;

    #[test]
    fn a_year_runs() {
        let mut w = World::new(42);
        for _ in 0..365 {
            w.step_day();
        }
        assert!(w.alive_rivals() > 0);
        assert!(w.climate.year() >= 2);
        for r in &w.rivals {
            assert!(r.height.is_finite() && r.leaf_area.is_finite() && r.reserve.is_finite());
        }
        assert!(w.player.height().is_finite());
    }

    #[test]
    fn same_seed_same_world() {
        let mut a = World::new(9);
        let mut b = World::new(9);
        for _ in 0..40 {
            a.step_day();
            b.step_day();
        }
        assert_eq!(a.player.living().count(), b.player.living().count());
        assert_eq!(a.alive_rivals(), b.alive_rivals());
    }

    #[test]
    fn a_saved_world_continues_exactly() {
        let mut a = World::new(21);
        for _ in 0..40 {
            a.step_day();
        }
        let text = serde_json::to_string(&a).expect("save");
        let mut b: World = serde_json::from_str(&text).expect("load");
        for _ in 0..40 {
            a.step_day();
            b.step_day();
        }
        assert_eq!(a.player.living().count(), b.player.living().count());
        assert_eq!(a.alive_rivals(), b.alive_rivals());
        assert_eq!(a.climate.day, b.climate.day);
        assert!((a.player.root_sugar - b.player.root_sugar).abs() < 1e-4);
    }

    #[test]
    fn deciduous_rivals_drop_leaves_for_winter() {
        let mut w = World::new(31);
        let foliage = |w: &World| {
            let d: Vec<f32> = w.rivals.iter().filter(|r| r.alive && r.deciduous()).map(|r| r.foliage()).collect();
            d.iter().sum::<f32>() / d.len().max(1) as f32
        };
        // Into the first summer, then into midwinter.
        while w.climate.day_of_year() != 200 {
            w.step_day();
        }
        let summer = foliage(&w);
        while w.climate.day_of_year() != 20 {
            w.step_day();
        }
        let winter = foliage(&w);
        assert!(summer > 0.5, "summer foliage {summer}");
        assert!(winter < 0.15, "winter foliage {winter}");
        assert!(w.alive_rivals() > 100);
    }

    #[test]
    fn gaea_switches() {
        let mut w = World::new(12);
        for _ in 0..30 {
            w.step_day();
        }
        w.gaea.rivals = false;
        w.gaea.seasons = false;
        w.gaea.weather_events = false;
        w.gaea.pests = false;
        let heights: Vec<f32> = w.rivals.iter().map(|r| r.height).collect();
        let doy = w.climate.day_of_year();
        for _ in 0..60 {
            w.step_day();
        }
        assert_eq!(w.climate.day_of_year(), doy);
        assert_eq!(heights, w.rivals.iter().map(|r| r.height).collect::<Vec<f32>>());
        assert!(w.hazards.upcoming.is_none() && w.hazards.current.is_none());
        w.gaea = Default::default();
        w.gaea_event(HazardKind::Storm);
        w.step_day();
        w.step_day();
        assert!(w.events.iter().any(|e| e.text.contains("storm")), "the storm came");
        w.gaea_fill_sugar();
        w.gaea_fill_nitrogen();
        w.gaea_fill_water();
        assert_eq!(w.player.water_status, 1.0);
    }

    #[test]
    fn rainforest_plant_aestivates_and_wakes_with_the_rains() {
        let mut w = World::new_in(8, Biome::Rainforest);
        // Through the first wet season to the dry season, with stores filled so the test is about
        // the rest itself, not about one seedling's luck.
        while !w.climate.dry_season {
            w.step_day();
        }
        assert!(w.player.alive);
        w.gaea_fill_sugar();
        w.gaea.weather_events = false;
        let mut dry_days = 0;
        let mut grew_in_dry = 0;
        while w.climate.dry_season {
            w.step_day();
            assert!(w.player.alive, "the plant survives the dry season with full stores");
            if w.climate.dry_season {
                dry_days += 1;
                assert_eq!(w.player.rest, Rest::Dry);
                grew_in_dry += w.player.report.new_phytomers;
            }
        }
        assert!(dry_days > 60, "dry season of {dry_days} days");
        assert_eq!(grew_in_dry, 0, "no new shoots while aestivating");
        assert_eq!(w.climate.season(), super::super::climate::Season::Wet);
        assert!(w.climate.wet_mm >= 30.0, "the rains ended it");
        let mut grew = 0;
        for _ in 0..40 {
            w.step_day();
            grew += w.player.report.new_phytomers;
        }
        assert_eq!(w.player.rest, Rest::None);
        assert!(grew > 0, "growth resumes with the rains");
        assert!(!w.events.iter().any(|e| e.text.starts_with("Frost")));
    }

    #[test]
    fn drought_deciduous_rivals_drop_leaves_in_the_dry_season() {
        let mut w = World::new_in(31, Biome::Rainforest);
        let foliage = |w: &World| {
            let d: Vec<f32> = w.rivals.iter().filter(|r| r.alive && r.deciduous()).map(|r| r.foliage()).collect();
            (d.iter().sum::<f32>() / d.len().max(1) as f32, d.len())
        };
        let evergreen = w.rivals.iter().filter(|r| !r.deciduous()).count();
        assert!(evergreen * 2 > w.rivals.len(), "mostly evergreen: {evergreen} of {}", w.rivals.len());
        while w.climate.day_of_year() != 190 {
            w.step_day();
        }
        let (wet, n) = foliage(&w);
        assert!(n > 0, "this world has drought-deciduous neighbours");
        while !(w.climate.dry_season && w.climate.season_progress() > 0.5) {
            w.step_day();
        }
        let (dry, _) = foliage(&w);
        assert!(wet > 0.5, "wet season foliage {wet}");
        assert!(dry < 0.15, "dry season foliage {dry}");
    }

    #[test]
    fn a_save_from_before_biomes_loads_as_woodland() {
        let mut a = World::new(21);
        for _ in 0..10 {
            a.step_day();
        }
        // Take out every field added with biomes; put back the old one.
        let mut v = serde_json::to_value(&a).expect("save");
        let climate = v["climate"].as_object_mut().unwrap();
        for k in ["biome", "dry_season", "dry_year", "wet_mm"] {
            assert!(climate.remove(k).is_some(), "{k}");
        }
        let player = v["player"].as_object_mut().unwrap();
        player.remove("rest");
        player.remove("season_rest");
        player.insert("short_days".into(), serde_json::Value::Bool(false));
        let mut b: World = serde_json::from_value(v).expect("old save loads");
        assert_eq!(b.biome(), Biome::Woodland);
        assert_eq!(b.player.season_rest.kind, Rest::Cold);
        for _ in 0..40 {
            a.step_day();
            b.step_day();
        }
        assert_eq!(a.player.living().count(), b.player.living().count());
        assert_eq!(a.climate.day, b.climate.day);
    }

    #[test]
    fn rainforest_world_has_its_own_soil_and_neighbours() {
        let wood = World::new(5);
        let rain = World::new_in(5, Biome::Rainforest);
        let rocks = |w: &World| w.soil.rock.iter().filter(|r| **r).count();
        assert!(rocks(&rain) < rocks(&wood), "fewer rocks: {} vs {}", rocks(&rain), rocks(&wood));
        let n0 = |w: &World| w.soil.nitrogen.iter().map(|n| n[1] + n[2]).sum::<f32>();
        assert!(n0(&rain) < n0(&wood) * 0.5, "poor mineral strata");
        assert_eq!(rain.layer_names()[2], "Laterite");
        assert_eq!(wood.seed_offers(0), rain.seed_offers(0), "the seeds do not depend on the biome");
    }

    #[test]
    fn season_summary_is_logged_when_the_season_changes() {
        let mut w = World::new(17);
        // The game starts in the last days of winter: spring comes within the week.
        let mut summary = None;
        for _ in 0..10 {
            w.step_day();
            if let Some(e) = w.events.iter().find(|e| e.text.contains("summary:")) {
                summary = Some(e.text.clone());
                break;
            }
        }
        let text = summary.expect("a summary when spring begins");
        assert!(text.starts_with("Winter summary:") && text.contains(" m tall") && text.contains("g needed."), "{text}");
        assert!(!text.contains('\u{2014}'), "no em dashes");
        let idx = w.events.iter().position(|e| e.text.contains("summary:")).unwrap();
        assert_eq!(w.events[idx + 1].text, "Spring begins.", "the summary comes just before the new season");
        assert_eq!(w.season_stats.new_phytomers, 0, "counting starts again with the new season");
        assert!(w.season_stats.started && (w.season_stats.start_height - w.player.height()).abs() < 1e-6);
        // A whole spring adds up.
        while w.climate.season() == super::super::climate::Season::Spring {
            w.step_day();
        }
        let spring = w.events.iter().find(|e| e.text.starts_with("Spring summary:")).expect("spring summary");
        assert!(spring.text.contains("new phytomers"), "{}", spring.text);
    }

    #[test]
    fn rest_plan_decides_leaf_fall_in_both_biomes() {
        for biome in Biome::ALL {
            let mut w = World::new_in(4, biome);
            w.gaea.weather_events = false;
            // To the weeks before the rest.
            let before_rest = |w: &World| match biome {
                Biome::Woodland | Biome::Wetland | Biome::Alpine => w.climate.day_of_year() == 230,
                Biome::Rainforest | Biome::Desert => w.climate.days_to_dry_season() == Some(5),
            };
            while !before_rest(&w) {
                w.step_day();
            }
            assert!(w.player.alive);
            w.gaea_fill_sugar();
            let leaves = w.player.leaf_count();
            assert!(leaves > 5, "{biome:?}: {leaves} leaves");
            let text = serde_json::to_string(&w).expect("save");
            let run = |plan: RestPlan| {
                let mut v: World = serde_json::from_str(&text).expect("load");
                v.gaea.weather_events = false;
                v.player.rest_plan = plan;
                // Deep into the rest.
                let deep = |v: &World| match biome {
                    Biome::Woodland | Biome::Wetland | Biome::Alpine => v.climate.day_of_year() == 340,
                    Biome::Rainforest | Biome::Desert => v.climate.dry_season && v.climate.season_progress() > 0.5,
                };
                while !deep(&v) {
                    v.step_day();
                }
                assert!(v.player.alive, "{biome:?} {plan:?}");
                v.player.leaf_count()
            };
            let dropped = run(RestPlan::Drop);
            let kept = run(RestPlan::Keep);
            assert!(dropped * 5 <= leaves, "{biome:?}: dropped down to {dropped} of {leaves}");
            assert!(kept > dropped * 2 + 2, "{biome:?}: kept {kept}, dropped {dropped}, of {leaves}");
        }
    }

    #[test]
    fn rainforest_rivals_seed_in_the_wet_season() {
        for (biome, window) in [(Biome::Rainforest, 100..=120u32), (Biome::Woodland, 230..=250)] {
            let mut w = World::new_in(6, biome);
            w.gaea.weather_events = false;
            let mut seeded = Vec::new();
            for _ in 0..365 {
                w.step_day();
                if w.events.iter().rev().take_while(|e| e.day == w.climate.day).any(|e| e.text.contains("rival seedlings sprouted")) {
                    seeded.push(w.climate.day_of_year());
                }
            }
            assert!(!seeded.is_empty(), "{biome:?} rivals seeded");
            assert!(seeded.iter().all(|d| window.contains(d)), "{biome:?} seeded on {seeded:?}");
        }
    }

    #[test]
    fn root_and_shade_attribution() {
        let mut w = World::new(23);
        for _ in 0..60 {
            w.step_day();
        }
        assert!((0.0..=1.0).contains(&w.player_root_share));
        let total: f32 = w.root_rivals.iter().map(|r| r.1).sum::<f32>() + w.player_root_share;
        assert!(total <= 1.0 + 1e-4, "shares of one pool: {total}");
        assert!(w.root_rivals.windows(2).all(|p| p[0].1 >= p[1].1));
        for (id, s) in w.root_rivals.iter().chain(&w.shade_rivals) {
            assert!(w.rivals.iter().any(|r| r.id == *id && r.alive), "rival {id}");
            assert!(*s > 0.0 && *s <= 1.0);
        }
        // A big tree standing over the plant: named as the shader, and the canopy war begins.
        assert!(!w.canopy_war_announced || w.events.iter().any(|e| e.text.starts_with("Canopy war")));
        w.canopy_war_announced = false;
        let o = w.player.origin;
        let k = w.rivals.iter().position(|r| r.alive && r.body.is_tall()).expect("a tree");
        let r = &mut w.rivals[k];
        r.x = o.x + 0.2;
        r.z = o.z;
        r.height = w.player.height() + 4.0;
        r.crown_r = 1.5;
        r.leaf_area = 20.0;
        let id = r.id;
        w.update_shade_rivals();
        assert_eq!(w.shade_rivals[0].0, id);
        assert!(w.shade_rivals[0].1 >= CANOPY_WAR_SHADE);
        assert!(w.canopy_war_announced);
        let text = &w.events.last().unwrap().text;
        assert!(text.starts_with("Canopy war:") && text.contains("tree") && !text.contains('\u{2014}'), "{text}");
        // Only once.
        let n = w.events.len();
        w.update_shade_rivals();
        assert_eq!(w.events.len(), n);
    }

    #[test]
    fn ledger_names_a_new_shader_as_rising_then_steady() {
        let mut w = World::new(23);
        w.gaea.rivals = false; // the placed tree stays as it is
        w.gaea.weather_events = false;
        for _ in 0..10 {
            w.step_day();
        }
        let o = w.player.origin;
        let k = w.rivals.iter().position(|r| r.alive && r.body.is_tall()).expect("a tree");
        let r = &mut w.rivals[k];
        r.x = o.x + 0.2;
        r.z = o.z;
        r.height = w.player.height() + 4.0;
        r.crown_r = 1.5;
        r.leaf_area = 20.0;
        let id = r.id;
        for _ in 0..5 {
            w.step_day();
        }
        let rows = w.ledger(false);
        assert_eq!(rows[0].id, id, "{rows:?}");
        assert_eq!(rows[0].trend, Trend::Rising);
        assert!(rows.len() <= LEDGER_ROWS && rows.windows(2).all(|p| p[0].now >= p[1].now));
        for _ in 0..150 {
            w.step_day();
        }
        let rows = w.ledger(false);
        assert_eq!(rows[0].id, id);
        assert_eq!(rows[0].trend, Trend::Steady, "{rows:?}");
        // Gone: it falls out of the ledger's memory.
        let k = w.rivals.iter().position(|r| r.id == id).unwrap();
        w.rivals[k].die();
        w.step_day();
        assert!(w.pressure.iter().all(|p| p.id != id));
        // Saved and loaded: the averages come back.
        let back: World = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
        assert_eq!(back.pressure.len(), w.pressure.len());
    }

    #[test]
    fn a_save_from_before_0_0_17_loads_and_runs() {
        let mut a = World::new(21);
        a.autopilot = true;
        for _ in 0..30 {
            a.step_day();
        }
        // Take out every field added in 0.0.17.
        let mut v = serde_json::to_value(&a).expect("save");
        let o = v.as_object_mut().unwrap();
        for k in ["canopy_war_announced", "season_stats"] {
            assert!(o.remove(k).is_some(), "{k}");
        }
        for k in ["rest_plan_mode", "defence_mode", "reserve_mode", "toxin_mode"] {
            assert!(v["autopilot_state"].as_object_mut().unwrap().remove(k).is_some(), "{k}");
        }
        let player = v["player"].as_object_mut().unwrap();
        for k in ["hardiness", "rest_plan", "defence", "reserve", "toxin"] {
            assert!(player.remove(k).is_some(), "{k}");
        }
        let report = player["report"].as_object_mut().unwrap();
        for k in ["frost_damaged", "frost_tender", "frost_lost"] {
            assert!(report.remove(k).is_some(), "{k}");
        }
        for ph in player["phytomers"].as_array_mut().unwrap() {
            assert!(ph.as_object_mut().unwrap().remove("strain").is_some());
        }
        let mut b: World = serde_json::from_value(v).expect("old save loads");
        assert_eq!(b.player.rest_plan, RestPlan::Auto);
        assert_eq!(b.player.hardiness, 0.5);
        assert_eq!((b.player.defence, b.player.reserve), (0.0, 0.5));
        assert!(!b.season_stats.started && !b.canopy_war_announced);
        for _ in 0..400 {
            b.step_day();
        }
        assert!(b.season_stats.started);
        assert!(b.player.height().is_finite() && b.player.root_sugar.is_finite());
        assert!((0.0..=1.0).contains(&b.player.hardiness));
        assert!(b.player.phytomers.iter().all(|p| p.strain.is_finite()));
    }

    #[test]
    fn planting_a_chosen_seed() {
        let mut w = World::new(3);
        let offers = w.seed_offers(0);
        assert_eq!(offers.len(), 3);
        assert_ne!(offers, w.seed_offers(1));
        let rivals = w.alive_rivals();
        w.plant_player(offers[1].clone(), "  ");
        assert_eq!(w.player.dna, offers[1]);
        assert_eq!(w.player_name, DEFAULT_NAME);
        assert_eq!(w.alive_rivals(), rivals);
        w.plant_player(offers[0].clone(), "Fern");
        assert_eq!(w.player_name, "Fern");
        assert!(w.events.last().unwrap().text.starts_with("Fern"));
    }

    #[test]
    fn root_toxins_weaken_small_neighbours_and_cost_sugar() {
        let mut w = World::new(31);
        for _ in 0..120 {
            w.step_day();
        }
        let o = w.player.origin;
        // A small neighbour at the roots and a big tree just as close.
        let small = w.rivals.iter().position(|r| r.alive && !r.body.is_tall()).expect("a small plant");
        let big = w.rivals.iter().position(|r| r.alive && r.body.is_tall()).expect("a tree");
        for (k, h) in [(small, 0.3f32), (big, w.player.height() + 6.0)] {
            let r = &mut w.rivals[k];
            r.x = o.x + 0.1;
            r.z = o.z + 0.1 + k as f32 * 0.01;
            r.height = h;
            r.health = 1.0;
        }
        let rest = Rest::None;
        let (small_before, big_before, sugar_before) = (w.rivals[small].health, w.rivals[big].health, w.player.root_sugar);
        w.player.toxin = 0.0;
        w.allelopathy_step(rest);
        assert_eq!((w.rivals[small].health, w.player.root_sugar), (small_before, sugar_before), "off means nothing happens");
        w.player.toxin = 1.0;
        w.player.root_sugar = 5.0;
        w.allelopathy_step(rest);
        assert!(w.rivals[small].health < small_before - 0.005, "small plant {}", w.rivals[small].health);
        assert!(w.rivals[big].health > w.rivals[small].health, "the tall tree is hurt less");
        assert!(w.rivals[big].health >= big_before - 1e-6, "a plant far taller than you is untouched");
        assert!(w.player.root_sugar < 5.0, "it costs sugar");
        assert!(w.poisoned >= 1);
        // Nothing during a rest, and nothing when the roots cannot pay.
        let h = w.rivals[small].health;
        w.allelopathy_step(Rest::Cold);
        assert_eq!(w.rivals[small].health, h);
        w.player.root_sugar = 0.0;
        w.allelopathy_step(rest);
        assert_eq!(w.rivals[small].health, h);
    }

    /// A world after 120 days with a small neighbour right at your roots and Toxin at full.
    fn toxin_world(strength: f32) -> (World, usize) {
        let mut w = World::new(31);
        for _ in 0..120 {
            w.step_day();
        }
        let o = w.player.origin;
        let small = w.rivals.iter().position(|r| r.alive && !r.body.is_tall()).expect("a small plant");
        let r = &mut w.rivals[small];
        r.x = o.x + 0.1;
        r.z = o.z + 0.1;
        r.height = 0.3;
        r.health = 1.0;
        w.player.toxin = 1.0;
        w.player.root_sugar = 5.0;
        w.player.traits.toxin_strength = strength;
        (w, small)
    }

    #[test]
    fn strong_toxins_harm_more_a_day() {
        let ((mut mild, a), (mut strong, b)) = (toxin_world(0.0), toxin_world(1.0));
        mild.allelopathy_step(Rest::None);
        strong.allelopathy_step(Rest::None);
        let (hm, hs) = (1.0 - mild.rivals[a].health, 1.0 - strong.rivals[b].health);
        assert!(hs > hm * 2.0, "harm: strong {hs} against mild {hm}");
    }

    #[test]
    fn strong_toxins_cost_more_sugar_and_slow_your_own_fungus() {
        let ((mut mild, _), (mut strong, _)) = (toxin_world(0.0), toxin_world(1.0));
        mild.allelopathy_step(Rest::None);
        strong.allelopathy_step(Rest::None);
        let (cm, cs) = (5.0 - mild.player.root_sugar, 5.0 - strong.player.root_sugar);
        assert!(cs > cm * 1.5, "sugar: strong {cs} against mild {cm}");
        // The fungus gives less nitrogen to a plant whose strong toxins leak into its soil.
        let got = |strength: f32| {
            let mut w = World::new(21);
            while !w.fungus.met() {
                w.step_day();
            }
            w.fungus.suitor = None;
            w.player.root_sugar = 50.0;
            w.player.root_mass = 1.0;
            w.player.trade = 1.0;
            w.player.toxin = 1.0;
            w.player.traits.toxin_strength = strength;
            w.fungus_step(Rest::None);
            w.fungus.today.got
        };
        let (middle, strongest) = (got(0.5), got(1.0));
        assert!(strongest < middle * 0.6, "nitrogen from the fungus: {strongest} against {middle}");
    }

    #[test]
    fn the_first_snails_come_to_a_small_plant_once() {
        let mut w = World::new(9);
        w.autopilot = false;
        let mut forecast = None;
        for _ in 0..80 {
            w.step_day();
            if forecast.is_none() && w.hazards.upcoming.as_ref().is_some_and(|h| h.kind == HazardKind::Grazers) {
                forecast = Some(w.climate.day);
            }
        }
        let day = forecast.expect("the first snails were forecast");
        assert!((30..=60).contains(&day), "forecast on day {day}");
        assert!(w.early_grazers_done);
        assert!(w.events.iter().any(|e| e.text.starts_with("Snails and slugs are gathering")));
        assert!(w.events.iter().any(|e| e.text.contains("Snails are crawling") || e.text.contains("Snails have found")));
        assert!(w.player.alive);
        // Pests off: no snails.
        let mut q = World::new(9);
        q.gaea.pests = false;
        for _ in 0..80 {
            q.step_day();
        }
        assert!(!q.events.iter().any(|e| e.text.contains("nails")));
    }

    #[test]
    fn sprout_sites_move_the_seed_and_clear_room() {
        use super::super::site::Site;
        for biome in [Biome::Woodland, Biome::Rainforest] {
            let mut w = World::new_in(11, biome);
            let home = w.player.origin;
            for site in [Site::Shade, Site::Rock, Site::Clearing] {
                assert!(w.set_site(site), "{biome:?} has a {site:?} spot");
                let o = w.player.origin;
                assert!(w.rivals.iter().all(|r| ((r.x - o.x).powi(2) + (r.z - o.z).powi(2)).sqrt() >= 0.4 - 1e-4), "room around the seed");
                let (cx, cz) = w.soil.cell_at(o.x, o.z).unwrap();
                assert!(!w.soil.rock[w.soil.idx(cx, cz)]);
                match site {
                    Site::Shade => assert!(w.rivals.iter().any(|r| r.alive && r.height > 1.0 && ((r.x - o.x).powi(2) + (r.z - o.z).powi(2)).sqrt() < r.crown_r), "{biome:?}: under a crown"),
                    Site::Rock => {
                        let rocks = (cz - 1..=cz + 1).flat_map(|z| (cx - 1..=cx + 1).map(move |x| (x, z))).filter(|&(x, z)| w.soil.rock[w.soil.idx(x, z)]).count();
                        assert!(rocks >= 2, "{biome:?}: beside rock");
                    }
                    Site::Clearing => assert_eq!(o, home),
                }
                assert!(w.player.alive && w.player.living().count() >= 1);
            }
            // The chosen seed still plants, and the world runs.
            w.set_site(Site::Shade);
            let dna = w.seed_offers(0)[0].clone();
            w.plant_player(dna, "T");
            for _ in 0..40 {
                w.step_day();
            }
            assert!(w.player.alive);
        }
    }

    #[test]
    fn roots_explore_the_soil_and_name_finds() {
        let mut w = World::new(13);
        assert!(!w.is_explored(0) || w.explored_share() > 0.0);
        let start = w.explored_share();
        assert!(start > 0.0 && start < 0.2, "a small patch is known at the start: {start}");
        let mut notes = 0;
        for _ in 0..400 {
            w.step_day();
            notes = w.events.iter().filter(|e| e.text.starts_with("Your roots sense")).count();
        }
        assert!(w.explored_share() > start, "roots grew, so more is known");
        assert!(w.explored_share() < 1.0, "not the whole plot");
        assert!(notes >= 1, "a find was named");
        // Cells around the stem are known; far ones are not; an old save knows everything.
        let o = w.player.origin;
        let (cx, cz) = w.soil.cell_at(o.x, o.z).unwrap();
        assert!(w.is_explored(w.soil.idx(cx, cz)));
        w.explored.clear();
        assert!(w.is_explored(0) && w.explored_share() == 1.0);
        // Sites and planting start the map afresh.
        let mut v = World::new(13);
        for _ in 0..200 {
            v.step_day();
        }
        let before = v.explored_share();
        v.set_site(super::super::site::Site::Rock);
        assert!(v.explored_share() < before);
    }

    #[test]
    fn rainforest_neighbours_are_real_species_of_their_form() {
        let mut w = World::new_in(12, Biome::Rainforest);
        let names: Vec<&str> = w.species.iter().map(|s| s.name.as_str()).collect();
        for s in &w.species {
            let c = catalog_by_binomial(&s.name).expect("every rainforest species is from the simulation catalog");
            assert_eq!(s.body, Some(c.body));
            assert_eq!(s.common, c.common);
        }
        let mut uniq = names.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), names.len(), "a different species each: {names:?}");
        for r in &w.rivals {
            assert_eq!(Some(r.body), w.species_body(r.species), "a plant grows in its species' body");
        }
        // Seedlings keep their species' body too.
        for _ in 0..800 {
            w.step_day();
        }
        assert!(w.rivals.iter().all(|r| Some(r.body) == w.species_body(r.species)));
        // The same world comes out the same (the choice does not draw on the random stream).
        let a = World::new_in(12, Biome::Rainforest);
        assert_eq!(
            a.species.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            World::new_in(12, Biome::Rainforest).species.iter().map(|s| s.name.as_str()).collect::<Vec<_>>()
        );
        // An older save without body/species gets them on loading; woodland has procedural species.
        let mut old = World::new_in(12, Biome::Rainforest);
        for s in &mut old.species {
            s.body = None;
            s.ways = None;
            s.common.clear();
            s.flora = None;
            s.name = "Velora cantis".to_string();
        }
        old.assign_flora();
        assert!(old.species.iter().all(|s| s.body.is_some() && s.name != "Velora cantis"));
        let wood = World::new_in(12, Biome::Woodland);
        assert!(wood.species.iter().all(|s| s.body.is_none()));
    }
}
