//! The world: climate, soil, light, the player's plant and the rivals, stepped one day at a time.

use super::climate::Climate;
use super::dna::Dna;
use super::events::{HazardKind, Hazards};
use super::light::LightField;
use super::plant::Plant;
use super::autopilot::AutopilotState;
use super::rival::{species_name, Rival};
use super::soil::{share_uptake, Soil};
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
/// The player's plant has no species name: what it becomes is open.
pub const DEFAULT_NAME: &str = "Your plant";

fn germination_text(name: &str) -> String {
    if name == DEFAULT_NAME { "Your seed germinates in a clearing.".to_string() } else { format!("{name} germinates in a clearing.") }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Species {
    pub name: String,
    pub dna: Dna,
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
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let soil = Soil::generate(GRID, GRID, CELL, rng.random());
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
        let player = Plant::new(player_dna, origin);
        let mut w = Self {
            gaea: Default::default(),
            seed,
            rng,
            climate: Climate::new(),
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
        };
        w.populate();
        w.player.refresh_geometry();
        w.log(germination_text(&w.player_name));
        w
    }

    /// Three seeds the player can choose from. `round` counts rerolls. Uses its own random
    /// stream so the world itself stays the same whatever the player picks.
    pub fn seed_offers(&self, round: u32) -> Vec<Dna> {
        let mut rng = ChaCha8Rng::seed_from_u64(self.seed ^ 0x5EED_5EED ^ (round as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        (0..3).map(|_| Dna::random(&mut rng)).collect()
    }

    /// Put the chosen seed in the ground. Only meant for day 0, before the first step.
    pub fn plant_player(&mut self, dna: Dna, name: &str) {
        let origin = self.player.origin;
        self.player = Plant::new(dna, origin);
        self.player.refresh_geometry();
        let name = name.trim();
        self.player_name = if name.is_empty() { DEFAULT_NAME.to_string() } else { name.to_string() };
        self.events.clear();
        let text = germination_text(&self.player_name);
        self.log(text);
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
        // A handful of species, each a lineage of mutated individuals.
        for _ in 0..7 {
            let dna = Dna::random(&mut self.rng);
            let name = species_name(&dna);
            self.species.push(Species { name, dna });
        }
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
            let mut r = Rival::new(id, sp as u32, x, z, dna, age);
            r.last_update = 0;
            self.rivals.push(r);
            placed += 1;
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
        self.climate.advance(&mut self.rng);
        let day = self.climate.day;
        let first_day = self.hazards.advance(day, &mut self.rng);
        self.apply_weather_events();
        let c = self.climate.clone();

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

        self.soil.step(c.rain, c.temp, c.vpd, &self.ground_light);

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
        let got = share_uptake(&mut self.soil, &requests);

        let was_alive = self.player.alive;
        let before = self.player.living().count();
        self.player.step(got[0].0, got[0].1, c.par, c.temp, c.short_days(), &mut self.rng, &self.light);
        if self.player.living().count() != before || self.player.report.new_phytomers > 0 {
            self.version += 1;
        }
        self.version += 1; // leaf colours and sizes change daily
        self.return_litter(p.x, p.z, self.player.litter);
        if was_alive && !self.player.alive {
            self.log("Your plant has died.".into());
        }

        for (k, &i) in due.iter().enumerate() {
            let dt = (day - self.rivals[i].last_update) as f32;
            let (wg, ng) = got[k + 1];
            let r = &mut self.rivals[i];
            r.step(dt, wg, ng, c.par, c.temp, c.short_days());
            r.last_update = day;
            let (x, z, lit, dead) = (r.x, r.z, r.litter, !r.alive);
            self.return_litter(x, z, lit);
            if dead {
                let name = &self.species[self.rivals[i].species as usize].name;
                let form = self.rivals[i].form_name();
                let d = ((x - p.x).powi(2) + (z - p.z).powi(2)).sqrt();
                if d < 4.0 || self.rivals[i].height > 2.0 {
                    let msg = format!("A {} {form} ({:.1} m tall, {:.0} m away) has died.", name, self.rivals[i].height, d);
                    self.log(msg);
                }
            }
        }

        self.event_effects(first_day);
        // Gaea: switched-off events end now.
        let off = |k: HazardKind, g: &super::gaea::Gaea| if k == HazardKind::Aphids { !g.pests } else { !g.weather_events };
        let g = self.gaea;
        if self.hazards.current.as_ref().is_some_and(|h| off(h.kind, &g)) {
            self.hazards.current = None;
        }
        if self.hazards.upcoming.as_ref().is_some_and(|h| off(h.kind, &g)) {
            self.hazards.upcoming = None;
        }
        if let Some(text) = self.hazards.roll(day, c.day_of_year(), &mut self.rng, g.weather_events, g.pests) {
            self.log(text);
        }
        self.winter_warning();
        if self.gaea.rivals {
            self.reproduce();
        }
        // Season change notes.
        if c.day_of_year() == 79 || c.day_of_year() == 172 || c.day_of_year() == 265 || c.day_of_year() == 355 {
            self.log(format!("{} begins.", c.season().name()));
        }
        if c.temp_min < -2.0 && self.events.last().is_none_or(|e| !e.text.starts_with("Frost")) {
            self.log(format!("Frost: {:.0} C tonight.", c.temp_min));
        }
        // Remove long-dead rivals occasionally to keep the list compact.
        if day % 30 == 0 {
            self.rivals.retain(|r| r.alive);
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
            HazardKind::Aphids => {}
        }
    }

    fn event_effects(&mut self, first_day: bool) {
        let Some(h) = self.hazards.current.clone() else { return };
        if !first_day {
            return;
        }
        match h.kind {
            HazardKind::Storm => {
                let broken = self.player.storm(h.strength, &mut self.rng);
                self.version += 1;
                let msg = if broken == 0 {
                    "The storm passed. Your stems held.".to_string()
                } else {
                    format!("The storm snapped {broken} of your branches. Thicker stems would have held.")
                };
                self.log(msg);
                // Tall, weakened rivals may topple, opening gaps in the canopy.
                let mut fell = Vec::new();
                for r in self.rivals.iter_mut().filter(|r| r.alive && r.height > 2.0) {
                    let p = 0.08 * h.strength * (1.3 - r.health).max(0.0);
                    if self.rng.random::<f32>() < p {
                        r.die();
                        fell.push((r.height, ((r.x - self.player.origin.x).powi(2) + (r.z - self.player.origin.z).powi(2)).sqrt()));
                    }
                }
                for (hgt, d) in fell {
                    self.log(format!("A {:.1} m rival toppled in the storm, {:.0} m from you. Light floods the gap.", hgt, d));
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
        }
    }

    /// In autumn, warn if the stores look too thin for winter: the player still has time to act.
    fn winter_warning(&mut self) {
        let doy = self.climate.day_of_year();
        if !(doy == 235 || doy == 265 || doy == 295) || !self.player.alive {
            return;
        }
        let have = self.player.root_sugar + self.player.shoot_sugar();
        let need = self.player.winter_need();
        if have < need {
            self.log(format!(
                "Your stores ({:.1} g sugar) look thin for winter (about {:.1} g needed). Pruning bare or shaded branches cuts upkeep.",
                have, need
            ));
        }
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

    /// Late-summer seeding: healthy, mature rivals scatter seed; seedlings appear in the gaps.
    fn reproduce(&mut self) {
        let doy = self.climate.day_of_year();
        if !(230..=250).contains(&doy) {
            return;
        }
        let alive = self.rivals.iter().filter(|r| r.alive).count();
        if alive >= MAX_RIVALS {
            return;
        }
        let year = self.climate.year();
        let mut babies = Vec::new();
        for r in self.rivals.iter_mut() {
            if !r.alive || r.seeded_year == year || r.age < 200.0 || r.health < 0.7 || r.reserve < 0.5 {
                continue;
            }
            r.seeded_year = year;
            let n = (r.traits.fecundity * (1.0 + r.leaf_area * 0.5)).min(4.0) as usize + 1;
            for _ in 0..n {
                babies.push((r.x, r.z, r.species, r.dna.clone(), r.crown_r));
            }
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
            let mut r = Rival::new(id, sp, nx, nz, child, 0.0);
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
}
