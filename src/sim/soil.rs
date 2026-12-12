//! The soil: a grid of cells, each with a column of strata.
//!
//! Every cell layer holds water (mm) and mineral nitrogen (g/m2). Texture (from noise) sets how
//! much water a layer can hold; rocks hold none. Water infiltrates from rain, percolates down,
//! evaporates from the top, and diffuses sideways between neighbouring cells.
//! What the strata hold and how fast they weather comes from the biome (`biome::SoilParams`).

use super::biome::{SoilParams, WOODLAND};
use noise::{NoiseFn, Perlin};

pub const LAYERS: usize = 4;
/// Thickness of each stratum in metres. Their names come from the biome.
pub const LAYER_DEPTH: [f32; LAYERS] = [0.2, 0.3, 0.4, 0.6];

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Soil {
    pub nx: usize,
    pub nz: usize,
    pub cell: f32,
    /// Water held, mm, [cell][layer].
    pub water: Vec<[f32; LAYERS]>,
    /// Water capacity, mm.
    pub capacity: Vec<[f32; LAYERS]>,
    /// Mineral nitrogen, g/m2.
    pub nitrogen: Vec<[f32; LAYERS]>,
    /// Organic matter feeding nitrogen release (litter from dead leaves and plants), g/m2.
    pub organic: Vec<f32>,
    /// Surface rock, no roots or water in the top layers.
    pub rock: Vec<bool>,
    /// Surface height for the terrain (small undulations), metres.
    pub height: Vec<f32>,
    /// Allelopathic root toxins in the topsoil (0..1 per cell). Decays daily and washes out in heavy rain.
    #[serde(default)]
    pub toxin: Vec<f32>,
}

impl Soil {
    /// The woodland's soil.
    pub fn generate(nx: usize, nz: usize, cell: f32, seed: u32) -> Self {
        Self::generate_with(nx, nz, cell, seed, &WOODLAND.soil)
    }

    pub fn generate_with(nx: usize, nz: usize, cell: f32, seed: u32, sp: &SoilParams) -> Self {
        let tex = Perlin::new(seed);
        let fert = Perlin::new(seed.wrapping_add(17));
        let rocky = Perlin::new(seed.wrapping_add(33));
        let hill = Perlin::new(seed.wrapping_add(51));
        let n = nx * nz;
        let mut s = Self {
            nx,
            nz,
            cell,
            water: vec![[0.0; LAYERS]; n],
            capacity: vec![[0.0; LAYERS]; n],
            nitrogen: vec![[0.0; LAYERS]; n],
            organic: vec![0.0; n],
            rock: vec![false; n],
            height: vec![0.0; n],
            toxin: vec![0.0; n],
        };
        for z in 0..nz {
            for x in 0..nx {
                let i = z * nx + x;
                let (fx, fz) = (x as f64 * 0.11, z as f64 * 0.11);
                let t = (tex.get([fx, fz]) as f32 * 0.5 + 0.5).clamp(0.0, 1.0); // 0 sandy .. 1 loamy
                let f = (fert.get([fx * 0.8, fz * 0.8]) as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
                let r = rocky.get([x as f64 * 0.23, z as f64 * 0.23]) as f32;
                s.rock[i] = r > sp.rock_above;
                s.height[i] = hill.get([x as f64 * 0.05, z as f64 * 0.05]) as f32 * 0.25;
                for l in 0..LAYERS {
                    // mm of plant-available water per metre of soil (woodland: sand ~70, loam ~170, clay ~150).
                    let per_m = sp.water_per_m[l].0 + sp.water_per_m[l].1 * t;
                    let mut cap = per_m * LAYER_DEPTH[l];
                    if s.rock[i] && l < 2 {
                        cap *= 0.1;
                    }
                    s.capacity[i][l] = cap;
                    s.water[i][l] = cap * 0.7;
                    s.nitrogen[i][l] = sp.nitrogen[l].0 + sp.nitrogen[l].1 * f;
                }
                s.organic[i] = sp.organic.0 + sp.organic.1 * f;
            }
        }
        s
    }

    pub fn idx(&self, x: usize, z: usize) -> usize {
        z * self.nx + x
    }

    /// Topsoil allelopathic toxin at cell `i` (0..1; safe on older saves with empty `toxin`).
    pub fn toxin_at(&self, i: usize) -> f32 {
        self.toxin.get(i).copied().unwrap_or(0.0)
    }

    /// Deposit allelopathic root toxin into cell `i` (clamped to 0..1).
    pub fn add_toxin(&mut self, i: usize, amount: f32) {
        let n = self.nx * self.nz;
        if self.toxin.len() < n {
            self.toxin.resize(n, 0.0);
        }
        if let Some(t) = self.toxin.get_mut(i) {
            *t = (*t + amount).clamp(0.0, 1.0);
        }
    }

    /// Storm/treefall nutrient pulse: a fallen tall tree deposits decaying wood organic matter
    /// across its footprint and immediate neighbours, feeding a 1-2 year nitrogen hotspot.
    pub fn add_wood_pulse(&mut self, wx: f32, wz: f32, height: f32) {
        let Some((cx, cz)) = self.cell_at(wx, wz) else { return };
        let base = 18.0 + height.max(0.0) * 4.0;
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                let (x, z) = (cx as i32 + dx, cz as i32 + dz);
                if x < 0 || z < 0 || x >= self.nx as i32 || z >= self.nz as i32 {
                    continue;
                }
                let i = self.idx(x as usize, z as usize);
                if self.rock[i] {
                    continue;
                }
                let w = if dx == 0 && dz == 0 { 1.0 } else { 0.45 };
                self.organic[i] += base * w;
            }
        }
    }

    /// Cell index of a world position (x, z in metres, origin at the plot centre).
    pub fn cell_at(&self, wx: f32, wz: f32) -> Option<(usize, usize)> {
        let hx = self.nx as f32 * self.cell * 0.5;
        let hz = self.nz as f32 * self.cell * 0.5;
        let cx = ((wx + hx) / self.cell).floor();
        let cz = ((wz + hz) / self.cell).floor();
        if cx < 0.0 || cz < 0.0 || cx >= self.nx as f32 || cz >= self.nz as f32 {
            return None;
        }
        Some((cx as usize, cz as usize))
    }

    pub fn cell_centre(&self, x: usize, z: usize) -> (f32, f32) {
        let hx = self.nx as f32 * self.cell * 0.5;
        let hz = self.nz as f32 * self.cell * 0.5;
        ((x as f32 + 0.5) * self.cell - hx, (z as f32 + 0.5) * self.cell - hz)
    }

    pub fn ground_height(&self, wx: f32, wz: f32) -> f32 {
        match self.cell_at(wx, wz) {
            Some((x, z)) => self.height[self.idx(x, z)],
            None => 0.0,
        }
    }

    /// Relative water content of the root zone (0..1) at a cell, weighted to the top layers.
    pub fn moisture(&self, i: usize) -> f32 {
        let mut w = 0.0;
        let mut c = 0.0;
        for l in 0..LAYERS {
            let wt = [0.45, 0.3, 0.17, 0.08][l];
            w += wt * self.water[i][l];
            c += wt * self.capacity[i][l].max(0.01);
        }
        (w / c).clamp(0.0, 1.0)
    }

    pub fn nitrogen_total(&self, i: usize) -> f32 {
        self.nitrogen[i].iter().sum()
    }

    /// One day of soil processes. `ground_light` is the fraction of open sky reaching the ground per cell.
    pub fn step(&mut self, rain: f32, temp: f32, vpd: f32, ground_light: &[f32], sp: &SoilParams) {
        let n = self.nx * self.nz;
        for i in 0..n {
            // Rain infiltrates and percolates down; what the deepest layer cannot hold drains away.
            let mut incoming = rain;
            for l in 0..LAYERS {
                let w = &mut self.water[i][l];
                *w += incoming;
                let cap = self.capacity[i][l];
                if *w > cap {
                    incoming = *w - cap;
                    *w = cap;
                    // Drainage leaches nitrogen downward, more in heavy rain (out of the deepest layer
                    // it is lost).
                    let leach = (self.nitrogen[i][l] * 0.02 * sp.leaching * (incoming / 20.0).min(3.0)).clamp(0.0, self.nitrogen[i][l].max(0.0) * 0.5);
                    self.nitrogen[i][l] -= leach;
                    if l + 1 < LAYERS {
                        self.nitrogen[i][l + 1] += leach;
                    }
                } else {
                    incoming = 0.0;
                }
            }
            // Slow capillary rise and drainage between layers toward equal relative wetness.
            for l in 0..LAYERS - 1 {
                let r0 = self.water[i][l] / self.capacity[i][l].max(0.01);
                let r1 = self.water[i][l + 1] / self.capacity[i][l + 1].max(0.01);
                let flow = (r0 - r1) * 0.04 * self.capacity[i][l].min(self.capacity[i][l + 1]);
                self.water[i][l] -= flow;
                self.water[i][l + 1] += flow;
            }
            // Evaporation from bare soil depends on sun reaching the ground and air dryness.
            let light = ground_light.get(i).copied().unwrap_or(1.0);
            let evap = (0.4 + 2.2 * vpd) * light * (self.water[i][0] / self.capacity[i][0].max(0.01));
            self.water[i][0] = (self.water[i][0] - evap).max(0.0);

            // Mineralization: organic matter releases nitrogen when warm and moist.
            if temp > 2.0 {
                let moist = self.water[i][0] / self.capacity[i][0].max(0.01);
                let rate = 0.00012 * sp.mineralization * ((temp - 2.0) / 20.0).min(1.5) * moist;
                let rel = self.organic[i] * rate;
                self.organic[i] -= rel;
                self.nitrogen[i][0] += rel;
            }
        }
        // Soil toxins decay daily and wash out faster in heavy rain.
        if !self.toxin.is_empty() {
            let decay = (0.94 - (rain / 200.0).min(0.18)).max(0.75);
            for t in &mut self.toxin {
                *t *= decay;
                if *t < 1e-4 {
                    *t = 0.0;
                }
            }
        }
        self.diffuse_water();
    }

    /// Sideways moisture diffusion between neighbouring cells (top two layers).
    fn diffuse_water(&mut self) {
        let (nx, nz) = (self.nx, self.nz);
        for l in 0..2 {
            let rel: Vec<f32> = (0..nx * nz)
                .map(|i| self.water[i][l] / self.capacity[i][l].max(0.01))
                .collect();
            for z in 0..nz {
                for x in 0..nx {
                    let i = z * nx + x;
                    let mut d = 0.0;
                    let mut k = 0.0;
                    if x > 0 { d += rel[i - 1]; k += 1.0; }
                    if x + 1 < nx { d += rel[i + 1]; k += 1.0; }
                    if z > 0 { d += rel[i - nx]; k += 1.0; }
                    if z + 1 < nz { d += rel[i + nx]; k += 1.0; }
                    let avg = d / k;
                    let cap = self.capacity[i][l];
                    self.water[i][l] = (self.water[i][l] + (avg - rel[i]) * 0.05 * cap).clamp(0.0, cap);
                }
            }
        }
    }
}

/// Root presence of one plant, spread over soil cells and layers.
/// Built the same way for the player and the rivals: a centre, a radius, a depth and a mass.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct RootZone {
    /// (cell index, layer, share 0..1). Shares sum to 1.
    pub cells: Vec<(usize, usize, f32)>,
}

/// How much denser the roots are at the far end of a steered root zone than at the stem.
pub const STEER_TIP_BIAS: f32 = 1.0;

/// Distance from (px, pz) to the segment from (ax, az) to (ax + sx, az + sz), and where along it
/// (0 at a, 1 at the far end) the nearest point lies.
pub fn segment_distance(px: f32, pz: f32, ax: f32, az: f32, sx: f32, sz: f32) -> (f32, f32) {
    let len2 = sx * sx + sz * sz;
    let t = if len2 > 1e-9 { (((px - ax) * sx + (pz - az) * sz) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (nx, nz) = (ax + sx * t, az + sz * t);
    (((px - nx).powi(2) + (pz - nz).powi(2)).sqrt(), t)
}

impl RootZone {
    pub fn build(soil: &Soil, cx: f32, cz: f32, radius: f32, depth: f32) -> Self {
        Self::build_toward(soil, cx, cz, radius, depth, [0.0, 0.0])
    }

    /// A root zone stretched from the stem (cx, cz) toward `shift` (x, z offset, m): the roots
    /// fill a band from the stem to the far end, densest at the far end. With no shift it is
    /// the usual disc round the stem.
    pub fn build_toward(soil: &Soil, cx: f32, cz: f32, radius: f32, depth: f32, shift: [f32; 2]) -> Self {
        let mut cells = Vec::new();
        let r = radius.max(soil.cell * 0.5);
        let reach = (shift[0] * shift[0] + shift[1] * shift[1]).sqrt();
        let span = ((r + reach) / soil.cell).ceil() as i32 + 1;
        let Some((ox, oz)) = soil.cell_at(cx, cz) else {
            return Self { cells };
        };
        let mut total = 0.0;
        for dz in -span..=span {
            for dx in -span..=span {
                let x = ox as i32 + dx;
                let z = oz as i32 + dz;
                if x < 0 || z < 0 || x >= soil.nx as i32 || z >= soil.nz as i32 {
                    continue;
                }
                let (wx, wz) = soil.cell_centre(x as usize, z as usize);
                let (dist, along) = segment_distance(wx, wz, cx, cz, shift[0], shift[1]);
                if dist > r + soil.cell * 0.5 {
                    continue;
                }
                let horiz = (1.0 - dist / (r + soil.cell)).max(0.05) * (1.0 + STEER_TIP_BIAS * along);
                let i = soil.idx(x as usize, z as usize);
                let mut top = 0.0;
                for l in 0..LAYERS {
                    let bottom = top + LAYER_DEPTH[l];
                    if top >= depth {
                        break;
                    }
                    let frac = ((depth.min(bottom) - top) / LAYER_DEPTH[l]).clamp(0.0, 1.0);
                    // Roots are densest near the surface.
                    let vert = frac * [1.0, 0.6, 0.35, 0.2][l];
                    let w = horiz * vert * if soil.rock[i] && l < 2 { 0.2 } else { 1.0 };
                    if w > 0.0 {
                        cells.push((i, l, w));
                        total += w;
                    }
                    top = bottom;
                }
            }
        }
        if total > 0.0 {
            for c in &mut cells {
                c.2 /= total;
            }
        }
        Self { cells }
    }
}

/// How strongly root mass wins contested soil: a plant's pull on a cell layer grows with its
/// demand there times root mass to this power. Sub-linear, so more roots win more without letting
/// a big tree take everything from a seedling at once.
pub const ROOT_COMPETITION_EXP: f32 = 0.30;

/// Shared root competition for one day. Every plant asks for water and nitrogen through its root
/// zone. Where the cell layer holds enough, everyone gets what they asked. Where several plants
/// pull on a cell layer that cannot meet them all, they share it by demand weighted by root mass
/// (`ROOT_COMPETITION_EXP`), nobody getting more than it asked.
/// Returns (water supplied mm*m2 i.e. kg, nitrogen supplied g) per plant.
pub fn share_uptake(soil: &mut Soil, requests: &[(RootZone, f32, f32, f32)]) -> Vec<(f32, f32)> {
    share_uptake_detailed(soil, requests)
        .iter()
        .map(|cells| cells.iter().fold((0.0, 0.0), |a, t| (a.0 + t.0, a.1 + t.1)))
        .collect()
}

/// Like `share_uptake`, but returns what each plant took from each entry of its root zone
/// (same order as `zone.cells`): (water kg, nitrogen g). Lets the world tell who drinks where.
pub fn share_uptake_detailed(soil: &mut Soil, requests: &[(RootZone, f32, f32, f32)]) -> Vec<Vec<(f32, f32)>> {
    // requests: (zone, water demand kg, nitrogen demand g, root mass gC)
    let n = soil.nx * soil.nz;
    let cell_area = soil.cell * soil.cell;
    let mut wdem = vec![[0.0f32; LAYERS]; n];
    let mut ndem = vec![[0.0f32; LAYERS]; n];
    for (zone, w, nn, _) in requests {
        for &(i, l, s) in &zone.cells {
            wdem[i][l] += w * s;
            ndem[i][l] += nn * s;
        }
    }
    // What each cell layer can give today.
    let mut avail_w = vec![[0.0f32; LAYERS]; n];
    let mut avail_n = vec![[0.0f32; LAYERS]; n];
    for i in 0..n {
        for l in 0..LAYERS {
            // Only about a third of stored water is extractable per day, less as soil dries (matric tension).
            let rel = soil.water[i][l] / soil.capacity[i][l].max(0.01);
            avail_w[i][l] = soil.water[i][l] * cell_area * 0.3 * rel; // kg
            avail_n[i][l] = soil.nitrogen[i][l] * cell_area * 0.08 * rel.max(0.2);
        }
    }
    // Uncontested: everyone gets their demand in full.
    let mut take: Vec<Vec<(f32, f32)>> = requests.iter().map(|(zone, w, nn, _)| zone.cells.iter().map(|&(_, _, s)| (w * s, nn * s)).collect()).collect();
    // Who pulls on each contested cell layer: (request, zone entry).
    let mut members: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n * LAYERS];
    for (k, (zone, _, _, _)) in requests.iter().enumerate() {
        for (e, &(i, l, _)) in zone.cells.iter().enumerate() {
            if wdem[i][l] > avail_w[i][l] || ndem[i][l] > avail_n[i][l] {
                members[i * LAYERS + l].push((k, e));
            }
        }
    }
    let mut demand = Vec::new();
    let mut weight = Vec::new();
    for (idx, m) in members.iter().enumerate() {
        if m.is_empty() {
            continue;
        }
        let (i, l) = (idx / LAYERS, idx % LAYERS);
        if wdem[i][l] > avail_w[i][l] {
            demand.clear();
            weight.clear();
            for &(k, e) in m {
                let d = take[k][e].0;
                demand.push(d);
                weight.push(d * requests[k].3.max(0.05).powf(ROOT_COMPETITION_EXP));
            }
            let got = competitive_fill(avail_w[i][l], &demand, &weight);
            for (&(k, e), g) in m.iter().zip(got) {
                take[k][e].0 = g;
            }
        }
        if ndem[i][l] > avail_n[i][l] {
            demand.clear();
            weight.clear();
            for &(k, e) in m {
                let d = take[k][e].1;
                demand.push(d);
                weight.push(d * requests[k].3.max(0.05).powf(ROOT_COMPETITION_EXP));
            }
            let got = competitive_fill(avail_n[i][l], &demand, &weight);
            for (&(k, e), g) in m.iter().zip(got) {
                take[k][e].1 = g;
            }
        }
    }
    // Draw it from the soil.
    for ((zone, _, _, _), t) in requests.iter().zip(&take) {
        for (&(i, l, _), &(tw, tn)) in zone.cells.iter().zip(t) {
            soil.water[i][l] = (soil.water[i][l] - tw / cell_area).max(0.0);
            soil.nitrogen[i][l] = (soil.nitrogen[i][l] - tn / cell_area).max(0.0);
        }
    }
    take
}

/// Share `avail` among requesters by `weight`, nobody getting more than its `demand`; what a
/// fully served requester leaves goes back to the others. The total never exceeds `avail`.
fn competitive_fill(avail: f32, demand: &[f32], weight: &[f32]) -> Vec<f32> {
    let mut got = vec![0.0f32; demand.len()];
    let mut open: Vec<usize> = (0..demand.len()).filter(|&k| demand[k] > 0.0 && weight[k] > 0.0).collect();
    let mut left = avail.max(0.0);
    while !open.is_empty() && left > 0.0 {
        let wsum: f32 = open.iter().map(|&k| weight[k]).sum();
        if wsum <= 0.0 {
            break;
        }
        let served: Vec<usize> = open.iter().copied().filter(|&k| left * weight[k] / wsum >= demand[k]).collect();
        if served.is_empty() {
            for &k in &open {
                got[k] = left * weight[k] / wsum;
            }
            break;
        }
        for &k in &served {
            got[k] = demand[k];
            left = (left - demand[k]).max(0.0);
        }
        open.retain(|k| !served.contains(k));
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_fills_and_drains() {
        let mut s = Soil::generate(8, 8, 0.5, 3);
        for w in &mut s.water {
            *w = [0.0; LAYERS];
        }
        s.step(30.0, 15.0, 0.5, &vec![1.0; 64], &WOODLAND.soil);
        let i = s.idx(4, 4);
        assert!(s.water[i][0] > 0.0);
        for l in 0..LAYERS {
            assert!(s.water[i][l] <= s.capacity[i][l] + 1e-3);
        }
    }

    #[test]
    fn two_plants_share_one_cell() {
        let mut s = Soil::generate(8, 8, 0.5, 3);
        let z = RootZone::build(&s, 0.1, 0.1, 0.3, 0.3);
        let big = 1.0e6;
        let got = share_uptake(&mut s, &[(z.clone(), big, 0.0, 1.0), (z, big, 0.0, 1.0)]);
        assert!(got[0].0 > 0.0);
        assert!((got[0].0 - got[1].0).abs() < 1e-3, "equal demand gets equal share");
    }

    #[test]
    fn more_roots_win_more_of_a_contested_cell() {
        let mut s = Soil::generate(8, 8, 0.5, 3);
        let before: f32 = s.water.iter().flatten().sum();
        let z = RootZone::build(&s, 0.1, 0.1, 0.3, 0.3);
        let big = 1.0e6;
        let got = share_uptake(&mut s, &[(z.clone(), big, big, 8.0), (z, big, big, 0.5)]);
        assert!(got[0].0 > got[1].0 * 1.5, "bigger roots drink more: {} vs {}", got[0].0, got[1].0);
        assert!(got[0].1 > got[1].1 * 1.5, "and take more nitrogen");
        // Sub-linear: 16x the roots is far less than 16x the water.
        assert!(got[0].0 < got[1].0 * 4.0, "but not everything: {} vs {}", got[0].0, got[1].0);
        let after: f32 = s.water.iter().flatten().sum();
        assert!(after >= 0.0 && after < before);
    }

    #[test]
    fn contested_share_never_exceeds_demand_or_supply() {
        let got = competitive_fill(10.0, &[1.0, 50.0, 50.0], &[100.0, 1.0, 1.0]);
        assert!((got[0] - 1.0).abs() < 1e-5, "the strong small taker is served in full");
        assert!((got[1] - 4.5).abs() < 1e-4 && (got[2] - 4.5).abs() < 1e-4, "the rest is shared: {got:?}");
        assert!(got.iter().sum::<f32>() <= 10.0 + 1e-4);
        // Uncontested: a small demand next to a light neighbour is met in full.
        let mut s = Soil::generate(8, 8, 0.5, 3);
        let z = RootZone::build(&s, 0.1, 0.1, 0.3, 0.3);
        let got = share_uptake(&mut s, &[(z.clone(), 0.001, 0.0, 0.1), (z, 0.001, 0.0, 9.0)]);
        assert!((got[0].0 - 0.001).abs() < 1e-6 && (got[1].0 - 0.001).abs() < 1e-6);
    }

    #[test]
    fn heavy_rain_washes_more_nitrogen_out_of_the_top() {
        let sp = &crate::sim::biome::Biome::Rainforest.params().soil;
        let mut a = Soil::generate(8, 8, 0.5, 2);
        let mut b = a.clone();
        let light = vec![0.0; 64];
        let top = |s: &Soil| s.nitrogen.iter().map(|n| n[0] + n[1]).sum::<f32>();
        let n0 = top(&a);
        // The same 60 mm: three ordinary days, or one soaking day and two dry ones.
        for _ in 0..3 {
            a.step(20.0, 25.0, 0.5, &light, sp);
        }
        b.step(60.0, 25.0, 0.5, &light, sp);
        b.step(0.0, 25.0, 0.5, &light, sp);
        b.step(0.0, 25.0, 0.5, &light, sp);
        assert!(top(&b) < top(&a), "a soaking day washes more out: {n0} -> {} vs {}", top(&a), top(&b));
    }

    #[test]
    fn soil_toxin_decays_faster_in_heavy_rain() {
        let sp = &crate::sim::biome::Biome::Rainforest.params().soil;
        let mut dry = Soil::generate(8, 8, 0.5, 4);
        dry.add_toxin(20, 0.9);
        let mut wet = dry.clone();
        let light = vec![0.5; 64];
        dry.step(0.0, 25.0, 0.8, &light, sp);
        wet.step(50.0, 25.0, 0.2, &light, sp);
        assert!(dry.toxin_at(20) < 0.9 && wet.toxin_at(20) < dry.toxin_at(20), "wet {} < dry {}", wet.toxin_at(20), dry.toxin_at(20));
    }

    #[test]
    fn wood_pulse_enriches_organic_matter_and_mineralizes_nitrogen() {
        let sp = &crate::sim::biome::Biome::Rainforest.params().soil;
        let mut s = Soil::generate(8, 8, 0.5, 5);
        s.rock.fill(false);
        let (cx, cz) = s.cell_at(0.0, 0.0).unwrap();
        let center = s.idx(cx, cz);
        let mut control = s.clone();
        s.add_wood_pulse(0.0, 0.0, 10.0);
        assert!(s.organic[center] > control.organic[center] + 50.0);
        let light = vec![0.5; 64];
        for _ in 0..30 {
            s.step(4.0, 26.0, 0.5, &light, sp);
            control.step(4.0, 26.0, 0.5, &light, sp);
        }
        assert!(s.nitrogen[center][0] > control.nitrogen[center][0], "rotting trunk releases nitrogen: {} vs {}", s.nitrogen[center][0], control.nitrogen[center][0]);
    }
}
