//! Phloem Plant & Environment Studio: a live 3D plant and level creator built on Phloem's
//! renderer and physiology simulation.
//!
//! The Studio follows the Meristem-First model (AGENTS.md), one page per stage of building a
//! plant, chosen from a page bar along the bottom:
//! - Library: saved plants, the stock species, and the Add or Replace pack mode.
//! - 1 Structure (`PlantBody`): meristem type (`GrowthForm`), stem tissue (`VectorKind`), height
//!   ceiling, stem shape, feeding (`NutrientFlags`), and the shape genes.
//! - 2 Life (`PlantWays` and DNA): flowers and seeds, spread (seed travel, runners), habitat,
//!   and the physiology genes.
//! - 3 Look (visual skin): leaf and bark pictures, leaf size and bend, colours, neighbour drawing.
//! - Level: custom environments saved to `plants/environments/`.
//!
//! Settings that are not built in the game yet show as "planned" rows (`PLANNED`).

use super::custom_tex::{
    clipboard_get, clipboard_set, ensure_plant_folder, generate_bark_png, generate_leaf_png,
    import_and_cutout_leaf, import_bark, open_folder, pick_image_file, CustomOrganCache,
};
use super::saves::WorldGen;
use super::widgets::*;
use super::{Clock, HomeRequest, Layer, Phase, Sim, Toast, DAY_SECONDS};
use crate::sim::biome::Biome;
use crate::sim::bloom::{Flower, Stage};
use crate::sim::custom::{
    test_biome_survival, BiomeSurvival, CustomEnvironment, CustomPlant,
};
use crate::sim::genes::Gene;
use crate::sim::preview::grow_preview_body;
use crate::sim::species::{standard_catalog, CatalogSpecies, Pollination, Runners, Season, SeedTravel, SPECIES};
use crate::sim::structure::{GrowthForm, PlantBody, VectorKind};
use crate::sim::World;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub struct StudioPlugin;

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StudioState>().add_systems(
            Update,
            (
                rebuild_ui,
                handle_actions,
                type_fields,
                sync_studio_preview,
                hot_reload_textures,
            ),
        );
    }
}

#[derive(Component)]
struct StudioRoot;

#[derive(Resource)]
pub struct StudioState {
    pub plant: CustomPlant,
    pub env: CustomEnvironment,
    /// Page: 0 = Library, 1 = Structure, 2 = Life, 3 = Look, 4 = Level.
    pub tab: usize,
    /// Sub-panel of Life: 0 = Flowers & seeds, 1 = Spread, 2 = Habitat, 3 = DNA.
    pub life_sub: usize,
    /// Sub-panel of Look: 0 = Leaves, 1 = Bark, 2 = Colours, 3 = Neighbours.
    pub look_sub: usize,
    /// Cached list of all standard-lifestyle `FLORA` species (trees, palms, shrubs, herbs, ferns).
    pub catalog: Vec<CatalogSpecies>,
    /// Stock browser filter: 0 All, 1 Needs art, 2 Trees, 3 Palms, 4 Shrubs, 5 Herbs, 6 Ferns.
    pub stock_filter: usize,
    pub preview_days: u32,
    pub preview_biome: Biome,
    /// 0 = Dawn, 1 = Noon, 2 = Dusk.
    pub preview_time: usize,
    /// 0 = Off, 1 = Buds, 2 = Flowers, 3 = Fruit.
    pub preview_bloom: usize,
    /// 0 = Healthy, 1 = Thirsty, 2 = Low N, 3 = Shaded.
    pub preview_stress: usize,
    pub survival: Vec<BiomeSurvival>,
    /// Active text field being typed into: 0 = Binomial, 1 = Common, 2 = Author, 3 = Env Name.
    pub editing_field: Option<usize>,
    pub confirm_delete: bool,
    pub confirm_delete_env: bool,
    pub ui_dirty: bool,
    pub preview_dirty: bool,
    pub visual_dirty: bool,
    hot_reload_timer: f32,
    clone_cursor: usize,
}

impl Default for StudioState {
    fn default() -> Self {
        Self {
            plant: CustomPlant::clone_from_builtin(0),
            env: CustomEnvironment::from_biome(Biome::Rainforest),
            tab: 0,
            life_sub: 0,
            look_sub: 0,
            catalog: standard_catalog(),
            stock_filter: 0,
            preview_days: 180,
            preview_biome: Biome::Rainforest,
            preview_time: 1,
            preview_bloom: 2,
            preview_stress: 0,
            survival: Vec::new(),
            editing_field: None,
            confirm_delete: false,
            confirm_delete_env: false,
            ui_dirty: true,
            preview_dirty: true,
            visual_dirty: true,
            hot_reload_timer: 0.0,
            clone_cursor: 0,
        }
    }
}

impl StudioState {
    pub fn enter(&mut self, cache: &CustomOrganCache, biome: Biome) {
        if let Some(first) = cache.registry.plants.first() {
            self.plant = first.clone();
        }
        if let Some(first_env) = cache.registry.environments.first() {
            self.env = first_env.clone();
        } else {
            self.env = CustomEnvironment::from_biome(biome);
        }
        self.preview_biome = biome;
        self.editing_field = None;
        self.confirm_delete = false;
        self.confirm_delete_env = false;
        self.survival.clear();
        self.ui_dirty = true;
        self.preview_dirty = true;
    }
}

fn format_hex(c: [f32; 3]) -> String {
    format!(
        "#{:02X}{:02X}{:02X}",
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

fn rebuild_ui(
    mut commands: Commands,
    phase: Res<Phase>,
    mut st: ResMut<StudioState>,
    cache: Res<CustomOrganCache>,
    sim: Res<Sim>,
    old: Query<Entity, With<StudioRoot>>,
) {
    if *phase != Phase::Studio {
        for e in &old {
            commands.entity(e).despawn();
        }
        return;
    }
    if !st.ui_dirty {
        return;
    }
    st.ui_dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            GlobalZIndex(15),
            StudioRoot,
        ))
        .with_children(|root| {
            // Top bar: growth age, biome backdrop, light, bloom/stress preview, Play & Back.
            root.spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(10), px(6)),
                    column_gap: px(4),
                    row_gap: px(4),
                    align_items: AlignItems::Center,
                    flex_wrap: FlexWrap::Wrap,
                    border: UiRect::bottom(px(1)),
                    ..default()
                },
                BackgroundColor(PANEL_FILL),
                BorderColor::all(PANEL_EDGE),
                Panel,
                RelativeCursorPosition::default(),
            ))
            .with_children(|bar| {
                bar.spawn((Text::new("Plant Studio"), font(TYPE_TITLE), TextColor(TEXT)));

                // Growth timeline presets.
                for &(days, lbl) in &[(15u32, "15d"), (60, "60d"), (180, "6m"), (365, "1y"), (730, "2y"), (1460, "4y")] {
                    let text = if st.preview_days == days { format!("[{lbl}]") } else { lbl.to_string() };
                    bar.spawn(button(text, Action::StudioPreviewDays(days), format!("Growth preview: {lbl}\nSimulate your plant to day {days} so you can inspect its real 3D form.")));
                }
                bar.spawn(Node { width: px(2), ..default() });

                // Biome backdrop switcher.
                for (i, b) in Biome::ALL.iter().enumerate() {
                    let text = if st.preview_biome == *b { format!("[{}]", b.name()) } else { b.name().to_string() };
                    bar.spawn(button(
                        text,
                        Action::StudioPreviewBiome(i),
                        format!("Backdrop: {}\nPreview colour harmony and growth against {} ground and sky.", b.name(), b.name()),
                    ));
                }
                bar.spawn(Node { width: px(2), ..default() });

                // Time of day lighting.
                for (i, lbl) in ["Dawn", "Noon", "Dusk"].iter().enumerate() {
                    let text = if st.preview_time == i { format!("[{lbl}]") } else { (*lbl).to_string() };
                    bar.spawn(button(text, Action::StudioPreviewTime(i), format!("Lighting: {lbl}\nTest how your plant's colours and contrast read at {lbl}.")));
                }
                bar.spawn(Node { width: px(2), ..default() });

                // Bloom stage preview.
                let bloom_lbl = ["Blooms: Off", "Blooms: Buds", "Blooms: Open", "Blooms: Fruit"][st.preview_bloom.min(3)];
                bar.spawn(button(
                    bloom_lbl,
                    Action::StudioPreviewBloom((st.preview_bloom + 1) % 4),
                    "Preview flowers & fruit\nCycles Off, Buds, Open flowers, and Ripe fruit on your live 3D plant.",
                ));

                // Stress preview.
                let stress_lbl = ["State: Healthy", "State: Thirsty", "State: Low N", "State: Shaded"][st.preview_stress.min(3)];
                bar.spawn(button(
                    stress_lbl,
                    Action::StudioPreviewStress((st.preview_stress + 1) % 4),
                    "Preview stress tinting\nTests how your leaf art and colours respond to drought, nitrogen shortage, and shade.",
                ));

                bar.spawn(Node { flex_grow: 1.0, ..default() });
                bar.spawn(button(
                    "Play this plant",
                    Action::StudioPlayThisPlant,
                    "Play this plant\nSaves your plant and starts a live game with it right away in the chosen biome.",
                ));
                bar.spawn(button(
                    "Back",
                    Action::CloseStudio,
                    "Back\nReturns to the seed choice screen.",
                ));
            });

            // Main body: left inspector for the current page, right open 3D viewport.
            root.spawn(Node {
                flex_grow: 1.0,
                width: percent(100),
                min_height: px(0),
                flex_direction: FlexDirection::Row,
                ..default()
            })
            .with_children(|body| {
                body.spawn((
                    Node {
                        width: px(440),
                        height: percent(100),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(px(10)),
                        row_gap: px(7),
                        border: UiRect::right(px(1)),
                        ..default()
                    },
                    BackgroundColor(PANEL_FILL),
                    BorderColor::all(PANEL_EDGE),
                    Panel,
                    RelativeCursorPosition::default(),
                ))
                .with_children(|left| {
                    // Page title, then the plant being edited (shown on every page).
                    let (title, _) = PAGES[st.tab.min(PAGES.len() - 1)];
                    left.spawn((Text::new(title), font(TYPE_TITLE), TextColor(TEXT)));
                    if st.tab != PAGE_LEVEL {
                        build_plant_header(left, &st);
                    }

                    // Sub-panels of the current page.
                    let subs: &[(&str, &str)] = match st.tab {
                        PAGE_LIFE => &LIFE_SUBS,
                        PAGE_LOOK => &LOOK_SUBS,
                        _ => &[],
                    };
                    if !subs.is_empty() {
                        let cur = if st.tab == PAGE_LIFE { st.life_sub } else { st.look_sub };
                        left.spawn(Node { column_gap: px(4), row_gap: px(4), flex_wrap: FlexWrap::Wrap, border: UiRect::bottom(px(1)), padding: UiRect::bottom(px(6)), ..default() })
                            .insert(BorderColor::all(PANEL_EDGE))
                            .with_children(|tabs| {
                                for (i, (lbl, tip)) in subs.iter().enumerate() {
                                    let text = if cur == i { format!("[{lbl}]") } else { (*lbl).to_string() };
                                    tabs.spawn(button(text, Action::StudioSubTab(i), *tip));
                                }
                            });
                    }

                    // Scrollable page content.
                    left.spawn(Node { flex_grow: 1.0, min_height: px(0), flex_direction: FlexDirection::Row, column_gap: px(4), ..default() })
                        .with_children(|wrap| {
                            let area = wrap
                                .spawn(scroll_area(Node { flex_grow: 1.0, row_gap: px(7), min_height: px(0), padding: UiRect::right(px(4)), ..default() }, true))
                                .with_children(|content| match st.tab {
                                    PAGE_LIBRARY => build_page_library(content, &st, &cache),
                                    PAGE_STRUCTURE => build_page_structure(content, &st, &sim.0.player),
                                    PAGE_LIFE => build_page_life(content, &st),
                                    PAGE_LOOK => build_page_look(content, &st, &cache),
                                    _ => build_tab_environment(content, &st, &cache),
                                })
                                .id();
                            wrap.spawn(scroll_bar(area));
                        });
                });
            });

            // Page bar along the bottom, one page per stage of building the plant (like the page
            // bar of an editing suite): Library, then the three building panels, then Level.
            root.spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(10), px(6)),
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::top(px(1)),
                    ..default()
                },
                BackgroundColor(PANEL_FILL),
                BorderColor::all(PANEL_EDGE),
                Panel,
                RelativeCursorPosition::default(),
            ))
            .with_children(|bar| {
                for (i, (lbl, tip)) in PAGES.iter().enumerate() {
                    if i == PAGE_STRUCTURE || i == PAGE_LEVEL {
                        bar.spawn((Node { width: px(1), height: px(22), margin: UiRect::horizontal(px(6)), ..default() }, BackgroundColor(PANEL_EDGE)));
                    }
                    let text = if st.tab == i { format!("[{lbl}]") } else { (*lbl).to_string() };
                    bar.spawn(button(text, Action::StudioTab(i), *tip));
                }
            });
        });
}

/// Studio pages (the bottom page bar), in order.
const PAGE_LIBRARY: usize = 0;
const PAGE_STRUCTURE: usize = 1;
const PAGE_LIFE: usize = 2;
const PAGE_LOOK: usize = 3;
const PAGE_LEVEL: usize = 4;
const PAGES: [(&str, &str); 5] = [
    ("Library", "Library\nYour saved plants and every stock species. Pick one to edit, start a new plant, or choose whether your plants join or replace the stock ones."),
    ("1 Structure", "Panel 1: Structure\nThe plant's body, its wireframe: meristem type, stem tissue, height ceiling, stem shape, how it feeds, and the genes that shape its branching."),
    ("2 Life", "Panel 2: Life\nWhat the body does: flowers, pollination, seeds, runners, where it lives, and the rest of its DNA."),
    ("3 Look", "Panel 3: Look\nArt only: leaf and bark pictures, leaf size and bend, colours, and how wild neighbours of this species are drawn."),
    ("Level", "Level\nDesign custom environments (climate and soil), saved under plants/environments/."),
];
const LIFE_SUBS: [(&str, &str); 4] = [
    ("Flowers & seeds", "Flowers & seeds\nPollination, flowering time, flower shape, fruit, and the seed genes."),
    ("Spread", "Spread\nHow seeds travel and whether the plant spreads by runners, rhizomes or corms."),
    ("Habitat", "Habitat\nWhich biomes this species belongs to, and a survival test across all five."),
    ("DNA", "DNA\nThe physiology genes, plus copy and paste of the whole DNA code. Shape genes are on Structure; Leaf size and Hue on Look; seed genes on Flowers & seeds."),
];
const LOOK_SUBS: [(&str, &str); 4] = [
    ("Leaves", "Leaves\nLeaf picture, leaf size, width and how the blade bends."),
    ("Bark", "Bark\nBark picture for stems and the root flare."),
    ("Colours", "Colours\nLeaf, bark, petal, stamen, fruit and autumn colours, and the Hue gene."),
    ("Neighbours", "Neighbours\nHow wild plants of this species are drawn around you."),
];

/// Settings that belong in the Studio but are not built in the game yet. Each shows as a greyed
/// "planned" row in its panel; ROADMAP.md lists them under Plant Studio.
pub const PLANNED: [(&str, &str); 13] = [
    ("Plant group: flowering or cone-bearing", "Flowering plants (angiosperms) carry seeds inside a fruit; cone-bearing plants (gymnosperms: conifers, cycads) carry naked seeds on cone scales and have no petals or fruit. Spore plants already exist (Pollination: Spores)."),
    ("Flower type: tepals (sepals as petals)", "Flowers whose sepals look like petals (tepals), as in lilies, magnolias and Annona. Today every flower has true petals over a green sepal cup."),
    ("Flower type: florets in a head", "A head of many tiny florets that reads as one flower, as in sunflowers and daisies (Asteraceae)."),
    ("Flower type: spathe and spadix", "The aroid flower: a hooded leaf (spathe) round a fleshy spike of tiny flowers (spadix), as in Alocasia, Anthurium, Monstera and the titan arum."),
    ("Flower type: catkins", "Hanging spikes of small plain flowers with no petals, typical of wind-pollinated trees."),
    ("Flower stalk length", "How far each flower stands from the stem: sessile (sitting right on the stem) to a long stalk (pedicel)."),
    ("Flowers per head", "One flower per node, or a cluster, spike or panicle of many."),
    ("Pollinator lure", "How the flowers attract animals: colour, scent, nectar (costs sugar, more visits) or deceit (no reward, fewer visits)."),
    ("Fruit type", "Berry, drupe, capsule, pod, nut or winged samara. Today the fruit's shape follows Seed travel."),
    ("Runner style: clumping or spreading", "Clumping (phalanx: short runners, tight clumps) or spreading (guerrilla: long runners, scattered plants), with the reach and how often set per species."),
    ("Leaf outline designer", "Pick or draw the leaf outline (oval, lance, heart, lobed, needle). Today a plant without a leaf picture gets its outline from the Hue gene, and one with a leaf picture uses the picture's outline."),
    ("Spines and needles", "Modified leaves: cactus spines in clusters (areoles), leaves that become spines, or prickles along the stem, with their length."),
    ("Stem thickness in the simulation", "Today Stem thickness changes only the drawing. In the simulation the stem thickens with the leaf area it carries (the pipe model) and with Wood density."),
];
const PLANNED_SPINES: usize = 11;
const PLANNED_GIRTH: usize = 12;
const PLANNED_GROUP: usize = 0;
const PLANNED_TEPALS: usize = 1;
const PLANNED_FLORETS: usize = 2;
const PLANNED_SPATHE: usize = 3;
const PLANNED_CATKINS: usize = 4;
const PLANNED_STALK: usize = 5;
const PLANNED_PER_HEAD: usize = 6;
const PLANNED_LURE: usize = 7;
const PLANNED_FRUIT: usize = 8;
const PLANNED_RUNNER_STYLE: usize = 9;
const PLANNED_LEAF_OUTLINE: usize = 10;

/// The plant being edited, on every page but Level: names, Save, Delete, and where it appears.
fn build_plant_header(parent: &mut ChildSpawnerCommands, st: &StudioState) {
    let p = &st.plant;
    for (idx, label, val) in [
        (0usize, "Binomial", p.binomial.as_str()),
        (1, "Common", p.common.as_str()),
        (2, "Author", p.author.as_str()),
    ] {
        let active = st.editing_field == Some(idx);
        let disp = if active { format!("{val}_") } else { val.to_string() };
        parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
            r.spawn((Text::new(label), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(72), ..default() }));
            r.spawn(button(
                disp,
                Action::StudioEditField(idx),
                format!("Edit {label}\nClick to type. Press Enter or Esc when done. Ctrl+V pastes from the clipboard."),
            ));
        });
    }
    parent
        .spawn(Node { column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, border: UiRect::bottom(px(1)), padding: UiRect::bottom(px(6)), ..default() })
        .insert(BorderColor::all(PANEL_EDGE))
        .with_children(|row| {
            row.spawn(button("Save", Action::StudioSavePlant, "Save plant\nWrites plants/<id>/plant.json so Phloem loads it on the seed screen and in worlds."));
            let del_lbl = if st.confirm_delete { "Confirm delete" } else { "Delete" };
            row.spawn(button(del_lbl, Action::StudioDeletePlant, "Delete plant\nRemoves this custom plant folder from plants/. Asks twice."));
            row.spawn(button(
                if p.playable { "Playable: On" } else { "Playable: Off" },
                Action::StudioTogglePlayable,
                "Playable species\nWhen On, this plant can be chosen on the seed screen.",
            ));
            row.spawn(button(
                if p.rival { "Wild: On" } else { "Wild: Off" },
                Action::StudioToggleRival,
                "Wild neighbour\nWhen On, this plant can grow wild in the world around you.",
            ));
        });
}

fn section(parent: &mut ChildSpawnerCommands, title: &str) {
    parent.spawn((Text::new(title), font(TYPE_BODY), TextColor(TEXT), Node { margin: UiRect::top(px(4)), ..default() }));
}

/// A label and one cycling button.
fn choice_row(parent: &mut ChildSpawnerCommands, label: &str, value: String, action: Action, tip: &str) {
    parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        r.spawn((Text::new(label), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(118), ..default() }));
        r.spawn(button(value, action, tip));
    });
}

/// A label with - value + buttons for one Morphology lever.
fn morph_row(parent: &mut ChildSpawnerCommands, idx: usize, label: &str, value: String, tip: &str) {
    parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        r.spawn((Text::new(label), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(118), ..default() }));
        r.spawn(button("-", Action::StudioAdjustMorph(idx, -1), tip));
        r.spawn((Text::new(value), font(TYPE_SMALL), TextColor(TEXT), Node { width: px(54), ..default() }));
        r.spawn(button("+", Action::StudioAdjustMorph(idx, 1), tip));
    });
}

/// One gene with a bar, and a note when the plant's body does not use it.
fn gene_row(parent: &mut ChildSpawnerCommands, st: &StudioState, g: Gene, note: Option<&str>) {
    let Some(slot) = Gene::ALL.iter().position(|&x| x == g) else { return };
    let info = g.info();
    let gr = st.plant.gene(g);
    let tip = if info.payoff.is_empty() {
        format!("{}\nA look, not a value: it tints the leaves and picks the drawn leaf outline when there is no leaf picture.", info.name)
    } else {
        format!("{}\nLow: {}. High: {}.\nPayoff: {}\nCost: {}", info.name, info.low, info.high, info.payoff, info.cost)
    };
    parent.spawn(Node { column_gap: px(5), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        r.spawn((Text::new(info.name), font(TYPE_SMALL), TextColor(if note.is_some() { DISABLED } else { MUTED }), Node { width: px(118), ..default() }));
        r.spawn(button("-", Action::StudioAdjustGene(slot, -1), tip.clone()));
        r.spawn((Node { width: px(80), height: px(8), ..default() }, BackgroundColor(FIELD_FILL))).with_children(|bar| {
            bar.spawn((Node { width: percent(gr.typical * 100.0), height: percent(100), ..default() }, BackgroundColor(if note.is_some() { DISABLED } else { ON_GREEN })));
        });
        r.spawn(button("+", Action::StudioAdjustGene(slot, 1), tip));
        r.spawn((Text::new(format!("{:.0}%", gr.typical * 100.0)), font(TYPE_SMALL), TextColor(TEXT), Node { width: px(34), ..default() }));
    });
    if let Some(n) = note {
        parent.spawn((Text::new(n), font(TYPE_SMALL), TextColor(DISABLED), Node { margin: UiRect::left(px(12)), ..default() }));
    }
}

/// A greyed row for a setting that is not built yet; clicking says so.
fn planned_row(parent: &mut ChildSpawnerCommands, idx: usize) {
    let (label, tip) = PLANNED[idx];
    parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        r.spawn(button(format!("{label} (planned)"), Action::StudioPlanned(idx), format!("{label}: not built yet\n{tip}")));
    });
}

fn note_line(parent: &mut ChildSpawnerCommands, text: impl Into<String>) {
    parent.spawn((Text::new(text.into()), font(TYPE_SMALL), TextColor(MUTED)));
}

fn build_page_library(parent: &mut ChildSpawnerCommands, st: &StudioState, cache: &CustomOrganCache) {
    parent.spawn(Node { column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, ..default() }).with_children(|row| {
        row.spawn(button("+ New", Action::StudioNewPlant, "New blank plant\nStarts a fresh custom plant from scratch."));
        row.spawn(button("Clone starter", Action::StudioCloneBuiltin(st.clone_cursor), "Clone a starter species\nCopies one of the six starter species as a new plant under a new name (each click takes the next one)."));
        let pack_lbl = if cache.registry.pack.replace_builtin { "Pack: Replace stock" } else { "Pack: Add to stock" };
        row.spawn(button(
            pack_lbl,
            Action::StudioToggleReplace,
            "Pack mode (Add or Replace)\nAdd: your plants join the stock species. Replace: your plants take the place of the stock species.",
        ));
    });
    if !cache.registry.plants.is_empty() {
        section(parent, "Your plants");
        parent.spawn(Node { column_gap: px(4), row_gap: px(4), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
            for (i, cp) in cache.registry.plants.iter().enumerate() {
                let label = if cp.id == st.plant.id { format!("* {}", cp.binomial) } else { cp.binomial.clone() };
                row.spawn(button(label, Action::StudioSelectPlant(i), format!("Load {}\nOpens this saved plant in the Studio.", cp.binomial)));
            }
        });
    }
    section(parent, "Stock species");
    build_tab_stock(parent, st, cache);
}

fn build_page_structure(parent: &mut ChildSpawnerCommands, st: &StudioState, preview: &crate::sim::plant::Plant) {
    let p = &st.plant;
    let b = p.body;
    let m = &p.morphology;
    let leaves = preview.living().filter(|(_, ph)| ph.leaf.is_some()).count();
    let tips = preview.living().filter(|(_, ph)| ph.tip).count();
    parent.spawn((
        Text::new(format!(
            "Preview at {} days: {:.2} m tall, {} nodes, {} growing tips, {} leaves",
            st.preview_days,
            preview.height(),
            preview.living().count(),
            tips,
            leaves,
        )),
        font(TYPE_SMALL),
        TextColor(ON_GREEN),
    ));

    section(parent, "Meristem");
    choice_row(parent, "Growth form", b.growth_form.name().to_string(), Action::StudioCycleHabit,
        "Growth form (meristem rule)\nBranching: side buds wake (trees, shrubs, herbs). Single crown: one top bud, side buds never wake (palms, bananas, tree ferns). Climbing vine: one leading tip that climbs nearby trunks. Basal rosette: leaves from a crown at the ground.");
    choice_row(parent, "Stem tissue", b.tissue.name().to_string(), Action::StudioCycleVectorKind,
        "Stem tissue\nWoody: strong, keeps thickening. Green stem: light and cheap, makes some sugar itself. Succulent: stores water, loses less, grows up slower. Fibrous: palm or fern bundles, bends in wind, thick early then stops.");
    parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        let tip = "Height ceiling\nThe tallest this species grows, in metres. Growth slows as the plant nears it. Each click changes it by a quarter.";
        r.spawn((Text::new("Height ceiling"), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(118), ..default() }));
        r.spawn(button("-", Action::StudioAdjustHeight(-1), tip));
        r.spawn((Text::new(format!("{:.2} m", b.max_height_m)), font(TYPE_SMALL), TextColor(TEXT), Node { width: px(54), ..default() }));
        r.spawn(button("+", Action::StudioAdjustHeight(1), tip));
    });

    section(parent, "Stem");
    morph_row(parent, 0, "Stem thickness", format!("{:.2}x", m.stem_taper), "Stem thickness (drawing)\nWidens or slims the drawn stems. In the simulation the stem thickens with the leaves it carries and with Wood density.");
    morph_row(parent, 1, "Stem gnarliness", format!("{:.0}%", m.stem_gnarl * 100.0), "Stem gnarliness (drawing)\nAdds crookedness and bark bumps to every internode.");
    morph_row(parent, 2, "Root flare", format!("{:.2}x", m.root_flare), "Root flare (drawing)\nHow far the buttress roots spread where the trunk meets the soil.");
    planned_row(parent, PLANNED_GIRTH);

    section(parent, &format!("Feeding: {}", b.nutrients.label()));
    parent.spawn(Node { column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
        let n = b.nutrients;
        r.spawn(button(if n.epiphyte { "Epiphyte: On" } else { "Epiphyte: Off" }, Action::StudioToggleFeeding(0),
            "Epiphyte (air plant)\nNitrogen and water from rain and dust instead of soil: soil nitrogen uptake falls to 5% and soil water to 25%."));
        r.spawn(button(if n.carnivorous { "Carnivorous: On" } else { "Carnivorous: Off" }, Action::StudioToggleFeeding(1),
            "Carnivorous\nTraps insects for nitrogen on warm days; soil nitrogen uptake falls to 35%."));
        r.spawn(button(if n.parasitic { "Parasitic: On" } else { "Parasitic: Off" }, Action::StudioToggleFeeding(2),
            "Parasitic\nTaps the roots of nearby plants for sugar, nitrogen and water; soil nitrogen uptake falls to 20% and soil water to 65%."));
    });

    section(parent, "Shape genes");
    let crown = b.growth_form == GrowthForm::SingleCrown;
    let vine = b.growth_form == GrowthForm::SingleTip;
    let side_note = if crown {
        Some("Not used: a single crown never wakes side buds.")
    } else if vine {
        Some("Used only when the main tip is cut or you wake a bud.")
    } else {
        None
    };
    gene_row(parent, st, Gene::InternodeLength, None);
    gene_row(parent, st, Gene::LeafArrangement, None);
    gene_row(parent, st, Gene::Branching, side_note);
    gene_row(parent, st, Gene::BranchAngle, side_note);
    gene_row(parent, st, Gene::Leader, None);
    gene_row(parent, st, Gene::WoodDensity, None);
}

fn build_page_life(parent: &mut ChildSpawnerCommands, st: &StudioState) {
    let p = &st.plant;
    let w = p.ways;
    match st.life_sub {
        0 => {
            section(parent, "Flowering");
            planned_row(parent, PLANNED_GROUP);
            choice_row(parent, "Pollination", format!("{:?}", w.pollination), Action::StudioCyclePollination,
                "Pollination\nInsects: coloured flowers, need warm dry days. Wind: plain flowers, fewer set fruit. Selfing: its own pollen, no partner, little mixing. Spores: no flowers at all (ferns).");
            choice_row(parent, "Bloom time", format!("{:?}", w.season), Action::StudioCycleSeason,
                "Flowering season\nGrowing: any time in the growing season. WetStart: as the rains (or spring) begin. AfterDry: when the rains return after a dry spell. Once: one big bloom, then the plant dies.");
            if w.pollination == Pollination::Spores {
                note_line(parent, "Spore plants make no flowers, fruit or seeds, so the flower and fruit settings are not used.");
            } else {
                section(parent, "Flowers");
                parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn((Text::new("Flower type"), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(118), ..default() }));
                    r.spawn((Text::new("True petals (the only type built so far)"), font(TYPE_SMALL), TextColor(TEXT)));
                });
                planned_row(parent, PLANNED_TEPALS);
                planned_row(parent, PLANNED_FLORETS);
                planned_row(parent, PLANNED_SPATHE);
                planned_row(parent, PLANNED_CATKINS);
                morph_row(parent, 8, "Petals", format!("{}", p.morphology.flower_petals), "Petal count\nHow many petals each flower has (3 to 10). Most monocots have 3 or 6, most eudicots 4 or 5.");
                morph_row(parent, 9, "Flower size", format!("{:.2}x", p.morphology.flower_size), "Flower size (drawing)\nScales the drawn buds and open flowers.");
                planned_row(parent, PLANNED_STALK);
                planned_row(parent, PLANNED_PER_HEAD);
                planned_row(parent, PLANNED_LURE);
                section(parent, "Fruit and seeds");
                morph_row(parent, 10, "Fruit size", format!("{:.2}x", p.morphology.fruit_size), "Fruit size (drawing)\nScales the drawn fruit and pods. Their shape follows Seed travel.");
                planned_row(parent, PLANNED_FRUIT);
            }
            gene_row(parent, st, Gene::SeedNumber, None);
            gene_row(parent, st, Gene::FloweringEagerness, None);
        }
        1 => {
            section(parent, "Seeds");
            choice_row(parent, "Seed travel", format!("{:?}", w.travel), Action::StudioCycleTravel,
                "Seed travel\nAnimals: eaten fruit, seeds dropped far off. Drop: heavy fruit falls under the crown. Wind: blown downwind. Pods: burst on a dry day. Water: float to damp ground. Ants: carried into rich spots.");
            let row = w.travel.row();
            note_line(parent, format!("Seeds are {}, {:.1} to {:.1} m away.", row.words, row.min, row.max));
            section(parent, "Runners");
            choice_row(parent, "Runners", format!("{:?}", w.runners), Action::StudioCycleRunners,
                "Clonal spread\nNone. Stolons: runners above ground that root where they touch. Rhizomes: stems below ground. Corms: swollen underground stems beside the parent.");
            match w.runners.row() {
                Some(r) => note_line(parent, format!("Roots {} {:.1} to {:.1} m away, at most every {} days, for {:.1} g of sugar each.", r.words, r.min, r.max, r.every, r.cost)),
                None => note_line(parent, "This plant does not spread from its own tissue."),
            }
            planned_row(parent, PLANNED_RUNNER_STYLE);
        }
        2 => {
            let scope = if p.biomes.is_empty() { "Biomes: open (grows wild in any biome it survives)" } else { "Biomes: pinned to the marked ones" };
            section(parent, scope);
            parent.spawn(Node { column_gap: px(4), row_gap: px(4), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
                for (i, b) in Biome::ALL.iter().enumerate() {
                    let on = p.biomes.contains(b);
                    let lbl = if on { format!("[{}]", b.name()) } else { b.name().to_string() };
                    r.spawn(button(lbl, Action::StudioTogglePlantBiome(i), format!("Biome: {}\nMark or unmark {}. Leave all unmarked to let it grow wherever it survives.", b.name(), b.name())));
                }
            });
            parent.spawn(Node { margin: UiRect::top(px(6)), column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                r.spawn(button(
                    "Run survival test",
                    Action::StudioRunSurvival,
                    "Biome survival test\nGrows this plant for 180 days in each of the 5 biomes with the real simulation, to show where it thrives or dies.",
                ));
            });
            for s in &st.survival {
                let col = match s.verdict {
                    "Thrives" => ON_GREEN,
                    "Survives" => TEXT,
                    _ => DISABLED,
                };
                parent.spawn((Text::new(format!("{}: {} ({:.2} m, {} leaves)", s.biome.name(), s.verdict, s.height, s.leaves)), font(TYPE_SMALL), TextColor(col)));
            }
        }
        _ => {
            let dna = p.typical_dna();
            parent.spawn(Node { column_gap: px(6), row_gap: px(5), align_items: AlignItems::Center, flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
                r.spawn(button("Copy DNA", Action::StudioCopyDna, "Copy DNA\nCopies the whole 21-gene DNA code (every panel's genes) to the clipboard."));
                r.spawn(button("Paste DNA", Action::StudioPasteDna, "Paste DNA\nReads a DNA code from the clipboard and sets all 21 genes."));
                r.spawn(button("Match genes to looks", Action::StudioSyncDna, "Match genes to looks\nSets Leaf size, Wood density, Root share, Branch angle, Water caution and Hue from the drawing settings (leaf width, stem thickness, root flare, neighbour crown width, tissue, leaf colour)."));
            });
            let wrapped: Vec<String> = dna.code.as_bytes().chunks(42).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
            note_line(parent, format!("Code:\n{}", wrapped.join("\n")));
            for g in [Gene::ShadeStretch, Gene::RootShare, Gene::LeafPower, Gene::LeafLife, Gene::WaterCaution, Gene::ForagingReach, Gene::ReserveMargin, Gene::FungusTerms, Gene::ToxinStrength, Gene::HardeningSpeed, Gene::ReadyDefence] {
                gene_row(parent, st, g, None);
            }
        }
    }
}

fn build_page_look(parent: &mut ChildSpawnerCommands, st: &StudioState, cache: &CustomOrganCache) {
    let m = &st.plant.morphology;
    let s = &st.plant.surface;
    let organs = cache.organs.get(&st.plant.id);
    match st.look_sub {
        0 => {
            let has_leaf = organs.and_then(|o| o.leaf_handle.as_ref()).is_some();
            note_line(parent, if has_leaf { "Leaf picture: your own leaf.png" } else { "Leaf picture: none (drawn leaves)" });
            parent.spawn(Node { column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
                r.spawn(button("Import leaf", Action::StudioImportLeaf, "Import leaf picture\nPick a PNG or JPG of one leaf: its plain or paper background is cut away and it is wrapped onto the 3D leaves."));
                r.spawn(button("Generate leaf", Action::StudioGenLeaf, "Generate leaf picture\nMakes a veined starter leaf.png from the leaf width and colour, to use or paint over."));
                r.spawn(button("Reload", Action::StudioReloadTex, "Reload pictures\nRe-reads leaf.png and bark.png from disk now (they also reload by themselves every second)."));
                r.spawn(button("Open folder", Action::StudioOpenFolder, "Open plant folder\nOpens plants/<id>/ in Explorer to drop in, edit or share the plant's files."));
            });
            section(parent, "Leaf size and shape");
            gene_row(parent, st, Gene::LeafSize, None);
            morph_row(parent, 3, "Leaf width", format!("{:.2}x", m.leaf_width), "Leaf width\nBlade breadth against its length.");
            morph_row(parent, 7, "Leaf stalk", format!("{:.2}x", m.petiole_len), "Leaf stalk (petiole) length\nHow far each blade is held out from the stem.");
            planned_row(parent, PLANNED_LEAF_OUTLINE);
            section(parent, "Leaf bend");
            morph_row(parent, 4, "Arch", format!("{:.0}%", m.leaf_arch * 100.0), "Leaf arch\nHow the blade curves along its midrib, from flat to a fountain arch.");
            morph_row(parent, 5, "Cupping", format!("{:.0}%", m.leaf_cup * 100.0), "Leaf cupping\nHow the blade folds up across its width into a V.");
            morph_row(parent, 6, "Droop", format!("{:.0}%", m.leaf_droop * 100.0), "Resting droop\nHow far the leaf tips hang when the plant is well watered.");
            planned_row(parent, PLANNED_SPINES);
        }
        1 => {
            let has_bark = organs.and_then(|o| o.bark_handle.as_ref()).is_some();
            note_line(parent, if has_bark { "Bark picture: your own bark.png" } else { "Bark picture: none (painted default bark)" });
            parent.spawn(Node { column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
                r.spawn(button("Import bark", Action::StudioImportBark, "Import bark picture\nPick a PNG or JPG of bark to wrap onto the stems and root flare."));
                r.spawn(button("Generate bark", Action::StudioGenBark, "Generate bark picture\nMakes a tiling starter bark.png from the stem tissue and bark colour."));
                r.spawn(button("Reload", Action::StudioReloadTex, "Reload pictures\nRe-reads leaf.png and bark.png from disk now (they also reload by themselves every second)."));
                r.spawn(button("Open folder", Action::StudioOpenFolder, "Open plant folder\nOpens plants/<id>/ in Explorer to drop in, edit or share the plant's files."));
            });
        }
        2 => {
            let slots: [(usize, &str, [f32; 3]); 6] = [
                (0, "Leaf", s.leaf_tint),
                (1, "Bark", s.bark_tint),
                (2, "Petal", s.petal_color),
                (3, "Stamen", s.stamen_color),
                (4, "Fruit", s.fruit_color),
                (5, "Autumn", s.autumn_tint),
            ];
            for (slot, lbl, col) in slots {
                parent.spawn(Node { column_gap: px(4), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn((
                        Node { width: px(16), height: px(16), border: UiRect::all(px(1)), ..default() },
                        BackgroundColor(Color::srgb(col[0], col[1], col[2])),
                        BorderColor::all(PANEL_EDGE),
                    ));
                    r.spawn((Text::new(format!("{lbl} {}", format_hex(col))), font(TYPE_SMALL), TextColor(TEXT), Node { width: px(110), ..default() }));
                    for (ch, ch_lbl) in [(0usize, "R"), (1, "G"), (2, "B")] {
                        r.spawn(button(format!("-{ch_lbl}"), Action::StudioAdjustColor(slot, ch, -1), format!("Less {ch_lbl}\nLowers the {} channel of the {lbl} colour.", ["red", "green", "blue"][ch])));
                        r.spawn(button(format!("+{ch_lbl}"), Action::StudioAdjustColor(slot, ch, 1), format!("More {ch_lbl}\nRaises the {} channel of the {lbl} colour.", ["red", "green", "blue"][ch])));
                    }
                });
            }
            gene_row(parent, st, Gene::Hue, None);
        }
        _ => {
            choice_row(parent, "3D skeleton", st.plant.body_plan.name().to_string(), Action::StudioCycleBodyPlan,
                "Neighbour 3D skeleton\nWhich of the 16 drawn frameworks wild plants of this species use.");
            morph_row(parent, 11, "Crown width", format!("{:.2}x", m.rival_crown_ratio), "Neighbour crown width\nWidens or narrows wild plants of this species.");
            morph_row(parent, 12, "Wind lean", format!("{:.0}%", m.rival_lean * 100.0), "Neighbour wind lean\nTilts wild plants of this species, as if shaped by wind.");
        }
    }
}

/// Texture readiness status for any stock species so Franz can immediately see which species
/// already have stock or custom textures and which ones still use generic 3D leaves/bark.
pub fn species_art_badge(binomial: &str, body: PlantBody, cache: &CustomOrganCache) -> (&'static str, Color, bool) {
    let slug = crate::sim::custom::sanitize_slug(binomial);
    if let Some(cp) = cache.registry.by_id(&slug) {
        if cp.surface.leaf_texture.is_some() || cp.surface.bark_texture.is_some() {
            return ("[Custom]", ON_GREEN, false);
        }
    }
    let woody = body.tissue == VectorKind::Woody || body.growth_form == GrowthForm::SingleCrown;
    match super::organs::kit(binomial) {
        Some(k) if !woody || k.bark.is_some() => ("[Art ready]", TEXT, false),
        Some(_) => ("[Needs bark]", Color::srgb(0.95, 0.78, 0.35), true),
        None if woody => ("[Needs leaf + bark]", Color::srgb(0.92, 0.45, 0.40), true),
        None => ("[Needs leaf]", Color::srgb(0.92, 0.45, 0.40), true),
    }
}

fn build_tab_stock(parent: &mut ChildSpawnerCommands, st: &StudioState, cache: &CustomOrganCache) {
    let needs_count = st.catalog.iter().filter(|c| species_art_badge(c.binomial, c.body, cache).2).count();
    parent.spawn((
        Text::new(format!("All {} standard species, {} need textures", st.catalog.len(), needs_count)),
        font(TYPE_SMALL),
        TextColor(MUTED),
    ));

    // Filter row: All | Needs art | Trees | Palms | Shrubs | Rosettes | Vines.
    parent.spawn(Node { column_gap: px(4), row_gap: px(4), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
        for (i, lbl) in ["All", "Needs art", "Trees", "Palms", "Shrubs", "Rosettes", "Vines"].iter().enumerate() {
            let text = if st.stock_filter == i { format!("[{lbl}]") } else { (*lbl).to_string() };
            r.spawn(button(text, Action::StudioStockFilter(i), format!("Filter: {lbl}\nShow only {lbl} in the stock species browser.")));
        }
    });

    for (i, cat) in st.catalog.iter().enumerate() {
        let (badge, badge_col, needs_art) = species_art_badge(cat.binomial, cat.body, cache);
        let show = match st.stock_filter {
            1 => needs_art,
            2 => cat.body.growth_form == GrowthForm::Branching && cat.body.is_tall(),
            3 => cat.body.growth_form == GrowthForm::SingleCrown,
            4 => cat.body.growth_form == GrowthForm::Branching && !cat.body.is_tall(),
            5 => cat.body.growth_form == GrowthForm::Rosette,
            6 => cat.body.growth_form == GrowthForm::SingleTip,
            _ => true,
        };
        if !show {
            continue;
        }
        let active = st.plant.binomial == cat.binomial;
        let label = if active { format!("* {} ({})", cat.binomial, cat.common) } else { format!("{} ({})", cat.binomial, cat.common) };
        let tip = format!("{}, {} ({})\n{}.\nArt status: {}. Click to open in Studio and customize or replace its textures.", cat.binomial, cat.common, cat.body.ui_label(), cat.ways(), badge);
        parent.spawn(Node { column_gap: px(6), row_gap: px(2), flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, ..default() }).with_children(|r| {
            r.spawn(button(label, Action::StudioPickStock(i), tip));
            r.spawn((Text::new(badge), font(TYPE_SMALL), TextColor(badge_col)));
        });
    }
}

fn build_tab_environment(parent: &mut ChildSpawnerCommands, st: &StudioState, cache: &CustomOrganCache) {
    let e = &st.env;
    parent.spawn((Text::new("Environment / Level Designer"), font(TYPE_BODY), TextColor(TEXT)));
    parent.spawn(Node { column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
        r.spawn(button("+ New level", Action::StudioNewEnv, "New custom environment\nCreates a fresh level starting from the current preview biome."));
        r.spawn(button("Save level", Action::StudioSaveEnv, "Save environment\nWrites plants/environments/<id>.json so players can share and play your custom level."));
        let del = if st.confirm_delete_env { "Confirm delete" } else { "Delete level" };
        r.spawn(button(del, Action::StudioDeleteEnv, "Delete environment\nRemoves this saved environment file. Asks twice."));
    });

    if !cache.registry.environments.is_empty() {
        parent.spawn(Node { column_gap: px(4), row_gap: px(4), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
            for (i, env) in cache.registry.environments.iter().enumerate() {
                let lbl = if env.id == e.id { format!("* {}", env.name) } else { env.name.clone() };
                r.spawn(button(lbl, Action::StudioSelectEnv(i), format!("Load level {}\nOpens this custom environment.", env.name)));
            }
        });
    }

    let name_disp = if st.editing_field == Some(3) { format!("{}_", e.name) } else { e.name.clone() };
    parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        r.spawn((Text::new("Level name"), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(86), ..default() }));
        r.spawn(button(name_disp, Action::StudioEditField(3), "Edit level name\nClick to type a name for this environment."));
    });
    parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        r.spawn((Text::new("Base biome"), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(86), ..default() }));
        r.spawn(button(e.base_biome.name(), Action::StudioCycleEnvBiome, "Base biome\nSets the seasonal rhythm and hazard pool this level builds on."));
    });

    let params: [(usize, &str, String, &str); 8] = [
        (0, "Latitude", format!("{:.0} deg N", e.latitude), "Latitude\nSets sun angle and summer/winter day length."),
        (1, "Mean temp", format!("{:.1} C", e.temp_mean), "Mean annual temperature\nControls warmth, frost frequency, and evaporation."),
        (2, "Temp swing", format!("+/- {:.1} C", e.temp_amp), "Seasonal temperature swing\nSmall = tropical stability; large = hot summers & cold winters."),
        (3, "Rain chance", format!("{:.0}%", e.rain_chance * 100.0), "Daily rain probability\nControls soil moisture and drought stress."),
        (4, "Fertility", format!("{:.2}x", e.fertility), "Soil fertility\nMultiplies mineral nitrogen and organic litter richness."),
        (5, "Moisture cap", format!("{:.2}x", e.moisture), "Soil moisture capacity\nHow much rain the soil strata hold between storms."),
        (6, "Rockiness", format!("{:.0}%", e.rockiness * 100.0), "Rockiness\nShare of buried boulders that block roots."),
        (7, "Ground cover", format!("{:.0}%", e.grass_density * 100.0), "Ground cover density\nHow lush the diorama grass, tussocks, and ferns grow."),
    ];
    for (idx, lbl, val, tip) in params {
        parent.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
            r.spawn((Text::new(lbl), font(TYPE_SMALL), TextColor(MUTED), Node { width: px(108), ..default() }));
            r.spawn(button("-", Action::StudioAdjustEnv(idx, -1), tip));
            r.spawn((Text::new(val), font(TYPE_SMALL), TextColor(TEXT), Node { width: px(64), ..default() }));
            r.spawn(button("+", Action::StudioAdjustEnv(idx, 1), tip));
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_actions(
    mut pressed: MessageReader<Pressed>,
    mut phase: ResMut<Phase>,
    mut st: ResMut<StudioState>,
    mut cache: ResMut<CustomOrganCache>,
    mut sim: ResMut<Sim>,
    mut clock: ResMut<Clock>,
    mut world_gen: ResMut<WorldGen>,
    mut home: ResMut<HomeRequest>,
    mut layer: ResMut<Layer>,
    mut toast: ResMut<Toast>,
    mut choose: ResMut<super::choose::ChooseState>,
) {
    let mut show = |msg: String| {
        toast.text = msg;
        toast.timer = 4.0;
    };

    for Pressed(a) in pressed.read() {
        match *a {
            Action::OpenStudio => {
                st.enter(&cache, choose.biome);
                *phase = Phase::Studio;
                *layer = Layer::Above;
                clock.paused = true;
            }
            Action::CloseStudio => {
                st.editing_field = None;
                *phase = Phase::Choosing;
                choose.refresh_from_studio();
            }
            Action::StudioTab(t) => {
                st.tab = t;
                st.editing_field = None;
                st.ui_dirty = true;
            }
            Action::StudioSubTab(s) => {
                match st.tab {
                    PAGE_LIFE => st.life_sub = s.min(LIFE_SUBS.len() - 1),
                    PAGE_LOOK => st.look_sub = s.min(LOOK_SUBS.len() - 1),
                    _ => {}
                }
                st.ui_dirty = true;
            }
            Action::StudioAdjustHeight(d) => {
                let h = st.plant.body.max_height_m;
                let next = if d > 0 { h * 1.25 } else { h / 1.25 };
                st.plant.body.max_height_m = ((next * 100.0).round() / 100.0).clamp(0.25, 65.0);
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioToggleFeeding(i) => {
                let n = &mut st.plant.body.nutrients;
                match i {
                    0 => n.epiphyte = !n.epiphyte,
                    1 => n.carnivorous = !n.carnivorous,
                    _ => n.parasitic = !n.parasitic,
                }
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioPlanned(i) => {
                if let Some((label, _)) = PLANNED.get(i) {
                    show(format!("Not built yet: {label}. It is on the Plant Studio list in ROADMAP.md."));
                }
            }
            Action::StudioStockFilter(f) => {
                st.stock_filter = f;
                st.ui_dirty = true;
            }
            Action::StudioPickStock(i) => {
                if let Some(cat) = st.catalog.get(i).cloned() {
                    let slug = crate::sim::custom::sanitize_slug(cat.binomial);
                    st.plant = cache.registry.by_id(&slug).cloned().unwrap_or_else(|| CustomPlant::from_catalog(&cat));
                    st.confirm_delete = false;
                    st.survival.clear();
                    st.ui_dirty = true;
                    st.preview_dirty = true;
                    show(format!("Loaded {} ({}). Switch to Surface to import leaf/bark textures.", cat.binomial, cat.common));
                }
            }
            Action::StudioSelectPlant(i) => {
                if let Some(cp) = cache.registry.plants.get(i).cloned() {
                    st.plant = cp;
                    st.confirm_delete = false;
                    st.survival.clear();
                    st.ui_dirty = true;
                    st.preview_dirty = true;
                }
            }
            Action::StudioNewPlant => {
                let n = cache.registry.plants.len() + 1;
                st.plant = CustomPlant::new_blank(&format!("custom_plant_{n}"));
                st.plant.binomial = format!("Novum flora {n}");
                st.confirm_delete = false;
                st.survival.clear();
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioCloneBuiltin(idx) => {
                let mut cp = CustomPlant::clone_from_builtin(idx);
                let n = cache.registry.plants.len() + 1;
                cp.id = format!("{}_{n}", cp.id);
                st.plant = cp;
                st.clone_cursor = (idx + 1) % SPECIES.len();
                st.confirm_delete = false;
                st.survival.clear();
                st.ui_dirty = true;
                st.preview_dirty = true;
                show(format!("Cloned {} as editable template.", st.plant.binomial));
            }
            Action::StudioSavePlant => {
                st.plant.id = crate::sim::custom::sanitize_slug(&st.plant.binomial);
                match cache.registry.save_plant(st.plant.clone()) {
                    Ok(_) => {
                        st.confirm_delete = false;
                        st.ui_dirty = true;
                        show(format!("Saved '{}' to plants/{}/.", st.plant.binomial, st.plant.id));
                    }
                    Err(e) => show(format!("Save failed: {e}")),
                }
            }
            Action::StudioDeletePlant => {
                if !st.confirm_delete {
                    st.confirm_delete = true;
                    st.ui_dirty = true;
                } else {
                    let id = st.plant.id.clone();
                    match cache.registry.delete_plant(&id) {
                        Ok(()) => {
                            cache.invalidate(&id);
                            st.confirm_delete = false;
                            st.plant = cache.registry.plants.first().cloned().unwrap_or_else(|| CustomPlant::clone_from_builtin(0));
                            st.ui_dirty = true;
                            st.preview_dirty = true;
                            show(format!("Deleted custom plant '{id}'."));
                        }
                        Err(e) => show(format!("Delete failed: {e}")),
                    }
                }
            }
            Action::StudioToggleReplace => {
                cache.registry.pack.replace_builtin = !cache.registry.pack.replace_builtin;
                let _ = cache.registry.save_pack();
                st.ui_dirty = true;
                show(if cache.registry.pack.replace_builtin {
                    "Pack mode: Custom plants replace built-in species.".to_string()
                } else {
                    "Pack mode: Custom plants added alongside built-in species.".to_string()
                });
            }
            Action::StudioTogglePlayable => {
                st.plant.playable = !st.plant.playable;
                st.ui_dirty = true;
            }
            Action::StudioToggleRival => {
                st.plant.rival = !st.plant.rival;
                st.ui_dirty = true;
            }
            Action::StudioTogglePlantBiome(i) => {
                if let Some(&b) = Biome::ALL.get(i) {
                    if let Some(pos) = st.plant.biomes.iter().position(|&x| x == b) {
                        st.plant.biomes.remove(pos);
                    } else {
                        st.plant.biomes.push(b);
                    }
                    st.ui_dirty = true;
                }
            }
            Action::StudioCycleHabit => {
                st.plant.body.growth_form = st.plant.body.growth_form.next();
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioCycleBodyPlan => {
                st.plant.body_plan = st.plant.body_plan.next();
                st.ui_dirty = true;
            }
            Action::StudioCycleVectorKind => {
                st.plant.body.tissue = st.plant.body.tissue.next();
                st.plant.morphology.vector_kind = st.plant.body.tissue;
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioCyclePollination => {
                let all = [Pollination::Insects, Pollination::Wind, Pollination::Selfing, Pollination::Spores];
                let i = all.iter().position(|&x| x == st.plant.ways.pollination).unwrap_or(0);
                st.plant.ways.pollination = all[(i + 1) % all.len()];
                st.ui_dirty = true;
            }
            Action::StudioCycleTravel => {
                let all = [SeedTravel::Animals, SeedTravel::Drop, SeedTravel::Wind, SeedTravel::Pods, SeedTravel::Water, SeedTravel::Ants];
                let i = all.iter().position(|&x| x == st.plant.ways.travel).unwrap_or(0);
                st.plant.ways.travel = all[(i + 1) % all.len()];
                st.ui_dirty = true;
                st.visual_dirty = true;
            }
            Action::StudioCycleRunners => {
                let all = [Runners::None, Runners::Stolons, Runners::Rhizomes, Runners::Corms];
                let i = all.iter().position(|&x| x == st.plant.ways.runners).unwrap_or(0);
                st.plant.ways.runners = all[(i + 1) % all.len()];
                st.ui_dirty = true;
            }
            Action::StudioCycleSeason => {
                let all = [Season::Growing, Season::WetStart, Season::AfterDry, Season::Once];
                let i = all.iter().position(|&x| x == st.plant.ways.season).unwrap_or(0);
                st.plant.ways.season = all[(i + 1) % all.len()];
                st.ui_dirty = true;
            }
            Action::StudioEditField(idx) => {
                st.editing_field = if st.editing_field == Some(idx) { None } else { Some(idx) };
                st.ui_dirty = true;
            }
            Action::StudioAdjustMorph(idx, delta) => {
                let d = delta as f32;
                let m = &mut st.plant.morphology;
                match idx {
                    0 => m.stem_taper += d * 0.10,
                    1 => m.stem_gnarl += d * 0.10,
                    2 => m.root_flare += d * 0.15,
                    3 => m.leaf_width += d * 0.12,
                    4 => m.leaf_arch += d * 0.10,
                    5 => m.leaf_cup += d * 0.10,
                    6 => m.leaf_droop += d * 0.10,
                    7 => m.petiole_len += d * 0.15,
                    8 => m.flower_petals = (m.flower_petals as i16 + delta as i16).clamp(3, 10) as u8,
                    9 => m.flower_size += d * 0.15,
                    10 => m.fruit_size += d * 0.15,
                    11 => m.rival_crown_ratio += d * 0.10,
                    12 => m.rival_lean += d * 0.10,
                    _ => {}
                }
                m.clamp();
                st.ui_dirty = true;
                st.visual_dirty = true;
            }
            Action::StudioSyncDna => {
                st.plant.sync_dna_from_vectors();
                st.ui_dirty = true;
                st.preview_dirty = true;
                show("DNA synced from 3D vector form.".to_string());
            }
            Action::StudioAdjustColor(slot, ch, delta) => {
                let step = delta as f32 * 0.06;
                let s = &mut st.plant.surface;
                let target = match slot {
                    0 => &mut s.leaf_tint,
                    1 => &mut s.bark_tint,
                    2 => &mut s.petal_color,
                    3 => &mut s.stamen_color,
                    4 => &mut s.fruit_color,
                    _ => &mut s.autumn_tint,
                };
                if let Some(c) = target.get_mut(ch) {
                    *c = (*c + step).clamp(0.0, 1.0);
                }
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioImportLeaf => {
                let _ = cache.registry.save_plant(st.plant.clone());
                if let Some(src) = pick_image_file("Choose a Leaf PNG or JPG") {
                    if let Some(dir) = ensure_plant_folder(&cache.registry, &st.plant) {
                        let dest = dir.join("leaf.png");
                        match import_and_cutout_leaf(&src, &dest) {
                            Ok(()) => {
                                st.plant.surface.leaf_texture = Some("leaf.png".to_string());
                                let _ = cache.registry.save_plant(st.plant.clone());
                                cache.invalidate(&st.plant.id);
                                st.ui_dirty = true;
                                st.preview_dirty = true;
                                show("Imported and cut out leaf.png.".to_string());
                            }
                            Err(e) => show(format!("Leaf import failed: {e}")),
                        }
                    }
                }
            }
            Action::StudioImportBark => {
                let _ = cache.registry.save_plant(st.plant.clone());
                if let Some(src) = pick_image_file("Choose a Bark PNG or JPG") {
                    if let Some(dir) = ensure_plant_folder(&cache.registry, &st.plant) {
                        let dest = dir.join("bark.png");
                        match import_bark(&src, &dest) {
                            Ok(()) => {
                                st.plant.surface.bark_texture = Some("bark.png".to_string());
                                let _ = cache.registry.save_plant(st.plant.clone());
                                cache.invalidate(&st.plant.id);
                                st.ui_dirty = true;
                                st.preview_dirty = true;
                                show("Imported bark.png.".to_string());
                            }
                            Err(e) => show(format!("Bark import failed: {e}")),
                        }
                    }
                }
            }
            Action::StudioGenLeaf => {
                let _ = cache.registry.save_plant(st.plant.clone());
                if let Some(dir) = ensure_plant_folder(&cache.registry, &st.plant) {
                    let dest = dir.join("leaf.png");
                    match generate_leaf_png(&st.plant.morphology, &st.plant.surface, &dest) {
                        Ok(()) => {
                            st.plant.surface.leaf_texture = Some("leaf.png".to_string());
                            let _ = cache.registry.save_plant(st.plant.clone());
                            cache.invalidate(&st.plant.id);
                            st.ui_dirty = true;
                            st.preview_dirty = true;
                            show("Generated procedural leaf.png.".to_string());
                        }
                        Err(e) => show(format!("Generate leaf failed: {e}")),
                    }
                }
            }
            Action::StudioGenBark => {
                let _ = cache.registry.save_plant(st.plant.clone());
                if let Some(dir) = ensure_plant_folder(&cache.registry, &st.plant) {
                    let dest = dir.join("bark.png");
                    match generate_bark_png(&st.plant.morphology, &st.plant.surface, &dest) {
                        Ok(()) => {
                            st.plant.surface.bark_texture = Some("bark.png".to_string());
                            let _ = cache.registry.save_plant(st.plant.clone());
                            cache.invalidate(&st.plant.id);
                            st.ui_dirty = true;
                            st.preview_dirty = true;
                            show("Generated procedural bark.png.".to_string());
                        }
                        Err(e) => show(format!("Generate bark failed: {e}")),
                    }
                }
            }
            Action::StudioReloadTex => {
                cache.invalidate(&st.plant.id);
                st.ui_dirty = true;
                st.preview_dirty = true;
                show("Reloaded custom textures from disk.".to_string());
            }
            Action::StudioOpenFolder => {
                let _ = cache.registry.save_plant(st.plant.clone());
                if let Some(dir) = ensure_plant_folder(&cache.registry, &st.plant) {
                    open_folder(&dir);
                }
            }
            Action::StudioAdjustGene(slot, delta) => {
                if let Some(&g) = Gene::ALL.get(slot) {
                    let cur = st.plant.gene(g).typical;
                    st.plant.set_gene_typical(g, cur + delta as f32 * 0.08);
                    st.ui_dirty = true;
                    st.preview_dirty = true;
                }
            }
            Action::StudioCopyDna => {
                let code = st.plant.typical_dna().code;
                if clipboard_set(&code) {
                    show(format!("Copied DNA ({code}) to clipboard."));
                } else {
                    show("Could not access clipboard.".to_string());
                }
            }
            Action::StudioPasteDna => {
                if let Some(clip) = clipboard_get() {
                    if st.plant.apply_dna_code(&clip) {
                        st.ui_dirty = true;
                        st.preview_dirty = true;
                        show("Pasted DNA from clipboard.".to_string());
                    } else {
                        show("Clipboard did not contain a DNA string.".to_string());
                    }
                }
            }
            Action::StudioPreviewDays(d) => {
                st.preview_days = d;
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioPreviewBiome(i) => {
                if let Some(&b) = Biome::ALL.get(i) {
                    st.preview_biome = b;
                    st.ui_dirty = true;
                    st.preview_dirty = true;
                }
            }
            Action::StudioPreviewTime(t) => {
                st.preview_time = t.min(2);
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioPreviewBloom(b) => {
                st.preview_bloom = b % 4;
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioPreviewStress(s) => {
                st.preview_stress = s % 4;
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioRunSurvival => {
                st.survival = test_biome_survival(&st.plant, 180);
                st.ui_dirty = true;
                show("Biome survival test finished.".to_string());
            }
            Action::StudioPlayThisPlant => {
                st.plant.id = crate::sim::custom::sanitize_slug(&st.plant.binomial);
                let _ = cache.registry.save_plant(st.plant.clone());
                let seed = sim.0.seed.wrapping_add(17);
                let mut w = World::new_in(seed, st.preview_biome);
                let dna = st.plant.typical_dna();
                w.plant_player(dna, &st.plant.binomial);
                w.player.apply_custom(&st.plant);
                sim.0 = w;
                world_gen.0 += 1;
                clock.paused = true;
                clock.speed = 1;
                clock.into_day = super::MORNING * DAY_SECONDS[0];
                home.0 = true;
                *layer = Layer::Above;
                *phase = Phase::Playing;
                show(format!("Planted '{}' in {}!", st.plant.binomial, st.preview_biome.name()));
            }
            Action::StudioSelectEnv(i) => {
                if let Some(env) = cache.registry.environments.get(i).cloned() {
                    st.preview_biome = env.base_biome;
                    st.env = env;
                    st.confirm_delete_env = false;
                    st.ui_dirty = true;
                    st.preview_dirty = true;
                }
            }
            Action::StudioNewEnv => {
                let mut env = CustomEnvironment::from_biome(st.preview_biome);
                let n = cache.registry.environments.len() + 1;
                env.name = format!("Custom {} {n}", st.preview_biome.name());
                env.id = crate::sim::custom::sanitize_slug(&env.name);
                st.env = env;
                st.confirm_delete_env = false;
                st.ui_dirty = true;
            }
            Action::StudioSaveEnv => {
                st.env.id = crate::sim::custom::sanitize_slug(&st.env.name);
                match cache.registry.save_environment(st.env.clone()) {
                    Ok(_) => {
                        st.confirm_delete_env = false;
                        st.ui_dirty = true;
                        show(format!("Saved level '{}' to plants/environments/.", st.env.name));
                    }
                    Err(e) => show(format!("Save level failed: {e}")),
                }
            }
            Action::StudioDeleteEnv => {
                if !st.confirm_delete_env {
                    st.confirm_delete_env = true;
                    st.ui_dirty = true;
                } else {
                    let id = st.env.id.clone();
                    match cache.registry.delete_environment(&id) {
                        Ok(()) => {
                            st.confirm_delete_env = false;
                            st.env = CustomEnvironment::from_biome(st.preview_biome);
                            st.ui_dirty = true;
                            show(format!("Deleted level '{id}'."));
                        }
                        Err(e) => show(format!("Delete level failed: {e}")),
                    }
                }
            }
            Action::StudioCycleEnvBiome => {
                let i = Biome::ALL.iter().position(|&b| b == st.env.base_biome).unwrap_or(0);
                st.env.base_biome = Biome::ALL[(i + 1) % Biome::ALL.len()];
                st.preview_biome = st.env.base_biome;
                st.ui_dirty = true;
                st.preview_dirty = true;
            }
            Action::StudioAdjustEnv(idx, delta) => {
                let d = delta as f32;
                let e = &mut st.env;
                match idx {
                    0 => e.latitude += d * 5.0,
                    1 => e.temp_mean += d * 2.0,
                    2 => e.temp_amp += d * 1.5,
                    3 => e.rain_chance += d * 0.05,
                    4 => e.fertility += d * 0.15,
                    5 => e.moisture += d * 0.15,
                    6 => e.rockiness += d * 0.10,
                    7 => e.grass_density += d * 0.15,
                    _ => {}
                }
                e.normalize();
                st.ui_dirty = true;
            }
            _ => {}
        }
    }
}

fn type_fields(
    phase: Res<Phase>,
    mut st: ResMut<StudioState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut kb: MessageReader<KeyboardInput>,
) {
    if *phase != Phase::Studio {
        return;
    }
    let Some(field) = st.editing_field else { return };
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    if ctrl && keys.just_pressed(KeyCode::KeyV) {
        if let Some(clip) = clipboard_get() {
            let clean: String = clip.chars().filter(|c| !c.is_control()).take(32).collect();
            let dst = match field {
                0 => &mut st.plant.binomial,
                1 => &mut st.plant.common,
                2 => &mut st.plant.author,
                _ => &mut st.env.name,
            };
            dst.push_str(&clean);
            dst.truncate(36);
            st.ui_dirty = true;
        }
        return;
    }
    let mut changed = false;
    let mut stop_edit = false;
    for ev in kb.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        let dst = match field {
            0 => &mut st.plant.binomial,
            1 => &mut st.plant.common,
            2 => &mut st.plant.author,
            _ => &mut st.env.name,
        };
        match &ev.logical_key {
            Key::Enter | Key::Escape => {
                stop_edit = true;
                changed = true;
            }
            Key::Backspace => {
                dst.pop();
                changed = true;
            }
            Key::Space => {
                if dst.len() < 36 {
                    dst.push(' ');
                    changed = true;
                }
            }
            Key::Character(s) => {
                for ch in s.chars() {
                    if !ch.is_control() && dst.len() < 36 {
                        dst.push(ch);
                        changed = true;
                    }
                }
            }
            _ => {}
        }
    }
    if stop_edit {
        st.editing_field = None;
    }
    if changed {
        st.ui_dirty = true;
    }
}

/// Rebuild the live 3D preview plant in `Sim` whenever a Studio parameter changes.
fn sync_studio_preview(
    phase: Res<Phase>,
    mut st: ResMut<StudioState>,
    mut sim: ResMut<Sim>,
    mut clock: ResMut<Clock>,
    mut world_gen: ResMut<WorldGen>,
    mut home: ResMut<HomeRequest>,
) {
    if *phase != Phase::Studio || (!st.preview_dirty && !st.visual_dirty) {
        return;
    }
    let need_sim = st.preview_dirty;
    st.preview_dirty = false;
    st.visual_dirty = false;

    let biome_changed = sim.0.biome() != st.preview_biome;
    if biome_changed || !sim.0.rivals.is_empty() {
        let mut w = World::new_in(777, st.preview_biome);
        // Clear rivals so the turntable focuses cleanly on your plant character.
        w.rivals.clear();
        sim.0 = w;
        world_gen.0 += 1;
        home.0 = true;
    }

    let mut p = if need_sim || biome_changed {
        let dna = st.plant.typical_dna();
        grow_preview_body(&dna, st.plant.body, st.preview_days, st.preview_biome)
    } else {
        sim.0.player.clone()
    };
    p.apply_custom(&st.plant);

    // Optional live stress preview so colour/contrast tuning is immediate.
    for (_, ph) in p.phytomers.iter_mut().enumerate() {
        if let Some(l) = &mut ph.leaf {
            match st.preview_stress {
                1 => l.water = 0.22,
                2 => l.n_rel = 0.20,
                3 => l.light = 0.12,
                _ => {}
            }
        }
    }

    // Optional live flower/fruit preview on upper nodes.
    p.flowers.clear();
    if st.preview_bloom > 0 {
        let stage = match st.preview_bloom {
            1 => Stage::Bud,
            2 => Stage::Open,
            _ => Stage::Ripe,
        };
        let mut tips: Vec<usize> = p.living().filter(|(_, ph)| ph.tip || ph.leaf.is_some()).map(|(i, _)| i).collect();
        tips.reverse();
        tips.truncate(10);
        for node in tips {
            p.flowers.push(Flower { node, stage, days: 6.0, size: 1.0, starved: 0, took_tip: false });
        }
    }

    sim.0.player = p;
    sim.0.player_name = st.plant.binomial.clone();
    sim.0.version += 1;

    // Set time-of-day lighting (Dawn = 7:00, Noon = 12:30, Dusk = 17:30).
    let frac = match st.preview_time {
        0 => 7.0 / 24.0,
        1 => 12.5 / 24.0,
        _ => 17.5 / 24.0,
    };
    clock.paused = true;
    clock.into_day = frac * clock.day_seconds();
    st.ui_dirty = true;
}

/// Automatically reload custom `leaf.png` / `bark.png` if edited externally while in Plant Studio.
fn hot_reload_textures(
    time: Res<Time<Real>>,
    phase: Res<Phase>,
    mut st: ResMut<StudioState>,
    mut cache: ResMut<CustomOrganCache>,
    mut images: ResMut<Assets<Image>>,
) {
    if *phase != Phase::Studio {
        return;
    }
    st.hot_reload_timer += time.delta_secs();
    if st.hot_reload_timer < 1.0 {
        return;
    }
    st.hot_reload_timer = 0.0;
    let prev_gen = cache.generation;
    let _ = cache.get_or_reload(&st.plant.id, &mut images);
    if cache.generation != prev_gen {
        st.ui_dirty = true;
        st.preview_dirty = true;
    }
}
