//! First-season milestones: short log lines for a young plant's firsts (its first true leaf, its
//! first branch, the first time it comes through each kind of weather), its height marks, and
//! each time it grows past a neighbour that was shading it. They are read from the plant's state
//! day by day, so nothing new is saved: after loading a game the watch starts from what the plant
//! already has, and nothing is announced twice for what it had before.

use super::{Phase, Sim};
use crate::sim::events::HazardKind;
use crate::sim::plant::Bud;
use crate::sim::structure::GrowthForm;
use crate::sim::world::World;
use bevy::prelude::*;
use std::collections::HashSet;

pub struct MilestonesPlugin;

impl Plugin for MilestonesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, watch);
    }
}

/// Firsts of weather are only announced while the plant is this young (days).
const YOUNG_DAYS: f32 = 400.0;
/// A seedling's first true leaves come within this many days (later, leaves coming back after a
/// rest are not a first).
const TRUE_LEAF_DAYS: f32 = 90.0;
/// Height marks (m) announced as the plant passes them (25 cm only for low-stature bodies).
const MARKS: [f32; 7] = [0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0];

/// What the plant had yesterday.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Seen {
    pub day: u32,
    pub seed: u64,
    pub leaves: usize,
    pub branches: usize,
    pub anchored: bool,
    pub height: f32,
    pub hazard: Option<HazardKind>,
    /// Neighbours taller than the plant that shaded it yesterday: id and height.
    pub shaders: Vec<(u32, f32)>,
}

pub fn look(w: &World) -> Seen {
    let p = &w.player;
    let h = p.height();
    Seen {
        day: w.climate.day,
        seed: w.seed,
        leaves: p.leaf_count(),
        branches: p.living().filter(|(_, ph)| ph.axil == Bud::Spent).count(),
        anchored: p.anchored_host.is_some(),
        height: h,
        hazard: w.hazards.current.as_ref().map(|z| z.kind),
        shaders: w.shade_rivals.iter().filter_map(|(id, _)| w.rivals.iter().find(|r| r.id == *id && r.alive && r.height > h)).map(|r| (r.id, r.height)).collect(),
    }
}

/// The weather a young plant has come through, as a log line.
fn came_through(kind: HazardKind) -> Option<&'static str> {
    Some(match kind {
        HazardKind::DrySpell => "its first dry spell",
        HazardKind::HeatWave => "its first heat wave",
        HazardKind::LateFrost => "its first late frost",
        HazardKind::Storm => "its first storm",
        HazardKind::Aphids => "its first aphids",
        HazardKind::Grazers => "the snails",
        HazardKind::Caterpillars => "its first caterpillars",
        _ => return None,
    })
}

/// The lines to log for the change from yesterday to today. `told` remembers what this session
/// already said (weather firsts and passed neighbours), so nothing repeats.
pub fn lines(w: &World, before: &Seen, now: &Seen, told: &mut HashSet<String>) -> Vec<String> {
    let p = &w.player;
    let mut out = Vec::new();
    if !p.alive {
        return out;
    }
    let young = p.age_days() < YOUNG_DAYS;
    if before.leaves < 3 && now.leaves >= 3 && p.age_days() < TRUE_LEAF_DAYS {
        out.push("Your plant has unfolded its first true leaves.".to_string());
    }
    if before.branches == 0 && now.branches > 0 && p.age_days() < 2.0 * 365.0 {
        match p.body.growth_form {
            GrowthForm::Branching => out.push("Your plant has grown its first branch.".to_string()),
            GrowthForm::Rosette => out.push("Your rosette has sent out its first side frond.".to_string()),
            GrowthForm::SingleTip => out.push("Your vine has sprouted an extra climbing shoot.".to_string()),
            GrowthForm::SingleCrown => {}
        }
    }
    if !before.anchored && now.anchored && p.body.growth_form == GrowthForm::SingleTip {
        if told.insert("anchored".to_string()) {
            out.push("Your vine latched onto a nearby trunk and began climbing toward the canopy.".to_string());
        }
    }
    for m in MARKS {
        if m < 0.5 && !p.body.is_low() {
            continue;
        }
        if before.height < m && now.height >= m {
            out.push(if m < 1.0 { format!("Your plant is {:.0} cm tall.", m * 100.0) } else if m == 1.0 { "Your plant is a metre tall.".to_string() } else { format!("Your plant is {m:.0} metres tall.") });
        }
    }
    if let Some(kind) = before.hazard.filter(|k| now.hazard != Some(*k)) {
        if let Some(what) = came_through(kind).filter(|_| young) {
            let key = format!("weather {what}");
            if told.insert(key) {
                out.push(format!("Your plant came through {what}."));
            }
        }
    }
    for (id, _) in &before.shaders {
        let Some(r) = w.rivals.iter().find(|r| r.id == *id && r.alive) else { continue };
        if now.height > r.height && told.insert(format!("passed {id}")) {
            out.push(format!("Your plant has grown past the {} that shaded it.", w.species_title(r)));
        }
    }
    out
}

fn watch(mut sim: ResMut<Sim>, phase: Res<Phase>, mut seen: Local<Option<Seen>>, mut told: Local<HashSet<String>>) {
    if *phase != Phase::Playing {
        *seen = None;
        return;
    }
    let w = &sim.0;
    let day = w.climate.day;
    if seen.as_ref().is_some_and(|s| s.day == day && s.seed == w.seed) {
        return;
    }
    let now = look(w);
    // A new game or a load (another world, or time jumping back or far ahead): start watching
    // from here, saying nothing about what the plant already has.
    let fresh = match seen.as_ref() {
        Some(s) => s.seed != w.seed || day < s.day || day > s.day + 8,
        None => true,
    };
    if fresh {
        told.clear();
        *seen = Some(now);
        return;
    }
    let before = seen.take().unwrap_or_default();
    let said = lines(w, &before, &now, &mut told);
    *seen = Some(now);
    for s in said {
        sim.0.log(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::biome::Biome;

    #[test]
    fn firsts_are_told_once_and_only_on_the_change() {
        let w = World::new_in(5, Biome::Woodland);
        let mut told = HashSet::new();
        let now = look(&w);
        assert!(lines(&w, &now, &now, &mut told).is_empty(), "no change, nothing to say");
        let mut before = now.clone();
        before.leaves = 2;
        before.height = 0.0;
        let mut after = now.clone();
        after.leaves = 3;
        after.height = 0.6;
        let said = lines(&w, &before, &after, &mut told);
        assert!(said.iter().any(|s| s.contains("first true leaves")), "{said:?}");
        assert!(said.iter().any(|s| s.contains("50 cm")), "{said:?}");
        // A storm that ends while the plant is young is told once per session.
        before.hazard = Some(HazardKind::Storm);
        after.hazard = None;
        before.leaves = 3;
        before.height = 0.6;
        assert_eq!(lines(&w, &before, &after, &mut told), vec!["Your plant came through its first storm.".to_string()]);
        assert!(lines(&w, &before, &after, &mut told).is_empty(), "never twice");
    }
}
