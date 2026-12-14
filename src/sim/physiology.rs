//! Shared physiology: the same equations run for the player's leaves and for rival crowns.

/// Temperature response of photosynthesis and growth (0..1). Zero near freezing, best around 24 C.
pub fn temp_factor(t: f32) -> f32 {
    if t <= 2.0 || t >= 42.0 {
        return 0.0;
    }
    if t < 24.0 {
        ((t - 2.0) / 22.0).powf(0.8)
    } else {
        1.0 - ((t - 24.0) / 18.0).powi(2)
    }
}

/// Stomatal conductance actually achieved (0..1): the setting, closed down by water stress.
/// `caution` 0..1: cautious plants close early (safe but hungry), bold ones keep open (risk wilting).
pub fn effective_stomata(setting: f32, water_status: f32, caution: f32) -> f32 {
    let threshold = 0.3 + 0.5 * caution;
    let close = if water_status >= threshold { 1.0 } else { (water_status / threshold).powf(1.5) };
    (setting * close).clamp(0.0, 1.0)
}

/// Gross carbon gain of a leaf surface for one day, grams C (standard canopy half-saturation 14.0).
/// - `area`: leaf area m2
/// - `light`: fraction of open-sky light reaching it (0..1)
/// - `par`: today's open-sky PAR, mol/m2/day
/// - `capacity`: species capacity (around 1)
/// - `n_status`: leaf nitrogen relative to target (0..1+)
/// - `stomata`: effective conductance 0..1
pub fn photosynthesis(area: f32, light: f32, par: f32, capacity: f32, n_status: f32, stomata: f32, temp: f32) -> f32 {
    photosynthesis_k(area, light, par, capacity, n_status, stomata, temp, 14.0)
}

/// Gross carbon gain with an explicit light half-saturation point `half_sat` (mol/m2/day):
/// lower values represent shade-adapted forest-floor leaves (`Rosette`, low climbers/palms).
#[allow(clippy::too_many_arguments)]
pub fn photosynthesis_k(area: f32, light: f32, par: f32, capacity: f32, n_status: f32, stomata: f32, temp: f32, half_sat: f32) -> f32 {
    let i = par * light.clamp(0.0, 1.0);
    let amax = 11.0 * capacity * n_status.clamp(0.1, 1.2) * temp_factor(temp);
    let light_resp = i / (i + half_sat.max(1.0));
    let co2 = stomata / (stomata + 0.25) * 1.25;
    (area * amax * light_resp * co2).max(0.0)
}

/// Water lost through the stomata for one day, kg (= litres).
pub fn transpiration(area: f32, stomata: f32, vpd: f32, light: f32) -> f32 {
    area * stomata * vpd * 1.6 * (0.3 + 0.7 * light.clamp(0.0, 1.0))
}

/// Maintenance respiration for one day, grams C, for a living mass (grams C).
pub fn respiration(mass_c: f32, temp: f32, rate: f32) -> f32 {
    let q10 = 2.0f32.powf((temp - 20.0) / 10.0);
    mass_c * rate * q10.clamp(0.1, 3.0)
}

/// Carbon to build 1 m2 of leaf, grams C.
pub const LEAF_COST_PER_M2: f32 = 24.0;
/// Nitrogen in 1 m2 of healthy leaf, grams N.
pub const LEAF_N_PER_M2: f32 = 2.0;
/// Carbon in 1 m3 of stem wood at density 1.0, grams C.
pub const WOOD_C_PER_M3: f32 = 260_000.0;
/// Carbon cost to grow 1 g C of fine root.
pub const ROOT_COST: f32 = 1.3;
/// Aestivation: in the dry-season rest, stems and roots breathe at this share of their usual rate.
pub const AESTIVATION_SLOWDOWN: f32 = 0.6;
/// Plants whose leaves live less than this many days drop them for winter or the dry season.
pub const DECIDUOUS_BELOW: f32 = 300.0;
/// Share of the leaves a drought-deciduous plant drops each day of the dry season.
pub const DRY_LEAF_FALL_RATE: f32 = 0.08;
/// Leaves younger than this many days are tender: frost harms them at milder nights.
pub const TENDER_LEAF_DAYS: f32 = 14.0;

/// Night temperature (C) below which a leaf freezes. `hardiness` 0..1 is how far the plant has
/// hardened to the cold (cool days and the autumn rest raise it, warm growing days lower it).
/// Tender young leaves harden only a little.
pub fn leaf_freeze_threshold(hardiness: f32, tender: bool) -> f32 {
    let h = hardiness.clamp(0.0, 1.0);
    if tender { -1.0 - 2.0 * h } else { -2.0 - 10.0 * h }
}

/// Health a leaf loses tonight at night minimum `temp_min` (0 when it does not freeze).
pub fn frost_harm(hardiness: f32, tender: bool, temp_min: f32) -> f32 {
    let t = leaf_freeze_threshold(hardiness, tender);
    if temp_min >= t {
        return 0.0;
    }
    if tender { ((t - temp_min) * 0.25).min(0.95) } else { ((t - temp_min) * 0.08).min(0.45) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_light_more_sugar() {
        let lo = photosynthesis(0.01, 0.2, 40.0, 1.0, 1.0, 1.0, 22.0);
        let hi = photosynthesis(0.01, 1.0, 40.0, 1.0, 1.0, 1.0, 22.0);
        assert!(hi > lo && lo > 0.0);
    }

    #[test]
    fn closing_stomata_saves_water_costs_sugar() {
        let open = (photosynthesis(0.01, 1.0, 40.0, 1.0, 1.0, 1.0, 22.0), transpiration(0.01, 1.0, 1.5, 1.0));
        let shut = (photosynthesis(0.01, 1.0, 40.0, 1.0, 1.0, 0.2, 22.0), transpiration(0.01, 0.2, 1.5, 1.0));
        assert!(shut.0 < open.0 && shut.1 < open.1);
    }

    #[test]
    fn hardiness_lowers_the_freezing_point_tender_leaves_less() {
        assert_eq!(leaf_freeze_threshold(0.0, false), -2.0);
        assert_eq!(leaf_freeze_threshold(1.0, false), -12.0);
        assert_eq!(leaf_freeze_threshold(1.0, true), -3.0);
        assert_eq!(frost_harm(1.0, false, -8.0), 0.0, "a hardened leaf holds at -8 C");
        assert!(frost_harm(1.0, true, -8.0) > 0.9, "a tender one is all but lost");
        assert!(frost_harm(0.0, false, -8.0) <= 0.45);
        assert_eq!(frost_harm(0.0, true, 0.0), 0.0);
    }

    #[test]
    fn frozen_leaves_do_nothing() {
        assert_eq!(photosynthesis(0.01, 1.0, 40.0, 1.0, 1.0, 1.0, 0.0), 0.0);
    }
}
