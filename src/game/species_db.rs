//! Botanical species database: accepted scientific names, families, per-species growth habits
//! (regardless of genus), realistic literature height ranges, and short field-guide notes.
//! Used both to tune paper cut-out stage thresholds and to populate clickable species info cards.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowthHabit {
    Tree,
    Vining,
    Herbaceous,
    /// Epiphytes, ferns, orchids, parasitic plants, and carnivorous plants (take nitrogen outside soil).
    Air,
}

impl GrowthHabit {
    pub fn label(self) -> &'static str {
        match self {
            GrowthHabit::Tree => "Tree",
            GrowthHabit::Vining => "Vining",
            GrowthHabit::Herbaceous => "Herbaceous",
            GrowthHabit::Air => "Air (epiphyte / non-soil N)",
        }
    }
}

pub struct SpeciesInfo {
    pub binomial: &'static str,
    pub common: &'static str,
    pub family: &'static str,
    pub habit: GrowthHabit,
    pub min_height_m: f32,
    pub max_height_m: f32,
    pub note: &'static str,
}

pub fn lookup(binomial: &str) -> Option<&'static SpeciesInfo> {
    SPECIES_DB.iter().find(|s| s.binomial == binomial)
}

const fn sp(
    binomial: &'static str,
    common: &'static str,
    family: &'static str,
    habit: GrowthHabit,
    min_height_m: f32,
    max_height_m: f32,
    note: &'static str,
) -> SpeciesInfo {
    SpeciesInfo { binomial, common, family, habit, min_height_m, max_height_m, note }
}

pub const SPECIES_DB: &[SpeciesInfo] = &[
    // Trees & palms
    sp("Hevea brasiliensis", "rubber tree", "Euphorbiaceae", GrowthHabit::Tree, 20.0, 40.0, "Tall Amazonian canopy tree prized for milky latex sap."),
    sp("Bertholletia excelsa", "Brazil nut", "Lecythidaceae", GrowthHabit::Tree, 30.0, 50.0, "Emergent giant of terra firme rainforests; relies on orchid bees and agoutis."),
    sp("Couroupita guianensis", "cannonball tree", "Lecythidaceae", GrowthHabit::Tree, 20.0, 35.0, "Cauliflorous trunk bears fragrant blooms and heavy woody fruits."),
    sp("Mangifera indica", "mango", "Anacardiaceae", GrowthHabit::Tree, 15.0, 35.0, "Dense evergreen crown casting deep shade over the forest floor."),
    sp("Spondias mombin", "hog plum", "Anacardiaceae", GrowthHabit::Tree, 15.0, 28.0, "Fast-growing canopy tree with pinnate leaves and yellow drupes."),
    sp("Macaranga gigantea", "giant mahang", "Euphorbiaceae", GrowthHabit::Tree, 12.0, 25.0, "Gap-colonizing pioneer with huge peltate leaves and ant-hollowed twigs."),
    sp("Cariniana legalis", "jequitiba-rosa", "Lecythidaceae", GrowthHabit::Tree, 30.0, 50.0, "Long-lived emergent giant with a straight buttressed bole."),
    sp("Lecythis pisonis", "monkey pot", "Lecythidaceae", GrowthHabit::Tree, 20.0, 40.0, "Canopy tree whose woody urn-shaped pods open with a lid."),
    sp("Hura crepitans", "sandbox tree", "Euphorbiaceae", GrowthHabit::Tree, 25.0, 45.0, "Spine-studded trunk and exploding seed capsules."),
    sp("Anacardium occidentale", "cashew", "Anacardiaceae", GrowthHabit::Tree, 8.0, 15.0, "Spreading low-branching evergreen tolerant of poor sandy soils."),
    sp("Annona muricata", "soursop", "Annonaceae", GrowthHabit::Tree, 4.0, 9.0, "Small understory tree with glossy leaves and large spiny fruits."),
    sp("Annona squamosa", "sugar apple", "Annonaceae", GrowthHabit::Tree, 3.0, 8.0, "Semi-deciduous small tree favouring warm, well-drained clearings."),
    sp("Annona reticulata", "custard apple", "Annonaceae", GrowthHabit::Tree, 5.0, 10.0, "Small sub-canopy tree with drooping lance-shaped leaves."),
    sp("Cananga odorata", "ylang-ylang", "Annonaceae", GrowthHabit::Tree, 12.0, 25.0, "Fast-growing tree with drooping branches and intensely fragrant yellow flowers."),
    sp("Socratea exorrhiza", "walking palm", "Arecaceae", GrowthHabit::Tree, 12.0, 25.0, "Slender rainforest palm perched on a cone of spiny stilt roots."),
    sp("Euterpe oleracea", "acai palm", "Arecaceae", GrowthHabit::Tree, 15.0, 25.0, "Clustering floodplain palm with graceful arching pinnate fronds."),
    sp("Licuala grandis", "ruffled fan palm", "Arecaceae", GrowthHabit::Tree, 1.5, 3.0, "Shade-loving understory palm with pleated circular fan leaves."),
    sp("Roystonea regia", "royal palm", "Arecaceae", GrowthHabit::Tree, 18.0, 30.0, "Smooth column-like trunk topped by a bright green crownshaft."),
    sp("Mauritia flexuosa", "moriche palm", "Arecaceae", GrowthHabit::Tree, 20.0, 35.0, "Swamp-forest palm towering over wet depressions."),
    // Shrubs & woody understory
    sp("Coffea arabica", "coffee", "Rubiaceae", GrowthHabit::Herbaceous, 2.0, 5.0, "Shade-adapted understory shrub with paired glossy leaves."),
    sp("Cinchona officinalis", "quina", "Rubiaceae", GrowthHabit::Tree, 6.0, 15.0, "Cloud-forest treelet famous for quinine-rich bark."),
    sp("Gardenia taitensis", "tiare", "Rubiaceae", GrowthHabit::Herbaceous, 1.5, 4.0, "Compact evergreen shrub with waxy fragrant star-like blooms."),
    sp("Warszewiczia coccinea", "wild poinsettia", "Rubiaceae", GrowthHabit::Tree, 4.0, 10.0, "Understory treelet flashing bright scarlet bracts in sunflecks."),
    // Herbaceous & broad-leaved forest floor
    sp("Alocasia macrorrhizos", "giant taro", "Araceae", GrowthHabit::Herbaceous, 1.5, 3.5, "Massive upright arrow-shaped blades on thick spongy petioles."),
    sp("Alocasia amazonica", "Amazonian elephant ear", "Araceae", GrowthHabit::Herbaceous, 0.5, 1.2, "Scalloped dark-bronze leaves etched with silvery-white veins."),
    sp("Alocasia cuprea", "mirror plant", "Araceae", GrowthHabit::Herbaceous, 0.4, 0.9, "Metallic coppery-green peltate leaves catching dim understory light."),
    sp("Alocasia reginula", "black velvet", "Araceae", GrowthHabit::Herbaceous, 0.25, 0.5, "Compact velvety-black leaves adapted to deep shade."),
    sp("Alocasia baginda", "dragon scale", "Araceae", GrowthHabit::Herbaceous, 0.3, 0.6, "Thick quilted leaves with raised scale-like venation."),
    sp("Alocasia sanderiana", "kris plant", "Araceae", GrowthHabit::Herbaceous, 0.5, 1.2, "Deeply lobed wavy blades edged in pale cream."),
    sp("Caladium bicolor", "caladium", "Araceae", GrowthHabit::Herbaceous, 0.3, 0.8, "Paper-thin heart-shaped leaves splashed in crimson and ivory; rests in dry spells."),
    sp("Calathea makoyana", "peacock plant", "Marantaceae", GrowthHabit::Herbaceous, 0.4, 0.8, "Painted oval leaves that fold upright at dusk."),
    sp("Calathea orbifolia", "round-leaf calathea", "Marantaceae", GrowthHabit::Herbaceous, 0.5, 1.0, "Broad silver-striped leaves spreading wide to catch stray sunbeams."),
    sp("Calathea zebrina", "zebra plant", "Marantaceae", GrowthHabit::Herbaceous, 0.6, 1.1, "Velvety emerald leaves banded with dark forest-green chevrons."),
    sp("Goeppertia insignis", "rattlesnake plant", "Marantaceae", GrowthHabit::Herbaceous, 0.4, 0.9, "Wavy lance leaves patterned dark green above and deep maroon beneath."),
    sp("Monstera deliciosa", "monstera", "Araceae", GrowthHabit::Vining, 3.0, 18.0, "Hemiepiphytic climber whose split leaves let wind and light pass through."),
    sp("Philodendron gloriosum", "velvet philodendron", "Araceae", GrowthHabit::Vining, 0.6, 1.5, "Creeping terrestrial stem sending up huge velvety heart-shaped leaves."),
    sp("Philodendron verrucosum", "warty philodendron", "Araceae", GrowthHabit::Vining, 2.0, 8.0, "Climbing aroid with bristly petioles and iridescent ribbed blades."),
    sp("Anthurium regale", "royal anthurium", "Araceae", GrowthHabit::Herbaceous, 0.6, 1.4, "Velvet-green cordate leaves with bold pale veins."),
    sp("Aechmea fasciata", "urn plant", "Bromeliaceae", GrowthHabit::Air, 0.4, 0.8, "Tank bromeliad catching rain and leaf-litter nutrients in its rosette."),
    sp("Amorphophallus titanum", "titan arum", "Araceae", GrowthHabit::Herbaceous, 1.8, 4.0, "Giant solitary divided leaf rising from a huge underground tuber."),
    sp("Amorphophallus gigas", "giant arum", "Araceae", GrowthHabit::Herbaceous, 2.0, 4.5, "Towering mottled petiole supporting a wide umbrella of leaflets."),
    // Understory & Air types
    sp("Nepenthes bicalcarata", "fanged pitcher plant", "Nepenthaceae", GrowthHabit::Air, 2.0, 15.0, "Climbing carnivorous pitcher plant; trades nectar with swimming ants."),
    sp("Nepenthes ampullaria", "flask pitcher plant", "Nepenthaceae", GrowthHabit::Air, 1.5, 10.0, "Clusters squat pitchers in leaf litter to digest falling forest debris."),
    sp("Phalaenopsis amabilis", "moon orchid", "Orchidaceae", GrowthHabit::Air, 0.25, 0.6, "Bark-clinging epiphyte with fleshy roots and long-lasting white blooms."),
    sp("Cattleya labiata", "crimson cattleya", "Orchidaceae", GrowthHabit::Air, 0.3, 0.6, "Epiphytic orchid storing water in ribbed pseudobulbs."),
    sp("Vanda coerulea", "blue vanda", "Orchidaceae", GrowthHabit::Air, 0.4, 1.0, "Sun-loving canopy epiphyte with dangling aerial roots."),
    sp("Oncidium varicosum", "dancing lady orchid", "Orchidaceae", GrowthHabit::Air, 0.3, 0.7, "Epiphyte sending out branching sprays of bright yellow flowers."),
    sp("Paphiopedilum sanderianum", "slipper orchid", "Orchidaceae", GrowthHabit::Air, 0.3, 0.7, "Cliff- and moss-dwelling orchid with ribbon-like petals."),
    sp("Vanilla planifolia", "vanilla", "Orchidaceae", GrowthHabit::Vining, 5.0, 20.0, "Vigorous climbing orchid anchoring to trunks with aerial roots."),
    sp("Drosera adelae", "lance-leaved sundew", "Droseraceae", GrowthHabit::Air, 0.15, 0.35, "Shaded-bank carnivore trapping gnats on sticky glistening tentacles."),
    sp("Drosera burmannii", "tropical sundew", "Droseraceae", GrowthHabit::Air, 0.04, 0.12, "Tiny rosette carnivore with snap-tentacles to supplement poor soil N."),
    sp("Pteris ensiformis", "sword brake fern", "Pteridaceae", GrowthHabit::Air, 0.25, 0.6, "Slender silver-banded fern thriving in damp mossy crevices."),
    sp("Nephrolepis exaltata", "Boston fern", "Nephrolepidaceae", GrowthHabit::Air, 0.4, 1.0, "Arching pinnate fronds forming lush clumps on logs and humus."),
    sp("Asplenium nidus", "bird's nest fern", "Aspleniaceae", GrowthHabit::Air, 0.5, 1.3, "Epiphytic rosette funneling falling leaves into its own root sponge."),
    sp("Adiantum tenerum", "maidenhair fern", "Pteridaceae", GrowthHabit::Air, 0.3, 0.7, "Delicate fan-shaped leaflets on wiry black stems."),
    sp("Vriesea splendens", "flaming sword", "Bromeliaceae", GrowthHabit::Air, 0.4, 0.8, "Banded tank bromeliad sending up a flat scarlet flower spike."),
    sp("Neoregelia carolinae", "blushing bromeliad", "Bromeliaceae", GrowthHabit::Air, 0.25, 0.5, "Rosette whose inner leaves flush crimson when ready to bloom."),
    sp("Rafflesia arnoldii", "corpse lily", "Rafflesiaceae", GrowthHabit::Air, 0.15, 0.4, "Rootless holoparasite living inside Tetrastigma vines; steals all nutrients."),
    sp("Rhizanthes lowii", "Rhizanthes", "Rafflesiaceae", GrowthHabit::Air, 0.12, 0.3, "Subterranean vine parasite emerging only as a star-shaped bloom."),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::flora::FLORA;

    #[test]
    fn every_flora_species_has_valid_db_entry() {
        for f in FLORA {
            let info = lookup(f.binomial).unwrap_or_else(|| panic!("missing species_db entry for {}", f.binomial));
            assert!(!info.family.is_empty(), "{}", f.binomial);
            assert!(!info.note.is_empty(), "{}", f.binomial);
            assert!(info.min_height_m > 0.0 && info.min_height_m <= info.max_height_m, "{}", f.binomial);
        }
    }
}
