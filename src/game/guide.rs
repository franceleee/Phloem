//! The in-game Guide: every control, number and idea, grouped by topic. Opened by the Guide
//! button, F1 or H, on the seed screen and in the game. The text lives in guide_text.rs, which
//! is also where the tooltips come from.

use super::guide_text::{Topic, ENTRIES};
use super::widgets::*;
use bevy::prelude::*;

pub struct GuidePlugin;

impl Plugin for GuidePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GuideState>().add_systems(Update, (guide_input, guide_rebuild.after(guide_input), guide_looks));
    }
}

#[derive(Resource)]
pub struct GuideState {
    pub open: bool,
    pub topic: usize,
    pub entry: usize,
    dirty: bool,
}

impl Default for GuideState {
    fn default() -> Self {
        GuideState { open: false, topic: 0, entry: 0, dirty: false }
    }
}

#[derive(Component)]
struct GuidePanel;

fn guide_input(keys: Res<ButtonInput<KeyCode>>, mut pressed: MessageReader<Pressed>, mut st: ResMut<GuideState>, choosing: Res<super::Phase>) {
    let typing_name = *choosing == super::Phase::Choosing; // H types into the name box there
    let mut toggle = keys.just_pressed(KeyCode::F1) || (!typing_name && keys.just_pressed(KeyCode::KeyH));
    if st.open && keys.just_pressed(KeyCode::Escape) {
        toggle = true;
    }
    for Pressed(a) in pressed.read() {
        match *a {
            Action::Guide => toggle = !toggle,
            Action::GuideTopic(t) => {
                st.topic = t;
                st.entry = ENTRIES.iter().position(|e| e.topic == Topic::ALL[t]).unwrap_or(0);
                st.dirty = true;
            }
            Action::GuideEntry(i) => {
                st.entry = i;
                // Show the entry's own topic in the list beside it.
                if let Some(t) = ENTRIES.get(i).and_then(|e| Topic::ALL.iter().position(|t| *t == e.topic)) {
                    st.topic = t;
                }
                st.dirty = true;
            }
            _ => {}
        }
    }
    if toggle {
        st.open = !st.open;
        st.dirty = true;
    }
}

fn guide_rebuild(mut commands: Commands, mut st: ResMut<GuideState>, old: Query<Entity, With<GuidePanel>>) {
    if !st.dirty {
        return;
    }
    st.dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    if !st.open {
        return;
    }
    let topic = Topic::ALL[st.topic.min(Topic::ALL.len() - 1)];
    let entry = &ENTRIES[st.entry.min(ENTRIES.len() - 1)];
    commands
        .spawn((
            panel_node(Node {
                position_type: PositionType::Absolute,
                left: px(380),
                top: px(56),
                width: px(840),
                height: Val::Vh(82.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(14)),
                row_gap: px(10),
                ..default()
            }),
            GlobalZIndex(20),
            GuidePanel,
        ))
        .with_children(|p| {
            p.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                row.spawn((Text::new("Guide"), font(TYPE_TITLE), TextColor(TEXT), TextLayout::default().with_no_wrap(), Node { margin: UiRect::right(px(10)), ..default() }));
                for (i, t) in Topic::ALL.iter().enumerate() {
                    let tip = format!("{}\nShows the Guide's entries about {}.", t.name(), t.name().to_lowercase());
                    row.spawn(button(t.name(), Action::GuideTopic(i), tip));
                }
                row.spawn(Node { flex_grow: 1.0, ..default() });
                row.spawn(button("Close", Action::Guide, "Close\nCloses the Guide."));
            });
            p.spawn(Node { column_gap: px(14), flex_grow: 1.0, min_height: px(0), ..default() }).with_children(|row| {
                // The list of entries scrolls when a topic has more than fit.
                let list = row
                    .spawn(scroll_area(Node { row_gap: px(4), width: px(200), flex_shrink: 0.0, min_height: px(0), ..default() }, false))
                    .with_children(|list| {
                        for (i, e) in ENTRIES.iter().enumerate().filter(|(_, e)| e.topic == topic) {
                            list.spawn((
                                Node { width: percent(100), flex_shrink: 0.0, ..default() },
                                children![button(e.name, Action::GuideEntry(i), format!("{}\n{}", e.name, e.tip))],
                            ));
                        }
                    })
                    .id();
                row.spawn(scroll_bar(list));
                // The page scrolls with the wheel, Page Up and Page Down, Ctrl+Home and Ctrl+End,
                // and its scroll bar.
                let page = row
                    .spawn((
                        scroll_area(Node { row_gap: px(10), flex_grow: 1.0, min_height: px(0), padding: UiRect::all(px(12)), border: UiRect::all(px(1)), ..default() }, true),
                        BackgroundColor(OVERLAY_FILL),
                        BorderColor::all(OVERLAY_EDGE),
                    ))
                    .with_children(|page| {
                    page.spawn((Text::new(entry.name), font(TYPE_TITLE), TextColor(TEXT)));
                    page.spawn((Text::new(entry.tip), font(TYPE_BODY), TextColor(TEXT)));
                    if !entry.body.is_empty() {
                        page.spawn((Text::new(entry.body), font(TYPE_BODY), TextColor(MUTED)));
                    }
                    if !entry.keys.is_empty() {
                        page.spawn((Text::new(format!("Key: {}", entry.keys)), font(TYPE_BODY), TextColor(MUTED)));
                    }
                })
                .id();
                row.spawn(scroll_bar(page));
            });
        });
}

/// The open topic and entry show lit, like other "on" buttons.
fn guide_looks(st: Res<GuideState>, mut q: Query<&mut Btn>) {
    let shown = ENTRIES.get(st.entry).map(|e| e.topic);
    for mut b in &mut q {
        let on = match b.action {
            Action::GuideTopic(t) => shown == Some(Topic::ALL[t]),
            Action::GuideEntry(i) => i == st.entry,
            Action::Guide => st.open,
            _ => continue,
        };
        if b.on != on {
            b.on = on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::guide_text::{entry, ENTRIES};
    use super::*;

    fn words(s: &str) -> usize {
        s.split_whitespace().count()
    }

    #[test]
    fn every_control_has_a_guide_entry() {
        use super::super::{Layer, MapMode};
        let all = [
            Action::Pause, Action::Speed(1), Action::Home, Action::Autopilot,
            Action::Map(MapMode::Normal), Action::Map(MapMode::Light), Action::Map(MapMode::Moisture), Action::Map(MapMode::Nitrogen),
            Action::Layer(Layer::Above), Action::Layer(Layer::Below), Action::Reroll, Action::Plant,
            Action::Save, Action::Continue, Action::Load, Action::LoadGame(0), Action::Back,
            Action::Guide, Action::GuideTopic(0), Action::GuideEntry(0), Action::Biome(0), Action::Biome(1), Action::Biome(2), Action::Biome(3), Action::Biome(4),
            Action::RestPlan, Action::Site(0), Action::Site(1), Action::Site(2), Action::Neighbours,
            Action::Start(0), Action::Start(1), Action::Start(2), Action::Start(3),
            Action::AntPact, Action::Nodules, Action::Carnivory, Action::Parasite, Action::EmergencyShed, Action::FungusDeal, Action::PlayOffspring(0),
            Action::NewSeed, Action::QuitGame, Action::ToggleFullscreen, Action::SoundMute, Action::SoundVolume(50),
        ];
        for a in all {
            assert!(entry(a.guide_key()).is_some(), "{a:?} has no Guide entry");
        }
        // Every tooltip taken from the Guide by key, in the HUD and the seed screen, exists.
        for src in [include_str!("ui.rs"), include_str!("choose.rs")] {
            for part in src.split("guide_text::tip(\"").skip(1) {
                let key = &part[..part.find('"').unwrap()];
                assert!(entry(key).is_some(), "tooltip key {key} has no Guide entry");
            }
        }
    }

    #[test]
    fn entries_are_unique_and_short() {
        for (i, e) in ENTRIES.iter().enumerate() {
            assert!(ENTRIES.iter().skip(i + 1).all(|o| o.key != e.key), "{} twice", e.key);
            assert!(words(e.tip) <= 60, "{}: tip has {} words", e.key, words(e.tip));
            // The page and the list scroll, so bodies can be as long as they need to be.
            assert!(words(e.body) <= 3000, "{}: body has {} words", e.key, words(e.body));
        }
    }

    #[test]
    fn whats_new_names_this_version() {
        let v = env!("CARGO_PKG_VERSION");
        assert!(entry("whats_new").unwrap().body.contains(&format!("{v}:")), "What's new has no line for {v}");
    }
}
