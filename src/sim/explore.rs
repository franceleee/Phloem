//! Exploring the soil: your roots feel their way, and what they feel you come to know. The
//! Water and Nitrogen maps show only soil you have explored (within a few times your root
//! reach); the rest is blank until the roots come close. Finds are named in the log.

use super::world::{World, GRID};

/// How far around the stem the roots sense the soil at the start, m.
pub const SENSE_BASE: f32 = 2.0;
/// Extra sensing per metre of root radius.
pub const SENSE_PER_ROOT: f32 = 4.0;
/// A patch is rich when a cell holds this many times the plot's average.
const PATCH: f32 = 1.4;
/// Days between two notes of the same kind.
const NOTE_GAP: u32 = 10;

impl World {
    /// Whether the player knows the soil in a cell. Saves from before exploring (and worlds that
    /// have not set it up) count everything as known.
    pub fn is_explored(&self, i: usize) -> bool {
        self.explored.is_empty() || self.explored.get(i).copied().unwrap_or(true)
    }

    /// The radius, m, within which the roots sense the soil today.
    pub fn sense_radius(&self) -> f32 {
        SENSE_BASE + SENSE_PER_ROOT * self.player.root_radius()
    }

    /// Mark the soil the roots sense as explored and name rich patches, damp ground and rock found.
    pub fn explore_step(&mut self) {
        if self.explored.is_empty() {
            return;
        }
        let radius = self.sense_radius();
        let mut found = Vec::new();
        for cz in 0..self.soil.nz {
            for cx in 0..self.soil.nx {
                let i = self.soil.idx(cx, cz);
                if self.explored[i] {
                    continue;
                }
                let (x, z) = self.soil.cell_centre(cx, cz);
                // Sensed round the whole band of roots, out to where they have been steered.
                let d = self.player.root_distance(x, z);
                if d <= radius {
                    self.explored[i] = true;
                    found.push((i, d));
                }
            }
        }
        if found.is_empty() {
            return;
        }
        self.version += 1;
        if self.climate.day == 0 || !self.player.alive {
            return;
        }
        let n = (self.soil.nx * self.soil.nz) as f32;
        let mean_n = (0..self.soil.nx * self.soil.nz).map(|i| self.soil.nitrogen_total(i)).sum::<f32>() / n;
        let mean_m = (0..self.soil.nx * self.soil.nz).map(|i| self.soil.moisture(i)).sum::<f32>() / n;
        let nearest = |pred: &dyn Fn(usize) -> bool| found.iter().filter(|(i, _)| pred(*i)).map(|(_, d)| *d).fold(f32::MAX, f32::min);
        let rich = nearest(&|i| !self.soil.rock[i] && self.soil.nitrogen_total(i) > mean_n * PATCH);
        let damp = nearest(&|i| !self.soil.rock[i] && self.soil.moisture(i) > (mean_m * PATCH).min(0.9));
        let rock = nearest(&|i| self.soil.rock[i]);
        let day = self.climate.day;
        let from = if self.player.root_shift == [0.0, 0.0] { "your stem" } else { "your roots" };
        let mut notes = Vec::new();
        for (d, kind, text) in [
            (rich, 0usize, "a nitrogen-rich patch"),
            (damp, 1, "a pocket of damp ground"),
            (rock, 2, "rock that the roots must go around"),
        ] {
            if d < f32::MAX && day >= self.explore_note_days[kind] + NOTE_GAP {
                self.explore_note_days[kind] = day;
                notes.push(format!("Your roots sense {text}, about {d:.1} m from {from}."));
            }
        }
        for t in notes {
            self.log(t);
        }
    }

    /// Share of the plot (0..1) the player has explored.
    pub fn explored_share(&self) -> f32 {
        if self.explored.is_empty() {
            return 1.0;
        }
        self.explored.iter().filter(|e| **e).count() as f32 / (GRID * GRID) as f32
    }
}
