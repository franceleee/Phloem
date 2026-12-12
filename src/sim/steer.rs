//! Steering the roots: in Below the player places a target in the soil, and the roots grow out
//! toward it, a couple of centimetres a day while the plant grows. The root zone stretches from
//! the stem toward the target and is densest at its far end, so the roots drink and feel the
//! soil there (and meet what lies there, such as a fungus or a rich patch). Rock stops them.
//! Growing out costs sugar; pulling back is free. Clearing the target lets them draw back.

use super::biome::Rest;
use super::plant::Plant;
use super::soil::segment_distance;
use super::world::World;

/// How far the roots can reach out from the stem: a base and more per metre of root radius, m.
pub const STEER_REACH_BASE: f32 = 0.3;
pub const STEER_REACH_PER_RADIUS: f32 = 2.5;
/// How fast the far end of the roots grows toward the target, m a day.
pub const STEER_RATE: f32 = 0.02;
/// Foraging reach (-0.5..0.5): how much further and faster the roots push out.
pub const STEER_REACH_K: f32 = 0.6;
/// Sugar for growing the roots out, g C per metre per gram of root.
pub const STEER_COST: f32 = 0.2;
/// Upkeep of roots stretched out from the stem, g C a day per gram of root per metre of reach
/// (sugar must travel out to them), while the plant grows.
pub const STEER_UPKEEP: f32 = 0.002;
/// The roots warm to growing above this temperature, C.
const STEER_MIN_TEMP: f32 = 5.0;
/// The far end counts as arrived within this distance of where it is heading, m.
const ARRIVED: f32 = 0.03;

/// What the log has said about the current target (`Plant::steer_note`).
const NOTE_ARRIVED: u8 = 1;
const NOTE_ROCK: u8 = 2;
const NOTE_AT_REACH: u8 = 4;

impl Plant {
    /// The furthest the far end of the roots can be from the stem today, m.
    pub fn max_root_shift(&self) -> f32 {
        (STEER_REACH_BASE + STEER_REACH_PER_RADIUS * self.root_radius()) * (1.0 + STEER_REACH_K * self.reach_k())
    }

    /// The far end of the roots (x, z): the stem, or where the roots have grown out to.
    pub fn root_tip(&self) -> (f32, f32) {
        (self.origin.x + self.root_shift[0], self.origin.z + self.root_shift[1])
    }

    /// How far a point (x, z) is from the band of roots between the stem and their far end, m.
    pub fn root_distance(&self, x: f32, z: f32) -> f32 {
        segment_distance(x, z, self.origin.x, self.origin.z, self.root_shift[0], self.root_shift[1]).0
    }

    /// Where the far end of the roots is heading today: toward the target, as far as they reach.
    pub fn root_heading(&self) -> [f32; 2] {
        let Some([tx, tz]) = self.root_target else { return [0.0, 0.0] };
        let (dx, dz) = (tx - self.origin.x, tz - self.origin.z);
        let d = (dx * dx + dz * dz).sqrt();
        let max = self.max_root_shift();
        if d <= max || d < 1e-6 {
            [dx, dz]
        } else {
            [dx / d * max, dz / d * max]
        }
    }
}

/// What happened to the roots today, for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteerNews {
    None,
    /// Reached the target.
    Arrived,
    /// Reached as far toward the target as the roots can for now.
    AtReach,
    /// Rock in the way, about this far out (cm).
    Rock(u32),
}

impl World {
    /// Player action: steer the roots toward a point (x, z), or stop steering (None).
    pub fn set_root_target(&mut self, target: Option<[f32; 2]>) {
        let half = self.half_extent() - 0.05;
        self.player.root_target = target.map(|[x, z]| [x.clamp(-half, half), z.clamp(-half, half)]);
        self.player.steer_note = 0;
        self.version += 1;
    }

    /// One day of root steering: the far end grows toward the target while the plant grows, or
    /// draws back toward the stem when there is no target.
    pub fn steer_step(&mut self, rest: Rest, temp: f32) {
        let news = steer_roots(&mut self.player, &self.soil, rest == Rest::None && temp > STEER_MIN_TEMP);
        if news != SteerNews::None {
            self.version += 1;
        }
        match news {
            SteerNews::Arrived => self.log("Your roots have reached the spot you steered them to.".to_string()),
            SteerNews::AtReach => {
                let d = self.player.max_root_shift();
                self.log(format!("Your roots reach as far toward the spot as they can for now, {d:.1} m from the stem. They reach further as the root mass grows."));
            }
            SteerNews::Rock(cm) => self.log(format!("Your roots meet rock {:.1} m out and go no further that way. Steer them round it.", cm as f32 / 100.0)),
            SteerNews::None => {}
        }
    }
}

/// Move the far end of the roots one day toward where they are heading. `growing`: the plant
/// grows today, so the roots can grow out (drawing back happens any day).
pub fn steer_roots(p: &mut Plant, soil: &super::soil::Soil, growing: bool) -> SteerNews {
    if !p.alive {
        return SteerNews::None;
    }
    // Roots stretched far from the stem cost more to keep.
    let reach = p.root_shift[0].hypot(p.root_shift[1]);
    if growing && reach > 0.0 {
        let upkeep = p.root_mass * STEER_UPKEEP * reach;
        p.root_sugar -= upkeep;
        p.report.respiration += upkeep;
    }
    let want = p.root_heading();
    let cur = p.root_shift;
    let (dx, dz) = (want[0] - cur[0], want[1] - cur[1]);
    let gap = (dx * dx + dz * dz).sqrt();
    if gap <= ARRIVED {
        // Close enough: settle on it (out only while growing).
        if growing || want[0].hypot(want[1]) <= cur[0].hypot(cur[1]) {
            p.root_shift = want;
        }
        let cur = p.root_shift;
        if p.root_target.is_some() && p.steer_note & NOTE_ARRIVED == 0 && (cur[0] != 0.0 || cur[1] != 0.0) {
            let [tx, tz] = p.root_target.unwrap_or_default();
            let at_target = (tx - p.origin.x - cur[0]).hypot(tz - p.origin.z - cur[1]) <= ARRIVED * 2.0;
            if at_target {
                p.steer_note |= NOTE_ARRIVED;
                return SteerNews::Arrived;
            }
            if p.steer_note & NOTE_AT_REACH == 0 {
                p.steer_note |= NOTE_AT_REACH;
                return SteerNews::AtReach;
            }
        }
        return SteerNews::None;
    }
    let step = gap.min(STEER_RATE * (1.0 + STEER_REACH_K * p.reach_k()));
    let next = [cur[0] + dx / gap * step, cur[1] + dz / gap * step];
    // Growing toward a target (outward or sideways) is growth; drawing back with no target is free.
    let out = p.root_target.is_some() && next[0].hypot(next[1]) > 1e-4;
    if out {
        if !growing {
            return SteerNews::None;
        }
        // Rock stops the far end of the roots.
        let (tx, tz) = (p.origin.x + next[0], p.origin.z + next[1]);
        if soil.cell_at(tx, tz).is_some_and(|(x, z)| soil.rock[soil.idx(x, z)]) {
            if p.steer_note & NOTE_ROCK == 0 {
                p.steer_note |= NOTE_ROCK;
                return SteerNews::Rock((next[0].hypot(next[1]) * 100.0).round() as u32);
            }
            return SteerNews::None;
        }
        let cost = step * p.root_mass * STEER_COST;
        if p.root_sugar < cost * 2.0 {
            return SteerNews::None;
        }
        p.root_sugar -= cost;
        p.report.spent_growth += cost;
    }
    p.root_shift = next;
    SteerNews::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::dna::Dna;
    use crate::sim::soil::{RootZone, Soil};
    use bevy::math::Vec3;

    fn plant() -> Plant {
        let mut p = Plant::new(Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), Vec3::ZERO);
        p.root_mass = 4.0;
        p.root_sugar = 20.0;
        p
    }

    fn flat_soil() -> Soil {
        let mut s = Soil::generate(16, 16, 0.5, 1);
        s.rock.iter_mut().for_each(|r| *r = false);
        s
    }

    #[test]
    fn an_unsteered_zone_is_the_usual_disc() {
        let s = Soil::generate(16, 16, 0.5, 3);
        let a = RootZone::build(&s, 0.1, -0.2, 0.6, 0.5);
        let b = RootZone::build_toward(&s, 0.1, -0.2, 0.6, 0.5, [0.0, 0.0]);
        assert_eq!(a.cells.len(), b.cells.len());
        for (x, y) in a.cells.iter().zip(&b.cells) {
            assert_eq!((x.0, x.1), (y.0, y.1));
            assert!((x.2 - y.2).abs() < 1e-6);
        }
    }

    #[test]
    fn roots_grow_toward_the_target_pay_for_it_and_draw_back() {
        let soil = flat_soil();
        let mut p = plant();
        p.root_target = Some([1.0, 0.0]);
        let sugar = p.root_sugar;
        let mut news = Vec::new();
        for _ in 0..80 {
            news.push(steer_roots(&mut p, &soil, true));
        }
        assert!((p.root_shift[0] - 1.0).abs() < 0.05, "{:?}", p.root_shift);
        assert!(p.root_sugar < sugar, "growing out costs sugar");
        assert_eq!(news.iter().filter(|n| **n == SteerNews::Arrived).count(), 1);
        // The zone now reaches the target's cell and is densest out there.
        p.compute_demand(&soil, 1.0, 20.0);
        let far = soil.cell_at(1.0, 0.0).map(|(x, z)| soil.idx(x, z)).unwrap();
        let near = soil.cell_at(0.0, 0.0).map(|(x, z)| soil.idx(x, z)).unwrap();
        let share = |i: usize| p.root_zone.cells.iter().filter(|c| c.0 == i).map(|c| c.2).sum::<f32>();
        assert!(share(far) > share(near), "{} {}", share(far), share(near));
        // Not while resting.
        let before = p.root_shift;
        p.root_target = Some([-1.0, 0.0]);
        steer_roots(&mut p, &soil, false);
        assert_eq!(p.root_shift, before, "re-aiming is growth: not while resting");
        // No target: the roots draw back to the stem, for free, any day.
        p.root_target = None;
        let sugar = p.root_sugar;
        for _ in 0..80 {
            steer_roots(&mut p, &soil, false);
        }
        assert!(p.root_shift[0].abs() < 1e-3 && p.root_shift[1].abs() < 1e-3);
        assert_eq!(p.root_sugar, sugar);
    }

    #[test]
    fn roots_reach_only_so_far_and_stop_at_rock() {
        let mut soil = flat_soil();
        let mut p = plant();
        p.root_target = Some([5.0, 0.0]);
        for _ in 0..300 {
            steer_roots(&mut p, &soil, true);
        }
        assert!((p.root_shift[0] - p.max_root_shift()).abs() < 0.03, "{:?} {}", p.root_shift, p.max_root_shift());
        // Rock between the stem and the target.
        let mut q = plant();
        let (cx, cz) = soil.cell_at(-0.8, 0.0).unwrap();
        let i = soil.idx(cx, cz);
        soil.rock[i] = true;
        q.root_target = Some([-1.5, 0.0]);
        let news: Vec<SteerNews> = (0..200).map(|_| steer_roots(&mut q, &soil, true)).collect();
        assert!(q.root_shift[0] > -0.8, "{:?}", q.root_shift);
        assert_eq!(news.iter().filter(|n| matches!(n, SteerNews::Rock(_))).count(), 1);
    }

    #[test]
    fn a_save_from_before_steering_loads_unsteered() {
        let p = plant();
        let mut v = serde_json::to_value(&p).unwrap();
        let o = v.as_object_mut().unwrap();
        for k in ["root_target", "root_shift", "steer_note", "flowering", "flowers", "bloom", "growing_days"] {
            o.remove(k);
        }
        let q: Plant = serde_json::from_value(v).unwrap();
        assert!(q.root_target.is_none());
        assert_eq!(q.root_shift, [0.0, 0.0]);
        assert_eq!(q.flowering, 0.5);
        assert!(q.flowers.is_empty());
    }
}
