//! The HUD, in the design language of Franz's other apps (see widgets.rs): a top bar with the
//! date and real buttons (play, speed, home, autopilot, map modes), the plant panel at the left,
//! the event log at the bottom left, the map legend and the weather chip at the top right.
//! Every control has a tooltip; no hint text on the panels.

use super::interact::{Hover, HoverTarget};
use super::palette as pal;
use super::widgets::*;
use super::{Clock, MapMode, Phase, Sim, Toast, DAY_SECONDS};
use crate::sim::biome::Rest;
use crate::sim::bloom::Stage;
use crate::sim::events::{Hazard, HazardKind};
use crate::sim::physiology::TENDER_LEAF_DAYS;
use crate::sim::plant::{Bud, Plant};
use crate::sim::moniker;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PointerOverUi>()
            .add_systems(Startup, spawn_ui)
            .add_systems(PreUpdate, detect_pointer_over_ui.after(bevy::ui::UiSystems::Focus))
            .add_systems(Update, (update_texts, update_buttons, show_fixer_only, update_sliders, slider_drag, show_hud, update_weather_chip, tooltip, update_day_length, update_small_texts));
    }
}

/// True while the mouse is over a HUD panel (so world clicks and zoom are ignored).
#[derive(Resource, Default)]
pub struct PointerOverUi(pub bool);

/// The event log's height (px).
const LOG_MAX_H: f32 = 186.0;

/// How many lines a text takes when wrapped at word breaks to `width` characters.
#[cfg(test)]
fn wrapped_lines(s: &str, width: usize) -> usize {
    let mut lines = 1;
    let mut col = 0;
    for word in s.split(' ') {
        let n = word.chars().count();
        if col > 0 && col + 1 + n > width {
            lines += 1;
            col = n;
        } else {
            col += if col > 0 { 1 + n } else { n };
        }
    }
    lines
}

/// Every HUD root: hidden while the seed is being chosen.
#[derive(Component)]
struct Hud;
#[derive(Component)]
struct DateText;
#[derive(Component)]
struct NameText;
#[derive(Component)]
struct StatValue(Stat);
#[derive(Component)]
struct LogText;
#[derive(Component)]
struct LegendPanel;
#[derive(Component)]
struct LegendText;
#[derive(Component)]
struct PausedBanner;
#[derive(Component)]
struct ToastText;
#[derive(Component)]
pub(crate) struct TooltipBox;
#[derive(Component)]
struct TooltipText;
#[derive(Component)]
struct DeadText;
/// Second line of the date block: temperature and weather.
#[derive(Component)]
struct WeatherText;
/// Top bar: one bar per fortnight of the year, its height the day length then.
#[derive(Component)]
struct DayBar(usize);
/// Top bar: today's day length and whether days grow or shrink.
#[derive(Component)]
struct DayLengthText;
/// The 0-100 number written on a meter.
#[derive(Component)]
struct MeterNum(MeterKind);
/// The 0-100 number written on a slider.
#[derive(Component)]
struct SliderNum(Slider);
/// Top right, under the legend: the running or coming weather event, while there is one.
#[derive(Component)]
struct WeatherChip;
#[derive(Component)]
struct WeatherChipText;

#[derive(Clone, Copy, PartialEq)]
enum Stat {
    Height,
    Leaves,
    LeafArea,
    Sugar,
    Upkeep,
    Net,
    Roots,
    Stored,
    Nitrogen,
    Flowering,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Slider {
    Stomata,
    Roots,
    Defence,
    Reserve,
    Toxin,
    Fungus,
    Flowers,
}
#[derive(Component)]
struct SliderFill(Slider);
#[derive(Component)]
struct Meter(MeterKind);
#[derive(Clone, Copy, PartialEq)]
enum MeterKind {
    Water,
    Sugar,
    Nitrogen,
}

const LEFT_W: f32 = 280.0;
const BAR_H: f32 = 42.0;
/// Width of the right column (map legend, weather chip).
const RIGHT_W: f32 = 240.0;
/// Net sugar closer to zero than this (g a day) is shown in the plain text colour.
const NET_NEAR_ZERO: f32 = 0.0005;
/// Meters and sliders: their size, and the number written on them (0 empty or closed, 100 full or open).
const GAUGE_W: f32 = 150.0;
const GAUGE_H: f32 = 15.0;
/// The day-length strip in the top bar: one bar per fortnight, between these day lengths (h).
const DAY_BARS: usize = 26;
const DAY_MIN_H: f32 = 8.0;
const DAY_MAX_H: f32 = 16.0;

/// The 0-100 number laid over a meter or slider.
fn gauge_number(marker: impl Component) -> impl Bundle {
    (
        Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(0), bottom: px(0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        children![(Text::new(""), font(TYPE_SMALL), TextColor(TEXT), TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.85) }, TextLayout::default().with_no_wrap(), marker)],
    )
}

/// Hours of daylight on a day of the year at a latitude (degrees), as the climate reckons them.
pub fn day_length(latitude: f32, doy: f32) -> f32 {
    let lat = latitude.to_radians();
    let dec = 23.44f32.to_radians() * (std::f32::consts::TAU * (doy - 80.0) / 365.0).sin();
    let cos_h = (-lat.tan() * dec.tan()).clamp(-1.0, 1.0);
    2.0 * cos_h.acos().to_degrees() / 15.0
}

fn row() -> Node {
    Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, width: percent(100), ..default() }
}

fn speed_tip(n: usize) -> String {
    let s = DAY_SECONDS[n - 1];
    let secs = if s >= 1.0 { format!("{s:.0} second{}", if s == 1.0 { "" } else { "s" }) } else { format!("{s:.1} seconds") };
    format!("Speed {n}\nA day takes {secs}.{}", if n == 1 { " The slowest speed." } else { "" })
}

fn spawn_ui(mut commands: Commands) {
    // Top bar: date at the left, time and view buttons in the middle, map modes at the right.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                right: px(0),
                height: px(BAR_H),
                padding: UiRect::axes(px(10), px(0)),
                border: UiRect::bottom(px(1)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(8),
                ..default()
            },
            BackgroundColor(GRIP_FILL),
            BorderColor::all(PANEL_EDGE),
            Panel,
            RelativeCursorPosition::default(),
            Hud,
        ))
        .with_children(|bar| {
            // The date, and under it the weather and the day-length strip (how long the days are
            // across the year, today's bar lit).
            bar.spawn(Node { width: px(250), flex_shrink: 0.0, flex_direction: FlexDirection::Column, ..default() }).with_children(|d| {
                d.spawn((Text::new(""), font(TYPE_BODY), TextColor(TEXT), TextLayout::default().with_no_wrap(), DateText));
                d.spawn(Node { column_gap: px(8), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn((Text::new(""), font(TYPE_BODY), TextColor(TEXT), TextLayout::default().with_no_wrap(), WeatherText, Node { min_width: px(92), ..default() }));
                    r.spawn((Node { align_items: AlignItems::Center, column_gap: px(5), ..default() }, RelativeCursorPosition::default(), Tip(super::guide_text::tip("day_length")))).with_children(|dl| {
                        dl.spawn(Node { width: px(DAY_BARS as f32 * 2.0), height: px(12), align_items: AlignItems::FlexEnd, ..default() }).with_children(|bars| {
                            for k in 0..DAY_BARS {
                                bars.spawn((Node { width: px(2), height: percent(50), ..default() }, BackgroundColor(MUTED), DayBar(k)));
                            }
                        });
                        dl.spawn((Text::new(""), font(TYPE_SMALL), TextColor(MUTED), TextLayout::default().with_no_wrap(), DayLengthText));
                    });
                });
            });
            bar.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|mid| {
                mid.spawn(gbutton("Play", Action::Pause));
                for n in 1..=5 {
                    mid.spawn(button(n.to_string(), Action::Speed(n), speed_tip(n)));
                }
                mid.spawn(Node { width: px(12), ..default() });
                mid.spawn(gbutton("Home", Action::Home));
                mid.spawn(gbutton("Autopilot", Action::Autopilot));
                mid.spawn(gbutton("Save", Action::Save));
                mid.spawn(gbutton("Save as", Action::SaveAs));
                mid.spawn(gbutton("Load", Action::Load));
            });
            bar.spawn(Node { column_gap: px(6), flex_shrink: 0.0, justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|right| {
                right.spawn(gbutton("Above", Action::Layer(super::Layer::Above)));
                right.spawn(gbutton("Below", Action::Layer(super::Layer::Below)));
                right.spawn(Node { width: px(12), ..default() });
                for (label, m) in [("Normal", MapMode::Normal), ("Light", MapMode::Light), ("Water", MapMode::Moisture), ("Nitrogen", MapMode::Nitrogen)] {
                    right.spawn(gbutton(label, Action::Map(m)));
                }
                right.spawn(Node { width: px(12), ..default() });
                right.spawn(gbutton("Gaea", Action::Gaea));
                right.spawn(gbutton("Settings", Action::Settings));
                right.spawn(gbutton("Guide", Action::Guide));
            });
        });

    // Left: your plant.
    commands
        .spawn((
            panel_node(Node {
                position_type: PositionType::Absolute,
                top: px(BAR_H + 8.0),
                left: px(10),
                width: px(LEFT_W),
                padding: UiRect::all(px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            }),
            Hud,
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), font(TYPE_TITLE), TextColor(TEXT), NameText, Node { margin: UiRect::bottom(px(2)), ..default() }));
            p.spawn((Text::new(""), font(TYPE_SMALL), TextColor(MUTED), DeadText, RelativeCursorPosition::default(), Tip(super::guide_text::tip("species"))));
            for (label, stat, tip) in [
                ("Height", Stat::Height, "height"),
                ("Leaves", Stat::Leaves, "leaves"),
                ("Leaf area", Stat::LeafArea, "leaf_area"),
                ("Sugar today", Stat::Sugar, "sugar_today"),
                ("Upkeep", Stat::Upkeep, "upkeep"),
                ("Net today", Stat::Net, "net_sugar"),
                ("Roots", Stat::Roots, "root_mass"),
                ("Stored sugar", Stat::Stored, "stored_sugar"),
                ("Nitrogen", Stat::Nitrogen, "nitrogen"),
                ("Flowering", Stat::Flowering, "flowering"),
            ] {
                p.spawn((row(), RelativeCursorPosition::default(), Tip(super::guide_text::tip(tip)))).with_children(|r| {
                    r.spawn((Text::new(label), font(TYPE_BODY), TextColor(MUTED)));
                    r.spawn((Text::new(""), font(TYPE_BODY), TextColor(TEXT), StatValue(stat)));
                });
            }
            p.spawn(Node { height: px(6), ..default() });
            // Each meter has a thin mark where stress begins.
            for (label, kind, col, mark, tip) in [
                ("Water", MeterKind::Water, Color::srgb(0.35, 0.60, 0.90), 25.0, "water_meter"),
                ("Sugar", MeterKind::Sugar, Color::srgb(0.95, 0.75, 0.30), 20.0, "sugar_meter"),
                ("Nitrogen", MeterKind::Nitrogen, Color::srgb(0.45, 0.75, 0.40), 35.0, "nitrogen_meter"),
            ] {
                p.spawn((row(), RelativeCursorPosition::default(), Tip(super::guide_text::tip(tip)))).with_children(|r| {
                    r.spawn((Text::new(label), font(TYPE_BODY), TextColor(MUTED)));
                    r.spawn((Node { width: px(GAUGE_W), height: px(GAUGE_H), border: UiRect::all(px(1)), ..default() }, BackgroundColor(FIELD_FILL), BorderColor::all(PANEL_EDGE))).with_children(|b| {
                        b.spawn((Node { width: percent(50), height: percent(100), ..default() }, BackgroundColor(col), Meter(kind)));
                        b.spawn((
                            Node { position_type: PositionType::Absolute, left: percent(mark), top: px(0), width: px(1), height: percent(100), ..default() },
                            BackgroundColor(pal::UI_METER_MARK),
                        ));
                        b.spawn(gauge_number(MeterNum(kind)));
                    });
                });
            }
            p.spawn(Node { height: px(6), ..default() });
            for (label, s, tip) in [
                ("Stomata", Slider::Stomata, "stomata"),
                ("Roots", Slider::Roots, "roots_slider"),
                ("Defence", Slider::Defence, "defence_slider"),
                ("Reserve", Slider::Reserve, "reserve_slider"),
                ("Toxin", Slider::Toxin, "toxin_slider"),
                ("Fungus", Slider::Fungus, "fungus"),
                ("Flowers", Slider::Flowers, "flowers_slider"),
            ] {
                p.spawn((row(), RelativeCursorPosition::default(), Tip(super::guide_text::tip(tip)))).with_children(|r| {
                    r.spawn((Text::new(label), font(TYPE_BODY), TextColor(MUTED)));
                    r.spawn((
                        Node { width: px(GAUGE_W), height: px(GAUGE_H), border: UiRect::all(px(1)), ..default() },
                        BackgroundColor(FIELD_FILL),
                        BorderColor::all(PANEL_EDGE),
                        RelativeCursorPosition::default(),
                        s,
                    ))
                    .with_children(|b| {
                        b.spawn((Node { width: percent(50), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.55, 0.78, 0.45)), SliderFill(s)));
                        b.spawn(gauge_number(SliderNum(s)));
                    });
                });
            }
            // The plan for the coming rest and the fungal contract focus.
            p.spawn(row()).with_children(|r| {
                r.spawn((Text::new("Rest"), font(TYPE_BODY), TextColor(MUTED), RelativeCursorPosition::default(), Tip(super::guide_text::tip("rest_plan"))));
                r.spawn(gbutton("Auto", Action::RestPlan));
                r.spawn((Text::new("Deal"), font(TYPE_BODY), TextColor(MUTED), RelativeCursorPosition::default(), Tip(super::guide_text::tip("fungus_deal"))));
                r.spawn(gbutton("Nitrogen", Action::FungusDeal));
            });
            p.spawn(row()).with_children(|r| {
                r.spawn((Text::new("Branches"), font(TYPE_BODY), TextColor(MUTED), RelativeCursorPosition::default(), Tip(super::guide_text::tip("inner_view"))));
                r.spawn(gbutton("Inner view", Action::InnerView));
            });
            p.spawn(row()).with_children(|r| {
                r.spawn(gbutton("Ants", Action::AntPact));
                r.spawn((gbutton("Nodules", Action::Nodules), FixerOnly));
                r.spawn(gbutton("Shed", Action::EmergencyShed));
            });
        });

    // Bottom-left: scrollable event log (mouse wheel or scrollbar to read back through seasons).
    commands
        .spawn((
            panel_node(Node {
                position_type: PositionType::Absolute,
                bottom: px(10),
                left: px(10),
                width: px(480),
                height: px(LOG_MAX_H),
                flex_direction: FlexDirection::Row,
                column_gap: px(6),
                padding: UiRect::all(px(10)),
                ..default()
            }),
            Hud,
        ))
        .with_children(|row| {
            let area = row
                .spawn(scroll_area(Node { flex_grow: 1.0, min_height: px(0), ..default() }, false))
                .with_children(|a| {
                    a.spawn((Text::new(""), font(TYPE_BODY), TextColor(TEXT), LogText));
                })
                .id();
            row.spawn(scroll_bar(area));
        });

    // Right, under the bar: what the map colours mean (only while a map view is on), and under
    // it the weather chip (only while an event runs or is forecast). A hidden one takes no room,
    // so the chip sits right under the bar when no map view is on.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: px(BAR_H + 10.0),
            right: px(10),
            width: px(RIGHT_W),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            row_gap: px(8),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                panel_node(Node { width: px(RIGHT_W), padding: UiRect::all(px(10)), display: Display::None, ..default() }),
                Visibility::Hidden,
                LegendPanel,
                Hud,
                children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), LegendText)],
            ));
            col.spawn((
                panel_node(Node { max_width: px(RIGHT_W), padding: UiRect::axes(px(10), px(5)), display: Display::None, ..default() }),
                Visibility::Hidden,
                WeatherChip,
                Tip(String::new()),
                Hud,
                children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), WeatherChipText)],
            ));
        });

    // Paused: a plain word under the bar, in the middle.
    commands.spawn((
        Node { position_type: PositionType::Absolute, top: px(BAR_H + 14.0), left: px(0), right: px(0), justify_content: JustifyContent::Center, ..default() },
        Visibility::Hidden,
        PausedBanner,
        Hud,
        children![(Text::new("Paused"), font(TYPE_FIGURE), TextColor(TEXT), TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.6) })],
    ));

    // Toast: a short message in the bottom centre.
    commands.spawn((
        Node { position_type: PositionType::Absolute, bottom: px(80), left: px(0), right: px(0), justify_content: JustifyContent::Center, ..default() },
        Hud,
        children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.6) }, TextLayout::justify(Justify::Center), ToastText)],
    ));

    // Tooltip: follows the cursor; shows a control's tooltip or what is under the mouse in the world.
    commands.spawn((
        Node { position_type: PositionType::Absolute, padding: UiRect::all(px(8)), max_width: px(320), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(OVERLAY_FILL),
        BorderColor::all(OVERLAY_EDGE),
        GlobalZIndex(100),
        Visibility::Hidden,
        TooltipBox,
        children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), TooltipText)],
    ));
}

fn show_hud(phase: Res<Phase>, mut q: Query<&mut Visibility, (With<Hud>, Without<LegendPanel>, Without<PausedBanner>, Without<WeatherChip>)>) {
    if !phase.is_changed() {
        return;
    }
    let v = if *phase == Phase::Playing { Visibility::Inherited } else { Visibility::Hidden };
    for mut vis in &mut q {
        *vis = v;
    }
}

fn detect_pointer_over_ui(q: Query<(&RelativeCursorPosition, Option<&InheritedVisibility>), With<Panel>>, mut over: ResMut<PointerOverUi>) {
    over.0 = q.iter().any(|(r, v)| r.cursor_over() && v.is_none_or(|v| v.get()));
}

fn pct(v: f32) -> String {
    format!("{:.0}%", (v * 100.0).clamp(0.0, 100.0))
}

/// Green for a gain, red for a loss, plain near zero.
fn net_colour(net: f32) -> Color {
    if net > NET_NEAR_ZERO {
        pal::UI_GAIN
    } else if net < -NET_NEAR_ZERO {
        pal::UI_LOSS
    } else {
        TEXT
    }
}

/// "1 leaf", "3 leaves".
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn hazard_name(kind: HazardKind) -> &'static str {
    match kind {
        HazardKind::DrySpell => "Dry spell",
        HazardKind::HeatWave => "Heat wave",
        HazardKind::LateFrost => "Late frost",
        HazardKind::Storm => "Storm",
        HazardKind::Aphids => "Aphids",
        HazardKind::Grazers => "Snails",
        HazardKind::Caterpillars => "Caterpillars",
        HazardKind::SoakingRain => "Soaking rain",
        HazardKind::LateRains => "Late rains",
        HazardKind::EarlyRains => "Early rains",
    }
}

/// Rain that helps the plant: the chip's edge shows it in blue instead of amber.
fn hazard_helps(kind: HazardKind) -> bool {
    matches!(kind, HazardKind::SoakingRain | HazardKind::EarlyRains)
}

/// The weather chip's text and tooltip, or None while no event runs or is forecast.
fn weather_chip(h: &crate::sim::events::Hazards, day: u32) -> Option<(String, String, HazardKind)> {
    let (h, running): (&Hazard, bool) = match (&h.current, &h.upcoming) {
        (Some(c), _) if !c.over(day) => (c, true),
        (_, Some(u)) => (u, false),
        _ => return None,
    };
    let name = hazard_name(h.kind);
    let advice = h.forecast();
    if running {
        let left = (h.start + h.days).saturating_sub(day);
        let chip = if left <= 1 { format!("{name} today") } else { format!("{name} ({left} d left)") };
        // The forecast's advice, said of now instead of the days ahead.
        let now = advice.replacen("Forecast: ", "", 1).replace(" in a few days", " now");
        let mut chars = now.chars();
        let now = chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default();
        Some((chip.clone(), format!("{chip}\n{now}"), h.kind))
    } else {
        let wait = h.start.saturating_sub(day);
        let when = if wait <= 1 { "tomorrow".to_string() } else { format!("in {wait} d") };
        let chip = format!("Forecast: {name} {when}");
        Some((chip.clone(), format!("{chip}\n{advice}"), h.kind))
    }
}

/// Keeps the coming or running weather event in view after it scrolls out of the log.
fn update_weather_chip(
    sim: Res<Sim>,
    phase: Res<Phase>,
    mut chip: Query<(&mut Node, &mut Visibility, &mut BorderColor, &mut Tip), With<WeatherChip>>,
    mut text: Query<&mut Text, With<WeatherChipText>>,
) {
    let w = &sim.0;
    let shown = if *phase == Phase::Playing { weather_chip(&w.hazards, w.day()) } else { None };
    for (mut node, mut vis, mut edge, mut tip) in &mut chip {
        let (d, v) = if shown.is_some() { (Display::Flex, Visibility::Inherited) } else { (Display::None, Visibility::Hidden) };
        if node.display != d {
            node.display = d;
        }
        if *vis != v {
            *vis = v;
        }
        if let Some((_, t, kind)) = &shown {
            let want = BorderColor::all(if hazard_helps(*kind) { pal::UI_GOOD } else { pal::UI_WARN });
            if *edge != want {
                *edge = want;
            }
            if tip.0 != *t {
                tip.0 = t.clone();
            }
        }
    }
    if let (Ok(mut t), Some((s, _, _))) = (text.single_mut(), &shown) {
        if t.0 != *s {
            t.0 = s.clone();
        }
    }
}

/// What a Ctrl+click on phytomer `i` would cut.
fn prune_line(p: &Plant, i: usize) -> String {
    if i == 0 {
        return "\nThe base cannot be pruned".into();
    }
    if !p.can_prune_stem(i) {
        return "\nCannot prune the last growing tip".into();
    }
    let st = p.subtree_stats(i);
    format!("\nPrune: cuts {}, {}", count(st.nodes, "node", "nodes"), count(st.leaves, "leaf", "leaves"))
}

#[allow(clippy::too_many_arguments)]
/// Controls only nitrogen-fixing species have (Nodules): hidden for every other species.
#[derive(Component)]
struct FixerOnly;

fn show_fixer_only(sim: Res<Sim>, mut q: Query<&mut Node, With<FixerOnly>>) {
    let want = if sim.0.player.body.nutrients.fixes_nitrogen { Display::Flex } else { Display::None };
    for mut n in &mut q {
        if n.display != want {
            n.display = want;
        }
    }
}

fn update_buttons(sim: Res<Sim>, clock: Res<Clock>, mode: Res<MapMode>, layer: Res<super::Layer>, inner: Res<super::signals::InnerView>, mut q: Query<(&mut Btn, &mut Tip, &Children)>, mut labels: Query<&mut Text, With<BtnLabel>>) {
    for (mut b, mut tip, children) in &mut q {
        if b.action == Action::RestPlan {
            // The label is the plan; the tooltip names it too.
            let plan = sim.0.player.rest_plan_label();
            let t = super::guide_text::tip("rest_plan").replacen("Rest plan", &format!("Rest plan ({plan})"), 1);
            if tip.0 != t {
                tip.0 = t;
            }
            for c in children.iter() {
                if let Ok(mut l) = labels.get_mut(c) {
                    if l.0 != plan {
                        l.0 = plan.to_string();
                    }
                }
            }
            continue;
        }
        if b.action == Action::FungusDeal {
            let deal = sim.0.fungus.deal;
            let on = deal != crate::sim::fungus::FungusDeal::Nitrogen;
            if b.on != on {
                b.on = on;
            }
            let name = deal.name();
            for c in children.iter() {
                if let Ok(mut l) = labels.get_mut(c) {
                    if l.0 != name {
                        l.0 = name.to_string();
                    }
                }
            }
            continue;
        }
        let on = match b.action {
            Action::Pause => !clock.paused,
            Action::Speed(n) => clock.speed == n,
            Action::Map(m) => *mode == m,
            Action::Layer(l) => *layer == l,
            Action::Autopilot => sim.0.autopilot,
            Action::InnerView => inner.0,
            Action::AntPact => sim.0.player.ant_pact,
            Action::Nodules => sim.0.player.nodules,
            _ => continue,
        };
        if b.on != on {
            b.on = on;
        }
        if b.action == Action::Autopilot {
            let base = super::guide_text::tip("autopilot");
            let t = base.replacen("Autopilot", if sim.0.autopilot { "Autopilot (on)" } else { "Autopilot (off)" }, 1);
            if tip.0 != t {
                tip.0 = t;
            }
        }
        if b.action == Action::Pause {
            let want = if clock.paused { "Play" } else { "Playing" };
            for c in children.iter() {
                if let Ok(mut t) = labels.get_mut(c) {
                    if t.0 != want {
                        t.0 = want.to_string();
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_texts(
    sim: Res<Sim>,
    clock: Res<Clock>,
    mode: Res<MapMode>,
    layer: Res<super::Layer>,
    phase: Res<Phase>,
    time: Res<Time>,
    mut toast: ResMut<Toast>,
    mut texts: ParamSet<(
        Query<&mut Text, With<DateText>>,
        Query<&mut Text, With<NameText>>,
        Query<(&mut Text, &mut TextColor, &StatValue)>,
        Query<&mut Text, With<LogText>>,
        Query<&mut Text, With<LegendText>>,
        Query<&mut Text, With<ToastText>>,
        Query<(&mut Text, &mut Tip), With<DeadText>>,
    )>,
    mut vis: ParamSet<(Query<(&mut Visibility, &mut Node), With<LegendPanel>>, Query<&mut Visibility, With<PausedBanner>>)>,
    mut meters: Query<(&mut Node, &Meter), Without<LegendPanel>>,
) {
    let w = &sim.0;
    let c = &w.climate;
    let hour = clock.hour();
    if let Ok(mut t) = texts.p0().single_mut() {
        let s = format!("Year {}, {} {}   {:02}:{:02}", c.year(), c.season().name(), c.day_of_year(), hour as u32, (hour.fract() * 60.0) as u32);
        if t.0 != s {
            t.0 = s;
        }
    }
    let p = &w.player;
    if let Ok(mut t) = texts.p1().single_mut() {
        t.0 = w.player_name.clone();
    }
    if let Ok((mut t, mut tip)) = texts.p6().single_mut() {
        let s = if p.alive {
            format!("{}\n{}", p.display_species_label(), p.body.ui_label())
        } else {
            "Your plant has died.".into()
        };
        if t.0 != s {
            t.0 = s;
        }
        let wanted_tip = if p.alive {
            format!("{}\nStructure: {}.\nWays: {}.", p.display_species_label(), p.body.summary(), p.ways_summary())
        } else {
            super::guide_text::tip("species")
        };
        if tip.0 != wanted_tip {
            tip.0 = wanted_tip;
        }
    }
    let r = &p.report;
    let net = r.gross - r.respiration;
    let rest_need = p.rest_need();
    for (mut t, mut colour, s) in &mut texts.p2() {
        let (text, c) = match s.0 {
            Stat::Height => (format!("{:.2} m", p.height()), TEXT),
            Stat::Leaves => (p.leaf_count().to_string(), TEXT),
            Stat::LeafArea => (format!("{:.0} cm2", (p.leaf_area() * 10_000.0).max(0.0)), TEXT),
            Stat::Sugar => (format!("{:.3} g", r.gross), TEXT),
            Stat::Upkeep => (format!("{:.3} g", r.respiration), TEXT),
            Stat::Net => (format!("{net:+.3} g"), net_colour(net)),
            Stat::Roots => (format!("{:.2} g", p.root_mass), TEXT),
            // Stored against what the coming rest will need; amber while root stores are below it.
            Stat::Stored => (format!("{:.2} / {:.2} g", p.root_sugar, rest_need), if p.alive && p.root_sugar < rest_need { pal::UI_WARN } else { TEXT }),
            Stat::Nitrogen => (format!("{:.0} mg", p.n_pool * 1000.0), TEXT),
            Stat::Flowering => (flowering_text(p), TEXT),
        };
        if t.0 != text {
            t.0 = text;
        }
        if colour.0 != c {
            colour.0 = c;
        }
    }
    if let Ok(mut t) = texts.p3().single_mut() {
        let lines: Vec<String> = w.events.iter().rev().take(60).map(|e| format!("Day {}: {}", e.day, e.text)).collect();
        t.0 = lines.join("\n");
    }
    let below = *layer == super::Layer::Below;
    let legend = match *mode {
        MapMode::Normal => None,
        MapMode::Light if below => Some("Light\nLight does not reach the soil.\nThe soil layers are shown plain."),
        MapMode::Light => Some("Light on the ground\ndark purple: deep shade\nyellow: full sun"),
        MapMode::Moisture => Some(if below { "Soil water, each layer\nbrown: dry\nblue: wet\ngrey fog: not explored yet" } else { "Soil water\nbrown: dry\nblue: wet\ngrey fog: not explored yet" }),
        MapMode::Nitrogen => Some(if below { "Soil nitrogen, each layer\npale: poor\ndeep green: rich\ngrey fog: not explored yet" } else { "Soil nitrogen\npale: poor\ndeep green: rich\ngrey fog: not explored yet" }),
    };
    if let Ok(mut t) = texts.p4().single_mut() {
        t.0 = legend.unwrap_or_default().to_string();
    }
    let playing = *phase == Phase::Playing;
    for (mut v, mut node) in &mut vis.p0() {
        let shown = legend.is_some() && playing;
        *v = if shown { Visibility::Inherited } else { Visibility::Hidden };
        // Hidden, it takes no room, so the weather chip moves up under the bar.
        let d = if shown { Display::Flex } else { Display::None };
        if node.display != d {
            node.display = d;
        }
    }
    for mut v in &mut vis.p1() {
        *v = if clock.paused && playing { Visibility::Inherited } else { Visibility::Hidden };
    }

    toast.timer = (toast.timer - time.delta_secs()).max(0.0);
    if let Ok(mut t) = texts.p5().single_mut() {
        t.0 = if toast.timer > 0.0 { toast.text.clone() } else { String::new() };
    }

    for (mut node, m) in &mut meters {
        node.width = percent(meter_value(p, m.0) * 100.0);
    }
}

/// A meter's fill (0..1).
fn meter_value(p: &Plant, k: MeterKind) -> f32 {
    match k {
        MeterKind::Water => p.water_status.clamp(0.0, 1.0),
        MeterKind::Sugar => ((p.shoot_sugar() + p.root_sugar) / (0.5 + p.leaf_area() * 60.0)).clamp(0.0, 1.0),
        MeterKind::Nitrogen => (p.n_pool / (0.02 + p.leaf_area() * 0.8)).clamp(0.0, 1.0),
    }
}

/// The weather line under the date and the numbers on the meters.
fn update_small_texts(sim: Res<Sim>, mut weather: Query<&mut Text, (With<WeatherText>, Without<MeterNum>)>, mut nums: Query<(&mut Text, &MeterNum), Without<WeatherText>>) {
    let c = &sim.0.climate;
    let w = if c.rain > 0.5 { format!("rain {:.0} mm", c.rain) } else if c.cloud > 0.6 { "cloudy".into() } else { "clear".into() };
    if let Ok(mut t) = weather.single_mut() {
        let s = format!("{:.0} C, {}", c.temp, w);
        if t.0 != s {
            t.0 = s;
        }
    }
    for (mut t, m) in &mut nums {
        let s = gauge_text(meter_value(&sim.0.player, m.0));
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// One tooltip for everything: a control's tooltip first, else what the mouse is over in the world.
#[allow(clippy::too_many_arguments)]
fn tooltip(
    sim: Res<Sim>,
    hover: Res<Hover>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window>,
    mut state: ResMut<TipState>,
    tips: Query<(Entity, &Tip, &RelativeCursorPosition, Option<&InheritedVisibility>)>,
    mut boxq: Query<(&mut Node, &mut Visibility, &ComputedNode), With<TooltipBox>>,
    mut text: Query<&mut Text, With<TooltipText>>,
    gaps: Res<super::gaps::Gaps>,
    layer: Res<super::Layer>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::CameraRig>>,
) {
    let w = &sim.0;
    let p = &w.player;
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let ui_tip = hovered_tip(&time, &mut state, &tips);
    let info = ui_tip.or_else(|| match hover.target {
        HoverTarget::Leaf(i) => p.phytomers.get(i).and_then(|ph| ph.leaf.as_ref()).map(|l| {
            let mut s = format!(
                "Leaf\nLight {}   Water {}\nNet today {:+.4} g sugar, on average {:+.4} g a day\nHealth {}   Nitrogen {}\nAge {:.0} days   Size {:.1} cm2",
                pct(l.light),
                pct(l.water),
                l.last_gain,
                l.balance,
                pct(l.health),
                pct(l.n_rel),
                l.age,
                l.area * 10_000.0
            );
            if l.balance < -0.0005 {
                s.push_str("\nCosts more than it earns");
            }
            if l.age < TENDER_LEAF_DAYS && p.season_rest.kind == Rest::Cold {
                s.push_str("\nYoung, tender leaf (frost-sensitive)");
            }
            if ctrl {
                s.push_str("\nPrune leaf: removes blade and petiole (keeps stem)");
            } else {
                s.push_str("\nCtrl+click to prune this leaf");
            }
            s
        }),
        HoverTarget::Node(i) => p.phytomers.get(i).map(|ph| {
            use crate::sim::species::Pollination;
            use crate::sim::structure::GrowthForm;
            let bud = if !p.can_toggle_bud() {
                "suppressed (single-crown growth)"
            } else {
                match ph.axil {
                    Bud::Dormant if ph.woken => "woken, grows when sugar allows",
                    Bud::Dormant if p.body.growth_form == GrowthForm::SingleTip => "dormant. Click to wake an extra vine tip",
                    Bud::Dormant => "dormant. Click to wake it",
                    Bud::Pinched => "pinched. Click to release it",
                    Bud::Spent => "grown into a branch",
                }
            };
            let open_wait = match p.ways.pollination {
                Pollination::Insects => "\nOpen flower, waiting for insects",
                Pollination::Wind => "\nOpen flower, wind-pollinated",
                Pollination::Selfing => "\nOpen flower, self-pollinating",
                Pollination::Spores => "\nSpore-bearing node",
            };
            let tip = match p.flower_on(i) {
                Some(f) => match f.stage {
                    Stage::Bud => "\nFlower bud",
                    Stage::Open => open_wait,
                    Stage::Fruit => "\nFruit, ripening",
                    Stage::Ripe => "\nRipe fruit, about to fall",
                },
                None if ph.tip => "\nGrowing tip",
                None => "",
            };
            let st = p.subtree_stats(i);
            let mut s = format!(
                "Node {}{}\nBud: {}\nLight {}   Sugar {:.3} g\nStem {:.1} mm thick ({})\n{}: {}, net {:+.3} g/d{}",
                i,
                tip,
                bud,
                pct(ph.light),
                ph.sugar,
                ph.radius * 2000.0,
                p.body.tissue.name().to_lowercase(),
                if i == 0 { "Whole plant" } else { "Branch" },
                count(st.leaves, "leaf", "leaves"),
                st.net_daily,
                if p.rest == Rest::None && st.net_daily < -0.001 { " (losing sugar)" } else { "" }
            );
            if p.body.growth_form == GrowthForm::SingleTip {
                if p.anchored_host.is_some() {
                    s.push_str("\nClimbing: anchored to a host trunk");
                } else {
                    s.push_str("\nClimbing: searching for a nearby trunk");
                }
            }
            if i != 0 && st.storm_risk > 0.01 {
                s.push_str(if st.storm_risk < 0.25 {
                    "\nStems: steady"
                } else if st.storm_risk < 0.55 {
                    "\nStems: may snap in a storm"
                } else {
                    "\nStems: overloaded"
                });
            }
            if ctrl {
                s.push_str(&prune_line(p, i));
            } else {
                s.push_str("\nCtrl+click to prune here");
            }
            s
        }),
        HoverTarget::Rival(i) => w.rivals.get(i).map(|r| {
            let d = ((r.x - p.origin.x).powi(2) + (r.z - p.origin.z).powi(2)).sqrt();
            let taller = r.height - p.height();
            let rel = if taller.abs() < 0.1 {
                "About your height".to_string()
            } else if taller > 0.0 {
                format!("{taller:.1} m taller than you")
            } else {
                format!("{:.1} m shorter than you", -taller)
            };
            let m = moniker::of(&r.dna);
            let mut s = format!(
                "{} ({})\n{}: {}\nHeight {:.1} m   Crown {:.1} m wide\n{}\nHealth {}   Light {}   Water {}\nLeaf area {:.2} m2   {:.1} m from you",
                w.species_title(r),
                r.form_name(),
                m.name,
                m.about,
                r.height,
                r.crown_r * 2.0,
                rel,
                pct(r.health),
                pct(r.light),
                pct(r.water_status),
                r.leaf_area,
                d
            );
            if let Some(l) = &r.lineage {
                let from = match (l.runner, l.mother) {
                    (true, 0) => "rooted from a runner of your plant".to_string(),
                    (true, _) => "rooted from a runner of a plant of your line".to_string(),
                    (false, 0) => "grown from your plant's seed".to_string(),
                    (false, _) => "grown from the seed of a plant of your line".to_string(),
                };
                let age = w.climate.day.saturating_sub(l.born);
                s = format!("Your line, generation {}: {from}, {age} days ago\n{s}", l.generation);
            }
            if let Some(&(_, shade)) = w.shade_rivals.iter().find(|(id, _)| *id == r.id) {
                s.push_str(&format!("\nShading you: about {} of your light", pct(shade)));
            }
            if let Some(&(_, share)) = w.root_rivals.iter().find(|(id, _)| *id == r.id) {
                s.push_str(&format!("\nRoot overlap: takes {} of your soil water", pct(share)));
            }
            if w.fungus.suitor == Some(r.id) && w.fungus.met() {
                s.push_str("\nCourts your fungus: feeds it sugar for a share of its nitrogen");
            }
            s
        }),
        HoverTarget::SoilCell(x, z) => {
            let soil = &w.soil;
            let idx = soil.idx(x, z);
            (idx < soil.water.len()).then(|| {
                if !w.is_explored(idx) {
                    return format!("Unexplored soil\nYour roots have not come close enough to tell what is here. On the Water and Nitrogen maps it lies under a grey fog until they do.{}", steer_line(w, x, z));
                }
                let mut s = String::from(if soil.rock[idx] { "Rocky soil" } else { "Soil cell" });
                for (l, name) in w.layer_names().iter().enumerate() {
                    let moist = soil.water[idx][l] / soil.capacity[idx][l].max(1e-3);
                    s.push_str(&format!("\n{name}: water {}, nitrogen {:.1} g/m2", pct(moist), soil.nitrogen[idx][l]));
                }
                if p.alive && p.root_zone.cells.iter().any(|&(c, _, _)| c == idx) {
                    s.push_str(&format!("\nYour roots reach here (root-zone water share: {})", pct(w.player_root_share)));
                }
                s.push_str(&steer_line(w, x, z));
                s
            })
        }
        // Above, over a light gap on the floor: what it is.
        HoverTarget::None if *layer == super::Layer::Above => {
            let (cam, gt) = cams.single().ok()?;
            let ray = cam.viewport_to_world(gt, hover.cursor).ok()?;
            let (o, d) = (ray.origin, *ray.direction);
            if d.y > -0.01 {
                return None;
            }
            // Meet the floor: start at height 0, then follow its height twice.
            let mut hit = o + d * (-o.y / d.y);
            for _ in 0..2 {
                let h = super::scene::floor_at(w, hit.x, hit.z);
                hit = o + d * ((h - o.y) / d.y);
            }
            let (light, day) = gaps.at(hit.x, hit.z)?;
            Some(format!(
                "Light gap\nA tall neighbour fell here {} days ago.\n{} of full sun reaches the floor.\nThe first plant to grow into it takes the light.",
                w.climate.day.saturating_sub(day),
                pct(light)
            ))
        }
        HoverTarget::None => None,
    });
    let show = info.is_some();
    if let Ok(mut t) = text.single_mut() {
        let s = info.unwrap_or_default();
        if t.0 != s {
            t.0 = s;
        }
    }
    let win = windows.single().ok();
    let cursor = win.and_then(|w| w.cursor_position()).unwrap_or(hover.cursor);
    let (ww, wh) = win.map(|w| (w.width(), w.height())).unwrap_or((1600.0, 900.0));
    for (mut n, mut v, computed) in &mut boxq {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
        // Keep the box inside the window.
        let size = computed.size() * computed.inverse_scale_factor();
        let x = (cursor.x + 18.0).min(ww - size.x - 4.0).max(4.0);
        let y = if cursor.y + 14.0 + size.y > wh - 4.0 { cursor.y - size.y - 10.0 } else { cursor.y + 14.0 };
        n.left = px(x);
        n.top = px(y.max(4.0));
    }
}

/// The Flowering line: what is on the plant, the seeds made, or whether it is ready.
fn flowering_text(p: &crate::sim::plant::Plant) -> String {
    if p.ways.pollination == crate::sim::species::Pollination::Spores {
        return if !p.alive {
            "spores".to_string()
        } else if p.can_flower() {
            "spores (ready)".to_string()
        } else {
            "spores (not yet)".to_string()
        };
    }
    let flowers = p.flowers.iter().filter(|f| matches!(f.stage, Stage::Bud | Stage::Open)).count();
    let fruit = p.flowers.len() - flowers;
    let seeds = p.bloom.seeds;
    if !p.alive {
        format!("{seeds} seeds")
    } else if flowers > 0 && fruit > 0 {
        format!("{flowers} flowers, {fruit} fruit")
    } else if flowers > 0 {
        format!("{flowers} flower{}", if flowers == 1 { "" } else { "s" })
    } else if fruit > 0 {
        format!("{fruit} fruit, {seeds} seeds")
    } else if seeds > 0 {
        format!("{seeds} seeds so far")
    } else if p.can_flower() {
        "ready".to_string()
    } else {
        "not yet".to_string()
    }
}

/// Below: what a click on this soil cell does to the roots' steering.
fn steer_line(w: &crate::sim::World, x: usize, z: usize) -> String {
    let p = &w.player;
    if !p.alive {
        return String::new();
    }
    let here = p.root_target.and_then(|[tx, tz]| w.soil.cell_at(tx, tz)) == Some((x, z));
    let mut s = if here {
        "\nYour roots are steered here. Click again to stop steering (they then draw back to the stem).".to_string()
    } else {
        let (cx, cz) = w.soil.cell_centre(x, z);
        let d = (cx - p.origin.x).hypot(cz - p.origin.z);
        let reach = p.max_root_shift();
        if d > reach {
            format!("\nClick to steer your roots this way ({d:.1} m from the stem). For now they reach {reach:.1} m (the dashed ring) and stop there; the reach grows as the roots grow.")
        } else {
            format!("\nClick to steer your roots here ({d:.1} m from the stem; they reach {reach:.1} m for now).")
        }
    };
    if let Some(now) = steer_status(p) {
        s.push_str("\n");
        s.push_str(&now);
    }
    s
}

/// What the steered roots are doing today, or exactly what holds them back.
pub fn steer_status(p: &Plant) -> Option<String> {
    use crate::sim::steer::{SteerState, STEER_RATE, STEER_REACH_K, TURN_RATE};
    let k = 1.0 + STEER_REACH_K * p.reach_k();
    Some(match p.steer_state {
        SteerState::Idle => return None,
        SteerState::Back => "Roots now: drawing back toward the stem (free).".to_string(),
        SteerState::Turning(d) => {
            let days = (d / (TURN_RATE * k).to_degrees()).ceil().max(1.0);
            format!("Roots now: swinging round toward the spot, {d:.0} degrees to go (about {days:.0} days). Turning is quick and cheap: new side roots grow that way.")
        }
        SteerState::Out(m) => format!("Roots now: growing out, {m:.2} m to go at about {:.1} cm a day, paid from the stored sugar.", STEER_RATE * k * 100.0),
        SteerState::There => "Roots now: at the spot.".to_string(),
        SteerState::AtReach(r) => format!("Roots now: as far toward the spot as they reach for now ({r:.1} m). The reach grows as the roots grow."),
        SteerState::Resting => "Roots now: waiting. The plant is resting, and roots only grow while it grows.".to_string(),
        SteerState::Cold => "Roots now: waiting. The soil is too cold for roots to grow (5 C or below).".to_string(),
        SteerState::Short(n) => format!("Roots now: stopped. Growing out is paid from the stored sugar and the stores are too low; they go on once about {n:.2} g is stored."),
        SteerState::Rock(at) => format!("Roots now: stopped by rock {at:.1} m out in that direction. Aim a little to one side to go round it."),
    })
}

/// A meter's or slider's number: 0 (empty, closed, off) to 100 (full, open).
fn gauge_text(v: f32) -> String {
    format!("{:.0}", (v * 100.0).clamp(0.0, 100.0))
}

fn slider_value(p: &Plant, s: Slider) -> f32 {
    match s {
        Slider::Stomata => p.stomata,
        Slider::Roots => p.root_priority,
        Slider::Defence => p.defence,
        Slider::Reserve => p.reserve,
        Slider::Toxin => p.toxin,
        Slider::Fungus => p.trade,
        Slider::Flowers => p.flowering,
    }
}

fn update_sliders(sim: Res<Sim>, mut q: Query<(&mut Node, &SliderFill)>, mut nums: Query<(&mut Text, &SliderNum)>) {
    for (mut n, f) in &mut q {
        n.width = percent(slider_value(&sim.0.player, f.0) * 100.0);
    }
    for (mut t, s) in &mut nums {
        let v = gauge_text(slider_value(&sim.0.player, s.0));
        if t.0 != v {
            t.0 = v;
        }
    }
}

/// The day-length strip: each bar a fortnight of the year (left: the year's start), today's lit.
fn update_day_length(sim: Res<Sim>, mut bars: Query<(&mut Node, &mut BackgroundColor, &DayBar)>, mut text: Query<&mut Text, With<DayLengthText>>, mut seen: Local<Option<(u32, crate::sim::biome::Biome)>>) {
    let c = &sim.0.climate;
    let key = (c.day_of_year(), sim.0.biome());
    if *seen == Some(key) {
        return;
    }
    *seen = Some(key);
    let lat = sim.0.biome().params().climate.latitude;
    let doy = c.day_of_year() as f32;
    let today = ((doy / 365.0 * DAY_BARS as f32) as usize).min(DAY_BARS - 1);
    for (mut n, mut bg, b) in &mut bars {
        let h = day_length(lat, (b.0 as f32 + 0.5) * 365.0 / DAY_BARS as f32);
        n.height = percent(((h - DAY_MIN_H) / (DAY_MAX_H - DAY_MIN_H)).clamp(0.08, 1.0) * 100.0);
        bg.0 = if b.0 == today { pal::UI_WARN } else { MUTED.with_alpha(0.55) };
    }
    let now = day_length(lat, doy);
    let change = day_length(lat, doy + 7.0) - now;
    let trend = if change > 0.01 {
        "longer"
    } else if change < -0.01 {
        "shorter"
    } else {
        "steady"
    };
    if let Ok(mut t) = text.single_mut() {
        let s = format!("{now:.1} h, {trend}");
        if t.0 != s {
            t.0 = s;
        }
    }
}

fn slider_drag(buttons: Res<ButtonInput<MouseButton>>, phase: Res<Phase>, q: Query<(&RelativeCursorPosition, &Slider)>, mut sim: ResMut<Sim>) {
    if !buttons.pressed(MouseButton::Left) || *phase != Phase::Playing {
        return;
    }
    for (rel, s) in &q {
        if !rel.cursor_over() {
            continue;
        }
        if let Some(n) = rel.normalized {
            // normalized: (-0.5, -0.5) is the top-left corner, (0.5, 0.5) the bottom-right.
            let v = (n.x + 0.5).clamp(0.0, 1.0);
            let w = &mut sim.0;
            match s {
                Slider::Stomata => w.player.stomata = v,
                Slider::Roots => w.player.root_priority = v,
                Slider::Defence => w.player.defence = v,
                Slider::Reserve => w.player.reserve = v,
                Slider::Toxin => w.player.toxin = v,
                Slider::Fungus => w.player.trade = v,
                Slider::Flowers => w.player.flowering = v,
            }
            // Touching a control yourself hands the plant back to you.
            if w.autopilot {
                w.autopilot = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_lines_wrap_at_word_breaks() {
        assert_eq!(wrapped_lines("short", 56), 1);
        assert_eq!(wrapped_lines(&"word ".repeat(20), 56), 2);
        assert_eq!(wrapped_lines(&"abcdefghi ".repeat(12), 20), 6);
    }

    #[test]
    fn gauge_numbers_run_from_0_to_100() {
        assert_eq!(gauge_text(0.0), "0");
        assert_eq!(gauge_text(0.506), "51");
        assert_eq!(gauge_text(1.0), "100");
        assert_eq!(gauge_text(1.7), "100");
    }

    #[test]
    fn day_length_swings_in_the_woodland_and_stays_flat_near_the_equator() {
        let wood = |d: f32| day_length(45.0, d);
        assert!(wood(172.0) > 15.0 && wood(355.0) < 9.0, "{} {}", wood(172.0), wood(355.0));
        assert!((wood(80.0) - 12.0).abs() < 0.2);
        let rf: Vec<f32> = (0..365).step_by(15).map(|d| day_length(5.0, d as f32)).collect();
        let (lo, hi) = rf.iter().fold((f32::MAX, f32::MIN), |(a, b), &h| (a.min(h), b.max(h)));
        assert!(hi - lo < 0.7, "{lo} {hi}");
    }
}
