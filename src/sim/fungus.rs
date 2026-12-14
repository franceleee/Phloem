//! The fungus contract: early in the first year one fungal network reaches the player's roots.
//! It offers nitrogen, and a feel for the soil its threads run through, in return for sugar
//! (the Fungus setting). One neighbour courts the same network: the fungus has only so much
//! nitrogen a day, and it shares it by who pays more. A preview of the later diplomacy.

use super::biome::Rest;
use super::moniker;
use super::soil::LAYERS;
use super::world::World;

/// The network's edge starts this far out from its centre, m.
const START_RADIUS: f32 = 1.0;
/// Daily growth of the network's edge, m.
const GROWTH: f32 = 0.015;
/// It grows no wider than this, m.
const MAX_RADIUS: f32 = 3.5;
/// Its centre lies this far from the stem (plus up to SPREAD more), m.
const DISTANCE: f32 = 3.0;
const SPREAD: f32 = 1.0;
/// Sugar per day, per gram of fine root, at full Fungus (a small plant's limit).
pub const TRADE_COST_PER_ROOT: f32 = 0.05;
/// Fungus terms (-0.5..0.5 around today's): how much more or less sugar is offered.
pub const TERMS_K: f32 = 1.2;
/// Strong root toxins leak into the plant's own soil: at full Toxin and the strongest toxins,
/// the fungus gives this share less nitrogen.
pub const TOXIN_LEAK: f32 = 0.6;
/// Nitrogen the fungus gives for each gram of sugar while it has enough, g N per g C.
pub const N_PER_SUGAR: f32 = 0.3;
/// The most nitrogen the network gathers in a day: a base and more per metre of its radius.
const CAP_BASE: f32 = 0.004;
const CAP_PER_M: f32 = 0.003;
/// Share of the mineral nitrogen in its soil the network can gather in a day.
const SOIL_TAKE: f32 = 0.01;
/// What a courting neighbour pays a day, g C: a base and more for a roots-first plant.
const SUITOR_PAY: f32 = 0.01;
const SUITOR_PAY_ROOTS: f32 = 0.02;
/// Days between two summaries of the trade in the log.
const SUMMARY_DAYS: u32 = 30;

/// What you ask the fungal network to deliver in return for your sugar.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FungusDeal {
    /// Full nitrogen delivery (the default contract).
    #[default]
    Nitrogen,
    /// Siphons moisture from the network's cells to buffer drought, for less nitrogen.
    Water,
    /// Routes nitrogen and sugar through the hyphae to nearby seedlings and runners of your lineage.
    Kin,
    /// Extends soil scouting 45% wider and reports the rival suitor's reserves and health.
    Intel,
}

impl FungusDeal {
    pub fn next(self) -> Self {
        match self {
            FungusDeal::Nitrogen => FungusDeal::Water,
            FungusDeal::Water => FungusDeal::Kin,
            FungusDeal::Kin => FungusDeal::Intel,
            FungusDeal::Intel => FungusDeal::Nitrogen,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            FungusDeal::Nitrogen => "Nitrogen",
            FungusDeal::Water => "Water",
            FungusDeal::Kin => "Kin",
            FungusDeal::Intel => "Intel",
        }
    }
}

/// The fungal network near the player's plant and the deal with it.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Fungus {
    /// Whether the network has been laid out (false: a new game, or a save from before fungi).
    pub placed: bool,
    pub x: f32,
    pub z: f32,
    /// How far its threads reach from its centre, m.
    pub radius: f32,
    /// The day it reached the player's roots.
    pub met_day: Option<u32>,
    /// The neighbour courting it (rival id).
    pub suitor: Option<u32>,
    /// The network has shown the player soil beyond the roots (noted once).
    pub sensed_noted: bool,
    /// Negotiated contract focus (Nitrogen, Water, Kin, or Intel).
    #[serde(default)]
    pub deal: FungusDeal,
    /// Running totals since the last summary in the log.
    pub tally: Trade,
    /// Today's trade (not saved; set every day).
    #[serde(skip)]
    pub today: Trade,
}

/// Sugar paid and nitrogen given, for the player and the courting neighbour, g.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Trade {
    pub paid: f32,
    pub got: f32,
    pub suitor_paid: f32,
    pub suitor_got: f32,
}

impl Fungus {
    pub fn met(&self) -> bool {
        self.met_day.is_some()
    }

    /// Whether a point (x, z) lies inside the network.
    pub fn covers(&self, x: f32, z: f32) -> bool {
        (x - self.x).powi(2) + (z - self.z).powi(2) <= self.radius * self.radius
    }

    /// The most nitrogen the network gathers in a day, g.
    pub fn capacity(&self) -> f32 {
        CAP_BASE + CAP_PER_M * self.radius
    }
}

/// A number 0..1 from a seed and a salt.
fn hash01(seed: u64, salt: u64) -> f32 {
    let mut h = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 33;
    h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h ^= h >> 33;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

impl World {
    /// One day of the fungal network: it grows toward the plant, meets the roots, and trades
    /// sugar for nitrogen with the player and its suitor. No trade while the plant rests.
    pub fn fungus_step(&mut self, rest: Rest) {
        self.fungus.today = Trade::default();
        if !self.player.alive {
            return;
        }
        if !self.fungus.placed {
            self.place_fungus();
        }
        let f = &mut self.fungus;
        f.radius = (f.radius + GROWTH).min(MAX_RADIUS);
        let o = self.player.origin;
        if !f.met() {
            let d = ((f.x - o.x).powi(2) + (f.z - o.z).powi(2)).sqrt();
            // Steered roots can go to meet it.
            if self.player.root_distance(f.x, f.z) > f.radius + self.player.root_radius() {
                return;
            }
            f.met_day = Some(self.climate.day);
            f.tally = Trade::default();
            let reach = d + f.radius;
            self.version += 1;
            self.log(format!(
                "A fungal network has reached your roots. Its threads run through the soil up to {reach:.1} m from your stem. It offers nitrogen, and a feel for the soil it runs through, for sugar: raise Fungus to trade."
            ));
            self.pick_suitor(true);
            return;
        }
        // The suitor may die; another neighbour may take its place.
        let suitor_alive = self.fungus.suitor.is_some_and(|id| self.rivals.iter().any(|r| r.id == id && r.alive));
        if !suitor_alive && (self.fungus.suitor.is_some() || self.climate.day % 10 == 0) {
            self.fungus.suitor = None;
            self.pick_suitor(false);
        }
        if rest != Rest::None {
            return;
        }

        // What each side pays today.
        let p = &mut self.player;
        let want = p.trade.clamp(0.0, 1.0);
        // At full, the roots offer what buys all the network gathers, or less for a small plant.
        let offer = (self.fungus.capacity() / N_PER_SUGAR).min(p.root_mass * TRADE_COST_PER_ROOT);
        // Generous terms offer more for the same setting, thrifty ones less.
        let cost = want * offer * (1.0 + TERMS_K * (p.traits.fungus_terms - super::genes::MIDDLE));
        let afford = if cost > 1e-9 { (p.root_sugar.max(0.0) * 0.5 / cost).min(1.0) } else { 0.0 };
        let paid = cost * afford;
        let suitor = self.fungus.suitor.and_then(|id| self.rivals.iter().position(|r| r.id == id && r.alive));
        let suitor_paid = suitor.map_or(0.0, |k| {
            let r = &self.rivals[k];
            let pay = SUITOR_PAY + SUITOR_PAY_ROOTS * r.dna.value(super::genes::Gene::RootShare);
            if r.reserve > pay * 5.0 { pay } else { 0.0 }
        });
        if paid + suitor_paid <= 1e-9 {
            return;
        }

        // What the network can give: its own limit, and what its soil holds.
        let soil = &self.soil;
        let area = soil.cell * soil.cell;
        let mut cells = Vec::new();
        let mut held = 0.0;
        let mut tox_sum = 0.0;
        let mut moist_sum = 0.0;
        for cz in 0..soil.nz {
            for cx in 0..soil.nx {
                let (x, z) = soil.cell_centre(cx, cz);
                let i = soil.idx(cx, cz);
                if self.fungus.covers(x, z) && !soil.rock[i] {
                    cells.push(i);
                    held += soil.nitrogen[i][0] + soil.nitrogen[i][1];
                    tox_sum += soil.toxin_at(i);
                    moist_sum += soil.moisture(i);
                }
            }
        }
        let avg_tox = if cells.is_empty() { 0.0 } else { tox_sum / cells.len() as f32 };
        let avg_moist = if cells.is_empty() { 0.0 } else { moist_sum / cells.len() as f32 };
        let have = self.fungus.capacity().min(held * area * SOIL_TAKE) * (1.0 - 0.5 * avg_tox).max(0.25);
        let (want_p, want_s) = (paid * N_PER_SUGAR, suitor_paid * N_PER_SUGAR);
        // Short of nitrogen, it shares by payment: the better payer gets the bigger share.
        let scale = if want_p + want_s > have { have / (want_p + want_s) } else { 1.0 };
        let (mut got, suitor_got) = (want_p * scale, want_s * scale);
        let deal = self.fungus.deal;
        let deal_n_mult = match deal {
            FungusDeal::Nitrogen => 1.0,
            FungusDeal::Water => 0.65,
            FungusDeal::Kin => 0.70,
            FungusDeal::Intel => 0.75,
        };
        got *= deal_n_mult;
        // Strong toxins and parasitic root hormones slow the plant's own fungus.
        let p = &self.player;
        if p.body.nutrients.parasitic {
            got *= 0.75;
        }
        got *= 1.0 - TOXIN_LEAK * p.toxin.clamp(0.0, 1.0) * ((p.traits.toxin_strength - super::genes::MIDDLE) * 2.0).max(0.0);
        let taken = got + suitor_got;
        if held > 0.0 {
            let frac = (taken / (held * area)).min(1.0);
            for &i in &cells {
                for l in 0..2.min(LAYERS) {
                    self.soil.nitrogen[i][l] *= 1.0 - frac;
                }
            }
        }

        let p = &mut self.player;
        p.root_sugar -= paid;
        p.report.respiration += paid;
        p.n_pool += got;
        // Water deal: hyphae siphon network moisture to buffer drought.
        if deal == FungusDeal::Water && paid > 0.0 && offer > 1e-9 {
            let share = (paid / offer).clamp(0.0, 1.0);
            p.water_status = (p.water_status + 0.16 * avg_moist * share).min(1.0);
        }
        // Kin deal: feed living lineage offspring reached by the fungal network.
        if deal == FungusDeal::Kin && paid > 0.0 {
            let (fx, fz, reach) = (self.fungus.x, self.fungus.z, self.fungus.radius + 1.5);
            let kin_idx: Vec<usize> = self
                .rivals
                .iter()
                .enumerate()
                .filter(|(_, r)| r.alive && r.lineage.is_some() && (r.x - fx).powi(2) + (r.z - fz).powi(2) <= reach * reach)
                .map(|(k, _)| k)
                .collect();
            if !kin_idx.is_empty() {
                let share_n = (got * 0.45) / kin_idx.len() as f32;
                let share_c = (paid * 0.35) / kin_idx.len() as f32;
                for k in kin_idx {
                    self.rivals[k].n_pool += share_n;
                    self.rivals[k].reserve += share_c;
                }
            }
        }
        if let Some(k) = suitor {
            let r = &mut self.rivals[k];
            r.reserve -= suitor_paid;
            r.n_pool += suitor_got;
        }
        let today = Trade { paid, got, suitor_paid, suitor_got };
        self.fungus.today = today;
        let t = &mut self.fungus.tally;
        t.paid += paid;
        t.got += got;
        t.suitor_paid += suitor_paid;
        t.suitor_got += suitor_got;

        // While you trade, the threads tell you about the soil they run through.
        if paid > 0.0 {
            self.sense_through_fungus();
        }
        let day = self.climate.day;
        let met = self.fungus.met_day.unwrap_or(day);
        if day > met && (day - met) % SUMMARY_DAYS == 0 {
            let t = std::mem::take(&mut self.fungus.tally);
            if t.paid > 0.0 {
                let text = self.trade_summary(&t);
                self.log(text);
            }
        }
    }

    /// Lay the network out: a few metres from the stem, in a direction set by the world's seed.
    fn place_fungus(&mut self) {
        let o = self.player.origin;
        let angle = hash01(self.seed, 11) * std::f32::consts::TAU;
        let d = DISTANCE + SPREAD * hash01(self.seed, 12);
        let half = self.soil.nx as f32 * self.soil.cell * 0.5 - 1.0;
        let f = &mut self.fungus;
        f.x = (o.x + d * angle.cos()).clamp(-half, half);
        f.z = (o.z + d * angle.sin()).clamp(-half, half);
        f.radius = START_RADIUS;
        f.placed = true;
    }

    /// The neighbour whose roots come closest to the network courts it, if any comes near.
    fn pick_suitor(&mut self, first: bool) {
        let f = &self.fungus;
        let best = self
            .rivals
            .iter()
            .filter(|r| r.alive)
            .map(|r| (r, ((r.x - f.x).powi(2) + (r.z - f.z).powi(2)).sqrt() - r.root_reach().0))
            .filter(|(_, gap)| *gap <= f.radius + 1.0)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((r, _)) = best else { return };
        let (id, name, form, m) = (r.id, self.species_title(r), r.form_name(), moniker::of(&r.dna).name);
        self.fungus.suitor = Some(id);
        let text = if first {
            format!("{} {name} {form} nearby, a {m}, already feeds the same network sugar. The fungus has only so much nitrogen a day and shares it by who pays more.", an(&name))
        } else {
            format!("{} {name} {form}, a {m}, now courts your fungus, feeding it sugar for a share of its nitrogen.", an(&name))
        };
        self.log(text);
    }

    /// Mark the soil inside the network as explored; Intel widens the scouting reach by 45%.
    fn sense_through_fungus(&mut self) {
        if self.explored.is_empty() {
            return;
        }
        let r = if self.fungus.deal == FungusDeal::Intel { self.fungus.radius * 1.45 } else { self.fungus.radius };
        let r2 = r * r;
        let (fx, fz) = (self.fungus.x, self.fungus.z);
        let mut new = 0;
        for cz in 0..self.soil.nz {
            for cx in 0..self.soil.nx {
                let i = self.soil.idx(cx, cz);
                let (x, z) = self.soil.cell_centre(cx, cz);
                if !self.explored[i] && (x - fx).powi(2) + (z - fz).powi(2) <= r2 {
                    self.explored[i] = true;
                    new += 1;
                }
            }
        }
        if new > 0 {
            self.version += 1;
            if !self.fungus.sensed_noted {
                self.fungus.sensed_noted = true;
                self.log("Through the fungus's threads you sense soil well beyond your roots: the Water and Nitrogen maps show it.".to_string());
            }
        }
    }

    /// One line on the trade since the last summary.
    fn trade_summary(&self, t: &Trade) -> String {
        let mut s = format!("Fungus ({}), the last month: you paid {:.0} mg of sugar for {:.0} mg of nitrogen", self.fungus.deal.name(), t.paid * 1000.0, t.got * 1000.0);
        if let Some(r) = self.fungus.suitor.and_then(|id| self.rivals.iter().find(|r| r.id == id)) {
            if t.suitor_paid > 0.0 {
                s += &format!("; the {} {} paid {:.0} mg and got {:.0} mg", self.species_title(r), r.form_name(), t.suitor_paid * 1000.0, t.suitor_got * 1000.0);
                if self.fungus.deal == FungusDeal::Intel {
                    s += &format!(" (reserves {:.1} g, health {:.0}%)", r.reserve, r.health * 100.0);
                }
            }
        }
        s.push('.');
        s
    }
}

/// "An Annona squamosa", "A Hura crepitans".
fn an(name: &str) -> &'static str {
    if name.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c)) { "An" } else { "A" }
}

#[cfg(test)]
mod tests {
    use super::super::biome::Biome;
    use super::*;

    /// Days until the network meets the roots in a fresh world.
    fn meeting_day(seed: u64, biome: Biome) -> Option<u32> {
        let mut w = World::new_in(seed, biome);
        for _ in 0..365 {
            w.step_day();
            if let Some(d) = w.fungus.met_day {
                return Some(d);
            }
        }
        None
    }

    #[test]
    fn the_network_meets_the_roots_in_the_first_year() {
        for (seed, biome) in [(3, Biome::Woodland), (17, Biome::Woodland), (7, Biome::Rainforest), (29, Biome::Rainforest)] {
            let d = meeting_day(seed, biome).unwrap_or_else(|| panic!("seed {seed}: no fungus in year 1"));
            assert!((30..300).contains(&d), "seed {seed}: met on day {d}");
        }
    }

    #[test]
    fn trading_pays_sugar_for_nitrogen_and_shows_the_soil() {
        let mut w = World::new(21);
        while !w.fungus.met() {
            w.step_day();
            assert!(w.climate.day < 365);
        }
        w.fungus.suitor = None;
        w.player.root_sugar = 5.0;
        w.player.root_mass = 1.0;
        // Off: nothing changes hands.
        w.player.trade = 0.0;
        let (sugar, n) = (w.player.root_sugar, w.player.n_pool);
        w.fungus_step(Rest::None);
        assert_eq!((w.player.root_sugar, w.player.n_pool), (sugar, n));
        // On: sugar goes, nitrogen comes, and soil beyond the roots is known.
        let known = w.explored_share();
        w.player.trade = 1.0;
        w.fungus_step(Rest::None);
        let t = w.fungus.today;
        assert!(t.paid > 0.03 && t.got > 0.0, "{t:?}");
        assert!((w.player.root_sugar - (sugar - t.paid)).abs() < 1e-5);
        assert!((w.player.n_pool - (n + t.got)).abs() < 1e-6);
        assert!(w.explored_share() > known, "the network shows soil");
        // Nothing while resting.
        let s = w.player.root_sugar;
        w.fungus_step(Rest::Cold);
        assert_eq!(w.player.root_sugar, s);
        assert_eq!(w.fungus.today, Trade::default());
    }

    #[test]
    fn a_suitor_takes_a_share_by_what_it_pays() {
        let mut w = World::new(21);
        while !w.fungus.met() {
            w.step_day();
        }
        let k = w.rivals.iter().position(|r| r.alive).unwrap();
        let id = w.rivals[k].id;
        w.rivals[k].reserve = 100.0;
        w.fungus.suitor = Some(id);
        w.fungus.radius = 1.0;
        w.player.root_sugar = 50.0;
        // A big plant paying a lot leaves the suitor a small share; a small one a big share.
        let mut share = Vec::new();
        for roots in [10.0, 0.05] {
            w.player.root_mass = roots;
            w.player.trade = 1.0;
            let rn = w.rivals[k].n_pool;
            w.fungus_step(Rest::None);
            let t = w.fungus.today;
            assert!(t.suitor_paid > 0.0 && t.suitor_got > 0.0, "{t:?}");
            assert!((w.rivals[k].n_pool - rn - t.suitor_got).abs() < 1e-6);
            assert!(t.got + t.suitor_got <= w.fungus.capacity() + 1e-6, "never more than it gathers");
            share.push(t.got / (t.got + t.suitor_got));
        }
        assert!(share[0] > share[1] + 0.3, "paying more wins a bigger share: {share:?}");
    }

    #[test]
    fn old_saves_lay_the_network_out_and_keep_it() {
        let mut w = World::new(5);
        w.fungus = Fungus::default();
        w.step_day();
        assert!(w.fungus.placed && w.fungus.radius > 0.0);
        let json = serde_json::to_string(&w.fungus).unwrap();
        let back: Fungus = serde_json::from_str(&json).unwrap();
        assert_eq!((back.x, back.z, back.met_day), (w.fungus.x, w.fungus.z, w.fungus.met_day));
        let old: Fungus = serde_json::from_str("{}").unwrap();
        assert!(!old.placed);
    }

    /// A world whose network has met the roots, with a suitor paying well and Fungus at full.
    fn courted(terms: f32, suitor: bool) -> World {
        let mut w = World::new(21);
        while !w.fungus.met() {
            w.step_day();
        }
        w.fungus.suitor = None;
        if suitor {
            let k = w.rivals.iter().position(|r| r.alive).unwrap();
            w.rivals[k].reserve = 100.0;
            w.fungus.suitor = Some(w.rivals[k].id);
        }
        w.fungus.radius = 1.0;
        w.player.root_sugar = 50.0;
        w.player.root_mass = if suitor { 0.5 } else { 10.0 };
        w.player.trade = 1.0;
        w.player.traits.fungus_terms = terms;
        w
    }

    #[test]
    fn generous_terms_win_a_bigger_share_against_a_suitor() {
        let (mut thrifty, mut generous) = (courted(0.0, true), courted(1.0, true));
        thrifty.fungus_step(Rest::None);
        generous.fungus_step(Rest::None);
        let (a, b) = (thrifty.fungus.today, generous.fungus.today);
        assert!(b.got > a.got * 1.5, "nitrogen: generous {} against thrifty {}", b.got, a.got);
        assert!(b.got / (b.got + b.suitor_got) > a.got / (a.got + a.suitor_got), "a bigger share");
    }

    #[test]
    fn generous_terms_pay_for_nitrogen_the_fungus_does_not_have() {
        let (mut thrifty, mut generous) = (courted(0.0, false), courted(1.0, false));
        thrifty.fungus_step(Rest::None);
        generous.fungus_step(Rest::None);
        let (a, b) = (thrifty.fungus.today, generous.fungus.today);
        assert!(b.paid > a.paid * 2.0, "paid: {} against {}", b.paid, a.paid);
        assert!(b.got / b.paid < a.got / a.paid * 0.8, "nitrogen per sugar: generous {} against thrifty {}", b.got / b.paid, a.got / a.paid);
    }

    #[test]
    fn fungus_deals_shift_water_kin_and_intel_with_real_tradeoffs() {
        // Water deal buffers water_status at the cost of less nitrogen.
        let mut wn = courted(0.5, false);
        wn.fungus.deal = FungusDeal::Nitrogen;
        wn.player.water_status = 0.4;
        wn.fungus_step(Rest::None);
        let mut ww = courted(0.5, false);
        ww.fungus.deal = FungusDeal::Water;
        ww.player.water_status = 0.4;
        ww.fungus_step(Rest::None);
        assert!(ww.player.water_status > wn.player.water_status + 0.02, "water deal buffers drought");
        assert!(ww.fungus.today.got < wn.fungus.today.got * 0.8, "water deal trades off nitrogen");

        // Kin deal routes nitrogen and sugar to living lineage offspring in reach.
        let mut wk = courted(0.5, false);
        wk.fungus.deal = FungusDeal::Kin;
        let k = wk.rivals.iter().position(|r| r.alive).unwrap();
        wk.rivals[k].x = wk.fungus.x;
        wk.rivals[k].z = wk.fungus.z;
        wk.rivals[k].lineage = Some(super::super::offspring::Lineage {
            generation: 1,
            mother: 0,
            born: 1,
            runner: false,
            species: 0,
            binomial: None,
            common: None,
            custom_id: None,
            custom_morphology: None,
            custom_surface: None,
        });
        let (n0, c0) = (wk.rivals[k].n_pool, wk.rivals[k].reserve);
        wk.fungus_step(Rest::None);
        assert!(wk.rivals[k].n_pool > n0 && wk.rivals[k].reserve > c0, "kin deal feeds nearby lineage");

        // Intel deal explores wider soil than Nitrogen.
        let mut wi = courted(0.5, false);
        wi.explored.fill(false);
        wi.fungus.deal = FungusDeal::Intel;
        wi.fungus_step(Rest::None);
        let mut w0 = courted(0.5, false);
        w0.explored.fill(false);
        w0.fungus.deal = FungusDeal::Nitrogen;
        w0.fungus_step(Rest::None);
        assert!(wi.explored_share() > w0.explored_share(), "intel scouts wider soil");
    }
}
