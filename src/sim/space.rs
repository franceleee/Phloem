//! Room in the plot. Things take up space: no two plants stand in one spot, nothing grows out of a
//! boulder or a log, and decor and animals keep out of each other's way. Every placement in the
//! world asks here first, so anything new gets the spacing for free:
//! - `plant_room` / `Rival::room`: how wide a plant is at the ground, as it is drawn.
//! - `World::ground`: the hard things lying on the ground (rocks, logs, stumps, mounds, root
//!   ridges, fallen branches). Made here from the world's seed and soil; the game draws exactly
//!   these, so the simulation and the picture agree on where they are.
//! - `World::room_for_plant`: whether a new plant fits at a spot; `World::thin_out`: when two
//!   neighbours grow into each other, the smaller one dies (self-thinning, as in a real stand).

use super::rival::{Form, Rival};
use super::world::{World, GRID};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Room left between two things that must not touch, m.
pub const GAP: f32 = 0.02;
/// A plant keeps the seedling look (a hair-thin stem) for its first days.
pub const SEEDLING_DAYS: f32 = 180.0;
/// Your plant's stem is drawn this much wider at the foot than the stem itself (root flare).
const PLAYER_FLARE: f32 = 2.0;

/// How wide a plant is at the ground (radius, m): the solid trunk or clump base as the 3D
/// renderer draws it (measured from its meshes: a broadleaf bole is about 0.3 of the wood's
/// drawn radius, a shrub's stems 0.15, a herb clump's base 0.2, a seedling's 0.15).
pub fn plant_room(form: Form, height: f32, crown_r: f32, age_days: f32) -> f32 {
    let h = height.max(0.08);
    if age_days < SEEDLING_DAYS {
        return (0.15 * (crown_r * 1.15).clamp(h * 0.45, h * 1.1)).max(0.01);
    }
    match form {
        Form::Tree => 0.3 * (crown_r * 1.05).clamp(h * 0.22, h * 0.75),
        Form::Shrub => 0.15 * (crown_r * 1.1).clamp(h * 0.35, h * 1.05),
        Form::Herb => 0.2 * (crown_r * 1.25).clamp(h * 0.45, h * 1.35),
    }
}

/// How wide a plant of this form is at the ground at height `h` (with the crown it grows there).
fn room_at(form: Form, h: f32) -> f32 {
    let (a, b, c) = form.params().crown;
    plant_room(form, h, a + b * h.powf(c), f32::MAX)
}

/// How wide a plant of this form gets at the ground once full grown.
pub fn mature_room(form: Form) -> f32 {
    room_at(form, form.params().max_height)
}

/// The room a new plant needs clear round it: what it takes at a metre tall (or full grown, if
/// smaller). It may grow wider later: into a neighbour (then `thin_out` settles who stays) or up
/// to a rock or log (then its trunk can thicken no more there, see `hold_at_ground`).
pub fn young_room(form: Form) -> f32 {
    room_at(form, form.params().max_height.min(1.0))
}

impl Rival {
    /// How wide it is at the ground now (see `plant_room`).
    pub fn room(&self) -> f32 {
        plant_room(self.form, self.height, self.crown_r, self.age)
    }
}

/// Something lying or standing on the ground that nothing may grow or be put inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// A stone on a rocky cell.
    Rock,
    /// A loose stone on desert or alpine ground.
    Cobble,
    Log,
    /// A mossy boulder (rocky cells in every biome; a few on open woodland ground).
    Boulder,
    Stump,
    Anthill,
    TermiteMound,
    RootRidge,
    /// A fallen branch.
    Branch,
}

/// One hard thing on the ground: a disc, or a capsule (logs, ridges, branches) along its turn.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundThing {
    pub kind: Thing,
    pub x: f32,
    pub z: f32,
    /// Half its length along `yaw` (0 for round things), m.
    pub half: f32,
    /// Its radius, m.
    pub r: f32,
    /// The scale it is drawn at.
    pub scale: [f32; 3],
    /// Its turn about the vertical (as `Quat::from_rotation_y`: local +x points to (cos, -sin)).
    pub yaw: f32,
    /// The biome it belongs to: None every biome, Some(false) the woodland, Some(true) the rainforest.
    pub only: Option<bool>,
}

impl GroundThing {
    fn axis(&self) -> (f32, f32) {
        (self.yaw.cos(), -self.yaw.sin())
    }

    fn ends(&self) -> ([f32; 2], [f32; 2]) {
        let (dx, dz) = self.axis();
        ([self.x - dx * self.half, self.z - dz * self.half], [self.x + dx * self.half, self.z + dz * self.half])
    }

    /// Distance from a point on the ground to its edge (negative inside).
    pub fn gap_to(&self, x: f32, z: f32) -> f32 {
        let (a, b) = self.ends();
        seg_point(a, b, [x, z]) - self.r
    }

    /// Whether a disc of radius `r` at (x, z) would touch it.
    pub fn touches_disc(&self, x: f32, z: f32, r: f32) -> bool {
        self.gap_to(x, z) < r + GAP
    }

    /// Whether two things touch.
    pub fn touches(&self, o: &GroundThing) -> bool {
        let (a, b) = self.ends();
        let (c, d) = o.ends();
        seg_seg(a, b, c, d) < self.r + o.r + GAP
    }

    /// Whether it lies on the ground of a rainforest (true) or another biome (false) game.
    pub fn shown_in(&self, rainforest: bool) -> bool {
        self.only.is_none_or(|o| o == rainforest)
    }
}

fn seg_point(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    let (abx, abz) = (b[0] - a[0], b[1] - a[1]);
    let len2 = abx * abx + abz * abz;
    let t = if len2 < 1e-9 { 0.0 } else { (((p[0] - a[0]) * abx + (p[1] - a[1]) * abz) / len2).clamp(0.0, 1.0) };
    (p[0] - a[0] - abx * t).hypot(p[1] - a[1] - abz * t)
}

fn seg_seg(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> f32 {
    let cross = |o: [f32; 2], p: [f32; 2], q: [f32; 2]| (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0]);
    let (d1, d2, d3, d4) = (cross(c, d, a), cross(c, d, b), cross(a, b, c), cross(a, b, d));
    if ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0)) && d1 != 0.0 && d2 != 0.0 && d3 != 0.0 && d4 != 0.0 {
        return 0.0; // they cross
    }
    seg_point(c, d, a).min(seg_point(c, d, b)).min(seg_point(a, b, c)).min(seg_point(a, b, d))
}

/// Unit sizes of the drawn meshes (radius at scale 1, measured from them; a test in the game
/// checks they still cover the meshes).
pub const ROCK_R: f32 = 1.06;
pub const BOULDER_R: f32 = 1.12;
pub const STUMP_R: f32 = 1.35;
pub const ANTHILL_R: f32 = 1.1;
pub const TERMITE_R: f32 = 1.12;
/// A root ridge is 1 long (x) and 0.8 wide (z) at scale 1; a branch 1 long, its twigs 0.6 wide.
pub const RIDGE_HALF_WIDTH: f32 = 0.4;
pub const BRANCH_HALF_WIDTH: f32 = 0.3;

/// The hard things on the ground of a world: made from its seed, its soil and where your plant
/// stands (a clearing is kept round the seed). Nothing here overlaps anything else here.
pub fn lay_ground(w: &World) -> Vec<GroundThing> {
    use super::biome::Biome;
    let s = &w.soil;
    let biome = w.biome();
    let po = w.player.origin;
    let mut out: Vec<GroundThing> = Vec::new();
    let put = |out: &mut Vec<GroundThing>, t: GroundThing, clearing: f32| {
        let inside = t.x.abs().max(t.z.abs()) + t.half + t.r < w.half_extent();
        if inside && t.gap_to(po.x, po.z) >= clearing && out.iter().all(|o| !o.touches(&t)) {
            out.push(t);
        }
    };
    // Stones: on rocky cells, and a few loose ones on desert and alpine ground.
    let mut rng = ChaCha8Rng::seed_from_u64(w.seed ^ 0xA11CE);
    for z in 0..GRID {
        for x in 0..GRID {
            let i = s.idx(x, z);
            let (cx, cz) = s.cell_centre(x, z);
            if (cx - po.x).powi(2) + (cz - po.z).powi(2) < 0.7 * 0.7 {
                continue;
            }
            let rocky = s.rock[i];
            let here = if rocky {
                let skip = if matches!(biome, Biome::Desert | Biome::Alpine) { 0.28 } else { 0.55 };
                rng.random::<f32>() >= skip
            } else {
                matches!(biome, Biome::Desert | Biome::Alpine) && rng.random::<f32>() < 0.045
            };
            if !here {
                continue;
            }
            let size: f32 = match biome {
                Biome::Desert => rng.random_range(0.10..0.30),
                Biome::Alpine => rng.random_range(0.08..0.26),
                _ => rng.random_range(0.08..0.24),
            };
            let (jx, jz) = (rng.random_range(-0.15..0.15), rng.random_range(-0.15..0.15));
            let sx = size * rng.random_range(0.9..1.5);
            let yaw = rng.random_range(0.0..6.28);
            let t = GroundThing { kind: if rocky { Thing::Rock } else { Thing::Cobble }, x: cx + jx, z: cz + jz, half: 0.0, r: sx.max(size) * ROCK_R, scale: [sx, size * 0.6, size], yaw, only: None };
            put(&mut out, t, 0.3);
        }
    }
    // Fallen logs here and there on damp ground (not in the desert or above the tree line).
    if !matches!(biome, Biome::Desert | Biome::Alpine) {
        let mut rng = ChaCha8Rng::seed_from_u64(w.seed ^ 0x1065);
        for z in 1..GRID - 1 {
            for x in 1..GRID - 1 {
                let i = s.idx(x, z);
                let (cx, cz) = s.cell_centre(x, z);
                if s.rock[i] || (cx - po.x).powi(2) + (cz - po.z).powi(2) < 1.2 * 1.2 {
                    continue;
                }
                if s.capacity[i][0] < 26.0 || rng.random::<f32>() >= 0.016 {
                    continue;
                }
                let len = rng.random_range(0.7..1.6);
                let r = rng.random_range(0.05..0.1);
                let yaw = rng.random_range(0.0..std::f32::consts::PI);
                put(&mut out, GroundThing { kind: Thing::Log, x: cx, z: cz, half: len * 0.5, r, scale: [len, r, r], yaw, only: None }, 0.5);
            }
        }
    }
    // Boulders, stumps, mounds, root ridges and fallen branches.
    let mut rng = ChaCha8Rng::seed_from_u64(w.seed ^ 0x9209 ^ 0x4A2D);
    for z in 0..GRID {
        for x in 0..GRID {
            let i = s.idx(x, z);
            let (cx, cz) = s.cell_centre(x, z);
            let near2 = (cx - po.x).powi(2) + (cz - po.z).powi(2);
            let moist = s.capacity[i][0];
            let at = |rng: &mut ChaCha8Rng, j: f32| (cx + rng.random_range(-j..j), cz + rng.random_range(-j..j), rng.random_range(0.0..std::f32::consts::TAU));
            if s.rock[i] {
                if rng.random::<f32>() < 0.3 {
                    let size = rng.random_range(0.2..0.4);
                    let (px, pz, yaw) = at(&mut rng, 0.12);
                    put(&mut out, GroundThing { kind: Thing::Boulder, x: px, z: pz, half: 0.0, r: size * BOULDER_R, scale: [size, size * 0.7, size], yaw, only: None }, 0.3);
                }
                continue;
            }
            if near2 < 0.5 * 0.5 {
                continue;
            }
            // Woodland.
            if near2 > 1.2 * 1.2 && rng.random::<f32>() < 0.012 {
                let size = rng.random_range(0.1..0.2);
                let tall = size * rng.random_range(0.7..1.3);
                let (px, pz, yaw) = at(&mut rng, 0.2);
                put(&mut out, GroundThing { kind: Thing::Stump, x: px, z: pz, half: 0.0, r: size * STUMP_R, scale: [size, tall, size], yaw, only: Some(false) }, 0.5);
            }
            if moist < 28.0 && rng.random::<f32>() < 0.02 {
                let size = rng.random_range(0.08..0.15);
                let (px, pz, yaw) = at(&mut rng, 0.2);
                put(&mut out, GroundThing { kind: Thing::Anthill, x: px, z: pz, half: 0.0, r: size * ANTHILL_R, scale: [size; 3], yaw, only: Some(false) }, 0.5);
            }
            if rng.random::<f32>() < 0.02 {
                let size = rng.random_range(0.5..1.0);
                let (px, pz, yaw) = at(&mut rng, 0.2);
                put(&mut out, GroundThing { kind: Thing::Branch, x: px, z: pz, half: size * 0.5, r: size * BRANCH_HALF_WIDTH, scale: [size; 3], yaw, only: Some(false) }, 0.3);
            }
            if moist > 24.0 && rng.random::<f32>() < 0.004 {
                let size = rng.random_range(0.2..0.35);
                let (px, pz, yaw) = at(&mut rng, 0.15);
                put(&mut out, GroundThing { kind: Thing::Boulder, x: px, z: pz, half: 0.0, r: size * BOULDER_R, scale: [size, size * 0.7, size], yaw, only: Some(false) }, 0.5);
            }
            // Rainforest.
            if near2 > 1.2 * 1.2 && rng.random::<f32>() < 0.008 {
                let size = rng.random_range(0.15..0.28);
                let (px, pz, yaw) = at(&mut rng, 0.15);
                put(&mut out, GroundThing { kind: Thing::TermiteMound, x: px, z: pz, half: 0.0, r: size * TERMITE_R, scale: [size; 3], yaw, only: Some(true) }, 0.5);
            }
            if moist > 22.0 && rng.random::<f32>() < 0.03 {
                let len = rng.random_range(0.5..1.2);
                let hs = rng.random_range(0.12..0.2);
                let (px, pz, yaw) = at(&mut rng, 0.15);
                put(&mut out, GroundThing { kind: Thing::RootRidge, x: px, z: pz, half: len * 0.5, r: hs * 2.0 * RIDGE_HALF_WIDTH, scale: [len, hs * 2.0, hs * 2.0], yaw, only: Some(true) }, 0.3);
            }
        }
    }
    out
}

impl World {
    /// Make the hard things on the ground again (a new world, a new seed spot, a loaded game).
    pub fn refresh_ground(&mut self) {
        self.ground = lay_ground(self);
    }

    /// How wide your plant is at the ground.
    pub fn player_room(&self) -> f32 {
        let r = self.player.phytomers.first().map(|p| p.radius).unwrap_or(0.005);
        (r * PLAYER_FLARE).max(0.03)
    }

    /// Whether a disc of radius `r` at (x, z) is clear of the hard things on the ground (of
    /// every biome's set: Gaea mode can show the other one).
    pub fn clear_of_ground(&self, x: f32, z: f32, r: f32) -> bool {
        self.ground.iter().all(|t| !t.touches_disc(x, z, r))
    }

    /// Whether a disc of radius `r` at (x, z) is clear of every plant's foot (yours and the
    /// living neighbours'), leaving out the neighbour with id `skip`.
    pub fn clear_of_plants(&self, x: f32, z: f32, r: f32, skip: Option<u32>) -> bool {
        let p = self.player.origin;
        if (x - p.x).hypot(z - p.z) < r + self.player_room() + GAP {
            return false;
        }
        self.rivals.iter().filter(|o| o.alive && Some(o.id) != skip).all(|o| (o.x - x).hypot(o.z - z) >= r + o.room() + GAP)
    }

    /// Whether a new plant of `form` can take root at (x, z): on the plot, not on rock, and with
    /// room for a young plant's foot (`young_room`) clear of the hard things on the ground, your
    /// plant and the plants standing there now.
    pub fn room_for_plant(&self, x: f32, z: f32, form: Form) -> bool {
        let h = self.half_extent() - 0.2;
        if x.abs() > h || z.abs() > h {
            return false;
        }
        let Some((cx, cz)) = self.soil.cell_at(x, z) else { return false };
        if self.soil.rock[self.soil.idx(cx, cz)] {
            return false;
        }
        let r = young_room(form);
        self.clear_of_ground(x, z, r) && self.clear_of_plants(x, z, r, None)
    }

    /// How far a plant standing at (x, z) is from the nearest hard thing on the ground (to its
    /// edge), m.
    pub fn ground_clearance(&self, x: f32, z: f32) -> f32 {
        self.ground.iter().map(|t| t.gap_to(x, z)).fold(f32::MAX, f32::min)
    }

    /// A neighbour whose trunk has grown up to a rock, a log or a stump can thicken no more on
    /// that side, so it grows no taller: its height is held where its foot just fits. Returns how
    /// many were held today.
    pub fn hold_at_ground(&mut self) -> usize {
        let mut held = 0;
        for i in 0..self.rivals.len() {
            if !self.rivals[i].alive {
                continue;
            }
            let (x, z) = (self.rivals[i].x, self.rivals[i].z);
            let room = self.rivals[i].room();
            let clear = self.ground_clearance(x, z) - GAP;
            if room <= clear {
                continue;
            }
            let r = &self.rivals[i];
            let (form, crown, age) = (r.form, r.crown_r, r.age);
            // The tallest height whose foot still fits (the foot widens with height).
            let (mut lo, mut hi) = (0.05f32, r.height);
            for _ in 0..16 {
                let mid = 0.5 * (lo + hi);
                if plant_room(form, mid, crown.min(Rival::crown_for(form, mid)), age) <= clear {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            if lo < self.rivals[i].height {
                self.rivals[i].hold_height(lo);
                held += 1;
            }
        }
        held
    }

    /// Whether a new neighbour (already made, at its spot and size) fits there: `room_for_plant`,
    /// and its foot as it is now (an established plant or a runner starts bigger than a seedling)
    /// clear of the plants standing there.
    pub fn fits_new(&self, r: &Rival) -> bool {
        let room = r.room();
        self.room_for_plant(r.x, r.z, r.form) && self.clear_of_ground(r.x, r.z, room) && self.clear_of_plants(r.x, r.z, room, None)
    }

    /// Self-thinning: where two living neighbours have grown into each other, the smaller one
    /// dies; so does a neighbour grown into your plant's foot (your plant holds its ground; new
    /// plants keep far enough from it that only a game saved before plants took up room has one).
    /// Returns where each one stood, how tall it was and whether it was of your line.
    pub fn thin_out(&mut self) -> Vec<(f32, f32, f32, bool)> {
        let n = self.rivals.len();
        let mut died = Vec::new();
        let (px, pz, proom) = (self.player.origin.x, self.player.origin.z, self.player_room());
        // Biggest first, so a small plant never kills a big one.
        let mut order: Vec<usize> = (0..n).filter(|&i| self.rivals[i].alive).collect();
        order.sort_by(|&a, &b| self.rivals[b].height.partial_cmp(&self.rivals[a].height).unwrap_or(std::cmp::Ordering::Equal));
        let mut standing: Vec<usize> = Vec::with_capacity(order.len());
        for i in order {
            let r = &self.rivals[i];
            let room = r.room();
            let into_player = (r.x - px).hypot(r.z - pz) < room + proom;
            let into_bigger = standing.iter().any(|&j| {
                let o = &self.rivals[j];
                (o.x - r.x).hypot(o.z - r.z) < room + o.room()
            });
            if into_player || into_bigger {
                let r = &self.rivals[i];
                let gone = (r.x, r.z, r.height, r.lineage.is_some());
                self.rivals[i].alive = false;
                died.push(gone);
            } else {
                standing.push(i);
            }
        }
        if !died.is_empty() {
            self.version += 1;
        }
        died
    }

    /// Settle a world that was made or saved before plants took up room: a neighbour standing
    /// inside a bigger one, inside your plant's foot or on a hard thing on the ground is moved to
    /// the nearest free spot close by (or, a plain neighbour that fits nowhere, taken out).
    /// Plants of your line are only ever moved. Returns (moved, removed).
    pub fn settle_plants(&mut self) -> (usize, usize) {
        let mut order: Vec<usize> = (0..self.rivals.len()).filter(|&i| self.rivals[i].alive).collect();
        order.sort_by(|&a, &b| self.rivals[b].height.partial_cmp(&self.rivals[a].height).unwrap_or(std::cmp::Ordering::Equal));
        let (px, pz, proom) = (self.player.origin.x, self.player.origin.z, self.player_room());
        let h = self.half_extent() - 0.2;
        let mut placed: Vec<(f32, f32, f32)> = Vec::new();
        let mut gone: Vec<usize> = Vec::new();
        let mut moved = 0;
        for i in order {
            let room = self.rivals[i].room();
            let free = |x: f32, z: f32, placed: &[(f32, f32, f32)]| -> bool {
                x.abs() <= h
                    && z.abs() <= h
                    && (x - px).hypot(z - pz) >= room + proom + GAP
                    && placed.iter().all(|&(ox, oz, or)| (ox - x).hypot(oz - z) >= room + or + GAP)
                    && self.clear_of_ground(x, z, room)
                    && self.soil.cell_at(x, z).is_some_and(|(cx, cz)| !self.soil.rock[self.soil.idx(cx, cz)])
            };
            let (x0, z0) = (self.rivals[i].x, self.rivals[i].z);
            if free(x0, z0, &placed) {
                placed.push((x0, z0, room));
                continue;
            }
            // Search outward in rings, a few dozen spots up to a couple of metres away.
            let mut found = None;
            'search: for ring in 1..=24 {
                let d = ring as f32 * (room * 0.5).max(0.05);
                let steps = 8 + ring * 2;
                for k in 0..steps {
                    let a = k as f32 / steps as f32 * std::f32::consts::TAU + ring as f32 * 0.37;
                    let (x, z) = (x0 + a.cos() * d, z0 + a.sin() * d);
                    if free(x, z, &placed) {
                        found = Some((x, z));
                        break 'search;
                    }
                }
            }
            match found {
                Some((x, z)) => {
                    self.rivals[i].x = x;
                    self.rivals[i].z = z;
                    placed.push((x, z, room));
                    moved += 1;
                }
                None if self.rivals[i].lineage.is_none() => gone.push(i),
                None => placed.push((x0, z0, room)),
            }
        }
        let removed = gone.len();
        if removed > 0 {
            gone.sort_unstable();
            for i in gone.into_iter().rev() {
                self.rivals.remove(i);
            }
        }
        if moved + removed > 0 {
            self.version += 1;
        }
        (moved, removed)
    }
}

impl World {
    /// What stands inside what (for tests and the smoke test): (pairs of plants grown into each
    /// other or into your plant's foot, plants on a hard thing, pairs of hard things touching).
    pub fn overlaps(&self) -> (usize, usize, usize) {
        let alive: Vec<&Rival> = self.rivals.iter().filter(|r| r.alive).collect();
        let (px, pz, proom) = (self.player.origin.x, self.player.origin.z, self.player_room());
        let mut plants = alive.iter().filter(|r| (r.x - px).hypot(r.z - pz) < r.room() + proom).count();
        for (k, a) in alive.iter().enumerate() {
            for b in &alive[k + 1..] {
                if (a.x - b.x).hypot(a.z - b.z) < a.room() + b.room() {
                    plants += 1;
                }
            }
        }
        let on_ground = alive.iter().filter(|r| self.ground.iter().any(|t| t.gap_to(r.x, r.z) < r.room())).count() + usize::from(self.ground_clearance(px, pz) < proom);
        let mut things = 0;
        for (k, a) in self.ground.iter().enumerate() {
            for b in &self.ground[k + 1..] {
                if a.touches(b) {
                    things += 1;
                }
            }
        }
        (plants, on_ground, things)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::biome::Biome;

    fn overlaps(w: &World) -> (usize, usize, usize) {
        w.overlaps()
    }

    #[test]
    fn a_new_world_has_nothing_inside_anything() {
        for biome in Biome::ALL {
            for seed in [1u64, 7, 42] {
                let w = World::new_in(seed, biome);
                assert!(!w.ground.is_empty() || matches!(biome, Biome::Wetland), "{biome:?} {seed}: no rocks or logs at all");
                assert_eq!(overlaps(&w), (0, 0, 0), "{biome:?} seed {seed}: (plants in plants, plants on hard things, hard things in each other)");
                assert!(w.alive_rivals() > 120, "{biome:?} seed {seed}: only {} neighbours", w.alive_rivals());
                let o = w.player.origin;
                assert!(w.ground.iter().all(|t| t.gap_to(o.x, o.z) > 0.25), "a hard thing on your seed");
            }
        }
    }

    #[test]
    fn plants_stay_apart_for_years() {
        // Seed rain, seed bank, runners and growth for two years: still nothing inside anything.
        for biome in [Biome::Woodland, Biome::Rainforest] {
            let mut w = World::new_in(5, biome);
            for _ in 0..(2 * 365) {
                w.step_day();
            }
            assert_eq!(overlaps(&w), (0, 0, 0), "{biome:?} after 2 years");
            assert!(w.alive_rivals() > 80, "{biome:?}: thinning left only {}", w.alive_rivals());
        }
    }

    #[test]
    fn the_smaller_of_two_crowded_plants_dies() {
        let mut w = World::new(3);
        w.rivals.retain(|r| !r.alive);
        let dna = crate::sim::dna::Dna::from_str("");
        let big = Rival::new_as(Form::Tree, 9001, 0, 4.0, 4.0, dna.clone(), 10.0);
        let small = Rival::new_as(Form::Tree, 9002, 0, 4.1, 4.0, dna, 2.0);
        w.rivals.push(big);
        w.rivals.push(small);
        assert_eq!(w.thin_out().len(), 1);
        assert!(w.rivals.iter().find(|r| r.id == 9001).unwrap().alive, "the big one stands");
        assert!(!w.rivals.iter().find(|r| r.id == 9002).unwrap().alive, "the small one died");
        assert!(!w.room_for_plant(4.05, 4.0, Form::Herb), "no room inside a trunk");
    }

    #[test]
    fn a_trunk_grown_up_to_a_boulder_grows_no_taller() {
        let mut w = World::new(3);
        w.rivals.retain(|r| !r.alive);
        let dna = crate::sim::dna::Dna::from_str("");
        let mut tree = Rival::new_as(Form::Tree, 9001, 0, 4.0, 4.0, dna, 10.0);
        let tall = tree.height;
        tree.x = 4.0;
        w.ground = vec![GroundThing { kind: Thing::Boulder, x: 4.0 + tree.room() * 0.6 + 0.3, z: 4.0, half: 0.0, r: 0.3, scale: [0.3; 3], yaw: 0.0, only: None }];
        w.rivals.push(tree);
        assert_eq!(w.hold_at_ground(), 1);
        let r = &w.rivals[w.rivals.len() - 1];
        assert!(r.alive && r.height < tall, "held lower: {} from {tall}", r.height);
        assert!(r.room() <= w.ground_clearance(r.x, r.z), "its foot fits beside the boulder");
        assert_eq!(w.hold_at_ground(), 0, "held once, then it just stays");
    }
}
