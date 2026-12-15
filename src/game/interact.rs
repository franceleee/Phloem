//! Hovering and clicking things in the world: leaves, buds, rivals, and in Below the soil
//! and the neighbours' roots. Left click a node: wake / pinch its bud. Ctrl + left click: prune there.
//! Left click the soil in Below: steer the roots there (again on the same spot: stop steering).
//! What the roots then do, and what holds them back, is in steer.rs and shown in the soil's hover.

use super::below::{below_rivals, GroundCut};
use super::camera::CameraRig;
use super::ui::PointerOverUi;
use super::{Layer, Phase, Sim, Toast};
use crate::sim::plant::Bud;
use crate::sim::soil::LAYER_DEPTH;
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
    /// Below: a soil cell (x, z in the soil grid).
    SoilCell(usize, usize),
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
    cut: Res<GroundCut>,
    mut hover: ResMut<Hover>,
) {
    hover.target = HoverTarget::None;
    let Ok(window) = windows.single() else { return };
    let Some(cursor) = window.cursor_position() else { return };
    hover.cursor = cursor;
    if over_ui.0 || *phase != Phase::Playing {
        return;
    }
    let Ok((cam, ct)) = cams.single() else { return };
    if *layer == Layer::Below {
        hover.target = pick_below(&sim, cam, ct, &cut, cursor);
        return;
    }
    let mut best = (14.0f32, HoverTarget::None);
    let w = &sim.0;
    for (i, ph) in w.player.living() {
        if let Ok(v) = cam.world_to_viewport(ct, ph.top()) {
            let d = v.distance(cursor) - 2.0; // nodes win ties: they are the click targets
            if d < best.0 {
                best = (d, HoverTarget::Node(i));
            }
        }
        if let Some(l) = ph.leaf.as_ref().or(ph.dead_frond.as_ref()) {
            // Place the leaf's pick/cut handle further out along the petiole/blade so aiming
            // at a leaf stays separated from the stem/branch node.
            let handle = ph.top().lerp(l.pos, 1.25);
            if let Ok(v) = cam.world_to_viewport(ct, handle) {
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

/// Below: a neighbour's root cluster under the cursor, else the soil cell the cursor points at
/// (on the cut face, the cell seen in the cross-section).
fn pick_below(sim: &Sim, cam: &Camera, ct: &GlobalTransform, cut: &GroundCut, cursor: Vec2) -> HoverTarget {
    let w = &sim.0;
    let mut best: Option<(f32, usize)> = None;
    for i in below_rivals(w) {
        let r = &w.rivals[i];
        let depth = r.root_reach().1;
        let c = Vec3::new(r.x, w.soil.ground_height(r.x, r.z) - depth * 0.5, r.z);
        let Ok(v) = cam.world_to_viewport(ct, c) else { continue };
        // How big the cluster is on screen: half its depth.
        let reach = cam.world_to_viewport(ct, c + Vec3::Y * depth * 0.5).map(|e| e.distance(v)).unwrap_or(10.0);
        let d = v.distance(cursor);
        if d < reach.max(12.0) && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, i));
        }
    }
    if let Some((_, i)) = best {
        return HoverTarget::Rival(i);
    }
    let Ok(ray) = cam.viewport_to_world(ct, cursor) else { return HoverTarget::None };
    let soil = &w.soil;
    // The ground: hit the flat plane, then once more at the ground height found there.
    let mut hit = None;
    let mut y = 0.0;
    for _ in 0..2 {
        let Some(t) = ray.intersect_plane(Vec3::Y * y, InfinitePlane3d::new(Vec3::Y)) else { break };
        let p = ray.get_point(t);
        y = soil.ground_height(p.x, p.z);
        hit = Some(p);
    }
    // On the cut-away side the ground is gone: the cursor is on the cut face.
    if let (Some(p), Some((o, toward))) = (hit, cut.0) {
        if cut.removes(p) {
            let depth: f32 = LAYER_DEPTH.iter().sum();
            hit = ray.intersect_plane(o, InfinitePlane3d::new(toward)).map(|t| ray.get_point(t)).filter(|q| {
                let g = soil.ground_height(q.x, q.z);
                q.y <= g + 0.02 && q.y >= g - depth - 0.02
            });
        }
    }
    hit.and_then(|p| soil.cell_at(p.x, p.z)).map(|(x, z)| HoverTarget::SoilCell(x, z)).unwrap_or(HoverTarget::None)
}

fn click(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    hover: Res<Hover>,
    mut sim: ResMut<Sim>,
    mut toast: ResMut<Toast>,
    mut card: ResMut<super::neighbours::SelectedSpeciesCard>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    // Below: click the soil to steer the roots there; click the spot again to stop steering.
    if let HoverTarget::SoilCell(x, z) = hover.target {
        let w = &mut sim.0;
        if !w.player.alive {
            return;
        }
        let soil = &w.soil;
        let same = w.player.root_target.and_then(|[tx, tz]| soil.cell_at(tx, tz)) == Some((x, z));
        let (cx, cz) = soil.cell_centre(x, z);
        w.autopilot = false;
        w.set_root_target(if same { None } else { Some([cx, cz]) });
        return;
    }
    if let HoverTarget::Rival(idx) = hover.target {
        if !ctrl {
            if let Some(r) = sim.0.rivals.get(idx) {
                card.0 = if card.0 == Some(r.id) { None } else { Some(r.id) };
            }
        }
        return;
    }
    let (i, is_leaf) = match hover.target {
        HoverTarget::Node(i) => (i, false),
        HoverTarget::Leaf(i) => (i, true),
        _ => return,
    };
    let w = &mut sim.0;
    // Touching a control yourself hands the plant back to you.
    w.autopilot = false;
    if ctrl {
        if is_leaf {
            // Petiole-handle leaf prune: removes the entire leaf + petiole cleanly back to the
            // stem node, leaving the stem and its axillary bud intact (works on basal trunk leaves,
            // palm fronds, and rosettes).
            if w.player.prune_leaf(i) {
                w.version += 1;
            }
            return;
        }
        // Stem/branch prune: enforces universal last-growing-tip protection.
        let (ok, _) = w.prune_and_root_cutting(i);
        if !ok {
            toast.text = if i == 0 {
                "The seedling's base cannot be pruned.".into()
            } else {
                "Cannot prune the plant's last growing tip.".into()
            };
            toast.timer = 3.0;
        }
        return;
    }
    let state = w.player.phytomers[i].axil;
    match w.player.toggle_bud(i) {
        // The bud's colour shows what happened (gold: woken, dark red: pinched).
        Some(_) => w.version += 1,
        None => {
            toast.text = if !w.player.can_toggle_bud() {
                "Single-crown plants grow only from their top crown.".into()
            } else if state == Bud::Spent {
                "This bud has already grown into a branch.".into()
            } else {
                "Nothing to do here.".into()
            };
            toast.timer = 3.0;
        }
    }
}
