//! The Neighbourhood ledger: a panel at the bottom right (Neighbours button there) listing the
//! neighbours that shade your plant most and those that take most of your soil water, each
//! with its moniker and whether its pressure is rising, steady or falling.

use super::widgets::*;
use super::{Phase, Sim};
use crate::sim::moniker;
use crate::sim::rival::species_name;
use crate::sim::World;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub struct NeighboursPlugin;

impl Plugin for NeighboursPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ledger>().add_systems(Update, (ledger_input, ledger_panel.after(ledger_input), ledger_looks));
    }
}

/// Whether the ledger is open, and the lines it shows now (rebuilt only when they change).
#[derive(Resource, Default)]
pub struct Ledger {
    pub open: bool,
    lines: Vec<Line>,
    /// What is on screen: nothing (seed screen), the Neighbours button, or the open ledger.
    shown: Shown,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Shown {
    #[default]
    Nothing,
    Button,
    Ledger,
}

#[derive(Clone, PartialEq)]
struct Line {
    text: String,
    head: bool,
    tip: String,
}

#[derive(Component)]
struct LedgerPanel;

fn ledger_input(phase: Res<Phase>, mut pressed: MessageReader<Pressed>, mut ledger: ResMut<Ledger>) {
    for Pressed(a) in pressed.read() {
        if *a == Action::Neighbours {
            ledger.open = !ledger.open;
        }
    }
    if *phase != Phase::Playing && ledger.open {
        ledger.open = false; // never left open over the seed screen
    }
}

/// The ledger's lines for this world.
fn lines(w: &World) -> Vec<Line> {
    let mut out = Vec::new();
    for (roots, title, none, what) in [
        (false, "Shading you", "Nobody shades your plant.", "of your light"),
        (true, "Drinking your water", "Nobody drinks from your roots' soil.", "of your water"),
    ] {
        out.push(Line { text: title.to_string(), head: true, tip: String::new() });
        let rows = w.ledger(roots);
        if rows.is_empty() {
            out.push(Line { text: none.to_string(), head: false, tip: String::new() });
        }
        for row in rows {
            let Some(r) = w.rivals.iter().find(|r| r.id == row.id) else { continue };
            let m = moniker::of(&r.dna);
            let text = format!("{}, {}\n{}: {:.0}% {what}, {}", species_name(&r.dna), r.form_name(), m.name, (row.now * 100.0).round(), row.trend.word());
            let tip = format!("{}\n{}\nAveraged over the last week; the trend compares it with the last month.", m.name, m.about);
            out.push(Line { text, head: false, tip });
        }
    }
    out
}

fn ledger_panel(mut commands: Commands, sim: Res<Sim>, phase: Res<Phase>, mut ledger: ResMut<Ledger>, old: Query<Entity, With<LedgerPanel>>) {
    let shown = match (*phase == Phase::Playing, ledger.open) {
        (false, _) => Shown::Nothing,
        (true, false) => Shown::Button,
        (true, true) => Shown::Ledger,
    };
    let now = if shown == Shown::Ledger { lines(&sim.0) } else { Vec::new() };
    if shown == ledger.shown && now == ledger.lines {
        return;
    }
    ledger.shown = shown;
    ledger.lines = now;
    for e in &old {
        commands.entity(e).despawn();
    }
    if shown == Shown::Nothing {
        return;
    }
    let corner = Node { position_type: PositionType::Absolute, bottom: px(10), right: px(10), ..default() };
    if shown == Shown::Button {
        commands.spawn((corner, Panel, RelativeCursorPosition::default(), LedgerPanel, children![gbutton("Neighbours", Action::Neighbours)]));
        return;
    }
    commands
        .spawn((
            panel_node(Node {
                width: px(370),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(10)),
                row_gap: px(4),
                ..corner
            }),
            Tip(super::guide_text::tip("neighbours")),
            LedgerPanel,
        ))
        .with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Center, ..default() }).with_children(|row| {
                row.spawn((Text::new("Neighbourhood"), font(TYPE_TITLE), TextColor(TEXT)));
                row.spawn(Node { flex_grow: 1.0, ..default() });
                row.spawn(button("Close", Action::Neighbours, "Close\nCloses the Neighbourhood ledger."));
            });
            for l in &ledger.lines {
                if l.head {
                    p.spawn((Text::new(l.text.clone()), font(TYPE_BODY), TextColor(MUTED), Node { margin: UiRect::top(px(4)), ..default() }));
                } else if l.tip.is_empty() {
                    p.spawn((Text::new(l.text.clone()), font(TYPE_BODY), TextColor(TEXT)));
                } else {
                    p.spawn((Node::default(), RelativeCursorPosition::default(), Tip(l.tip.clone()), children![(Text::new(l.text.clone()), font(TYPE_BODY), TextColor(TEXT))]));
                }
            }
        });
}

fn ledger_looks(ledger: Res<Ledger>, mut q: Query<&mut Btn>) {
    for mut b in &mut q {
        if b.action == Action::Neighbours && b.on != ledger.open {
            b.on = ledger.open;
        }
    }
}
