//! The gene table: every value in a plant's DNA, by name, in one place (DNA_DESIGN.md section 8).
//!
//! Each value fixes how the plant responds, by itself, to what happens around it, and each one
//! pays off in some conditions and costs in others. Systems read a value by name
//! (`dna.value(Gene::WaterCaution)`, or `plant.value(..)` for what it comes out as today), never
//! by position. The table also holds the words the Guide and the seed screen use.
//!
//! Codon slots are append-only: a new value takes the next free slot and is never moved or
//! reused. A slot an older DNA string is too short to hold reads as the middle of its range, so
//! each new value is scaled so that its middle is the behaviour from before it existed.

/// One value of the DNA.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gene {
    InternodeLength,
    LeafSize,
    LeafArrangement,
    BranchAngle,
    Branching,
    Leader,
    ShadeStretch,
    RootShare,
    LeafPower,
    LeafLife,
    WaterCaution,
    WoodDensity,
    Hue,
    SeedNumber,
    ForagingReach,
    ReserveMargin,
    FloweringEagerness,
    FungusTerms,
    ToxinStrength,
    HardeningSpeed,
    ReadyDefence,
}

/// Where a value belongs (DNA_DESIGN.md section 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    RootsAndWater,
    LightAndLeaves,
    Form,
    StoresAndTiming,
    Seeds,
    /// A look, not a value: no payoff or cost, kept so lineages look related.
    Look,
}

/// One row of the gene table.
pub struct GeneInfo {
    pub gene: Gene,
    /// Stable id, never changed (saves and tests may name it).
    pub id: &'static str,
    /// Plant words for it.
    pub name: &'static str,
    pub group: Group,
    /// Its codon slot in the DNA string (append-only).
    pub slot: usize,
    /// The words for a low and a high setting.
    pub low: &'static str,
    pub high: &'static str,
    /// Where a high setting wins, and what it costs.
    pub payoff: &'static str,
    pub cost: &'static str,
    /// What shifts it in one life (acclimation), or "" when nothing does yet.
    pub acclimates: &'static str,
}

/// The table, in slot order.
pub const TABLE: &[GeneInfo] = &[
    GeneInfo { gene: Gene::InternodeLength, id: "internode_length", name: "Internode length", group: Group::Form, slot: 0, low: "compact", high: "leggy", payoff: "Racing for light.", cost: "A weaker stem and more storm damage.", acclimates: "" },
    GeneInfo { gene: Gene::LeafSize, id: "leaf_size", name: "Leaf size", group: Group::Form, slot: 1, low: "small", high: "large", payoff: "More light per leaf.", cost: "More water lost and more storm damage.", acclimates: "" },
    GeneInfo { gene: Gene::LeafArrangement, id: "leaf_arrangement", name: "Leaf arrangement", group: Group::Form, slot: 2, low: "tight", high: "spread", payoff: "Less self-shading.", cost: "A looser, wider shoot.", acclimates: "" },
    GeneInfo { gene: Gene::BranchAngle, id: "branch_angle", name: "Branch angle", group: Group::Form, slot: 3, low: "upright", high: "wide", payoff: "Less self-shading.", cost: "Wider branches carry more strain.", acclimates: "" },
    GeneInfo { gene: Gene::Branching, id: "branching", name: "Branching", group: Group::Form, slot: 4, low: "few side shoots", high: "many side shoots", payoff: "Holds ground and survives grazing.", cost: "Shades itself.", acclimates: "" },
    GeneInfo { gene: Gene::Leader, id: "leader", name: "Leader", group: Group::Form, slot: 5, low: "weak leader", high: "strong leader", payoff: "Wins height.", cost: "One broken top costs a lot.", acclimates: "" },
    GeneInfo { gene: Gene::ShadeStretch, id: "shade_stretch", name: "Shade stretch", group: Group::LightAndLeaves, slot: 6, low: "stays put", high: "stretches", payoff: "Reaches a gap that opens overhead.", cost: "Thin, weak stems when the gap closes.", acclimates: "" },
    GeneInfo { gene: Gene::RootShare, id: "root_share", name: "Root share", group: Group::RootsAndWater, slot: 7, low: "shoots first", high: "roots first", payoff: "Dry or poor soil.", cost: "Slower to the light; shaded by faster neighbours.", acclimates: "" },
    GeneInfo { gene: Gene::LeafPower, id: "leaf_power", name: "Leaf power", group: Group::LightAndLeaves, slot: 8, low: "modest", high: "strong", payoff: "Open, sunny spots.", cost: "Nitrogen and upkeep; a loss in shade.", acclimates: "" },
    GeneInfo { gene: Gene::LeafLife, id: "leaf_life", name: "Leaf life", group: Group::LightAndLeaves, slot: 9, low: "short", high: "long", payoff: "Poor soil: fewer new leaves to pay nitrogen for.", cost: "Costly leaves lost to grazers and changing light.", acclimates: "" },
    GeneInfo { gene: Gene::WaterCaution, id: "water_caution", name: "Water caution", group: Group::RootsAndWater, slot: 10, low: "bold", high: "cautious", payoff: "Sudden droughts and heat waves.", cost: "Long wet spells: it closes too early and makes less sugar.", acclimates: "Droughts lived through raise it; long wet seasons lower it." },
    GeneInfo { gene: Gene::WoodDensity, id: "wood_density", name: "Wood density", group: Group::Form, slot: 11, low: "soft, quick", high: "dense, strong", payoff: "Storms, long life, rot.", cost: "Slower, costlier growth and later flowering.", acclimates: "" },
    GeneInfo { gene: Gene::Hue, id: "hue", name: "Hue", group: Group::Look, slot: 12, low: "", high: "", payoff: "", cost: "", acclimates: "" },
    GeneInfo { gene: Gene::SeedNumber, id: "seed_number", name: "Seed number", group: Group::Seeds, slot: 13, low: "few big seeds", high: "many small seeds", payoff: "Open ground and far travel: many chances.", cost: "Each small seed starts weaker and fails more often.", acclimates: "" },
    GeneInfo { gene: Gene::ForagingReach, id: "foraging_reach", name: "Foraging reach", group: Group::RootsAndWater, slot: 14, low: "stays close", high: "ranges far", payoff: "Patchy soil and rich finds: the roots reach further and faster.", cost: "It spends ahead of its stores, so a rest finds them lower than the Reserve setting asked for.", acclimates: "Steering the roots out and finds that paid off raise it; a rest begun short lowers it." },
    GeneInfo { gene: Gene::ReserveMargin, id: "reserve_margin", name: "Reserve margin", group: Group::StoresAndTiming, slot: 15, low: "spends", high: "keeps back", payoff: "Long droughts and hard winters.", cost: "Good years: it grows slower than neighbours that spend it all.", acclimates: "A rest that ran short raises it; rests ended with plenty left lower it." },
    GeneInfo { gene: Gene::FloweringEagerness, id: "flowering_eagerness", name: "Flowering eagerness", group: Group::StoresAndTiming, slot: 16, low: "late, sparing", high: "early, lavish", payoff: "Short lives and open ground: more seeds, sooner.", cost: "A bad year: fruit dropped and stores thin before the rest.", acclimates: "A season whose fruit all ripened raises it a little; dropped fruit lowers it." },
    GeneInfo { gene: Gene::FungusTerms, id: "fungus_terms", name: "Fungus terms", group: Group::RootsAndWater, slot: 17, low: "thrifty", high: "generous", payoff: "Poor soil and a rival courting the same fungus: the better payer gets the bigger share.", cost: "Rich soil, or a fungus with no more to give: paying for nitrogen it does not get.", acclimates: "Nitrogen shortage raises it; plenty lowers it." },
    GeneInfo { gene: Gene::ToxinStrength, id: "toxin_strength", name: "Toxin strength", group: Group::RootsAndWater, slot: 18, low: "mild, cheap", high: "strong, costly", payoff: "Crowded soil and small neighbours: more harm a day.", cost: "More sugar, and strong toxins leak into its own soil and slow its own fungus.", acclimates: "Using the Toxin setting raises it." },
    GeneInfo { gene: Gene::HardeningSpeed, id: "hardening_speed", name: "Hardening speed", group: Group::StoresAndTiming, slot: 19, low: "slow", high: "quick", payoff: "Sudden cold snaps: hardened in days, its leaves survive the frost.", cost: "Hardened tissue grows slower, so a cool spell that brings no frost (a false alarm) costs growth.", acclimates: "" },
    GeneInfo { gene: Gene::ReadyDefence, id: "ready_defence", name: "Ready defence", group: Group::LightAndLeaves, slot: 20, low: "raised when bitten", high: "kept up", payoff: "Grazers and aphids come often: the first bite already meets tough, bitter leaves.", cost: "Quiet years: sugar spent on defence nothing tests. Low: cheap until an attack, and the first bites hurt.", acclimates: "Attacks raise it; quiet growing seasons lower it." },
];

/// What a value reads when its slot is missing (the neutral codon, 32 of 0..63): the value's
/// "middle", where it behaves as before the value existed.
pub const MIDDLE: f32 = 32.0 / 63.0;

/// How many codon slots the DNA has today.
pub const SLOTS: usize = 21;

impl Gene {
    pub const ALL: [Gene; SLOTS] = [
        Gene::InternodeLength,
        Gene::LeafSize,
        Gene::LeafArrangement,
        Gene::BranchAngle,
        Gene::Branching,
        Gene::Leader,
        Gene::ShadeStretch,
        Gene::RootShare,
        Gene::LeafPower,
        Gene::LeafLife,
        Gene::WaterCaution,
        Gene::WoodDensity,
        Gene::Hue,
        Gene::SeedNumber,
        Gene::ForagingReach,
        Gene::ReserveMargin,
        Gene::FloweringEagerness,
        Gene::FungusTerms,
        Gene::ToxinStrength,
        Gene::HardeningSpeed,
        Gene::ReadyDefence,
    ];

    /// Its row in the table.
    pub fn info(self) -> &'static GeneInfo {
        &TABLE[self as usize]
    }

    /// Its codon slot.
    pub fn slot(self) -> usize {
        self.info().slot
    }

    /// The values that shift in one life (acclimation), DNA_DESIGN.md section 6.
    pub const ACCLIMATING: [Gene; 7] = [Gene::WaterCaution, Gene::ForagingReach, Gene::ReserveMargin, Gene::FloweringEagerness, Gene::FungusTerms, Gene::ToxinStrength, Gene::ReadyDefence];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_in_slot_order_with_unique_ids() {
        assert_eq!(TABLE.len(), SLOTS);
        for (i, g) in Gene::ALL.iter().enumerate() {
            assert_eq!(g.info().gene, *g);
            assert_eq!(g.slot(), i, "slots are append-only and in order");
        }
        for a in TABLE {
            assert_eq!(TABLE.iter().filter(|b| b.id == a.id).count(), 1, "{}", a.id);
        }
    }

    #[test]
    fn every_value_names_a_payoff_and_a_cost() {
        for g in TABLE.iter().filter(|g| g.group != Group::Look) {
            assert!(!g.payoff.is_empty() && !g.cost.is_empty() && !g.low.is_empty() && !g.high.is_empty(), "{}", g.id);
        }
        for g in Gene::ACCLIMATING {
            assert!(!g.info().acclimates.is_empty(), "{:?} acclimates but does not say with what", g);
        }
    }
}
