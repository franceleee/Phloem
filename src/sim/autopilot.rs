//! Autopilot: makes the player's daily choices (stomata, roots or shoots, buds, pruning) so the
//! player can sit back and watch. It only uses the controls the player has, and writes each
//! choice to the event log with its reason, so watching it teaches the game.

use super::biome::Rest;
use super::events::HazardKind;
use super::plant::Bud;
use super::world::World;

/// What the autopilot last chose, so it only logs a change, not every day.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct AutopilotState {
    stomata_mode: u8,
    roots_mode: u8,
}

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

        // Roots or shoots.
        let rm = self.autopilot_state.roots_mode;
        let (mode, target, why) = if dry.is_some() || dry_rest || water < 0.6 {
            (ROOTS_WATER, 0.6, "favouring roots to reach more water")
        } else if n_level < 0.35 {
            (ROOTS_N, 0.58, "favouring roots, nitrogen is low")
        } else if light < 0.35 && water > 0.7 && self.climate.rest() == Rest::None {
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

        let growing = self.climate.rest() == Rest::None && self.climate.temp > 8.0;

        // Buds, every third day in the growing season, not in the weeks before a dry season.
        if growing && day % 3 == 0 && !frost_ahead && !dry_soon && water > 0.6 && self.player.root_sugar > self.player.rest_need() * 0.8 {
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
        // that has clearly cost more sugar than it earned for weeks. Every cut wakes the buds
        // below it, so pruning too often only feeds regrowth.
        if self.climate.temp > 5.0 && day % 14 == 0 {
            if let Some(i) = self.prune_target() {
                let infested = self.player.phytomers[i].pests > 0.3;
                if self.player.prune(i) {
                    self.version += 1;
                    let what = if infested { "an aphid-infested shoot" } else { "a branch that cost more sugar than it earned" };
                    self.log(format!("Autopilot: pruned {what}."));
                }
            }
        }
    }

    fn prune_target(&self) -> Option<usize> {
        let p = &self.player;
        // Infested side shoots.
        if let Some((i, _)) = p.living().find(|(i, ph)| *i != 0 && ph.order > 0 && ph.pests > 0.3) {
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
                *i != 0 && ph.age > 30.0 && leaves[*i] >= 2 && balance[*i] < -0.004 * leaves[*i] as f32 && ph.parent.is_some_and(|par| p.phytomers[par].order != ph.order)
            })
            .min_by(|a, b| balance[a.0].partial_cmp(&balance[b.0]).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i)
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
    fn autopilot_off_changes_nothing() {
        let mut a = World::new(5);
        for _ in 0..60 {
            a.step_day();
        }
        assert_eq!(a.player.stomata, 0.7);
        assert_eq!(a.player.root_priority, 0.5);
    }
}
