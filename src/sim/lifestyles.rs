//! Special plant lifestyles and aerial nutrition:
//! 1. Aerial dust & raindrop foliar nitrogen ("aerial snow"): every living leaf catches a tiny
//!    ambient trickle of airborne dust and dissolved nitrogen washed down by raindrops — enough
//!    for thrifty air plants (`Habit::Epiphyte`) to scrape by, never enough alone for fast growth.
//! 2. Carnivorous traps (`Plant::traps`): leaf-tip pitcher traps spend nectar sugar and digestive
//!    fluid to lure and digest insects on warm days (strongest in Wetland bogs and Rainforest,
//!    boosted when aphids swarm), trading off 12% flat-leaf photosynthesis and occasionally
//!    catching shy insect pollinators while flowering.
//! 3. Root parasitism (`Plant::parasite` & parasitic rivals): haustoria tap overlapping neighbour
//!    roots for sugar, nitrogen and water (weakening solo soil uptake and backfiring on Chemical
//!    Bully hosts), while opportunistic rival root leeches tap your roots unless you steer away
//!    or burn their haustoria off with Toxin.

use super::biome::{Biome, Rest};
use super::genes::Gene;
use super::rival::Rival;
use super::world::World;

/// Dry airborne dust nitrogen caught per m² of living leaf per day, g N.
pub const AERIAL_DUST_N_PER_M2: f32 = 0.00018;
/// Raindrop-washed dissolved nitrogen per m² of living leaf on a 10 mm rain day, g N.
pub const AERIAL_RAIN_N_PER_M2: f32 = 0.00060;
/// Epiphytic air plants (trichomes and rosette tanks) catch this many times more aerial snow.
pub const EPIPHYTE_CATCH_MULT: f32 = 4.5;
/// Pitcher/trap leaves also catch extra rainwash and detritus in their cups.
pub const TRAP_CATCH_MULT: f32 = 1.8;

/// Base insect-protein nitrogen yielded per gram of nectar/enzyme sugar spent by traps, g N / g C.
pub const INSECT_N_PER_SUGAR: f32 = 0.26;

/// Persistent notes and daily telemetry for aerial catch, carnivory, and root parasitism.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Lifestyles {
    /// Logged once the first time a rival root leech attaches haustoria to your roots.
    pub leech_noted: bool,
    /// Logged once the first time your haustoria tap into a toxic Chemical Bully host.
    pub bully_burn_noted: bool,
    /// Atmospheric dust + raindrop nitrogen caught on your leaves today, g N.
    #[serde(skip)]
    pub today_aerial_n: f32,
    /// Insect nitrogen digested by carnivorous traps today, g N.
    #[serde(skip)]
    pub today_insect_n: f32,
    /// Host neighbour id your haustoria tapped today, if any.
    #[serde(skip)]
    pub tapped_host: Option<u32>,
    /// Whether the tapped host's root toxins burned your haustoria today.
    #[serde(skip)]
    pub host_burned: bool,
    #[serde(skip)]
    pub stolen_sugar: f32,
    #[serde(skip)]
    pub stolen_n: f32,
    /// Living rival root leeches draining your roots today: (rival id, sugar drained g C).
    #[serde(skip)]
    pub leeches: Vec<(u32, f32)>,
}

impl Rival {
    /// Opportunistic root-hemiparasitic neighbours: light on their own root investment, wide in
    /// foraging reach, tapping overlapping roots instead of building deep solo root systems.
    pub fn is_parasite(&self) -> bool {
        self.body.nutrients.parasitic
            || (self.lineage.is_none()
                && self.dna.value(Gene::RootShare) < 0.36
                && self.dna.value(Gene::ForagingReach) > 0.56)
    }
}

pub fn biome_insect_abundance(b: Biome) -> f32 {
    match b {
        Biome::Wetland => 1.35,
        Biome::Rainforest => 1.25,
        Biome::Woodland => 1.00,
        Biome::Alpine => 0.65,
        Biome::Desert => 0.55,
    }
}

impl World {
    /// Daily step for aerial dust/raindrop nitrogen, carnivorous insect traps, and root parasitism.
    pub fn lifestyles_step(&mut self, rest: Rest, rain: f32, temp: f32) {
        self.lifestyles.today_aerial_n = 0.0;
        self.lifestyles.today_insect_n = 0.0;
        self.lifestyles.tapped_host = None;
        self.lifestyles.host_burned = false;
        self.lifestyles.stolen_sugar = 0.0;
        self.lifestyles.stolen_n = 0.0;
        self.lifestyles.leeches.clear();

        if !self.player.alive {
            return;
        }

        // 1. Aerial dust & raindrop foliar nitrogen ("aerial snow").
        // Epiphyte and carnivorous trap catch bonuses stack independently.
        let leaf_area = self.player.leaf_area();
        if leaf_area > 1e-6 {
            let nut = self.player.body.nutrients;
            let rain_k = (rain.max(0.0) / 10.0).min(1.8);
            let base_n = (AERIAL_DUST_N_PER_M2 + AERIAL_RAIN_N_PER_M2 * rain_k) * leaf_area;
            let mut mult = 1.0f32;
            if nut.epiphyte {
                mult *= EPIPHYTE_CATCH_MULT;
            }
            if nut.carnivorous {
                mult *= TRAP_CATCH_MULT;
            }
            let aerial_n = base_n * mult;
            self.player.n_pool += aerial_n;
            self.player.report.n_got += aerial_n;
            self.lifestyles.today_aerial_n = aerial_n;
            if nut.epiphyte && rain > 0.5 {
                let wet = (rain / 10.0).min(1.0);
                self.player.water_status = (self.player.water_status + 0.09 * wet).min(1.0);
            }
        }

        // 2. Carnivorous traps: spend nectar & enzyme sugar to lure and digest insects on warm days.
        if self.player.traps_active() && rest == Rest::None && temp > 10.0 && leaf_area > 1e-5 {
            let cost = (0.025 + 0.065 * leaf_area).min(self.player.root_sugar * 0.15);
            let warmth = ((temp - 10.0) / 16.0).clamp(0.15, 1.25);
            let biome_k = biome_insect_abundance(self.biome());
            let mut max_pests = 0.0f32;
            for ph in self.player.phytomers.iter_mut().filter(|p| !p.dead) {
                if ph.pests > 0.0 {
                    max_pests = max_pests.max(ph.pests);
                    ph.pests = (ph.pests - 0.035).max(0.0);
                }
            }
            let pest_bonus = 1.0 + 0.70 * max_pests;
            let insect_n = cost * INSECT_N_PER_SUGAR * warmth * biome_k * pest_bonus;
            self.player.root_sugar -= cost;
            self.player.report.respiration += cost;
            self.player.n_pool += insect_n;
            self.player.report.n_got += insect_n;
            self.lifestyles.today_insect_n = insect_n;
        }

        if rest != Rest::None {
            return;
        }

        // 3. Player root parasitism (haustoria): tap the richest overlapping non-lineage neighbour.
        if self.player.body.nutrients.parasitic {
            let p_reach = self.player.root_radius();
            let best = self
                .rivals
                .iter()
                .enumerate()
                .filter(|(_, r)| r.alive && r.lineage.is_none() && r.reserve > 0.15)
                .filter(|(_, r)| self.player.root_distance(r.x, r.z) <= p_reach + r.root_reach().0 * 0.65)
                .max_by(|(_, a), (_, b)| a.reserve.total_cmp(&b.reserve))
                .map(|(idx, r)| (idx, r.id, r.dna.value(Gene::ToxinStrength)));

            if let Some((idx, host_id, host_tox)) = best {
                self.lifestyles.tapped_host = Some(host_id);
                if host_tox > 0.65 {
                    // Chemical Bully sap burns your haustoria!
                    self.lifestyles.host_burned = true;
                    let burn = 0.032f32.min(self.player.root_sugar.max(0.0) * 0.20);
                    self.player.root_sugar -= burn;
                    self.player.report.respiration += burn;
                    if !self.lifestyles.bully_burn_noted {
                        self.lifestyles.bully_burn_noted = true;
                        let title = self.species_title(&self.rivals[idx]);
                        self.log(format!(
                            "Your parasitic haustoria tapped into a {title} — a Chemical Bully! Its toxic sap burns your roots instead of feeding you."
                        ));
                    }
                } else {
                    let pull = self.player.root_mass / (self.player.root_mass + 0.30);
                    let take_c = (0.075 * pull).min(self.rivals[idx].reserve * 0.12);
                    let take_n = (0.012 * pull).min(self.rivals[idx].n_pool * 0.15);
                    self.rivals[idx].reserve -= take_c;
                    self.rivals[idx].n_pool -= take_n;
                    self.rivals[idx].health = (self.rivals[idx].health - 0.004).max(0.05);
                    self.player.root_sugar += take_c;
                    self.player.n_pool += take_n;
                    self.player.report.n_got += take_n;
                    self.player.water_status = (self.player.water_status + 0.10).min(1.0);
                    self.lifestyles.stolen_sugar = take_c;
                    self.lifestyles.stolen_n = take_n;
                }
            }
        }

        // 4. Rival root leeches: opportunistic parasitic neighbours siphon from overlapping player roots.
        let p_reach = self.player.root_radius();
        let p_tox = self.player.toxin.clamp(0.0, 1.0);
        let shield = (1.0 - p_tox * 0.90).max(0.08);
        let mut first_leech: Option<String> = None;
        let leech_indices: Vec<usize> = self
            .rivals
            .iter()
            .enumerate()
            .filter(|(_, r)| r.alive && r.is_parasite())
            .filter(|(_, r)| self.player.root_distance(r.x, r.z) <= p_reach + r.root_reach().0 * 0.55)
            .map(|(k, _)| k)
            .collect();

        for idx in leech_indices {
            if p_tox > 0.20 {
                self.rivals[idx].health = (self.rivals[idx].health - 0.03 * p_tox).max(0.0);
            }
            let avail = (self.player.root_sugar - 0.15).max(0.0);
            let drain = (0.036 * shield).min(avail * 0.10);
            if drain > 1e-5 {
                self.player.root_sugar -= drain;
                self.player.report.respiration += drain;
                self.player.water_status = (self.player.water_status - 0.04 * shield).max(0.15);
                self.rivals[idx].reserve += drain;
                let rid = self.rivals[idx].id;
                self.lifestyles.leeches.push((rid, drain));
                if !self.lifestyles.leech_noted && first_leech.is_none() {
                    first_leech = Some(format!("{} {}", self.species_title(&self.rivals[idx]), self.rivals[idx].form_name()));
                }
            }
        }
        if let Some(who) = first_leech {
            self.lifestyles.leech_noted = true;
            self.log(format!(
                "A parasitic neighbour ({who}) has attached crimson haustoria to your roots, siphoning water and sugar. Steer your roots away in Below or raise Toxin to burn it off."
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::dna::Dna;

    #[test]
    fn aerial_dust_and_raindrops_deliver_minimal_foliar_nitrogen_and_more_to_traps() {
        let mut dry = World::new_in(11, Biome::Rainforest);
        let mut wet = World::new_in(11, Biome::Rainforest);
        dry.lifestyles_step(Rest::None, 0.0, 26.0);
        wet.lifestyles_step(Rest::None, 14.0, 26.0);
        assert!(dry.lifestyles.today_aerial_n > 0.0, "ambient dust delivers minimal trace N");
        assert!(dry.lifestyles.today_aerial_n < 0.002, "ambient dust alone stays minimal");
        assert!(wet.lifestyles.today_aerial_n > dry.lifestyles.today_aerial_n * 2.5, "raindrops wash extra dissolved N onto leaves");

        let mut trapped = World::new_in(11, Biome::Rainforest);
        trapped.player.body.nutrients.carnivorous = true;
        trapped.player.root_sugar = 0.0; // isolate foliar catch from active insect lure
        trapped.lifestyles_step(Rest::None, 14.0, 26.0);
        assert!(trapped.lifestyles.today_aerial_n > wet.lifestyles.today_aerial_n * 1.5, "pitcher cups catch extra rainwash");

        let mut stacked = World::new_in(11, Biome::Rainforest);
        stacked.player.body.nutrients.epiphyte = true;
        stacked.player.body.nutrients.carnivorous = true;
        stacked.player.root_sugar = 0.0;
        stacked.lifestyles_step(Rest::None, 14.0, 26.0);
        assert!(
            stacked.lifestyles.today_aerial_n > trapped.lifestyles.today_aerial_n * 3.0,
            "epiphyte and carnivorous aerial catch stack cleanly"
        );
    }

    #[test]
    fn carnivorous_traps_digest_insects_for_nitrogen_and_clean_aphids_with_biome_scaling() {
        let mut bog = World::new_in(15, Biome::Wetland);
        bog.player.body.nutrients.carnivorous = true;
        bog.player.root_sugar = 2.0;
        bog.player.water_status = 0.9;
        bog.player.phytomers[0].pests = 0.5;

        let mut desert = World::new_in(15, Biome::Desert);
        desert.player = bog.player.clone();

        let n0 = bog.player.n_pool;
        bog.lifestyles_step(Rest::None, 0.0, 24.0);
        desert.lifestyles_step(Rest::None, 0.0, 24.0);

        assert!(bog.lifestyles.today_insect_n > 0.003, "traps digest insect nitrogen: {}", bog.lifestyles.today_insect_n);
        assert!(bog.player.n_pool > n0 + bog.lifestyles.today_aerial_n);
        assert!(bog.player.phytomers[0].pests < 0.5, "traps digest shoot aphids");
        assert!(bog.lifestyles.today_insect_n > desert.lifestyles.today_insect_n * 1.8, "wetland bogs yield more insect prey than desert");
    }

    #[test]
    fn player_haustoria_steal_from_hosts_and_burn_on_chemical_bullies() {
        let mut w = World::new_in(19, Biome::Woodland);
        w.player.body.nutrients.parasitic = true;
        w.player.root_sugar = 1.0;
        w.player.root_mass = 0.6;
        w.player.water_status = 0.5;
        // Place a rich non-toxic host right beside the player.
        let k = w.rivals.iter().position(|r| r.alive).unwrap();
        w.rivals[k].x = w.player.origin.x + 0.25;
        w.rivals[k].z = w.player.origin.z;
        w.rivals[k].reserve = 5.0;
        w.rivals[k].n_pool = 0.5;
        w.rivals[k].dna = Dna::from_str("").with(Gene::ToxinStrength, 0.2);

        let (s0, n0) = (w.player.root_sugar, w.player.n_pool);
        w.lifestyles_step(Rest::None, 0.0, 22.0);
        assert_eq!(w.lifestyles.tapped_host, Some(w.rivals[k].id));
        assert!(!w.lifestyles.host_burned);
        assert!(w.player.root_sugar > s0 && w.player.n_pool > n0, "stole sugar and N from host");
        assert!(w.rivals[k].reserve < 5.0, "host lost reserve");

        // Now turn the host into a Chemical Bully: haustoria burn instead of stealing!
        w.rivals[k].dna = Dna::from_str("").with(Gene::ToxinStrength, 0.9);
        let s1 = w.player.root_sugar;
        w.lifestyles_step(Rest::None, 0.0, 22.0);
        assert!(w.lifestyles.host_burned, "Chemical Bully burned haustoria");
        assert!(w.player.root_sugar < s1, "player paid detox burn");
    }

    #[test]
    fn rival_root_leeches_drain_sugar_until_burned_off_by_toxin() {
        let mut w = World::new_in(23, Biome::Woodland);
        w.player.root_sugar = 2.0;
        let k = w.rivals.iter().position(|r| r.alive).unwrap();
        w.rivals[k].x = w.player.origin.x + 0.2;
        w.rivals[k].z = w.player.origin.z;
        w.rivals[k].lineage = None;
        w.rivals[k].dna = Dna::from_str("").with(Gene::RootShare, 0.20).with(Gene::ForagingReach, 0.80);
        assert!(w.rivals[k].is_parasite());

        w.player.toxin = 0.0;
        w.lifestyles_step(Rest::None, 0.0, 22.0);
        let unshielded = w.lifestyles.leeches.iter().find(|&&(id, _)| id == w.rivals[k].id).map(|&(_, d)| d).unwrap_or(0.0);
        assert!(unshielded > 0.01, "leech drained unshielded roots: {unshielded}");

        let h0 = w.rivals[k].health;
        w.player.root_sugar = 2.0;
        w.player.toxin = 1.0;
        w.lifestyles_step(Rest::None, 0.0, 22.0);
        let shielded = w.lifestyles.leeches.iter().find(|&&(id, _)| id == w.rivals[k].id).map(|&(_, d)| d).unwrap_or(0.0);
        assert!(shielded < unshielded * 0.25, "Toxin burned off leech haustoria: {shielded} vs {unshielded}");
        assert!(w.rivals[k].health < h0, "Toxin harmed the leech");
    }
}
