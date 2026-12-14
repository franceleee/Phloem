//! Autopilot: makes the player's daily choices (stomata, roots or shoots, buds, pruning) so the
//! player can sit back and watch. It only uses the controls the player has, and writes each
//! choice to the event log with its reason, so watching it teaches the game.

use super::biome::Rest;
use super::events::HazardKind;
use super::plant::{Bud, RestPlan};
use super::structure::GrowthForm;
use super::world::World;

/// What the autopilot last chose, so it only logs a change, not every day.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct AutopilotState {
    stomata_mode: u8,
    roots_mode: u8,
    /// Set when the autopilot chose to drop the leaves for the rest (so it knows to undo it).
    #[serde(default)]
    rest_plan_mode: u8,
    /// 1 while the autopilot has raised the defence against aphids.
    #[serde(default)]
    defence_mode: u8,
    /// 1 while the autopilot has raised the reserve before a rest.
    #[serde(default)]
    reserve_mode: u8,
    /// Days in a row without aphids on the plant or forecast, so a colony that flickers out and
    /// returns does not make the defence jump up and down.
    #[serde(default)]
    defence_calm_days: u8,
    /// 1 while the autopilot has switched the root toxins on.
    #[serde(default)]
    toxin_mode: u8,
    /// 1 while the autopilot trades sugar with the fungus for nitrogen.
    #[serde(default)]
    fungus_mode: u8,
}

/// Days without aphids before the autopilot lowers the defence again.
const DEFENCE_CALM_DAYS: u8 = 10;
const REST_PLAN_DROP: u8 = 1;
/// Below this multiple of the rest's need, the autopilot drops the leaves for the rest.
const REST_DROP_BELOW: f32 = 1.15;
/// Above this multiple, it lets the plant follow its own habit again.
const REST_AUTO_ABOVE: f32 = 2.0;
/// Woodland: from this day of the year the autopilot plans for winter.
const AUTUMN_PLAN_DOY: u32 = 235;

const STOMATA_DRY: u8 = 1;
const STOMATA_SHORT: u8 = 2;
const STOMATA_WET: u8 = 3;
const STOMATA_DRY_SEASON: u8 = 4;
/// Days before a dry season in which the autopilot wakes no buds (new shoots would only cost upkeep).
const DRY_SEASON_LEAD: u32 = 30;
const ROOTS_WATER: u8 = 1;
const ROOTS_N: u8 = 2;
const ROOTS_LIGHT: u8 = 3;
/// Stored sugar, as a multiple of what winter needs, before the autopilot wakes a side bud.
const WAKE_SPARE: f32 = 3.0;

impl World {
    /// One day of autopilot decisions. Called at the start of the day while autopilot is on.
    pub fn autopilot_day(&mut self) {
        if !self.player.alive {
            return;
        }
        let day = self.climate.day;
        let dry = [self.hazards.upcoming.as_ref(), self.hazards.current.as_ref()]
            .into_iter()
            .flatten()
            .find(|h| matches!(h.kind, HazardKind::DrySpell | HazardKind::HeatWave))
            .map(|h| if h.kind == HazardKind::DrySpell { "a dry spell" } else { "a heat wave" });
        let frost_ahead = [self.hazards.upcoming.as_ref(), self.hazards.current.as_ref()].into_iter().flatten().any(|h| h.kind == HazardKind::LateFrost);
        let dry_rest = self.climate.rest() == Rest::Dry;
        let dry_soon = self.climate.days_to_dry_season().is_some_and(|d| d <= DRY_SEASON_LEAD);
        let p = &self.player;
        let water = p.water_status;
        let area = p.leaf_area();
        let n_level = (p.n_pool / (0.02 + area * 0.8)).clamp(0.0, 1.0);
        let light = if area > 0.0 {
            p.living().filter_map(|(_, ph)| ph.leaf.as_ref()).map(|l| l.light * l.area).sum::<f32>() / area
        } else {
            1.0
        };

        // Stomata, with some hysteresis so it does not flip every day.
        let st = self.autopilot_state.stomata_mode;
        let (mode, target, why) = if let Some(what) = dry {
            (STOMATA_DRY, 0.55, format!("{what} is coming or here, saving water"))
        } else if dry_rest {
            (STOMATA_DRY_SEASON, 0.5, "the dry season, saving water while the plant rests".to_string())
        } else if water < 0.5 || (st == STOMATA_SHORT && water < 0.6) {
            (STOMATA_SHORT, 0.5, "water is running short".to_string())
        } else if water > 0.85 || (st == STOMATA_WET && water > 0.75) {
            (STOMATA_WET, 0.8, "plenty of water, earning more sugar".to_string())
        } else {
            (0, 0.7, "back to the usual setting".to_string())
        };
        if mode != st || (self.player.stomata - target).abs() > 0.01 {
            let changed = mode != st;
            self.player.stomata = target;
            self.autopilot_state.stomata_mode = mode;
            if changed {
                self.log(format!("Autopilot: stomata {:.0}% open, {why}.", target * 100.0));
            }
        }

        // Roots or shoots (shade-adapted rosettes only favour shoots in very deep shade).
        let rm = self.autopilot_state.roots_mode;
        let shade_trigger = if self.player.body.growth_form == GrowthForm::Rosette { 0.12 } else { 0.35 };
        let (mode, target, why) = if dry.is_some() || dry_rest || water < 0.6 {
            (ROOTS_WATER, 0.6, "favouring roots to reach more water")
        } else if n_level < 0.35 {
            (ROOTS_N, 0.58, "favouring roots, nitrogen is low")
        } else if light < shade_trigger && water > 0.7 && self.climate.rest() == Rest::None {
            (ROOTS_LIGHT, 0.42, "favouring shoots a little, the leaves are shaded")
        } else {
            (0, 0.5, "roots and shoots in balance")
        };
        if mode != rm || (self.player.root_priority - target).abs() > 0.01 {
            let changed = mode != rm;
            self.player.root_priority = target;
            self.autopilot_state.roots_mode = mode;
            if changed {
                self.log(format!("Autopilot: {why}."));
            }
        }

        let autumn = self.player.season_rest.kind == Rest::Cold && self.climate.day_of_year() >= AUTUMN_PLAN_DOY;
        // Reserve: more sugar down to the roots in the weeks before a rest, and while stores are thin.
        let before_rest = dry_soon || autumn || self.climate.rest() != Rest::None;
        let thin = self.player.root_sugar < self.player.rest_need();
        let want_reserve = before_rest && thin;
        if want_reserve && self.autopilot_state.reserve_mode == 0 {
            self.player.reserve = 0.8;
            self.autopilot_state.reserve_mode = 1;
            self.log("Autopilot: reserve 80%, stores are thin for the coming rest, so more sugar goes down to the roots.".to_string());
        } else if !want_reserve && self.autopilot_state.reserve_mode == 1 {
            self.player.reserve = 0.5;
            self.autopilot_state.reserve_mode = 0;
            self.log("Autopilot: reserve back to 50%.".to_string());
        }

        // Defence: raise it while aphids are forecast or on the plant, lower it once they are gone.
        let aphids_near = [self.hazards.upcoming.as_ref(), self.hazards.current.as_ref()].into_iter().flatten().any(|h| matches!(h.kind, HazardKind::Aphids | HazardKind::Grazers));
        let infested = self.player.infested() > 0;
        if aphids_near || infested {
            self.autopilot_state.defence_calm_days = 0;
        } else {
            self.autopilot_state.defence_calm_days = self.autopilot_state.defence_calm_days.saturating_add(1);
        }
        if (aphids_near || infested) && self.autopilot_state.defence_mode == 0 && self.player.defence < 0.5 {
            self.player.defence = 0.6;
            self.autopilot_state.defence_mode = 1;
            let why = if infested { "aphids are on the plant" } else { "pests are coming" };
            self.log(format!("Autopilot: defence 60%, {why}. The leaves cost more to keep while it is up."));
        } else if self.autopilot_state.defence_calm_days >= DEFENCE_CALM_DAYS && self.autopilot_state.defence_mode == 1 {
            self.player.defence = 0.0;
            self.autopilot_state.defence_mode = 0;
            self.log("Autopilot: defence back to 0%, the aphids are gone.".to_string());
        }

        // Toxin: weaken small neighbours that drink from your soil, but only while the stores are
        // comfortable and the plant is growing.
        let growing_now = self.climate.rest() == Rest::None;
        let comfy = self.player.root_sugar > self.player.rest_need() * 1.5;
        let target = self
            .root_rivals
            .iter()
            .filter(|(_, s)| *s >= 0.15)
            .filter_map(|(id, _)| self.rivals.iter().find(|r| r.id == *id && r.alive))
            .find(|r| r.height < self.player.height() * 0.8);
        if growing_now && comfy && self.autopilot_state.toxin_mode == 0 {
            if let Some(r) = target {
                let name = r.form_name();
                self.player.toxin = 0.4;
                self.autopilot_state.toxin_mode = 1;
                self.log(format!("Autopilot: toxin 40%, a small {name} is drinking from your soil and the stores can afford it."));
            }
        } else if self.autopilot_state.toxin_mode == 1 && (target.is_none() || !comfy) {
            self.player.toxin = 0.0;
            self.autopilot_state.toxin_mode = 0;
            self.log("Autopilot: toxin back to 0%, no small neighbour is worth it or the stores are thin.".to_string());
        }

        // Fungus: buy nitrogen from the network while it runs short and the stores can pay.
        if self.fungus.met() && growing_now {
            let p = &self.player;
            let n = (p.n_pool / (0.02 + p.leaf_area() * 0.8)).clamp(0.0, 1.0);
            let can_pay = p.root_sugar > p.rest_need() * 1.2;
            if self.autopilot_state.fungus_mode == 0 && n < 0.6 && can_pay {
                self.player.trade = 0.6;
                self.autopilot_state.fungus_mode = 1;
                self.log("Autopilot: fungus 60%, nitrogen is short and the stores can pay the network.".to_string());
            } else if self.autopilot_state.fungus_mode == 1 && (n > 0.9 || !can_pay) {
                self.player.trade = 0.0;
                self.autopilot_state.fungus_mode = 0;
                let why = if can_pay { "nitrogen is plentiful again" } else { "the stores are thin" };
                self.log(format!("Autopilot: fungus back to 0%, {why}."));
            }
        }

        // Roots: once a month in the growing season, while water or nitrogen run short, steer the
        // roots toward the best soil they have felt within reach.
        if growing_now && day % 30 == 0 {
            let p = &self.player;
            let n = (p.n_pool / (0.02 + p.leaf_area() * 0.8)).clamp(0.0, 1.0);
            let (short_n, short_w) = (n < 0.5, p.water_status < 0.6);
            if short_n || short_w {
                if let Some((x, z, d)) = self.best_soil_in_reach(short_n) {
                    let new = self.player.root_target.is_none_or(|[tx, tz]| (tx - x).hypot(tz - z) > 0.5);
                    if new {
                        self.set_root_target(Some([x, z]));
                        let (what, why) = if short_n { ("the richest soil", "nitrogen is short") } else { ("the dampest soil", "water is short") };
                        self.log(format!("Autopilot: steering the roots toward {what} they have felt, {d:.1} m from the stem, {why}."));
                    }
                }
            }
        }

        // Rest plan: before and during the rest, if the stores look thin for keeping the leaves
        // through it, drop them; once the stores are comfortable, follow the plant's habit again.
        if self.climate.rest() != Rest::None || dry_soon || autumn {
            let have = self.player.root_sugar;
            let need = self.player.rest_need();
            let rest_word = if self.player.season_rest.kind == Rest::Dry { "dry season" } else { "winter" };
            if have < need * REST_DROP_BELOW && self.player.rest_plan != RestPlan::Drop && !self.player.drops_leaves_for_rest() {
                self.player.rest_plan = RestPlan::Drop;
                self.autopilot_state.rest_plan_mode = REST_PLAN_DROP;
                self.log(format!(
                    "Autopilot: rest plan Drop. Stores ({have:.1} g) are thin for keeping the leaves through the {rest_word} (about {need:.1} g needed), so they will fall and part of their sugar goes back to the roots."
                ));
            } else if have > self.player.rest_need_for(false) * REST_AUTO_ABOVE && self.player.rest_plan == RestPlan::Drop && self.autopilot_state.rest_plan_mode == REST_PLAN_DROP {
                // Compared with what keeping the leaves would need, so the plan does not flip back.
                self.player.rest_plan = RestPlan::Auto;
                self.autopilot_state.rest_plan_mode = 0;
                self.log(format!("Autopilot: rest plan Auto. Stores ({have:.1} g) are comfortable for the {rest_word}; the plant follows its own habit again."));
            }
        } else if self.player.rest_plan == RestPlan::Drop && self.autopilot_state.rest_plan_mode == REST_PLAN_DROP {
            // Once the rest season is over, hand the leaf habit back to Auto for the next year.
            self.player.rest_plan = RestPlan::Auto;
            self.autopilot_state.rest_plan_mode = 0;
            self.log("Autopilot: rest plan Auto for the new growing season.".to_string());
        }

        let growing = self.climate.rest() == Rest::None && self.climate.temp > 8.0;

        // Buds, every third day in the growing season, not in the weeks before a dry season.
        // SingleCrown never wakes side buds; SingleTip climbers keep one dominant extending tip.
        let bud_form_ok = !matches!(self.player.body.growth_form, GrowthForm::SingleCrown | GrowthForm::SingleTip);
        if bud_form_ok && growing && day % 3 == 0 && !frost_ahead && !dry_soon && water > 0.6 && self.player.root_sugar > self.player.rest_need() * 0.8 {
            let mut lit: Vec<(usize, f32)> = self
                .player
                .living()
                .filter(|(_, ph)| ph.axil == Bud::Dormant && !ph.woken && !ph.tip && ph.age >= 4.0 && ph.order < 3 && ph.light >= 0.55)
                .map(|(i, ph)| (i, ph.light))
                .collect();
            lit.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            // Side branches cost the leader height. Only wake one when there is sugar to spare
            // well beyond the winter store, and not more than once in nine days.
            let spare = self.player.root_sugar > self.player.rest_need() * WAKE_SPARE;
            if !spare || day % 9 != 0 { lit.clear(); }
            let woke = lit.iter().take(1).filter(|(i, _)| self.player.toggle_bud(*i).is_some()).count();
            if woke > 0 {
                self.version += 1;
                self.log(format!("Autopilot: woke {woke} bud{} in good light.", if woke == 1 { "" } else { "s" }));
            }
            let dark: Vec<usize> = self
                .player
                .living()
                .filter(|(_, ph)| ph.axil == Bud::Dormant && !ph.woken && !ph.tip && ph.age > 10.0 && ph.light < 0.12)
                .map(|(i, _)| i)
                .take(3)
                .collect();
            let mut pinched = 0;
            for i in dark {
                // A dormant, unwoken bud goes woken first, then pinched: two toggles.
                if self.player.toggle_bud(i).is_some() && self.player.toggle_bud(i).is_some() {
                    pinched += 1;
                }
            }
            if pinched > 0 {
                self.version += 1;
                self.log(format!("Autopilot: pinched {pinched} bud{} in deep shade.", if pinched == 1 { "" } else { "s" }));
            }
        }

        // Pruning, every two weeks while it is warm: aphid-infested shoots first, then a branch
        // that has clearly cost more sugar than it earned for weeks. On unbranched/rosette forms
        // where whole branches cannot be pruned, prune single infested or money-losing leaves.
        if self.climate.temp > 5.0 && day % 14 == 0 {
            if let Some(i) = self.prune_target() {
                let infested = self.player.phytomers[i].pests > 0.3;
                if self.player.prune(i) {
                    self.version += 1;
                    let what = if infested { "an aphid-infested shoot" } else { "a branch that cost more sugar than it earned" };
                    self.log(format!("Autopilot: pruned {what}."));
                }
            } else if let Some((i, infested)) = self.prune_leaf_target() {
                if self.player.prune_leaf(i) {
                    self.version += 1;
                    let what = if infested { "an aphid-infested leaf" } else { "a shaded leaf that cost more sugar than it earned" };
                    self.log(format!("Autopilot: pruned {what}."));
                }
            }
        }
    }

    /// The explored, rock-free soil cell within the roots' reach that holds the most nitrogen
    /// (or water), if it clearly beats the soil at the stem: (x, z, distance from the stem).
    fn best_soil_in_reach(&self, nitrogen: bool) -> Option<(f32, f32, f32)> {
        let p = &self.player;
        let s = &self.soil;
        let value = |i: usize| if nitrogen { s.nitrogen_total(i) } else { s.moisture(i) };
        let (ox, oz) = (p.origin.x, p.origin.z);
        let here = s.cell_at(ox, oz).map(|(x, z)| value(s.idx(x, z)))?;
        let reach = p.max_root_shift();
        let mut best: Option<(f32, f32, f32, f32)> = None;
        for cz in 0..s.nz {
            for cx in 0..s.nx {
                let i = s.idx(cx, cz);
                if s.rock[i] || !self.is_explored(i) {
                    continue;
                }
                let (x, z) = s.cell_centre(cx, cz);
                let d = (x - ox).hypot(z - oz);
                if d < 0.4 || d > reach {
                    continue;
                }
                // The roots cannot pass rock on the way.
                let blocked = (1..(d / 0.25) as usize).any(|k| {
                    let f = k as f32 * 0.25 / d;
                    s.cell_at(ox + (x - ox) * f, oz + (z - oz) * f).is_some_and(|(a, b)| s.rock[s.idx(a, b)])
                });
                let v = value(i);
                if !blocked && v > here * 1.25 && best.is_none_or(|b| v > b.3) {
                    best = Some((x, z, d, v));
                }
            }
        }
        best.map(|(x, z, d, _)| (x, z, d))
    }

    fn prune_target(&self) -> Option<usize> {
        let p = &self.player;
        // Infested side shoots.
        if let Some((i, _)) = p.living().find(|(i, ph)| *i != 0 && ph.order > 0 && ph.pests > 0.3 && p.can_prune_stem(*i)) {
            return Some(i);
        }
        // Leaf balance and leaf count of each subtree (children always come after their parent).
        let n = p.phytomers.len();
        let mut balance = vec![0.0f32; n];
        let mut leaves = vec![0u32; n];
        for i in (0..n).rev() {
            let ph = &p.phytomers[i];
            if ph.dead {
                continue;
            }
            if let Some(l) = &ph.leaf {
                balance[i] += l.balance;
                leaves[i] += 1;
            }
            if let Some(par) = ph.parent {
                balance[par] += balance[i];
                leaves[par] += leaves[i];
            }
        }
        p.living()
            .filter(|(i, ph)| {
                *i != 0
                    && ph.age > 30.0
                    && leaves[*i] >= 2
                    && balance[*i] < -0.004 * leaves[*i] as f32
                    && ph.parent.is_some_and(|par| p.phytomers[par].order != ph.order)
                    && p.can_prune_stem(*i)
            })
            .min_by(|a, b| balance[a.0].partial_cmp(&balance[b.0]).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i)
    }

    /// Single-leaf pruning fallback for unbranched forms (`SingleCrown`, `SingleTip`, `Rosette`):
    /// remove an infested or deeply losing-sugar leaf without ever stripping the plant bare.
    fn prune_leaf_target(&self) -> Option<(usize, bool)> {
        let p = &self.player;
        if p.leaf_count() <= 3 {
            return None;
        }
        if let Some((i, _)) = p.living().find(|(_, ph)| ph.pests > 0.35 && ph.leaf.is_some()) {
            return Some((i, true));
        }
        p.living()
            .filter_map(|(i, ph)| {
                let l = ph.leaf.as_ref()?;
                if l.age > 30.0 && l.balance < -0.005 {
                    Some((i, l.balance))
                } else {
                    None
                }
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| (i, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autopilot_runs_a_year_and_logs() {
        let mut w = World::new(11);
        w.autopilot = true;
        for _ in 0..365 {
            w.step_day();
        }
        assert!(w.player.height().is_finite());
        assert!((0.0..=1.0).contains(&w.player.stomata));
        assert!((0.0..=1.0).contains(&w.player.root_priority));
        // Events are capped at 60 lines; any autopilot line in the year counts.
        let mut w2 = World::new(11);
        w2.autopilot = true;
        let mut seen = false;
        for _ in 0..200 {
            w2.step_day();
            seen |= w2.events.iter().any(|e| e.text.starts_with("Autopilot:"));
        }
        assert!(seen);
    }

    #[test]
    fn autopilot_drops_leaves_when_stores_are_thin_for_the_rest() {
        let mut w = World::new(11);
        w.player.rest_plan = RestPlan::Keep;
        // Mid summer: no plan yet.
        w.climate.day = 200 - 75;
        w.player.root_sugar = 0.01;
        w.autopilot_day();
        assert_eq!(w.player.rest_plan, RestPlan::Keep);
        // Late summer, before the winter: thin stores, so drop the leaves.
        w.climate.day = AUTUMN_PLAN_DOY + 1 - 75;
        w.autopilot_day();
        assert_eq!(w.player.rest_plan, RestPlan::Drop);
        assert!(w.events.last().unwrap().text.starts_with("Autopilot: rest plan Drop"));
        // Comfortable again: back to the plant's own habit.
        w.player.root_sugar = w.player.rest_need_for(false) * 3.0;
        w.autopilot_day();
        assert_eq!(w.player.rest_plan, RestPlan::Auto);
        assert!(w.events.last().unwrap().text.starts_with("Autopilot: rest plan Auto"));
    }

    #[test]
    fn autopilot_off_changes_nothing() {
        let mut a = World::new(5);
        for _ in 0..60 {
            a.step_day();
        }
        assert_eq!(a.player.stomata, 0.7);
        assert_eq!(a.player.root_priority, 0.5);
    }
}
