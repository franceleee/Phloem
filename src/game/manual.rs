//! Manual saves: Save as keeps the moment under a name of your own, next to the game's earlier
//! points. The history setting never removes them; only Delete on the Load screen does.
//! While the name box is open, the keyboard types into it and no other key does anything.

use super::saves::{self, CurrentGame, SaveDir};
use super::widgets::*;
use super::{Clock, Phase, Sim, Toast};
use crate::files;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;

pub struct ManualPlugin;

impl Plugin for ManualPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SaveAsUi>()
            .add_systems(PreUpdate, (open_by_keys, typing).chain().after(bevy::input::InputSystems))
            .add_systems(Update, (saveas_actions, saveas_rebuild.after(saveas_actions), saveas_looks));
    }
}

const NAME_MAX: usize = 40;

#[derive(Resource, Default)]
pub struct SaveAsUi {
    pub open: bool,
    pub name: String,
    dirty: bool,
}

#[derive(Component)]
struct SaveAsPanel;
#[derive(Component)]
struct SaveAsText;

fn open(ui: &mut SaveAsUi, sim: &Sim) {
    ui.open = true;
    ui.name = saves::point_label(sim.0.climate.day);
    ui.dirty = true;
}

/// Ctrl+Shift+S opens the box (read here, before typing swallows the keys).
fn open_by_keys(keys: Res<ButtonInput<KeyCode>>, phase: Res<Phase>, mut ui: ResMut<SaveAsUi>, sim: Res<Sim>) {
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if *phase == Phase::Playing && !ui.open && ctrl && shift && keys.just_pressed(KeyCode::KeyS) {
        open(&mut ui, &sim);
    }
}

/// While the box is open: typed text goes into the name, Enter saves, Esc cancels, and every
/// other key is hidden from the rest of the game.
fn typing(mut keys: ResMut<ButtonInput<KeyCode>>, mut input: MessageReader<KeyboardInput>, mut ui: ResMut<SaveAsUi>, mut out: MessageWriter<Pressed>, phase: Res<Phase>, mut clipboard: ResMut<bevy::clipboard::Clipboard>) {
    if !ui.open {
        input.clear();
        return;
    }
    if *phase != Phase::Playing {
        ui.open = false;
        ui.dirty = true;
        return;
    }
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    for k in input.read() {
        if k.state != ButtonState::Pressed {
            continue;
        }
        match &k.logical_key {
            Key::Backspace => {
                ui.name.pop();
            }
            Key::Enter => {
                out.write(Pressed(Action::ConfirmSaveAs));
            }
            Key::Escape => {
                out.write(Pressed(Action::CancelSaveAs));
            }
            // Ctrl+V pastes, Ctrl+C copies the name.
            key if super::copy::ctrl_letter(key, ctrl, 'v') => {
                super::copy::paste_into(&mut ui.name, NAME_MAX, &mut clipboard);
            }
            key if super::copy::ctrl_letter(key, ctrl, 'c') => {
                let _ = clipboard.set_text(ui.name.clone());
            }
            _ if ctrl => {} // the Ctrl+Shift+S that opened the box, and other shortcuts
            _ => {
                if let Some(t) = &k.text {
                    for ch in t.chars().filter(|c| !c.is_control()) {
                        if ui.name.chars().count() < NAME_MAX {
                            ui.name.push(ch);
                        }
                    }
                }
            }
        }
    }
    keys.reset_all();
}

#[allow(clippy::too_many_arguments)]
fn saveas_actions(
    mut pressed: MessageReader<Pressed>,
    phase: Res<Phase>,
    mut ui: ResMut<SaveAsUi>,
    sim: Res<Sim>,
    clock: Res<Clock>,
    dir: Res<SaveDir>,
    mut current: ResMut<CurrentGame>,
    mut toast: ResMut<Toast>,
) {
    for Pressed(a) in pressed.read() {
        match *a {
            Action::SaveAs if *phase == Phase::Playing => {
                if ui.open {
                    ui.open = false;
                    ui.dirty = true;
                } else {
                    open(&mut ui, &sim);
                }
            }
            Action::CancelSaveAs => {
                ui.open = false;
                ui.dirty = true;
            }
            Action::ConfirmSaveAs if ui.open => {
                // The game itself is saved too, so it is in Load with this save under it.
                if !saves::save_now(&dir, &mut current, &sim.0, &clock, &mut toast) {
                    if dir.0.is_none() {
                        toast.text = "Saving is off: there is no saves folder.".into();
                        toast.timer = 6.0;
                    }
                    continue; // the reason is already shown; the box stays open
                }
                let Some(game) = current.path.clone() else { continue };
                let name = if ui.name.trim().is_empty() { saves::point_label(sim.0.climate.day) } else { ui.name.trim().to_string() };
                match saves::write_manual(&game, &name, &sim.0, clock.into_day / clock.day_seconds(), current.created) {
                    Ok(_) => {
                        ui.open = false;
                        ui.dirty = true;
                        toast.text = format!("Saved as '{name}'.");
                        toast.timer = 4.0;
                    }
                    Err(e) => {
                        files::log_line(&files::anonymize(&format!("Manual save failed: {e}")));
                        toast.text = e;
                        toast.timer = 6.0;
                    }
                }
            }
            _ => {}
        }
    }
}

fn saveas_rebuild(mut commands: Commands, mut ui: ResMut<SaveAsUi>, old: Query<Entity, With<SaveAsPanel>>, time: Res<Time>, mut text: Query<&mut Text, With<SaveAsText>>) {
    if ui.dirty {
        ui.dirty = false;
        for e in &old {
            commands.entity(e).despawn();
        }
        if ui.open {
            commands
                .spawn((
                    panel_node(Node {
                        position_type: PositionType::Absolute,
                        left: px(380),
                        top: px(56),
                        width: px(520),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(px(14)),
                        row_gap: px(10),
                        ..default()
                    }),
                    GlobalZIndex(23),
                    SaveAsPanel,
                ))
                .with_children(|p| {
                    p.spawn((Text::new("Save as"), font(TYPE_TITLE), TextColor(TEXT)));
                    p.spawn((Text::new("Name"), font(TYPE_BODY), TextColor(MUTED)));
                    p.spawn((
                        Node { width: percent(100), height: px(CONTROL_HEIGHT), padding: UiRect::axes(px(8), px(0)), align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() },
                        BackgroundColor(FIELD_FILL),
                        BorderColor::all(ON_GREEN),
                        children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), TextLayout::default().with_no_wrap(), SaveAsText)],
                    ));
                    p.spawn(Node { column_gap: px(8), ..default() }).with_children(|row| {
                        row.spawn(Node { flex_grow: 1.0, ..default() });
                        row.spawn(button("Save", Action::ConfirmSaveAs, "Save\nKeeps this moment under the name above. It is never deleted for you."));
                        row.spawn(button("Cancel", Action::CancelSaveAs, "Cancel\nCloses without saving."));
                    });
                });
        }
    }
    if ui.open {
        let caret = if (time.elapsed_secs() * 2.0) as i64 % 2 == 0 { "|" } else { " " };
        if let Ok(mut t) = text.single_mut() {
            let want = format!("{}{caret}", ui.name);
            if t.0 != want {
                t.0 = want;
            }
        }
    }
}

fn saveas_looks(ui: Res<SaveAsUi>, mut q: Query<&mut Btn>) {
    for mut b in &mut q {
        if b.action == Action::SaveAs && b.on != ui.open {
            b.on = ui.open;
        }
    }
}
