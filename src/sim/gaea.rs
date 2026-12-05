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
}
