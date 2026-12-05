//! Hovering and clicking things in the world: leaves, buds, rivals.
//! Left click a node: wake / pinch its bud. Ctrl + left click: prune there.

use super::camera::CameraRig;
use super::ui::PointerOverUi;
use super::{Layer, Phase, Sim, Toast};
use crate::sim::plant::Bud;
use bevy::prelude::*;

pub struct InteractPlugin;

impl Plugin for InteractPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hover>().add_systems(Update, (pick, click.after(pick)));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum HoverTarget {
    #[default]
    None,
    Leaf(usize),
    Node(usize),
    Rival(usize),
}

#[derive(Resource, Default)]
pub struct Hover {
    pub target: HoverTarget,
    pub cursor: Vec2,
}

fn pick(
    sim: Res<Sim>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<CameraRig>>,
    over_ui: Res<PointerOverUi>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    mut hover: ResMut<Hover>,
) {
    hover.target = HoverTarget::None;
    let Ok(window) = windows.single() else { return };
    let Some(cursor) = window.cursor_position() else { return };
    hover.cursor = cursor;
    if over_ui.0 || *phase != Phase::Playing || *layer == Layer::Below {
        return;
    }
    let Ok((cam, ct)) = cams.single() else { return };
    let mut best = (14.0f32, HoverTarget::None);
    let w = &sim.0;
    for (i, ph) in w.player.living() {
        if let Ok(v) = cam.world_to_viewport(ct, ph.top()) {
            let d = v.distance(cursor) - 2.0; // nodes win ties: they are the click targets
            if d < best.0 {
                best = (d, HoverTarget::Node(i));
            }
        }
        if let Some(l) = &ph.leaf {
            if let Ok(v) = cam.world_to_viewport(ct, l.pos) {
                let d = v.distance(cursor);
                if d < best.0 {
                    best = (d, HoverTarget::Leaf(i));
                }
            }
        }
    }
    if best.1 == HoverTarget::None {
        for (i, r) in w.rivals.iter().enumerate().filter(|(_, r)| r.alive) {
            let g = w.soil.ground_height(r.x, r.z);
            let c = Vec3::new(r.x, g + r.height - r.crown_depth() * 0.5, r.z);
            if let Ok(v) = cam.world_to_viewport(ct, c) {
                // Crown size on screen.
                let edge = cam.world_to_viewport(ct, c + Vec3::Y * r.crown_depth() * 0.5).map(|e| e.distance(v)).unwrap_or(10.0);
                let d = v.distance(cursor) - edge.max(6.0);
                if d < best.0 - 10.0 {
                    best = (d + 10.0, HoverTarget::Rival(i));
                }
            }
        }
    }
    hover.target = best.1;
}

fn click(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    hover: Res<Hover>,
    mut sim: ResMut<Sim>,
    mut toast: ResMut<Toast>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let i = match hover.target {
        HoverTarget::Node(i) | HoverTarget::Leaf(i) => i,
        _ => return,
    };
    let w = &mut sim.0;
    // Touching a control yourself hands the plant back to you.
    w.autopilot = false;
    if ctrl {
        // Only what could not be done gets a message; the plant itself shows the cut.
        if w.player.prune(i) {
            w.version += 1;
        } else {
            toast.text = "The seedling's base cannot be pruned.".into();
            toast.timer = 3.0;
        }
        return;
    }
    let state = w.player.phytomers[i].axil;
    match w.player.toggle_bud(i) {
        // The bud's colour shows what happened (gold: woken, dark red: pinched).
        Some(_) => w.version += 1,
        None => {
            toast.text = if state == Bud::Spent { "This bud has already grown into a branch.".into() } else { "Nothing to do here.".into() };
            toast.timer = 3.0;
        }
    }
}
