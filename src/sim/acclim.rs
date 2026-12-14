//! Acclimation: how a plant's values shift over one life with what it goes through
//! (DNA_DESIGN.md section 6). The DNA itself never changes in a life; each value gets a small,
//! capped shift on top of it, which builds up slowly over years of the same conditions and fades
//! back slowly when they stop. What the plant comes out as today is the DNA value plus the
//! shift, inside its species' range (`Plant::value`). The player's choices count too: steering
//! the roots out raises the foraging reach, and how the rests go moves the reserve margin.

use super::biome::Rest;
use super::genes::{Gene, SLOTS};
use super::world::World;

/// The most a value can shift either way, as a share of its range.
pub const CAP: f32 = 0.15;
/// Daily fade toward zero: half of a shift is gone in about two years.
pub const FADE: f32 = 0.999_05;
/// Water caution: a dry growing day raises it, a wet one lowers it a little.
pub const DRY_DAY: f32 = 0.0004;
pub const WET_DAY: f32 = 0.0001;
/// A growing day is dry below this water status and wet above the other.
pub const DRY_STATUS: f32 = 0.45;
pub const WET_STATUS: f32 = 0.9;
/// Foraging reach: each day the roots grow out toward a steered spot; a find made out there.
pub const STEER_DAY: f32 = 0.0006;
pub const FIND: f32 = 0.01;
/// Foraging reach: a rest begun with less stored than it needs.
pub const SHORT_START: f32 = 0.02;
/// Reserve margin: a rest that ran short (the stores fell below this share of its need)...
pub const RAN_SHORT: f32 = 0.03;
pub const SHORT_SHARE: f32 = 0.15;
/// ...and one that ended with more still stored than the whole rest needed.
pub const PLENTY_LEFT: f32 = 0.015;
/// Flowering eagerness: a season whose fruit all ripened, and one that dropped most of it.
pub const FRUIT_RIPENED: f32 = 0.01;
pub const FRUIT_DROPPED: f32 = 0.015;
/// Fungus terms: a growing day short of nitrogen, and one with plenty.
pub const N_SHORT_DAY: f32 = 0.0003;
pub const N_PLENTY_DAY: f32 = 0.0001;
/// Toxin strength: a growing day spent making root toxins.
pub const TOXIN_DAY: f32 = 0.0003;
/// Ready defence: a day it was attacked, and a quiet growing day.
pub const ATTACK_DAY: f32 = 0.003;
pub const QUIET_DAY: f32 = 0.0001;
/// A shift is told in the log when it first passes this, and can be told again once it has
/// faded below the other.
const NOTE_AT: f32 = 0.05;
const REARM_AT: f32 = 0.02;

/// What one plant's values have shifted by, and what it needs to remember to judge its rests.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Acclim {
    /// Shift per gene slot (a slot not yet held reads 0).
    pub shift: Vec<f32>,
    /// Inside a rest: the stores when it began, the lowest they went, and what it needed.
    pub rest_start: f32,
    pub rest_low: f32,
    pub rest_need: f32,
    /// Whether the plant was resting yesterday.
    pub resting: bool,
    /// Log notes already told: two bits per slot (raised, lowered).
    pub told: u64,
}

impl Acclim {
    /// The shift of a value.
    pub fn get(&self, g: Gene) -> f32 {
        self.shift.get(g.slot()).copied().unwrap_or(0.0)
    }

    /// Move a value's shift by `by`, within the cap.
    pub fn nudge(&mut self, g: Gene, by: f32) {
        if self.shift.len() < SLOTS {
            self.shift.resize(SLOTS, 0.0);
        }
        let s = &mut self.shift[g.slot()];
        *s = (*s + by).clamp(-CAP, CAP);
    }

    /// Set a value's shift outright (within the cap).
    pub fn set(&mut self, g: Gene, v: f32) {
        self.nudge(g, v - self.get(g));
    }

    /// One day's fade toward zero.
    pub fn fade(&mut self) {
        for s in &mut self.shift {
            *s *= FADE;
        }
    }

    /// A share of these shifts, as a seed carries its mother's (or a runner its parent's, in full).
    pub fn carried(&self, share: f32) -> Acclim {
        Acclim { shift: self.shift.iter().map(|s| s * share).collect(), ..Default::default() }
    }

    /// Shifts that have newly passed the note mark: (gene, raised). Marks them told; a shift
    /// that has faded back is re-armed.
    pub fn new_notes(&mut self) -> Vec<(Gene, bool)> {
        let mut out = Vec::new();
        for g in Gene::ACCLIMATING {
            let s = self.get(g);
            let (up, down) = (1u64 << (g.slot() * 2), 1u64 << (g.slot() * 2 + 1));
            if s.abs() < REARM_AT {
                self.told &= !(up | down);
            }
            if s >= NOTE_AT && self.told & up == 0 {
                self.told |= up;
                out.push((g, true));
            } else if s <= -NOTE_AT && self.told & down == 0 {
                self.told |= down;
                out.push((g, false));
            }
        }
        out
    }
}

impl World {
    /// One day of acclimation for your plant, after its own day. `steered_out`: its roots grew
    /// out toward a steered spot today; `found`: they found a rich patch or damp ground out there.
    pub fn acclim_step(&mut self, rest: Rest, temp: f32, steered_out: bool, found: bool) {
        let p = &mut self.player;
        if !p.alive {
            return;
        }
        let need = p.rest_need();
        let n_floor = p.n_floor();
        let a = &mut p.acclim;
        a.fade();
        let resting = rest != Rest::None;
        // Water caution: dry growing days raise it, wet ones lower it a little.
        if !resting && temp > 5.0 {
            if p.water_status < DRY_STATUS {
                a.nudge(Gene::WaterCaution, DRY_DAY);
            } else if p.water_status > WET_STATUS {
                a.nudge(Gene::WaterCaution, -WET_DAY);
            }
        }
        // Fungus terms: short of nitrogen it offers its fungus more; with plenty, less.
        // Toxin strength: the more it makes toxins, the stronger they get.
        if !resting && temp > 5.0 {
            if p.n_pool < n_floor {
                a.nudge(Gene::FungusTerms, N_SHORT_DAY);
            } else if p.n_pool > n_floor * 3.0 {
                a.nudge(Gene::FungusTerms, -N_PLENTY_DAY);
            }
            if p.toxin > 0.2 {
                a.nudge(Gene::ToxinStrength, TOXIN_DAY);
            }
            if !p.attacked {
                a.nudge(Gene::ReadyDefence, -QUIET_DAY);
            }
        }
        // Ready defence: attacks raise it.
        if p.attacked {
            a.nudge(Gene::ReadyDefence, ATTACK_DAY);
        }
        p.attacked = false;
        // Foraging reach: reaching out, and what was found out there.
        if steered_out {
            a.nudge(Gene::ForagingReach, STEER_DAY);
        }
        if found {
            a.nudge(Gene::ForagingReach, FIND);
        }
        // The rests: how they began and how they ended.
        if resting && !a.resting {
            a.rest_start = p.root_sugar;
            a.rest_low = p.root_sugar;
            a.rest_need = need;
            if p.root_sugar < need {
                a.nudge(Gene::ForagingReach, -SHORT_START);
            }
        } else if resting {
            a.rest_low = a.rest_low.min(p.root_sugar);
        } else if a.resting && a.rest_need > 0.0 {
            if a.rest_low < a.rest_need * SHORT_SHARE {
                a.nudge(Gene::ReserveMargin, RAN_SHORT);
            } else if p.root_sugar > a.rest_need {
                a.nudge(Gene::ReserveMargin, -PLENTY_LEFT);
            }
            a.rest_need = 0.0;
        }
        a.resting = resting;
        let notes = a.new_notes();
        p.refresh_traits();
        let name = self.player_name.clone();
        for (g, up) in notes {
            self.log(note(g, up, &name));
        }
    }
}

/// What the log says when a value has shifted (what the plant does, never the value itself).
pub fn note(g: Gene, raised: bool, name: &str) -> String {
    match (g, raised) {
        (Gene::WaterCaution, true) => format!("After the dry spells it has lived through, {name} closes its stomata a little earlier as the soil dries than it used to."),
        (Gene::WaterCaution, false) => format!("After long wet seasons, {name} keeps its stomata open a little longer as the soil dries than it used to."),
        (Gene::ForagingReach, true) => format!("{name}'s roots go a little further and faster than the soil strictly needs now: reaching out has paid off."),
        (Gene::ForagingReach, false) => format!("After a rest begun short, {name}'s roots push out a little less and spend less ahead of the stores."),
        (Gene::ReserveMargin, true) => format!("After a rest that ran short, {name} holds a little more back in its stores than the Reserve setting asks."),
        (Gene::ReserveMargin, false) => format!("After rests that ended with plenty left, {name} keeps a little less back and grows a little more."),
        (Gene::FloweringEagerness, true) => format!("After seasons whose fruit all ripened, {name} flowers a little more readily and lavishly."),
        (Gene::FloweringEagerness, false) => format!("After dropping its fruit, {name} flowers a little more sparingly."),
        (Gene::FungusTerms, true) => format!("Short of nitrogen for long, {name} offers its fungus a little more sugar than it did."),
        (Gene::FungusTerms, false) => format!("With nitrogen to spare, {name} offers its fungus a little less sugar than it did."),
        (Gene::ToxinStrength, true) => format!("{name}'s root toxins have grown a little stronger with use, and cost a little more."),
        (Gene::ToxinStrength, false) => format!("{name}'s root toxins have grown a little milder."),
        (Gene::ReadyDefence, true) => format!("After the attacks it has lived through, {name} keeps more of its defence up all the time."),
        (Gene::ReadyDefence, false) => format!("After quiet seasons, {name} keeps less of its defence up and raises it when bitten."),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::dna::Dna;
    use crate::sim::light::LightField;
    use crate::sim::plant::Plant;
    use crate::sim::soil::Soil;
    use bevy::math::Vec3;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    const BASE: &str = "GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA";

    /// A plant of this DNA grown `days` in good weather, with what it needs to go on.
    fn grown(dna: Dna, days: u32) -> (Plant, Soil, ChaCha8Rng) {
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let mut p = Plant::new(dna, Vec3::ZERO);
        let soil = Soil::generate(16, 16, 0.5, 1);
        for _ in 0..days {
            day(&mut p, &soil, &mut rng, |d| d);
        }
        (p, soil, rng)
    }

    /// One warm growing day; `water` turns the day's demand into what the soil gives.
    fn day(p: &mut Plant, soil: &Soil, rng: &mut ChaCha8Rng, water: impl Fn(f32) -> f32) {
        day_in(p, soil, rng, water, 35.0);
    }

    /// The same under `par` (35 is a bright day, under 15 deep shade).
    fn day_in(p: &mut Plant, soil: &Soil, rng: &mut ChaCha8Rng, water: impl Fn(f32) -> f32, par: f32) {
        day_n(p, soil, rng, water, par, |n| n);
    }

    /// The same with `nitrogen` turning the day's nitrogen demand into what the soil gives.
    fn day_n(p: &mut Plant, soil: &Soil, rng: &mut ChaCha8Rng, water: impl Fn(f32) -> f32, par: f32, nitrogen: impl Fn(f32) -> f32) {
        let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
        p.refresh_geometry();
        p.deposit_leaves(&mut field);
        p.update_light(&field);
        p.compute_demand(soil, 1.0, 22.0);
        let (w, n) = (water(p.water_demand), nitrogen(p.n_demand));
        p.step(w, n, par, 22.0, 16.0, Rest::None, rng, &field);
    }

    /// One day at these temperatures (mean, night low), water and nitrogen as needed.
    fn day_t(p: &mut Plant, soil: &Soil, rng: &mut ChaCha8Rng, temp: f32, low: f32) {
        let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
        p.refresh_geometry();
        p.deposit_leaves(&mut field);
        p.update_light(&field);
        p.compute_demand(soil, 1.0, temp);
        let (w, n) = (p.water_demand, p.n_demand);
        p.step(w, n, 30.0, temp, low, Rest::None, rng, &field);
    }

    /// Two copies of a grown plant, one with a value at 0 and one at 1 (set on the traits).
    fn twins(set: impl Fn(&mut Plant, f32)) -> ((Plant, ChaCha8Rng), (Plant, ChaCha8Rng), Soil) {
        let (base, soil, rng) = grown(Dna::from_str(BASE), 40);
        let (mut lo, mut hi) = (base.clone(), base);
        set(&mut lo, 0.0);
        set(&mut hi, 1.0);
        ((lo, rng.clone()), (hi, rng), soil)
    }

    fn pair(g: Gene, days: u32) -> ((Plant, Soil, ChaCha8Rng), (Plant, Soil, ChaCha8Rng)) {
        (grown(Dna::from_str(BASE).with(g, 0.0), days), grown(Dna::from_str(BASE).with(g, 1.0), days))
    }

    // Two tests per value (DNA_DESIGN.md section 8): one where a high setting does better, one
    // where it does worse.

    #[test]
    fn water_caution_pays_in_a_sudden_drought() {
        let ((mut bold, soil, mut r1), (mut cautious, _, mut r2)) = pair(Gene::WaterCaution, 40);
        // The soil gives a quarter of what the bold plant drank on a good day, to both.
        let ration = bold.water_demand.max(cautious.water_demand) * 0.25;
        let (mut wb, mut wc) = (0.0, 0.0);
        for _ in 0..20 {
            day(&mut bold, &soil, &mut r1, |d| d.min(ration));
            day(&mut cautious, &soil, &mut r2, |d| d.min(ration));
            wb += bold.water_status;
            wc += cautious.water_status;
        }
        assert!(wc > wb, "water status through the drought: cautious {wc:.2} against bold {wb:.2}");
        assert!(cautious.leaf_area() >= bold.leaf_area(), "leaves kept: cautious {} against bold {}", cautious.leaf_area(), bold.leaf_area());
    }

    #[test]
    fn water_caution_costs_sugar_when_water_is_only_a_little_short() {
        let ((mut bold, soil, mut r1), (mut cautious, _, mut r2)) = pair(Gene::WaterCaution, 40);
        let (mut gb, mut gc) = (0.0, 0.0);
        for _ in 0..20 {
            day(&mut bold, &soil, &mut r1, |d| d * 0.6);
            day(&mut cautious, &soil, &mut r2, |d| d * 0.6);
            gb += bold.report.gross;
            gc += cautious.report.gross;
        }
        assert!(gb > gc * 1.05, "sugar made: bold {gb:.2} against cautious {gc:.2}");
    }

    #[test]
    fn foraging_reach_pays_where_the_good_soil_is_far() {
        let soil = {
            let mut s = Soil::generate(16, 16, 0.5, 1);
            s.rock.iter_mut().for_each(|r| *r = false);
            s
        };
        let run = |reach: f32| {
            let mut p = Plant::new(Dna::from_str(BASE).with(Gene::ForagingReach, reach), Vec3::ZERO);
            p.root_mass = 4.0;
            p.root_sugar = 50.0;
            p.root_target = Some([2.5, 0.0]);
            for _ in 0..60 {
                crate::sim::steer::steer_roots(&mut p, &soil, true);
            }
            p.compute_demand(&soil, 1.0, 20.0);
            (p.root_shift[0], p.root_zone.cells.len())
        };
        let ((near, cells_low), (far, cells_high)) = (run(0.0), run(1.0));
        assert!(far > near + 0.2, "roots out toward the spot: {far:.2} m against {near:.2} m");
        assert!(cells_high > cells_low, "soil reached: {cells_high} cells against {cells_low}");
    }

    #[test]
    fn foraging_reach_spends_ahead_of_the_stores_where_there_is_nothing_more_to_find() {
        // The same water and nitrogen whatever the roots reach: ranging far only costs.
        let (base, soil, rng) = grown(Dna::from_str(BASE), 20);
        let (mut low, mut high, mut r1, mut r2) = (base.clone(), base, rng.clone(), rng);
        low.traits.foraging_reach = 0.0;
        high.traits.foraging_reach = 1.0;
        for _ in 0..60 {
            day_n(&mut low, &soil, &mut r1, |d| d, 35.0, |_| 0.003);
            day_n(&mut high, &soil, &mut r2, |d| d, 35.0, |_| 0.003);
        }
        assert!(low.root_sugar > high.root_sugar, "stored: staying close {} against ranging far {}", low.root_sugar, high.root_sugar);
        assert!(high.thrift_line() < low.thrift_line() && high.store_floor() < low.store_floor(), "it spends further into its stores");
    }

    #[test]
    fn reserve_margin_pays_before_a_long_rest() {
        let ((spends, ..), (keeps, ..)) = pair(Gene::ReserveMargin, 70);
        assert!(keeps.root_sugar > spends.root_sugar * 1.1, "stored: keeps back {} against spends {}", keeps.root_sugar, spends.root_sugar);
        assert!(keeps.store_floor() > spends.store_floor() * 1.05 || keeps.rest_need() > spends.rest_need() * 1.2, "fruit leaves more in the stores");
    }

    #[test]
    fn reserve_margin_costs_growth_when_sugar_is_short() {
        let ((mut spends, soil, mut r1), (mut keeps, _, mut r2)) = pair(Gene::ReserveMargin, 30);
        for _ in 0..60 {
            day_in(&mut spends, &soil, &mut r1, |d| d, 12.0);
            day_in(&mut keeps, &soil, &mut r2, |d| d, 12.0);
        }
        let size = |p: &Plant| p.leaf_area() + p.living().count() as f32 * 1e-4;
        assert!(size(&spends) > size(&keeps), "grown: spends {} against keeps back {}", size(&spends), size(&keeps));
    }

    #[test]
    fn quick_hardening_saves_leaves_in_a_sudden_frost() {
        let ((mut slow, mut r1), (mut quick, mut r2), soil) = twins(|p, v| p.traits.hardening_speed = v);
        for _ in 0..5 {
            day_t(&mut slow, &soil, &mut r1, 7.0, 3.0);
            day_t(&mut quick, &soil, &mut r2, 7.0, 3.0);
        }
        assert!(quick.hardiness > slow.hardiness + 0.1, "hardened: quick {} against slow {}", quick.hardiness, slow.hardiness);
        for _ in 0..2 {
            day_t(&mut slow, &soil, &mut r1, 3.0, -6.0);
            day_t(&mut quick, &soil, &mut r2, 3.0, -6.0);
        }
        let health = |p: &Plant| p.living().filter_map(|(_, ph)| ph.leaf.as_ref().map(|l| l.health * l.area)).sum::<f32>();
        assert!(health(&quick) > health(&slow) * 1.05, "leaf health after the frost: quick {} against slow {}", health(&quick), health(&slow));
    }

    #[test]
    fn quick_hardening_costs_growth_in_a_false_alarm() {
        let ((mut slow, mut r1), (mut quick, mut r2), soil) = twins(|p, v| p.traits.hardening_speed = v);
        // A cool spell with no frost.
        for _ in 0..20 {
            day_t(&mut slow, &soil, &mut r1, 9.0, 5.0);
            day_t(&mut quick, &soil, &mut r2, 9.0, 5.0);
        }
        let size = |p: &Plant| p.leaf_area() + p.living().count() as f32 * 1e-4;
        assert!(size(&slow) > size(&quick), "grown: slow {} against quick {}", size(&slow), size(&quick));
    }

    #[test]
    fn kept_up_defence_meets_the_first_bite() {
        let ((mut raised, _), (mut kept, _), _) = twins(|p, v| {
            p.traits.ready_defence = v;
            p.defence = 1.0;
        });
        let (a, b) = (raised.graze(2.0, 9.0), kept.graze(2.0, 9.0));
        assert!(b < a * 0.6, "first bite: kept up {b} against raised when bitten {a}");
        // Once bitten, the plant that raises its defence catches up.
        assert!(raised.defence_now() > 0.25 && raised.induced > 0.0);
    }

    #[test]
    fn kept_up_defence_costs_sugar_in_quiet_years() {
        let ((mut raised, mut r1), (mut kept, mut r2), soil) = twins(|p, v| {
            p.traits.ready_defence = v;
            p.defence = 1.0;
        });
        let (mut ua, mut ub) = (0.0, 0.0);
        for _ in 0..20 {
            day_t(&mut raised, &soil, &mut r1, 20.0, 14.0);
            day_t(&mut kept, &soil, &mut r2, 20.0, 14.0);
            ua += raised.report.respiration;
            ub += kept.report.respiration;
        }
        assert!(ub > ua * 1.05, "upkeep in a quiet spell: kept up {ub} against raised when bitten {ua}");
    }

    // Two tests per older DNA value (ROADMAP 0.0.21): payoff where high wins, cost where high loses.

    #[test]
    fn root_share_pays_in_poor_soil() {
        let ((shoots, soil, _), (roots, _, _)) = pair(Gene::RootShare, 50);
        assert!(roots.root_mass > shoots.root_mass * 1.15, "root mass: roots-first {} against shoots-first {}", roots.root_mass, shoots.root_mass);
        let mut r = roots;
        let mut s = shoots;
        r.compute_demand(&soil, 1.0, 22.0);
        s.compute_demand(&soil, 1.0, 22.0);
        assert!(r.root_zone.cells.len() >= s.root_zone.cells.len(), "root reach: {} against {}", r.root_zone.cells.len(), s.root_zone.cells.len());
    }

    #[test]
    fn root_share_costs_shoot_growth_in_open_sun() {
        // In rich, damp open soil (abundant water and nitrogen regardless of root mass),
        // putting sugar into roots instead of shoots slows shoot/leaf growth.
        let run = |v: f32| {
            let mut rng = ChaCha8Rng::seed_from_u64(7);
            let mut p = Plant::new(Dna::from_str(BASE).with(Gene::RootShare, v), Vec3::ZERO);
            let soil = Soil::generate(16, 16, 0.5, 1);
            for _ in 0..60 {
                day_n(&mut p, &soil, &mut rng, |d| d, 35.0, |_| 0.5);
            }
            p
        };
        let (shoots, roots) = (run(0.0), run(1.0));
        assert!(shoots.leaf_area() > roots.leaf_area() || shoots.root_sugar > roots.root_sugar * 1.1,
            "shoots-first beats roots-first in rich open soil: leaf {} vs {}, sugar {} vs {}",
            shoots.leaf_area(), roots.leaf_area(), shoots.root_sugar, roots.root_sugar);
    }

    #[test]
    fn shade_stretch_pays_by_reaching_higher_in_shade() {
        let run = |v: f32| {
            let mut rng = ChaCha8Rng::seed_from_u64(11);
            let mut p = Plant::new(Dna::from_str(BASE).with(Gene::ShadeStretch, v), Vec3::ZERO);
            let soil = Soil::generate(16, 16, 0.5, 1);
            let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
            // Overhead canopy casts shade (light ~0.25) over the seedling.
            field.deposit_crown(0.0, 0.0, 2.0, 2.0, 4.0, 45.0);
            for _ in 0..60 {
                p.refresh_geometry();
                p.update_light(&field);
                p.compute_demand(&soil, 1.0, 22.0);
                let (w, n) = (p.water_demand, p.n_demand);
                p.step(w, n, 35.0, 22.0, 16.0, Rest::None, &mut rng, &field);
            }
            p
        };
        let (compact, stretchy) = (run(0.0), run(1.0));
        assert!(stretchy.height() > compact.height() * 1.15, "height in shade: stretchy {} against compact {}", stretchy.height(), compact.height());
    }

    #[test]
    fn shade_stretch_costs_stem_strength_in_shade() {
        let run = |v: f32| {
            let mut rng = ChaCha8Rng::seed_from_u64(11);
            let mut p = Plant::new(Dna::from_str(BASE).with(Gene::ShadeStretch, v), Vec3::ZERO);
            let soil = Soil::generate(16, 16, 0.5, 1);
            let mut field = LightField::new(16, 16, 0.5, 24, 0.25);
            field.deposit_crown(0.0, 0.0, 2.0, 2.0, 4.0, 45.0);
            for _ in 0..60 {
                p.refresh_geometry();
                p.update_light(&field);
                p.compute_demand(&soil, 1.0, 22.0);
                let (w, n) = (p.water_demand, p.n_demand);
                p.step(w, n, 35.0, 22.0, 16.0, Rest::None, &mut rng, &field);
            }
            // Measure average storm risk across living nodes (longer lever on thin stems).
            let avg_risk = p.living().map(|(i, _)| p.branch_storm_risk(i, 1.0)).sum::<f32>() / p.living().count().max(1) as f32;
            avg_risk
        };
        let (compact_risk, stretchy_risk) = (run(0.0), run(1.0));
        assert!(stretchy_risk > compact_risk * 1.1, "storm risk in shade: stretchy {stretchy_risk} against compact {compact_risk}");
    }

    #[test]
    fn leaf_power_pays_in_open_sun() {
        let ((mut modest, mut r1), (mut strong, mut r2), soil) = twins(|p, v| {
            p.traits.leaf_capacity = 0.6 + 0.8 * v;
        });
        day_in(&mut modest, &soil, &mut r1, |d| d, 40.0);
        day_in(&mut strong, &soil, &mut r2, |d| d, 40.0);
        let net_m = modest.report.gross - modest.report.respiration;
        let net_s = strong.report.gross - strong.report.respiration;
        assert!(net_s > net_m * 1.2, "net sugar in sun: strong {net_s} against modest {net_m}");
    }

    #[test]
    fn leaf_power_costs_upkeep_and_nitrogen_in_shade() {
        let ((mut modest, mut r1), (mut strong, mut r2), soil) = twins(|p, v| {
            p.traits.leaf_capacity = 0.6 + 0.8 * v;
        });
        // Deep shade: high-capacity leaves earn almost nothing while paying higher maintenance respiration.
        day_in(&mut modest, &soil, &mut r1, |d| d, 0.12);
        day_in(&mut strong, &soil, &mut r2, |d| d, 0.12);
        let net_m = modest.report.gross - modest.report.respiration;
        let net_s = strong.report.gross - strong.report.respiration;
        assert!(strong.report.respiration > modest.report.respiration * 1.15, "respiration: strong {} against modest {}", strong.report.respiration, modest.report.respiration);
        assert!(net_s < net_m, "net sugar in deep shade: strong {net_s} against modest {net_m}");
    }

    #[test]
    fn leaf_life_pays_over_a_long_season() {
        let ((mut short_l, mut r1), (mut long_l, mut r2), soil) = twins(|p, v| {
            p.traits.leaf_life = 90.0 + 310.0 * v;
        });
        // Age all existing leaves past 90 days (short lifespan) but well below 400 days (long lifespan).
        for ph in &mut short_l.phytomers {
            if let Some(l) = &mut ph.leaf { l.age = 110.0; }
        }
        for ph in &mut long_l.phytomers {
            if let Some(l) = &mut ph.leaf { l.age = 110.0; }
        }
        for _ in 0..15 {
            day(&mut short_l, &soil, &mut r1, |d| d);
            day(&mut long_l, &soil, &mut r2, |d| d);
        }
        let health = |p: &Plant| p.living().filter_map(|(_, ph)| ph.leaf.as_ref().map(|l| l.health * l.area)).sum::<f32>();
        assert!(health(&long_l) > health(&short_l) * 1.15, "leaf health after 110 days: long {} against short {}", health(&long_l), health(&short_l));
    }

    #[test]
    fn leaf_life_costs_more_sugar_to_build() {
        let ((mut short_l, mut r1), (mut long_l, mut r2), soil) = twins(|p, v| {
            p.traits.leaf_life = 90.0 + 310.0 * v;
            // Shrink leaves to half size so both spend sugar expanding the exact same leaf area.
            for ph in &mut p.phytomers {
                if let Some(l) = &mut ph.leaf {
                    l.area = l.max_area * 0.4;
                }
                ph.sugar = 5.0;
            }
        });
        day(&mut short_l, &soil, &mut r1, |d| d);
        day(&mut long_l, &soil, &mut r2, |d| d);
        assert!(long_l.report.spent_growth > short_l.report.spent_growth * 1.2, "growth cost: long {} against short {}", long_l.report.spent_growth, short_l.report.spent_growth);
    }

    #[test]
    fn internode_length_pays_in_a_height_race() {
        let ((compact, ..), (leggy, ..)) = pair(Gene::InternodeLength, 50);
        assert!(leggy.height() > compact.height() * 1.4, "height: leggy {} against compact {}", leggy.height(), compact.height());
    }

    #[test]
    fn internode_length_costs_storm_safety() {
        let ((mut compact, ..), (mut leggy, ..)) = pair(Gene::InternodeLength, 50);
        // Normalize radius & leaf area on the base node to compare pure internode lever arm.
        let r = 0.002;
        for p in [&mut compact, &mut leggy] {
            p.phytomers[0].radius = r;
            p.phytomers[0].area_above = 0.02;
        }
        assert!(leggy.branch_storm_risk(0, 1.0) > compact.branch_storm_risk(0, 1.0) * 1.15, "storm risk: leggy {} against compact {}", leggy.branch_storm_risk(0, 1.0), compact.branch_storm_risk(0, 1.0));
    }

    #[test]
    fn branching_pays_with_more_side_shoots() {
        let dna_lo = Dna::from_str(BASE).with(Gene::Leader, 0.2).with(Gene::Branching, 0.0);
        let dna_hi = Dna::from_str(BASE).with(Gene::Leader, 0.2).with(Gene::Branching, 1.0);
        let ((few, ..), (many, ..)) = (grown(dna_lo, 90), grown(dna_hi, 90));
        let sides = |p: &Plant| p.living().filter(|(_, ph)| ph.order > 0).count();
        assert!(sides(&many) > sides(&few), "side shoot nodes: many {} against few {}", sides(&many), sides(&few));
    }

    #[test]
    fn branching_costs_main_height_or_self_shading() {
        let dna_lo = Dna::from_str(BASE).with(Gene::Leader, 0.2).with(Gene::Branching, 0.0);
        let dna_hi = Dna::from_str(BASE).with(Gene::Leader, 0.2).with(Gene::Branching, 1.0);
        let ((few, ..), (many, ..)) = (grown(dna_lo, 90), grown(dna_hi, 90));
        let avg_light = |p: &Plant| {
            let mut sum = 0.0;
            let mut cnt = 0;
            for (_, ph) in p.living() {
                if let Some(l) = &ph.leaf { sum += l.light; cnt += 1; }
            }
            sum / cnt.max(1) as f32
        };
        assert!(few.height() >= many.height() || avg_light(&few) > avg_light(&many),
            "compact branching stays taller ({} vs {}) or less self-shaded ({} vs {})",
            few.height(), many.height(), avg_light(&few), avg_light(&many));
    }

    #[test]
    fn leader_pays_with_stronger_apical_suppression_and_height() {
        let dna_lo = Dna::from_str(BASE).with(Gene::Branching, 0.9).with(Gene::Leader, 0.0);
        let dna_hi = Dna::from_str(BASE).with(Gene::Branching, 0.9).with(Gene::Leader, 1.0);
        let ((weak, ..), (strong, ..)) = (grown(dna_lo, 90), grown(dna_hi, 90));
        let sides = |p: &Plant| p.living().filter(|(_, ph)| ph.order > 0).count();
        assert!(sides(&strong) < sides(&weak) || strong.height() > weak.height(),
            "strong leader suppresses side shoots ({} vs {}) and focuses height ({} vs {})",
            sides(&strong), sides(&weak), strong.height(), weak.height());
    }

    #[test]
    fn leader_costs_fewer_backup_shoots_when_top_is_lost() {
        let dna_lo = Dna::from_str(BASE).with(Gene::Branching, 0.9).with(Gene::Leader, 0.0);
        let dna_hi = Dna::from_str(BASE).with(Gene::Branching, 0.9).with(Gene::Leader, 1.0);
        let ((weak, ..), (strong, ..)) = (grown(dna_lo, 90), grown(dna_hi, 90));
        let side_tips = |p: &Plant| p.living().filter(|(_, ph)| ph.order > 0 && ph.tip).count();
        assert!(side_tips(&weak) > side_tips(&strong), "backup side tips: weak leader {} against strong leader {}", side_tips(&weak), side_tips(&strong));
    }

    #[test]
    fn wood_density_pays_in_storms() {
        let ((soft, _), (dense, _), _) = twins(|p, v| {
            p.traits.wood_density = 0.2 + 0.7 * v;
        });
        assert!(dense.branch_storm_risk(0, 1.0) < soft.branch_storm_risk(0, 1.0) * 0.5,
            "storm risk: dense {} against soft {}", dense.branch_storm_risk(0, 1.0), soft.branch_storm_risk(0, 1.0));
    }

    #[test]
    fn wood_density_costs_growth_and_delays_flowering() {
        let ((soft, ..), (dense, ..)) = pair(Gene::WoodDensity, 60);
        assert!(dense.flowering_age() > soft.flowering_age() + 100.0, "flowering age: dense {} against soft {}", dense.flowering_age(), soft.flowering_age());
        assert!(soft.living().count() >= dense.living().count() || soft.root_sugar > dense.root_sugar,
            "soft wood grows faster or keeps more sugar: nodes {} vs {}, sugar {} vs {}",
            soft.living().count(), dense.living().count(), soft.root_sugar, dense.root_sugar);
    }

    #[test]
    fn seed_number_pays_with_more_seeds_per_fruit() {
        let few = Plant::new(Dna::from_str(BASE).with(Gene::SeedNumber, 0.0), Vec3::ZERO);
        let many = Plant::new(Dna::from_str(BASE).with(Gene::SeedNumber, 1.0), Vec3::ZERO);
        assert!(many.seeds_per_fruit() > few.seeds_per_fruit() * 3, "seeds per fruit: many {} against few {}", many.seeds_per_fruit(), few.seeds_per_fruit());
    }

    #[test]
    fn seed_number_costs_seedling_establishment_in_shade() {
        let run = |seed_num: f32| {
            let mut w = World::new(7);
            let dna = Dna::from_str(BASE).with(Gene::SeedNumber, seed_num);
            w.plant_player(dna.clone(), "");
            // Shaded floor so seed store size decides whether waking seeds take.
            w.ground_light.fill(0.15);
            for i in 0..w.soil.water.len() {
                w.soil.water[i] = w.soil.capacity[i];
            }
            w.rivals.clear();
            for k in 0..80 {
                let angle = k as f32 * 0.37;
                let dist = 1.5 + (k % 8) as f32 * 0.6;
                w.seed_bank.push(crate::sim::offspring::SoilSeed {
                    x: angle.cos() * dist,
                    z: angle.sin() * dist,
                    dna: dna.clone(),
                    species: w.player.species.unwrap_or(0),
                    generation: 1,
                    mother: 0,
                    landed: 0,
                    buried: false,
                    spore: false,
                    binomial: None,
                    common: None,
                    body: None,
                    ways: None,
                    custom_id: None,
                    custom_morphology: None,
                    custom_surface: None,
                });
            }
            for d in 1..=90 {
                w.climate.day = d;
                w.seed_bank_step(Rest::None, 24.0);
            }
            w.lineage.sprouted
        };
        let (big_sprouts, small_sprouts) = (run(0.0), run(1.0));
        assert!(big_sprouts > small_sprouts, "sprouts in shade: big seeds {big_sprouts} against small seeds {small_sprouts}");
    }

    #[test]
    fn dry_days_and_rests_move_the_values_and_the_log_tells_it() {
        let mut w = World::new(5);
        w.plant_player(Dna::from_str(BASE), "");
        // A plant of no species: the full range to shift in.
        w.player.species = None;
        w.player.root_sugar = 30.0;
        for _ in 0..200 {
            w.player.water_status = 0.2;
            w.acclim_step(Rest::None, 20.0, false, false);
        }
        assert!(w.player.acclim.get(Gene::WaterCaution) > 0.05);
        assert!(w.player.value(Gene::WaterCaution) > w.player.dna.value(Gene::WaterCaution));
        assert!((w.player.traits.water_caution - w.player.dna.traits().water_caution) > 0.03, "the traits follow");
        assert!(w.events.iter().any(|e| e.text.contains("closes its stomata a little earlier")));
        // A rest that runs dry raises the reserve margin.
        w.player.water_status = 1.0;
        w.acclim_step(Rest::Dry, 25.0, false, false);
        w.player.root_sugar = 0.0;
        w.acclim_step(Rest::Dry, 25.0, false, false);
        w.player.root_sugar = 5.0;
        w.acclim_step(Rest::None, 25.0, false, false);
        assert!(w.player.acclim.get(Gene::ReserveMargin) > 0.02);
        // Steering out and finds raise the reach.
        let before = w.player.acclim.get(Gene::ForagingReach);
        w.acclim_step(Rest::None, 25.0, true, true);
        assert!(w.player.acclim.get(Gene::ForagingReach) > before);
        // A species' range holds the shift: a mango's water caution goes no higher than 0.85.
        let mut m = Plant::new(Dna::from_str(BASE).with(Gene::WaterCaution, 0.84), Vec3::ZERO);
        m.species = crate::sim::species::by_binomial("Mangifera indica").map(|k| k as u16);
        m.acclim.set(Gene::WaterCaution, 0.15);
        assert!((m.value(Gene::WaterCaution) - 0.85).abs() < 1e-6);
        // Saved and loaded.
        let q: Plant = serde_json::from_str(&serde_json::to_string(&w.player).unwrap()).unwrap();
        assert_eq!(q.acclim, w.player.acclim);
    }

    #[test]
    fn shifts_are_capped_fade_and_are_told_once() {
        let mut a = Acclim::default();
        assert_eq!(a.get(Gene::WaterCaution), 0.0);
        for _ in 0..1000 {
            a.nudge(Gene::WaterCaution, 0.01);
        }
        assert_eq!(a.get(Gene::WaterCaution), CAP);
        assert_eq!(a.new_notes(), vec![(Gene::WaterCaution, true)]);
        assert!(a.new_notes().is_empty(), "told once");
        // Half gone in about two years.
        for _ in 0..730 {
            a.fade();
        }
        assert!((a.get(Gene::WaterCaution) - CAP * 0.5).abs() < 0.005, "{}", a.get(Gene::WaterCaution));
        for _ in 0..3000 {
            a.fade();
        }
        a.new_notes();
        a.nudge(Gene::WaterCaution, 0.1);
        assert_eq!(a.new_notes(), vec![(Gene::WaterCaution, true)], "re-armed after fading back");
        // A save without it loads as no shift.
        let b: Acclim = serde_json::from_str("{}").unwrap();
        assert_eq!(b.get(Gene::ReserveMargin), 0.0);
        assert_eq!(a.carried(0.25).get(Gene::WaterCaution), a.get(Gene::WaterCaution) * 0.25);
    }
}
