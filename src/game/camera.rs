//! Isometric camera: orthographic, orbit with Q/E or right-drag, zoom with the wheel,
//! pan with WASD or middle-drag, F to refocus on your plant, Home (key or button) to glide back
//! to the starting view. In the Below layer the view follows the roots instead of the shoot.

use super::{HomeRequest, Layer, Phase, Sim};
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
    /// Gliding back to the home view.
    pub homing: bool,
    /// In the paper look the view turns in steps of 45 degrees (cut-outs read best from a few
    /// set angles, like a pop-up book): the step the camera is turning to.
    pub yaw_goal: f32,
}

/// The paper look's fixed turns.
const YAW_STEP: f32 = std::f32::consts::FRAC_PI_4;

/// The nearest fixed turn to a yaw.
fn snap_yaw(yaw: f32) -> f32 {
    (yaw / YAW_STEP).round() * YAW_STEP
}

pub const HOME_YAW: f32 = 45.0;
pub const HOME_PITCH: f32 = 32.0;
const HOME_PITCH_BELOW: f32 = 16.0;
pub const HOME_VIEW: f32 = 1.2;

/// Where the camera looks at your plant: the middle of the shoot, or of the roots.
fn plant_focus(sim: &Sim, layer: Layer) -> Vec3 {
    let p = &sim.0.player;
    match layer {
        Layer::Above => p.origin + Vec3::Y * (p.height() * 0.45).max(0.08),
        Layer::Below => p.origin - Vec3::Y * (p.root_depth() * 0.45).max(0.08),
    }
}

/// The home view: angle and zoom that fit the plant (or its roots).
fn home_view(sim: &Sim, layer: Layer) -> (f32, f32, f32) {
    let p = &sim.0.player;
    match layer {
        Layer::Above => (HOME_YAW.to_radians(), HOME_PITCH.to_radians(), HOME_VIEW.max(p.height() * 1.8)),
        Layer::Below => (HOME_YAW.to_radians(), HOME_PITCH_BELOW.to_radians(), HOME_VIEW.max(p.root_depth() * 2.6).max(p.root_radius() * 1.6)),
    }
}

const DISTANCE: f32 = 60.0;

fn spawn_camera(mut commands: Commands, sim: Res<Sim>) {
    let o = sim.0.player.origin;
    let rig = CameraRig {
        yaw: HOME_YAW.to_radians(),
        pitch: HOME_PITCH.to_radians(),
        focus: o + Vec3::Y * 0.1,
        view_height: HOME_VIEW,
        follow: true,
        homing: false,
        yaw_goal: HOME_YAW.to_radians(),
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
        // Soft contact shadows where plants meet the ground and each other, like the cut paper on
        // Franz's cards (screen-space ambient occlusion; it needs MSAA off, so SMAA smooths edges).
        Msaa::Off,
        bevy::pbr::ScreenSpaceAmbientOcclusion { quality_level: bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::High, ..default() },
        bevy::anti_alias::smaa::Smaa::default(),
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
    phase: Res<Phase>,
    layer: Res<Layer>,
    mut home: ResMut<HomeRequest>,
    ui_hover: Res<super::ui::PointerOverUi>,
    mut q: Query<(&mut CameraRig, &mut Transform, &mut Projection)>,
    paper: Res<super::paper::PaperLook>,
    gaea: Res<super::gaea::GaeaView>,
) {
    let stepped = paper.0 && gaea.rainforest && *phase != Phase::Studio;
    let Ok((mut rig, mut tf, mut proj)) = q.single_mut() else { return };
    let dt = time.delta_secs();
    if home.0 || layer.is_changed() && !layer.is_added() {
        home.0 = false;
        rig.homing = true;
        rig.follow = true;
    }
    if *phase == Phase::Choosing {
        // While the seed is chosen, the view rests on the plot; no keys move it.
        *tf = rig_transform(&rig);
        return;
    }
    let mut manual = false;
    if stepped {
        // Q and E turn one step; a right-drag turns freely and settles on the nearest step when let go.
        if keys.just_pressed(KeyCode::KeyQ) {
            rig.yaw_goal = snap_yaw(rig.yaw_goal) + YAW_STEP;
            manual = true;
        }
        if keys.just_pressed(KeyCode::KeyE) {
            rig.yaw_goal = snap_yaw(rig.yaw_goal) - YAW_STEP;
            manual = true;
        }
        if buttons.pressed(MouseButton::Right) && motion.delta != Vec2::ZERO {
            rig.yaw -= motion.delta.x * 0.006;
            rig.pitch = (rig.pitch + motion.delta.y * 0.004).clamp(18f32.to_radians(), 60f32.to_radians());
            rig.yaw_goal = rig.yaw;
            manual = true;
        }
        if buttons.just_released(MouseButton::Right) {
            rig.yaw_goal = snap_yaw(rig.yaw);
        }
        if !buttons.pressed(MouseButton::Right) && !rig.homing {
            let d = (rig.yaw_goal - rig.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            rig.yaw += d * (dt * 8.0).min(1.0);
        }
    } else {
        if keys.pressed(KeyCode::KeyQ) {
            rig.yaw += 1.4 * dt;
            manual = true;
        }
        if keys.pressed(KeyCode::KeyE) {
            rig.yaw -= 1.4 * dt;
            manual = true;
        }
        if buttons.pressed(MouseButton::Right) && motion.delta != Vec2::ZERO {
            rig.yaw -= motion.delta.x * 0.006;
            rig.pitch = (rig.pitch + motion.delta.y * 0.004).clamp(5f32.to_radians(), 75f32.to_radians());
            manual = true;
        }
        rig.yaw_goal = rig.yaw;
    }
    if !ui_hover.0 {
        let lines = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
        };
        if lines != 0.0 {
            rig.view_height = (rig.view_height * (1.0 - lines * 0.12)).clamp(0.25, 34.0);
            manual = true;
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
            manual = true;
        }
    }
    if pan != Vec3::ZERO {
        rig.follow = false;
        rig.focus += pan.normalize() * speed;
        manual = true;
    }
    if manual {
        rig.homing = false; // the player took the camera
    }
    if keys.just_pressed(KeyCode::KeyF) {
        rig.follow = true;
    }
    if rig.homing {
        let (yaw, pitch, view) = home_view(&sim, *layer);
        let k = (dt * 3.0).min(1.0);
        let dyaw = (yaw - rig.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        rig.yaw += dyaw * k;
        rig.pitch += (pitch - rig.pitch) * k;
        rig.view_height += (view - rig.view_height) * k;
        rig.yaw_goal = yaw;
        if dyaw.abs() < 0.002 && (pitch - rig.pitch).abs() < 0.002 && (view - rig.view_height).abs() < 0.005 {
            rig.homing = false;
        }
    }
    if rig.follow {
        let target = plant_focus(&sim, *layer);
        rig.focus = rig.focus.lerp(target, (dt * 2.0).min(1.0));
    }
    let lim = sim.0.half_extent();
    rig.focus.x = rig.focus.x.clamp(-lim, lim);
    rig.focus.z = rig.focus.z.clamp(-lim, lim);
    rig.focus.y = rig.focus.y.clamp(-2.0, 12.0);
    *tf = rig_transform(&rig);
    if let Projection::Orthographic(o) = proj.as_mut() {
        o.scaling_mode = ScalingMode::FixedVertical { viewport_height: rig.view_height };
    }
}
