//! Shared look and behaviour of every HUD control, following the design language of Franz's
//! other apps (Lalim's DESIGN_GUIDE.md): real buttons (raised, lighter than the panel, an edge),
//! a tooltip on every control (its name on the first line, then what it does and its key),
//! short plain labels, square corners, one colour set and one type scale.

use super::MapMode;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub const PANEL_FILL: Color = Color::srgba(25.0 / 255.0, 28.0 / 255.0, 35.0 / 255.0, 0.92);
pub const PANEL_EDGE: Color = Color::srgb(72.0 / 255.0, 78.0 / 255.0, 90.0 / 255.0);
pub const OVERLAY_FILL: Color = Color::srgb(33.0 / 255.0, 38.0 / 255.0, 49.0 / 255.0);
pub const OVERLAY_EDGE: Color = Color::srgb(98.0 / 255.0, 108.0 / 255.0, 126.0 / 255.0);
pub const GRIP_FILL: Color = Color::srgb(18.0 / 255.0, 20.0 / 255.0, 26.0 / 255.0);
pub const FIELD_FILL: Color = Color::srgb(14.0 / 255.0, 16.0 / 255.0, 21.0 / 255.0);
pub const ON_FILL: Color = Color::srgb(82.0 / 255.0, 88.0 / 255.0, 102.0 / 255.0);
pub const ON_GREEN: Color = Color::srgb(90.0 / 255.0, 224.0 / 255.0, 128.0 / 255.0);
pub const BUTTON: Color = Color::srgb(64.0 / 255.0, 67.0 / 255.0, 76.0 / 255.0);
pub const BUTTON_HOVER: Color = Color::srgb(82.0 / 255.0, 86.0 / 255.0, 97.0 / 255.0);
pub const BUTTON_DOWN: Color = Color::srgb(50.0 / 255.0, 52.0 / 255.0, 59.0 / 255.0);
pub const BUTTON_EDGE: Color = Color::srgb(100.0 / 255.0, 104.0 / 255.0, 116.0 / 255.0);
pub const TEXT: Color = Color::srgb(0.90, 0.91, 0.93);
pub const MUTED: Color = Color::srgb(0.62, 0.65, 0.70);
pub const DISABLED: Color = Color::srgb(0.45, 0.47, 0.51);

pub const TYPE_SMALL: f32 = 11.5;
pub const TYPE_BODY: f32 = 13.5;
pub const TYPE_TITLE: f32 = 16.5;
pub const TYPE_FIGURE: f32 = 22.0;
#[allow(dead_code)]
pub const TYPE_HERO: f32 = 34.0;
pub const CONTROL_HEIGHT: f32 = 26.0;
/// Seconds the mouse rests on a control before its tooltip shows.
const TIP_DELAY: f32 = 0.35;

pub fn font(size: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(size), ..default() }
}

/// What a button does when pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Pause,
    Speed(usize),
    Home,
    Autopilot,
    Map(MapMode),
    Layer(super::Layer),
    Reroll,
    Plant,
    Save,
    Continue,
    Load,
    LoadGame(usize),
    Back,
    Guide,
    GuideTopic(usize),
    GuideEntry(usize),
    Settings,
    HistoryOption(usize),
    ConfirmHistory,
    CancelHistory,
    GameHistory(usize),
    LoadPoint(usize),
    KeepSeed(usize),
    Gaea,
    GaeaToggle(usize),
    GaeaFill(usize),
    GaeaEvent(usize),
    SaveAs,
    ConfirmSaveAs,
    CancelSaveAs,
    LoadManual(usize),
    DeleteManual(usize),
    /// Seed screen: the biome a new game starts in (index into `Biome::ALL`).
    Biome(usize),
    /// Seed screen: where the seed sprouts (index into `Site::ALL`).
    Site(usize),
    /// Left panel: cycle the plan for the coming rest (Auto, Drop, Keep).
    RestPlan,
}

impl Action {
    /// The Guide entry that explains this control; its tooltip is taken from there.
    pub fn guide_key(self) -> &'static str {
        match self {
            Action::Pause => "play",
            Action::Speed(_) => "speed",
            Action::Home => "home",
            Action::Autopilot => "autopilot",
            Action::RestPlan => "rest_plan",
            Action::Map(MapMode::Normal) => "map_normal",
            Action::Map(MapMode::Light) => "map_light",
            Action::Map(MapMode::Moisture) => "map_water",
            Action::Map(MapMode::Nitrogen) => "map_nitrogen",
            Action::Layer(super::Layer::Above) => "above",
            Action::Layer(super::Layer::Below) => "below",
            Action::Reroll => "reroll",
            Action::Plant => "plant",
            Action::Save => "save",
            Action::SaveAs | Action::ConfirmSaveAs | Action::CancelSaveAs | Action::LoadManual(_) | Action::DeleteManual(_) => "save_as",
            Action::Continue => "continue",
            Action::Load | Action::LoadGame(_) | Action::Back => "load",
            Action::Guide | Action::GuideTopic(_) | Action::GuideEntry(_) => "guide",
            Action::Settings => "settings",
            Action::KeepSeed(_) => "keep_seed",
            Action::Biome(0) => "woodland",
            Action::Biome(_) => "rainforest",
            Action::Site(0) => "site_clearing",
            Action::Site(1) => "site_shade",
            Action::Site(_) => "site_rock",
            Action::Gaea | Action::GaeaToggle(_) | Action::GaeaFill(_) | Action::GaeaEvent(_) => "gaea",
            Action::HistoryOption(_) | Action::ConfirmHistory | Action::CancelHistory | Action::GameHistory(_) | Action::LoadPoint(_) => "history",
        }
    }
}

/// A button whose tooltip comes from its Guide entry.
pub fn gbutton(label: impl Into<String>, action: Action) -> impl Bundle {
    button(label, action, super::guide_text::tip(action.guide_key()))
}

/// A button. `on`: shown lit (green text on the "on" fill). `enabled`: greyed out when false
/// (its tooltip still shows, with the reason).
#[derive(Component)]
pub struct Btn {
    pub action: Action,
    pub on: bool,
    pub enabled: bool,
}

/// The tooltip of a control: name on the first line, then what it does.
#[derive(Component, Clone)]
pub struct Tip(pub String);

/// Something the mouse can be over (marks HUD panels so clicks do not reach the world).
#[derive(Component)]
pub struct Panel;

/// A button was pressed (on release, like Lalim's buttons).
#[derive(Message, Clone, Copy, Debug)]
pub struct Pressed(pub Action);

/// The text inside a button.
#[derive(Component)]
pub struct BtnLabel;

/// A button with a text label.
pub fn button(label: impl Into<String>, action: Action, tip: impl Into<String>) -> impl Bundle {
    (
        Node {
            height: px(CONTROL_HEIGHT),
            min_width: px(CONTROL_HEIGHT),
            padding: UiRect::axes(px(10), px(0)),
            border: UiRect::all(px(1)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(BUTTON),
        BorderColor::all(BUTTON_EDGE),
        RelativeCursorPosition::default(),
        Btn { action, on: false, enabled: true },
        Tip(tip.into()),
        children![(Text::new(label.into()), font(TYPE_BODY), TextColor(TEXT), TextLayout::default().with_no_wrap(), BtnLabel)],
    )
}

/// A square-cornered panel with the standard fill and a 1 px edge.
pub fn panel_node(node: Node) -> impl Bundle {
    (Node { border: UiRect::all(px(1)), ..node }, BackgroundColor(PANEL_FILL), BorderColor::all(PANEL_EDGE), Panel, RelativeCursorPosition::default())
}

pub struct WidgetsPlugin;

impl Plugin for WidgetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Pressed>().init_resource::<TipState>().add_systems(Update, (button_looks, button_clicks));
    }
}

fn visible(v: Option<&InheritedVisibility>) -> bool {
    v.is_none_or(|v| v.get())
}

fn button_looks(
    buttons: Res<ButtonInput<MouseButton>>,
    mut q: Query<(&Btn, &RelativeCursorPosition, &mut BackgroundColor, &mut BorderColor, &Children)>,
    mut labels: Query<&mut TextColor, With<BtnLabel>>,
) {
    for (b, rel, mut bg, mut edge, children) in &mut q {
        let over = rel.cursor_over() && b.enabled;
        let fill = if !b.enabled {
            BUTTON_DOWN
        } else if over && buttons.pressed(MouseButton::Left) {
            BUTTON_DOWN
        } else if over {
            BUTTON_HOVER
        } else if b.on {
            ON_FILL
        } else {
            BUTTON
        };
        bg.0 = fill;
        *edge = BorderColor::all(if b.on { ON_GREEN } else { BUTTON_EDGE });
        let text = if !b.enabled {
            DISABLED
        } else if b.on {
            ON_GREEN
        } else {
            TEXT
        };
        for c in children.iter() {
            if let Ok(mut t) = labels.get_mut(c) {
                t.0 = text;
            }
        }
    }
}

fn button_clicks(
    buttons: Res<ButtonInput<MouseButton>>,
    q: Query<(&Btn, &RelativeCursorPosition, Option<&InheritedVisibility>)>,
    mut out: MessageWriter<Pressed>,
) {
    if !buttons.just_released(MouseButton::Left) {
        return;
    }
    for (b, rel, vis) in &q {
        if b.enabled && rel.cursor_over() && visible(vis) {
            out.write(Pressed(b.action));
        }
    }
}

/// Which control the mouse rests on, and for how long.
#[derive(Resource, Default)]
pub struct TipState {
    pub entity: Option<Entity>,
    pub resting: f32,
}

/// The tooltip text of the control under the mouse, once it has rested there long enough.
pub fn hovered_tip(
    time: &Time,
    state: &mut TipState,
    q: &Query<(Entity, &Tip, &RelativeCursorPosition, Option<&InheritedVisibility>)>,
) -> Option<String> {
    let hit = q.iter().filter(|(_, _, r, v)| r.cursor_over() && visible(*v)).last();
    match hit {
        Some((e, tip, _, _)) => {
            if state.entity != Some(e) {
                state.entity = Some(e);
                state.resting = 0.0;
            }
            state.resting += time.delta_secs();
            (state.resting >= TIP_DELAY).then(|| tip.0.clone())
        }
        None => {
            state.entity = None;
            state.resting = 0.0;
            None
        }
    }
}
