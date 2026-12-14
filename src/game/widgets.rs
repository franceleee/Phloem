//! Shared look and behaviour of every HUD control, following the design language of Franz's
//! other apps (Lalim's DESIGN_GUIDE.md): real buttons (raised, lighter than the panel, an edge),
//! a tooltip on every control (its name on the first line, then what it does and its key),
//! short plain labels, square corners, one colour set and one type scale.
//! Colours: Phloem's own warm field-notebook set (deep forest ink, sepia edges, cream text) to match
//! the paper diorama, as AGENTS.md allows (Franz, 2026-12-10); the roles are the shared ones.

use super::MapMode;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// Panels: deep forest ink, a little see-through.
pub const PANEL_FILL: Color = Color::srgba(30.0 / 255.0, 34.0 / 255.0, 28.0 / 255.0, 0.93);
/// Panel edges: sepia, like the rule lines of an old field notebook.
pub const PANEL_EDGE: Color = rgb(104, 96, 74);
pub const OVERLAY_FILL: Color = rgb(40, 44, 36);
pub const OVERLAY_EDGE: Color = rgb(132, 120, 92);
pub const GRIP_FILL: Color = rgb(22, 25, 20);
pub const FIELD_FILL: Color = rgb(17, 19, 15);
pub const ON_FILL: Color = rgb(86, 90, 68);
pub const ON_GREEN: Color = Color::srgb(90.0 / 255.0, 224.0 / 255.0, 128.0 / 255.0);
pub const BUTTON: Color = rgb(60, 64, 52);
pub const BUTTON_HOVER: Color = rgb(77, 82, 66);
pub const BUTTON_DOWN: Color = rgb(47, 50, 41);
pub const BUTTON_EDGE: Color = rgb(116, 108, 84);
/// Text: warm cream, the colour of the cards' paper.
pub const TEXT: Color = Color::srgb(0.94, 0.90, 0.80);
pub const MUTED: Color = Color::srgb(0.72, 0.68, 0.58);
pub const DISABLED: Color = Color::srgb(0.50, 0.48, 0.42);
/// The seed screen's preview: the cards' cream paper, and their soil.
pub const PREVIEW_PAPER: Color = rgb(226, 216, 190);
pub const PREVIEW_SOIL: Color = rgb(112, 84, 58);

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
    /// Gaea: when the paper neighbours show flowers and fruit (Auto, On, Off).
    GaeaBloomMode,
    /// Gaea: one of the card-split numbers down (false) or up (true).
    GaeaBloomParam(usize, bool),
    /// Gaea: the card-split numbers back to their defaults.
    GaeaBloomDefaults,
    /// Gaea: save every card plain and as blooms only.
    GaeaBloomSave,
    SaveAs,
    ConfirmSaveAs,
    CancelSaveAs,
    LoadManual(usize),
    DeleteManual(usize),
    /// Seed screen: the biome a new game starts in (index into `Biome::ALL`).
    Biome(usize),
    /// Seed screen: where the seed sprouts (index into `Site::ALL`).
    Site(usize),
    /// Seed screen: how the seed splits its starting reserves (index into `SproutStart::ALL`).
    Start(usize),
    /// Seed screen: choose a species to offer seeds from (`None` = any species).
    Species(Option<usize>),
    /// Left panel: cycle the plan for the coming rest (Auto, Drop, Keep).
    RestPlan,
    /// Left panel: cycle the fungal contract focus (Nitrogen, Water, Kin, Intel).
    FungusDeal,
    /// Top bar: open or close the Neighbourhood ledger.
    Neighbours,
    /// Plant panel: fade the leaves to see the branches and aphids inside.
    InnerView,
    /// Plant panel: toggle extrafloral nectaries (Ant pact).
    AntPact,
    /// Plant panel: toggle nitrogen-fixing root nodules.
    Nodules,
    /// Plant panel: toggle carnivorous pitcher/dew traps on leaf tips.
    Carnivory,
    /// Plant panel: toggle parasitic root haustoria tapping overlapping neighbours.
    Parasite,
    /// Plant panel: emergency leaf drop (abscise shaded/infested leaves).
    EmergencyShed,
    /// Close the clicked neighbour's botanical species info card.
    CloseSpeciesCard,
    /// Propagation as a fork: take over this living plant of your lineage (by rival id).
    PlayOffspring(u32),
    /// Return to the seed choice screen from a running game (saving first).
    NewSeed,
    /// Save the current game and exit cleanly.
    QuitGame,
    /// Delete a saved game from the Load list (asks twice).
    DeleteGame(usize),
    /// Load a named manual save directly from the top of the Load list.
    LoadTopManual(usize),
    /// Delete a named manual save from the top of the Load list (asks twice).
    DeleteTopManual(usize),
    /// Toggle borderless fullscreen / windowed mode (also F11).
    ToggleFullscreen,
    /// Toggle ambient soundscape mute (also M).
    SoundMute,
    /// Set ambient soundscape volume (0..=100).
    SoundVolume(u8),
    /// Seed screen: open the Plant & Environment Studio.
    OpenStudio,
    /// Plant Studio: return to the seed screen.
    CloseStudio,
    /// Seed screen: choose a custom Plant Studio species (index into `CustomRegistry::plants`).
    CustomSpecies(usize),
    /// Seed screen: choose any of the 43 standard catalog species.
    CatalogSpecies(usize),
    /// Seed screen: open or close the full scrollable catalog species picker.
    /// Seed screen: filter the species list (index into `choose::SPECIES_FILTERS`).
    SpeciesFilter(usize),
    /// Plant Studio: load any of the 43 standard catalog species for live editing / re-texturing.
    StudioPickStock(usize),
    /// Plant Studio: filter the Stock Species browser (0 All, 1 Needs art, 2 Trees, 3 Palms, 4 Shrubs, 5 Herbs, 6 Ferns).
    StudioStockFilter(usize),
    /// Plant Studio: switch page (0 Library, 1 Structure, 2 Life, 3 Look, 4 Level).
    StudioTab(usize),
    /// Plant Studio: switch the sub-panel of the current page (Life, Look).
    StudioSubTab(usize),
    /// Plant Studio: raise (+1) or lower (-1) the height ceiling by a quarter.
    StudioAdjustHeight(i8),
    /// Plant Studio: toggle a feeding flag (0 epiphyte, 1 carnivorous, 2 parasitic).
    StudioToggleFeeding(usize),
    /// Plant Studio: a planned setting that is not built yet (index into `studio::PLANNED`).
    StudioPlanned(usize),
    /// Plant Studio: select a saved custom plant from the list.
    StudioSelectPlant(usize),
    /// Plant Studio: start a fresh blank custom plant.
    StudioNewPlant,
    /// Plant Studio: clone a built-in species into a custom plant.
    StudioCloneBuiltin(usize),
    /// Plant Studio: save the active plant to `plants/<id>/plant.json`.
    StudioSavePlant,
    /// Plant Studio: delete the active plant (two-click confirmation).
    StudioDeletePlant,
    /// Plant Studio: toggle global Replace Built-in vs Add to Built-in pack mode.
    StudioToggleReplace,
    /// Plant Studio: toggle whether this plant can be played as your seed.
    StudioTogglePlayable,
    /// Plant Studio: toggle whether this plant can spawn as a wild rival.
    StudioToggleRival,
    /// Plant Studio: toggle a biome tag on this plant.
    StudioTogglePlantBiome(usize),
    /// Plant Studio: cycle ecological ways of living.
    StudioCycleHabit,
    StudioCycleBodyPlan,
    StudioCyclePollination,
    StudioCycleTravel,
    StudioCycleRunners,
    StudioCycleSeason,
    StudioCycleVectorKind,
    /// Plant Studio: focus a text field for typing (0 binomial, 1 common, 2 author, 3 env name).
    StudioEditField(usize),
    /// Plant Studio: adjust one Morphology vector parameter (field index, delta -1 or +1).
    StudioAdjustMorph(usize, i8),
    /// Plant Studio: derive coherent physical DNA from the current Morphology vectors.
    StudioSyncDna,
    /// Plant Studio: adjust one SurfaceStyle colour channel (slot 0..6, rgb 0..3, delta -1 or +1).
    StudioAdjustColor(usize, usize, i8),
    /// Plant Studio: import & auto-cutout a leaf PNG/JPG from disk.
    StudioImportLeaf,
    /// Plant Studio: import a bark PNG/JPG from disk.
    StudioImportBark,
    /// Plant Studio: generate a procedural starter leaf PNG into `plants/<id>/leaf.png`.
    StudioGenLeaf,
    /// Plant Studio: generate a procedural starter bark PNG into `plants/<id>/bark.png`.
    StudioGenBark,
    /// Plant Studio: reload leaf/bark PNGs from disk.
    StudioReloadTex,
    /// Plant Studio: open `plants/<id>/` in the OS file explorer.
    StudioOpenFolder,
    /// Plant Studio: adjust one of the 21 DNA genes (slot 0..21, delta -1 or +1).
    StudioAdjustGene(usize, i8),
    /// Plant Studio: copy the plant's DNA code to the clipboard.
    StudioCopyDna,
    /// Plant Studio: paste a DNA code from the clipboard into the plant.
    StudioPasteDna,
    /// Plant Studio: set the live 3D growth preview age in days.
    StudioPreviewDays(u32),
    /// Plant Studio: switch the live 3D preview biome backdrop.
    StudioPreviewBiome(usize),
    /// Plant Studio: switch the live 3D preview time of day (0 Dawn, 1 Noon, 2 Dusk).
    StudioPreviewTime(usize),
    /// Plant Studio: switch the live 3D bloom/fruit preview (0 Off, 1 Buds, 2 Flowers, 3 Fruit).
    StudioPreviewBloom(usize),
    /// Plant Studio: switch the live 3D stress preview (0 Healthy, 1 Thirsty, 2 Low N, 3 Shaded).
    StudioPreviewStress(usize),
    /// Plant Studio: run the 5-biome natural selection survival test.
    StudioRunSurvival,
    /// Plant Studio: plant the current custom species immediately into a live game.
    StudioPlayThisPlant,
    /// Environment Studio: select, create, save, delete, or tune custom environment levels.
    StudioSelectEnv(usize),
    StudioNewEnv,
    StudioSaveEnv,
    StudioDeleteEnv,
    StudioCycleEnvBiome,
    StudioAdjustEnv(usize, i8),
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
            Action::FungusDeal => "fungus_deal",
            Action::Neighbours => "neighbours",
            Action::InnerView => "inner_view",
            Action::AntPact => "ant_pact",
            Action::Nodules => "nodules",
            Action::Carnivory => "carnivory",
            Action::Parasite => "parasite",
            Action::EmergencyShed => "emergency_shed",
            Action::CloseSpeciesCard => "species_card",
            Action::PlayOffspring(_) => "play_offspring",
            Action::NewSeed => "new_seed",
            Action::QuitGame => "quit_game",
            Action::ToggleFullscreen => "fullscreen",
            Action::SoundMute | Action::SoundVolume(_) => "ambience_sound",
            Action::Map(MapMode::Normal) => "map_normal",
            Action::Map(MapMode::Light) => "map_light",
            Action::Map(MapMode::Moisture) => "map_water",
            Action::Map(MapMode::Nitrogen) => "map_nitrogen",
            Action::Layer(super::Layer::Above) => "above",
            Action::Layer(super::Layer::Below) => "below",
            Action::Reroll => "reroll",
            Action::Plant => "plant",
            Action::Save => "save",
            Action::SaveAs | Action::ConfirmSaveAs | Action::CancelSaveAs | Action::LoadManual(_) | Action::DeleteManual(_) | Action::LoadTopManual(_) | Action::DeleteTopManual(_) => "save_as",
            Action::Continue => "continue",
            Action::Load | Action::LoadGame(_) | Action::DeleteGame(_) | Action::Back => "load",
            Action::Guide | Action::GuideTopic(_) | Action::GuideEntry(_) => "guide",
            Action::Settings => "settings",
            Action::KeepSeed(_) => "keep_seed",
            Action::Biome(0) => "rainforest",
            Action::Biome(1) => "woodland",
            Action::Biome(2) => "desert",
            Action::Biome(3) => "wetland",
            Action::Biome(_) => "alpine",
            Action::Site(0) => "site_clearing",
            Action::Site(1) => "site_shade",
            Action::Site(_) => "site_rock",
            Action::Start(0) => "start_balanced",
            Action::Start(1) => "start_leaves",
            Action::Start(2) => "start_stem",
            Action::Start(_) => "start_roots",
            Action::Species(_) | Action::CatalogSpecies(_) | Action::SpeciesFilter(_) => "species",
            Action::Gaea | Action::GaeaToggle(_) | Action::GaeaFill(_) | Action::GaeaEvent(_) | Action::GaeaBloomMode | Action::GaeaBloomParam(..) | Action::GaeaBloomDefaults | Action::GaeaBloomSave => "gaea",
            Action::HistoryOption(_) | Action::ConfirmHistory | Action::CancelHistory | Action::GameHistory(_) | Action::LoadPoint(_) => "history",
            Action::OpenStudio
            | Action::CloseStudio
            | Action::CustomSpecies(_)
            | Action::StudioTab(_)
            | Action::StudioSubTab(_)
            | Action::StudioAdjustHeight(_)
            | Action::StudioToggleFeeding(_)
            | Action::StudioPlanned(_)
            | Action::StudioSelectPlant(_)
            | Action::StudioNewPlant
            | Action::StudioCloneBuiltin(_)
            | Action::StudioSavePlant
            | Action::StudioDeletePlant
            | Action::StudioToggleReplace
            | Action::StudioTogglePlayable
            | Action::StudioToggleRival
            | Action::StudioTogglePlantBiome(_)
            | Action::StudioCycleHabit
            | Action::StudioCycleBodyPlan
            | Action::StudioCyclePollination
            | Action::StudioCycleTravel
            | Action::StudioCycleRunners
            | Action::StudioCycleSeason
            | Action::StudioCycleVectorKind
            | Action::StudioEditField(_)
            | Action::StudioAdjustMorph(..)
            | Action::StudioSyncDna
            | Action::StudioAdjustColor(..)
            | Action::StudioImportLeaf
            | Action::StudioImportBark
            | Action::StudioGenLeaf
            | Action::StudioGenBark
            | Action::StudioReloadTex
            | Action::StudioOpenFolder
            | Action::StudioAdjustGene(..)
            | Action::StudioCopyDna
            | Action::StudioPasteDna
            | Action::StudioPreviewDays(_)
            | Action::StudioPreviewBiome(_)
            | Action::StudioPreviewTime(_)
            | Action::StudioPreviewBloom(_)
            | Action::StudioPreviewStress(_)
            | Action::StudioRunSurvival
            | Action::StudioPlayThisPlant
            | Action::StudioSelectEnv(_)
            | Action::StudioNewEnv
            | Action::StudioSaveEnv
            | Action::StudioDeleteEnv
            | Action::StudioCycleEnvBiome
            | Action::StudioAdjustEnv(..)
            | Action::StudioPickStock(_)
            | Action::StudioStockFilter(_) => "plant_studio",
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
        app.add_message::<Pressed>()
            .init_resource::<TipState>()
            .init_resource::<ScrollDrag>()
            .add_systems(Update, (button_looks, button_clicks, (scroll_input, scroll_bars).chain()));
    }
}

// ---------------------------------------------------------------------------------------------
// Scrolling: a panel area whose content is taller than the area scrolls with the mouse wheel
// over it, Page Up and Page Down, Ctrl+Home and Ctrl+End, and a scroll bar beside it (drag the
// thumb, or click the track to move a page), as in any Windows list or document.

/// A scroll area: its content moves up and down inside it.
#[derive(Component)]
pub struct Scrolls {
    /// Page Up / Page Down / Ctrl+Home / Ctrl+End act on it even when the mouse is elsewhere
    /// (the main text of an open panel, such as the Guide's page).
    pub keys: bool,
}

/// The track of a scroll bar, for the scroll area it belongs to.
#[derive(Component)]
pub struct ScrollTrack(pub Entity);

/// The thumb inside a scroll bar's track.
#[derive(Component)]
pub struct ScrollThumb;

/// The thumb being dragged: the track, and where on the thumb it was grabbed (0..1 of the track).
#[derive(Resource, Default)]
struct ScrollDrag(Option<(Entity, f32)>);

/// Scroll bar width, px.
pub const SCROLLBAR_W: f32 = 10.0;
/// Pixels one notch of the mouse wheel scrolls.
const WHEEL_STEP: f32 = 48.0;

/// A scroll area: lays its children out in a column and scrolls them vertically.
pub fn scroll_area(node: Node, keys: bool) -> impl Bundle {
    (
        Node { overflow: Overflow::scroll_y(), flex_direction: FlexDirection::Column, ..node },
        ScrollPosition::default(),
        RelativeCursorPosition::default(),
        Scrolls { keys },
    )
}

/// A scroll bar for `area`: put it beside the area, in the same row. Hidden while everything fits.
pub fn scroll_bar(area: Entity) -> impl Bundle {
    (
        Node { width: px(SCROLLBAR_W), flex_shrink: 0.0, border: UiRect::all(px(1)), ..default() },
        BackgroundColor(FIELD_FILL),
        BorderColor::all(BUTTON_EDGE),
        RelativeCursorPosition::default(),
        ScrollTrack(area),
        Tip("Scroll bar\nDrag it, click above or below it to move a page, or use the mouse wheel, Page Up and Page Down.".to_string()),
        children![(Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: percent(0), height: percent(100), ..default() }, BackgroundColor(BUTTON_HOVER), ScrollThumb)],
    )
}

/// Total content height and visible height (physical px), and the largest scroll (logical px).
fn scroll_extent(c: &ComputedNode) -> (f32, f32, f32) {
    let total = (c.content_size.y + c.padding.max_inset.y).max(c.size.y);
    let visible = c.size.y;
    (total, visible, ((total - visible) * c.inverse_scale_factor).max(0.0))
}

fn scroll_input(
    wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    mut areas: Query<(&Scrolls, &RelativeCursorPosition, &ComputedNode, &mut ScrollPosition, Option<&InheritedVisibility>)>,
) {
    use bevy::input::mouse::MouseScrollUnit;
    let lines = match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y * WHEEL_STEP,
        MouseScrollUnit::Pixel => wheel.delta.y,
    };
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    for (s, rel, c, mut pos, vis) in &mut areas {
        if !visible(vis) {
            continue;
        }
        let (_, visible_h, max) = scroll_extent(c);
        let page = (visible_h * c.inverse_scale_factor * 0.9).max(WHEEL_STEP);
        let mut y = pos.y;
        if rel.cursor_over() && lines != 0.0 {
            y -= lines;
        }
        if rel.cursor_over() || s.keys {
            if keys.just_pressed(KeyCode::PageDown) {
                y += page;
            }
            if keys.just_pressed(KeyCode::PageUp) {
                y -= page;
            }
            if ctrl && keys.just_pressed(KeyCode::Home) {
                y = 0.0;
            }
            if ctrl && keys.just_pressed(KeyCode::End) {
                y = max;
            }
        }
        let y = y.clamp(0.0, max);
        if (y - pos.y).abs() > 0.01 {
            pos.y = y;
        }
    }
}

/// Size and place each thumb, hide bars with nothing to scroll, and drag or page with the mouse.
fn scroll_bars(
    buttons: Res<ButtonInput<MouseButton>>,
    mut drag: ResMut<ScrollDrag>,
    mut tracks: Query<(Entity, &ScrollTrack, &RelativeCursorPosition, &Children, &mut Node), Without<ScrollThumb>>,
    mut thumbs: Query<&mut Node, With<ScrollThumb>>,
    mut areas: Query<(&ComputedNode, &mut ScrollPosition), With<Scrolls>>,
) {
    if !buttons.pressed(MouseButton::Left) {
        drag.0 = None;
    }
    for (track, t, rel, children, mut tnode) in &mut tracks {
        let Ok((c, mut pos)) = areas.get_mut(t.0) else { continue };
        let (total, visible_h, max) = scroll_extent(c);
        let show = max > 0.5;
        let want = if show { Display::Flex } else { Display::None };
        if tnode.display != want {
            tnode.display = want;
        }
        if !show {
            continue;
        }
        let h = (visible_h / total).clamp(0.05, 1.0);
        let top = |y: f32| (y / max).clamp(0.0, 1.0) * (1.0 - h);
        // The mouse: grab the thumb, or click the track to move a page.
        if let Some(n) = rel.normalized.map(|n| n.y + 0.5) {
            if buttons.just_pressed(MouseButton::Left) && rel.cursor_over() {
                let at = top(pos.y);
                if (at..=at + h).contains(&n) {
                    drag.0 = Some((track, n - at));
                } else {
                    let page = visible_h * c.inverse_scale_factor * 0.9;
                    pos.y = (pos.y + if n < at { -page } else { page }).clamp(0.0, max);
                }
            }
            if let Some((e, grab)) = drag.0 {
                if e == track && buttons.pressed(MouseButton::Left) && h < 1.0 {
                    let y = ((n - grab) / (1.0 - h)).clamp(0.0, 1.0) * max;
                    if (y - pos.y).abs() > 0.01 {
                        pos.y = y;
                    }
                }
            }
        }
        // Keep the stored position inside what the content allows.
        if pos.y > max {
            pos.y = max;
        }
        let (at, h) = (top(pos.y), h);
        for child in children.iter() {
            if let Ok(mut th) = thumbs.get_mut(child) {
                let (tp, hp) = (percent(at * 100.0), percent(h * 100.0));
                if th.top != tp || th.height != hp {
                    th.top = tp;
                    th.height = hp;
                }
            }
        }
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
