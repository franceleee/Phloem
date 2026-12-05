//! The HUD, in the design language of Franz's other apps (see widgets.rs): a top bar with the
//! date and real buttons (play, speed, home, autopilot, map modes), the plant panel at the left,
//! the event log at the bottom left. Every control has a tooltip; no hint text on the panels.

use super::interact::{Hover, HoverTarget};
use super::widgets::*;
use super::{Clock, MapMode, Phase, Sim, Toast, DAY_SECONDS};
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
            .add_systems(Update, (update_texts, update_buttons, update_sliders, slider_drag, show_hud, tooltip));
    }
}

/// True while the mouse is over a HUD panel (so world clicks and zoom are ignored).
#[derive(Resource, Default)]
pub struct PointerOverUi(pub bool);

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
struct TooltipBox;
#[derive(Component)]
struct TooltipText;
#[derive(Component)]
struct DeadText;

#[derive(Clone, Copy, PartialEq)]
enum Stat {
    Height,
    Leaves,
    LeafArea,
    Sugar,
    Upkeep,
    Roots,
    Stored,
    Nitrogen,
}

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

const LEFT_W: f32 = 280.0;
const BAR_H: f32 = 42.0;

fn row() -> Node {
    Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, width: percent(100), ..default() }
}

fn speed_tip(n: usize) -> String {
    let s = DAY_SECONDS[n - 1];
    let secs = if s >= 1.0 { format!("{s:.0} second{}", if s == 1.0 { "" } else { "s" }) } else { format!("{s:.1} seconds") };
    format!("Speed {n}\nA day takes {secs}.{}\nKey: {n}", if n == 1 { " The slowest speed." } else { "" })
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
            bar.spawn((Node { width: px(330), flex_shrink: 0.0, ..default() }, children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), TextLayout::default().with_no_wrap(), DateText)]));
            bar.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|mid| {
                mid.spawn(button("Play", Action::Pause, "Play\nStarts and pauses time. Green while time runs.\nKey: Space"));
                for n in 1..=5 {
                    mid.spawn(button(n.to_string(), Action::Speed(n), speed_tip(n)));
                }
                mid.spawn(Node { width: px(12), ..default() });
                mid.spawn(button("Home", Action::Home, "Home\nTakes the view back to your plant, at the starting zoom and angle, and follows it again.\nKey: Home. F follows your plant but keeps your zoom and angle."));
                mid.spawn(button("Autopilot", Action::Autopilot, ""));
            });
            bar.spawn(Node { column_gap: px(6), width: px(470), justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|right| {
                right.spawn(button("Above", Action::Layer(super::Layer::Above), "Above\nThe plot above ground: your plant's shoot and leaves, and the plants around it.\nKey: G switches between Above and Below"));
                right.spawn(button("Below", Action::Layer(super::Layer::Below), "Below\nCuts the near half of the plot away to show the soil and your roots. The map views colour the soil layers.\nKey: G switches between Above and Below"));
                right.spawn(Node { width: px(12), ..default() });
                for (label, m, tip) in [
                    ("Normal", MapMode::Normal, "Normal\nThe plot as it looks.\nKey: Tab cycles the map views"),
                    ("Light", MapMode::Light, "Light\nShows how much sunlight reaches the ground.\nKey: L"),
                    ("Water", MapMode::Moisture, "Water\nShows how moist the soil is.\nKey: M"),
                    ("Nitrogen", MapMode::Nitrogen, "Nitrogen\nShows how rich the soil is in nitrogen.\nKey: N"),
                ] {
                    right.spawn(button(label, Action::Map(m), tip));
                }
            });
        });

    // Left: your plant.
    commands
        .spawn((
            panel_node(Node {
                position_type: PositionType::Absolute,
                top: px(BAR_H + 10.0),
                left: px(10),
                width: px(LEFT_W),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                ..default()
            }),
            Hud,
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), font(TYPE_TITLE), TextColor(TEXT), NameText, Node { margin: UiRect::bottom(px(4)), ..default() }));
            p.spawn((Text::new(""), font(TYPE_BODY), TextColor(MUTED), DeadText));
            for (label, stat, tip) in [
                ("Height", Stat::Height, "Height\nHow tall your plant stands, from the ground to its highest tip."),
                ("Leaves", Stat::Leaves, "Leaves\nHow many leaves your plant carries."),
                ("Leaf area", Stat::LeafArea, "Leaf area\nThe total surface of all leaves. More area catches more light."),
                ("Sugar today", Stat::Sugar, "Sugar today\nSugar the leaves made today from light (grams of carbon)."),
                ("Upkeep", Stat::Upkeep, "Upkeep\nSugar burned today to keep leaves, stems and roots alive."),
                ("Roots", Stat::Roots, "Roots\nThe mass of fine roots. More roots take up more water and nitrogen."),
                ("Stored sugar", Stat::Stored, "Stored sugar\nSugar and starch kept in the roots. It carries the plant through nights, dry days and winter, and pushes out new growth in spring."),
                ("Nitrogen", Stat::Nitrogen, "Nitrogen\nNitrogen held in the plant. Leaves need it to make sugar; without it they turn yellow."),
            ] {
                p.spawn((row(), RelativeCursorPosition::default(), Tip(tip.into()))).with_children(|r| {
                    r.spawn((Text::new(label), font(TYPE_BODY), TextColor(MUTED)));
                    r.spawn((Text::new(""), font(TYPE_BODY), TextColor(TEXT), StatValue(stat)));
                });
            }
            p.spawn(Node { height: px(6), ..default() });
            for (label, kind, col, tip) in [
                ("Water", MeterKind::Water, Color::srgb(0.35, 0.60, 0.90), "Water\nHow well the roots keep up with what the leaves lose. Low: the leaves droop and the stomata close."),
                ("Sugar", MeterKind::Sugar, Color::srgb(0.95, 0.75, 0.30), "Sugar\nSugar in stems and roots compared to the plant's size. Low: growth slows and branches may be shed."),
                ("Nitrogen", MeterKind::Nitrogen, Color::srgb(0.45, 0.75, 0.40), "Nitrogen\nNitrogen compared to what the leaves need. Low: the leaves turn yellow and earn less."),
            ] {
                p.spawn((row(), RelativeCursorPosition::default(), Tip(tip.into()))).with_children(|r| {
                    r.spawn((Text::new(label), font(TYPE_BODY), TextColor(MUTED)));
                    r.spawn((Node { width: px(150), height: px(8), ..default() }, BackgroundColor(FIELD_FILL))).with_children(|b| {
                        b.spawn((Node { width: percent(50), height: percent(100), ..default() }, BackgroundColor(col), Meter(kind)));
                    });
                });
            }
            p.spawn(Node { height: px(6), ..default() });
            for (label, s, tip) in [
                ("Stomata", Slider::Stomata, "Stomata\nHow far the pores in the leaves open. Open: more sugar, more water lost. Closed: saves water, earns less.\nDrag the bar. Keys: [ closes, ] opens"),
                ("Roots", Slider::Roots, "Roots\nWhere new growth goes. Left: shoots and leaves. Right: roots. The middle is your seed's own balance.\nDrag the bar. Keys: ; shoots, ' roots"),
            ] {
                p.spawn((row(), RelativeCursorPosition::default(), Tip(tip.into()))).with_children(|r| {
                    r.spawn((Text::new(label), font(TYPE_BODY), TextColor(MUTED)));
                    r.spawn((
                        Node { width: px(150), height: px(14), border: UiRect::all(px(1)), ..default() },
                        BackgroundColor(FIELD_FILL),
                        BorderColor::all(PANEL_EDGE),
                        RelativeCursorPosition::default(),
                        s,
                    ))
                    .with_children(|b| {
                        b.spawn((Node { width: percent(50), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.55, 0.78, 0.45)), SliderFill(s)));
                    });
                });
            }
        });

    // Bottom-left: event log.
    commands.spawn((
        panel_node(Node { position_type: PositionType::Absolute, bottom: px(10), left: px(10), width: px(480), padding: UiRect::all(px(10)), ..default() }),
        Hud,
        children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), LogText)],
    ));

    // Right, under the bar: what the map colours mean (only while a map view is on).
    commands.spawn((
        panel_node(Node { position_type: PositionType::Absolute, top: px(BAR_H + 10.0), right: px(10), width: px(240), padding: UiRect::all(px(10)), ..default() }),
        Visibility::Hidden,
        LegendPanel,
        Hud,
        children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), LegendText)],
    ));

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

fn show_hud(phase: Res<Phase>, mut q: Query<&mut Visibility, (With<Hud>, Without<LegendPanel>, Without<PausedBanner>)>) {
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

fn update_buttons(sim: Res<Sim>, clock: Res<Clock>, mode: Res<MapMode>, layer: Res<super::Layer>, mut q: Query<(&mut Btn, &mut Tip, &Children)>, mut labels: Query<&mut Text, With<BtnLabel>>) {
    for (mut b, mut tip, children) in &mut q {
        let on = match b.action {
            Action::Pause => !clock.paused,
            Action::Speed(n) => clock.speed == n,
            Action::Map(m) => *mode == m,
            Action::Layer(l) => *layer == l,
            Action::Autopilot => sim.0.autopilot,
            _ => continue,
        };
        if b.on != on {
            b.on = on;
        }
        if b.action == Action::Autopilot {
            let t = if sim.0.autopilot {
                "Autopilot (on)\nThe autopilot makes your plant's daily choices: stomata, roots or shoots, buds and pruning. Each choice and its reason goes in the log. Touching a control yourself turns it off.\nKey: P"
            } else {
                "Autopilot (off)\nTurn it on to let the autopilot make your plant's daily choices while you watch. Each choice and its reason goes in the log. It stays on next time if you leave it on.\nKey: P"
            };
            if tip.0 != t {
                tip.0 = t.to_string();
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
        Query<(&mut Text, &StatValue)>,
        Query<&mut Text, With<LogText>>,
        Query<&mut Text, With<LegendText>>,
        Query<&mut Text, With<ToastText>>,
        Query<&mut Text, With<DeadText>>,
    )>,
    mut vis: ParamSet<(Query<&mut Visibility, With<LegendPanel>>, Query<&mut Visibility, With<PausedBanner>>)>,
    mut meters: Query<(&mut Node, &Meter)>,
) {
    let w = &sim.0;
    let c = &w.climate;
    let hour = clock.hour();
    let weather = if c.rain > 0.5 { format!("rain {:.0} mm", c.rain) } else if c.cloud > 0.6 { "cloudy".into() } else { "clear".into() };
    if let Ok(mut t) = texts.p0().single_mut() {
        t.0 = format!(
            "Year {}, {} {}   {:02}:{:02}   {:.0} C, {}",
            c.year(),
            c.season().name(),
            c.day_of_year(),
            hour as u32,
            (hour.fract() * 60.0) as u32,
            c.temp,
            weather
        );
    }
    let p = &w.player;
    if let Ok(mut t) = texts.p1().single_mut() {
        t.0 = w.player_name.clone();
    }
    if let Ok(mut t) = texts.p6().single_mut() {
        t.0 = if p.alive { String::new() } else { "Your plant has died.".into() };
    }
    let r = &p.report;
    for (mut t, s) in &mut texts.p2() {
        t.0 = match s.0 {
            Stat::Height => format!("{:.2} m", p.height()),
            Stat::Leaves => p.leaf_count().to_string(),
            Stat::LeafArea => format!("{:.0} cm2", (p.leaf_area() * 10_000.0).max(0.0)),
            Stat::Sugar => format!("{:.3} g", r.gross),
            Stat::Upkeep => format!("{:.3} g", r.respiration),
            Stat::Roots => format!("{:.2} g", p.root_mass),
            Stat::Stored => format!("{:.2} g", p.root_sugar),
            Stat::Nitrogen => format!("{:.0} mg", p.n_pool * 1000.0),
        };
    }
    if let Ok(mut t) = texts.p3().single_mut() {
        let lines: Vec<String> = w.events.iter().rev().take(5).map(|e| format!("Day {}: {}", e.day, e.text)).collect();
        t.0 = lines.join("\n");
    }
    let below = *layer == super::Layer::Below;
    let legend = match *mode {
        MapMode::Normal => None,
        MapMode::Light if below => Some("Light\nLight does not reach the soil.\nThe soil layers are shown plain."),
        MapMode::Light => Some("Light on the ground\ndark purple: deep shade\nyellow: full sun"),
        MapMode::Moisture => Some(if below { "Soil water, each layer\nbrown: dry\nblue: wet" } else { "Soil water\nbrown: dry\nblue: wet" }),
        MapMode::Nitrogen => Some(if below { "Soil nitrogen, each layer\npale: poor\ndeep green: rich" } else { "Soil nitrogen\npale: poor\ndeep green: rich" }),
    };
    if let Ok(mut t) = texts.p4().single_mut() {
        t.0 = legend.unwrap_or_default().to_string();
    }
    let playing = *phase == Phase::Playing;
    for mut v in &mut vis.p0() {
        *v = if legend.is_some() && playing { Visibility::Inherited } else { Visibility::Hidden };
    }
    for mut v in &mut vis.p1() {
        *v = if clock.paused && playing { Visibility::Inherited } else { Visibility::Hidden };
    }

    toast.timer = (toast.timer - time.delta_secs()).max(0.0);
    if let Ok(mut t) = texts.p5().single_mut() {
        t.0 = if toast.timer > 0.0 { toast.text.clone() } else { String::new() };
    }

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

/// One tooltip for everything: a control's tooltip first, else what the mouse is over in the world.
#[allow(clippy::too_many_arguments)]
fn tooltip(
    sim: Res<Sim>,
    hover: Res<Hover>,
    time: Res<Time>,
    windows: Query<&Window>,
    mut state: ResMut<TipState>,
    tips: Query<(Entity, &Tip, &RelativeCursorPosition, Option<&InheritedVisibility>)>,
    mut boxq: Query<(&mut Node, &mut Visibility, &ComputedNode), With<TooltipBox>>,
    mut text: Query<&mut Text, With<TooltipText>>,
) {
    let w = &sim.0;
    let p = &w.player;
    let ui_tip = hovered_tip(&time, &mut state, &tips);
    let info = ui_tip.or_else(|| match hover.target {
        HoverTarget::Leaf(i) => p.phytomers.get(i).and_then(|ph| ph.leaf.as_ref()).map(|l| {
            format!(
                "Leaf\nLight {}   Water {}\nEarns {:+.4} g sugar a day\nHealth {}   Nitrogen {}\nAge {:.0} days   Size {:.1} cm2",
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
                Bud::Dormant if ph.woken => "woken, grows when sugar allows",
                Bud::Dormant => "dormant. Click to wake it",
                Bud::Pinched => "pinched. Click to release it",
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

fn update_sliders(sim: Res<Sim>, mut q: Query<(&mut Node, &SliderFill)>) {
    for (mut n, f) in &mut q {
        let v = match f.0 {
            Slider::Stomata => sim.0.player.stomata,
            Slider::Roots => sim.0.player.root_priority,
        };
        n.width = percent(v * 100.0);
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
            }
            // Touching a control yourself hands the plant back to you.
            if w.autopilot {
                w.autopilot = false;
            }
        }
    }
}
