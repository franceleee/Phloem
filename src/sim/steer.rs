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
const NOTE_SHORT: u8 = 8;
const NOTE_WAITING: u8 = 16;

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
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SteerNews {
    None,
    /// Reached the target.
    Arrived,
    /// Reached as far toward the target as the roots can for now.
    AtReach,
    /// Rock in the way, about this far out (cm).
    Rock(u32),
    /// Too little stored sugar to grow out; about this much is needed, g.
    Short(f32),
    /// The plant rests or it is cold: the roots wait (true: resting, false: cold).
    Waiting(bool),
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
        let mut news = steer_roots(&mut self.player, &self.soil, rest == Rest::None && temp > STEER_MIN_TEMP);
        let p = &mut self.player;
        if p.steer_state == SteerState::Resting {
            // Say which: the rest, or the cold.
            let resting = rest != Rest::None;
            if !resting {
                p.steer_state = SteerState::Cold;
            }
            let moving = p.root_target.is_some_and(|[tx, tz]| (tx - p.origin.x - p.root_shift[0]).hypot(tz - p.origin.z - p.root_shift[1]) > ARRIVED * 2.0);
            if moving && p.steer_note & NOTE_WAITING == 0 {
                p.steer_note |= NOTE_WAITING;
                news = SteerNews::Waiting(resting);
            }
        } else if p.steer_note & NOTE_WAITING != 0 && !matches!(p.steer_state, SteerState::Resting | SteerState::Cold) {
            p.steer_note &= !NOTE_WAITING;
        }
        if news != SteerNews::None {
            self.version += 1;
        }
        match news {
            SteerNews::Arrived => self.log("Your roots have reached the spot you steered them to.".to_string()),
            SteerNews::AtReach => {
                let d = self.player.max_root_shift();
                self.log(format!("Your roots reach as far toward the spot as they can for now, {d:.1} m from the stem. They reach further as the root mass grows."));
            }
            SteerNews::Rock(cm) => self.log(format!("Your roots meet rock {:.1} m out in that direction and go no further that way. Aim a little to one side to go round it.", cm as f32 / 100.0)),
            SteerNews::Short(need) => self.log(format!("Your roots have stopped: growing them out is paid from the stored sugar, and the stores are too low. They go on once about {need:.2} g is stored.")),
            SteerNews::Waiting(true) => self.log("Your roots wait: the plant is resting, and roots only grow while it grows. They go on when the rest ends.".to_string()),
            SteerNews::Waiting(false) => self.log("Your roots wait: the soil is too cold for roots to grow (5 C or below). They go on on a warmer day.".to_string()),
            SteerNews::None => {}
        }
    }
}

/// What the steered roots are doing today, or what holds them back (shown under the mouse in
/// Below; not saved, set every day).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum SteerState {
    /// Not steered, and back at the stem.
    #[default]
    Idle,
    /// No target: drawing back toward the stem (free, any day).
    Back,
    /// Swinging round the stem toward the spot: degrees still to turn.
    Turning(f32),
    /// Growing out toward the spot: metres still to go.
    Out(f32),
    /// At the spot.
    There,
    /// As far toward the spot as they reach for now (m from the stem).
    AtReach(f32),
    /// The plant rests (winter or the dry season): roots do not grow until it grows again.
    Resting,
    /// Too cold for roots to grow (5 C or below).
    Cold,
    /// The stores are too low to pay for growing out: about this much stored sugar is needed, g.
    Short(f32),
    /// Rock this far out (m) in the direction of the spot.
    Rock(f32),
}

/// How fast the roots swing round the stem toward a new direction, radians a day (about 14
/// degrees: a quarter turn in about a week). New side roots grow that way from the roots already
/// out there, so turning is quick and cheap; only reaching further out is slow.
pub const TURN_RATE: f32 = 0.25;
/// Sugar for turning, g C per metre of arc per gram of root (a quarter of growing out).
pub const TURN_COST: f32 = 0.05;
/// How close to the stem rock is ignored (the stem's own cell never blocks), m.
const ROCK_FROM: f32 = 0.15;

/// How far the roots can run from the stem in direction `ang` before rock, up to `len` (m).
pub fn clear_length(soil: &super::soil::Soil, ox: f32, oz: f32, ang: f32, len: f32) -> f32 {
    let (dx, dz) = (ang.cos(), ang.sin());
    let mut d = ROCK_FROM;
    while d <= len {
        if soil.cell_at(ox + dx * d, oz + dz * d).is_some_and(|(x, z)| soil.rock[soil.idx(x, z)]) {
            return (d - 0.05).max(0.0);
        }
        d += 0.05;
    }
    len
}

/// The smallest signed angle from `a` to `b`.
fn wrap(d: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let d = d.rem_euclid(t);
    if d > std::f32::consts::PI { d - t } else { d }
}

/// One day of the steered roots. They swing round the stem toward the target's direction
/// (quick and cheap), grow out toward it (slow and costly), stop at rock in that direction and
/// at the reach for now, and draw back for free. `growing`: the plant grows today (it does not
/// while resting or in the cold; the caller names which). Sets `p.steer_state`.
pub fn steer_roots(p: &mut Plant, soil: &super::soil::Soil, growing: bool) -> SteerNews {
    if !p.alive {
        return SteerNews::None;
    }
    let cur = p.root_shift;
    let len = cur[0].hypot(cur[1]);
    // Roots stretched far from the stem cost more to keep.
    if growing && len > 0.0 {
        let upkeep = p.root_mass * STEER_UPKEEP * len;
        p.root_sugar -= upkeep;
        p.report.respiration += upkeep;
    }
    let k = 1.0 + STEER_REACH_K * p.reach_k();
    let rate = STEER_RATE * k;
    let Some([tx, tz]) = p.root_target else {
        // No target: draw back toward the stem, free, any day.
        let back = (len - rate).max(0.0);
        p.root_shift = if len > 1e-6 { [cur[0] / len * back, cur[1] / len * back] } else { [0.0, 0.0] };
        p.steer_state = if back > 1e-4 { SteerState::Back } else { SteerState::Idle };
        return SteerNews::None;
    };
    let (dx, dz) = (tx - p.origin.x, tz - p.origin.z);
    let dist = dx.hypot(dz);
    let reach = p.max_root_shift();
    let want_ang = dz.atan2(dx);
    let mut ang = if len > 1e-4 { cur[1].atan2(cur[0]) } else { want_ang };
    let mut new_len = len;
    let want_len = dist.min(reach);
    if !growing {
        // Resting or cold: no growth. Roots longer than wanted may still draw back.
        if len > want_len + ARRIVED {
            new_len = want_len.max(len - rate);
        }
        p.root_shift = [ang.cos() * new_len, ang.sin() * new_len];
        p.steer_state = SteerState::Resting;
        return SteerNews::None;
    }
    let mut short = None;
    // Turn: swing round the stem toward the target.
    let turn_left = wrap(want_ang - ang);
    if turn_left.abs() > 1e-3 && len > 1e-4 {
        let turn = turn_left.clamp(-TURN_RATE * k, TURN_RATE * k);
        let cost = turn.abs() * len * p.root_mass * TURN_COST;
        if p.root_sugar >= cost * 2.0 {
            p.root_sugar -= cost;
            p.report.spent_growth += cost;
            ang += turn;
        } else {
            short = Some(cost * 2.0);
        }
    } else {
        ang = want_ang;
    }
    // Reach: out toward the target (slow, costly), or back toward it for free.
    if len < want_len - ARRIVED * 0.5 {
        let step = (want_len - len).min(rate);
        let cost = step * p.root_mass * STEER_COST;
        if p.root_sugar >= cost * 2.0 {
            p.root_sugar -= cost;
            p.report.spent_growth += cost;
            new_len = len + step;
        } else {
            short = Some(short.unwrap_or(0.0).max(cost * 2.0));
        }
    } else if len > want_len + ARRIVED * 0.5 {
        new_len = want_len.max(len - rate);
    }
    // Rock in this direction stops the roots short of it.
    let clear = clear_length(soil, p.origin.x, p.origin.z, ang, new_len.max(len));
    let mut rock = None;
    if clear < new_len {
        new_len = clear;
        rock = Some(clear);
    }
    // Is there rock between here and the spot, straight out from the stem?
    let ahead = clear_length(soil, p.origin.x, p.origin.z, want_ang, want_len);
    if ahead < want_len - ARRIVED {
        rock = Some(ahead);
    }
    p.root_shift = [ang.cos() * new_len, ang.sin() * new_len];
    let turning = wrap(want_ang - ang).abs();
    let at_len = (new_len - want_len.min(rock.unwrap_or(f32::MAX))).abs() <= ARRIVED;
    p.steer_state = if let Some(need) = short {
        SteerState::Short(need.max(p.root_sugar + 0.01))
    } else if turning > 0.03 {
        SteerState::Turning(turning.to_degrees())
    } else if let Some(at) = rock.filter(|_| at_len) {
        SteerState::Rock(at)
    } else if !at_len {
        SteerState::Out(want_len - new_len)
    } else if dist > reach + ARRIVED {
        SteerState::AtReach(reach)
    } else {
        SteerState::There
    };
    // The log, once per target for each kind of news.
    match p.steer_state {
        SteerState::There if p.steer_note & NOTE_ARRIVED == 0 => {
            p.steer_note |= NOTE_ARRIVED;
            SteerNews::Arrived
        }
        SteerState::AtReach(_) if p.steer_note & NOTE_AT_REACH == 0 => {
            p.steer_note |= NOTE_AT_REACH;
            SteerNews::AtReach
        }
        SteerState::Rock(at) if p.steer_note & NOTE_ROCK == 0 => {
            p.steer_note |= NOTE_ROCK;
            SteerNews::Rock((at * 100.0).round() as u32)
        }
        SteerState::Short(need) if p.steer_note & NOTE_SHORT == 0 => {
            p.steer_note |= NOTE_SHORT;
            SteerNews::Short(need)
        }
        _ => SteerNews::None,
    }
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
    fn turning_swings_round_the_stem_instead_of_dragging_across() {
        let soil = flat_soil();
        let mut p = plant();
        p.root_target = Some([1.0, 0.0]);
        for _ in 0..80 {
            steer_roots(&mut p, &soil, true);
        }
        assert!((p.root_shift[0] - 1.0).abs() < 0.05);
        // A quarter turn: the roots keep their reach and swing round within about a week.
        p.root_target = Some([0.0, 1.0]);
        p.steer_note = 0;
        let sugar = p.root_sugar;
        let mut days = 0;
        loop {
            steer_roots(&mut p, &soil, true);
            let len = p.root_shift[0].hypot(p.root_shift[1]);
            assert!(len > 0.9, "the reach is kept while turning: {len}");
            days += 1;
            if p.steer_state == SteerState::There || days >= 60 {
                break;
            }
        }
        assert!((p.root_shift[1] - 1.0).abs() < 0.05, "{:?}", p.root_shift);
        assert!(days <= 10, "a quarter turn took {days} days");
        assert!(p.root_sugar < sugar && sugar - p.root_sugar < 1.0, "turning costs a little: {}", sugar - p.root_sugar);
        assert_eq!(p.steer_state, SteerState::There);
        // A half turn while resting: nothing moves, and the state says why.
        p.root_target = Some([0.0, -1.0]);
        let before = p.root_shift;
        steer_roots(&mut p, &soil, false);
        assert_eq!(p.root_shift, before);
        assert_eq!(p.steer_state, SteerState::Resting);
        // Out of sugar: it stops and says how much it needs.
        p.root_target = Some([-1.5, 0.0]);
        p.root_sugar = 0.0;
        steer_roots(&mut p, &soil, true);
        assert!(matches!(p.steer_state, SteerState::Short(n) if n > 0.0), "{:?}", p.steer_state);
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
