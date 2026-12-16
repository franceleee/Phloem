//! Gaea mode: developer switches for testing. Not saved with a game; everything starts on.

use super::events::{Hazard, HazardKind};
use super::World;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gaea {
    /// New weather events (dry spells, heat waves, frosts, storms, soaking rain) are forecast.
    pub weather_events: bool,
    /// Aphids can come.
    pub pests: bool,
    /// Rival plants grow, compete, seed and die.
    pub rivals: bool,
    /// The calendar moves through the seasons. Off: the day of the year stays where it is.
    pub seasons: bool,
}

impl Default for Gaea {
    fn default() -> Self {
        Gaea { weather_events: true, pests: true, rivals: true, seasons: true }
    }
}

impl World {
    /// Gaea: fill the soil with water and the plant's water meter.
    pub fn gaea_fill_water(&mut self) {
        for (w, c) in self.soil.water.iter_mut().zip(&self.soil.capacity) {
            *w = *c;
        }
        self.player.water_status = 1.0;
    }

    /// Gaea: fill the plant's sugar store (enough for the meter and for the coming winter or dry season).
    pub fn gaea_fill_sugar(&mut self) {
        let p = &mut self.player;
        let want = 0.5 + p.leaf_area() * 60.0 + p.rest_need();
        p.root_sugar = p.root_sugar.max(want);
    }

    /// Gaea: fill the plant's nitrogen to what its leaves need.
    pub fn gaea_fill_nitrogen(&mut self) {
        let p = &mut self.player;
        p.n_pool = p.n_pool.max(0.02 + p.leaf_area() * 0.8);
    }

    /// Gaea: an event of this kind starts tomorrow (replacing any waiting or running one).
    pub fn gaea_event(&mut self, kind: HazardKind) {
        let (days, strength) = super::events::make(kind, &mut self.rng);
        self.hazards.current = None;
        self.hazards.cooldown = 0;
        self.hazards.upcoming = Some(Hazard { kind, start: self.climate.day + 1, days, strength });
    }

    /// Gaea: grow the world forward by `days` days right away with full water, sugar and nitrogen
    /// (and weather hazards/pests paused during the jump) so a fully formed mature plant can be
    /// inspected immediately in the live diorama.
    pub fn gaea_grow_days(&mut self, days: u32) {
        let saved_weather = self.gaea.weather_events;
        let saved_pests = self.gaea.pests;
        self.gaea.weather_events = false;
        self.gaea.pests = false;
        self.hazards.current = None;
        self.hazards.upcoming = None;
        for d in 0..days {
            if d % 30 == 0 {
                self.gaea_fill_water();
                self.gaea_fill_sugar();
                self.gaea_fill_nitrogen();
            }
            self.step_day();
            if !self.player.alive {
                break;
            }
        }
        self.gaea_fill_water();
        self.gaea_fill_nitrogen();
        self.gaea.weather_events = saved_weather;
        self.gaea.pests = saved_pests;
        self.version = self.version.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::biome::Biome;

    #[test]
    fn gaea_grow_days_produces_a_healthy_mature_plant_in_one_call() {
        let mut w = World::new_in(7, Biome::Rainforest);
        let h0 = w.player.height();
        let day0 = w.climate.day;
        w.gaea_grow_days(365);
        assert!(w.player.alive, "plant should stay alive through gaea_grow_days");
        assert!(w.player.height() > h0 + 0.5, "plant should grow substantially ({h0:.2} -> {:.2})", w.player.height());
        assert_eq!(w.climate.day, day0 + 365);
    }
}
