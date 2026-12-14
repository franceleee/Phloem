//! Offspring (DNA_DESIGN.md section 7): your plant's seeds travel the way its species' seeds do,
//! lie in the soil until the season and the ground suit them, and some sprout into seedlings of
//! your line; a species with runners also roots new plants from its own tissue. Offspring are
//! neighbours of the plot like any other (simulated in summary), marked as your lineage: you
//! watch them grow, compete and seed in turn. Every seed's DNA mixes its mother's with a
//! father's of the same species (one copy of each gene), then mutates a little; ways of living
//! never change. Runners carry their parent's DNA unchanged.

use super::biome::Rest;
use super::custom::{Morphology, SurfaceStyle};
use super::dna::Dna;
use super::genes::Gene;
use super::rival::Rival;
use super::species::{catalog_by_binomial, common_by_binomial, Aim, SeedTravel, SpeciesRow, SPECIES};
use super::structure::{PlantBody, PlantWays};
use super::world::{Species, World, MAX_RIVALS};
use bevy::math::Vec3;
use rand::Rng;

/// How much each value may change from parent to seed, either way (a share of its range).
pub const MUTATION: f32 = 0.03;
/// Pollen from wild plants beyond the plot: how far from the species' typical setting they lie.
const WILD_SPREAD: f32 = 0.15;
/// Pollen comes from a plant of your line within this distance, m.
const POLLEN_REACH: f32 = 15.0;
/// A seed lies in the soil this long at most before it rots, days (big seeds keep less long).
const SEED_LIFE_SMALL: u32 = 540;
const SEED_LIFE_BIG: u32 = 200;
/// Chance a day that a seed in the soil wakes, when the season and the ground suit it.
const WAKE_CHANCE: f32 = 0.04;
/// It wakes only in a growing season, warmer than this, in topsoil at least this damp.
const WAKE_TEMP: f32 = 12.0;
const WAKE_MOISTURE: f32 = 0.3;
/// Seeds and spores in the soil at most (the oldest rot first).
const BANK_MAX: usize = 300;
/// Sugar for one spore batch's worth of spores, g C each.
const SPORE_COST: f32 = 0.02;
/// Seedlings closer than this to a living trunk mostly fail, m.
const CROWDED: f32 = 0.25;

/// A seed (or spore) lying in the soil.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct SoilSeed {
    pub x: f32,
    pub z: f32,
    pub dna: Dna,
    /// Legacy starter species index (`species::SPECIES`); kept for old saves.
    pub species: u16,
    /// Generation of the plant it would become (your plant is 0, its seedlings 1).
    pub generation: u16,
    /// Who made it: 0 for your plant, else the neighbour's id.
    pub mother: u32,
    /// Day it landed.
    pub landed: u32,
    /// Carried off and buried by an animal (it sprouts more surely).
    pub buried: bool,
    /// A spore rather than a seed (it sprouts far less surely).
    pub spore: bool,
    /// Species binomial (supports all 43+ catalog species and custom Plant Studio plants).
    #[serde(default)]
    pub binomial: Option<String>,
    /// Common name carried across generations.
    #[serde(default)]
    pub common: Option<String>,
    /// Physical `PlantBody` preserved from the parent.
    #[serde(default)]
    pub body: Option<PlantBody>,
    /// Reproductive & dispersal `PlantWays` preserved from the parent.
    #[serde(default)]
    pub ways: Option<PlantWays>,
    /// Optional Plant Studio design id & visual overrides carried to offspring.
    #[serde(default)]
    pub custom_id: Option<String>,
    #[serde(default)]
    pub custom_morphology: Option<Morphology>,
    #[serde(default)]
    pub custom_surface: Option<SurfaceStyle>,
}

/// A plant's place in your lineage.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Lineage {
    pub generation: u16,
    /// 0 for your plant, else the neighbour's id.
    pub mother: u32,
    /// Day it sprouted or rooted.
    pub born: u32,
    /// Rooted from a runner (the same DNA as its parent).
    pub runner: bool,
    /// Legacy starter species index (`species::SPECIES`).
    pub species: u16,
    /// Species binomial (supports all catalog and custom species).
    #[serde(default)]
    pub binomial: Option<String>,
    /// Common name carried across forks.
    #[serde(default)]
    pub common: Option<String>,
    /// Optional Plant Studio identity & visual overrides preserved across forks.
    #[serde(default)]
    pub custom_id: Option<String>,
    #[serde(default)]
    pub custom_morphology: Option<Morphology>,
    #[serde(default)]
    pub custom_surface: Option<SurfaceStyle>,
}

/// Your lineage so far, for the ledger.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct LineageBook {
    /// Seeds (and spores) shed, lost on the way (eaten, rotted, off the plot), sprouted.
    pub shed: u32,
    pub lost: u32,
    pub sprouted: u32,
    /// New plants rooted from runners.
    pub runners: u32,
    /// Plants of your line that have died.
    pub died: u32,
    /// Legacy mapping: (starter species row, world species index).
    pub drawn_as: Vec<(u16, u32)>,
    /// Binomial mapping: (species binomial, world species index) for all catalog & custom species.
    #[serde(default)]
    pub drawn_by_name: Vec<(String, u32)>,
    /// Day your plant last put out a runner.
    pub last_runner: u32,
    /// The log has told the first sprout and the first runner.
    pub told_sprout: bool,
    pub told_runner: bool,
    /// Generation of the plant you are currently playing (0 for the original seed).
    pub current_gen: u16,
}

/// Identity & structural profile carried from parent -> seed/runner -> offspring -> forked player.
#[derive(Clone, Debug)]
pub struct ParentProfile {
    pub starter_idx: usize,
    pub binomial: String,
    pub common: String,
    pub body: PlantBody,
    pub ways: PlantWays,
    pub custom_id: Option<String>,
    pub custom_morphology: Option<Morphology>,
    pub custom_surface: Option<SurfaceStyle>,
}

impl ParentProfile {
    pub fn from_starter(k: usize) -> Self {
        let s = &SPECIES[k.min(SPECIES.len() - 1)];
        Self {
            starter_idx: k.min(SPECIES.len() - 1),
            binomial: s.binomial.to_string(),
            common: s.common.to_string(),
            body: s.body,
            ways: s.ways_struct(),
            custom_id: None,
            custom_morphology: None,
            custom_surface: None,
        }
    }

    pub fn from_player(p: &super::plant::Plant) -> Self {
        Self {
            starter_idx: p.kind_index(),
            binomial: p.display_binomial().to_string(),
            common: p.display_common().to_string(),
            body: p.body,
            ways: p.ways,
            custom_id: p.custom_id.clone(),
            custom_morphology: p.custom_morphology.clone(),
            custom_surface: p.custom_surface.clone(),
        }
    }

    pub fn from_rival(r: &Rival, l: &Lineage, world_species: &[Species]) -> Self {
        let fallback_idx = (l.species as usize).min(SPECIES.len() - 1);
        let binomial = l
            .binomial
            .clone()
            .or_else(|| world_species.get(r.species as usize).map(|s| s.name.clone()))
            .unwrap_or_else(|| SPECIES[fallback_idx].binomial.to_string());
        let common = l
            .common
            .clone()
            .or_else(|| common_by_binomial(&binomial).map(|s| s.to_string()))
            .unwrap_or_else(|| SPECIES[fallback_idx].common.to_string());
        Self {
            starter_idx: fallback_idx,
            binomial,
            common,
            body: r.body,
            ways: r.ways,
            custom_id: l.custom_id.clone(),
            custom_morphology: l.custom_morphology.clone(),
            custom_surface: l.custom_surface.clone(),
        }
    }

    fn gene_range(&self, g: Gene) -> (f32, f32, f32, bool) {
        if let Some(cat) = catalog_by_binomial(&self.binomial) {
            let listed = cat.values.iter().any(|v| v.0 == g);
            let (t, lo, hi) = cat.value(g);
            return (t, lo, hi, listed);
        }
        if self.custom_id.is_some() {
            return (0.5, 0.0, 1.0, false);
        }
        let s = &SPECIES[self.starter_idx];
        let listed = s.values.iter().any(|v| v.0 == g);
        let (t, lo, hi) = s.value(g);
        (t, lo, hi, listed)
    }
}

/// What became of one day's seeds, for the log.
#[derive(Default, Debug, PartialEq)]
pub struct Shed {
    pub seeds: u32,
    pub kept: u32,
    pub lost: u32,
}

/// A seed's DNA: each value from the mother or the father, then a small mutation, inside the
/// species' range (widened to hold the parents' own values).
pub fn child_dna(mother: &Dna, father: &Dna, kind: &SpeciesRow, rng: &mut impl Rng) -> Dna {
    child_dna_with_ranges(mother, father, |g| {
        let (_, lo, hi) = kind.value(g);
        (lo, hi)
    }, rng)
}

/// Range-generic child DNA mixing used for all catalog, starter, and custom species.
pub fn child_dna_with_ranges(mother: &Dna, father: &Dna, range: impl Fn(Gene) -> (f32, f32), rng: &mut impl Rng) -> Dna {
    let mut d = mother.clone();
    for g in Gene::ALL {
        let (m, f) = (mother.value(g), father.value(g));
        let pick = if rng.random::<bool>() { m } else { f };
        let (lo, hi) = range(g);
        let (lo, hi) = (lo.min(m).min(f), hi.max(m).max(f));
        let v = (pick + rng.random_range(-MUTATION..=MUTATION)).clamp(lo, hi);
        d = d.with(g, v);
    }
    d
}

/// A wild plant of the species from beyond the plot (where pollen comes from when no plant of
/// your line is near): its typical values, give or take.
pub fn wild_dna(kind: &SpeciesRow, rng: &mut impl Rng) -> Dna {
    let mut d = Dna::from_str("");
    for g in Gene::ALL {
        let (t, lo, hi) = kind.value(g);
        let v = if kind.values.iter().any(|v| v.0 == g) { (t + rng.random_range(-WILD_SPREAD..=WILD_SPREAD)).clamp(lo, hi) } else { rng.random::<f32>() };
        d = d.with(g, v);
    }
    d
}

fn wild_dna_for(profile: &ParentProfile, rng: &mut impl Rng) -> Dna {
    let mut d = Dna::from_str("");
    for g in Gene::ALL {
        let (t, lo, hi, listed) = profile.gene_range(g);
        let v = if listed {
            (t + rng.random_range(-WILD_SPREAD..=WILD_SPREAD)).clamp(lo, hi)
        } else {
            rng.random::<f32>()
        };
        d = d.with(g, v);
    }
    d
}

impl World {
    /// The prevailing wind on this plot (radians, the way it blows toward), from the world seed.
    pub fn wind_dir(&self) -> f32 {
        let h = (self.seed ^ 0x57_1D).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
        (h % 6283) as f32 / 1000.0
    }

    /// The neighbour species your line of starter species `k` is drawn as (legacy helper).
    pub fn lineage_species(&mut self, k: usize) -> u32 {
        let profile = ParentProfile::from_starter(k);
        let typical = SPECIES[profile.starter_idx].typical();
        let sp = self.lineage_species_for(&profile, typical);
        if !self.lineage.drawn_as.iter().any(|(row, _)| *row as usize == profile.starter_idx) {
            self.lineage.drawn_as.push((profile.starter_idx as u16, sp));
        }
        sp
    }

    /// The neighbour species for any catalog, starter, or custom lineage species (decoupled from `FLORA`).
    pub fn lineage_species_for(&mut self, profile: &ParentProfile, dna: Dna) -> u32 {
        if let Some(&(_, sp)) = self.lineage.drawn_by_name.iter().find(|(b, _)| b == &profile.binomial) {
            return sp;
        }
        if let Some(pos) = self.species.iter().position(|s| s.name == profile.binomial) {
            let sp = pos as u32;
            self.lineage.drawn_by_name.push((profile.binomial.clone(), sp));
            return sp;
        }
        self.species.push(Species {
            name: profile.binomial.clone(),
            common: profile.common.clone(),
            dna,
            body: Some(profile.body),
            ways: Some(profile.ways),
            flora: None,
        });
        let sp = (self.species.len() - 1) as u32;
        self.lineage.drawn_by_name.push((profile.binomial.clone(), sp));
        sp
    }

    /// A father for a seed of a plant of your line at (x, z): the nearest grown plant of your
    /// line of the same species within pollen reach (your own plant counts), else a wild one
    /// from beyond the plot; for a species that takes its own pollen, the mother herself.
    fn father(&mut self, profile: &ParentProfile, mother: &Dna, mother_id: u32, x: f32, z: f32) -> Dna {
        if profile.ways.pollination.row().own_pollen {
            return mother.clone();
        }
        let mut best: Option<(f32, Dna)> = None;
        let p = &self.player;
        if mother_id != 0 && p.alive && p.display_binomial() == profile.binomial && p.can_flower() {
            let d = (p.origin.x - x).hypot(p.origin.z - z);
            best = Some((d, p.dna.clone()));
        }
        for r in self.rivals.iter().filter(|r| r.alive && r.id != mother_id && r.age > 365.0) {
            let Some(l) = &r.lineage else { continue };
            let same = l
                .binomial
                .as_deref()
                .map(|b| b == profile.binomial)
                .unwrap_or_else(|| l.species as usize == profile.starter_idx);
            if !same {
                continue;
            }
            let d = (r.x - x).hypot(r.z - z);
            if d <= POLLEN_REACH && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, r.dna.clone()));
            }
        }
        match best {
            Some((d, dna)) if d <= POLLEN_REACH => dna,
            _ => wild_dna_for(profile, &mut self.rng),
        }
    }

    /// Where one seed lands using `travel`, sent from (x, z): None when it leaves the plot.
    /// Returns the spot and whether an animal carried and buried it.
    fn land(&mut self, travel: SeedTravel, x: f32, z: f32, crown: f32) -> Option<(f32, f32, bool)> {
        let way = travel.row();
        let h = self.half_extent() - 0.1;
        let carried = self.rng.random::<f32>() < way.carried;
        let (dist, aim) = if carried { (self.rng.random_range(2.0..8.0), Aim::Around) } else { (self.rng.random_range(way.min..=way.max) + crown * 0.5, way.aim) };
        let ang = match aim {
            Aim::Downwind => self.wind_dir() + self.rng.random_range(-0.5..0.5),
            _ => self.rng.random_range(0.0..std::f32::consts::TAU),
        };
        let (mut nx, mut nz) = (x + ang.cos() * dist, z + ang.sin() * dist);
        if matches!(aim, Aim::Damp | Aim::Rich) {
            // Of a few spots within reach, the dampest (water) or the richest (ants).
            let mut best = (f32::MIN, nx, nz);
            for _ in 0..8 {
                let a = self.rng.random_range(0.0..std::f32::consts::TAU);
                let r = self.rng.random_range(way.min..=way.max);
                let (cx, cz) = (x + a.cos() * r, z + a.sin() * r);
                let Some((gx, gz)) = self.soil.cell_at(cx, cz) else { continue };
                let i = self.soil.idx(gx, gz);
                let score = if aim == Aim::Damp { self.soil.moisture(i) } else { self.soil.nitrogen_total(i) };
                if score > best.0 {
                    best = (score, cx, cz);
                }
            }
            (nx, nz) = (best.1, best.2);
        }
        if nx.abs() > h || nz.abs() > h {
            return None;
        }
        Some((nx, nz, carried))
    }

    /// Put seeds of starter species `k` into the soil (legacy wrapper kept for tests).
    #[allow(clippy::too_many_arguments)]
    pub fn shed_seeds(&mut self, k: usize, mother: &Dna, mother_id: u32, generation: u16, from: Vec3, crown: f32, n: u32, spores: bool) -> Shed {
        let profile = ParentProfile::from_starter(k);
        self.shed_seeds_for(&profile, mother, mother_id, generation, from, crown, n, spores)
    }

    /// Put seeds of any catalog, starter, or custom species into the soil, preserving its full
    /// `PlantBody`, `PlantWays`, and species identity.
    #[allow(clippy::too_many_arguments)]
    pub fn shed_seeds_for(
        &mut self,
        profile: &ParentProfile,
        mother: &Dna,
        mother_id: u32,
        generation: u16,
        from: Vec3,
        crown: f32,
        n: u32,
        spores: bool,
    ) -> Shed {
        let mut out = Shed { seeds: n, ..Default::default() };
        let survive = profile.ways.travel.row().survive * if spores { 0.5 } else { 1.0 };
        let day = self.climate.day;
        for _ in 0..n {
            let landed = self.land(profile.ways.travel, from.x, from.z, crown);
            let Some((x, z, buried)) = landed else {
                out.lost += 1;
                continue;
            };
            let on_rock = self.soil.cell_at(x, z).is_some_and(|(cx, cz)| self.soil.rock[self.soil.idx(cx, cz)]);
            if on_rock || self.rng.random::<f32>() > survive {
                out.lost += 1;
                continue;
            }
            let father = if spores { mother.clone() } else { self.father(profile, mother, mother_id, from.x, from.z) };
            let dna = child_dna_with_ranges(mother, &father, |g| {
                let (_, lo, hi, _) = profile.gene_range(g);
                (lo, hi)
            }, &mut self.rng);
            self.seed_bank.push(SoilSeed {
                x,
                z,
                dna,
                species: profile.starter_idx as u16,
                generation: generation + 1,
                mother: mother_id,
                landed: day,
                buried,
                spore: spores,
                binomial: Some(profile.binomial.clone()),
                common: Some(profile.common.clone()),
                body: Some(profile.body),
                ways: Some(profile.ways),
                custom_id: profile.custom_id.clone(),
                custom_morphology: profile.custom_morphology.clone(),
                custom_surface: profile.custom_surface.clone(),
            });
            out.kept += 1;
        }
        if self.seed_bank.len() > BANK_MAX {
            let extra = self.seed_bank.len() - BANK_MAX;
            self.seed_bank.drain(..extra);
            self.lineage.lost += extra as u32;
        }
        self.lineage.shed += out.seeds;
        self.lineage.lost += out.lost;
        out
    }

    /// Your plant's ripe fruit fell today: its seeds travel. `fallen`: (where, seeds) per fruit.
    pub fn shed_player_seeds(&mut self, fallen: &[(Vec3, u32)]) {
        if fallen.is_empty() || !self.player.alive {
            return;
        }
        let profile = ParentProfile::from_player(&self.player);
        let dna = self.player.dna.clone();
        let gen_now = self.lineage.current_gen;
        let mut total = Shed::default();
        for &(at, n) in fallen {
            let s = self.shed_seeds_for(&profile, &dna, 0, gen_now, at, 0.0, n, false);
            total.seeds += s.seeds;
            total.kept += s.kept;
            total.lost += s.lost;
        }
        if total.seeds > 0 {
            let words = profile.ways.travel.row().words;
            let s = if total.seeds == 1 { "" } else { "s" };
            self.log(format!("{} seed{s} {words}: {} lie in the soil, {} lost (eaten, rotted or off the plot).", total.seeds, total.kept, total.lost));
            self.version += 1;
        }
    }

    /// Your fern sheds spores on the wind, from the sugar it can spare. Returns how many.
    pub fn shed_spores(&mut self, spare: f32) -> u32 {
        let n = ((spare * 0.2 / SPORE_COST) as u32).min(30);
        if n == 0 {
            return 0;
        }
        let p = &mut self.player;
        p.root_sugar -= n as f32 * SPORE_COST;
        p.report.spent_growth += n as f32 * SPORE_COST;
        let profile = ParentProfile::from_player(p);
        let (dna, at) = (p.dna.clone(), p.origin + Vec3::Y * p.height().max(0.1));
        let gen_now = self.lineage.current_gen;
        let s = self.shed_seeds_for(&profile, &dna, 0, gen_now, at, 0.0, n, true);
        let name = self.player_name.clone();
        self.log(format!("{name} sheds spores on the wind: {} settle on the plot.", s.kept));
        s.kept
    }

    /// One day of the seeds in the soil: old ones rot, and in a growing season, on warm days in
    /// damp topsoil, some wake. A waking seed sprouts if it finds light and room, and becomes a
    /// seedling of your line.
    pub fn seed_bank_step(&mut self, rest: Rest, temp: f32) {
        if self.seed_bank.is_empty() {
            return;
        }
        let day = self.climate.day;
        let bank = std::mem::take(&mut self.seed_bank);
        let mut keep = Vec::with_capacity(bank.len());
        let mut sprouted: Vec<(f32, u16)> = Vec::new();
        let p = self.player.origin;
        let mut alive = self.alive_rivals();
        for s in bank {
            let big = 1.0 - s.dna.value(Gene::SeedNumber);
            let life = if s.spore { SEED_LIFE_SMALL } else { SEED_LIFE_SMALL - ((SEED_LIFE_SMALL - SEED_LIFE_BIG) as f32 * big) as u32 };
            if day.saturating_sub(s.landed) > life {
                self.lineage.lost += 1;
                continue;
            }
            let Some((cx, cz)) = self.soil.cell_at(s.x, s.z) else {
                self.lineage.lost += 1;
                continue;
            };
            let i = self.soil.idx(cx, cz);
            let wakes = rest == Rest::None && temp > WAKE_TEMP && self.soil.moisture(i) > WAKE_MOISTURE && self.rng.random::<f32>() < WAKE_CHANCE;
            if !wakes {
                keep.push(s);
                continue;
            }
            // Light, a big seed's store, burial, room, and soil toxins decide whether it takes.
            let light = self.ground_light[i];
            let mut chance = 0.15 + 0.5 * light + 0.35 * big;
            let tox = self.soil.toxin_at(i);
            if tox > 0.01 {
                chance *= (1.0 - 0.75 * tox).max(0.05);
            }
            if s.buried {
                chance *= 1.2;
            }
            if s.spore {
                chance *= 0.3;
            }
            let crowded = (s.x - p.x).hypot(s.z - p.z) < 0.3 || self.rivals.iter().any(|r| r.alive && r.height > 0.3 && (r.x - s.x).hypot(r.z - s.z) < CROWDED);
            if crowded {
                chance *= 0.2;
            }
            if alive >= MAX_RIVALS || self.rng.random::<f32>() > chance {
                self.lineage.lost += 1;
                continue;
            }
            let fallback_idx = (s.species as usize).min(SPECIES.len() - 1);
            let row_sp = &SPECIES[fallback_idx];
            let body = s.body.unwrap_or(row_sp.body);
            let ways = s.ways.unwrap_or_else(|| row_sp.ways_struct());
            let binomial = s.binomial.clone().unwrap_or_else(|| row_sp.binomial.to_string());
            let common = s
                .common
                .clone()
                .or_else(|| common_by_binomial(&binomial).map(|c| c.to_string()))
                .unwrap_or_else(|| row_sp.common.to_string());
            let profile = ParentProfile {
                starter_idx: fallback_idx,
                binomial: binomial.clone(),
                common: common.clone(),
                body,
                ways,
                custom_id: s.custom_id.clone(),
                custom_morphology: s.custom_morphology.clone(),
                custom_surface: s.custom_surface.clone(),
            };
            let sp = self.lineage_species_for(&profile, s.dna.clone());
            let id = self.next_id;
            self.next_id += 1;
            let mut r = Rival::new_with_body(body, ways, id, sp, s.x, s.z, s.dna.clone(), 0.0);
            r.last_update = day;
            r.lineage = Some(Lineage {
                generation: s.generation,
                mother: s.mother,
                born: day,
                runner: false,
                species: s.species,
                binomial: Some(binomial),
                common: Some(common),
                custom_id: s.custom_id,
                custom_morphology: s.custom_morphology,
                custom_surface: s.custom_surface,
            });
            self.rivals.push(r);
            alive += 1;
            self.lineage.sprouted += 1;
            sprouted.push(((s.x - p.x).hypot(s.z - p.z), s.generation));
        }
        self.seed_bank = keep;
        if sprouted.is_empty() {
            return;
        }
        self.version += 1;
        let name = self.player_name.clone();
        if !self.lineage.told_sprout {
            self.lineage.told_sprout = true;
            let (d, _) = sprouted[0];
            self.log(format!("One of {name}'s seeds has sprouted, {d:.1} m away: the first seedling of your line. You can watch it in the Neighbourhood ledger; it grows on its own."));
        } else {
            let n = sprouted.len();
            let top = sprouted.iter().map(|s| s.1).max().unwrap_or(1);
            self.log(if n == 1 { format!("A seed of your line has sprouted (generation {top}).") } else { format!("{n} seeds of your line have sprouted (up to generation {top}).") });
        }
    }

    /// Runners: your plant (if its species makes them) roots a new plant from its own tissue now
    /// and then in a growing season, when it has sugar to spare; so do grown plants of your line.
    pub fn runner_step(&mut self, rest: Rest) {
        if rest != Rest::None {
            return;
        }
        let day = self.climate.day;
        // Your plant (uses its own `PlantWays.runners`, supporting all 43+ catalog & custom species).
        let p = &self.player;
        if let Some(row) = p.ways.runners.row() {
            let spare = p.root_sugar - p.store_floor();
            let min_age = if p.body.is_low() { 180.0 } else { 365.0 };
            if p.alive && p.age_days() > min_age && spare > row.cost * 4.0 && day >= self.lineage.last_runner + row.every && self.rng.random::<f32>() < 1.0 / 7.0 {
                let (o, dna) = (p.origin, p.dna.clone());
                let profile = ParentProfile::from_player(p);
                let gen_now = self.lineage.current_gen;
                if let Some(d) = self.root_runner(&profile, &dna, 0, gen_now, o.x, o.z) {
                    self.lineage.last_runner = day;
                    let p = &mut self.player;
                    p.root_sugar -= row.cost;
                    p.report.spent_growth += row.cost;
                    let name = self.player_name.clone();
                    if !self.lineage.told_runner {
                        self.lineage.told_runner = true;
                        self.log(format!("{name} has put out {}; a new plant has rooted {d:.1} m away. It has your plant's own DNA and grows on its own from here.", row.words));
                    } else {
                        self.log(format!("{name} has rooted another new plant from {}, {d:.1} m away.", row.words));
                    }
                }
            }
        }
        // Plants of your line, a little at a time (each is checked about once a week).
        let mut parents = Vec::new();
        for r in self.rivals.iter().filter(|r| r.alive && r.health > 0.8) {
            let Some(l) = &r.lineage else { continue };
            let min_age = if r.body.is_low() { 180.0 } else { 365.0 };
            if r.age <= min_age {
                continue;
            }
            let Some(row) = r.ways.runners.row() else { continue };
            if r.reserve > row.cost * 4.0 && (r.id as u64 + day as u64) % 7 == 0 {
                let profile = ParentProfile::from_rival(r, l, &self.species);
                parents.push((profile, r.dna.clone(), r.id, l.generation, r.x, r.z, row.every, row.cost));
            }
        }
        for (profile, dna, id, generation, x, z, every, cost) in parents {
            if self.rng.random::<f32>() < 7.0 / every as f32 && self.root_runner(&profile, &dna, id, generation, x, z).is_some() {
                if let Some(r) = self.rivals.iter_mut().find(|r| r.id == id) {
                    r.reserve -= cost;
                }
            }
        }
        // Clonal runner supply lines: nearby runners of your species share sugar and water with
        // your plant across wet/sunny vs dry/shaded patches.
        if self.player.alive {
            let p_k = self.player.kind_index() as u16;
            let p_bin = self.player.display_binomial().to_string();
            let po = self.player.origin;
            for r in self.rivals.iter_mut().filter(|r| r.alive) {
                let Some(l) = &r.lineage else { continue };
                let same = l.binomial.as_deref().map(|b| b == p_bin).unwrap_or(l.species == p_k);
                if !l.runner || !same {
                    continue;
                }
                if (r.x - po.x).hypot(r.z - po.z) > 2.5 {
                    continue;
                }
                // Sugar sharing: flows from the richer clonal patch to the poorer one (up to 0.06 g/day).
                if self.player.root_sugar > 2.0 && r.reserve < self.player.root_sugar * 0.35 {
                    let flow = (self.player.root_sugar * 0.02).min(0.06);
                    self.player.root_sugar -= flow;
                    r.reserve += flow;
                } else if r.reserve > 2.0 && self.player.root_sugar < r.reserve * 0.35 {
                    let flow = (r.reserve * 0.02).min(0.06);
                    r.reserve -= flow;
                    self.player.root_sugar += flow;
                }
                // Water sharing: stolon equalizes moisture stress between wet and dry micro-patches.
                if self.player.water_status > 0.75 && r.water_status < 0.50 {
                    r.water_status = (r.water_status + 0.08).min(0.75);
                } else if r.water_status > 0.75 && self.player.water_status < 0.50 {
                    self.player.water_status = (self.player.water_status + 0.08).min(0.75);
                }
            }
        }
    }

    /// Root a runner from a parent at (x, z): the same DNA, `PlantBody`, `PlantWays`, and species.
    /// Returns how far away it rooted, or None when there was no room.
    fn root_runner(&mut self, profile: &ParentProfile, dna: &Dna, parent: u32, generation: u16, x: f32, z: f32) -> Option<f32> {
        let row = profile.ways.runners.row()?;
        if self.alive_rivals() >= MAX_RIVALS {
            return None;
        }
        let h = self.half_extent() - 0.2;
        let ang: f32 = self.rng.random_range(0.0..std::f32::consts::TAU);
        let d = self.rng.random_range(row.min..=row.max);
        let (nx, nz) = (x + ang.cos() * d, z + ang.sin() * d);
        if nx.abs() > h || nz.abs() > h {
            return None;
        }
        let (cx, cz) = self.soil.cell_at(nx, nz)?;
        if self.soil.rock[self.soil.idx(cx, cz)] {
            return None;
        }
        let p = self.player.origin;
        if (nx - p.x).hypot(nz - p.z) < 0.3 || self.rivals.iter().any(|r| r.alive && (r.x - nx).hypot(r.z - nz) < CROWDED * 0.6) {
            return None;
        }
        let sp = self.lineage_species_for(profile, dna.clone());
        let id = self.next_id;
        self.next_id += 1;
        let mut r = Rival::new_with_body(profile.body, profile.ways, id, sp, nx, nz, dna.clone(), row.start_age);
        r.last_update = self.climate.day;
        r.lineage = Some(Lineage {
            generation,
            mother: parent,
            born: self.climate.day,
            runner: true,
            species: profile.starter_idx as u16,
            binomial: Some(profile.binomial.clone()),
            common: Some(profile.common.clone()),
            custom_id: profile.custom_id.clone(),
            custom_morphology: profile.custom_morphology.clone(),
            custom_surface: profile.custom_surface.clone(),
        });
        self.rivals.push(r);
        self.lineage.runners += 1;
        self.version += 1;
        Some(d)
    }

    /// Plants of your line alive now: (seedlings from seed, from runners, tallest height, the
    /// highest generation).
    pub fn lineage_alive(&self) -> (u32, u32, f32, u16) {
        let mut out = (0, 0, 0.0f32, 0);
        for r in self.rivals.iter().filter(|r| r.alive) {
            let Some(l) = &r.lineage else { continue };
            if l.runner {
                out.1 += 1;
            } else {
                out.0 += 1;
            }
            out.2 = out.2.max(r.height);
            out.3 = out.3.max(l.generation);
        }
        out
    }

    /// Propagation as a fork (VISION.md section 10, ROADMAP 0.0.21): take over a living plant of
    /// your lineage in the plot, starting as it while your previous plant stays alive as a member
    /// of your lineage (so you can return to it later if the seedling dies or whenever you wish).
    pub fn play_as_offspring(&mut self, rival_id: u32) -> bool {
        let Some(pos) = self.rivals.iter().position(|r| r.id == rival_id && r.alive && r.lineage.is_some()) else {
            return false;
        };
        let target = self.rivals.remove(pos);
        let lin = target.lineage.clone().unwrap();

        // Keep your previous plant alive in the plot as a lineage neighbour (if it is still alive).
        if self.player.alive {
            let old_profile = ParentProfile::from_player(&self.player);
            let sp = self.lineage_species_for(&old_profile, self.player.dna.clone());
            let id = self.next_id;
            self.next_id += 1;
            let age_years = (self.player.age_days() / 365.0).max(0.05);
            let mut old_r = Rival::new_with_body(self.player.body, self.player.ways, id, sp, self.player.origin.x, self.player.origin.z, self.player.dna.clone(), age_years);
            old_r.height = self.player.height().max(0.05);
            old_r.leaf_area = self.player.leaf_area().max(0.004);
            old_r.root_c = self.player.root_mass.max(0.1);
            old_r.reserve = self.player.root_sugar.max(0.1);
            old_r.n_pool = self.player.n_pool;
            old_r.water_status = self.player.water_status;
            old_r.last_update = self.climate.day;
            old_r.lineage = Some(Lineage {
                generation: self.lineage.current_gen,
                mother: 0,
                born: self.climate.day.saturating_sub(self.player.age_days() as u32),
                runner: false,
                species: old_profile.starter_idx as u16,
                binomial: Some(old_profile.binomial),
                common: Some(old_profile.common),
                custom_id: old_profile.custom_id,
                custom_morphology: old_profile.custom_morphology,
                custom_surface: old_profile.custom_surface,
            });
            self.rivals.push(old_r);
        }

        // Promote the chosen offspring into your controlled plant (preserving species, body, ways, and custom visuals).
        let origin = Vec3::new(target.x, self.soil.ground_height(target.x, target.z), target.z);
        let mut next = super::plant::Plant::new(target.dna.clone(), origin);
        next.species = if lin.custom_id.is_some() { None } else { Some(lin.species) };
        next.custom_binomial = lin.binomial.clone();
        next.species_common = lin.common.clone();
        next.custom_id = lin.custom_id.clone();
        next.custom_morphology = lin.custom_morphology.clone();
        next.custom_surface = lin.custom_surface.clone();
        next.body = target.body;
        next.ways = target.ways;
        next.season_rest = self.biome().params().climate.rest;
        if lin.runner {
            next.acclim = self.player.acclim.carried(1.0);
        } else if lin.generation > self.lineage.current_gen {
            next.acclim = self.player.acclim.carried(0.25);
        }
        next.refresh_traits();
        next.root_mass = target.root_c.max(0.25);
        next.root_sugar = target.reserve.max(1.6);
        next.n_pool = target.n_pool.max(0.06);
        next.water_status = target.water_status;
        next.growing_days = target.age as u32;
        next.refresh_geometry();
        self.player = next;
        self.lineage.current_gen = lin.generation;
        self.season_stats = super::world::SeasonStats::begin(self.player.height());
        self.canopy_war_announced = false;
        self.explored = vec![false; super::world::GRID * super::world::GRID];
        self.explore_step();
        let kind = if lin.runner { "runner" } else { "seedling" };
        let generation = lin.generation;
        self.log(format!("You now play on as a generation {generation} {kind} of your lineage; your previous plant lives on in the plot."));
        self.version += 1;
        true
    }

    /// Prune a branch on your plant; if it is a leafy living shoot (>= 3 nodes, >= 2 leaves) cut
    /// during a warm growing season with damp open soil nearby, it takes root as a clonal cutting
    /// of your lineage (same DNA, starting more mature than a seed).
    pub fn prune_and_root_cutting(&mut self, node: usize) -> (bool, Option<f32>) {
        let sub = self.player.subtree_stats(node);
        if !self.player.prune(node) {
            return (false, None);
        }
        self.version += 1;
        if sub.nodes < 3 || sub.leaves < 2 || self.climate.rest() != Rest::None || self.climate.temp <= 12.0 || self.alive_rivals() >= MAX_RIVALS {
            return (true, None);
        }
        let profile = ParentProfile::from_player(&self.player);
        let dna = self.player.dna.clone();
        let p = self.player.origin;
        let h = self.half_extent() - 0.25;
        for _ in 0..12 {
            let ang: f32 = self.rng.random_range(0.0..std::f32::consts::TAU);
            let d = self.rng.random_range(0.8..=2.2);
            let (nx, nz) = (p.x + ang.cos() * d, p.z + ang.sin() * d);
            if nx.abs() > h || nz.abs() > h {
                continue;
            }
            let Some((cx, cz)) = self.soil.cell_at(nx, nz) else { continue };
            let cell = self.soil.idx(cx, cz);
            if self.soil.rock[cell] || self.soil.moisture(cell) <= 0.12 {
                continue;
            }
            if self.rivals.iter().any(|r| r.alive && (r.x - nx).hypot(r.z - nz) < CROWDED * 0.6) {
                continue;
            }
            let sp = self.lineage_species_for(&profile, dna.clone());
            let id = self.next_id;
            self.next_id += 1;
            let mut r = Rival::new_with_body(profile.body, profile.ways, id, sp, nx, nz, dna, 0.25);
            r.last_update = self.climate.day;
            r.lineage = Some(Lineage {
                generation: self.lineage.current_gen,
                mother: 0,
                born: self.climate.day,
                runner: true,
                species: profile.starter_idx as u16,
                binomial: Some(profile.binomial),
                common: Some(profile.common),
                custom_id: profile.custom_id,
                custom_morphology: profile.custom_morphology,
                custom_surface: profile.custom_surface,
            });
            self.rivals.push(r);
            self.lineage.runners += 1;
            self.log(format!("The pruned branch took root as a cutting {d:.1} m away (your plant's own DNA, starting more mature)."));
            return (true, Some(d));
        }
        (true, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::species::{by_binomial, SeedTravel};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    fn k(binomial: &str) -> usize {
        by_binomial(binomial).expect("in the table")
    }

    /// A rainforest world whose plant is of species `kind`, with damp, bright, open soil.
    fn world_of(kind: usize) -> World {
        let mut w = World::new_in(5, crate::sim::biome::Biome::Rainforest);
        w.player.apply_starter(kind);
        w.rivals.clear();
        w.soil.rock.iter_mut().for_each(|r| *r = false);
        w.ground_light.iter_mut().for_each(|l| *l = 1.0);
        w
    }

    #[test]
    fn a_seed_takes_each_value_from_a_parent_then_changes_a_little() {
        let mut rng = ChaCha8Rng::seed_from_u64(2);
        let kind = &SPECIES[k("Hura crepitans")];
        let mother = Gene::ALL.iter().fold(Dna::from_str(""), |d, &g| d.with(g, 0.3));
        let father = Gene::ALL.iter().fold(Dna::from_str(""), |d, &g| d.with(g, 0.6));
        let (mut from_m, mut from_f) = (0, 0);
        for _ in 0..20 {
            let c = child_dna(&mother, &father, kind, &mut rng);
            for g in Gene::ALL {
                let v = c.value(g);
                if (v - mother.value(g)).abs() <= MUTATION + 0.02 {
                    from_m += 1;
                } else if (v - father.value(g)).abs() <= MUTATION + 0.02 {
                    from_f += 1;
                } else {
                    panic!("{g:?} at {v} is neither parent's value give or take a little");
                }
            }
        }
        assert!(from_m > 100 && from_f > 100, "{from_m} from the mother, {from_f} from the father");
        // A wild father lies inside the species' range.
        for _ in 0..20 {
            let w = wild_dna(kind, &mut rng);
            for &(g, _, lo, hi) in kind.values {
                assert!(w.value(g) >= lo - 0.02 && w.value(g) <= hi + 0.02, "{g:?}");
            }
        }
    }

    #[test]
    fn seeds_travel_their_species_way() {
        let from = Vec3::new(0.0, 3.0, 0.0);
        // Bursting pods throw the seeds 2 to 11 m all round.
        let mut w = world_of(k("Hura crepitans"));
        let dna = w.player.dna.clone();
        let s = w.shed_seeds(k("Hura crepitans"), &dna, 0, 0, from, 0.0, 200, false);
        assert_eq!(s.seeds, 200);
        assert!(s.kept > 40 && s.lost > 40, "{s:?}");
        let d: Vec<f32> = w.seed_bank.iter().map(|b| b.x.hypot(b.z)).collect();
        assert!(d.iter().all(|&d| (1.9..=11.1).contains(&d)), "{d:?}");
        let east = w.seed_bank.iter().filter(|b| b.x > 0.0).count() as f32 / w.seed_bank.len() as f32;
        assert!((0.25..0.75).contains(&east), "all round: {east}");
        assert!(w.seed_bank.iter().all(|b| b.generation == 1 && b.mother == 0 && !b.spore));
        // Heavy fruit drops under the crown; a share is carried off and buried.
        let mut w = world_of(k("Bertholletia excelsa"));
        w.shed_seeds(k("Bertholletia excelsa"), &dna, 0, 0, from, 0.0, 300, false);
        let near = w.seed_bank.iter().filter(|b| b.x.hypot(b.z) <= 1.6).count();
        let buried = w.seed_bank.iter().filter(|b| b.buried).count();
        assert!(near > buried && buried > 0, "{near} under the crown, {buried} buried");
        // Wind carries them downwind.
        let mut w = world_of(k("Cinchona officinalis"));
        w.shed_seeds(k("Cinchona officinalis"), &dna, 0, 0, from, 0.0, 200, false);
        let wind = w.wind_dir();
        let along = w.seed_bank.iter().filter(|b| (b.x * wind.cos() + b.z * wind.sin()) > 0.0).count();
        assert!(along * 10 >= w.seed_bank.len() * 9, "{along} of {} downwind", w.seed_bank.len());
        // Floating fruit ends up in damp ground: damper than where it would land at random.
        let mut w = world_of(k("Mauritia flexuosa"));
        for i in 0..w.soil.water.len() {
            let share = if i % 7 == 0 { 1.0 } else { 0.3 };
            for l in 0..crate::sim::soil::LAYERS {
                w.soil.water[i][l] = w.soil.capacity[i][l] * share;
            }
        }
        w.shed_seeds(k("Mauritia flexuosa"), &dna, 0, 0, from, 0.0, 200, false);
        let mean = |cells: &mut dyn Iterator<Item = usize>| {
            let v: Vec<f32> = cells.map(|i| w.soil.moisture(i)).collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        let landed = mean(&mut w.seed_bank.iter().filter_map(|b| w.soil.cell_at(b.x, b.z).map(|(x, z)| w.soil.idx(x, z))));
        let all = mean(&mut (0..w.soil.nx * w.soil.nz));
        assert!(landed > all * 1.3, "damp ground: {landed} against {all}");
        assert_eq!(SPECIES[k("Mauritia flexuosa")].travel, SeedTravel::Water);
    }

    #[test]
    fn seeds_wake_in_a_damp_growing_season_and_sprout_into_your_line() {
        let mut w = world_of(k("Mangifera indica"));
        let dna = w.player.dna.clone();
        w.shed_seeds(k("Mangifera indica"), &dna, 0, 0, Vec3::new(0.0, 2.0, 0.0), 0.0, 60, false);
        let n = w.seed_bank.len();
        assert!(n > 10);
        // Resting or cold: nothing wakes.
        for _ in 0..30 {
            w.seed_bank_step(Rest::Dry, 28.0);
            w.seed_bank_step(Rest::None, 8.0);
        }
        assert_eq!(w.seed_bank.len(), n);
        for i in 0..w.soil.water.len() {
            w.soil.water[i] = w.soil.capacity[i];
        }
        for _ in 0..400 {
            w.seed_bank_step(Rest::None, 26.0);
        }
        let line: Vec<&Rival> = w.rivals.iter().filter(|r| r.lineage.is_some()).collect();
        assert!(!line.is_empty(), "some sprouted: {:?}", w.lineage);
        assert!(w.seed_bank.is_empty(), "the rest woke and failed, or sprouted");
        assert_eq!(w.lineage.sprouted as usize, line.len());
        let r = line[0];
        assert_eq!(r.lineage.as_ref().unwrap().generation, 1);
        assert!(r.body.is_tall(), "a mango grows as a tall tree");
        assert_eq!(w.species[r.species as usize].name, "Mangifera indica");
        assert!(w.events.iter().any(|e| e.text.contains("the first seedling of your line")));
        // Old seeds rot.
        let mut v = world_of(k("Mangifera indica"));
        v.shed_seeds(k("Mangifera indica"), &dna, 0, 0, Vec3::ZERO, 0.0, 40, false);
        v.climate.day += SEED_LIFE_SMALL + 1;
        v.seed_bank_step(Rest::Dry, 28.0);
        assert!(v.seed_bank.is_empty());
    }

    #[test]
    fn a_fern_roots_runners_with_its_own_dna() {
        let fern = k("Nephrolepis exaltata");
        let mut w = world_of(fern);
        w.player.phytomers[0].age = 400.0;
        w.player.root_sugar = 100.0;
        for _ in 0..400 {
            w.climate.day += 1;
            w.runner_step(Rest::None);
        }
        let line: Vec<&Rival> = w.rivals.iter().filter(|r| r.lineage.as_ref().is_some_and(|l| l.runner)).collect();
        assert!(line.len() >= 3, "{} runners in 400 days", line.len());
        assert!(line.len() <= 10, "{} runners in 400 days", line.len());
        assert!(line.iter().all(|r| r.dna == w.player.dna && r.lineage.as_ref().unwrap().generation == 0));
        assert!(line.iter().all(|r| r.x.hypot(r.z) - w.player.origin.x.hypot(w.player.origin.z) < 1.3));
        assert!(w.player.root_sugar < 100.0, "runners cost sugar");
        assert!(w.events.iter().any(|e| e.text.contains("has put out a runner")));
        // A tree makes none.
        let mut t = world_of(k("Hura crepitans"));
        t.player.phytomers[0].age = 400.0;
        t.player.root_sugar = 100.0;
        for _ in 0..200 {
            t.climate.day += 1;
            t.runner_step(Rest::None);
        }
        assert!(t.rivals.is_empty());
    }

    #[test]
    fn the_lineage_survives_a_save() {
        let mut w = world_of(k("Hura crepitans"));
        let dna = w.player.dna.clone();
        w.shed_seeds(k("Hura crepitans"), &dna, 0, 0, Vec3::ZERO, 0.0, 30, false);
        let json = serde_json::to_string(&w).unwrap();
        let back: World = serde_json::from_str(&json).unwrap();
        assert_eq!(back.seed_bank, w.seed_bank);
        assert_eq!(back.lineage, w.lineage);
        // A world saved before offspring loads with none.
        let mut v = serde_json::to_value(&w).unwrap();
        v.as_object_mut().unwrap().remove("seed_bank");
        v.as_object_mut().unwrap().remove("lineage");
        let old: World = serde_json::from_value(v).unwrap();
        assert!(old.seed_bank.is_empty() && old.lineage == LineageBook::default());
    }

    #[test]
    fn play_as_offspring_forks_and_keeps_original_alive() {
        let mut w = world_of(k("Hura crepitans"));
        w.player.acclim.set(Gene::WaterCaution, 0.12);
        let orig_origin = w.player.origin;
        let orig_dna = w.player.dna.clone();
        // Sprout a generation-1 seedling of our lineage.
        let child_dna = orig_dna.clone().with(Gene::ShadeStretch, 0.9);
        let sp = w.lineage_species(k("Hura crepitans"));
        let cid = w.next_id;
        w.next_id += 1;
        let mut child = Rival::new_with_body(SPECIES[k("Hura crepitans")].body, SPECIES[k("Hura crepitans")].ways_struct(), cid, sp, 2.0, -1.5, child_dna.clone(), 0.2);
        child.lineage = Some(Lineage {
            generation: 1,
            mother: 0,
            born: 100,
            runner: false,
            species: k("Hura crepitans") as u16,
            binomial: Some("Hura crepitans".into()),
            common: Some("sandbox tree".into()),
            custom_id: None,
            custom_morphology: None,
            custom_surface: None,
        });
        w.rivals.push(child);

        assert!(w.play_as_offspring(cid));
        assert_eq!(w.player.dna, child_dna);
        assert!((w.player.acclim.get(Gene::WaterCaution) - 0.03).abs() < 1e-5, "seedling carries a quarter of mother's acclimation");
        assert!((w.player.origin.x - 2.0).abs() < 1e-4 && (w.player.origin.z + 1.5).abs() < 1e-4);
        assert_eq!(w.lineage.current_gen, 1);
        // The original plant stays alive as a generation-0 lineage rival in the plot.
        let parent = w.rivals.iter().find(|r| r.alive && r.lineage.as_ref().is_some_and(|l| l.generation == 0)).expect("original plant lives on");
        assert!((parent.x - orig_origin.x).abs() < 1e-4 && (parent.z - orig_origin.z).abs() < 1e-4);
        let pid = parent.id;
        // You can return to the original plant later.
        assert!(w.play_as_offspring(pid));
        assert_eq!(w.player.dna, orig_dna);
        assert_eq!(w.lineage.current_gen, 0);
    }

    #[test]
    fn clonal_runners_share_sugar_and_water_across_patches() {
        let fern = k("Nephrolepis exaltata");
        let mut w = world_of(fern);
        let dna = w.player.dna.clone();
        let sp = w.lineage_species(fern);
        let rid = w.next_id;
        w.next_id += 1;
        let mut runner = Rival::new_with_body(SPECIES[fern].body, SPECIES[fern].ways_struct(), rid, sp, w.player.origin.x + 1.0, w.player.origin.z, dna, 0.5);
        runner.lineage = Some(Lineage {
            generation: 0,
            mother: 0,
            born: 10,
            runner: true,
            species: fern as u16,
            binomial: Some("Nephrolepis exaltata".into()),
            common: Some("Boston fern".into()),
            custom_id: None,
            custom_morphology: None,
            custom_surface: None,
        });
        runner.reserve = 10.0;
        runner.water_status = 0.9;
        w.rivals.push(runner);

        w.player.root_sugar = 0.5;
        w.player.water_status = 0.3;
        w.runner_step(Rest::None);
        assert!(w.player.root_sugar > 0.5, "rich runner sends sugar to hungry parent: {}", w.player.root_sugar);
        assert!(w.player.water_status > 0.3, "wet runner eases dry parent's water stress: {}", w.player.water_status);
    }

    #[test]
    fn pruning_a_leafy_branch_in_growing_season_roots_a_cutting() {
        let mut w = world_of(k("Hura crepitans"));
        w.climate.temp = 24.0;
        for i in 0..w.soil.water.len() {
            w.soil.water[i] = w.soil.capacity[i];
        }
        // Grow a small leafy subtree above node 1.
        let base = w.player.phytomers[0].clone();
        for n in 1..=5 {
            let mut ph = base.clone();
            ph.parent = Some(n - 1);
            ph.order = if n >= 2 { 1 } else { 0 };
            w.player.phytomers.push(ph);
        }
        w.player.refresh_geometry();
        let (ok, rooted) = w.prune_and_root_cutting(2);
        assert!(ok, "branch pruned");
        assert!(rooted.is_some(), "leafy branch rooted as a cutting");
        assert!(w.rivals.iter().any(|r| r.alive && r.lineage.as_ref().is_some_and(|l| l.runner && r.dna == w.player.dna)));
        assert!(w.events.iter().any(|e| e.text.contains("took root as a cutting")));
    }
}
