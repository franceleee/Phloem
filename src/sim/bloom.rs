//! Flowers, fruit and seed: once your plant is old and big enough, and has sugar to spare beyond
//! the coming rest, it flowers early in a growing season. Flowers open at shoot tips, which stop
//! growing; insects visit on warm, dry days; a visited flower sets fruit, which ripens over
//! about seven weeks on stored sugar and drops its seeds. A moment in the plant's life, not a
//! goal: the Flowers setting decides how much it spends on it.

use super::biome::Rest;
use super::genes::Gene;
use super::species::Pollination;
use super::structure::GrowthForm;
use super::physiology::LEAF_N_PER_M2;
use super::plant::Plant;
use super::world::World;
use bevy::math::Vec3;
use rand::Rng;

/// Flower buds form between these days of a growing season (days since the last rest ended).
pub const WINDOW: (u32, u32) = (21, 100);
/// The youngest a plant flowers: fast plants (soft wood, many seeds) and slow ones, days.
pub const AGE_FAST: f32 = 360.0;
pub const AGE_SLOW: f32 = 900.0;
/// It needs at least this many living nodes to flower.
pub const MIN_NODES: usize = 300;
/// Sugar for one flower (paid when the bud forms) and for one fruit (paid as it grows), g C.
pub const FLOWER_COST: f32 = 0.04;
pub const FRUIT_COST: f32 = 0.4;
/// Nitrogen for a flower bud, and for a fruit over its growth (seeds are rich in protein), g.
pub const FLOWER_N: f32 = 0.004;
pub const FRUIT_N: f32 = 0.05;
/// Fruit never draws the plant's nitrogen below this share of what its leaves need.
const N_FLOOR: f32 = 0.8;
/// Share of the spare stored sugar the flowers and fruit may claim at full Flowers.
const SPEND_SHARE: f32 = 0.3;
/// Flowering eagerness (-0.5..0.5): how much younger it flowers, how many more flowers, how
/// much more of the spare sugar they may claim, and how far below the floor fruit may draw.
const EAGER_AGE: f32 = 0.6;
const EAGER_FLOWERS: f32 = 1.2;
const EAGER_SPEND: f32 = 1.0;
const EAGER_FLOOR: f32 = 0.4;
/// Days a bud takes to open, a flower stays open, a fruit grows, and a ripe fruit hangs.
pub const BUD_DAYS: f32 = 10.0;
pub const OPEN_DAYS: f32 = 10.0;
pub const FRUIT_DAYS: f32 = 50.0;
pub const RIPE_DAYS: f32 = 12.0;
/// Days in a row without sugar before a young fruit is dropped.
const STARVE_DROP: u8 = 7;
/// Fruit only grows above this temperature, C.
const FRUIT_MIN_TEMP: f32 = 5.0;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Bud,
    Open,
    Fruit,
    Ripe,
}

fn default_true() -> bool {
    true
}

/// One flower (later its fruit) at the tip of a shoot (or crown/basal inflorescence).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Flower {
    /// The phytomer it sits on.
    pub node: usize,
    pub stage: Stage,
    /// Days in this stage.
    pub days: f32,
    /// How grown the fruit is, 0..1.
    pub size: f32,
    /// Days in a row the fruit went without sugar.
    pub starved: u8,
    /// Whether this flower paused the shoot's apical tip (false for lateral palm/rosette inflorescences).
    #[serde(default = "default_true")]
    pub took_tip: bool,
}

/// The plant's flowering so far.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Bloom {
    /// Growing seasons begun.
    pub season: u32,
    /// The last season in which flowering was decided.
    pub decided: u32,
    /// Days of the firsts.
    pub first_bud: Option<u32>,
    pub first_open: Option<u32>,
    pub first_fruit: Option<u32>,
    pub first_seed: Option<u32>,
    /// Seeds made in the plant's life.
    pub seeds: u32,
    /// This season's flowers, fruit set, fruit dropped and seeds.
    pub flowers: u32,
    pub set: u32,
    pub dropped: u32,
    /// Of the fruit dropped this season, how many for want of nitrogen.
    #[serde(default)]
    pub dropped_n: u32,
    pub season_seeds: u32,
    /// The log has said that this plant (a fern) makes no flowers.
    pub spore_note: bool,
}

impl Plant {
    /// The age (days) from which this plant can flower: soft wood, small stature, and many seeds
    /// flower young; dense tall canopy trees wait longer.
    pub fn flowering_age(&self) -> f32 {
        let slow = (self.dna.value(Gene::WoodDensity) + 1.0 - self.dna.value(Gene::SeedNumber)) * 0.5;
        let form_scale = match self.body.growth_form {
            GrowthForm::Branching => 1.0,
            GrowthForm::SingleCrown => 0.65 + 0.35 * (self.body.max_height_m / 20.0).clamp(0.0, 1.0),
            GrowthForm::SingleTip => 0.70,
            GrowthForm::Rosette => 0.45,
        };
        (AGE_FAST + (AGE_SLOW - AGE_FAST) * slow) * form_scale * (1.0 - EAGER_AGE * self.eager_k())
    }

    /// Days since it germinated.
    pub fn age_days(&self) -> f32 {
        self.phytomers.first().map(|p| p.age).unwrap_or(0.0)
    }

    /// Minimum living nodes needed before this plant's growth form is mature enough to reproduce.
    pub fn flowering_min_nodes(&self) -> usize {
        match self.body.growth_form {
            GrowthForm::Branching => {
                if self.body.max_height_m >= 6.0 {
                    MIN_NODES
                } else {
                    ((self.body.max_height_m / 6.0) * MIN_NODES as f32).round().clamp(24.0, MIN_NODES as f32) as usize
                }
            }
            GrowthForm::SingleCrown => 8,
            GrowthForm::SingleTip => 14,
            GrowthForm::Rosette => 5,
        }
    }

    /// Old and big enough to flower (or shed spores).
    pub fn can_flower(&self) -> bool {
        let min_nodes = self.flowering_min_nodes();
        let leaves_ok = self.body.growth_form == GrowthForm::Branching && self.body.max_height_m >= 6.0
            || self.leaf_count() >= 3;
        self.age_days() >= self.flowering_age() && self.living().count() >= min_nodes && leaves_ok
    }

    /// Flowering eagerness as -0.5..0.5 around the behaviour from before it existed.
    pub fn eager_k(&self) -> f32 {
        self.traits.flowering_eagerness - super::genes::MIDDLE
    }

    /// Seeds in one ripe fruit, 1 to 8, from the DNA.
    pub fn seeds_per_fruit(&self) -> u32 {
        1 + (self.dna.value(Gene::SeedNumber) * 7.0).round() as u32
    }

    /// The flower on a node, if any.
    pub fn flower_on(&self, node: usize) -> Option<&Flower> {
        self.flowers.iter().find(|f| f.node == node)
    }

    /// Start a season's flowers at up to `n` shoot tips (or lateral crown / basal inflorescences
    /// for `SingleCrown` and `Rosette` plants so their apical crown never dies). Returns how many
    /// buds formed.
    pub fn start_flowers(&mut self, n: usize) -> usize {
        let take = match self.body.growth_form {
            GrowthForm::SingleCrown => {
                // Inflorescences emerge below/around the apical crown without halting the sole apex.
                let mut crown_nodes: Vec<(usize, f32)> = self
                    .living()
                    .filter(|(i, _)| *i != 0 && self.flower_on(*i).is_none())
                    .map(|(i, ph)| (i, ph.top().y))
                    .collect();
                crown_nodes.sort_by(|a, b| b.1.total_cmp(&a.1));
                let take = n.min(6).min(crown_nodes.len());
                for &(i, _) in crown_nodes.iter().take(take) {
                    self.flowers.push(Flower { node: i, stage: Stage::Bud, days: 0.0, size: 0.0, starved: 0, took_tip: false });
                }
                take
            }
            GrowthForm::Rosette => {
                // Basal rosettes send up flower stalks from leafy crown nodes without locking growth.
                let mut nodes: Vec<(usize, f32)> = self
                    .living()
                    .filter(|(i, ph)| (ph.leaf.is_some() || ph.tip) && self.flower_on(*i).is_none())
                    .map(|(i, ph)| (i, ph.light))
                    .collect();
                nodes.sort_by(|a, b| b.1.total_cmp(&a.1));
                let take = n.min(8).min(nodes.len());
                for &(i, _) in nodes.iter().take(take) {
                    self.flowers.push(Flower { node: i, stage: Stage::Bud, days: 0.0, size: 0.0, starved: 0, took_tip: false });
                }
                take
            }
            GrowthForm::Branching | GrowthForm::SingleTip => {
                let mut tips: Vec<(usize, bool, f32)> = self
                    .living()
                    .filter(|(i, ph)| ph.tip && *i != 0 && self.flower_on(*i).is_none())
                    .map(|(i, ph)| (i, ph.order > 0, ph.light))
                    .collect();
                tips.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.total_cmp(&a.2)));
                let side = tips.iter().filter(|t| t.1).count();
                let take = if side > 0 { n.min(side) } else { n.min(tips.len()) };
                for &(i, _, _) in tips.iter().take(take) {
                    let pause_tip = self.body.growth_form == GrowthForm::Branching;
                    if pause_tip {
                        self.phytomers[i].tip = false;
                    }
                    self.flowers.push(Flower { node: i, stage: Stage::Bud, days: 0.0, size: 0.0, starved: 0, took_tip: pause_tip });
                }
                take
            }
        };
        let cost = take as f32 * FLOWER_COST;
        self.root_sugar -= cost;
        self.report.spent_growth += cost;
        self.n_pool = (self.n_pool - take as f32 * FLOWER_N).max(0.0);
        take
    }

    /// The nitrogen the plant keeps for its leaves; flowers and fruit only use what lies above, g.
    pub fn n_floor(&self) -> f32 {
        N_FLOOR * (0.02 + self.leaf_area() * LEAF_N_PER_M2 * 0.4)
    }
}

/// What happened to the flowers today, for the log.
#[derive(Default, Debug)]
struct Day {
    opened: u32,
    set: u32,
    ripe: u32,
    seeds: u32,
    dropped: u32,
    /// Of those, dropped for want of nitrogen.
    dropped_n: u32,
    done: bool,
    /// Ripe fruit that fell today: where, and its seeds.
    fallen: Vec<(Vec3, u32)>,
}

/// Once its flower or fruit is gone, a shoot whose tip was paused grows on from its tip again.
fn regrow(p: &mut Plant, node: usize, took_tip: bool) {
    if !took_tip {
        return;
    }
    if let Some(ph) = p.phytomers.get_mut(node) {
        if !ph.dead {
            ph.tip = true;
        }
    }
}

/// One day of the flowers and fruit already on the plant.
fn develop(p: &mut Plant, rain: f32, temp: f32, rng: &mut impl Rng) -> Day {
    let mut day = Day::default();
    // Flowers on cut or dead shoots go with them.
    let phytomers = &p.phytomers;
    p.flowers.retain(|f| phytomers.get(f.node).is_some_and(|ph| !ph.dead));
    let had = !p.flowers.is_empty();
    // Fruit never draws the stores below what the coming rest needs (and the plant's margin);
    // an eager plant lets its fruit draw a little further.
    let rest_floor = p.store_floor() * (1.0 - EAGER_FLOOR * p.eager_k());
    // Nor the nitrogen below what the leaves need.
    let n_floor = p.n_floor();
    let spf = p.seeds_per_fruit();
    let pollination = p.ways.pollination;
    let dry_only = p.ways.travel.row().dry_only;
    let mut keep = Vec::with_capacity(p.flowers.len());
    let flowers = std::mem::take(&mut p.flowers);
    for mut f in flowers {
        let warm = temp > FRUIT_MIN_TEMP;
        match f.stage {
            Stage::Bud => {
                if warm {
                    f.days += 1.0;
                }
                if f.days >= BUD_DAYS {
                    f.stage = Stage::Open;
                    f.days = 0.0;
                    day.opened += 1;
                }
            }
            Stage::Open => {
                f.days += 1.0;
                // Insects fly on warm, dry days; wind and the plant's own pollen need no warmth,
                // but rain washes pollen down.
                let way = pollination.row();
                let warm = if way.needs_warmth { if temp > 12.0 { 1.0 } else if temp > 6.0 { 0.4 } else { 0.0 } } else if temp > 5.0 { 1.0 } else { 0.0 };
                let weather = if rain > 2.0 { way.rain } else { 1.0 } * warm;
                // Aggressive mercenary ants and hungry carnivorous traps reduce shy insect pollinator visits.
                let ant_deter = if pollination == crate::sim::species::Pollination::Insects && p.ants_active() { 0.65 } else { 1.0 };
                let trap_deter = if pollination == crate::sim::species::Pollination::Insects && p.traps_active() { 0.78 } else { 1.0 };
                if rng.random::<f32>() < way.visit * weather * ant_deter * trap_deter {
                    f.stage = Stage::Fruit;
                    f.days = 0.0;
                    f.size = 0.05;
                    day.set += 1;
                } else if f.days >= OPEN_DAYS {
                    // Not visited: it withers.
                    p.litter += FLOWER_COST;
                    regrow(p, f.node, f.took_tip);
                    continue;
                }
            }
            Stage::Fruit => {
                if warm {
                    let need = FRUIT_COST / FRUIT_DAYS;
                    let need_n = FRUIT_N / FRUIT_DAYS;
                    let local = p.phytomers[f.node].sugar.max(0.0).min(need);
                    let from_store = need - local;
                    let sugar_ok = from_store <= 0.0 || p.root_sugar - from_store > rest_floor;
                    let n_ok = p.n_pool - need_n > n_floor;
                    if sugar_ok && n_ok {
                        p.phytomers[f.node].sugar -= local;
                        p.root_sugar -= from_store;
                        p.n_pool -= need_n;
                        p.report.spent_growth += need;
                        f.days += 1.0;
                        f.size = (f.days / FRUIT_DAYS).clamp(0.05, 1.0);
                        f.starved = 0;
                    } else {
                        f.starved += 1;
                        if f.starved >= STARVE_DROP {
                            p.litter += FRUIT_COST * f.size;
                            day.dropped += 1;
                            if sugar_ok {
                                day.dropped_n += 1;
                            }
                            regrow(p, f.node, f.took_tip);
                            continue;
                        }
                    }
                }
                if f.days >= FRUIT_DAYS {
                    f.stage = Stage::Ripe;
                    f.days = 0.0;
                    f.size = 1.0;
                    day.ripe += 1;
                    day.seeds += spf;
                }
            }
            Stage::Ripe => {
                f.days += 1.0;
                // Pods that burst and seeds that fly wait for a dry day (a few weeks at most).
                let hold = dry_only && rain > 1.0 && f.days < RIPE_DAYS + 20.0;
                if f.days >= RIPE_DAYS && !hold {
                    // The fruit falls (or bursts); its seeds travel, its flesh feeds the soil.
                    p.litter += FRUIT_COST * 0.5;
                    day.fallen.push((p.phytomers[f.node].top(), spf));
                    regrow(p, f.node, f.took_tip);
                    continue;
                }
            }
        }
        keep.push(f);
    }
    p.flowers = keep;
    day.done = had && p.flowers.is_empty();
    day
}

impl World {
    /// One day of flowering: count the growing season, form buds when the time is right, and
    /// grow what is on the plant. Called after the plant's own day.
    pub fn bloom_step(&mut self, rest: Rest, rain: f32, temp: f32) {
        if !self.player.alive {
            return;
        }
        let today = self.climate.day;
        let name = self.player_name.clone();
        let p = &mut self.player;
        if rest != Rest::None {
            p.growing_days = 0;
        } else {
            if p.growing_days == 0 {
                p.bloom.season += 1;
                // A save from before flowering starts counting mid-season: wait for a real start.
                if p.bloom.season == 1 && p.age_days() > WINDOW.0 as f32 {
                    p.bloom.decided = 1;
                }
            }
            p.growing_days += 1;
        }
        let mut notes: Vec<String> = Vec::new();
        let mut spore_spare = 0.0;

        // Time to decide this season's flowers (its own ways of living).
        let window = p.ways.season.window();
        let in_window = rest == Rest::None && (window.0..=window.1).contains(&p.growing_days);
        let spores = p.ways.pollination == Pollination::Spores;
        // Not while last season's fruit still hangs.
        if in_window && p.bloom.decided != p.bloom.season && p.flowers.is_empty() && p.can_flower() {
            p.bloom.decided = p.bloom.season;
            let spare = p.root_sugar - p.store_floor();
            let per = FLOWER_COST + FRUIT_COST;
            let spare_n = p.n_pool - p.n_floor();
            let per_n = FLOWER_N + FRUIT_N;
            if spores {
                if !p.bloom.spore_note {
                    p.bloom.spore_note = true;
                    let label = {
                        let c = p.display_common();
                        if c.is_empty() { p.display_binomial().to_string() } else { c.to_string() }
                    };
                    notes.push(format!("{name} is old enough to reproduce. Like every {label}, it makes no flowers: it spreads by spores on the wind and by runners."));
                }
                spore_spare = (p.root_sugar - p.store_floor()) * p.flowering;
            } else if p.flowering < 0.01 {
                notes.push(format!("{name} is old enough to flower, but Flowers is at 0%: it keeps growing instead this year."));
            } else if spare < per * 2.0 {
                notes.push(format!("{name} is old enough to flower, but its stores are too thin this year: it flowers once it has sugar to spare beyond the coming rest."));
            } else if spare_n < per_n * 2.0 {
                notes.push(format!("{name} is old enough to flower and has the sugar, but is short of nitrogen this year: seeds need it, and the leaves come first. More nitrogen from richer soil (steer the roots) or the fungus (Fungus) lets it flower."));
            } else {
                let eager = p.eager_k();
                let share = SPEND_SHARE * (1.0 + EAGER_SPEND * eager);
                let most = (4.0 + 36.0 * p.traits.fecundity) * p.flowering * (1.0 + EAGER_FLOWERS * eager);
                let afford = spare * share * p.flowering / per;
                let afford_n = spare_n * share * p.flowering / per_n;
                let n = most.min(afford).min(afford_n).max(1.0) as usize;
                let n_bound = afford_n < most.min(afford);
                let made = p.start_flowers(n);
                if made > 0 {
                    p.bloom.flowers = made as u32;
                    p.bloom.set = 0;
                    p.bloom.dropped = 0;
                    p.bloom.dropped_n = 0;
                    p.bloom.season_seeds = 0;
                    let tips = if made == 1 { "one shoot tip".to_string() } else { format!("{made} shoot tips") };
                    if p.bloom.first_bud.is_none() {
                        p.bloom.first_bud = Some(today);
                        notes.push(format!("{name} is old and strong enough to flower: buds are forming at {tips}. Those tips stop growing, and the flowers and fruit draw on the stored sugar (Flowers)."));
                    } else {
                        notes.push(format!("Flower buds are forming at {tips}."));
                    }
                    if n_bound {
                        notes.push("Nitrogen holds the flowers back this year: seeds need it, and the leaves come first. Richer soil (steer the roots) or the fungus (Fungus) would allow more.".to_string());
                    }
                }
            }
        }

        if spore_spare > 1.0 {
            self.shed_spores(spore_spare);
        }
        // What is on the plant.
        let d = develop(&mut self.player, rain, temp, &mut self.rng);
        self.shed_player_seeds(&d.fallen);
        let p = &mut self.player;
        p.bloom.set += d.set;
        p.bloom.dropped += d.dropped;
        p.bloom.dropped_n += d.dropped_n;
        p.bloom.seeds += d.seeds;
        p.bloom.season_seeds += d.seeds;
        if d.opened > 0 && p.bloom.first_open.is_none() {
            p.bloom.first_open = Some(today);
            let pol_note = match p.ways.pollination {
                Pollination::Insects => "Insects visit on warm, dry days; rain and cold keep them away.",
                Pollination::Wind => "Wind carries the pollen; heavy rain washes it down.",
                Pollination::Selfing => "It pollinates itself without waiting for insects.",
                Pollination::Spores => "It spreads by spores on the wind.",
            };
            notes.push(format!("Your first flower has opened. {pol_note}"));
        }
        if d.set > 0 && p.bloom.first_fruit.is_none() {
            p.bloom.first_fruit = Some(today);
            notes.push("Your first fruit is setting. It grows for about seven weeks, fed from the stored sugar.".to_string());
        }
        if d.seeds > 0 && p.bloom.first_seed.is_none() {
            p.bloom.first_seed = Some(today);
            let s = d.seeds;
            notes.push(format!("Your first seeds are ripe: {s} seed{}. {name} has made the next generation; when the fruit falls, the seeds travel the way its species' seeds do.", if s == 1 { "" } else { "s" }));
        } else if d.done {
            // How the season went moves the eagerness: all fruit ripened, or some dropped.
            let b = &p.bloom;
            if b.dropped * 2 > b.set {
                p.acclim.nudge(Gene::FloweringEagerness, -crate::sim::acclim::FRUIT_DROPPED);
            } else if b.dropped == 0 && b.season_seeds > 0 {
                p.acclim.nudge(Gene::FloweringEagerness, crate::sim::acclim::FRUIT_RIPENED);
            }
            let b = &p.bloom;
            let short = |b: &Bloom| if b.dropped_n == b.dropped { "nitrogen" } else if b.dropped_n == 0 { "sugar" } else { "sugar or nitrogen" };
            let dropped = if b.dropped > 0 { format!("; {} young fruit dropped when {} ran short", b.dropped, short(b)) } else { String::new() };
            if b.season_seeds > 0 {
                notes.push(format!("This season's fruit is done: {} seeds from {} flowers{dropped}. {} seeds in all.", b.season_seeds, b.flowers, b.seeds));
            } else if b.set == 0 {
                let why = match p.ways.pollination {
                    Pollination::Insects => "none of them was visited by insects. Rain and cold keep them away.",
                    Pollination::Wind => "the wind set no fruit. Heavy rain washes pollen down.",
                    Pollination::Selfing | Pollination::Spores => "none of them set fruit.",
                };
                notes.push(format!("No seeds this season ({} flowers): {why}", b.flowers));
            } else {
                notes.push(format!("No seeds this season: the young fruit was dropped when {} ran short ({} of {}).", short(b), b.dropped, b.set));
            }
        }
        if d.opened + d.set + d.ripe + d.dropped > 0 || d.done || !notes.is_empty() {
            self.version += 1;
        }
        for n in notes {
            self.log(n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::dna::Dna;
    use bevy::math::Vec3;

    /// A grown plant: many nodes with side shoots, old enough, with a big store.
    fn grown() -> Plant {
        let mut p = Plant::new(Dna::from_str("GATTACAGATTACAGATTACAGATTACAGATTACAGATTACA"), Vec3::ZERO);
        // A leader with side shoots: every node from 1 on carries a side tip.
        let base = p.phytomers[0].clone();
        // Even nodes make the leader, each odd node is a side tip off the leader node below it.
        let last = MIN_NODES + 20;
        for i in 1..last {
            let mut ph = base.clone();
            let side = i % 2 == 1;
            ph.parent = Some(if side { i - 1 } else { i - 2 });
            ph.order = side as u8;
            ph.tip = side || i + 2 >= last;
            ph.light = (i % 7) as f32 / 7.0;
            p.phytomers.push(ph);
        }
        p.phytomers[0].tip = false;
        p.phytomers[0].age = 2000.0;
        // A species pollinated by insects (Hura crepitans).
        p.species = Some(0);
        p.root_mass = 5.0;
        p.root_sugar = 200.0;
        p.n_pool = 5.0;
        p
    }

    #[test]
    fn fruit_needs_nitrogen_beyond_what_the_leaves_need() {
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(5);
        // Plenty of sugar, nitrogen only at the leaves' floor: the young fruit is dropped.
        let mut p = grown();
        p.start_flowers(6);
        p.n_pool = p.n_floor();
        let (mut seeds, mut dropped_n) = (0, 0);
        for _ in 0..120 {
            let d = develop(&mut p, 0.0, 20.0, &mut rng);
            seeds += d.seeds;
            dropped_n += d.dropped_n;
        }
        assert_eq!(seeds, 0, "no nitrogen to spare, no seeds");
        assert!(dropped_n > 0, "the fruit is dropped for want of nitrogen");
        // With nitrogen to spare, the fruit takes it.
        let mut q = grown();
        q.start_flowers(6);
        let n0 = q.n_pool;
        for _ in 0..120 {
            develop(&mut q, 0.0, 20.0, &mut rng);
        }
        assert!(q.n_pool < n0 - FRUIT_N, "fruit is paid in nitrogen too: {} -> {}", n0, q.n_pool);
    }

    #[test]
    fn flowers_open_set_fruit_and_ripen_into_seeds() {
        let mut p = grown();
        assert!(p.can_flower());
        let n = p.start_flowers(6);
        assert_eq!(n, 6);
        assert!(p.flowers.iter().all(|f| p.phytomers[f.node].order > 0), "side shoots flower first");
        assert!(p.flowers.iter().all(|f| !p.phytomers[f.node].tip), "a flowering tip stops growing");
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(3);
        let (mut seeds, mut sugar) = (0, p.root_sugar);
        for _ in 0..120 {
            seeds += develop(&mut p, 0.0, 20.0, &mut rng).seeds;
        }
        assert!(seeds >= p.seeds_per_fruit(), "dry warm weather sets fruit: {seeds}");
        assert!(p.root_sugar < sugar, "fruit is paid from the stores");
        assert!(p.flowers.is_empty(), "ripe fruit falls");
        // Cold, wet weather: no visits, every flower withers.
        let mut q = grown();
        q.start_flowers(6);
        sugar = q.root_sugar;
        let mut set = 0;
        for _ in 0..40 {
            set += develop(&mut q, 10.0, 5.5, &mut rng).set;
        }
        assert_eq!(set, 0);
        assert!(q.flowers.is_empty());
        assert!((q.root_sugar - sugar).abs() < 1e-6);
    }

    #[test]
    fn hungry_fruit_is_dropped_and_cut_shoots_lose_their_flowers() {
        let mut p = grown();
        p.start_flowers(4);
        for f in &mut p.flowers {
            f.stage = Stage::Fruit;
            f.size = 0.3;
        }
        p.root_sugar = 0.0;
        for ph in &mut p.phytomers {
            ph.sugar = 0.0;
        }
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(1);
        let dropped: u32 = (0..10).map(|_| develop(&mut p, 0.0, 20.0, &mut rng).dropped).sum();
        assert_eq!(dropped, 4);
        let mut q = grown();
        q.start_flowers(3);
        let node = q.flowers[0].node;
        assert!(q.prune(node));
        develop(&mut q, 0.0, 20.0, &mut rng);
        assert!(q.flower_on(node).is_none());
        assert_eq!(q.flowers.len(), 2);
    }

    #[test]
    fn young_plants_and_dense_wood_wait_longer() {
        let soft = Plant::new(Dna::from_str("").with(Gene::WoodDensity, 0.0).with(Gene::SeedNumber, 1.0), Vec3::ZERO);
        let dense = Plant::new(Dna::from_str("").with(Gene::WoodDensity, 1.0).with(Gene::SeedNumber, 0.0), Vec3::ZERO);
        assert!((soft.flowering_age() - AGE_FAST).abs() < 1.0);
        assert!((dense.flowering_age() - AGE_SLOW).abs() < 1.0);
        assert!(!soft.can_flower(), "a seedling does not flower");
    }

    #[test]
    fn the_log_tells_the_firsts_once() {
        let mut w = World::new(5);
        w.player = grown();
        w.player.growing_days = WINDOW.0 - 1;
        w.player.bloom.season = 2;
        for _ in 0..120 {
            w.bloom_step(Rest::None, 0.0, 20.0);
        }
        let b = &w.player.bloom;
        assert!(b.first_bud.is_some() && b.first_open.is_some() && b.first_fruit.is_some() && b.first_seed.is_some(), "{b:?}");
        assert!(b.seeds > 0);
        let said = |s: &str| w.events.iter().filter(|e| e.text.contains(s)).count();
        assert_eq!(said("old and strong enough to flower"), 1);
        assert_eq!(said("first flower has opened"), 1);
        assert_eq!(said("first seeds are ripe"), 1);
        // One decision per season: no second round of buds in the same season.
        assert_eq!(said("buds are forming"), 1);
        // Flowers at 0: it says so and makes none.
        let mut v = World::new(5);
        v.player = grown();
        v.player.flowering = 0.0;
        v.player.growing_days = WINDOW.0 - 1;
        v.player.bloom.season = 1;
        v.bloom_step(Rest::None, 0.0, 20.0);
        assert!(v.player.flowers.is_empty());
        assert!(v.events.iter().any(|e| e.text.contains("Flowers is at 0%")));
    }

    /// Slow (four years in two worlds); run with --ignored, best in release.
    #[test]
    #[ignore]
    fn a_world_plant_flowers_in_its_second_to_fourth_year() {
        use crate::sim::biome::Biome;
        for (biome, seed) in [(Biome::Woodland, 11u64), (Biome::Rainforest, 3)] {
            let mut w = World::new_in(seed, biome);
            for _ in 0..(365 * 4) {
                w.step_day();
                if w.player.bloom.first_seed.is_some() {
                    break;
                }
            }
            let b = &w.player.bloom;
            let first = b.first_bud.expect("flowered");
            assert!((300..365 * 4).contains(&first), "{biome:?}: first buds on day {first}");
            assert!(b.first_seed.is_some(), "{biome:?}: no seeds: {b:?}");
        }
    }

    #[test]
    fn flowering_survives_a_save() {
        let mut p = grown();
        p.start_flowers(2);
        p.bloom.seeds = 7;
        let q: Plant = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(q.flowers, p.flowers);
        assert_eq!(q.bloom, p.bloom);
    }


    /// A world whose plant is grown and about to decide its flowers, with this eagerness.
    fn deciding(eagerness: f32) -> World {
        let mut w = World::new(5);
        w.player = grown();
        w.player.traits.flowering_eagerness = eagerness;
        w.player.growing_days = WINDOW.0 - 1;
        w.player.bloom.season = 2;
        w
    }

    #[test]
    fn eager_plants_flower_younger_and_more() {
        let (mut late, mut eager) = (deciding(0.0), deciding(1.0));
        assert!(eager.player.flowering_age() < late.player.flowering_age() * 0.6);
        late.bloom_step(Rest::None, 0.0, 20.0);
        eager.bloom_step(Rest::None, 0.0, 20.0);
        let (a, b) = (late.player.flowers.len(), eager.player.flowers.len());
        assert!(b > a * 2, "flowers: eager {b} against late {a}");
        let seeds = |w: &mut World| {
            for _ in 0..120 {
                w.bloom_step(Rest::None, 0.0, 20.0);
            }
            w.player.bloom.seeds
        };
        let (sa, sb) = (seeds(&mut late), seeds(&mut eager));
        assert!(sb > sa, "seeds: eager {sb} against late {sa}");
    }

    #[test]
    fn eager_plants_come_out_of_the_season_with_thinner_stores() {
        let (mut late, mut eager) = (deciding(0.0), deciding(1.0));
        for _ in 0..120 {
            late.bloom_step(Rest::None, 0.0, 20.0);
            eager.bloom_step(Rest::None, 0.0, 20.0);
        }
        assert!(eager.player.root_sugar < late.player.root_sugar - 1.0, "stores: eager {} against late {}", eager.player.root_sugar, late.player.root_sugar);
    }

    use rand::SeedableRng;
}
