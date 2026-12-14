//! Fair random events.
//!
//! The world throws surprises, but by rules the player can rely on:
//! - Every event is forecast in the log a few days before it arrives, with what helps.
//! - Damage is capped: no event can kill the plant outright or take more than a modest share.
//! - How much an event hurts depends on the player's own choices (roots, stomata, stem
//!   thickness, pruning, stored sugar). Plants fail from their own management, not from dice.
//! - Some events are opportunities (soaking rain, a storm toppling a rival that shaded you).
//!
//! Which events can come, and when, is part of the biome (`biome::BiomeParams::events`).

use super::biome::EventRule;
use rand::Rng;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazardKind {
    DrySpell,
    HeatWave,
    LateFrost,
    Storm,
    Aphids,
    SoakingRain,
    /// Biomes with a dry season: the rains come late and the dry season goes on.
    LateRains,
    /// Biomes with a dry season: the rains come early and end the dry season.
    EarlyRains,
    /// Snails and slugs: they eat the low leaves of a small plant.
    Grazers,
    /// Caterpillars hatch in the upper crown of a plant taller than about 60 cm and chew its
    /// high, sunlit leaves.
    Caterpillars,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Hazard {
    pub kind: HazardKind,
    pub start: u32,
    pub days: u32,
    pub strength: f32,
}

impl HazardKind {
    /// Animals rather than weather: the Pests switch covers these.
    pub fn is_pest(self) -> bool {
        matches!(self, HazardKind::Aphids | HazardKind::Grazers | HazardKind::Caterpillars)
    }
}

impl Hazard {
    pub fn active(&self, day: u32) -> bool {
        day >= self.start && day < self.start + self.days
    }
    pub fn over(&self, day: u32) -> bool {
        day >= self.start + self.days
    }
    pub fn forecast(&self) -> String {
        let lead = "in a few days";
        match self.kind {
            HazardKind::DrySpell => format!("Forecast: a dry spell of about {} days {lead}. Deeper roots and partly closed stomata will carry you through.", self.days),
            HazardKind::HeatWave => format!("Forecast: a heat wave {lead}. Hot, dry air pulls water from open stomata; closing them a little saves water."),
            HazardKind::LateFrost => format!("Forecast: a late frost {lead}. Young leaves are tender; new growth now may be lost."),
            HazardKind::Storm => format!("Forecast: a windstorm {lead}. Long limbs on thin stems may snap; pruning lanky branches lowers the risk."),
            HazardKind::Aphids => format!("Ants are farming aphids nearby. Expect them on your juiciest young tips {lead}; pruning infested shoots stops the spread."),
            HazardKind::SoakingRain => format!("Forecast: soaking rain {lead}. A good time to grow."),
            HazardKind::LateRains => format!("Forecast: the rains are late this year. The dry season will last about {} days longer. Stored sugar carries a resting plant; partly closed stomata save water.", self.days),
            HazardKind::EarlyRains => format!("Forecast: early rains {lead}. They can end the dry season early, and growth starts again with them."),
            HazardKind::Grazers => format!("Snails and slugs are gathering near your plant and will reach it {lead}. They only eat leaves lower than about 40 cm: raising Defence puts them off, and growing taller leaves them behind."),
            HazardKind::Caterpillars => format!("Moths have laid eggs in your crown: caterpillars will hatch {lead} and chew your high, sunlit leaves. Raising Defence puts them off, and so does the Ant pact."),
        }
    }
}

/// How long an event of this kind lasts and how strong it is.
pub fn make(kind: HazardKind, rng: &mut impl Rng) -> (u32, f32) {
    match kind {
        HazardKind::DrySpell => (rng.random_range(10..22), 1.0),
        HazardKind::HeatWave => (rng.random_range(3..7), rng.random_range(5.0..9.0)),
        HazardKind::LateFrost => (rng.random_range(1..3), rng.random_range(-5.0..-2.5)),
        HazardKind::Storm => (1, rng.random_range(0.6..1.4)),
        HazardKind::Aphids => (rng.random_range(12..25), rng.random_range(2.0..5.0)),
        HazardKind::SoakingRain => (rng.random_range(2..4), rng.random_range(15.0..30.0)),
        HazardKind::LateRains => (rng.random_range(12..25), 1.0),
        HazardKind::EarlyRains => (rng.random_range(3..6), rng.random_range(18.0..32.0)),
        HazardKind::Grazers => (rng.random_range(6..12), rng.random_range(1.0..2.5)),
        HazardKind::Caterpillars => (rng.random_range(8..14), rng.random_range(1.0..2.2)),
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct Hazards {
    pub upcoming: Option<Hazard>,
    pub current: Option<Hazard>,
    pub cooldown: u32,
}

impl Hazards {
    /// Maybe schedule the next event from the biome's rules. Returns the forecast text when one is
    /// announced. `crown`: the plant is tall enough for caterpillars (they need a crown to hatch in).
    #[allow(clippy::too_many_arguments)]
    pub fn roll(&mut self, day: u32, doy: u32, dry_season: bool, rules: &[EventRule], rng: &mut impl Rng, weather: bool, pests: bool, crown: bool) -> Option<String> {
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return None;
        }
        if day < 25 || self.upcoming.is_some() || self.current.is_some() || rng.random::<f32>() > 0.05 {
            return None;
        }
        let mut options: Vec<HazardKind> = rules.iter().filter(|r| r.fits(doy, dry_season)).map(|r| r.kind).collect();
        options.retain(|k| if k.is_pest() { pests } else { weather });
        options.retain(|k| *k != HazardKind::Caterpillars || crown);
        if options.is_empty() {
            return None;
        }
        let kind = options[rng.random_range(0..options.len())];
        let (days, strength) = make(kind, rng);
        let lead = rng.random_range(3..7);
        let h = Hazard { kind, start: day + lead, days, strength };
        let text = h.forecast();
        self.upcoming = Some(h);
        Some(text)
    }

    /// Move the upcoming event to current when its day comes; clear finished ones.
    /// Returns true on the first day of an event.
    pub fn advance(&mut self, day: u32, rng: &mut impl Rng) -> bool {
        if let Some(c) = &self.current {
            if c.over(day) {
                self.current = None;
                self.cooldown = rng.random_range(15..35);
            }
        }
        if let Some(u) = &self.upcoming {
            if u.active(day) && self.current.is_none() {
                self.current = self.upcoming.take();
                return true;
            }
        }
        false
    }
}
