//! The HUD: date and weather, speed, plant ledger, the two strategy sliders,
//! map-mode legend, hover info and the event log. Panels are small and calm.

use super::interact::{Hover, HoverTarget};
use super::{Clock, MapMode, Sim, Toast};
use crate::sim::plant::Bud;
use crate::sim::rival::species_name;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PointerOverUi>()
            .add_systems(Startup, spawn_ui)
            .add_systems(PreUpdate, detect_pointer_over_ui.after(bevy::ui::UiSystems::Focus))
            .add_systems(Update, (update_texts, update_sliders, slider_drag, help_toggle));
    }
}

/// True while the mouse is over a HUD panel (so world clicks and zoom are ignored).
#[derive(Resource, Default)]
pub struct PointerOverUi(pub bool);

#[derive(Component)]
struct Panel;
#[derive(Component)]
struct DateText;
#[derive(Component)]
struct LedgerText;
#[derive(Component)]
struct HoverText;
#[derive(Component)]
struct LogText;
#[derive(Component)]
struct LegendText;
#[derive(Component)]
struct HelpText;
#[derive(Component)]
struct ToastText;
#[derive(Component)]
struct Tooltip;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Slider {
    Stomata,
    Roots,
}
#[derive(Component)]
struct SliderFill(Slider);
#[derive(Component)]
struct Meter(MeterKind);
#[derive(Clone, Copy)]
enum MeterKind {
    Water,
    Sugar,
    Nitrogen,
}

const CREAM: Color = Color::srgb(0.96, 0.93, 0.84);
const MUTED: Color = Color::srgb(0.78, 0.74, 0.64);

fn panel_bg() -> BackgroundColor {
    BackgroundColor(Color::srgba(0.12, 0.10, 0.08, 0.72))
}

fn font(size: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(size), ..default() }
}

fn spawn_ui(mut commands: Commands) {
    // Top bar: date, season, weather, speed.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            left: percent(50),
            margin: UiRect { left: px(-200), ..default() },
            width: px(400),
            padding: UiRect::axes(px(14), px(8)),
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        panel_bg(),
        Panel,
        RelativeCursorPosition::default(),
        children![(Text::new(""), font(14.0), TextColor(CREAM), TextLayout::justify(Justify::Center), DateText)],
    ));

    // Left: the plant ledger, meters and sliders.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(10),
                left: px(10),
                width: px(260),
                padding: UiRect::all(px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            panel_bg(),
            Panel,
            RelativeCursorPosition::default(),
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), font(12.5), TextColor(CREAM), LedgerText));
            for (label, kind, col) in [
                ("Water", MeterKind::Water, Color::srgb(0.35, 0.60, 0.90)),
                ("Sugar", MeterKind::Sugar, Color::srgb(0.95, 0.75, 0.30)),
                ("Nitrogen", MeterKind::Nitrogen, Color::srgb(0.45, 0.75, 0.40)),
            ] {
                p.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|r| {
                    r.spawn((Text::new(label), font(13.0), TextColor(MUTED), Node { width: px(70), ..default() }));
                    r.spawn((
                        Node { width: px(150), height: px(9), border_radius: BorderRadius::all(px(5)), ..default() },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                    ))
                    .with_children(|b| {
                        b.spawn((Node { width: percent(50), height: percent(100), border_radius: BorderRadius::all(px(5)), ..default() }, BackgroundColor(col), Meter(kind)));
                    });
                });
            }
            for (label, s, hint) in [("Stomata", Slider::Stomata, "[ ]  closed = save water, open = more sugar"), ("Roots / shoots", Slider::Roots, "; '  left = shoots, right = roots")] {
                p.spawn((Text::new(label), font(13.0), TextColor(CREAM), Node { margin: UiRect::top(px(6)), ..default() }));
                p.spawn((
                    Node { width: px(236), height: px(14), border_radius: BorderRadius::all(px(7)), ..default() },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
                    RelativeCursorPosition::default(),
                    s,
                ))
                .with_children(|b| {
                    b.spawn((Node { width: percent(50), height: percent(100), border_radius: BorderRadius::all(px(8)), ..default() }, BackgroundColor(Color::srgb(0.55, 0.78, 0.45)), SliderFill(s)));
                });
                p.spawn((Text::new(hint), font(11.0), TextColor(MUTED)));
            }
        });

    // Bottom-left: event log.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(10),
            left: px(10),
            width: px(460),
            padding: UiRect::all(px(8)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        panel_bg(),
        Panel,
        RelativeCursorPosition::default(),
        children![(Text::new(""), font(12.0), TextColor(CREAM), LogText)],
    ));

    // Top-right: map mode legend and help.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            right: px(10),
            width: px(230),
            padding: UiRect::all(px(10)),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        panel_bg(),
        Panel,
        RelativeCursorPosition::default(),
        children![
            (Text::new(""), font(13.0), TextColor(CREAM), LegendText),
            (Text::new(HELP), font(12.0), TextColor(MUTED), HelpText),
        ],
    ));

    // Hover tooltip (follows the cursor).
    commands.spawn((
        Node { position_type: PositionType::Absolute, padding: UiRect::all(px(8)), max_width: px(320), border_radius: BorderRadius::all(px(8)), ..default() },
        BackgroundColor(Color::srgba(0.08, 0.07, 0.05, 0.85)),
        Visibility::Hidden,
        Tooltip,
        children![(Text::new(""), font(13.0), TextColor(CREAM), HoverText)],
    ));

    // Toast: a short message in the bottom centre.
    commands.spawn((
        Node { position_type: PositionType::Absolute, bottom: px(80), left: percent(50), margin: UiRect { left: px(-200), ..default() }, width: px(400), justify_content: JustifyContent::Center, ..default() },
        children![(Text::new(""), font(15.0), TextColor(CREAM), TextShadow::default(), TextLayout::justify(Justify::Center), ToastText)],
    ));
}

const HELP: &str = "Space pause, 1-5 speed\nQ/E or right-drag: rotate\nWheel: zoom, WASD/middle-drag: pan, F: follow plant\nTab / L / M / N: map modes\nClick a node: wake or pinch its bud\nCtrl+click: prune\nH: hide help";

fn help_toggle(keys: Res<ButtonInput<KeyCode>>, mut q: Query<&mut Visibility, With<HelpText>>) {
    if keys.just_pressed(KeyCode::KeyH) {
        for mut v in &mut q {
            *v = if *v == Visibility::Hidden { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
}

fn detect_pointer_over_ui(q: Query<&RelativeCursorPosition, With<Panel>>, mut over: ResMut<PointerOverUi>) {
    over.0 = q.iter().any(|r| r.cursor_over());
}

fn pct(v: f32) -> String {
    format!("{:.0}%", (v * 100.0).clamp(0.0, 100.0))
}

#[allow(clippy::too_many_arguments)]
fn update_texts(
    sim: Res<Sim>,
    clock: Res<Clock>,
    mode: Res<MapMode>,
    hover: Res<Hover>,
    time: Res<Time>,
    mut toast: ResMut<Toast>,
    mut texts: ParamSet<(
        Query<&mut Text, With<DateText>>,
        Query<&mut Text, With<LedgerText>>,
        Query<&mut Text, With<LogText>>,
        Query<&mut Text, With<LegendText>>,
        Query<&mut Text, With<HoverText>>,
        Query<&mut Text, With<ToastText>>,
    )>,
    mut tooltip: Query<(&mut Node, &mut Visibility), (With<Tooltip>, Without<Meter>)>,
    mut meters: Query<(&mut Node, &Meter), Without<Tooltip>>,
) {
    let w = &sim.0;
    let c = &w.climate;
    let hour = clock.hour();
    let speed = if clock.paused { "Paused".to_string() } else { format!("Speed {}", clock.speed) };
    let weather = if c.rain > 0.5 { format!("rain {:.0} mm", c.rain) } else if c.cloud > 0.6 { "cloudy".into() } else { "clear".into() };
    if let Ok(mut t) = texts.p0().single_mut() {
        t.0 = format!(
            "Year {}  {} {}   {:02}:{:02}\n{:.0} C, {}   {}",
            c.year(),
            c.season().name(),
            c.day_of_year(),
            hour as u32,
            ((hour.fract()) * 60.0) as u32,
            c.temp,
            weather,
            speed
        );
    }
    let p = &w.player;
    if let Ok(mut t) = texts.p1().single_mut() {
        let status = if !p.alive {
            "Your plant has died.".to_string()
        } else {
            let r = &p.report;
            format!(
                "{}\nHeight {:.2} m   Leaves {}\nPhytomers {}   Leaf area {:.0} cm2\nSugar +{:.3} g/day, upkeep {:.3} g\nRoots {:.2} g   Treasury {:.2} g\nNitrogen {:.0} mg",
                w.player_species,
                p.height(),
                p.leaf_count(),
                p.living().count(),
                (p.leaf_area() * 10_000.0).max(0.0),
                r.gross,
                r.respiration,
                p.root_mass,
                p.root_sugar,
                p.n_pool * 1000.0
            )
        };
        t.0 = status;
    }
    if let Ok(mut t) = texts.p2().single_mut() {
        let lines: Vec<String> = w.events.iter().rev().take(5).map(|e| format!("Day {}: {}", e.day, e.text)).collect();
        t.0 = lines.join("\n");
    }
    if let Ok(mut t) = texts.p3().single_mut() {
        t.0 = match *mode {
            MapMode::Normal => "Map: Normal  (Tab to cycle)".into(),
            MapMode::Light => "Map: Light on the ground\ndark purple = deep shade, yellow = full sun".into(),
            MapMode::Moisture => "Map: Soil moisture\nbrown = dry, blue = wet".into(),
            MapMode::Nitrogen => "Map: Soil nitrogen\npale = poor, deep green = rich".into(),
        };
    }

    // Tooltip.
    let info = match hover.target {
        HoverTarget::Leaf(i) => p.phytomers.get(i).and_then(|ph| ph.leaf.as_ref()).map(|l| {
            format!(
                "Leaf\nLight {}   Water {}\nEarns {:+.4} g sugar/day\nHealth {}   Nitrogen {}\nAge {:.0} days   Size {:.1} cm2",
                pct(l.light),
                pct(l.water),
                l.last_gain,
                pct(l.health),
                pct(l.n_rel),
                l.age,
                l.area * 10_000.0
            )
        }),
        HoverTarget::Node(i) => p.phytomers.get(i).map(|ph| {
            let bud = match ph.axil {
                Bud::Dormant if ph.woken => "woken (grows when sugar allows)",
                Bud::Dormant => "dormant: click to wake",
                Bud::Pinched => "pinched: click to release",
                Bud::Spent => "grown into a branch",
            };
            let tip = if ph.tip { "\nGrowing tip" } else { "" };
            format!("Node {}{}\nBud: {}\nLight {}   Sugar {:.3} g\nStem {:.1} mm thick\nCtrl+click to prune here", i, tip, bud, pct(ph.light), ph.sugar, ph.radius * 2000.0)
        }),
        HoverTarget::Rival(i) => w.rivals.get(i).map(|r| {
            let d = ((r.x - p.origin.x).powi(2) + (r.z - p.origin.z).powi(2)).sqrt();
            format!(
                "{} ({})\nHeight {:.1} m   Crown {:.1} m wide\nHealth {}   Light {}   Water {}\nLeaf area {:.2} m2   {:.1} m from you",
                species_name(&r.dna),
                r.form_name(),
                r.height,
                r.crown_r * 2.0,
                pct(r.health),
                pct(r.light),
                pct(r.water_status),
                r.leaf_area,
                d
            )
        }),
        HoverTarget::None => None,
    };
    let show = info.is_some();
    if let Ok(mut t) = texts.p4().single_mut() {
        t.0 = info.unwrap_or_default();
    }
    for (mut n, mut v) in &mut tooltip {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
        n.left = px(hover.cursor.x + 18.0);
        n.top = px(hover.cursor.y + 12.0);
    }

    toast.timer = (toast.timer - time.delta_secs()).max(0.0);
    if let Ok(mut t) = texts.p5().single_mut() {
        t.0 = if toast.timer > 0.0 { toast.text.clone() } else { String::new() };
    }

    // Meters.
    let sugar = ((p.shoot_sugar() + p.root_sugar) / (0.5 + p.leaf_area() * 60.0)).clamp(0.0, 1.0);
    let n = (p.n_pool / (0.02 + p.leaf_area() * 0.8)).clamp(0.0, 1.0);
    for (mut node, m) in &mut meters {
        let v = match m.0 {
            MeterKind::Water => p.water_status,
            MeterKind::Sugar => sugar,
            MeterKind::Nitrogen => n,
        };
        node.width = percent(v * 100.0);
    }
}

fn update_sliders(sim: Res<Sim>, mut q: Query<(&mut Node, &SliderFill)>) {
    for (mut n, f) in &mut q {
        let v = match f.0 {
            Slider::Stomata => sim.0.player.stomata,
            Slider::Roots => sim.0.player.root_priority,
        };
        n.width = percent(v * 100.0);
    }
}

fn slider_drag(buttons: Res<ButtonInput<MouseButton>>, q: Query<(&RelativeCursorPosition, &Slider)>, mut sim: ResMut<Sim>) {
    if !buttons.pressed(MouseButton::Left) {
        return;
    }
    for (rel, s) in &q {
        if !rel.cursor_over() {
            continue;
        }
        if let Some(n) = rel.normalized {
            // normalized: (-0.5, -0.5) is the top-left corner, (0.5, 0.5) the bottom-right.
            let v = (n.x + 0.5).clamp(0.0, 1.0);
            match s {
                Slider::Stomata => sim.0.player.stomata = v,
                Slider::Roots => sim.0.player.root_priority = v,
            }
        }
    }
}
