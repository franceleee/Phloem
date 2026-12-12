//! Flowers and fruit on the paper cards. The card art paints them in (a coffee bush with red
//! cherries, a cannonball tree with its flowers and fruit), but a neighbour only flowers and
//! fruits in its season. So each card strip is split in two: the plain plant, worn most of the
//! year, and its blooms (flowers and fruit), shown again when the plant flowers or fruits.
//!
//! The split reads colour: blooms are the strong reds, pinks, oranges and yellows, the blues and
//! violets, and near-white petals, inside the cut-out (not its cream paper edge). Specks are
//! ignored; a bloom found is widened a little to take its outline too. Where a bloom is cut out
//! the plain card is filled from what lies around it: leaves inside the crown, nothing where fruit
//! hung in the open. A stage where blooms are most of the plant (an orchid in flower, Rafflesia)
//! keeps its art. All the numbers are `SplitParams`, tunable in Gaea; the split can be saved as
//! separate PNG files (Gaea, or `phloem --split-cards DIR`).

use bevy::prelude::*;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;

pub struct BloomSplitPlugin;

impl Plugin for BloomSplitPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SplitParams>().init_resource::<BloomMode>().init_resource::<CardImages>().init_resource::<SplitJob>().add_systems(Update, (run_split, save_cards));
    }
}

/// When the paper neighbours show their flowers and fruit (Gaea can force it).
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BloomMode {
    /// In their season: when they flower and set seed.
    #[default]
    Auto,
    /// Always.
    On,
    /// Never.
    Off,
}

impl BloomMode {
    pub fn next(self) -> Self {
        match self {
            BloomMode::Auto => BloomMode::On,
            BloomMode::On => BloomMode::Off,
            BloomMode::Off => BloomMode::Auto,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            BloomMode::Auto => "Auto",
            BloomMode::On => "On",
            BloomMode::Off => "Off",
        }
    }
}

/// Whether a paper neighbour shows its blooms now. Auto: a plant old and healthy enough flowers
/// in the six weeks before its species sets seed, and carries the fruit from then to the year's
/// end in a year it seeded. Seedlings and saplings never do.
pub fn rival_blooms(r: &crate::sim::rival::Rival, w: &crate::sim::world::World, mode: BloomMode, stage: usize) -> bool {
    match mode {
        BloomMode::On => true,
        BloomMode::Off => false,
        BloomMode::Auto => {
            if stage < 2 {
                return false;
            }
            let c = &w.climate;
            let (from, _) = w.biome().params().rivals.seed_doys;
            let doy = c.day_of_year();
            let seeded = r.seeded_year == c.year() && doy >= from;
            let flowering = doy < from && doy + FLOWER_LEAD_DAYS >= from && r.health >= 0.7 && r.age >= 200.0 && r.reserve >= 0.5;
            seeded || flowering
        }
    }
}

/// Flowers open this many days before a species sets seed.
const FLOWER_LEAD_DAYS: u32 = 45;

/// The plain card images (per card in `paper_cards::CARDS`), filled in by the split as it runs;
/// None for a card that is never split.
#[derive(Resource, Default)]
pub struct CardImages {
    pub plain: Vec<Option<Handle<Image>>>,
}

/// The split running in the background, and a save of the split cards.
#[derive(Resource, Default)]
pub struct SplitJob {
    params: Option<SplitParams>,
    rx: Option<Mutex<Receiver<(usize, Image)>>>,
    /// How many cards the running split has finished, of how many.
    pub done: usize,
    pub total: usize,
    /// Asked for by Gaea's Save cards.
    pub save: bool,
    save_rx: Option<Mutex<Receiver<Result<(usize, String), String>>>>,
}

/// Cut the cards again whenever the numbers change (and once at the start), on a worker thread;
/// each finished plain card replaces its image, so every neighbour wearing it changes at once.
fn run_split(params: Res<SplitParams>, cards: Res<CardImages>, mut job: ResMut<SplitJob>, mut images: ResMut<Assets<Image>>) {
    if cards.plain.is_empty() {
        return;
    }
    if job.params != Some(*params) {
        job.params = Some(*params);
        let p = *params;
        let (tx, rx) = channel();
        job.rx = Some(Mutex::new(rx));
        job.done = 0;
        job.total = super::paper_cards::CARDS.len();
        std::thread::spawn(move || {
            for (k, (c, s)) in super::paper_cards::CARDS.iter().zip(crate::sim::flora::FLORA).enumerate() {
                if !splits(s.binomial) {
                    continue;
                }
                // A plain strip Franz drew is the start; its younger stages are still split.
                let Some((rgba, w, h)) = decode(c.plain.unwrap_or(c.strip)) else { continue };
                let (plain, _, _) = split(&rgba, w, h, CELL, &p);
                let mut img = image(plain, w, h);
                super::textures::finish_card(&mut img);
                if tx.send((k, img)).is_err() {
                    return; // the numbers changed again: a newer split took over
                }
            }
        });
    }
    let Some(rx) = &job.rx else { return };
    let mut got = Vec::new();
    if let Ok(rx) = rx.lock() {
        while let Ok(item) = rx.try_recv() {
            got.push(item);
        }
    }
    for (k, img) in got {
        job.done = job.done.max(k + 1);
        if let Some(Some(h)) = cards.plain.get(k) {
            let _ = images.insert(h.id(), img);
        }
    }
}

/// Gaea's Save cards: write every card plain and as blooms only, next to the game, on a worker
/// thread; the toast says where (or why not).
fn save_cards(params: Res<SplitParams>, mut job: ResMut<SplitJob>, mut toast: ResMut<super::Toast>) {
    if job.save {
        job.save = false;
        let Some(dir) = crate::files::exe_dir().map(|d| d.join("card art")) else {
            toast.text = "Could not find the game's folder to save the cards in.".into();
            toast.timer = 4.0;
            return;
        };
        let p = *params;
        let (tx, rx) = channel();
        job.save_rx = Some(Mutex::new(rx));
        toast.text = "Saving the split cards...".into();
        toast.timer = 30.0;
        std::thread::spawn(move || {
            let _ = tx.send(export_all(&dir, &p).map(|n| (n, dir.display().to_string())));
        });
    }
    let Some(rx) = &job.save_rx else { return };
    let result = rx.lock().ok().and_then(|rx| rx.try_recv().ok());
    if let Some(result) = result {
        job.save_rx = None;
        toast.text = match result {
            Ok((n, dir)) => format!("Saved {n} cards (plain and blooms) to {dir}"),
            Err(e) => format!("Could not save the cards: {e}"),
        };
        toast.timer = 6.0;
    }
}

/// The numbers the split goes by (Gaea can change them).
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct SplitParams {
    /// Reds and pinks (hues 330 to 15): at least this saturated (0..1).
    pub red_sat: f32,
    /// Oranges and yellows (hues 15 to 58): at least this saturated (bark is the same hue, duller).
    pub warm_sat: f32,
    /// ... and at least this bright (0..1).
    pub warm_val: f32,
    /// Blues and violets (hues 200 to 330): at least this saturated (0..1).
    pub cool_sat: f32,
    /// White petals: at least this bright (0..1) ...
    pub white_val: f32,
    /// ... and at most this saturated (0..1).
    pub white_sat: f32,
    /// The cut-out's cream paper edge this wide (px) is not searched for blooms ...
    pub edge: f32,
    /// ... but a bloom takes its own paper outline with it, this far out (px).
    pub outline: f32,
    /// Bloom patches smaller than this (px) are specks, left alone.
    pub min_blob: f32,
    /// A bloom found is widened by this much (px) to take its dark outline.
    pub grow: f32,
    /// A stage whose blooms are more than this share of the plant keeps its art (0..1).
    pub max_share: f32,
    /// A cream patch is a petal only if it is at least this thick (px; a leaf's paper edge is thinner).
    pub white_thick: f32,
    /// Blooms are only looked for from this life stage on (0 seedling .. 3 mature): young plants
    /// do not flower, and their bronze new leaves are not blooms.
    pub first_stage: f32,
}

impl Default for SplitParams {
    fn default() -> Self {
        Self { red_sat: 0.35, warm_sat: 0.5, warm_val: 0.6, cool_sat: 0.35, white_val: 0.76, white_sat: 0.26, white_thick: 4.0, edge: 4.0, outline: 10.0, min_blob: 10.0, grow: 2.0, max_share: 0.35, first_stage: 2.0 }
    }
}

/// Species whose bright colour is their leaves or traps, not flowers or fruit: never split.
pub const FOLIAGE_COLOUR: &[&str] = &[
    "Drosera adelae",
    "Drosera burmannii",
    "Nepenthes bicalcarata",
    "Nepenthes ampullaria",
    "Neoregelia carolinae",
    "Caladium bicolor",
    "Alocasia cuprea",
    "Alocasia amazonica",
    "Calathea makoyana",
    "Goeppertia insignis",
];

/// Whether a species' card is split at all.
pub fn splits(binomial: &str) -> bool {
    !FOLIAGE_COLOUR.contains(&binomial)
}

/// The tunable numbers, in Gaea's order: name, tooltip, step, lowest, highest.
pub const PARAMS: [(&str, &str, f32, f32, f32); 13] = [
    ("Red, pink", "How saturated a red or pink must be to count as a flower or fruit (0 to 1).", 0.05, 0.05, 1.0),
    ("Orange, yellow", "How saturated an orange or yellow must be (bark has the same hue, duller) (0 to 1).", 0.05, 0.05, 1.0),
    ("Orange brightness", "How bright an orange or yellow must be (bark is darker) (0 to 1).", 0.05, 0.0, 1.0),
    ("Blue, violet", "How saturated a blue or violet must be to count as a flower (0 to 1).", 0.05, 0.05, 1.0),
    ("White brightness", "How bright a white petal must be (0 to 1).", 0.02, 0.5, 1.0),
    ("White tint", "How much colour a white petal may still have (0 to 1).", 0.02, 0.0, 0.5),
    ("Petal size", "How thick (px) a cream patch must be to be a petal, not a leaf's paper edge.", 1.0, 1.0, 30.0),
    ("Paper edge", "How wide the cut-out's cream paper edge is (px): blooms are not looked for in it.", 1.0, 0.0, 30.0),
    ("Outline", "How far (px) a bloom takes its own paper outline with it.", 1.0, 0.0, 30.0),
    ("Smallest bloom", "Patches smaller than this (px) are specks, left on the card.", 2.0, 0.0, 200.0),
    ("Widen", "How far (px) a bloom found is widened to take its dark outline.", 1.0, 0.0, 8.0),
    ("Bloom share", "A stage whose blooms are more than this share of the plant keeps its art, as an orchid in flower (0 to 1).", 0.05, 0.05, 1.0),
    ("From stage", "Blooms are only looked for from this life stage on: 0 seedling, 1 sapling, 2 young, 3 mature.", 1.0, 0.0, 3.0),
];

impl SplitParams {
    pub fn get(&self, i: usize) -> f32 {
        [self.red_sat, self.warm_sat, self.warm_val, self.cool_sat, self.white_val, self.white_sat, self.white_thick, self.edge, self.outline, self.min_blob, self.grow, self.max_share, self.first_stage][i]
    }

    pub fn set(&mut self, i: usize, v: f32) {
        let (_, _, _, lo, hi) = PARAMS[i];
        let v = v.clamp(lo, hi);
        let f = match i {
            0 => &mut self.red_sat,
            1 => &mut self.warm_sat,
            2 => &mut self.warm_val,
            3 => &mut self.cool_sat,
            4 => &mut self.white_val,
            5 => &mut self.white_sat,
            6 => &mut self.white_thick,
            7 => &mut self.edge,
            8 => &mut self.outline,
            9 => &mut self.min_blob,
            10 => &mut self.grow,
            11 => &mut self.max_share,
            _ => &mut self.first_stage,
        };
        *f = v;
    }

    /// The numbers as text (for the saved files).
    pub fn describe(&self) -> String {
        PARAMS.iter().enumerate().map(|(i, p)| format!("{}: {}", p.0, self.get(i))).collect::<Vec<_>>().join("\n")
    }
}

fn hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let s = if max > 0.0 { d / max } else { 0.0 };
    let h = if d <= 1e-6 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, max)
}

/// Whether a colour reads as a flower or fruit.
pub fn is_bloom_colour(r: u8, g: u8, b: u8, p: &SplitParams) -> bool {
    let (h, s, v) = hsv(r, g, b);
    let red = !(15.0..330.0).contains(&h);
    let warm = (15.0..58.0).contains(&h);
    let cool = (200.0..330.0).contains(&h);
    (red && s >= p.red_sat && v >= 0.2) || (warm && s >= p.warm_sat && v >= p.warm_val) || (cool && s >= p.cool_sat && v >= 0.2)
}

/// Whether a colour could be a white petal (cream, in this paper art: like the paper edges, so
/// petals are told from edges by their thickness, see `bloom_mask`).
pub fn is_white(r: u8, g: u8, b: u8, p: &SplitParams) -> bool {
    let (_, s, v) = hsv(r, g, b);
    s <= p.white_sat && v >= p.white_val
}

/// Distance (px, chamfer 3-4) from every pixel to the nearest pixel where `seed` holds.
fn distance(seed: &[bool], w: usize, h: usize) -> Vec<f32> {
    const BIG: f32 = 1e9;
    let mut d: Vec<f32> = seed.iter().map(|&s| if s { 0.0 } else { BIG }).collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i];
            if x > 0 { v = v.min(d[i - 1] + 3.0); }
            if y > 0 {
                v = v.min(d[i - w] + 3.0);
                if x > 0 { v = v.min(d[i - w - 1] + 4.0); }
                if x + 1 < w { v = v.min(d[i - w + 1] + 4.0); }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i];
            if x + 1 < w { v = v.min(d[i + 1] + 3.0); }
            if y + 1 < h {
                v = v.min(d[i + w] + 3.0);
                if x + 1 < w { v = v.min(d[i + w + 1] + 4.0); }
                if x > 0 { v = v.min(d[i + w - 1] + 4.0); }
            }
            d[i] = v;
        }
    }
    d.iter_mut().for_each(|v| *v /= 3.0);
    d
}

/// The bloom mask of an RGBA image (rows of `w` pixels), cell by cell (`cell` px wide).
pub fn bloom_mask(rgba: &[u8], w: usize, h: usize, cell: usize, p: &SplitParams) -> Vec<bool> {
    let n = w * h;
    let opaque: Vec<bool> = (0..n).map(|i| rgba[i * 4 + 3] >= 128).collect();
    let to_edge = distance(&opaque.iter().map(|o| !o).collect::<Vec<_>>(), w, h);
    let mut mask: Vec<bool> = (0..n).map(|i| opaque[i] && to_edge[i] > p.edge && is_bloom_colour(rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2], p)).collect();
    // White petals: cream patches thick enough not to be the paper edge of a leaf.
    let white: Vec<bool> = (0..n).map(|i| opaque[i] && to_edge[i] > p.edge && is_white(rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2], p)).collect();
    let inner = distance(&white.iter().map(|w| !w).collect::<Vec<_>>(), w, h);
    for patch in patches(&white, w, h) {
        if patch.iter().any(|&i| inner[i] >= p.white_thick) {
            for i in patch {
                mask[i] = true;
            }
        }
    }
    // Drop specks: patches (8-connected) smaller than min_blob.
    let mut seen = vec![false; n];
    let mut stack = Vec::new();
    let mut patch = Vec::new();
    for start in 0..n {
        if !mask[start] || seen[start] {
            continue;
        }
        patch.clear();
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            patch.push(i);
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if mask[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if (patch.len() as f32) < p.min_blob {
            for &i in &patch {
                mask[i] = false;
            }
        }
    }
    // Widen, inside the cut-out, and take the bloom's own paper outline (the edge band next to it).
    if p.grow > 0.0 || p.outline > 0.0 {
        let d = distance(&mask, w, h);
        for i in 0..n {
            mask[i] = opaque[i] && (d[i] <= p.grow || (to_edge[i] <= p.edge.max(p.outline) && d[i] <= p.outline));
        }
    }
    // A stage that is mostly bloom keeps its art; stages before `first_stage` are not searched.
    let cells = w.div_ceil(cell.max(1));
    for c in 0..cells {
        if (c as f32) < p.first_stage.round() {
            for y in 0..h {
                for x in c * cell..((c + 1) * cell).min(w) {
                    mask[y * w + x] = false;
                }
            }
            continue;
        }
        let (x0, x1) = (c * cell, ((c + 1) * cell).min(w));
        let (mut plant, mut bloom) = (0usize, 0usize);
        for y in 0..h {
            for x in x0..x1 {
                let i = y * w + x;
                plant += opaque[i] as usize;
                bloom += mask[i] as usize;
            }
        }
        if plant > 0 && bloom as f32 > p.max_share * plant as f32 {
            for y in 0..h {
                for x in x0..x1 {
                    mask[y * w + x] = false;
                }
            }
        }
    }
    mask
}

/// Fill the masked pixels from their surroundings (push-pull): colour from the opaque pixels
/// around, opacity from all of them, so a bloom inside the crown becomes leaves and one hanging in
/// the open becomes air.
fn fill(rgba: &mut [u8], w: usize, h: usize, mask: &[bool]) {
    // Level 0: colour weighted by known opaque pixels, opacity weighted by known pixels.
    let mut levels: Vec<(usize, usize, Vec<[f32; 5]>)> = Vec::new();
    let base: Vec<[f32; 5]> = (0..w * h)
        .map(|i| {
            if mask[i] {
                [0.0; 5]
            } else {
                let a = rgba[i * 4 + 3] as f32 / 255.0;
                let cw = if a >= 0.5 { 1.0 } else { 0.0 };
                [rgba[i * 4] as f32 * cw, rgba[i * 4 + 1] as f32 * cw, rgba[i * 4 + 2] as f32 * cw, cw, a]
            }
        })
        .collect();
    // [r, g, b, colour weight, alpha] with alpha weight implied by a separate known count.
    let known0: Vec<f32> = mask.iter().map(|&m| if m { 0.0 } else { 1.0 }).collect();
    let mut cur = (w, h, base, known0);
    let mut knowns: Vec<Vec<f32>> = Vec::new();
    loop {
        let (cw, ch, ref data, ref known) = cur;
        levels.push((cw, ch, data.clone()));
        knowns.push(known.clone());
        if cw <= 1 && ch <= 1 {
            break;
        }
        let (nw, nh) = (cw.div_ceil(2), ch.div_ceil(2));
        let mut nd = vec![[0.0f32; 5]; nw * nh];
        let mut nk = vec![0.0f32; nw * nh];
        for y in 0..ch {
            for x in 0..cw {
                let (i, j) = (y * cw + x, (y / 2) * nw + x / 2);
                for k in 0..5 {
                    nd[j][k] += data[i][k];
                }
                nk[j] += known[i];
            }
        }
        cur = (nw, nh, nd, nk);
    }
    // Pull back down: an unknown pixel takes its coarser parent's averages.
    let mut parent: Option<(usize, Vec<[f32; 4]>)> = None; // (width, [r, g, b, a] averages)
    for (li, (cw, ch, data)) in levels.iter().enumerate().rev() {
        let known = &knowns[li];
        let mut avg = vec![[0.0f32; 4]; cw * ch];
        for y in 0..*ch {
            for x in 0..*cw {
                let i = y * cw + x;
                let d = data[i];
                let k = known[i];
                let up = parent.as_ref().map(|(pw, pv)| pv[(y / 2) * pw + x / 2]);
                let colour = if d[3] > 1e-3 { [d[0] / d[3], d[1] / d[3], d[2] / d[3]] } else { up.map_or([0.0; 3], |u| [u[0], u[1], u[2]]) };
                let alpha = if k > 1e-3 { d[4] / k } else { up.map_or(0.0, |u| u[3]) };
                avg[i] = [colour[0], colour[1], colour[2], alpha];
            }
        }
        parent = Some((*cw, avg));
    }
    let Some((_, finest)) = parent else { return };
    for i in 0..w * h {
        if mask[i] {
            let v = finest[i];
            let a = if v[3] >= 0.5 { 255 } else { 0 };
            rgba[i * 4] = v[0].round().clamp(0.0, 255.0) as u8;
            rgba[i * 4 + 1] = v[1].round().clamp(0.0, 255.0) as u8;
            rgba[i * 4 + 2] = v[2].round().clamp(0.0, 255.0) as u8;
            rgba[i * 4 + 3] = a;
        }
    }
}

/// The masked patches (8-connected), each as its pixel indices.
fn patches(mask: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; mask.len()];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || seen[start] {
            continue;
        }
        let mut patch = Vec::new();
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            patch.push(i);
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if mask[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        out.push(patch);
    }
    out
}

/// Fill each cut-out patch with real texture from close by: the nearest spot of the same shape
/// that is all plant (not bloom, not paper edge) is copied in, so leaves stay leaves. A patch whose
/// surroundings are mostly air (fruit hanging in the open) becomes air. `smooth` holds the
/// push-pull fill, used where no clean spot is found.
fn fill_patches(rgba: &mut [u8], src: &[u8], smooth: &[u8], w: usize, h: usize, mask: &[bool], to_edge: &[f32], edge: f32) {
    for patch in patches(mask, w, h) {
        let air = patch.iter().filter(|&&i| smooth[i * 4 + 3] < 128).count() * 2 > patch.len();
        if air {
            for &i in &patch {
                rgba[i * 4..i * 4 + 4].copy_from_slice(&[0, 0, 0, 0]);
            }
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for &i in &patch {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let size = (x1 - x0).max(y1 - y0) as f32 + 1.0;
        let good = |j: usize| !mask[j] && src[j * 4 + 3] >= 128 && to_edge[j] > edge;
        let mut best: Option<(i32, i32)> = None;
        let mut r = size * 0.6 + 2.0;
        'search: while r < size * 4.0 + 40.0 {
            for k in 0..16 {
                let a = k as f32 / 16.0 * std::f32::consts::TAU + r * 0.37;
                let (dx, dy) = ((a.cos() * r).round() as i32, (a.sin() * r).round() as i32);
                let ok = patch
                    .iter()
                    .filter(|&&i| {
                        let (sx, sy) = ((i % w) as i32 + dx, (i / w) as i32 + dy);
                        sx >= 0 && sy >= 0 && sx < w as i32 && sy < h as i32 && good(sy as usize * w + sx as usize)
                    })
                    .count();
                if ok as f32 >= patch.len() as f32 * 0.97 {
                    best = Some((dx, dy));
                    break 'search;
                }
            }
            r += 3.0;
        }
        for &i in &patch {
            let from = best.and_then(|(dx, dy)| {
                let (sx, sy) = ((i % w) as i32 + dx, (i / w) as i32 + dy);
                (sx >= 0 && sy >= 0 && sx < w as i32 && sy < h as i32).then(|| sy as usize * w + sx as usize).filter(|&j| good(j))
            });
            let (s, j) = match from {
                Some(j) => (src, j),
                None => (smooth, i),
            };
            rgba[i * 4..i * 4 + 3].copy_from_slice(&s[j * 4..j * 4 + 3]);
            rgba[i * 4 + 3] = 255;
        }
    }
}

/// Per life stage, the share of the plant the bloom colours cover before the "Bloom share" rule.
pub fn stage_shares(rgba: &[u8], w: usize, h: usize, p: &SplitParams) -> Vec<f32> {
    let q = SplitParams { max_share: 1.0, first_stage: 0.0, ..*p };
    let mask = bloom_mask(rgba, w, h, CELL, &q);
    (0..w.div_ceil(CELL))
        .map(|c| {
            let (mut plant, mut bloom) = (0usize, 0usize);
            for y in 0..h {
                for x in c * CELL..((c + 1) * CELL).min(w) {
                    plant += (rgba[(y * w + x) * 4 + 3] >= 128) as usize;
                    bloom += mask[y * w + x] as usize;
                }
            }
            bloom as f32 / plant.max(1) as f32
        })
        .collect()
}

/// Split an RGBA strip: (plain, blooms only, share of the plant's pixels that were blooms).
pub fn split(rgba: &[u8], w: usize, h: usize, cell: usize, p: &SplitParams) -> (Vec<u8>, Vec<u8>, f32) {
    let mask = bloom_mask(rgba, w, h, cell, p);
    let mut smooth = rgba.to_vec();
    fill(&mut smooth, w, h, &mask);
    let to_edge = distance(&rgba.chunks(4).map(|px| px[3] < 128).collect::<Vec<_>>(), w, h);
    let mut plain = rgba.to_vec();
    fill_patches(&mut plain, rgba, &smooth, w, h, &mask, &to_edge, p.edge);
    // Small floating bits left beside a cut bloom (a flower's paper ring, its centre) go too.
    let solid: Vec<bool> = plain.chunks(4).map(|px| px[3] >= 128).collect();
    for island in patches(&solid, w, h) {
        if island.len() >= ISLAND_PX {
            continue;
        }
        let touches = island.iter().any(|&i| {
            let (x, y) = (i % w, i / w);
            [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)].iter().any(|&(nx, ny)| nx < w && ny < h && mask[ny * w + nx])
                || mask[i]
        });
        if touches {
            for &i in &island {
                plain[i * 4..i * 4 + 4].copy_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    let mut bloom = vec![0u8; rgba.len()];
    let (mut plant, mut found) = (0usize, 0usize);
    for i in 0..w * h {
        plant += (rgba[i * 4 + 3] >= 128) as usize;
        if mask[i] {
            found += 1;
            bloom[i * 4..i * 4 + 4].copy_from_slice(&rgba[i * 4..i * 4 + 4]);
        }
    }
    (plain, bloom, found as f32 / plant.max(1) as f32)
}

/// A piece of the plain card smaller than this (px) that is left beside a cut bloom floats free:
/// it is removed too.
const ISLAND_PX: usize = 900;

/// The width of one life-stage cell in a strip (four stages side by side).
pub const CELL: usize = 512;

/// Decode a card strip (PNG bytes) into RGBA pixels.
pub fn decode(bytes: &[u8]) -> Option<(Vec<u8>, usize, usize)> {
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
    let img = Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, bevy::asset::RenderAssetUsages::default()).ok()?;
    let size = img.texture_descriptor.size;
    let (w, h) = (size.width as usize, size.height as usize);
    let data = img.data?;
    (data.len() >= w * h * 4).then(|| (data[..w * h * 4].to_vec(), w, h))
}

/// An RGBA image from pixels.
pub fn image(rgba: Vec<u8>, w: usize, h: usize) -> Image {
    Image::new(
        bevy::render::render_resource::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        rgba,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    )
}

/// Write every card's plain and blooms-only strips as PNG files into `dir`
/// (Genus_species_plain.png, Genus_species_blooms.png) and the numbers used (split.txt).
/// Returns how many cards were written.
pub fn export_all(dir: &std::path::Path, p: &SplitParams) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot make the folder: {e}"))?;
    let mut n = 0;
    for (c, s) in super::paper_cards::CARDS.iter().zip(crate::sim::flora::FLORA) {
        let Some((rgba, w, h)) = decode(c.plain.unwrap_or(c.strip)) else { continue };
        let (plain, mut bloom, share) = if splits(s.binomial) { split(&rgba, w, h, CELL, p) } else { (rgba.clone(), vec![0; rgba.len()], 0.0) };
        // With a drawn plain strip, the painted strip's mature stage is the flowering one: kept
        // whole in the blooms file.
        if c.plain.is_some() {
            if let Some((painted, pw, _)) = decode(c.strip).filter(|d| d.1 == w && d.2 == h) {
                for y in 0..h {
                    for x in 3 * CELL..(4 * CELL).min(pw) {
                        let i = (y * w + x) * 4;
                        bloom[i..i + 4].copy_from_slice(&painted[i..i + 4]);
                    }
                }
            }
        }
        let st = stage_shares(&rgba, w, h, p);
        println!("{:<28} cut {:>5.1}%   stages {}", s.binomial, share * 100.0, st.iter().map(|v| format!("{:>5.1}%", v * 100.0)).collect::<Vec<_>>().join(" "));
        for (pixels, kind) in [(plain, "plain"), (bloom, "blooms")] {
            let path = dir.join(format!("{}_{kind}.png", s.binomial.replace(' ', "_")));
            image(pixels, w, h).try_into_dynamic().map_err(|e| format!("{e:?}"))?.save(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        n += 1;
    }
    std::fs::write(dir.join("split.txt"), p.describe()).map_err(|e| e.to_string())?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_fruit_on_green_leaves_is_cut_out_and_filled_with_leaf() {
        // A 40 x 40 green square with a red dot in the middle, on transparent paper.
        let (w, h) = (60, 60);
        let mut px = vec![0u8; w * h * 4];
        for y in 10..50 {
            for x in 10..50 {
                let i = (y * w + x) * 4;
                let red = (x as i32 - 30).pow(2) + (y as i32 - 30).pow(2) < 25;
                px[i..i + 4].copy_from_slice(&if red { [200, 30, 30, 255] } else { [40, 120, 40, 255] });
            }
        }
        let p = SplitParams { edge: 3.0, outline: 0.0, min_blob: 4.0, first_stage: 0.0, ..default() };
        let (plain, bloom, share) = split(&px, w, h, 512, &p);
        let c = (30 * w + 30) * 4;
        assert!(share > 0.0 && share < 0.1, "share {share}");
        assert_eq!(bloom[c..c + 4], [200, 30, 30, 255], "the fruit is in the blooms");
        assert!(plain[c + 1] > plain[c] && plain[c + 3] == 255, "filled with leaf: {:?}", &plain[c..c + 4]);
        let leaf = (15 * w + 15) * 4;
        assert_eq!(plain[leaf..leaf + 4], px[leaf..leaf + 4], "leaves untouched");
        assert_eq!(bloom[leaf + 3], 0);
    }

    #[test]
    fn fruit_hanging_in_the_open_becomes_air() {
        // A leafy plant on the left, a fruit hanging alone in the air on the right.
        let (w, h) = (80, 40);
        let mut px = vec![0u8; w * h * 4];
        for y in 0..40 {
            for x in 0..30 {
                px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[40, 120, 40, 255]);
            }
        }
        for y in 15..25 {
            for x in 55..65 {
                px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[210, 40, 30, 255]);
            }
        }
        let p = SplitParams { edge: 0.0, min_blob: 4.0, grow: 0.0, first_stage: 0.0, ..default() };
        let (plain, _, _) = split(&px, w, h, 512, &p);
        assert_eq!(plain[(20 * w + 60) * 4 + 3], 0, "no leaves around it: cut away");
    }

    #[test]
    fn neighbours_bloom_in_season_or_as_gaea_says() {
        use crate::sim::biome::Biome;
        let w = crate::sim::world::World::new_in(5, Biome::Rainforest);
        let mut r = w.rivals.iter().find(|r| r.alive).expect("a neighbour").clone();
        assert!(rival_blooms(&r, &w, BloomMode::On, 0));
        assert!(!rival_blooms(&r, &w, BloomMode::Off, 3));
        assert!(!rival_blooms(&r, &w, BloomMode::Auto, 1), "saplings never flower");
        r.seeded_year = w.climate.year().wrapping_add(1);
        let (from, _) = w.biome().params().rivals.seed_doys;
        let doy = w.climate.day_of_year();
        let in_window = doy < from && doy + FLOWER_LEAD_DAYS >= from;
        if !in_window {
            assert!(!rival_blooms(&r, &w, BloomMode::Auto, 3), "out of season: plain");
        }
        assert!(splits("Mangifera indica") && !splits("Drosera adelae"));
    }

    #[test]
    fn the_paper_edge_and_a_flowering_stage_are_left_alone() {
        let p = SplitParams { first_stage: 0.0, ..default() };
        assert!(!is_bloom_colour(60, 110, 50, &p), "leaf");
        assert!(!is_bloom_colour(110, 80, 55, &p), "bark");
        assert!(is_bloom_colour(205, 35, 40, &p), "cherry");
        assert!(is_white(240, 232, 212, &p), "cream petal");
        assert!(!is_white(60, 110, 50, &p), "leaf is not white");
        // An all-red stage: more bloom than max_share, so it keeps its art.
        let (w, h) = (30, 30);
        let px: Vec<u8> = (0..w * h).flat_map(|_| [200u8, 30, 30, 255]).collect();
        let (plain, _, _) = split(&px, w, h, 512, &SplitParams { edge: 0.0, ..p });
        assert_eq!(plain, px);
    }
}
