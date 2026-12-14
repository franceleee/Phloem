//! The Neighbourhood ledger: a panel at the bottom right (Neighbours button there) listing the
//! neighbours that shade your plant most and those that take most of your soil water, each
//! with its moniker and whether its pressure is rising, steady or falling, and the trade with
//! the fungal network and the neighbour courting it.

use super::widgets::*;
use super::{Phase, Sim};
use crate::sim::moniker;
use crate::sim::World;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub struct NeighboursPlugin;

impl Plugin for NeighboursPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ledger>()
            .init_resource::<SelectedSpeciesCard>()
            .add_systems(Update, (ledger_input, ledger_panel.after(ledger_input), species_card_panel.after(ledger_input), ledger_looks));
    }
}

/// Rival id currently inspected in the clickable field-guide species card.
#[derive(Resource, Default)]
pub struct SelectedSpeciesCard(pub Option<u32>);

#[derive(Component)]
struct SpeciesCardPanel;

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

fn ledger_input(keys: Res<ButtonInput<KeyCode>>, phase: Res<Phase>, mut pressed: MessageReader<Pressed>, mut ledger: ResMut<Ledger>, mut card: ResMut<SelectedSpeciesCard>) {
    for Pressed(a) in pressed.read() {
        if *a == Action::Neighbours {
            ledger.open = !ledger.open;
        } else if *a == Action::CloseSpeciesCard || matches!(a, Action::PlayOffspring(_)) {
            card.0 = None;
        }
    }
    if *phase == Phase::Playing && keys.just_pressed(KeyCode::Escape) {
        if card.0.is_some() {
            card.0 = None;
        } else if ledger.open {
            ledger.open = false;
        }
    }
    if *phase != Phase::Playing {
        if ledger.open {
            ledger.open = false; // never left open over the seed screen
        }
        if card.0.is_some() {
            card.0 = None;
        }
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
            let text = format!("{} ({})\n{}: {:.0}% {what}, {}", w.species_title(r), r.form_name(), m.name, (row.now * 100.0).round(), row.trend.word());
            let tip = format!("{}\n{}\nAveraged over the last week; the trend compares it with the last month.", m.name, m.about);
            out.push(Line { text, head: false, tip });
        }
    }
    out.extend(fungus_lines(w));
    out.extend(lifestyle_lines(w));
    out.extend(lineage_lines(w));
    out
}

/// Carnivory, aerial dust/raindrop nitrogen, and root parasitism lines in the ledger.
fn lifestyle_lines(w: &World) -> Vec<Line> {
    let ls = &w.lifestyles;
    let active = w.player.traps || w.player.parasite || !ls.leeches.is_empty() || w.player.kind().habit == crate::sim::species::Habit::Epiphyte;
    if !active {
        return Vec::new();
    }
    let mut out = vec![Line { text: "Traps & parasites".to_string(), head: true, tip: String::new() }];
    if w.player.traps || w.player.kind().habit == crate::sim::species::Habit::Epiphyte {
        let tip = super::guide_text::tip("carnivory");
        let text = if w.player.traps {
            format!("Pitcher traps: {:.1} mg insect N today\nAerial dust & rainwash: {:.2} mg N", ls.today_insect_n * 1000.0, ls.today_aerial_n * 1000.0)
        } else {
            format!("Aerial dust & rainwash: {:.2} mg N today", ls.today_aerial_n * 1000.0)
        };
        out.push(Line { text, head: false, tip });
    }
    if w.player.parasite {
        let tip = super::guide_text::tip("parasite");
        let text = match ls.tapped_host.and_then(|id| w.rivals.iter().find(|r| r.id == id)) {
            Some(r) if ls.host_burned => format!("Tapping {} ({})\nChemical Bully sap burns your haustoria!", w.species_title(r), r.form_name()),
            Some(r) => format!("Tapping {} ({})\n+{:.0} mg sugar, +{:.1} mg N today", w.species_title(r), r.form_name(), ls.stolen_sugar * 1000.0, ls.stolen_n * 1000.0),
            None => "Haustoria searching: no rich host roots in reach.".to_string(),
        };
        out.push(Line { text, head: false, tip });
    }
    for &(lid, drain) in &ls.leeches {
        if let Some(r) = w.rivals.iter().find(|r| r.id == lid && r.alive) {
            let tip = super::guide_text::tip("parasite");
            let text = format!("Root leech: {} ({})\ndraining {:.0} mg sugar/day (steer away or raise Toxin)", w.species_title(r), r.form_name(), drain * 1000.0);
            out.push(Line { text, head: false, tip });
        }
    }
    out
}

/// The lineage section: the plants of your line growing now and the seeds in the soil.
fn lineage_lines(w: &World) -> Vec<Line> {
    let tip = super::guide_text::tip("offspring");
    let mut out = vec![Line { text: "Your lineage".to_string(), head: true, tip: String::new() }];
    let b = &w.lineage;
    let (seeded, runners, tallest, top) = w.lineage_alive();
    let in_soil = w.seed_bank.len();
    if b.shed == 0 && b.runners == 0 && in_soil == 0 && seeded + runners == 0 {
        out.push(Line { text: "No seeds or runners yet: your plant reproduces once it is old and strong enough.".to_string(), head: false, tip });
        return out;
    }
    let growing = if seeded + runners == 0 {
        "None of your line is growing now.".to_string()
    } else {
        let from_runners = if runners > 0 { format!(", {runners} from runners") } else { String::new() };
        format!("Growing: {seeded} from seed{from_runners}\ntallest {tallest:.1} m, up to generation {top}")
    };
    out.push(Line { text: growing, head: false, tip: tip.clone() });
    out.push(Line { text: format!("In the soil: {in_soil} seeds\nshed {}, sprouted {}, lost {}, died {}", b.shed, b.sprouted, b.lost, b.died), head: false, tip });
    out
}

/// The fungus section: what you pay and get today, and who courts the network.
fn fungus_lines(w: &World) -> Vec<Line> {
    let f = &w.fungus;
    let tip = super::guide_text::tip("fungus");
    let mut out = vec![Line { text: "Your fungus".to_string(), head: true, tip: String::new() }];
    if !f.met() {
        out.push(Line { text: "No fungal network has reached your roots yet.".to_string(), head: false, tip });
        return out;
    }
    let t = f.today;
    let resting = w.climate.rest() != crate::sim::biome::Rest::None;
    let text = if resting {
        "Resting: no trade until growth resumes.".to_string()
    } else if t.paid > 0.0 {
        format!("You: {:.0} mg sugar a day for {:.0} mg nitrogen", t.paid * 1000.0, t.got * 1000.0)
    } else {
        "Fungus is at 0%: you trade nothing with it.".to_string()
    };
    out.push(Line { text, head: false, tip });
    if let Some(r) = f.suitor.and_then(|id| w.rivals.iter().find(|r| r.id == id && r.alive)) {
        let m = moniker::of(&r.dna);
        let deal = if t.suitor_paid > 0.0 { format!("{:.0} mg sugar, {:.0} mg nitrogen", t.suitor_paid * 1000.0, t.suitor_got * 1000.0) } else { "courts the network too".to_string() };
        let text = format!("{} ({})\n{}: {deal}", w.species_title(r), r.form_name(), m.name);
        let tip = format!("{}\n{}\nIt feeds your fungus sugar too (today's sugar paid and nitrogen got): when you both want more than the network gathers, the better payer gets the bigger share.", m.name, m.about);
        out.push(Line { text, head: false, tip });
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
                width: px(420),
                max_height: px(440),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(10)),
                row_gap: px(4),
                ..corner
            }),
            Tip(super::guide_text::tip("neighbours")),
            LedgerPanel,
        ))
        .with_children(|outer| {
            outer.spawn(Node { align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|row| {
                row.spawn((Text::new("Neighbourhood"), font(TYPE_TITLE), TextColor(TEXT)));
                row.spawn(Node { flex_grow: 1.0, ..default() });
                row.spawn(button("Close", Action::Neighbours, "Close\nCloses the Neighbourhood ledger.\nKey: Esc"));
            });
            outer.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(6), flex_grow: 1.0, min_height: px(0), ..default() }).with_children(|wrap| {
                let area = wrap
                    .spawn(scroll_area(Node { flex_grow: 1.0, row_gap: px(4), min_height: px(0), ..default() }, false))
                    .with_children(|p| {
                        for l in &ledger.lines {
                            if l.head {
                                p.spawn((Text::new(l.text.clone()), font(TYPE_BODY), TextColor(MUTED), Node { margin: UiRect::top(px(4)), ..default() }));
                            } else if l.tip.is_empty() {
                                p.spawn((Text::new(l.text.clone()), font(TYPE_BODY), TextColor(TEXT)));
                            } else {
                                p.spawn((Node::default(), RelativeCursorPosition::default(), Tip(l.tip.clone()), children![(Text::new(l.text.clone()), font(TYPE_BODY), TextColor(TEXT))]));
                            }
                        }
                    })
                    .id();
                wrap.spawn(scroll_bar(area));
            });
        });
}

fn ledger_looks(ledger: Res<Ledger>, mut q: Query<&mut Btn>) {
    for mut b in &mut q {
        if b.action == Action::Neighbours && b.on != ledger.open {
            b.on = ledger.open;
        }
    }
}

fn species_card_panel(
    mut commands: Commands,
    phase: Res<Phase>,
    sim: Res<Sim>,
    ledger: Res<Ledger>,
    card: Res<SelectedSpeciesCard>,
    old: Query<Entity, With<SpeciesCardPanel>>,
    mut shown: Local<Option<(Option<u32>, bool, u32)>>,
) {
    let id = if *phase == Phase::Playing { card.0 } else { None };
    let key = (id, ledger.open, sim.0.climate.day);
    if *shown == Some(key) {
        return;
    }
    *shown = Some(key);
    for e in &old {
        commands.entity(e).despawn();
    }
    let Some(rid) = id else { return };
    let w = &sim.0;
    let Some(r) = w.rivals.iter().find(|r| r.id == rid && r.alive) else { return };
    let sp = w.species.get(r.species as usize);
    let flora = sp.and_then(|s| s.flora).and_then(|i| crate::sim::flora::FLORA.get(i as usize));
    let db = flora.and_then(|f| super::species_db::lookup(f.binomial));
    let m = moniker::of(&r.dna);
    let right_offset = if ledger.open { px(420) } else { px(10) };
    let bottom_offset = if ledger.open { px(10) } else { px(52) };

    let title = db.map(|d| d.binomial.to_string()).unwrap_or_else(|| w.species_title(r));
    let sub = db.map(|d| format!("{}, family {}", d.common, d.family)).unwrap_or_else(|| format!("{} ({})", r.form_name(), m.name));
    let habit_line = db.map(|d| format!("Habit: {}", d.habit.label())).unwrap_or_else(|| format!("Form: {}", r.form_name()));
    let height_line = match db {
        Some(d) => format!("Height: {:.2} m now (literature {:.1} - {:.1} m)", r.height, d.min_height_m, d.max_height_m),
        None => format!("Height: {:.2} m now", r.height),
    };
    let moniker_line = format!("Character: {} — {}", m.name, m.about);
    let note = db.map(|d| d.note).unwrap_or("Local woodland species.");

    commands
        .spawn((
            panel_node(Node {
                position_type: PositionType::Absolute,
                bottom: bottom_offset,
                right: right_offset,
                width: px(340),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(10)),
                row_gap: px(4),
                ..default()
            }),
            Tip(super::guide_text::tip("species_card")),
            SpeciesCardPanel,
        ))
        .with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Center, ..default() }).with_children(|row| {
                row.spawn((Text::new(title), font(TYPE_TITLE), TextColor(TEXT)));
                row.spawn(Node { flex_grow: 1.0, ..default() });
                row.spawn(gbutton("Close", Action::CloseSpeciesCard));
            });
            p.spawn((Text::new(sub), font(TYPE_BODY), TextColor(MUTED)));
            p.spawn((Text::new(habit_line), font(TYPE_BODY), TextColor(TEXT)));
            p.spawn((Text::new(height_line), font(TYPE_BODY), TextColor(TEXT)));
            p.spawn((Text::new(moniker_line), font(TYPE_BODY), TextColor(TEXT)));
            p.spawn((Text::new(note), font(TYPE_BODY), TextColor(MUTED)));
            if let Some(lin) = &r.lineage {
                let kind = if lin.runner { "runner" } else { "seedling" };
                p.spawn((Text::new(format!("Your lineage: generation {} ({kind})", lin.generation)), font(TYPE_BODY), TextColor(TEXT)));
                p.spawn(gbutton("Play as this plant", Action::PlayOffspring(rid)));
            }
        });
}
