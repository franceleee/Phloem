//! Where is my plant? A soft glowing halo on the ground under it, as wide as its leaves spread,
//! and its name above it. The halo stays at every zoom (never smaller than a few pixels' worth);
//! the name fades out once you are zoomed in close. The plants of your line (its offspring) wear
//! a smaller, fainter halo each.

use super::camera::CameraRig;
use super::palette as pal;
use super::widgets::{font, TYPE_BODY};
use super::{Layer, Phase, Sim};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

pub struct MarkerPlugin;

impl Plugin for MarkerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, (place, place_kin));
    }
}

#[derive(Component)]
struct Halo;
#[derive(Component)]
struct PlayerShadow;
#[derive(Component)]
struct Label;

#[derive(Resource)]
struct HaloMat(Handle<StandardMaterial>);

/// A small halo under one plant of your line (offspring from seed or runners).
#[derive(Component)]
struct KinHalo(usize);

/// Halos for the plants of your line, nearest first.
const KIN_MAX: usize = 48;

/// The halo is never narrower than this share of the view's height, so it shows when zoomed out.
const HALO_MIN_VIEW: f32 = 0.035;
/// Nor narrower than this (m), round a seedling.
const HALO_MIN: f32 = 0.22;

/// A flat square of side 2 on the ground, centred on the origin.
pub fn ground_quad() -> Mesh {
    let pos = vec![[-1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [1.0, 0.0, -1.0], [-1.0, 0.0, -1.0], [-1.0, 0.0, 1.0], [1.0, 0.0, 1.0]];
    let uv = vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 6])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

/// The halo's picture: a bright rim near the edge, a soft glow inside it, nothing outside.
pub fn halo_image() -> Image {
    let n = 128usize;
    let mut px = vec![255u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0, (y as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            let r = (dx * dx + dy * dy).sqrt();
            let rim = (1.0 - ((r - 0.86) / 0.07).powi(2)).max(0.0);
            let glow = if r < 0.86 { 0.06 + 0.14 * r * r } else { 0.0 };
            let a = (rim + glow).min(1.0) * if r > 0.97 { 0.0 } else { 1.0 };
            px[(y * n + x) * 4 + 3] = (a * 255.0) as u8;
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

/// Soft radial contact shadow disc under the player's plant, grounding it onto the moss floor.
fn player_shadow_image() -> Image {
    let n = 64usize;
    let mut px = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0, (y as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            let r2 = (dx * dx + dy * dy).min(1.0);
            let a = (1.0 - r2).powi(2);
            px[(y * n + x) * 4 + 3] = (a * 255.0) as u8;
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

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let tex = images.add(halo_image());
    let shadow_tex = images.add(player_shadow_image());
    let mat = materials.add(StandardMaterial {
        base_color: pal::PLAYER_HALO,
        base_color_texture: Some(tex.clone()),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        depth_bias: 60.0,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let shadow_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.12, 0.09, 0.06, 0.58),
        base_color_texture: Some(shadow_tex),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        depth_bias: 45.0,
        ..default()
    });
    let quad = meshes.add(ground_quad());
    commands.spawn((Mesh3d(quad.clone()), MeshMaterial3d(shadow_mat), Transform::default(), Visibility::Hidden, PlayerShadow, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
    commands.spawn((Mesh3d(quad.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden, Halo, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
    commands.insert_resource(HaloMat(mat));
    let kin = materials.add(StandardMaterial {
        base_color: pal::LINEAGE_HALO.with_alpha(0.55),
        base_color_texture: Some(tex),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        depth_bias: 50.0,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    for k in 0..KIN_MAX {
        commands.spawn((Mesh3d(quad.clone()), MeshMaterial3d(kin.clone()), Transform::default(), Visibility::Hidden, KinHalo(k), bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
    }
    commands.spawn((
        Node { position_type: PositionType::Absolute, ..default() },
        Text::new(""),
        font(TYPE_BODY),
        TextColor(Color::NONE),
        TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.6) },
        Visibility::Hidden,
        Label,
    ));
}

/// How far the leaves spread from the stem (m), for the halo's size.
pub fn leaf_spread(p: &crate::sim::plant::Plant) -> f32 {
    let o = p.origin;
    p.living().filter_map(|(_, ph)| ph.leaf.as_ref().map(|l| (l.pos.x - o.x).hypot(l.pos.z - o.z))).fold(0.0, f32::max)
}

#[allow(clippy::too_many_arguments)]
fn place(
    time: Res<Time<Real>>,
    sim: Res<Sim>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    mat: Option<Res<HaloMat>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cams: Query<(&Camera, &GlobalTransform, &CameraRig)>,
    mut halo: Query<(&mut Transform, &mut Visibility), (With<Halo>, Without<Label>, Without<PlayerShadow>)>,
    mut shadow: Query<(&mut Transform, &mut Visibility), (With<PlayerShadow>, Without<Label>, Without<Halo>)>,
    mut label: Query<(&mut Node, &mut Text, &mut TextColor, &mut Visibility, &ComputedNode), (With<Label>, Without<Halo>, Without<PlayerShadow>)>,
    mut spread: Local<(u64, f32)>,
    clock: Res<super::Clock>,
) {
    let Ok((cam, ct, rig)) = cams.single() else { return };
    let w = &sim.0;
    let p = &w.player;
    if spread.0 != w.version {
        *spread = (w.version, leaf_spread(p));
    }
    let show = *phase == Phase::Playing && p.alive;
    let ground = super::scene::floor_at(w, p.origin.x, p.origin.z);
    let foot = Vec3::new(p.origin.x, ground, p.origin.z);
    let t = time.elapsed_secs();
    let pulse = 0.82 + 0.18 * (t * 2.2).sin();
    if let Ok((mut tf, mut v)) = shadow.single_mut() {
        if show && *layer == Layer::Above {
            let sr = (spread.1 * 0.92).max(0.10);
            let sun = w.climate.sun_dir(clock.hour());
            let (ox, oz, sx, sz, yaw) = if let Some(d) = sun {
                let sun_y = d[1].clamp(0.12, 1.0);
                let hlen = d[0].hypot(d[2]).max(1e-4);
                let (ux, uz) = (-d[0] / hlen, -d[2] / hlen);
                let stretch = (1.0 + (1.0 - sun_y) * 1.1).clamp(1.0, 2.0);
                (ux * sr * 0.25 * (stretch - 1.0), uz * sr * 0.25 * (stretch - 1.0), sr, sr * stretch, ux.atan2(uz))
            } else {
                (0.0, 0.0, sr, sr, 0.0)
            };
            tf.translation = foot + Vec3::new(ox, 0.006, oz);
            tf.rotation = Quat::from_rotation_y(yaw);
            tf.scale = Vec3::new(sx, 1.0, sz);
            *v = Visibility::Inherited;
        } else {
            *v = Visibility::Hidden;
        }
    }
    if let Ok((mut tf, mut v)) = halo.single_mut() {
        if show {
            // Below, only round the stem, clear of the roots.
            let wide = if *layer == Layer::Above { spread.1 * 1.1 } else { 0.0 };
            let r = wide.max(HALO_MIN).max(rig.view_height * HALO_MIN_VIEW);
            tf.translation = foot + Vec3::Y * 0.012;
            tf.scale = Vec3::new(r, 1.0, r);
            *v = Visibility::Inherited;
        } else {
            *v = Visibility::Hidden;
        }
    }
    if let Some(m) = mat {
        // Softer at night: an unlit glow would otherwise be the brightest thing in a dark plot.
        let sun = w.climate.sun_dir(clock.hour()).map_or(0.0, |d| (d[1] / 0.3).clamp(0.0, 1.0));
        let a = pulse * 0.9 * (0.35 + 0.65 * sun);
        if materials.get(&m.0).is_some_and(|mm| (mm.base_color.alpha() - a).abs() > 0.01) {
            if let Some(mut mm) = materials.get_mut(&m.0) {
                mm.base_color = pal::PLAYER_HALO.with_alpha(a);
            }
        }
    }
    // The name: full strength at the starting zoom and wider; gone when zoomed in close.
    let fade = ((rig.view_height - 0.45) / 0.45).clamp(0.0, 1.0);
    let base = cam.world_to_viewport(ct, foot).ok();
    // Above: the name over the plant's top. Below: just over the stem's foot, clear of the roots.
    let top = if *layer == Layer::Above { cam.world_to_viewport(ct, foot + Vec3::Y * (p.height() + 0.02)).ok() } else { base.map(|b| b - Vec2::Y * 14.0) };
    if let Ok((mut n, mut tx, mut col, mut v, computed)) = label.single_mut() {
        match (show && fade > 0.0, top.or(base)) {
            (true, Some(at)) => {
                if tx.0 != w.player_name {
                    tx.0 = w.player_name.clone();
                }
                let wpx = computed.size().x * computed.inverse_scale_factor();
                n.left = px(at.x - wpx * 0.5);
                n.top = px(at.y - 30.0);
                col.0 = Color::srgba(0.95, 1.0, 0.92, fade);
                *v = Visibility::Inherited;
            }
            _ => *v = Visibility::Hidden,
        }
    }
}

/// The plants of your line wear a small, fainter halo, so you can find them among the neighbours.
fn place_kin(sim: Res<Sim>, phase: Res<Phase>, cams: Query<&CameraRig>, mut halos: Query<(&KinHalo, &mut Transform, &mut Visibility)>) {
    let w = &sim.0;
    let view = cams.single().map_or(1.0, |r| r.view_height);
    let p = w.player.origin;
    let mut kin: Vec<&crate::sim::rival::Rival> = if *phase == Phase::Playing { w.rivals.iter().filter(|r| r.alive && r.lineage.is_some()).collect() } else { Vec::new() };
    kin.sort_by(|a, b| (a.x - p.x).hypot(a.z - p.z).total_cmp(&(b.x - p.x).hypot(b.z - p.z)));
    for (k, mut tf, mut v) in &mut halos {
        match kin.get(k.0) {
            Some(r) => {
                let ground = super::scene::floor_at(w, r.x, r.z);
                let size = (r.crown_r * 0.9).max(0.12).max(view * HALO_MIN_VIEW * 0.5);
                tf.translation = Vec3::new(r.x, ground + 0.011, r.z);
                tf.scale = Vec3::new(size, 1.0, size);
                if *v == Visibility::Hidden {
                    *v = Visibility::Inherited;
                }
            }
            None => {
                if *v != Visibility::Hidden {
                    *v = Visibility::Hidden;
                }
            }
        }
    }
}
