//! Isometric camera: orthographic, orbit with Q/E or right-drag, zoom with the wheel,
//! pan with WASD or middle-drag, F to refocus on your plant.

use super::Sim;
use bevy::camera::ScalingMode;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera).add_systems(Update, control_camera);
    }
}

#[derive(Component)]
pub struct CameraRig {
    pub yaw: f32,
    pub pitch: f32,
    pub focus: Vec3,
    /// Height of the view in world units (orthographic zoom).
    pub view_height: f32,
    pub follow: bool,
}

const DISTANCE: f32 = 60.0;

fn spawn_camera(mut commands: Commands, sim: Res<Sim>) {
    let o = sim.0.player.origin;
    let rig = CameraRig {
        yaw: 45f32.to_radians(),
        pitch: 32f32.to_radians(),
        focus: o + Vec3::Y * 0.1,
        view_height: 1.2,
        follow: true,
    };
    let t = rig_transform(&rig);
    commands.spawn((
        Camera3d::default(),
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: rig.view_height },
            near: 0.0,
            far: 200.0,
            ..OrthographicProjection::default_3d()
        }),
        t,
        rig,
    ));
}

fn rig_transform(rig: &CameraRig) -> Transform {
    let dir = Vec3::new(rig.pitch.cos() * rig.yaw.sin(), rig.pitch.sin(), rig.pitch.cos() * rig.yaw.cos());
    Transform::from_translation(rig.focus + dir * DISTANCE).looking_at(rig.focus, Vec3::Y)
}

fn control_camera(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    sim: Res<Sim>,
    ui_hover: Res<super::ui::PointerOverUi>,
    mut q: Query<(&mut CameraRig, &mut Transform, &mut Projection)>,
) {
    let Ok((mut rig, mut tf, mut proj)) = q.single_mut() else { return };
    let dt = time.delta_secs();
    if keys.pressed(KeyCode::KeyQ) {
        rig.yaw += 1.4 * dt;
    }
    if keys.pressed(KeyCode::KeyE) {
        rig.yaw -= 1.4 * dt;
    }
    if buttons.pressed(MouseButton::Right) {
        rig.yaw -= motion.delta.x * 0.006;
        rig.pitch = (rig.pitch + motion.delta.y * 0.004).clamp(10f32.to_radians(), 75f32.to_radians());
    }
    if !ui_hover.0 {
        let lines = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
        };
        if lines != 0.0 {
            rig.view_height = (rig.view_height * (1.0 - lines * 0.12)).clamp(0.25, 34.0);
        }
    }
    // Pan in the ground plane, relative to the view.
    let fwd = Vec3::new(-rig.yaw.sin(), 0.0, -rig.yaw.cos());
    let right = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
    let speed = rig.view_height * 0.8 * dt;
    let mut pan = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        pan += fwd;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        pan -= fwd;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        pan += right;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        pan -= right;
    }
    if buttons.pressed(MouseButton::Middle) {
        let px = rig.view_height / 700.0;
        let drag = (-right * motion.delta.x + fwd * motion.delta.y) * px;
        if drag != Vec3::ZERO {
            rig.follow = false;
            rig.focus += drag;
        }
    }
    if pan != Vec3::ZERO {
        rig.follow = false;
        rig.focus += pan.normalize() * speed;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        rig.follow = true;
    }
    if rig.follow {
        let p = &sim.0.player;
        let target = p.origin + Vec3::Y * (p.height() * 0.45).max(0.08);
        rig.focus = rig.focus.lerp(target, (dt * 2.0).min(1.0));
    }
    let lim = sim.0.half_extent();
    rig.focus.x = rig.focus.x.clamp(-lim, lim);
    rig.focus.z = rig.focus.z.clamp(-lim, lim);
    rig.focus.y = rig.focus.y.clamp(-1.0, 12.0);
    *tf = rig_transform(&rig);
    if let Projection::Orthographic(o) = proj.as_mut() {
        o.scaling_mode = ScalingMode::FixedVertical { viewport_height: rig.view_height };
    }
}
