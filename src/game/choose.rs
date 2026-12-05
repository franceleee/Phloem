//! Choosing your seed: three seeds from random DNA, each with a preview of roughly what it grows
//! into in a season (above and below ground) and its tendencies in plain words. No species
//! names and no herb / shrub / tree labels: what the plant becomes is left open.

use super::below::root_segments;
use super::plant_render::species_green;
use super::widgets::*;
use super::{Clock, CrashNote, HomeRequest, Phase, Sim, DAY_SECONDS, MORNING};
use crate::sim::dna::Dna;
use crate::sim::plant::Plant;
use crate::sim::preview::{grow_preview, PREVIEW_DAYS};
use crate::sim::world::DEFAULT_NAME;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::ui::{RelativeCursorPosition, UiTransform};

pub struct ChoosePlugin;

impl Plugin for ChoosePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (rebuild, card_clicks, card_looks, type_name, actions, plant_button));
    }
}

/// The seed screen's state. `round` counts rerolls.
#[derive(Resource)]
pub struct ChooseState {
    pub round: u32,
    pub offers: Vec<Dna>,
    previews: Vec<Plant>,
    pub selected: Option<usize>,
    pub name: String,
    dirty: bool,
}

#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct SeedCard(usize);
#[derive(Component)]
struct NameText;

const NAME_MAX: usize = 24;
const CARD_W: f32 = 300.0;
const PREVIEW_W: f32 = 276.0;
const PREVIEW_H: f32 = 190.0;
/// Share of the preview box above the ground line.
const ABOVE_SHARE: f32 = 0.66;

fn setup(mut commands: Commands, sim: Res<Sim>) {
    let offers = sim.0.seed_offers(0);
    let previews = offers.iter().map(|d| grow_preview(d, PREVIEW_DAYS)).collect();
    commands.insert_resource(ChooseState { round: 0, offers, previews, selected: None, name: String::new(), dirty: true });
}

fn word(t: &crate::sim::dna::Tendency) -> &'static str {
    if t.value < 0.4 {
        t.low
    } else if t.value > 0.6 {
        t.high
    } else {
        "between"
    }
}

fn rebuild(mut commands: Commands, phase: Res<Phase>, mut st: ResMut<ChooseState>, old: Query<Entity, With<Overlay>>) {
    if !st.dirty || *phase != Phase::Choosing {
        return;
    }
    st.dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    // One scale for all three previews, so their sizes can be compared.
    let mut up = 0.05f32;
    let mut down = 0.05f32;
    let mut wide = 0.05f32;
    for p in &st.previews {
        up = up.max(p.height());
        down = down.max(p.root_depth());
        for (_, ph) in p.living() {
            wide = wide.max((ph.top().x - p.origin.x).abs()).max((ph.top().z - p.origin.z).abs());
        }
        wide = wide.max(p.root_radius());
    }
    let scale = (PREVIEW_H * ABOVE_SHARE * 0.9 / up).min(PREVIEW_H * (1.0 - ABOVE_SHARE) * 0.9 / down).min(PREVIEW_W * 0.45 / wide);

    let name_tip = format!("Name\nWhat your plant is called. Type to change it. Left empty, it is called {DEFAULT_NAME}.");
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(0), bottom: px(0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            GlobalZIndex(10),
            Panel,
            RelativeCursorPosition::default(),
            Overlay,
        ))
        .with_children(|root| {
            root.spawn((
                Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(18)), row_gap: px(14), border: UiRect::all(px(1)), ..default() },
                BackgroundColor(PANEL_FILL),
                BorderColor::all(PANEL_EDGE),
            ))
            .with_children(|panel| {
                panel.spawn((Text::new("Choose your seed"), font(TYPE_FIGURE), TextColor(TEXT)));
                panel.spawn(Node { column_gap: px(14), ..default() }).with_children(|row| {
                    for (i, dna) in st.offers.iter().enumerate() {
                        spawn_card(row, i, dna, &st.previews[i], scale);
                    }
                });
                panel.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                    row.spawn((Text::new("Name"), font(TYPE_BODY), TextColor(MUTED)));
                    row.spawn((
                        Node { width: px(240), height: px(CONTROL_HEIGHT), padding: UiRect::axes(px(8), px(0)), border: UiRect::all(px(1)), align_items: AlignItems::Center, ..default() },
                        BackgroundColor(FIELD_FILL),
                        BorderColor::all(PANEL_EDGE),
                        RelativeCursorPosition::default(),
                        Tip(name_tip.clone()),
                        children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), NameText)],
                    ));
                    row.spawn(Node { flex_grow: 1.0, ..default() });
                    row.spawn(button("Reroll", Action::Reroll, "Reroll\nThree new seeds to choose from."));
                    row.spawn(button("Plant", Action::Plant, ""));
                });
            });
        });
}

fn spawn_card(row: &mut ChildSpawnerCommands, i: usize, dna: &Dna, preview: &Plant, scale: f32) {
    let green = species_green(dna.traits().hue);
    let card_tip = "Seed\nClick to choose this seed. Its tendencies come from its DNA; your choices in the game shape the rest.".to_string();
    row.spawn((
        Node { width: px(CARD_W), flex_direction: FlexDirection::Column, padding: UiRect::all(px(11)), row_gap: px(4), border: UiRect::all(px(2)), ..default() },
        BackgroundColor(OVERLAY_FILL),
        BorderColor::all(OVERLAY_EDGE),
        RelativeCursorPosition::default(),
        Tip(card_tip),
        SeedCard(i),
    ))
    .with_children(|card| {
        // Preview: one season alone in good weather; ground line, shoot above, roots below.
        card.spawn((
            Node { width: px(PREVIEW_W), height: px(PREVIEW_H), overflow: Overflow::clip(), margin: UiRect::bottom(px(6)), ..default() },
            BackgroundColor(Color::srgb(0.16, 0.19, 0.24)),
            RelativeCursorPosition::default(),
            Tip("Preview\nRoughly how this seed grows in one season, alone in good weather, above and below ground. In the game, shade, dry spells, rivals and your choices change it.".into()),
        ))
        .with_children(|b| draw_preview(b, preview, scale, green));
        card.spawn((Text::new(dna.summary()), font(TYPE_TITLE), TextColor(TEXT), Node { margin: UiRect::bottom(px(4)), ..default() }));
        for t in dna.tendencies() {
            let tip = format!("{}\nFrom {} to {}. This seed: {}.", t.name, t.low, t.high, word(&t));
            card.spawn((
                Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(8), ..default() },
                RelativeCursorPosition::default(),
                Tip(tip),
            ))
            .with_children(|r| {
                r.spawn((Text::new(t.name), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(72), ..default() }));
                r.spawn((Node { width: px(96), height: px(6), ..default() }, BackgroundColor(FIELD_FILL))).with_children(|bar| {
                    bar.spawn((Node { width: percent(t.value * 100.0), height: percent(100), ..default() }, BackgroundColor(green)));
                });
                r.spawn((Text::new(word(&t)), font(TYPE_SMALL), TextColor(TEXT)));
            });
        }
    });
}

/// A side view of the preview plant drawn with small UI shapes: stems as thin bars, leaves as
/// dots, roots below the ground line.
fn draw_preview(b: &mut ChildSpawnerCommands, p: &Plant, scale: f32, green: Color) {
    let ground_y = PREVIEW_H * ABOVE_SHARE;
    let cx = PREVIEW_W * 0.5;
    let to_screen = |v: Vec3| Vec2::new(cx + (v.x - p.origin.x) * scale, ground_y - (v.y - p.origin.y) * scale);
    let bar = |b: &mut ChildSpawnerCommands, a: Vec2, c: Vec2, thick: f32, col: Color| {
        let d = c - a;
        let len = d.length();
        if len < 0.8 {
            return;
        }
        let mid = (a + c) * 0.5;
        b.spawn((
            Node { position_type: PositionType::Absolute, left: px(mid.x - len * 0.5), top: px(mid.y - thick * 0.5), width: px(len), height: px(thick), ..default() },
            BackgroundColor(col),
            UiTransform::from_rotation(Rot2::radians(d.y.atan2(d.x))),
        ));
    };
    // Soil below the ground line.
    b.spawn((
        Node { position_type: PositionType::Absolute, left: px(0), top: px(ground_y), width: percent(100), height: px(PREVIEW_H - ground_y), ..default() },
        BackgroundColor(Color::srgb(0.30, 0.22, 0.15)),
    ));
    for (a, c, r) in root_segments(p) {
        bar(b, to_screen(a), to_screen(c), (r * scale * 2.0).clamp(1.0, 4.0), Color::srgb(0.88, 0.82, 0.66));
    }
    for (_, ph) in p.living() {
        let thick = (ph.radius * 2.0 * scale * 1.6).clamp(1.0, 5.0);
        bar(b, to_screen(ph.base), to_screen(ph.top()), thick, Color::srgb(0.42, 0.50, 0.28));
    }
    for (_, ph) in p.living() {
        if let Some(l) = &ph.leaf {
            let at = to_screen(l.pos);
            let size = (l.area.sqrt() * scale * 0.9).clamp(2.5, 14.0);
            b.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(at.x - size * 0.5),
                    top: px(at.y - size * 0.35),
                    width: px(size),
                    height: px(size * 0.7),
                    border_radius: BorderRadius::all(percent(50)),
                    ..default()
                },
                BackgroundColor(green),
            ));
        }
    }
}

fn card_clicks(buttons: Res<ButtonInput<MouseButton>>, phase: Res<Phase>, q: Query<(&SeedCard, &RelativeCursorPosition)>, mut st: ResMut<ChooseState>) {
    if *phase != Phase::Choosing || !buttons.just_released(MouseButton::Left) {
        return;
    }
    for (c, rel) in &q {
        if rel.cursor_over() {
            st.selected = Some(c.0);
        }
    }
}

fn card_looks(st: Res<ChooseState>, mut q: Query<(&SeedCard, &RelativeCursorPosition, &mut BackgroundColor, &mut BorderColor)>) {
    for (c, rel, mut bg, mut edge) in &mut q {
        let picked = st.selected == Some(c.0);
        bg.0 = if rel.cursor_over() { BUTTON_DOWN } else { OVERLAY_FILL };
        *edge = BorderColor::all(if picked { ON_GREEN } else { OVERLAY_EDGE });
    }
}

fn type_name(time: Res<Time>, phase: Res<Phase>, mut keys: MessageReader<KeyboardInput>, mut st: ResMut<ChooseState>, mut text: Query<&mut Text, With<NameText>>, mut out: MessageWriter<Pressed>) {
    if *phase != Phase::Choosing {
        keys.clear();
        return;
    }
    for k in keys.read() {
        if k.state != ButtonState::Pressed {
            continue;
        }
        match &k.logical_key {
            Key::Backspace => {
                st.name.pop();
            }
            Key::Enter => {
                out.write(Pressed(Action::Plant));
            }
            _ => {
                if let Some(t) = &k.text {
                    for ch in t.chars().filter(|c| !c.is_control()) {
                        if st.name.chars().count() < NAME_MAX {
                            st.name.push(ch);
                        }
                    }
                }
            }
        }
    }
    let caret = if (time.elapsed_secs() * 2.0) as i64 % 2 == 0 { "|" } else { " " };
    if let Ok(mut t) = text.single_mut() {
        let want = format!("{}{caret}", st.name);
        if t.0 != want {
            t.0 = want;
        }
    }
}

fn plant_button(st: Res<ChooseState>, mut q: Query<(&mut Btn, &mut Tip)>) {
    for (mut b, mut tip) in &mut q {
        if b.action != Action::Plant {
            continue;
        }
        let ready = st.selected.is_some();
        if b.enabled != ready {
            b.enabled = ready;
        }
        let t = if ready {
            "Plant\nPuts the chosen seed in the ground. The game starts paused at the slowest speed.\nKey: Enter"
        } else {
            "Plant\nPick a seed first: click one of the three."
        };
        if tip.0 != t {
            tip.0 = t.to_string();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn actions(
    mut commands: Commands,
    mut pressed: MessageReader<Pressed>,
    mut phase: ResMut<Phase>,
    mut st: ResMut<ChooseState>,
    mut sim: ResMut<Sim>,
    mut clock: ResMut<Clock>,
    mut crash: ResMut<CrashNote>,
    mut home: ResMut<HomeRequest>,
    overlay: Query<Entity, With<Overlay>>,
) {
    for Pressed(a) in pressed.read() {
        if *phase != Phase::Choosing {
            continue;
        }
        match *a {
            Action::Reroll => {
                st.round += 1;
                st.offers = sim.0.seed_offers(st.round);
                st.previews = st.offers.iter().map(|d| grow_preview(d, PREVIEW_DAYS)).collect();
                st.selected = None;
                st.dirty = true;
            }
            Action::Plant => {
                let Some(i) = st.selected else { continue };
                let dna = st.offers[i].clone();
                let name = st.name.clone();
                sim.0.plant_player(dna, &name);
                if crash.0 {
                    crash.0 = false;
                    sim.0.log("The last session ended unexpectedly. Details are in phloem.log.".into());
                }
                *clock = Clock { paused: true, speed: 1, into_day: DAY_SECONDS[0] * MORNING };
                *phase = Phase::Playing;
                home.0 = true;
                for e in &overlay {
                    commands.entity(e).despawn();
                }
            }
            _ => {}
        }
    }
}
