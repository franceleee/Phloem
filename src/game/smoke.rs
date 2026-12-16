//! Smoke test: the game runs off-screen for a few hundred frames while the simulation is pushed
//! through about two years, then prints a report and exits (0 = healthy).

use super::camera::CameraRig;
use super::choose::ChooseState;
use super::widgets::{Action, Pressed};
use super::{Clock, Layer, MapMode, Phase, Sim};
use crate::sim::biome::Biome;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

/// Folder for smoke-test screenshots (from --shots DIR).
#[derive(Resource, Clone)]
pub struct ShotDir(pub Option<String>);

/// The biome the smoke test picks on the seed screen (from --biome).
#[derive(Resource, Clone, Copy)]
pub struct SmokeBiome(pub Biome);

pub struct SmokePlugin;

impl Plugin for SmokePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SmokeState::default()).add_systems(Update, smoke_drive);
    }
}

#[derive(Resource, Default)]
struct SmokeState {
    frames: u32,
    frame_ms: Vec<f32>,
    started: Option<std::time::Instant>,
    continued: bool,
    codes: Vec<String>,
}

const FRAMES: u32 = 420;

#[allow(clippy::too_many_arguments)]
fn smoke_drive(
    mut commands: Commands,
    time: Res<Time>,
    shots: Res<ShotDir>,
    mut st: ResMut<SmokeState>,
    mut sim: ResMut<Sim>,
    mut clock: ResMut<Clock>,
    mut mode: ResMut<MapMode>,
    mut layer: ResMut<Layer>,
    phase: Res<Phase>,
    mut choose: ResMut<ChooseState>,
    mut press: MessageWriter<Pressed>,
    current: Res<super::saves::CurrentGame>,
    save_as: Res<super::manual::SaveAsUi>,
    mut rig: Query<&mut CameraRig>,
    mut exit: MessageWriter<AppExit>,
    (biome, gaps, fallen, mut blooms, mut scrolls): (Res<SmokeBiome>, Res<super::gaps::Gaps>, Res<super::fallen::Fallen>, ResMut<super::bloom_split::BloomMode>, Query<(&mut ScrollPosition, &super::widgets::Scrolls)>),
) {
    let rainforest = biome.0 == Biome::Rainforest;
    if st.started.is_none() {
        st.started = Some(std::time::Instant::now());
    }
    st.frames += 1;
    let shot = |commands: &mut Commands, name: &str| {
        if let Some(dir) = &shots.0 {
            let path = format!("{dir}/{name}.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
    };
    // The seed screen, then planting the first seed the way the player would; if --biome differs
    // from the starting biome, switch Place first.
    if st.frames == 10 && biome.0 != sim.0.biome() {
        let i = Biome::ALL.iter().position(|b| *b == biome.0).unwrap_or(0);
        press.write(Pressed(Action::Biome(i)));
    }
    if st.frames == 14 {
        if choose.biome != biome.0 || sim.0.biome() != biome.0 {
            println!("SMOKE FAILED: the seed screen did not switch to the {}", biome.0.name());
            exit.write(AppExit::error());
        }
        shot(&mut commands, "0a_choose_seed");
    }
    if st.frames == 16 {
        choose.selected = Some(0);
        st.codes = choose.codes();
        press.write(Pressed(Action::KeepSeed(0)));
    }
    if st.frames == 20 {
        press.write(Pressed(Action::Reroll));
    }
    if st.frames == 26 {
        // Keep: the kept seed stayed, the others changed.
        let now = choose.codes();
        if now[0] != st.codes[0] || now[1] == st.codes[1] {
            println!("SMOKE FAILED: Keep did not hold the seed through Reroll");
            exit.write(AppExit::error());
        }
    }
    // Choose a species from the library the way the player would (Palms filter, then a palm),
    // picture it, then go back to Any species (the kept seed stays) before planting.
    if st.frames == 30 {
        press.write(Pressed(Action::SpeciesFilter(3)));
        if let Some(i) = crate::sim::species::catalog().iter().position(|c| c.body.growth_form == crate::sim::structure::GrowthForm::SingleCrown) {
            press.write(Pressed(Action::CatalogSpecies(i)));
        }
    }
    if st.frames == 40 {
        if choose.catalog_species.is_none() || choose.filter != 3 {
            println!("SMOKE FAILED: choosing a species from the list did not take");
            exit.write(AppExit::error());
        }
        shot(&mut commands, "0c_species_chosen");
    }
    if st.frames == 44 {
        press.write(Pressed(Action::SpeciesFilter(0)));
        press.write(Pressed(Action::Species(None)));
    }
    if st.frames == 50 {
        // With --saves and a game already there: Continue it, like the player would.
        st.continued = choose.can_continue();
        press.write(Pressed(if st.continued { Action::Continue } else { Action::Plant }));
    }
    if st.frames < 90 {
        if st.frames == 86 {
            if *phase != Phase::Playing {
                println!("SMOKE FAILED: the seed was not planted");
                exit.write(AppExit::error());
            }
            if st.continued {
                println!("SMOKE continued a saved game: day={} name={}", sim.0.climate.day, sim.0.player_name);
                if sim.0.climate.day == 0 {
                    println!("SMOKE FAILED: Continue did not load the saved game");
                    exit.write(AppExit::error());
                }
            }
            if !st.continued && sim.0.biome() != biome.0 {
                println!("SMOKE FAILED: the game was not planted in the {}", biome.0.name());
                exit.write(AppExit::error());
            }
            shot(&mut commands, "0b_start_paused_home");
        }
        return;
    }
    if st.frames == 90 {
        sim.0.autopilot = true; // exercise the autopilot through the run
        clock.paused = false;
    }
    // Steer the roots a metre out before the Below shot (the autopilot may re-aim them).
    if st.frames == 120 {
        let w = &mut sim.0;
        let o = w.player.origin;
        w.set_root_target(Some([o.x + 0.8, o.z - 0.6]));
    }
    if st.frames == 268 {
        let p = &sim.0.player;
        println!("SMOKE roots target={:?} shift=[{:.2}, {:.2}] reach={:.2}", p.root_target, p.root_shift[0], p.root_shift[1], p.max_root_shift());
    }
    // The Below layer once, in the first summer.
    if st.frames == 250 {
        *layer = Layer::Below;
    }
    if st.frames == 268 {
        shot(&mut commands, "3b_below_ground");
    }
    if st.frames == 270 {
        *layer = Layer::Above;
    }
    // The Guide once.
    if st.frames == 360 || st.frames == 376 {
        press.write(Pressed(Action::Guide));
    }
    // A long entry, at its top and then scrolled to its end.
    if st.frames == 362 {
        if let Some(i) = super::guide_text::ENTRIES.iter().position(|e| e.key == "steer_roots") {
            press.write(Pressed(Action::GuideEntry(i)));
        }
    }
    if st.frames == 366 {
        shot(&mut commands, "6_guide");
    }
    if st.frames == 368 {
        for (mut pos, s) in &mut scrolls {
            if s.keys {
                pos.y = 10_000.0;
            }
        }
    }
    if st.frames == 372 {
        let y: Vec<f32> = scrolls.iter().filter(|(_, s)| s.keys).map(|(p, _)| p.y).collect();
        println!("SMOKE guide page scrolled to {y:?}");
        shot(&mut commands, "6b_guide_scrolled");
    }
    // Gaea mode once, with the light grid.
    if st.frames == 344 {
        press.write(Pressed(Action::Gaea));
        press.write(Pressed(Action::GaeaToggle(5)));
    }
    if st.frames == 354 {
        shot(&mut commands, "8_gaea");
    }
    if st.frames == 356 {
        press.write(Pressed(Action::Gaea));
        press.write(Pressed(Action::GaeaToggle(5)));
    }
    // The rainforest once (Gaea switch), between the whole-plot and light-map shots, in a woodland run.
    if !rainforest && (st.frames == 302 || st.frames == 333) {
        press.write(Pressed(Action::GaeaToggle(6)));
    }
    if rainforest && (st.frames == 172 || st.frames == 230) {
        let c = &sim.0.climate;
        println!("SMOKE rainforest frame={} day={} season={} rest={:?} temp={:.1} wet_mm={:.0}", st.frames, c.day, c.season().name(), c.rest(), c.temp, c.wet_mm);
        let dec: Vec<f32> = sim.0.rivals.iter().filter(|r| r.alive && r.deciduous() && r.height > 1.0).map(|r| r.foliage()).collect();
        println!("SMOKE rainforest drought-deciduous neighbours over 1 m: {} (mean leaf {:.2})", dec.len(), dec.iter().sum::<f32>() / dec.len().max(1) as f32);
    }
    // The fungus trading, for the ledger shot (met by now in a normal game; made sure of here).
    if st.frames == 236 {
        let w = &mut sim.0;
        if !w.fungus.met() {
            w.fungus.met_day = Some(w.climate.day);
        }
        w.player.trade = 0.8;
    }
    if st.frames == 250 {
        let f = &sim.0.fungus;
        println!("SMOKE fungus met={:?} radius={:.2} suitor={:?} today={:?}", f.met_day, f.radius, f.suitor, f.today);
    }
    if st.frames == 260 {
        sim.0.player.trade = 0.0;
    }
    // In the woodland frame 240 falls in winter, when nothing is traded: its trading shot is
    // taken the next summer instead.
    if !rainforest && st.frames == 318 {
        let w = &mut sim.0;
        if !w.fungus.met() {
            w.fungus.met_day = Some(w.climate.day);
        }
        w.player.trade = 0.8;
    }
    if !rainforest && st.frames == 328 {
        sim.0.player.trade = 0.0;
    }
    // The Neighbourhood ledger once.
    if st.frames == 244 || st.frames == 256 {
        press.write(Pressed(Action::Neighbours));
    }
    if st.frames == 252 {
        shot(&mut commands, if rainforest { "rf10_neighbours" } else { "14_neighbours" });
    }
    // Settings once.
    if st.frames == 380 || st.frames == 392 {
        press.write(Pressed(Action::Settings));
    }
    if st.frames == 388 {
        shot(&mut commands, "7_settings");
    }
    // Save as once: open, type is skipped (the default name stays), Save.
    if st.frames == 398 {
        press.write(Pressed(Action::SaveAs));
    }
    if st.frames == 404 {
        if !save_as.open {
            println!("SMOKE FAILED: Save as did not open");
            exit.write(AppExit::error());
            return;
        }
        shot(&mut commands, "9_save_as");
    }
    if st.frames == 408 {
        press.write(Pressed(Action::ConfirmSaveAs));
    }
    // The inner view for its close shot of the aphids.
    if st.frames == 141 {
        commands.insert_resource(super::signals::InnerView(true));
    }
    if st.frames == 148 {
        commands.insert_resource(super::signals::InnerView(false));
    }
    // An aphid colony on the young tips, so the close summer shot shows them.
    if st.frames == 144 {
        use rand::SeedableRng;
        let mut r = rand_chacha::ChaCha8Rng::seed_from_u64(7);
        sim.0.player.infest(&mut r, 6);
    }
    // Snails near the seedling, so they get a close shot; gone again right after.
    if st.frames == 106 && !rainforest {
        let day = sim.0.climate.day;
        sim.0.hazards.current = Some(crate::sim::events::Hazard { kind: crate::sim::events::HazardKind::Grazers, start: day, days: 60, strength: 1.5 });
    }
    if st.frames == 128 && !rainforest {
        sim.0.hazards.current = None;
    }
    // The Ant pact on while the aphids are on the plant, so the close summer shot shows the ants
    // tending them.
    if st.frames == 144 {
        sim.0.player.ant_pact = true;
    }
    if st.frames == 156 {
        sim.0.player.ant_pact = false;
    }
    // One of each animal posed round the plant, for their close shot.
    if st.frames == 160 {
        commands.insert_resource(super::critters::CritterShowcase);
        // Some sunlit leaves bitten by snails, some sucked by aphids and some chewed by
        // caterpillars, so the damage shows too.
        let p = &mut sim.0.player;
        let mut lit: Vec<usize> = p.living().filter(|(_, ph)| ph.leaf.is_some()).map(|(i, _)| i).collect();
        lit.sort_by(|a, b| {
            let la = p.phytomers[*a].leaf.as_ref().map(|l| l.light).unwrap_or(0.0);
            let lb = p.phytomers[*b].leaf.as_ref().map(|l| l.light).unwrap_or(0.0);
            lb.partial_cmp(&la).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (k, i) in lit.into_iter().take(24).enumerate() {
            if let Some(l) = &mut p.phytomers[i].leaf {
                match k % 3 {
                    0 => l.bitten = 0.2 + 0.1 * (k % 5) as f32,
                    1 => l.sapped = 0.5 + 0.1 * (k % 5) as f32,
                    _ => l.chewed = 0.25 + 0.12 * (k % 5) as f32,
                }
            }
        }
        sim.0.version += 1;
    }
    if st.frames == 168 {
        commands.remove_resource::<super::critters::CritterShowcase>();
    }
    // A real caterpillar hatch in the crown, for its close shot (the plant is tall enough by now).
    if st.frames == 300 {
        let day = sim.0.climate.day;
        sim.0.hazards.upcoming = None;
        sim.0.hazards.current = Some(crate::sim::events::Hazard { kind: crate::sim::events::HazardKind::Caterpillars, start: day, days: 60, strength: 2.0 });
    }
    // Look at the leaves they are eating, high in the crown.
    if st.frames == 303 {
        let p = &sim.0.player;
        let high: Vec<Vec3> = p.canopy_leaves().into_iter().take(8).filter_map(|i| p.phytomers[i].leaf.as_ref().map(|l| l.pos)).collect();
        if let (false, Ok(mut r)) = (high.is_empty(), rig.single_mut()) {
            r.focus = high.iter().copied().sum::<Vec3>() / high.len() as f32;
            r.follow = false;
            r.homing = false;
        }
    }
    if st.frames == 311 {
        if let Ok(mut r) = rig.single_mut() {
            r.homing = true;
            r.follow = true;
        }
        if sim.0.hazards.current.is_some() {
            println!("SMOKE caterpillars hatched, plant {:.2} m, {} high leaves, chewed {:.1} cm2 so far", sim.0.player.height(), sim.0.player.canopy_leaves().len(), sim.0.grazed * 1e4);
        }
        sim.0.hazards.current = None;
    }
    // The toxin ring, for its close shot.
    if st.frames == 204 {
        sim.0.player.toxin = 0.7;
    }
    if st.frames == 220 {
        sim.0.player.toxin = 0.0;
    }
    // Every aroid and pitcher plant form in a ring round the plant, for their close shot.
    if st.frames == 224 && rainforest {
        commands.insert_resource(super::props::PropShowcase);
    }
    // Flowers in every stage on the plant, for their close shot near the end.
    if st.frames == 406 {
        let p = &mut sim.0.player;
        p.start_flowers(8);
        for (k, f) in p.flowers.iter_mut().enumerate() {
            let (stage, size) = [(crate::sim::bloom::Stage::Bud, 0.0), (crate::sim::bloom::Stage::Open, 0.0), (crate::sim::bloom::Stage::Fruit, 0.5), (crate::sim::bloom::Stage::Ripe, 1.0)][k % 4];
            f.stage = stage;
            f.size = size;
            f.days = 0.0;
        }
        sim.0.version += 1;
    }
    // Close the Save as box (it stays open without a saves folder) and look at the flowers.
    if st.frames == 410 {
        if save_as.open && current.path.is_none() {
            press.write(Pressed(Action::CancelSaveAs));
        }
        let p = &sim.0.player;
        let at: Vec<Vec3> = p.flowers.iter().filter_map(|f| p.phytomers.get(f.node)).map(|ph| ph.top()).collect();
        if let (Some(first), Ok(mut r)) = (at.first(), rig.single_mut()) {
            r.focus = *first;
            r.follow = false;
            r.homing = false;
        }
    }
    // Rainforest: look at the nearest canopy gap that lets light through (the storm at frame 274
    // fells trees).
    if rainforest && st.frames == 312 {
        if let (Some(at), Ok(mut r)) = (gaps.nearest_lit(&sim.0), rig.single_mut()) {
            r.focus = at;
            r.follow = false;
            r.homing = false;
        }
    }
    if rainforest && st.frames == 324 {
        if let Ok(mut r) = rig.single_mut() {
            r.homing = true;
            r.follow = true;
        }
    }
    // Make sure the storm breaks something, so the broken branches on the ground get a shot.
    if st.frames == 287 {
        use rand::SeedableRng;
        let mut r = rand_chacha::ChaCha8Rng::seed_from_u64(11);
        let broken = sim.0.player.storm(1.0, &mut r);
        sim.0.version += 1;
        println!("SMOKE storm broke {broken} branches");
    }
    // Rainforest: the plot once with every paper plant in flower and fruit (Gaea's Blooms: On).
    if rainforest && st.frames == 326 {
        *blooms = super::bloom_split::BloomMode::On;
    }
    if rainforest && st.frames == 334 {
        *blooms = super::bloom_split::BloomMode::Auto;
    }
    if st.frames == 290 {
        println!("SMOKE storm-broken branches lying={}", fallen.lying());
    }
    // A storm, so its gusts and blown leaves get a shot.
    if st.frames == 274 {
        let day = sim.0.climate.day;
        sim.0.hazards.current = Some(crate::sim::events::Hazard { kind: crate::sim::events::HazardKind::Storm, start: day, days: 40, strength: 0.9 });
    }
    if st.frames > 100 {
        st.frame_ms.push(time.delta_secs() * 1000.0);
    }
    clock.speed = 5;
    // Screenshots from the off-screen window at a few moments and zoom levels.
    if let Some(dir) = &shots.0 {
        let woodland: [(u32, f32, MapMode, &str, f32); 27] = [
            (310, 1.0, MapMode::Normal, "20_caterpillars", 0.54),
            (291, 1.8, MapMode::Normal, "18_storm_branches", 0.54),
            (147, 1.2, MapMode::Normal, "16_inner_view", 0.54),
            (326, 8.0, MapMode::Normal, "17_fungus_trading", 0.54),
            (176, 7.0, MapMode::Normal, "3c_fruit_a", 0.54),
            (184, 7.0, MapMode::Normal, "3c_fruit_b", 0.54),
            (115, 0.6, MapMode::Normal, "1_seedling_close", 0.54),
            (124, 1.6, MapMode::Normal, "1b_snails_close", 0.54),
            (127, 0.7, MapMode::Normal, "1c_snails_on_leaves", 0.54),
            (153, 0.8, MapMode::Normal, "2c_ants_and_aphids", 0.54),
            (418, 1.6, MapMode::Normal, "15b_butterflies", 0.5),
            (166, 1.0, MapMode::Normal, "19_critter_showcase", 0.54),
            (135, 22.0, MapMode::Moisture, "5b_water_map_early", 0.54),
            (362, 22.0, MapMode::Moisture, "5c_water_map_later", 0.54),
            (150, 1.5, MapMode::Normal, "2_plant_summer", 0.54),
            (195, 22.0, MapMode::Normal, "2b_first_winter", 0.54),
            (230, 6.0, MapMode::Normal, "3_neighbourhood_autumn", 0.54),
            (300, 22.0, MapMode::Normal, "4_whole_plot", 0.54),
            (316, 6.0, MapMode::Normal, "9a_rainforest_close", 0.54),
            (330, 22.0, MapMode::Normal, "9b_rainforest_plot", 0.54),
            (340, 22.0, MapMode::Light, "5_light_map", 0.54),
            (160, 5.0, MapMode::Normal, "10_summer_dawn", 0.27),
            (172, 5.0, MapMode::Normal, "11_summer_night", 0.96),
            (286, 6.0, MapMode::Normal, "12_storm", 0.54),
            (205, 3.0, MapMode::Normal, "13_props_close", 0.54),
            (218, 2.0, MapMode::Normal, "13b_toxin_ring", 0.54),
            (416, 0.8, MapMode::Normal, "15_flowers_close", 0.54),
        ];
        // A rainforest game: the first wet season, the dry season (day of year 200 until the
        // rains; early rains can come from day 240, about frame 170), and the next wet season.
        let rain: [(u32, f32, MapMode, &str, f32); 22] = [
            (310, 1.0, MapMode::Normal, "rf20_caterpillars", 0.54),
            (332, 22.0, MapMode::Normal, "rf18_blooms_on", 0.54),
            (291, 1.8, MapMode::Normal, "rf17_storm_branches", 0.54),
            (322, 9.0, MapMode::Normal, "rf16_light_gap", 0.5),
            (182, 10.0, MapMode::Normal, "rf15_late_dry_close", 0.54),
            (147, 1.2, MapMode::Normal, "rf12_inner_view", 0.54),
            (240, 8.0, MapMode::Normal, "rf13_fungus_trading", 0.54),
            (134, 6.0, MapMode::Normal, "rf14_morning_mist", 0.27),
            (115, 0.6, MapMode::Normal, "rf1_seedling_close", 0.54),
            (140, 6.0, MapMode::Normal, "rf2_wet_season", 0.54),
            (160, 22.0, MapMode::Normal, "rf4_dry_season_plot", 0.54),
            (172, 6.0, MapMode::Normal, "rf3_dry_season", 0.54),
            (192, 22.0, MapMode::Normal, "rf4b_late_dry_plot", 0.54),
            (230, 1.5, MapMode::Normal, "rf5_wet_again_close", 0.54),
            (300, 22.0, MapMode::Normal, "rf6_wet_season_plot", 0.54),
            (340, 22.0, MapMode::Light, "rf7_light_map", 0.54),
            (286, 6.0, MapMode::Normal, "rf8_storm", 0.54),
            (205, 3.0, MapMode::Normal, "rf9_props_close", 0.54),
            (166, 1.0, MapMode::Normal, "rf19_critter_showcase", 0.54),
            (218, 2.0, MapMode::Normal, "rf9b_toxin_ring", 0.54),
            (236, 2.8, MapMode::Normal, "rf9c_new_plants", 0.54),
            (416, 0.8, MapMode::Normal, "rf11_flowers_close", 0.54),
        ];
        let plan: &[(u32, f32, MapMode, &str, f32)] = if rainforest { &rain } else { &woodland };
        for &(frame, zoom, m, name, at) in plan {
            // Set up 8 frames ahead, but never before the shot just before this one is taken,
            // or that shot would get this one's zoom and time of day.
            let prev = plan.iter().map(|p| p.0).filter(|f| *f < frame).max().unwrap_or(0);
            if st.frames == (frame - 8).max(prev + 1) {
                if let Ok(mut r) = rig.single_mut() {
                    r.view_height = zoom;
                    r.homing = false;
                    // The critter close-ups look down more steeply, over the leaves in front.
                    let steep = name.contains("critter") || name.contains("caterpillars") || name == "1c_snails_on_leaves" || name == "2c_ants_and_aphids";
                    r.pitch = if steep { 55f32.to_radians() } else { super::camera::HOME_PITCH.to_radians() };
                }
                *mode = m;
                clock.paused = true;
                clock.into_day = clock.day_seconds() * at; // 0.54: about 1 pm
            }
            if st.frames == frame {
                let path = format!("{dir}/{name}.png");
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            }
        }
    }
    // Push the simulation along: two extra days per frame.
    for _ in 0..2 {
        sim.0.step_day();
    }
    if st.frames < FRAMES {
        return;
    }
    let w = &sim.0;
    let p = &w.player;
    let mut ms = st.frame_ms.clone();
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let avg = ms.iter().sum::<f32>() / ms.len().max(1) as f32;
    let p95 = ms.get(ms.len() * 95 / 100).copied().unwrap_or(0.0);
    println!("SMOKE frames={} wall={:.1}s", st.frames, st.started.unwrap().elapsed().as_secs_f32());
    println!("SMOKE frame_ms avg={avg:.2} p95={p95:.2} (includes 2 simulated days per frame)");
    println!("SMOKE day={} year={} season={}", w.climate.day, w.climate.year(), w.climate.season().name());
    println!(
        "SMOKE plant alive={} height={:.2}m phytomers={} leaves={} roots={:.2}g stored_sugar={:.2}g",
        p.alive,
        p.height(),
        p.living().count(),
        p.leaf_count(),
        p.root_mass,
        p.root_sugar
    );
    println!("SMOKE rivals alive={} events={}", w.alive_rivals(), w.events.len());
    let (open, lit) = gaps.counts();
    println!("SMOKE light gaps open={open} lit={lit}");
    let b = &p.bloom;
    println!(
        "SMOKE flowering age={:.0} from={:.0} can={} on_plant={} first_bud={:?} first_seed={:?} seeds={}",
        p.age_days(),
        p.flowering_age(),
        p.can_flower(),
        p.flowers.len(),
        b.first_bud,
        b.first_seed,
        b.seeds
    );
    let ap = w.events.iter().filter(|e| e.text.starts_with("Autopilot:")).count();
    println!("SMOKE autopilot={} lines_in_log={ap} stomata={:.2} roots={:.2}", w.autopilot, p.stomata, p.root_priority);
    if let Some(game) = &current.path {
        let n = super::saves::manual_saves(game).len();
        println!("SMOKE manual_saves={n} save_as_open={}", save_as.open);
        if n == 0 || save_as.open {
            println!("SMOKE FAILED: Save as wrote no manual save");
            exit.write(AppExit::error());
            return;
        }
    }
    let healthy = p.height().is_finite() && w.rivals.iter().all(|r| r.height.is_finite() && r.reserve.is_finite()) && w.alive_rivals() > 0;
    if healthy {
        println!("SMOKE OK");
        exit.write(AppExit::Success);
    } else {
        println!("SMOKE FAILED: NaN or empty world");
        exit.write(AppExit::error());
    }
}

/// Plant Studio smoke test (--smoke-test --studio): visits every page and sub-panel, takes a
/// screenshot of each, checks a few controls do what they say, then exits (0 = healthy).
pub struct StudioSmokePlugin;

impl Plugin for StudioSmokePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(StudioSmokeState::default()).add_systems(Update, studio_smoke_drive);
    }
}

#[derive(Resource, Default)]
struct StudioSmokeState {
    frames: u32,
    failed: bool,
    shots: u32,
}

/// (frame, what to press, picture to take a few frames later).
fn studio_steps() -> Vec<(u32, Vec<Action>, &'static str)> {
    use Action::*;
    vec![
        (60, vec![StudioTab(0)], "s0_library"),
        (80, vec![StudioTab(1)], "s1_structure"),
        (100, vec![StudioTab(2), StudioSubTab(0)], "s2a_life_flowers"),
        (120, vec![StudioSubTab(1)], "s2b_life_spread"),
        (140, vec![StudioSubTab(2)], "s2c_life_habitat"),
        (160, vec![StudioSubTab(3)], "s2d_life_dna"),
        (180, vec![StudioTab(3), StudioSubTab(0)], "s3a_look_leaves"),
        (200, vec![StudioSubTab(1)], "s3b_look_bark"),
        (220, vec![StudioSubTab(2)], "s3c_look_colours"),
        (240, vec![StudioSubTab(3)], "s3d_look_neighbours"),
        (260, vec![StudioTab(4)], "s4_level"),
    ]
}

fn studio_smoke_drive(
    mut commands: Commands,
    shots: Res<ShotDir>,
    mut st: ResMut<StudioSmokeState>,
    mut studio: ResMut<super::studio::StudioState>,
    phase: Res<Phase>,
    toast: Res<super::Toast>,
    sim: Res<Sim>,
    custom_cache: Res<super::custom_tex::CustomOrganCache>,
    mut press: MessageWriter<Pressed>,
    mut exit: MessageWriter<AppExit>,
) {
    st.frames += 1;
    let f = st.frames;
    let fail = |st: &mut StudioSmokeState, msg: String| {
        println!("SMOKE FAILED: {msg}");
        st.failed = true;
    };
    if f == 5 && *phase != Phase::Studio {
        fail(&mut st, "the Studio did not open".into());
    }
    for (at, actions, name) in studio_steps() {
        if f == at {
            for a in actions {
                press.write(Pressed(a));
            }
        }
        if f == at + 12 {
            if let Some(dir) = &shots.0 {
                let path = format!("{dir}/{name}.png");
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
                st.shots += 1;
            }
        }
    }
    // Page and sub-panel switches land where they say.
    if f == 110 && (studio.tab != 2 || studio.life_sub != 0) {
        fail(&mut st, format!("Life page did not open (page {}, sub {})", studio.tab, studio.life_sub));
    }
    if f == 190 && (studio.tab != 3 || studio.look_sub != 0) {
        fail(&mut st, format!("Look page did not open (page {}, sub {})", studio.tab, studio.look_sub));
    }
    // A planned setting says it is not built yet.
    if f == 280 {
        press.write(Pressed(Action::StudioPlanned(2)));
    }
    if f == 284 && !toast.text.starts_with("Not built yet") {
        fail(&mut st, format!("a planned row gave no message (toast: {:?})", toast.text));
    }
    // Structure controls change the plant: the height ceiling.
    if f == 290 {
        studio.plant.body.max_height_m = 4.0;
        press.write(Pressed(Action::StudioAdjustHeight(1)));
    }
    if f == 294 {
        let b = studio.plant.body;
        if (b.max_height_m - 5.0).abs() > 0.01 {
            fail(&mut st, format!("Structure controls did not apply (height {})", b.max_height_m));
        }
    }
    // A single-crown palm on Structure: the side-bud genes are shown as unused.
    if f == 300 {
        if let Some(i) = studio.catalog.iter().position(|c| c.body.growth_form == crate::sim::structure::GrowthForm::SingleCrown) {
            press.write(Pressed(Action::StudioPickStock(i)));
            press.write(Pressed(Action::StudioTab(1)));
        } else {
            fail(&mut st, "no single-crown species in the catalog".into());
        }
    }
    if f == 330 {
        if let Some(dir) = &shots.0 {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/s1b_structure_palm.png")));
            st.shots += 1;
        }
    }
    // Leaf turnover on screen: a grown palm that keeps a short skirt of dead fronds, then a
    // rosette, each with its leaves at the top and no blob of old ones.
    for (at, binomial, days, shot) in [(340u32, "Licuala grandis", 730u32, "s1c_palm_skirt_2y"), (420, "Alocasia macrorrhizos", 365, "s1d_rosette_1y")] {
        if f == at {
            if let Some(i) = studio.catalog.iter().position(|c| c.binomial == binomial) {
                press.write(Pressed(Action::StudioPickStock(i)));
                press.write(Pressed(Action::StudioPreviewDays(days)));
            } else {
                fail(&mut st, format!("{binomial} is not in the catalog"));
            }
        }
        if f == at + 50 {
            if let Some(dir) = &shots.0 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{shot}.png")));
                st.shots += 1;
            }
            let p = &sim.0.player;
            let hanging = p.living().filter(|(_, ph)| ph.dead_frond.is_some()).count();
            println!("SMOKE studio {binomial} at {days} days: {} leaves, {hanging} dead fronds hanging", p.leaf_count());
            if binomial == "Licuala grandis" && hanging == 0 {
                fail(&mut st, "the grown Licuala shows no dead fronds".into());
            }
        }
    }
    // Practice model check: Cinchona rendered 3D trunk GLB + procedural paper-craft leaves.
    if f == 490 {
        if let Some(i) = custom_cache.registry.plants.iter().position(|p| p.id == "cinchona_practice") {
            press.write(Pressed(Action::StudioSelectPlant(i)));
            press.write(Pressed(Action::StudioPreviewDays(730)));
        } else {
            fail(&mut st, "cinchona_practice is not loaded in the custom plant registry".into());
        }
    }
    if f == 540 {
        if let Some(dir) = &shots.0 {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/s1e_cinchona_practice.png")));
            st.shots += 1;
        }
        println!("SMOKE studio cinchona_practice at 730 days: height={:.2} m", sim.0.player.height());
    }
    if f == 560 {
        if !sim.0.player.alive {
            fail(&mut st, "the preview plant is dead".into());
        }
        println!("SMOKE studio pages={} shots={} plant={} height={:.2} m", studio_steps().len(), st.shots, studio.plant.binomial, sim.0.player.height());
        if st.failed {
            exit.write(AppExit::error());
        } else {
            println!("SMOKE OK");
            exit.write(AppExit::Success);
        }
    }
}
