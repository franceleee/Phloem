//! Light gaps. When a tall neighbour dies its crown stops shading the floor: a warm shaft of
//! sunlight leans down through the hole toward the sun and lights a pool on the floor. How bright
//! it is comes from the simulation's own light at the floor there, so the beam fades as other
//! crowns close the gap again. A gap is a race: whatever grows into it first gets the light.
//! Drawing only: nothing here changes the game.

use super::palette as pal;
use super::{Clock, Layer, Phase, Sim};
use crate::sim::world::{World, CELL, GRID};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use std::collections::HashMap;

pub struct GapsPlugin;

impl Plugin for GapsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gaps>().add_systems(Startup, setup).add_systems(Update, (track_gaps, show_gaps).chain());
    }
}

/// A neighbour at least this tall (m) leaves a gap when it dies.
pub const GAP_TALL: f32 = 3.0;
/// A gap is drawn for at most this many days.
const GAP_DAYS: u32 = 400;
/// At most this many gaps are drawn, the nearest to your plant first.
const GAP_MAX: usize = 8;
/// Below this share of open-sky light at the floor the gap counts as closed.
const GAP_SHUT: f32 = 0.22;

struct Gap {
    x: f32,
    z: f32,
    r: f32,
    h: f32,
    day: u32,
    /// Share of open-sky light on the floor there (0..1), measured once a day.
    light: f32,
    beam: Entity,
    pool: Entity,
    beam_mat: Handle<StandardMaterial>,
    pool_mat: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
pub struct Gaps {
    day: Option<u32>,
    /// Tall neighbours alive yesterday: id to (x, z, crown radius, height).
    tall: HashMap<u32, (f32, f32, f32, f32)>,
    open: Vec<Gap>,
}

#[derive(Resource)]
struct GapAssets {
    beam: Handle<Mesh>,
    pool: Handle<Mesh>,
    beam_tex: Handle<Image>,
    pool_tex: Handle<Image>,
}

fn image(n: usize, f: impl Fn(f32, f32) -> f32) -> Image {
    let mut px = vec![255u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            px[(y * n + x) * 4 + 3] = (f(u, v).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        px,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// The shaft: soft at its sides, fading out at the top and just above the floor.
fn beam_alpha(u: f32, v: f32) -> f32 {
    // v is 0 at the floor and 1 at the top.
    let side = (1.0 - (u * 2.0 - 1.0).abs()).powf(1.6);
    let up = (1.0 - v).powf(0.8) * (v / 0.08).min(1.0);
    // A few faint streaks along the shaft, like dust in sunlight.
    let streak = 0.75 + 0.25 * (u * 31.0).sin() * (u * 13.0 + 1.3).sin();
    side * up * streak
}

/// The pool: a soft round patch of light, dappled.
fn pool_alpha(u: f32, v: f32) -> f32 {
    let (dx, dy) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
    let r2 = dx * dx + dy * dy;
    if r2 >= 1.0 {
        return 0.0;
    }
    let dapple = 0.85 + 0.15 * (dx * 17.0).sin() * (dy * 19.0 + 0.7).sin();
    ((1.0 - r2) * 1.6).min(1.0).powf(1.3) * dapple
}

/// Three upright cards crossed through a vertical axis, from y = 0 to 1, each 1 wide.
fn beam_mesh() -> Mesh {
    let mut pos = Vec::new();
    let mut uv = Vec::new();
    for k in 0..3 {
        let a = k as f32 * std::f32::consts::PI / 3.0;
        let (c, s) = (a.cos() * 0.5, a.sin() * 0.5);
        let q = [[-c, 0.0, -s], [c, 0.0, s], [c, 1.0, s], [-c, 1.0, -s]];
        let t = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        for i in [0, 1, 2, 0, 2, 3] {
            pos.push(q[i]);
            uv.push(t[i]);
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(GapAssets {
        beam: meshes.add(beam_mesh()),
        pool: meshes.add(super::marker::ground_quad()),
        beam_tex: images.add(image(64, beam_alpha)),
        pool_tex: images.add(image(64, pool_alpha)),
    });
}

impl Gaps {
    /// The nearest gap that lets light through now, on the floor.
    pub fn nearest_lit(&self, w: &World) -> Option<Vec3> {
        self.open.iter().find(|g| g.light > GAP_SHUT).map(|g| Vec3::new(g.x, super::scene::floor_at(w, g.x, g.z), g.z))
    }

    /// The lit gap at a spot on the floor, if any: its floor light (0..1) and the day it opened.
    pub fn at(&self, x: f32, z: f32) -> Option<(f32, u32)> {
        self.open.iter().find(|g| g.light > GAP_SHUT && (g.x - x).hypot(g.z - z) < g.r * 1.2).map(|g| (g.light, g.day))
    }

    /// How many gaps are open and how many of them let light through.
    pub fn counts(&self) -> (usize, usize) {
        (self.open.len(), self.open.iter().filter(|g| g.light > GAP_SHUT).count())
    }
}

/// Tall neighbours alive now on the plot: id to (x, z, crown radius, height).
pub fn tall_now(w: &World) -> HashMap<u32, (f32, f32, f32, f32)> {
    let half = GRID as f32 * CELL * 0.5 - 0.5;
    w.rivals.iter().filter(|r| r.alive && r.height >= GAP_TALL && r.x.abs() < half && r.z.abs() < half).map(|r| (r.id, (r.x, r.z, r.crown_r, r.height))).collect()
}

/// Share of open-sky light reaching the floor at a spot (0..1).
pub fn floor_light(w: &World, x: f32, z: f32) -> f32 {
    let y = super::scene::floor_at(w, x, z) + 0.3;
    w.light.daily_light([x, y, z], 0.0).clamp(0.0, 1.0)
}

/// How strongly a gap's light shows (0..1), from the floor light there and its age in days.
pub fn gap_glow(light: f32, age: u32) -> f32 {
    let open = ((light - GAP_SHUT) / 0.35).clamp(0.0, 1.0);
    let fresh = (age as f32 / 3.0).min(1.0); // opens over a few days as the crown falls
    let old = (1.0 - (age as f32 - (GAP_DAYS - 60) as f32) / 60.0).clamp(0.0, 1.0);
    open * fresh * old
}

fn material(mats: &mut Assets<StandardMaterial>, tex: &Handle<Image>, bias: f32) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color: pal::GAP_SUN.with_alpha(0.0),
        base_color_texture: Some(tex.clone()),
        // Brighter than the sunlit floor around it, as a sunfleck is.
        emissive: pal::GAP_SUN.to_linear() * 1.6,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        depth_bias: bias,
        ..default()
    })
}

#[allow(clippy::too_many_arguments)]
fn track_gaps(
    mut commands: Commands,
    sim: Res<Sim>,
    assets: Option<Res<GapAssets>>,
    mut gaps: ResMut<Gaps>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let Some(assets) = assets else { return };
    let w = &sim.0;
    let day = w.climate.day;
    if gaps.day == Some(day) {
        return;
    }
    // A new game (or a load): start over.
    if gaps.day.is_some_and(|d| day < d || day > d + 30) {
        for g in gaps.open.drain(..) {
            commands.entity(g.beam).despawn();
            commands.entity(g.pool).despawn();
        }
        gaps.tall.clear();
    }
    let now = tall_now(w);
    let first = gaps.day.is_none();
    gaps.day = Some(day);
    if !first {
        let gone: Vec<(f32, f32, f32, f32)> = gaps.tall.iter().filter(|(id, _)| !now.contains_key(id) && !w.rivals.iter().any(|r| r.id == **id && r.alive)).map(|(_, v)| *v).collect();
        for (x, z, r, h) in gone {
            let beam_mat = material(&mut mats, &assets.beam_tex, 20.0);
            let pool_mat = material(&mut mats, &assets.pool_tex, 55.0);
            let beam = commands.spawn((Mesh3d(assets.beam.clone()), MeshMaterial3d(beam_mat.clone()), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver)).id();
            let pool = commands.spawn((Mesh3d(assets.pool.clone()), MeshMaterial3d(pool_mat.clone()), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver)).id();
            gaps.open.push(Gap { x, z, r: r.max(0.8), h, day, light: 0.0, beam, pool, beam_mat, pool_mat });
        }
    }
    gaps.tall = now;
    // Measure the light once a day; forget gaps that have closed or grown old.
    let mut keep = Vec::new();
    for mut g in gaps.open.drain(..) {
        g.light = floor_light(w, g.x, g.z);
        let age = day.saturating_sub(g.day);
        if age > GAP_DAYS || (age > 30 && g.light < GAP_SHUT) {
            commands.entity(g.beam).despawn();
            commands.entity(g.pool).despawn();
        } else {
            keep.push(g);
        }
    }
    // The nearest first, and no more than GAP_MAX.
    let o = w.player.origin;
    keep.sort_by(|a, b| (a.x - o.x).hypot(a.z - o.z).total_cmp(&(b.x - o.x).hypot(b.z - o.z)));
    for g in keep.drain(GAP_MAX.min(keep.len())..) {
        commands.entity(g.beam).despawn();
        commands.entity(g.pool).despawn();
    }
    gaps.open = keep;
}

/// Change a material's alpha only when it moves by a visible step: a textured material that is
/// rewritten every frame is never ready to draw.
fn set_alpha(mats: &mut Assets<StandardMaterial>, h: &Handle<StandardMaterial>, a: f32) {
    let a = (a * 40.0).round() / 40.0;
    if mats.get(h).is_some_and(|m| (m.base_color.alpha() - a).abs() > 0.01) {
        if let Some(mut m) = mats.get_mut(h) {
            m.base_color = pal::GAP_SUN.with_alpha(a);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_gaps(
    sim: Res<Sim>,
    clock: Res<Clock>,
    gaea: Res<super::gaea::GaeaView>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    gaps: Res<Gaps>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(&mut Transform, &mut Visibility)>,
) {
    let w = &sim.0;
    let c = &w.climate;
    let hour = if gaea.noon { 12.0 } else { clock.hour() };
    let sun = c.sun_dir(hour).map(Vec3::from_array).filter(|d| d.y > 0.05);
    let show = *phase == Phase::Playing && *layer == Layer::Above && sun.is_some();
    for g in &gaps.open {
        let glow = gap_glow(g.light, c.day.saturating_sub(g.day));
        let on = show && glow > 0.01;
        for e in [g.beam, g.pool] {
            if let Ok((_, mut v)) = q.get_mut(e) {
                v.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
            }
        }
        let Some(d) = sun.filter(|_| on) else { continue };
        // Bright when the sun is high and the sky clear.
        let sky = d.y.clamp(0.0, 1.0).sqrt() * (1.0 - 0.75 * c.cloud);
        let ground = super::scene::floor_at(w, g.x, g.z);
        let foot = Vec3::new(g.x, ground, g.z);
        // The shaft leans toward the sun, never flatter than about 50 degrees.
        let axis = Vec3::new(d.x, d.y.max(1.2 * d.xz().length()), d.z).normalize();
        let len = (g.h * 0.9).clamp(3.0, 12.0);
        let width = g.r * 1.2;
        if let Ok((mut tf, _)) = q.get_mut(g.beam) {
            *tf = Transform { translation: foot, rotation: Quat::from_rotation_arc(Vec3::Y, axis), scale: Vec3::new(width, len, width) };
        }
        if let Ok((mut tf, _)) = q.get_mut(g.pool) {
            // Lifted a little so the litter cut-outs on the floor do not hide it.
            *tf = Transform { translation: foot + Vec3::Y * 0.12, rotation: Quat::IDENTITY, scale: Vec3::new(g.r * 1.1, 1.0, g.r * 1.1) };
        }
        set_alpha(&mut mats, &g.beam_mat, 0.6 * glow * sky);
        set_alpha(&mut mats, &g.pool_mat, (1.2 * glow * sky).min(0.9));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::biome::Biome;

    #[test]
    fn a_fallen_tall_neighbour_leaves_a_gap_that_shows_while_lit() {
        let mut w = World::new_in(5, Biome::Woodland);
        let before = tall_now(&w);
        let Some((&id, _)) = before.iter().next() else { panic!("no tall neighbour in the test world") };
        let i = w.rivals.iter().position(|r| r.id == id).unwrap();
        w.rivals[i].alive = false;
        let after = tall_now(&w);
        assert!(!after.contains_key(&id), "a dead tree is no longer counted tall");
        // Lit gaps glow once open; shaded or very old ones do not.
        assert!(gap_glow(0.8, 10) > 0.9);
        assert!(gap_glow(0.1, 10) == 0.0, "a gap other crowns have closed is dark");
        assert!(gap_glow(0.8, 0) == 0.0, "it opens over a few days");
        assert!(gap_glow(0.8, GAP_DAYS) < 0.05, "an old gap has faded");
    }

    #[test]
    fn the_beam_and_pool_textures_fade_at_their_edges() {
        assert!(beam_alpha(0.0, 0.5) < 0.01 && beam_alpha(1.0, 0.5) < 0.01);
        assert!(beam_alpha(0.5, 1.0) < 0.01, "fades out at the top");
        assert!(beam_alpha(0.5, 0.3) > 0.3);
        assert!(pool_alpha(0.0, 0.5) == 0.0 && pool_alpha(0.5, 0.5) > 0.6);
    }
}
