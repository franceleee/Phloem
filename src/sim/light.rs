//! Light: a voxel grid of leaf area density shared by every plant.
//!
//! Each day all plants write their leaves into the grid, then every leaf (and every rival crown)
//! asks how much sunlight reaches it. Light fades through foliage by the Beer-Lambert law:
//! transmitted = exp(-k * leaf area crossed). Taller plants shade shorter ones, and the sun's
//! angle through the day decides where the shadows fall.

pub const EXTINCTION_K: f32 = 0.5;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct LightField {
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub cell: f32,
    pub dy: f32,
    /// Leaf area density, m2 of leaf per m3.
    pub lad: Vec<f32>,
    /// Sun directions for today and their weights (sum of weights = 1 - DIFFUSE).
    pub sun: Vec<([f32; 3], f32)>,
}

const DIFFUSE: f32 = 0.25;

impl LightField {
    pub fn new(nx: usize, nz: usize, cell: f32, ny: usize, dy: f32) -> Self {
        Self { nx, ny, nz, cell, dy, lad: vec![0.0; nx * ny * nz], sun: vec![([0.0, 1.0, 0.0], 1.0 - DIFFUSE)] }
    }

    pub fn clear(&mut self) {
        self.lad.iter_mut().for_each(|v| *v = 0.0);
    }

    pub fn top(&self) -> f32 {
        self.ny as f32 * self.dy
    }

    fn voxel(&self, x: f32, y: f32, z: f32) -> Option<usize> {
        let hx = self.nx as f32 * self.cell * 0.5;
        let hz = self.nz as f32 * self.cell * 0.5;
        let ix = ((x + hx) / self.cell).floor();
        let iz = ((z + hz) / self.cell).floor();
        let iy = (y / self.dy).floor();
        if ix < 0.0 || iz < 0.0 || iy < 0.0 || ix >= self.nx as f32 || iz >= self.nz as f32 || iy >= self.ny as f32 {
            return None;
        }
        Some((iy as usize * self.nz + iz as usize) * self.nx + ix as usize)
    }

    fn voxel_volume(&self) -> f32 {
        self.cell * self.cell * self.dy
    }

    /// Add one leaf (area m2) at a point.
    pub fn deposit_point(&mut self, p: [f32; 3], area: f32) {
        if let Some(i) = self.voxel(p[0], p[1].max(0.0), p[2]) {
            self.lad[i] += area / self.voxel_volume();
        }
    }

    /// Add a crown: leaf area spread through a cylinder.
    pub fn deposit_crown(&mut self, cx: f32, cz: f32, radius: f32, bottom: f32, top: f32, area: f32) {
        let r = radius.max(self.cell * 0.3);
        let y0 = bottom.max(0.0);
        let y1 = top.max(y0 + self.dy * 0.5);
        let mut cells = Vec::new();
        let steps = ((r * 2.0) / self.cell).ceil().max(1.0) as i32;
        for a in 0..=steps {
            for b in 0..=steps {
                let x = cx - r + (a as f32 + 0.0) * (2.0 * r / steps as f32);
                let z = cz - r + (b as f32 + 0.0) * (2.0 * r / steps as f32);
                if (x - cx).powi(2) + (z - cz).powi(2) <= r * r + 1e-4 {
                    cells.push((x, z));
                }
            }
        }
        if cells.is_empty() {
            cells.push((cx, cz));
        }
        let layers = (((y1 - y0) / self.dy).ceil().max(1.0)) as usize;
        let per = area / (cells.len() * layers) as f32;
        for &(x, z) in &cells {
            for l in 0..layers {
                let y = y0 + (l as f32 + 0.5) * self.dy;
                self.deposit_point([x, y, z], per);
            }
        }
    }

    /// Fraction of light arriving along a direction (pointing toward the light), 0..1.
    pub fn transmittance(&self, p: [f32; 3], dir: [f32; 3], skip: f32) -> f32 {
        let step = self.dy.min(self.cell) * 0.9;
        let mut t = skip.max(step * 0.5);
        let mut sum = 0.0;
        let top = self.top();
        loop {
            let x = p[0] + dir[0] * t;
            let y = p[1] + dir[1] * t;
            let z = p[2] + dir[2] * t;
            if y >= top {
                break;
            }
            match self.voxel(x, y, z) {
                Some(i) => sum += self.lad[i] * step,
                None => break,
            }
            t += step;
            if t > 200.0 {
                break;
            }
        }
        (-EXTINCTION_K * sum).exp()
    }

    /// Daily light at a point as a fraction of open sky (direct sun through the day + diffuse sky).
    pub fn daily_light(&self, p: [f32; 3], skip: f32) -> f32 {
        let mut l = DIFFUSE * self.transmittance(p, [0.0, 1.0, 0.0], skip);
        for (d, w) in &self.sun {
            l += w * self.transmittance(p, *d, skip);
        }
        l
    }

    /// Set today's sun path from a list of (direction, weight) samples.
    pub fn set_sun(&mut self, samples: Vec<([f32; 3], f32)>) {
        let total: f32 = samples.iter().map(|s| s.1).sum();
        if total <= 0.0 {
            self.sun = vec![([0.0, 1.0, 0.0], 1.0 - DIFFUSE)];
            return;
        }
        self.sun = samples.into_iter().map(|(d, w)| (d, w / total * (1.0 - DIFFUSE))).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_sky_is_full_light() {
        let f = LightField::new(10, 10, 0.5, 20, 0.25);
        assert!((f.daily_light([0.0, 0.1, 0.0], 0.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn canopy_above_shades_below() {
        let mut f = LightField::new(10, 10, 0.5, 20, 0.25);
        f.deposit_crown(0.0, 0.0, 1.0, 2.0, 3.0, 6.0);
        let under = f.daily_light([0.0, 0.5, 0.0], 0.0);
        let beside = f.daily_light([2.2, 0.5, 2.2], 0.0);
        assert!(under < 0.6, "under {under}");
        assert!(beside > under);
    }
}
