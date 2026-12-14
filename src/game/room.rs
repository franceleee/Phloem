//! Room for the decor: the game's side of src/sim/space.rs. Grass, flowers, mushrooms, ground
//! plants and props each ask here before they are put down, so none stands inside a rock, a log,
//! a trunk or another clump; and when a neighbour's trunk later grows over one, it is hidden
//! (it does not poke out of the bark).

use super::below::{Decor, GroundCut};
use super::{DayTicked, Sim};
use crate::sim::space::GAP;
use crate::sim::World;
use bevy::prelude::*;

pub struct RoomPlugin;

impl Plugin for RoomPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoftRoom>().add_systems(Update, overgrow);
    }
}

/// How much ground a piece of decor covers (radius, m) and the biome it belongs to (None: every
/// biome). Decor with one is hidden while a plant's foot covers its middle.
#[derive(Component)]
pub struct Footprint(pub f32, pub Option<bool>);

/// Whether a plant's foot covers it now (kept so the Below cut-away can respect it too).
#[derive(Component, Default)]
pub struct Overgrown(pub bool);

/// Who put a clump down, so one placer can clear its own clumps and place again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placer {
    Scene,
    Props,
    Understory,
}

/// The clumps placed in the current world: (x, z, radius, biome it belongs to, placer). Clumps
/// (aroids, pitchers, flowers, mushrooms, ground plants...) never overlap each other; low cover
/// (grass, clover, pebbles) may lie among them.
#[derive(Resource, Default)]
pub struct SoftRoom(pub Vec<(f32, f32, f32, Option<bool>, Placer)>);

/// Whether two things meant for these biomes can be seen together (None: every biome).
pub fn together(a: Option<bool>, b: Option<bool>) -> bool {
    a.is_none() || b.is_none() || a == b
}

impl SoftRoom {
    /// Forget everything one placer put down (it is about to place again).
    pub fn clear(&mut self, who: Placer) {
        self.0.retain(|c| c.4 != who);
    }

    /// Whether a piece of decor of radius `r` fits at (x, z): clear of the hard things on the
    /// ground and of every plant's foot, and (a clump) of the other clumps. Takes the spot if so.
    pub fn take(&mut self, w: &World, x: f32, z: f32, r: f32, only: Option<bool>, clump: bool, who: Placer) -> bool {
        let hard_ok = w.ground.iter().filter(|t| together(t.only, only)).all(|t| !t.touches_disc(x, z, r));
        if !hard_ok || !w.clear_of_plants(x, z, r * 0.5, None) {
            return false;
        }
        if clump {
            if self.0.iter().any(|&(cx, cz, cr, co, _)| together(co, only) && (cx - x).hypot(cz - z) < cr + r + GAP) {
                return false;
            }
            self.0.push((x, z, r, only, who));
        }
        true
    }
}

/// Every plant's foot (yours and the living neighbours'), bucketed by place for quick looks.
pub struct Feet {
    cells: std::collections::HashMap<(i32, i32), Vec<(f32, f32, f32)>>,
}

/// Bucket size, m: wider than the widest foot, so a look at the 3 x 3 buckets round a spot is enough.
const FEET_CELL: f32 = 1.5;

impl Feet {
    pub fn of(w: &World) -> Self {
        let mut cells: std::collections::HashMap<(i32, i32), Vec<(f32, f32, f32)>> = std::collections::HashMap::new();
        let key = |x: f32, z: f32| ((x / FEET_CELL).floor() as i32, (z / FEET_CELL).floor() as i32);
        let o = w.player.origin;
        cells.entry(key(o.x, o.z)).or_default().push((o.x, o.z, w.player_room()));
        for r in w.rivals.iter().filter(|r| r.alive) {
            cells.entry(key(r.x, r.z)).or_default().push((r.x, r.z, r.room()));
        }
        Self { cells }
    }

    /// Whether a disc of radius `r` at (x, z) reaches into any plant's foot.
    pub fn covers(&self, x: f32, z: f32, r: f32) -> bool {
        let (cx, cz) = ((x / FEET_CELL).floor() as i32, (z / FEET_CELL).floor() as i32);
        (-1..=1).any(|dz| (-1..=1).any(|dx| self.cells.get(&(cx + dx, cz + dz)).is_some_and(|v| v.iter().any(|&(fx, fz, fr)| (fx - x).hypot(fz - z) < fr + r))))
    }
}

/// Every simulated day (and when decor is new): hide the decor a plant's foot has grown over,
/// show it again once the plant is gone. Only decor near a foot that appeared, went or widened
/// since the last look is looked at again (a full look when decor is placed).
#[allow(clippy::too_many_arguments)]
pub(super) fn overgrow(
    ticked: Res<DayTicked>,
    sim: Res<Sim>,
    cut: Res<GroundCut>,
    added: Query<(), Added<Footprint>>,
    mut seen: Local<u64>,
    mut last: Local<std::collections::HashMap<u32, (f32, f32, f32)>>,
    mut grid: Local<std::collections::HashMap<(i32, i32), Vec<Entity>>>,
    all: Query<(Entity, &Decor), With<Footprint>>,
    mut q: Query<(&Decor, &Footprint, &mut Overgrown, &mut Visibility)>,
) {
    let w = &sim.0;
    let fresh = !added.is_empty();
    if !ticked.0 && !fresh && *seen == w.version {
        return;
    }
    *seen = w.version;
    let key = |x: f32, z: f32| ((x / FEET_CELL).floor() as i32, (z / FEET_CELL).floor() as i32);
    // Every foot now, by plant (your plant under its own key).
    let mut now: std::collections::HashMap<u32, (f32, f32, f32)> = std::collections::HashMap::with_capacity(w.rivals.len() + 1);
    now.insert(u32::MAX, (w.player.origin.x, w.player.origin.z, w.player_room()));
    for r in w.rivals.iter().filter(|r| r.alive) {
        now.insert(r.id, (r.x, r.z, r.room()));
    }
    let feet = Feet::of(w);
    let look = |d: &Decor, f: &Footprint, o: &mut Overgrown, vis: &mut Visibility| {
        let over = feet.covers(d.0.x, d.0.z, f.0 * 0.5);
        if over != o.0 {
            o.0 = over;
            let want = if over || cut.removes(d.0) { Visibility::Hidden } else { Visibility::Inherited };
            if *vis != want {
                *vis = want;
            }
        }
    };
    if fresh {
        // New decor (a world was made or loaded): sort it into buckets and look at all of it.
        grid.clear();
        for (e, d) in &all {
            grid.entry(key(d.0.x, d.0.z)).or_default().push(e);
        }
        for (d, f, mut o, mut vis) in &mut q {
            look(d, f, &mut o, &mut vis);
        }
        *last = now;
        return;
    }
    // Feet that appeared, went or changed by more than a centimetre: the decor round them.
    let mut changed: Vec<(f32, f32, f32)> = Vec::new();
    for (id, &(x, z, r)) in &now {
        match last.get(id) {
            Some(&(ox, oz, or)) if (ox - x).abs() < 1e-4 && (oz - z).abs() < 1e-4 && (or - r).abs() < 0.01 => {}
            Some(&(ox, oz, or)) => {
                changed.push((x, z, r));
                changed.push((ox, oz, or));
            }
            None => changed.push((x, z, r)),
        }
    }
    for (id, &old) in last.iter() {
        if !now.contains_key(id) {
            changed.push(old);
        }
    }
    if !changed.is_empty() {
        let mut near: Vec<Entity> = Vec::new();
        for &(x, z, r) in &changed {
            // Decor is at most about a metre wide; a foot's reach plus that covers it.
            let reach = ((r + 1.0) / FEET_CELL).ceil() as i32;
            let (cx, cz) = key(x, z);
            for dz in -reach..=reach {
                for dx in -reach..=reach {
                    if let Some(v) = grid.get(&(cx + dx, cz + dz)) {
                        near.extend(v.iter().copied());
                    }
                }
            }
        }
        near.sort_unstable();
        near.dedup();
        for e in near {
            if let Ok((d, f, mut o, mut vis)) = q.get_mut(e) {
                look(d, f, &mut o, &mut vis);
            }
        }
    }
    *last = now;
}
