//! Where is my plant? A soft ring on the ground around it and its name above it. Both keep the
//! same size on screen at any zoom, and fade out once you are zoomed in close.

use super::camera::CameraRig;
use super::widgets::{font, TYPE_BODY};
use super::{Layer, Phase, Sim};
use bevy::prelude::*;

pub struct MarkerPlugin;

impl Plugin for MarkerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, place);
    }
}

#[derive(Component)]
struct Ring;
#[derive(Component)]
struct Label;

const RING_W: f32 = 74.0;
const RING_H: f32 = 34.0;
const RING_GREEN: (f32, f32, f32) = (0.55, 0.95, 0.55);

fn spawn(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: px(RING_W),
            height: px(RING_H),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(percent(50)),
            ..default()
        },
        BorderColor::all(Color::NONE),
        Visibility::Hidden,
        Ring,
    ));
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

#[allow(clippy::type_complexity)]
fn place(
    time: Res<Time>,
    sim: Res<Sim>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    cams: Query<(&Camera, &GlobalTransform, &CameraRig)>,
    mut ring: Query<(&mut Node, &mut BorderColor, &mut Visibility), (With<Ring>, Without<Label>)>,
    mut label: Query<(&mut Node, &mut Text, &mut TextColor, &mut Visibility, &ComputedNode), (With<Label>, Without<Ring>)>,
) {
    let Ok((cam, ct, rig)) = cams.single() else { return };
    let p = &sim.0.player;
    // Full strength at the starting zoom and wider; gone when zoomed in close.
    let fade = ((rig.view_height - 0.45) / 0.45).clamp(0.0, 1.0);
    let show = *phase == Phase::Playing && fade > 0.0 && p.alive;
    let base = cam.world_to_viewport(ct, p.origin).ok();
    // Above: the name over the plant's top. Below: just over the ring, clear of the roots.
    let top = if *layer == Layer::Above { cam.world_to_viewport(ct, p.origin + Vec3::Y * (p.height() + 0.02)).ok() } else { base.map(|b| b - Vec2::Y * 14.0) };
    let pulse = 0.75 + 0.25 * (time.elapsed_secs() * 2.2).sin();
    let (r, g, b) = RING_GREEN;
    if let Ok((mut n, mut edge, mut v)) = ring.single_mut() {
        match (show, base) {
            (true, Some(at)) => {
                n.left = px(at.x - RING_W * 0.5);
                n.top = px(at.y - RING_H * 0.5);
                *edge = BorderColor::all(Color::srgba(r, g, b, fade * pulse));
                *v = Visibility::Inherited;
            }
            _ => *v = Visibility::Hidden,
        }
    }
    if let Ok((mut n, mut t, mut col, mut v, computed)) = label.single_mut() {
        match (show, top.or(base)) {
            (true, Some(at)) => {
                if t.0 != sim.0.player_name {
                    t.0 = sim.0.player_name.clone();
                }
                let w = computed.size().x * computed.inverse_scale_factor();
                n.left = px(at.x - w * 0.5);
                n.top = px(at.y - 30.0);
                col.0 = Color::srgba(0.95, 1.0, 0.92, fade);
                *v = Visibility::Inherited;
            }
            _ => *v = Visibility::Hidden,
        }
    }
}
