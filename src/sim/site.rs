//! Where the seed sprouts: three kinds of spot on the plot, chosen on the seed screen.
//! Clearing is the open patch the game has always started in; Shade lies under a tree's crown;
//! Rock is a pocket beside a rock. What each means for the plant is not scripted: it follows
//! from the light, the soil and the neighbours at the spot.

use super::world::World;
use bevy::math::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Site {
    #[default]
    Clearing,
    Shade,
    Rock,
}

impl Site {
    pub const ALL: [Site; 3] = [Site::Clearing, Site::Shade, Site::Rock];

    pub fn name(self) -> &'static str {
        match self {
            Site::Clearing => "Clearing",
            Site::Shade => "Shade",
            Site::Rock => "Rock",
        }
    }
}

/// Neighbours closer than this to the new seed are cleared away (no plant grows through another).
const SEED_ROOM: f32 = 0.4;

impl World {
    /// The best spot for a kind of site, if the plot has one (x, z).
    pub fn find_site(&self, site: Site) -> Option<(f32, f32)> {
        if site == Site::Clearing {
            return Some((self.clearing.x, self.clearing.z));
        }
        let mut best: Option<(f32, f32, f32)> = None;
        let s = &self.soil;
        for cz in 1..s.nz - 1 {
            for cx in 1..s.nx - 1 {
                let (x, z) = s.cell_centre(cx, cz);
                if x.abs() > 4.5 || z.abs() > 4.5 || s.rock[s.idx(cx, cz)] {
                    continue;
                }
                let mut nearest = f32::MAX;
                let mut shade = 0.0f32;
                // How far out in the shade the spot lies: 0 under the middle of a crown, 1 at its edge
                // (of the crown it is least deep in).
                let mut edge = 0.0f32;
                for r in self.rivals.iter().filter(|r| r.alive) {
                    let d = ((r.x - x).powi(2) + (r.z - z).powi(2)).sqrt();
                    nearest = nearest.min(d);
                    if r.height > 1.0 && d < r.crown_r {
                        shade += 1.0;
                        edge = edge.max(d / r.crown_r);
                    }
                }
                if nearest < SEED_ROOM + 0.1 {
                    continue;
                }
                let rocks = (cz - 1..=cz + 1).flat_map(|zz| (cx - 1..=cx + 1).map(move |xx| (xx, zz))).filter(|&(xx, zz)| s.rock[s.idx(xx, zz)]).count() as f32;
                let away = (x * x + z * z).sqrt();
                let score = match site {
                    // Dappled shade: one crown, near its edge, not deep under several.
                    Site::Shade if shade >= 1.0 => 10.0 - (shade - 1.0) * 6.0 - (edge - 0.85).abs() * 4.0 + nearest.min(1.5) - away * 0.3,
                    Site::Rock if rocks >= 2.0 => rocks * 2.0 + nearest.min(2.0) - shade * 2.0 - away * 0.2,
                    _ => continue,
                };
                if best.is_none_or(|b| score > b.2) {
                    best = Some((x, z, score));
                }
            }
        }
        best.map(|b| (b.0, b.1))
    }

    /// Move the sprouting spot (day 0, before planting). Returns false when the plot has no such
    /// spot (the seed stays where it is).
    pub fn set_site(&mut self, site: Site) -> bool {
        let Some((x, z)) = self.find_site(site) else { return false };
        let origin = Vec3::new(x, self.soil.ground_height(x, z), z);
        let dna = self.player.dna.clone();
        self.player = super::plant::Plant::new(dna, origin);
        self.player.season_rest = self.biome().params().climate.rest;
        self.player.refresh_geometry();
        self.rivals.retain(|r| ((r.x - x).powi(2) + (r.z - z).powi(2)).sqrt() >= SEED_ROOM);
        self.site = site;
        self.explored = vec![false; super::world::GRID * super::world::GRID];
        self.explore_step();
        self.version += 1;
        true
    }
}
