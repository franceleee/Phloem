//! Fair random events.
//!
//! The world throws surprises, but by rules the player can rely on:
//! - Every event is forecast in the log a few days before it arrives, with what helps.
//! - Damage is capped: no event can kill the plant outright or take more than a modest share.
//! - How much an event hurts depends on the player's own choices (roots, stomata, stem
//!   thickness, pruning, stored sugar). Plants fail from their own management, not from dice.
//! - Some events are opportunities (soaking rain, a storm toppling a rival that shaded you).

use rand::Rng;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazardKind {
    DrySpell,
    HeatWave,
    LateFrost,
    Storm,
    Aphids,
    SoakingRain,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Hazard {
    pub kind: HazardKind,
    pub start: u32,
    pub days: u32,
    pub strength: f32,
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
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct Hazards {
    pub upcoming: Option<Hazard>,
    pub current: Option<Hazard>,
    pub cooldown: u32,
}

impl Hazards {
    /// Maybe schedule the next event. Returns the forecast text when one is announced.
    pub fn roll(&mut self, day: u32, doy: u32, rng: &mut impl Rng, weather: bool, pests: bool) -> Option<String> {
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return None;
        }
        if day < 25 || self.upcoming.is_some() || self.current.is_some() || rng.random::<f32>() > 0.05 {
            return None;
        }
        let mut options: Vec<HazardKind> = Vec::new();
        if (85..=130).contains(&doy) {
            options.push(HazardKind::LateFrost);
        }
        if (150..=250).contains(&doy) {
            options.extend([HazardKind::DrySpell, HazardKind::HeatWave]);
        }
        if (120..=230).contains(&doy) {
            options.push(HazardKind::Aphids);
        }
        if (90..=330).contains(&doy) {
            options.extend([HazardKind::Storm, HazardKind::SoakingRain]);
        }
        options.retain(|k| if *k == HazardKind::Aphids { pests } else { weather });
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
