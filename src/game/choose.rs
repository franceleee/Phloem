//! Choosing your plant, laid out like Plant Studio: 1 a species from the library on the left
//! (filters, your Studio plants, the stock species), shown with its Structure (`PlantBody`) and
//! Life (`PlantWays`); 2 where it grows (biome, site, starting split); 3 one of three seeds
//! (individuals of that species), each with a preview of a season's growth and its tendencies.

use super::below::root_segments;
use super::plant_render::species_green;
use super::widgets::*;
use super::saves::{self, CurrentGame, Listed, SaveDir, WorldGen};
use super::{Clock, CrashNote, HomeRequest, Phase, Sim, Toast, DAY_SECONDS, MORNING};
use crate::files;
use crate::sim::biome::Biome;
use crate::sim::site::{Site, SproutStart};
use crate::sim::dna::Dna;
use crate::sim::plant::Plant;
use crate::sim::preview::{grow_preview_body, PREVIEW_DAYS};
use crate::sim::species::ways_summary;
use crate::sim::structure::{PlantBody, PlantWays};
use crate::sim::world::DEFAULT_NAME;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::ui::{RelativeCursorPosition, UiTransform};

pub struct ChoosePlugin;

impl Plugin for ChoosePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (rebuild, card_clicks, card_looks, type_name, actions, plant_button, menu_buttons));
    }
}

/// Where an offered seed card came from (so kept cards retain their real species & `PlantBody`).
#[derive(Clone, Debug)]
enum CardSource {
    Starter(usize),
    Catalog(usize),
    Custom(usize),
}

#[derive(Clone, Debug)]
struct CardIdentity {
    source: CardSource,
    binomial: String,
    common: String,
    body: PlantBody,
    ways: PlantWays,
}

impl CardIdentity {
    fn from_starter(idx: usize) -> Self {
        let s = &crate::sim::species::SPECIES[idx.min(crate::sim::species::SPECIES.len() - 1)];
        Self {
            source: CardSource::Starter(idx),
            binomial: s.binomial.to_string(),
            common: s.common.to_string(),
            body: s.body,
            ways: s.ways_struct(),
        }
    }

    fn from_dna_any(dna: &Dna) -> Self {
        let idx = crate::sim::species::closest(|g| dna.value(g));
        Self::from_starter(idx)
    }

    fn from_catalog(idx: usize, cat: &crate::sim::species::CatalogSpecies) -> Self {
        Self {
            source: CardSource::Catalog(idx),
            binomial: cat.binomial.to_string(),
            common: cat.common.to_string(),
            body: cat.body,
            ways: cat.ways_struct(),
        }
    }

    fn from_custom(idx: usize, cp: &crate::sim::custom::CustomPlant) -> Self {
        Self {
            source: CardSource::Custom(idx),
            binomial: cp.binomial.clone(),
            common: cp.common.clone(),
            body: cp.body,
            ways: cp.ways,
        }
    }

    fn label(&self) -> String {
        if self.common.is_empty() {
            self.binomial.clone()
        } else {
            format!("{}, {}", self.binomial, self.common)
        }
    }
}

/// The seed screen's state. `round` counts rerolls.
#[derive(Resource)]
pub struct ChooseState {
    pub round: u32,
    pub offers: Vec<Dna>,
    cards: Vec<CardIdentity>,
    previews: Vec<Plant>,
    pub selected: Option<usize>,
    /// Seeds ticked Keep: Reroll leaves them in place.
    kept: [bool; 3],
    pub name: String,
    dirty: bool,
    /// Showing the list of saved games instead of the seeds.
    loading: bool,
    games: Vec<Listed>,
    error: Option<String>,
    /// Showing the earlier points of this game (index into `games`).
    history_of: Option<usize>,
    points: Vec<(u32, std::path::PathBuf)>,
    /// That game's manual saves: (when, name, file).
    manual: Vec<(u64, String, std::path::PathBuf)>,
    /// A manual save whose Delete was clicked once; the second click deletes it.
    confirm_delete: Option<usize>,
    /// All named manual saves (`Save as`) across every game, shown right at the top of Load.
    all_manual: Vec<(u64, String, std::path::PathBuf)>,
    /// Confirmation index for deleting a top-level named manual save.
    confirm_delete_top_manual: Option<usize>,
    /// Confirmation index for deleting a regular saved game.
    confirm_delete_game: Option<usize>,
    /// The biome the new game starts in.
    pub biome: Biome,
    /// Where the seed sprouts (index into `Site::ALL`).
    pub site: usize,
    /// How the seed spends its starting sugar (index into `SproutStart::ALL`).
    pub start: usize,
    /// Optional species filter on the seed screen (`None` = any species).
    pub species: Option<usize>,
    /// Optional custom Plant Studio species selected on the seed screen.
    pub custom_species: Option<usize>,
    /// Optional standard-catalog species selected on the seed screen (index into `catalog`).
    pub catalog_species: Option<usize>,
    /// All 43 simulation-owned standard species available to play.
    catalog: Vec<crate::sim::species::CatalogSpecies>,
    /// Species list filter on the seed screen (index into `SPECIES_FILTERS`).
    pub filter: usize,
    /// True when the Load list was opened mid-game so Back/Esc returns to the running plant.
    return_to_playing: bool,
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
const PREVIEW_H: f32 = 150.0;
/// Share of the preview box above the ground line.
const ABOVE_SHARE: f32 = 0.66;

fn offer_seeds(world: &crate::sim::World, round: u32, species: Option<usize>) -> Vec<Dna> {
    if let Some(k) = species.filter(|&k| k < crate::sim::species::SPECIES.len()) {
        use rand::SeedableRng;
        let seed = world.seed ^ ((round as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ ((k as u64 + 1) << 20);
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let sp = &crate::sim::species::SPECIES[k];
        return (0..3).map(|_| sp.random_dna(&mut rng)).collect();
    }
    world.seed_offers(round)
}

fn offer_custom_seeds(world: &crate::sim::World, round: u32, cp: &crate::sim::custom::CustomPlant, idx: usize) -> Vec<Dna> {
    use rand::SeedableRng;
    let seed = world.seed ^ ((round as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ ((idx as u64 + 1) << 24);
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    (0..3).map(|_| cp.random_dna(&mut rng)).collect()
}

fn offer_catalog_seeds(world: &crate::sim::World, round: u32, cat: &crate::sim::species::CatalogSpecies, idx: usize) -> Vec<Dna> {
    use rand::SeedableRng;
    let seed = world.seed ^ ((round as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ ((idx as u64 + 1) << 28);
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    (0..3).map(|_| cat.random_dna(&mut rng)).collect()
}

fn setup(mut commands: Commands, sim: Res<Sim>, dir: Res<SaveDir>) {
    let offers = offer_seeds(&sim.0, 0, None);
    let cards: Vec<CardIdentity> = offers.iter().map(CardIdentity::from_dna_any).collect();
    let previews = offers
        .iter()
        .zip(&cards)
        .map(|(d, c)| grow_preview_body(d, c.body, PREVIEW_DAYS, sim.0.biome()))
        .collect();
    let games = dir.0.as_deref().map(saves::list).unwrap_or_default();
    let all_manual = dir.0.as_deref().map(saves::all_manual_saves).unwrap_or_default();
    commands.insert_resource(ChooseState { round: 0, offers, cards, previews, selected: None, kept: [false; 3], name: String::new(), dirty: true, loading: false, games, error: None, history_of: None, points: Vec::new(), manual: Vec::new(), confirm_delete: None, all_manual, confirm_delete_top_manual: None, confirm_delete_game: None, biome: sim.0.biome(), site: 0, start: 0, species: None, custom_species: None, catalog_species: None, catalog: crate::sim::species::standard_catalog(), filter: 0, return_to_playing: false });
}

impl ChooseState {
    pub fn refresh_from_studio(&mut self) {
        self.dirty = true;
    }
    /// There is a saved game Continue would open.
    /// The seeds on offer (for the smoke test).
    pub fn codes(&self) -> Vec<String> {
        self.offers.iter().map(|d| d.code.clone()).collect()
    }

    pub fn can_continue(&self) -> bool {
        self.games.iter().any(|g| matches!(g, Listed::Game(_)))
    }
}

fn game_label(h: &saves::SaveHead) -> String {
    let mut parts = Vec::new();
    if h.name == DEFAULT_NAME {
        parts.push(format!("{} ({})", h.name, saves::stamp(h.saved_at)));
    } else {
        parts.push(h.name.clone());
    }
    if !h.species.is_empty() {
        parts.push(h.species.clone());
    }
    if !h.biome.is_empty() {
        parts.push(h.biome.clone());
    }
    parts.push(format!("Year {}, {}", h.year, h.season));
    parts.push(saves::ago(h.saved_at));
    parts.join("  |  ")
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

fn rebuild(mut commands: Commands, phase: Res<Phase>, mut st: ResMut<ChooseState>, cache: Res<super::custom_tex::CustomOrganCache>, old: Query<Entity, With<Overlay>>) {
    if *phase != Phase::Choosing {
        for e in &old {
            commands.entity(e).despawn();
        }
        return;
    }
    if !st.dirty {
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

    if st.loading {
        // The Load view keeps its centred panel over the dimmed world.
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
                .with_children(|panel| spawn_games(panel, &st));
            });
        return;
    }
    spawn_seed_screen(&mut commands, &st, &cache, scale);
}

/// Species list filters on the seed screen, the same groups as Plant Studio's Library.
pub const SPECIES_FILTERS: [&str; 7] = ["All", "Trees", "Shrubs", "Palms", "Rosettes", "Vines", "Ferns"];

fn filter_matches(f: usize, body: PlantBody) -> bool {
    use crate::sim::structure::{GrowthForm, VectorKind};
    let fern = body.growth_form == GrowthForm::Rosette && body.tissue == VectorKind::Fibrous;
    match f {
        1 => body.growth_form == GrowthForm::Branching && body.is_tall(),
        2 => body.growth_form == GrowthForm::Branching && !body.is_tall(),
        3 => body.growth_form == GrowthForm::SingleCrown,
        4 => body.growth_form == GrowthForm::Rosette && !fern,
        5 => body.growth_form == GrowthForm::SingleTip,
        6 => fern,
        _ => true,
    }
}

/// The chosen species as the Studio shows it: name, Structure (PlantBody) and Life (PlantWays).
fn chosen_species(st: &ChooseState, cache: &super::custom_tex::CustomOrganCache) -> Option<(String, PlantBody, PlantWays, &'static str)> {
    if let Some(cp) = st.custom_species.and_then(|i| cache.registry.plants.get(i)) {
        let label = if cp.common.is_empty() { cp.binomial.clone() } else { format!("{}, {}", cp.binomial, cp.common) };
        return Some((label, cp.body, cp.ways, "your plant"));
    }
    if let Some(cat) = st.catalog_species.and_then(|i| st.catalog.get(i)) {
        return Some((format!("{}, {}", cat.binomial, cat.common), cat.body, cat.ways_struct(), "stock species"));
    }
    if let Some(sp) = st.species.and_then(|k| crate::sim::species::SPECIES.get(k)) {
        return Some((format!("{}, {}", sp.binomial, sp.common), sp.body, sp.ways_struct(), "stock species"));
    }
    None
}

fn sheet_line(parent: &mut ChildSpawnerCommands, head: &str, text: String, tip: &str) {
    parent
        .spawn((Node { column_gap: px(8), align_items: AlignItems::Center, ..default() }, RelativeCursorPosition::default(), Tip(tip.to_string())))
        .with_children(|r| {
            r.spawn((Text::new(head), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(64), min_width: px(64), ..default() }));
            r.spawn((Text::new(text), font(TYPE_SMALL), TextColor(TEXT)));
        });
}

/// The seed screen, laid out like Plant Studio: a species library on the left (filters, your
/// plants, the stock species), and on the right the chosen species' Structure and Life, where it
/// grows, its three seeds, and Plant.
fn spawn_seed_screen(commands: &mut Commands, st: &ChooseState, cache: &super::custom_tex::CustomOrganCache, scale: f32) {
    let name_tip = super::guide_text::tip("name");
    let replace = cache.registry.replaces_builtin_playable(st.biome);
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(0), bottom: px(0), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(10),
            Overlay,
        ))
        .with_children(|root| {
            // Top bar: title and the ways into other screens.
            root.spawn((
                Node { width: percent(100), padding: UiRect::axes(px(12), px(7)), column_gap: px(6), align_items: AlignItems::Center, border: UiRect::bottom(px(1)), ..default() },
                BackgroundColor(PANEL_FILL),
                BorderColor::all(PANEL_EDGE),
                Panel,
                RelativeCursorPosition::default(),
            ))
            .with_children(|bar| {
                bar.spawn((Text::new("Phloem"), font(TYPE_TITLE), TextColor(TEXT)));
                bar.spawn((Text::new(format!("Version {}", env!("CARGO_PKG_VERSION"))), font(TYPE_SMALL), TextColor(MUTED), Node { margin: UiRect::left(px(8)), ..default() }));
                bar.spawn(Node { flex_grow: 1.0, ..default() });
                bar.spawn(gbutton("Continue", Action::Continue));
                bar.spawn(gbutton("Load", Action::Load));
                bar.spawn(gbutton("Plant Studio", Action::OpenStudio));
                bar.spawn(gbutton("Settings", Action::Settings));
                bar.spawn(gbutton("Guide", Action::Guide));
            });

            root.spawn(Node { flex_grow: 1.0, width: percent(100), min_height: px(0), flex_direction: FlexDirection::Row, ..default() }).with_children(|body| {
                // Left: the species library.
                body.spawn((
                    Node { width: px(440), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::all(px(10)), row_gap: px(7), border: UiRect::right(px(1)), ..default() },
                    BackgroundColor(PANEL_FILL),
                    BorderColor::all(PANEL_EDGE),
                    Panel,
                    RelativeCursorPosition::default(),
                ))
                .with_children(|left| {
                    left.spawn((Text::new("1  Choose a species"), font(TYPE_TITLE), TextColor(TEXT)));
                    left.spawn((
                        Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(10)), row_gap: px(4), border: UiRect::all(px(1)), ..default() },
                        BackgroundColor(PANEL_FILL),
                        BorderColor::all(PANEL_EDGE),
                    ))
                    .with_children(|sheet| match chosen_species(st, cache) {
                        Some((label, body, ways, kind)) => {
                            sheet.spawn((Text::new(label), font(TYPE_TITLE), TextColor(TEXT)));
                            sheet.spawn((Text::new(format!("A {kind}. Each seed below is one individual: the genes differ a little inside the species' range.")), font(TYPE_SMALL), TextColor(MUTED)));
                            sheet_line(sheet, "Structure", format!("{}, {} stem, up to {:.1} m, {}", body.growth_form.name(), body.tissue.name().to_lowercase(), body.max_height_m, body.nutrients.label().to_lowercase()),
                                "Structure\nThe body, as on Plant Studio's Structure page: growth form (meristem rule), stem tissue, height ceiling and how it feeds.");
                            sheet_line(sheet, "Life", format!("{}; flowers {}", ways_summary(ways), season_words(ways.season)),
                                "Life\nWhat the body does, as on Plant Studio's Life page: pollination, how seeds travel, runners and flowering time.");
                            if body.growth_form == crate::sim::structure::GrowthForm::SingleCrown {
                                sheet.spawn((Text::new("One crown: it never branches, and you cannot wake its side buds."), font(TYPE_SMALL), TextColor(MUTED)));
                            }
                        }
                        None => {
                            sheet.spawn((Text::new("Any species"), font(TYPE_TITLE), TextColor(TEXT)));
                            sheet.spawn((Text::new("Three seeds of different species. Each card names its species, its Structure and its Life."), font(TYPE_SMALL), TextColor(MUTED)));
                        }
                    });

                    left.spawn(Node { column_gap: px(4), row_gap: px(4), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
                        for (i, lbl) in SPECIES_FILTERS.iter().enumerate() {
                            r.spawn(button(*lbl, Action::SpeciesFilter(i), format!("Show: {lbl}\nShows only {} in the species list.", if i == 0 { "every species".to_string() } else { lbl.to_lowercase() })));
                        }
                    });
                    left.spawn(Node { flex_grow: 1.0, min_height: px(0), flex_direction: FlexDirection::Row, column_gap: px(4), ..default() }).with_children(|wrap| {
                        let area = wrap
                            .spawn(scroll_area(Node { flex_grow: 1.0, row_gap: px(5), min_height: px(0), padding: UiRect::right(px(4)), ..default() }, true))
                            .with_children(|list| {
                                if !replace {
                                    list.spawn(button("Any species (a surprise)", Action::Species(None), "Any species\nThree seeds of different species, picked at random. Their names show on the cards."));
                                }
                                let mine: Vec<(usize, &crate::sim::custom::CustomPlant)> =
                                    cache.registry.plants.iter().enumerate().filter(|(_, cp)| cp.playable && filter_matches(st.filter, cp.body)).collect();
                                if !mine.is_empty() {
                                    list.spawn((Text::new("Your plants (Plant Studio)"), font(TYPE_BODY), TextColor(TEXT), Node { margin: UiRect::top(px(4)), ..default() }));
                                    for (i, cp) in mine {
                                        let tip = format!("{}\n{}.\n{}.\nMade in Plant Studio by {}.", cp.binomial, cp.body.summary(), ways_summary(cp.ways), cp.author);
                                        list.spawn(Node { column_gap: px(6), row_gap: px(2), flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                            r.spawn(button(cp.binomial.clone(), Action::CustomSpecies(i), tip));
                                            r.spawn((Text::new(cp.body.ui_label()), font(TYPE_SMALL), TextColor(MUTED)));
                                        });
                                    }
                                }
                                list.spawn((Text::new("Stock species"), font(TYPE_BODY), TextColor(TEXT), Node { margin: UiRect::top(px(4)), ..default() }));
                                if replace {
                                    list.spawn((
                                        Text::new("Hidden: your plant pack replaces the stock species in this biome (Plant Studio, Library, Pack)."),
                                        font(TYPE_SMALL),
                                        TextColor(MUTED),
                                    ));
                                } else {
                                    let mut shown = 0;
                                    for (i, cat) in st.catalog.iter().enumerate() {
                                        if !filter_matches(st.filter, cat.body) {
                                            continue;
                                        }
                                        shown += 1;
                                        let tip = format!("{}, {}\n{}.\n{}.", cat.binomial, cat.common, cat.body.summary(), cat.ways());
                                        list.spawn(Node { column_gap: px(6), row_gap: px(2), flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                            r.spawn(button(format!("{} ({})", cat.binomial, cat.common), Action::CatalogSpecies(i), tip));
                                            r.spawn((Text::new(cat.body.ui_label()), font(TYPE_SMALL), TextColor(MUTED)));
                                        });
                                    }
                                    if shown == 0 {
                                        list.spawn((Text::new("No stock species of this kind."), font(TYPE_SMALL), TextColor(MUTED)));
                                    }
                                }
                            })
                            .id();
                        wrap.spawn(scroll_bar(area));
                    });
                });

                // Right: the chosen species, where it grows, its seeds, and Plant.
                body.spawn((
                    Node { flex_grow: 1.0, height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::all(px(14)), row_gap: px(10), ..default() },
                    BackgroundColor(PANEL_FILL),
                    Panel,
                    RelativeCursorPosition::default(),
                ))
                .with_children(|right| {
                    right.spawn((Text::new("2  Where it grows"), font(TYPE_TITLE), TextColor(TEXT)));
                    right.spawn(Node { column_gap: px(6), row_gap: px(6), align_items: AlignItems::Center, flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
                        row.spawn((Text::new("Place"), font(TYPE_BODY), TextColor(MUTED), Node { width: px(48), ..default() }));
                        for (i, b) in Biome::ALL.iter().enumerate() {
                            row.spawn(gbutton(b.name(), Action::Biome(i)));
                        }
                        row.spawn((Text::new("Site"), font(TYPE_BODY), TextColor(MUTED), Node { margin: UiRect::new(px(14), px(4), px(0), px(0)), ..default() }));
                        for (i, s) in Site::ALL.iter().enumerate() {
                            row.spawn(gbutton(s.name(), Action::Site(i)));
                        }
                    });
                    right.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
                        row.spawn((Text::new("Start"), font(TYPE_BODY), TextColor(MUTED), Node { width: px(48), ..default() }));
                        for (i, s) in SproutStart::ALL.iter().enumerate() {
                            row.spawn(gbutton(s.name(), Action::Start(i)));
                        }
                    });

                    right.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|row| {
                        row.spawn((Text::new("3  Pick a seed"), font(TYPE_TITLE), TextColor(TEXT)));
                        row.spawn(gbutton("Reroll", Action::Reroll));
                        row.spawn(Node { flex_grow: 1.0, ..default() });
                        row.spawn((Text::new("Name"), font(TYPE_BODY), TextColor(MUTED)));
                        row.spawn((
                            Node { width: px(240), height: px(CONTROL_HEIGHT), padding: UiRect::axes(px(8), px(0)), border: UiRect::all(px(1)), align_items: AlignItems::Center, ..default() },
                            BackgroundColor(FIELD_FILL),
                            BorderColor::all(PANEL_EDGE),
                            RelativeCursorPosition::default(),
                            Tip(name_tip.clone()),
                            children![(Text::new(""), font(TYPE_BODY), TextColor(TEXT), NameText)],
                        ));
                        row.spawn(gbutton("Plant", Action::Plant));
                    });
                    right.spawn(Node { column_gap: px(14), row_gap: px(14), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
                        for (i, dna) in st.offers.iter().enumerate() {
                            spawn_card(row, i, dna, &st.cards[i], &st.previews[i], scale, st.kept[i]);
                        }
                    });
                });
            });
        });
}

fn season_words(s: crate::sim::species::Season) -> &'static str {
    use crate::sim::species::Season;
    match s {
        Season::Growing => "any time in the growing season",
        Season::WetStart => "as the rains (or spring) begin",
        Season::AfterDry => "when the rains return after a dry spell",
        Season::Once => "once in its life, then it dies",
    }
}

/// The Load view: every saved game, newest first. Unreadable files are shown greyed out with the
/// reason in their tooltip, and are never changed.
fn spawn_games(panel: &mut ChildSpawnerCommands, st: &ChooseState) {
    if let Some(Listed::Game(h)) = st.history_of.and_then(|i| st.games.get(i)) {
        panel.spawn((Text::new(format!("Saves of {}", h.name)), font(TYPE_FIGURE), TextColor(TEXT)));
        panel.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(6), width: px(720), height: px(520), ..default() }).with_children(|wrap| {
            let area = wrap
                .spawn(scroll_area(Node { flex_grow: 1.0, row_gap: px(6), min_height: px(0), ..default() }, true))
                .with_children(|list| {
                    if !st.manual.is_empty() {
                        list.spawn((Text::new("Named saves"), font(TYPE_BODY), TextColor(MUTED)));
                    }
                    for (j, (when, name, _)) in st.manual.iter().enumerate() {
                        let tip = format!("{name}\nYour manual save from {}. Plays on from it as a separate copy; the save itself stays as it is.", saves::ago(*when));
                        let confirming = st.confirm_delete == Some(j);
                        list.spawn(Node { width: percent(100), column_gap: px(8), ..default() }).with_children(|row| {
                            row.spawn(button(format!("{name}  |  {}", saves::ago(*when)), Action::LoadManual(j), tip));
                            row.spawn(Node { flex_grow: 1.0, ..default() });
                            if confirming {
                                row.spawn(button("Delete for good", Action::DeleteManual(j), format!("Delete for good\nDeletes the manual save {name}. This cannot be undone.")));
                            } else {
                                row.spawn(button("Delete", Action::DeleteManual(j), format!("Delete\nDeletes the manual save {name}. Asks once more first.")));
                            }
                        });
                    }
                    list.spawn((Text::new("Earlier points"), font(TYPE_BODY), TextColor(MUTED)));
                    if st.points.is_empty() {
                        list.spawn((Text::new("No earlier points yet."), font(TYPE_BODY), TextColor(MUTED)));
                    }
                    for (j, (day, _)) in st.points.iter().enumerate() {
                        let tip = format!("{}\nPlays on from this point as a separate copy. The original game and its history stay as they are.", saves::point_label(*day));
                        list.spawn((Node { width: percent(100), ..default() }, children![button(saves::point_label(*day), Action::LoadPoint(j), tip)]));
                    }
                })
                .id();
            wrap.spawn(scroll_bar(area));
        });
        if let Some(e) = &st.error {
            panel.spawn((Text::new(e.clone()), font(TYPE_BODY), TextColor(Color::srgb(0.95, 0.55, 0.45))));
        }
        panel.spawn(Node { column_gap: px(10), ..default() }).with_children(|row| {
            row.spawn(Node { flex_grow: 1.0, ..default() });
            row.spawn(button("Back", Action::Back, "Back\nBack to your games."));
        });
        return;
    }
    panel.spawn((Text::new("Load game"), font(TYPE_FIGURE), TextColor(TEXT)));
    panel.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(6), width: px(760), height: px(520), ..default() }).with_children(|wrap| {
        let area = wrap
            .spawn(scroll_area(Node { flex_grow: 1.0, row_gap: px(6), min_height: px(0), ..default() }, true))
            .with_children(|list| {
                if !st.all_manual.is_empty() {
                    list.spawn((Text::new("Named saves (Save as)"), font(TYPE_BODY), TextColor(MUTED)));
                    for (j, (when, name, _)) in st.all_manual.iter().enumerate() {
                        let tip = format!("{name}\nYour named save from {} ({}). Plays on from it as a separate copy; the named save stays untouched.", saves::ago(*when), saves::stamp(*when));
                        let confirming = st.confirm_delete_top_manual == Some(j);
                        list.spawn(Node { width: percent(100), column_gap: px(8), ..default() }).with_children(|row| {
                            row.spawn(button(format!("{name}  |  {}  |  {}", saves::stamp(*when), saves::ago(*when)), Action::LoadTopManual(j), tip));
                            row.spawn(Node { flex_grow: 1.0, ..default() });
                            if confirming {
                                row.spawn(button("Delete for good", Action::DeleteTopManual(j), format!("Delete for good\nDeletes the named save {name}. This cannot be undone.")));
                            } else {
                                row.spawn(button("Delete", Action::DeleteTopManual(j), format!("Delete\nDeletes the named save {name}. Asks once more first.")));
                            }
                        });
                    }
                    list.spawn(Node { height: px(6), ..default() });
                }
                list.spawn((Text::new("All games (newest first)"), font(TYPE_BODY), TextColor(MUTED)));
                if st.games.is_empty() {
                    list.spawn((Text::new("No saved games yet."), font(TYPE_BODY), TextColor(MUTED)));
                }
                for (i, g) in st.games.iter().enumerate() {
                    match g {
                        Listed::Game(h) => {
                            let tip = format!("{}\nContinues this game where you left it, paused.", game_label(h));
                            let pts = saves::points(&h.path).len();
                            let man = saves::manual_saves(&h.path).len();
                            let n = pts + man;
                            let confirming = st.confirm_delete_game == Some(i);
                            list.spawn(Node { width: percent(100), column_gap: px(6), ..default() }).with_children(|row| {
                                row.spawn(button(game_label(h), Action::LoadGame(i), tip));
                                row.spawn(Node { flex_grow: 1.0, ..default() });
                                if n > 0 {
                                    row.spawn(button(format!("Saves ({n})"), Action::GameHistory(i), format!("Saves\n{man} manual saves and {pts} earlier points of {}. Click to see them and play on from one.", h.name)));
                                }
                                if confirming {
                                    row.spawn(button("Delete for good", Action::DeleteGame(i), format!("Delete for good\nDeletes {} and its history. This cannot be undone.", h.name)));
                                } else {
                                    row.spawn(button("Delete", Action::DeleteGame(i), format!("Delete\nDeletes {} and its history. Asks once more first.", h.name)));
                                }
                            });
                        }
                        Listed::Unreadable { path, why } => {
                            let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                            let tip = format!("{file}\nThis file cannot be loaded: {why}. It is left as it is.");
                            list.spawn((Node { width: percent(100), ..default() }, children![button(file.clone(), Action::LoadGame(i), tip)]));
                        }
                    }
                }
            })
            .id();
        wrap.spawn(scroll_bar(area));
    });
    if let Some(e) = &st.error {
        panel.spawn((Text::new(e.clone()), font(TYPE_BODY), TextColor(Color::srgb(0.95, 0.55, 0.45))));
    }
    panel.spawn(Node { column_gap: px(10), ..default() }).with_children(|row| {
        row.spawn(Node { flex_grow: 1.0, ..default() });
        let back_tip = if st.return_to_playing { "Back\nReturns to your current plant." } else { "Back\nBack to choosing a seed." };
        row.spawn(button("Back", Action::Back, back_tip));
    });
}

fn spawn_card(row: &mut ChildSpawnerCommands, i: usize, dna: &Dna, id: &CardIdentity, preview: &Plant, scale: f32, kept: bool) {
    let _ = kept; // shown by the Keep button's colour (menu_buttons)
    let green = species_green(dna.traits().hue);
    let card_tip = super::guide_text::tip("choose_seed");
    row.spawn((
        Node { width: px(CARD_W), flex_direction: FlexDirection::Column, padding: UiRect::all(px(11)), row_gap: px(4), border: UiRect::all(px(2)), ..default() },
        BackgroundColor(OVERLAY_FILL),
        BorderColor::all(OVERLAY_EDGE),
        RelativeCursorPosition::default(),
        Tip(card_tip),
        SeedCard(i),
        super::copy::Copyable,
    ))
    .with_children(|card| {
        // Preview: one season alone in good weather; ground line, shoot above, roots below.
        card.spawn((
            Node { width: px(PREVIEW_W), height: px(PREVIEW_H), overflow: Overflow::clip(), margin: UiRect::bottom(px(6)), ..default() },
            BackgroundColor(super::widgets::PREVIEW_PAPER),
            RelativeCursorPosition::default(),
            Tip(super::guide_text::tip("preview")),
        ))
        .with_children(|b| draw_preview(b, preview, scale, green));
        let m = crate::sim::moniker::of(dna);
        card.spawn(Node { align_items: AlignItems::Center, ..default() }).with_children(|r| {
            r.spawn((
                Text::new(format!("The {}", m.name)),
                font(TYPE_TITLE),
                TextColor(TEXT),
                RelativeCursorPosition::default(),
                Tip(format!("The {}\n{}\n{}", m.name, m.about, super::guide_text::tip("monikers").split_once('\n').map_or("", |x| x.1))),
            ));
            r.spawn(Node { flex_grow: 1.0, ..default() });
            r.spawn(gbutton("Keep", Action::KeepSeed(i)));
        });
        let label = id.label();
        let body_summary = id.body.summary();
        let ways_line = ways_summary(id.ways);
        card.spawn((
            Text::new(label.clone()),
            font(TYPE_SMALL),
            TextColor(TEXT),
            RelativeCursorPosition::default(),
            Tip(format!("{label}\n{body_summary}.\n{ways_line}.")),
        ));
        card.spawn((
            Text::new(format!("{} - {}", id.body.ui_label(), dna.summary())),
            font(TYPE_BODY),
            TextColor(MUTED),
            Node { margin: UiRect::bottom(px(2)), ..default() },
        ));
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
        BackgroundColor(super::widgets::PREVIEW_SOIL),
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

#[allow(clippy::too_many_arguments)]
fn type_name(time: Res<Time>, phase: Res<Phase>, mut keys: MessageReader<KeyboardInput>, held: Res<ButtonInput<KeyCode>>, mut clipboard: ResMut<bevy::clipboard::Clipboard>, mut st: ResMut<ChooseState>, mut text: Query<&mut Text, With<NameText>>, mut out: MessageWriter<Pressed>) {
    if *phase != Phase::Choosing {
        keys.clear();
        return;
    }
    let ctrl = held.pressed(KeyCode::ControlLeft) || held.pressed(KeyCode::ControlRight);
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
            // Ctrl+V pastes, Ctrl+C copies the name; other Ctrl keys type nothing.
            key if super::copy::ctrl_letter(key, ctrl, 'v') => {
                super::copy::paste_into(&mut st.name, NAME_MAX, &mut clipboard);
            }
            key if super::copy::ctrl_letter(key, ctrl, 'c') => {
                let _ = clipboard.set_text(st.name.clone());
            }
            _ if ctrl => {}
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
            "_GUIDE_"
        } else {
            "Plant\nPick a seed first: click one of the three."
        };
        let t = if t == "_GUIDE_" { super::guide_text::tip("plant") } else { t.to_string() };
        if tip.0 != t {
            tip.0 = t;
        }
    }
}

/// Continue is greyed out until there is a game to continue; its tooltip names that game.
fn menu_buttons(st: Res<ChooseState>, mut q: Query<(&mut Btn, &mut Tip)>) {
    let latest = st.games.iter().find_map(|g| if let Listed::Game(h) = g { Some(h) } else { None });
    for (mut b, mut tip) in &mut q {
        match b.action {
            Action::Continue => {
                let ready = latest.is_some();
                if b.enabled != ready {
                    b.enabled = ready;
                }
                let t = match latest {
                    Some(h) => format!("{}\n{}", super::guide_text::tip("continue"), game_label(h)),
                    None => "Continue\nNo saved games yet. Plant a seed: the game saves itself.".to_string(),
                };
                if tip.0 != t {
                    tip.0 = t;
                }
            }
            Action::LoadGame(i) => {
                let ok = matches!(st.games.get(i), Some(Listed::Game(_)));
                if b.enabled != ok {
                    b.enabled = ok;
                }
            }
            Action::KeepSeed(i) => {
                if b.on != st.kept[i] {
                    b.on = st.kept[i];
                }
            }
            Action::Biome(i) => {
                let on = Biome::ALL.get(i) == Some(&st.biome);
                if b.on != on {
                    b.on = on;
                }
            }
            Action::Site(i) => {
                let on = i == st.site;
                if b.on != on {
                    b.on = on;
                }
            }
            Action::Start(i) => {
                let on = i == st.start;
                if b.on != on {
                    b.on = on;
                }
            }
            Action::Species(s) => {
                let on = st.custom_species.is_none() && st.catalog_species.is_none() && s == st.species;
                if b.on != on {
                    b.on = on;
                }
            }
            Action::CustomSpecies(i) => {
                let on = st.custom_species == Some(i);
                if b.on != on {
                    b.on = on;
                }
            }
            Action::CatalogSpecies(i) => {
                let on = st.catalog_species == Some(i);
                if b.on != on {
                    b.on = on;
                }
            }
            Action::SpeciesFilter(i) => {
                let on = i == st.filter;
                if b.on != on {
                    b.on = on;
                }
            }
            Action::Reroll => {
                let any = st.kept.iter().any(|k| !k);
                if b.enabled != any {
                    b.enabled = any;
                }
                let t = if any { super::guide_text::tip("reroll") } else { "Reroll\nAll three seeds are kept. Untick Keep on one to reroll it.".to_string() };
                if tip.0 != t {
                    tip.0 = t;
                }
            }
            _ => {}
        }
    }
}

/// Start playing: shared by Plant, Continue and Load.
fn start_playing(commands: &mut Commands, phase: &mut Phase, sim: &mut Sim, crash: &mut CrashNote, home: &mut HomeRequest, overlay: &Query<Entity, With<Overlay>>) {
    if crash.0 {
        crash.0 = false;
        sim.0.log("The last session ended unexpectedly. Details are in phloem.log.".into());
    }
    *phase = Phase::Playing;
    home.0 = true;
    for e in overlay {
        commands.entity(e).despawn();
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
    dir: Res<SaveDir>,
    mut current: ResMut<CurrentGame>,
    mut world_gen: ResMut<WorldGen>,
    mut toast: ResMut<Toast>,
    cache: Res<super::custom_tex::CustomOrganCache>,
    keys: Res<ButtonInput<KeyCode>>,
    overlay: Query<Entity, With<Overlay>>,
) {
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let open_load_key = *phase == Phase::Playing && ctrl && keys.just_pressed(KeyCode::KeyL);
    let esc_back = *phase == Phase::Choosing && st.loading && keys.just_pressed(KeyCode::Escape);
    let mut events: Vec<Action> = pressed.read().map(|p| p.0).collect();
    if open_load_key {
        events.push(Action::Load);
    }
    if esc_back {
        events.push(Action::Back);
    }
    for a in events {
        if *phase != Phase::Choosing {
            match a {
                Action::Load => {
                    saves::save_now(&dir, &mut current, &sim.0, &clock, &mut toast);
                    clock.paused = true;
                    st.games = dir.0.as_deref().map(saves::list).unwrap_or_default();
                    st.all_manual = dir.0.as_deref().map(saves::all_manual_saves).unwrap_or_default();
                    st.loading = true;
                    st.history_of = None;
                    st.confirm_delete = None;
                    st.confirm_delete_top_manual = None;
                    st.confirm_delete_game = None;
                    st.return_to_playing = true;
                    st.error = None;
                    st.dirty = true;
                    *phase = Phase::Choosing;
                }
                Action::NewSeed => {
                    saves::save_now(&dir, &mut current, &sim.0, &clock, &mut toast);
                    clock.paused = true;
                    st.games = dir.0.as_deref().map(saves::list).unwrap_or_default();
                    st.all_manual = dir.0.as_deref().map(saves::all_manual_saves).unwrap_or_default();
                    st.loading = false;
                    st.history_of = None;
                    st.confirm_delete = None;
                    st.confirm_delete_top_manual = None;
                    st.confirm_delete_game = None;
                    st.return_to_playing = false;
                    st.error = None;
                    st.dirty = true;
                    *phase = Phase::Choosing;
                }
                _ => {}
            }
            continue;
        }
        let mut load = None;
        let mut from_point = false;
        match a {
            Action::Reroll => {
                st.round += 1;
                let fresh: Vec<(Dna, CardIdentity)> = if let Some((ci, cp)) = st.custom_species.and_then(|i| cache.registry.plants.get(i).map(|p| (i, p))) {
                    offer_custom_seeds(&sim.0, st.round, cp, ci)
                        .into_iter()
                        .map(|d| (d, CardIdentity::from_custom(ci, cp)))
                        .collect()
                } else if let Some((ci, cat)) = st.catalog_species.and_then(|i| st.catalog.get(i).map(|c| (i, c))) {
                    offer_catalog_seeds(&sim.0, st.round, cat, ci)
                        .into_iter()
                        .map(|d| (d, CardIdentity::from_catalog(ci, cat)))
                        .collect()
                } else {
                    let chosen = st.species;
                    offer_seeds(&sim.0, st.round, chosen)
                        .into_iter()
                        .map(|d| {
                            let id = match chosen {
                                Some(k) => CardIdentity::from_starter(k),
                                None => CardIdentity::from_dna_any(&d),
                            };
                            (d, id)
                        })
                        .collect()
                };
                for (i, (dna, id)) in fresh.into_iter().enumerate().take(st.offers.len()) {
                    if !st.kept[i] {
                        st.previews[i] = grow_preview_body(&dna, id.body, PREVIEW_DAYS, st.biome);
                        st.cards[i] = id;
                        st.offers[i] = dna;
                    }
                }
                if st.selected.is_some_and(|i| !st.kept[i]) {
                    st.selected = None;
                }
                st.dirty = true;
            }
            Action::Species(s) => {
                if s != st.species || st.custom_species.is_some() || st.catalog_species.is_some() {
                    st.species = s;
                    st.custom_species = None;
                    st.catalog_species = None;
                    let fresh = offer_seeds(&sim.0, st.round, st.species);
                    for (i, dna) in fresh.into_iter().enumerate().take(st.offers.len()) {
                        if !st.kept[i] {
                            let id = match st.species {
                                Some(k) => CardIdentity::from_starter(k),
                                None => CardIdentity::from_dna_any(&dna),
                            };
                            st.previews[i] = grow_preview_body(&dna, id.body, PREVIEW_DAYS, st.biome);
                            st.cards[i] = id;
                            st.offers[i] = dna;
                        }
                    }
                    if st.selected.is_some_and(|i| !st.kept[i]) {
                        st.selected = None;
                    }
                    st.dirty = true;
                }
            }
            Action::CustomSpecies(ci) => {
                if let Some(cp) = cache.registry.plants.get(ci) {
                    st.custom_species = Some(ci);
                    st.species = None;
                    st.catalog_species = None;
                    let fresh = offer_custom_seeds(&sim.0, st.round, cp, ci);
                    let id = CardIdentity::from_custom(ci, cp);
                    for (i, dna) in fresh.into_iter().enumerate().take(st.offers.len()) {
                        if !st.kept[i] {
                            st.previews[i] = grow_preview_body(&dna, id.body, PREVIEW_DAYS, st.biome);
                            st.cards[i] = id.clone();
                            st.offers[i] = dna;
                        }
                    }
                    if st.selected.is_some_and(|i| !st.kept[i]) {
                        st.selected = None;
                    }
                    st.dirty = true;
                }
            }
            Action::SpeciesFilter(f) => {
                st.filter = f.min(SPECIES_FILTERS.len() - 1);
                st.dirty = true;
            }
            Action::CatalogSpecies(ci) => {
                if let Some(cat) = st.catalog.get(ci).cloned() {
                    st.catalog_species = Some(ci);
                    st.species = None;
                    st.custom_species = None;
                    let fresh = offer_catalog_seeds(&sim.0, st.round, &cat, ci);
                    let id = CardIdentity::from_catalog(ci, &cat);
                    for (i, dna) in fresh.into_iter().enumerate().take(st.offers.len()) {
                        if !st.kept[i] {
                            st.previews[i] = grow_preview_body(&dna, id.body, PREVIEW_DAYS, st.biome);
                            st.cards[i] = id.clone();
                            st.offers[i] = dna;
                        }
                    }
                    if st.selected.is_some_and(|i| !st.kept[i]) {
                        st.selected = None;
                    }
                    st.dirty = true;
                }
            }
            Action::KeepSeed(i) => {
                st.kept[i] = !st.kept[i];
            }
            Action::Biome(i) => {
                let Some(&biome) = Biome::ALL.get(i) else { continue };
                if biome != sim.0.biome() {
                    // A new world in that biome, from the same seed: the same seeds stay on offer,
                    // their previews grow in the new biome's weather.
                    let autopilot = sim.0.autopilot;
                    sim.0 = crate::sim::World::new_in(sim.0.seed, biome);
                    sim.0.autopilot = autopilot;
                    world_gen.0 += 1;
                    st.biome = biome;
                    // The chosen site again in the new world (the clearing if it has no such spot).
                    if !Site::ALL.get(st.site).is_some_and(|s| sim.0.set_site(*s)) {
                        st.site = 0;
                    }
                    let previews = st
                        .offers
                        .iter()
                        .zip(&st.cards)
                        .map(|(d, c)| grow_preview_body(d, c.body, PREVIEW_DAYS, biome))
                        .collect();
                    st.previews = previews;
                    st.dirty = true;
                }
            }
            Action::Site(i) => {
                let Some(&site) = Site::ALL.get(i) else { continue };
                if i != st.site {
                    if sim.0.set_site(site) {
                        st.site = i;
                        world_gen.0 += 1;
                    } else {
                        st.error = Some(format!("This plot has no {} spot. Try another seed place or another site.", site.name().to_lowercase()));
                    }
                    st.dirty = true;
                }
            }
            Action::Start(i) => {
                if i < SproutStart::ALL.len() && i != st.start {
                    st.start = i;
                }
            }
            Action::Load => {
                st.games = dir.0.as_deref().map(saves::list).unwrap_or_default();
                st.all_manual = dir.0.as_deref().map(saves::all_manual_saves).unwrap_or_default();
                st.confirm_delete_top_manual = None;
                st.confirm_delete_game = None;
                st.loading = true;
                st.error = None;
                st.dirty = true;
            }
            Action::LoadTopManual(j) => {
                if let Some((_, _, p)) = st.all_manual.get(j) {
                    load = Some(p.clone());
                    from_point = true;
                }
            }
            Action::DeleteTopManual(j) => {
                if st.confirm_delete_top_manual != Some(j) {
                    st.confirm_delete_top_manual = Some(j);
                } else if let Some((_, name, p)) = st.all_manual.get(j).cloned() {
                    st.confirm_delete_top_manual = None;
                    match std::fs::remove_file(&p) {
                        Ok(()) => st.error = None,
                        Err(e) => {
                            let msg = format!("Could not delete the named save {name}: {e}");
                            files::log_line(&files::anonymize(&msg));
                            st.error = Some(msg);
                        }
                    }
                    st.all_manual = dir.0.as_deref().map(saves::all_manual_saves).unwrap_or_default();
                }
                st.dirty = true;
            }
            Action::DeleteGame(i) => {
                if st.confirm_delete_game != Some(i) {
                    st.confirm_delete_game = Some(i);
                } else if let Some(Listed::Game(h)) = st.games.get(i).cloned() {
                    st.confirm_delete_game = None;
                    match saves::delete_game(&h.path) {
                        Ok(()) => st.error = None,
                        Err(e) => {
                            files::log_line(&files::anonymize(&e));
                            st.error = Some(e);
                        }
                    }
                    st.games = dir.0.as_deref().map(saves::list).unwrap_or_default();
                    st.all_manual = dir.0.as_deref().map(saves::all_manual_saves).unwrap_or_default();
                }
                st.dirty = true;
            }
            Action::Back => {
                st.confirm_delete = None;
                if st.history_of.is_some() {
                    st.history_of = None;
                    st.error = None;
                    st.dirty = true;
                } else if st.return_to_playing {
                    st.return_to_playing = false;
                    st.loading = false;
                    st.error = None;
                    for e in &overlay {
                        commands.entity(e).despawn();
                    }
                    *phase = Phase::Playing;
                } else {
                    st.loading = false;
                    st.error = None;
                    st.dirty = true;
                }
            }
            Action::GameHistory(i) => {
                if let Some(Listed::Game(h)) = st.games.get(i) {
                    let path = h.path.clone();
                    st.points = saves::points(&path);
                    st.manual = saves::manual_saves(&path);
                    st.confirm_delete = None;
                    st.history_of = Some(i);
                    st.error = None;
                    st.dirty = true;
                }
            }
            Action::LoadPoint(j) => {
                if let Some((_, p)) = st.points.get(j) {
                    load = Some(p.clone());
                    from_point = true;
                }
            }
            Action::LoadManual(j) => {
                if let Some((_, _, p)) = st.manual.get(j) {
                    load = Some(p.clone());
                    from_point = true;
                }
            }
            Action::DeleteManual(j) => {
                if st.confirm_delete != Some(j) {
                    st.confirm_delete = Some(j);
                } else if let Some((_, name, p)) = st.manual.get(j).cloned() {
                    st.confirm_delete = None;
                    match std::fs::remove_file(&p) {
                        Ok(()) => st.error = None,
                        Err(e) => {
                            let msg = format!("Could not delete the manual save {name}: {e}");
                            files::log_line(&files::anonymize(&msg));
                            st.error = Some(msg);
                        }
                    }
                    if let Some(Listed::Game(h)) = st.history_of.and_then(|i| st.games.get(i)) {
                        let path = h.path.clone();
                        st.manual = saves::manual_saves(&path);
                    }
                }
                st.dirty = true;
            }
            Action::Continue => load = st.games.iter().find_map(|g| if let Listed::Game(h) = g { Some(h.path.clone()) } else { None }),
            Action::LoadGame(i) => {
                if let Some(Listed::Game(h)) = st.games.get(i) {
                    load = Some(h.path.clone());
                }
            }
            Action::Plant => {
                let Some(i) = st.selected else { continue };
                let dna = st.offers[i].clone();
                let card = st.cards[i].clone();
                let name = st.name.clone();
                let start = SproutStart::ALL.get(st.start).copied().unwrap_or_default();
                match card.source {
                    CardSource::Custom(ci) => {
                        if let Some(cp) = cache.registry.plants.get(ci) {
                            sim.0.plant_player_custom(cp, dna, &name, start);
                        } else {
                            sim.0.plant_player_with_start(dna, &name, start);
                        }
                    }
                    CardSource::Catalog(ci) => {
                        if let Some(cat) = st.catalog.get(ci) {
                            let slug = crate::sim::custom::sanitize_slug(cat.binomial);
                            if let Some(cp) = cache.registry.by_id(&slug) {
                                sim.0.plant_player_custom(cp, dna, &name, start);
                            } else {
                                sim.0.plant_player_catalog(cat, dna, &name, start);
                            }
                        } else {
                            sim.0.plant_player_with_start(dna, &name, start);
                        }
                    }
                    CardSource::Starter(k) => {
                        sim.0.plant_player_starter(k, dna, &name, start);
                    }
                }
                *clock = Clock { paused: true, speed: 1, into_day: DAY_SECONDS[0] * MORNING };
                // A new game: its own save file, written now so it shows in Load straight away.
                *current = CurrentGame { path: None, created: saves::now() };
                saves::save_now(&dir, &mut current, &sim.0, &clock, &mut toast);
                st.return_to_playing = false;
                st.loading = false;
                start_playing(&mut commands, &mut phase, &mut sim, &mut crash, &mut home, &overlay);
            }
            _ => {}
        }
        if let Some(path) = load {
            match saves::read_save(&path) {
                Ok((world, day_frac, created)) => {
                    sim.0 = world;
                    *clock = Clock { paused: true, speed: 1, into_day: DAY_SECONDS[0] * day_frac.clamp(0.0, 0.999) };
                    // An earlier point plays on as a separate copy with its own save.
                    *current = if from_point { CurrentGame { path: None, created: saves::now() } } else { CurrentGame { path: Some(path), created } };
                    if from_point {
                        saves::save_now(&dir, &mut current, &sim.0, &clock, &mut toast);
                    }
                    st.return_to_playing = false;
                    st.loading = false;
                    world_gen.0 += 1;
                    start_playing(&mut commands, &mut phase, &mut sim, &mut crash, &mut home, &overlay);
                }
                Err(why) => {
                    let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    let msg = format!("{file} {why}. The file is left as it is.");
                    files::log_line(&files::anonymize(&format!("Load failed: {msg}")));
                    st.error = Some(msg);
                    if !from_point {
                        st.games = dir.0.as_deref().map(saves::list).unwrap_or_default();
                        st.history_of = None;
                    }
                    st.loading = true;
                    st.dirty = true;
                }
            }
        }
    }
}
