//! Gaea mode: a developer panel to switch the game's systems on and off and nudge things while
//! testing. Gaea button in the top bar or F2. Nothing here is saved and every switch starts on,
//! except Rainforest: it changes the game's biome, which is saved with the game.

use super::scene::ramp;
use super::widgets::*;
use super::{DayTicked, Phase, Sim};
use crate::sim::biome::Biome;
use crate::sim::events::HazardKind;
use super::bloom_split::{BloomMode, SplitJob, SplitParams, PARAMS};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub struct GaeaPlugin;

impl Plugin for GaeaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GaeaView>().add_systems(Update, (gaea_input, follow_biome.after(gaea_input), gaea_rebuild.after(gaea_input), gaea_looks, light_grid, bloom_progress));
    }
}

/// Gaea's view switches, and whether its panel is open.
#[derive(Resource, Default)]
pub struct GaeaView {
    pub open: bool,
    /// The sun stays at noon.
    pub noon: bool,
    /// Draw the shared light grid: every cell holding leaves, coloured by its light.
    pub light_grid: bool,
    /// The world is drawn with the rainforest assets. Follows the game's biome (`follow_biome`).
    pub rainforest: bool,
    dirty: bool,
    grid: Vec<(Vec3, f32)>,
    grid_stale: bool,
}

#[derive(Component)]
struct GaeaPanel;

/// The line saying how far the card split has got.
#[derive(Component)]
struct BloomProgress;

pub const EVENTS: [(HazardKind, &str); 10] = [
    (HazardKind::DrySpell, "Dry spell"),
    (HazardKind::HeatWave, "Heat wave"),
    (HazardKind::LateFrost, "Late frost"),
    (HazardKind::Storm, "Storm"),
    (HazardKind::Aphids, "Aphids"),
    (HazardKind::SoakingRain, "Soaking rain"),
    (HazardKind::LateRains, "Late rains"),
    (HazardKind::EarlyRains, "Early rains"),
    (HazardKind::Grazers, "Snails"),
    (HazardKind::Caterpillars, "Caterpillars"),
];

/// Switch names and tooltips, by index (GaeaToggle).
const SWITCHES: [(&str, &str); 8] = [
    ("Weather events", "Dry spells, heat waves, late frosts, storms and soaking rain. Off: none are forecast, and a running one ends."),
    ("Pests", "Aphids, snails and caterpillars. Off: none come, and a running visit ends."),
    ("Rivals", "The other plants grow, compete, seed and die. Off: they stand still as they are."),
    ("Seasons", "The calendar moves through the year. Off: the day of the year stays where it is (weather and sun stay seasonal)."),
    ("Always noon", "The sun stays at noon, for looking at things. The simulation is not changed."),
    ("Light grid", "Draws the shared light grid: each cell holding leaves, dark purple for deep shade to yellow for full sun."),
    ("Rainforest", "Turns this game into a rainforest game: from tomorrow the climate (warm, a wet and a dry season), the events and how the soil weathers are the rainforest's, and it is drawn with the rainforest art. The plants and soil layers already there stay. Off: back to the woodland. Saved with the game."),
    ("Paper look", "Rainforest only, a prototype: the neighbouring plants are paper cut-outs from the botanical cards, each species growing through its own life stages, and your plant wears its own species' leaf and bark. Off: the 3D plants."),
];

fn switch(sim: &Sim, view: &GaeaView, paper: &super::paper::PaperLook, i: usize) -> bool {
    let g = &sim.0.gaea;
    match i {
        0 => g.weather_events,
        1 => g.pests,
        2 => g.rivals,
        3 => g.seasons,
        4 => view.noon,
        5 => view.light_grid,
        7 => paper.0,
        _ => sim.0.biome() == Biome::Rainforest,
    }
}

/// The rainforest look follows the game's biome (a new game, a loaded game, or the Gaea switch).
fn follow_biome(sim: Res<Sim>, mut view: ResMut<GaeaView>) {
    let rf = sim.0.biome() == Biome::Rainforest;
    if view.rainforest != rf {
        view.rainforest = rf;
    }
}

#[allow(clippy::too_many_arguments)]
fn gaea_input(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<Phase>,
    mut pressed: MessageReader<Pressed>,
    mut view: ResMut<GaeaView>,
    mut sim: ResMut<Sim>,
    mut paper: ResMut<super::paper::PaperLook>,
    mut split: ResMut<SplitParams>,
    mut mode: ResMut<BloomMode>,
    mut job: ResMut<SplitJob>,
) {
    let mut toggle = *phase == Phase::Playing && keys.just_pressed(KeyCode::F2);
    for Pressed(a) in pressed.read() {
        match *a {
            Action::Gaea => toggle = !toggle,
            Action::GaeaToggle(i) => {
                let g = &mut sim.0.gaea;
                match i {
                    0 => g.weather_events = !g.weather_events,
                    1 => g.pests = !g.pests,
                    2 => g.rivals = !g.rivals,
                    3 => g.seasons = !g.seasons,
                    4 => view.noon = !view.noon,
                    5 => {
                        view.light_grid = !view.light_grid;
                        view.grid_stale = true;
                    }
                    7 => {
                        paper.0 = !paper.0;
                        view.dirty = true;
                    }
                    _ => {
                        let to = if sim.0.biome() == Biome::Rainforest { Biome::Woodland } else { Biome::Rainforest };
                        sim.0.set_biome(to);
                    }
                }
            }
            Action::GaeaFill(i) => match i {
                0 => sim.0.gaea_fill_water(),
                1 => sim.0.gaea_fill_sugar(),
                _ => sim.0.gaea_fill_nitrogen(),
            },
            Action::GaeaGrow(days) => sim.0.gaea_grow_days(days),
            Action::GaeaEvent(i) => sim.0.gaea_event(EVENTS[i].0),
            Action::GaeaBloomMode => {
                *mode = mode.next();
                view.dirty = true;
            }
            Action::GaeaBloomParam(i, up) => {
                let step = PARAMS[i].2;
                let v = split.get(i) + if up { step } else { -step };
                split.set(i, (v / step).round() * step);
                view.dirty = true;
            }
            Action::GaeaBloomDefaults => {
                *split = SplitParams::default();
                view.dirty = true;
            }
            Action::GaeaBloomSave => job.save = true,
            _ => {}
        }
    }
    if *phase != Phase::Playing && view.open {
        toggle = true; // never left open over the seed screen
    }
    if view.open && keys.just_pressed(KeyCode::Escape) {
        toggle = true;
    }
    if toggle {
        view.open = !view.open;
        view.dirty = true;
    }
}

fn gaea_rebuild(mut commands: Commands, mut view: ResMut<GaeaView>, old: Query<Entity, With<GaeaPanel>>, split: Res<SplitParams>, mode: Res<BloomMode>) {
    if !view.dirty {
        return;
    }
    view.dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    if !view.open {
        return;
    }
    let section = |p: &mut ChildSpawnerCommands, title: &str| {
        p.spawn((Text::new(title.to_string()), font(TYPE_BODY), TextColor(MUTED)));
    };
    commands
        .spawn((
            panel_node(Node {
                position_type: PositionType::Absolute,
                left: px(380),
                top: px(56),
                width: px(660),
                max_height: percent(82),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(14)),
                row_gap: px(10),
                ..default()
            }),
            GlobalZIndex(22),
            GaeaPanel,
        ))
        .with_children(|outer| {
            outer.spawn(Node { align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|row| {
                row.spawn((Text::new("Gaea mode"), font(TYPE_TITLE), TextColor(TEXT)));
                row.spawn(Node { flex_grow: 1.0, ..default() });
                row.spawn(button("Close", Action::Gaea, "Close\nCloses Gaea mode. The switches stay as they are.\nKey: Esc"));
            });
            outer.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(6), flex_grow: 1.0, min_height: px(0), ..default() }).with_children(|wrap| {
                let area = wrap
                    .spawn(scroll_area(Node { flex_grow: 1.0, row_gap: px(10), min_height: px(0), ..default() }, false))
                    .with_children(|p| {
                        section(p, "Switches");
                        p.spawn(Node { column_gap: px(6), row_gap: px(6), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
                            for (i, (name, tip)) in SWITCHES.iter().enumerate() {
                                row.spawn(button(*name, Action::GaeaToggle(i), format!("{name}\n{tip}\nGreen: on.")));
                            }
                        });
                        section(p, "Your plant");
                        p.spawn(Node { column_gap: px(6), row_gap: px(6), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
                            row.spawn(button("Fill water", Action::GaeaFill(0), "Fill water\nFills every soil layer with water and tops up your plant's water."));
                            row.spawn(button("Fill sugar", Action::GaeaFill(1), "Fill sugar\nFills your plant's stored sugar: enough for the meter and for the coming winter or dry season."));
                            row.spawn(button("Fill nitrogen", Action::GaeaFill(2), "Fill nitrogen\nGives your plant the nitrogen its leaves need."));
                            row.spawn(button("Grow 1 year", Action::GaeaGrow(365), "Grow 1 year\nGrows your plant forward by one year right away with full water and nitrogen."));
                            row.spawn(button("Grow 3 years", Action::GaeaGrow(1095), "Grow 3 years\nGrows your plant forward by three years right away with full water and nitrogen so you can inspect a fully formed tree."));
                        });
                        section(p, "Faster speeds");
                        p.spawn(Node { column_gap: px(6), ..default() }).with_children(|row| {
                            row.spawn(button("6", Action::Speed(6), "Speed 6\nA day takes 0.15 seconds. Only in Gaea mode."));
                            row.spawn(button("7", Action::Speed(7), "Speed 7\nA day takes 0.05 seconds, as fast as the computer allows. Only in Gaea mode."));
                        });
                        section(p, "Weather tomorrow");
                        p.spawn(Node { column_gap: px(6), row_gap: px(6), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
                            for (i, (_, name)) in EVENTS.iter().enumerate() {
                                row.spawn(button(*name, Action::GaeaEvent(i), format!("{name}\nStarts tomorrow, replacing any event that is waiting or running.")));
                            }
                        });
                        section(p, "Paper flowers and fruit");
                        p.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                            row.spawn(button(
                                format!("Blooms: {}", mode.name()),
                                Action::GaeaBloomMode,
                                "Blooms\nWhen the plants show their flowers and fruit. Auto: in their season (neighbours as they flower and set seed, the floor in the wet season). On: always. Off: never. Click to change.",
                            ));
                            row.spawn(button("Defaults", Action::GaeaBloomDefaults, "Defaults\nThe split numbers back to where they started."));
                            row.spawn(button("Save cards", Action::GaeaBloomSave, "Save cards\nWrites every card twice, plain and as its flowers and fruit only (PNG files), with the numbers used, into the card art folder next to the game."));
                            row.spawn((Text::new(""), font(TYPE_BODY), TextColor(MUTED), BloomProgress));
                        });
                        p.spawn(Node { column_gap: px(14), row_gap: px(4), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|grid| {
                            for (i, (name, tip, step, lo, hi)) in PARAMS.iter().enumerate() {
                                let v = split.get(i);
                                let shown = if *step < 1.0 { format!("{v:.2}") } else { format!("{v:.0}") };
                                grid.spawn(Node { width: px(290), column_gap: px(4), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                    r.spawn((Node { width: px(154), ..default() }, Text::new(*name), font(TYPE_BODY), TextColor(TEXT), RelativeCursorPosition::default(), Tip(format!("{name}\n{tip}\nFrom {lo} to {hi}; the cards are cut again at once."))));
                                    r.spawn(button("-", Action::GaeaBloomParam(i, false), format!("{name}: less\n{tip}")));
                                    r.spawn((Node { width: px(44), justify_content: JustifyContent::Center, ..default() }, Text::new(shown), font(TYPE_BODY), TextColor(TEXT)));
                                    r.spawn(button("+", Action::GaeaBloomParam(i, true), format!("{name}: more\n{tip}")));
                                });
                            }
                        });
                    })
                    .id();
                wrap.spawn(scroll_bar(area));
            });
        });
}

/// How far the card split has got, under the flowers and fruit buttons.
fn bloom_progress(job: Res<SplitJob>, mut q: Query<&mut Text, With<BloomProgress>>) {
    for mut t in &mut q {
        let s = if job.total > 0 && job.done < job.total { format!("Cutting cards {}/{}", job.done, job.total) } else { "Cards ready".to_string() };
        if t.0 != s {
            t.0 = s;
        }
    }
}

fn gaea_looks(sim: Res<Sim>, view: Res<GaeaView>, paper: Res<super::paper::PaperLook>, mut q: Query<&mut Btn>) {
    for mut b in &mut q {
        let on = match b.action {
            Action::GaeaToggle(i) => switch(&sim, &view, &paper, i),
            Action::Gaea => view.open,
            _ => continue,
        };
        if b.on != on {
            b.on = on;
        }
    }
}

/// The light grid, rebuilt once a day while shown.
fn light_grid(sim: Res<Sim>, ticked: Res<DayTicked>, mut view: ResMut<GaeaView>, mut gizmos: Gizmos) {
    if !view.light_grid {
        return;
    }
    if ticked.0 || view.grid_stale {
        view.grid_stale = false;
        let l = &sim.0.light;
        let (hx, hz) = (l.nx as f32 * l.cell * 0.5, l.nz as f32 * l.cell * 0.5);
        let mut cells = Vec::new();
        for iy in 0..l.ny {
            for iz in 0..l.nz {
                for ix in 0..l.nx {
                    if l.lad[(iy * l.nz + iz) * l.nx + ix] <= 0.0 {
                        continue;
                    }
                    let c = Vec3::new(-hx + (ix as f32 + 0.5) * l.cell, (iy as f32 + 0.5) * l.dy, -hz + (iz as f32 + 0.5) * l.cell);
                    cells.push((c, l.daily_light(c.to_array(), 0.0)));
                }
            }
        }
        view.grid = cells;
    }
    let half = sim.0.light.dy * 0.45;
    for (c, light) in &view.grid {
        let col = ramp(&[(0.0, Color::srgb(0.25, 0.05, 0.35)), (0.5, Color::srgb(0.85, 0.35, 0.25)), (1.0, Color::srgb(1.0, 0.92, 0.3))], light.clamp(0.0, 1.0));
        gizmos.line(*c - Vec3::Y * half, *c + Vec3::Y * half, col);
    }
}
