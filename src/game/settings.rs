//! The Settings window: the save-history choice (for all games). Opened by the Settings
//! buttons on the seed screen and in the top bar. A choice that would delete earlier points
//! says how many first and waits for Apply.

use super::saves::{all_saves, prune, History, SaveDir};
use super::widgets::*;
use bevy::prelude::*;

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SettingsUi>().add_systems(Update, (settings_input, settings_rebuild.after(settings_input), settings_looks));
    }
}

#[derive(Resource, Default)]
pub struct SettingsUi {
    pub open: bool,
    /// A choice waiting for Apply, and how many earlier points it would remove.
    pending: Option<(History, usize)>,
    dirty: bool,
}

#[derive(Component)]
struct SettingsPanel;

/// Remove the points a setting does not keep, in every game.
fn apply(dir: &SaveDir, mode: History, dry_run: bool) -> usize {
    let Some(d) = &dir.0 else { return 0 };
    all_saves(d).iter().map(|s| prune(s, mode, dry_run)).sum()
}

fn settings_input(keys: Res<ButtonInput<KeyCode>>, mut pressed: MessageReader<Pressed>, mut ui: ResMut<SettingsUi>, mut history: ResMut<History>, dir: Res<SaveDir>) {
    for Pressed(a) in pressed.read() {
        match *a {
            Action::Settings => {
                ui.open = !ui.open;
                ui.pending = None;
                ui.dirty = true;
            }
            Action::HistoryOption(i) => {
                let mode = History::ALL[i];
                let n = apply(&dir, mode, true);
                if n == 0 {
                    *history = mode;
                    ui.pending = None;
                } else {
                    ui.pending = Some((mode, n));
                }
                ui.dirty = true;
            }
            Action::ConfirmHistory => {
                if let Some((mode, _)) = ui.pending.take() {
                    *history = mode;
                    apply(&dir, mode, false);
                }
                ui.dirty = true;
            }
            Action::CancelHistory => {
                ui.pending = None;
                ui.dirty = true;
            }
            _ => {}
        }
    }
    if ui.open && keys.just_pressed(KeyCode::Escape) {
        ui.open = false;
        ui.pending = None;
        ui.dirty = true;
    }
}

fn settings_rebuild(mut commands: Commands, mut ui: ResMut<SettingsUi>, history: Res<History>, old: Query<Entity, With<SettingsPanel>>) {
    if !ui.dirty {
        return;
    }
    ui.dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    if !ui.open {
        return;
    }
    let shown = ui.pending.map(|p| p.0).unwrap_or(*history);
    commands
        .spawn((
            panel_node(Node {
                position_type: PositionType::Absolute,
                left: px(380),
                top: px(56),
                width: px(560),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(14)),
                row_gap: px(10),
                ..default()
            }),
            GlobalZIndex(21),
            SettingsPanel,
        ))
        .with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Center, ..default() }).with_children(|row| {
                row.spawn((Text::new("Settings"), font(TYPE_TITLE), TextColor(TEXT)));
                row.spawn(Node { flex_grow: 1.0, ..default() });
                row.spawn(button("Close", Action::Settings, "Close\nCloses the settings.\nKey: Esc"));
            });
            p.spawn((Text::new("Save history"), font(TYPE_BODY), TextColor(MUTED)));
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|list| {
                for (i, h) in History::ALL.iter().enumerate() {
                    list.spawn((Node { width: percent(100), ..default() }, children![button(h.label(), Action::HistoryOption(i), format!("{}\n{}", h.label(), h.describe()))]));
                }
            });
            p.spawn((Text::new(shown.describe()), font(TYPE_BODY), TextColor(TEXT)));
            if let Some((mode, n)) = ui.pending {
                let what = if n == 1 { "1 earlier point".to_string() } else { format!("{n} earlier points") };
                p.spawn((Text::new(format!("{} keeps fewer points: {what} in your games would be deleted.", mode.label())), font(TYPE_BODY), TextColor(Color::srgb(0.95, 0.75, 0.45))));
                p.spawn(Node { column_gap: px(8), ..default() }).with_children(|row| {
                    row.spawn(button("Apply", Action::ConfirmHistory, format!("Apply\nSwitches to {} and deletes {what}.", mode.label())));
                    row.spawn(button("Cancel", Action::CancelHistory, "Cancel\nKeeps the current setting and every point."));
                });
            }
        });
}

fn settings_looks(ui: Res<SettingsUi>, history: Res<History>, mut q: Query<&mut Btn>) {
    let shown = ui.pending.map(|p| p.0).unwrap_or(*history);
    for mut b in &mut q {
        let on = match b.action {
            Action::HistoryOption(i) => History::ALL[i] == shown,
            Action::Settings => ui.open,
            _ => continue,
        };
        if b.on != on {
            b.on = on;
        }
    }
}
