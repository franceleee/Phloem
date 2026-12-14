//! Botanical species database: accepted scientific names, families, Meristem-First `PlantBody`
//! profiles, realistic literature height ranges, and short field-guide notes.
//! Used to populate clickable species info cards and guide 3D visual body plans.

use crate::sim::structure::{GrowthForm, NutrientFlags, PlantBody, VectorKind};

pub struct SpeciesInfo {
    pub binomial: &'static str,
    pub common: &'static str,
    pub family: &'static str,
    pub body: PlantBody,
    pub min_height_m: f32,
    pub max_height_m: f32,
    pub note: &'static str,
}

pub fn lookup(binomial: &str) -> Option<&'static SpeciesInfo> {
    SPECIES_DB.iter().find(|s| s.binomial == binomial)
}

const SOIL: NutrientFlags = NutrientFlags { epiphyte: false, carnivorous: false, parasitic: false, fixes_nitrogen: false };
const EPI: NutrientFlags = NutrientFlags { epiphyte: true, carnivorous: false, parasitic: false, fixes_nitrogen: false };
const CARN: NutrientFlags = NutrientFlags { epiphyte: false, carnivorous: true, parasitic: false, fixes_nitrogen: false };
const PARA: NutrientFlags = NutrientFlags { epiphyte: false, carnivorous: false, parasitic: true, fixes_nitrogen: false };

const fn sp(
    binomial: &'static str,
    common: &'static str,
    family: &'static str,
    growth_form: GrowthForm,
    tissue: VectorKind,
    nutrients: NutrientFlags,
    min_height_m: f32,
    max_height_m: f32,
    note: &'static str,
) -> SpeciesInfo {
    SpeciesInfo {
        binomial,
        common,
        family,
        body: PlantBody::new(growth_form, tissue, max_height_m, nutrients),
        min_height_m,
        max_height_m,
        note,
    }
}

pub const SPECIES_DB: &[SpeciesInfo] = &[
    // Trees (Branching + Woody)
    sp("Hevea brasiliensis", "rubber tree", "Euphorbiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 20.0, 40.0, "Tall Amazonian canopy tree prized for milky latex sap."),
    sp("Bertholletia excelsa", "Brazil nut", "Lecythidaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 30.0, 50.0, "Emergent giant of terra firme rainforests; relies on orchid bees and agoutis."),
    sp("Couroupita guianensis", "cannonball tree", "Lecythidaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 20.0, 35.0, "Cauliflorous trunk bears fragrant blooms and heavy woody fruits."),
    sp("Mangifera indica", "mango", "Anacardiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 15.0, 35.0, "Dense evergreen crown casting deep shade over the forest floor."),
    sp("Spondias mombin", "hog plum", "Anacardiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 15.0, 28.0, "Fast-growing canopy tree with pinnate leaves and yellow drupes."),
    sp("Macaranga gigantea", "giant mahang", "Euphorbiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 12.0, 25.0, "Gap-colonizing pioneer with huge peltate leaves and ant-hollowed twigs."),
    sp("Cariniana legalis", "jequitiba-rosa", "Lecythidaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 30.0, 50.0, "Long-lived emergent giant with a straight buttressed bole."),
    sp("Lecythis pisonis", "monkey pot", "Lecythidaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 20.0, 40.0, "Canopy tree whose woody urn-shaped pods open with a lid."),
    sp("Hura crepitans", "sandbox tree", "Euphorbiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 25.0, 45.0, "Spine-studded trunk and exploding seed capsules."),
    sp("Anacardium occidentale", "cashew", "Anacardiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 8.0, 15.0, "Spreading low-branching evergreen tolerant of poor sandy soils."),
    sp("Annona muricata", "soursop", "Annonaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 4.0, 9.0, "Small understory tree with glossy leaves and large spiny fruits."),
    sp("Annona squamosa", "sugar apple", "Annonaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 3.0, 8.0, "Semi-deciduous small tree favouring warm, well-drained clearings."),
    sp("Annona reticulata", "custard apple", "Annonaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 5.0, 10.0, "Small sub-canopy tree with drooping lance-shaped leaves."),
    sp("Cananga odorata", "ylang-ylang", "Annonaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 12.0, 25.0, "Fast-growing tree with drooping branches and intensely fragrant yellow flowers."),
    // Palms (SingleCrown + Fibrous)
    sp("Socratea exorrhiza", "walking palm", "Arecaceae", GrowthForm::SingleCrown, VectorKind::Fibrous, SOIL, 12.0, 25.0, "Slender rainforest palm perched on a cone of spiny stilt roots."),
    sp("Euterpe oleracea", "acai palm", "Arecaceae", GrowthForm::SingleCrown, VectorKind::Fibrous, SOIL, 15.0, 25.0, "Clustering floodplain palm with graceful arching pinnate fronds."),
    sp("Licuala grandis", "ruffled fan palm", "Arecaceae", GrowthForm::SingleCrown, VectorKind::Fibrous, SOIL, 1.5, 3.0, "Shade-loving understory palm with pleated circular fan leaves."),
    sp("Roystonea regia", "royal palm", "Arecaceae", GrowthForm::SingleCrown, VectorKind::Fibrous, SOIL, 18.0, 30.0, "Smooth column-like trunk topped by a bright green crownshaft."),
    sp("Mauritia flexuosa", "moriche palm", "Arecaceae", GrowthForm::SingleCrown, VectorKind::Fibrous, SOIL, 20.0, 35.0, "Swamp-forest palm towering over wet depressions."),
    // Shrubs & woody understory (Branching + Woody)
    sp("Coffea arabica", "coffee", "Rubiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 2.0, 5.0, "Shade-adapted understory shrub with paired glossy leaves."),
    sp("Cinchona officinalis", "quina", "Rubiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 4.0, 10.0, "Cloud-forest shrub or small tree famous for quinine-rich bark."),
    sp("Gardenia taitensis", "tiare", "Rubiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 1.5, 4.0, "Compact evergreen shrub with waxy fragrant star-like blooms."),
    sp("Warszewiczia coccinea", "wild poinsettia", "Rubiaceae", GrowthForm::Branching, VectorKind::Woody, SOIL, 3.0, 6.0, "Understory woody shrub flashing bright scarlet bracts in sunflecks."),
    // Forest-floor rosettes & giant arums (Rosette + GreenStem)
    sp("Alocasia macrorrhizos", "giant taro", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 1.5, 3.5, "Massive upright arrow-shaped blades on thick spongy petioles."),
    sp("Alocasia amazonica", "Amazonian elephant ear", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.5, 1.2, "Scalloped dark-bronze leaves etched with silvery-white veins."),
    sp("Alocasia cuprea", "mirror plant", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.4, 0.9, "Metallic coppery-green peltate leaves catching dim understory light."),
    sp("Alocasia reginula", "black velvet", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.25, 0.5, "Compact velvety-black leaves adapted to deep shade."),
    sp("Alocasia baginda", "dragon scale", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.3, 0.6, "Thick quilted leaves with raised scale-like venation."),
    sp("Alocasia sanderiana", "kris plant", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.5, 1.2, "Deeply lobed wavy blades edged in pale cream."),
    sp("Caladium bicolor", "caladium", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.3, 0.8, "Paper-thin heart-shaped leaves splashed in crimson and ivory; rests in dry spells."),
    sp("Calathea makoyana", "peacock plant", "Marantaceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.4, 0.8, "Painted oval leaves that fold upright at dusk."),
    sp("Calathea orbifolia", "round-leaf calathea", "Marantaceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.5, 1.0, "Broad silver-striped leaves spreading wide to catch stray sunbeams."),
    sp("Calathea zebrina", "zebra plant", "Marantaceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.6, 1.1, "Velvety emerald leaves banded with dark forest-green chevrons."),
    sp("Goeppertia insignis", "rattlesnake plant", "Marantaceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.4, 0.9, "Wavy lance leaves patterned dark green above and deep maroon beneath."),
    // Climbing & creeping aroids (SingleTip + GreenStem)
    sp("Monstera deliciosa", "monstera", "Araceae", GrowthForm::SingleTip, VectorKind::GreenStem, SOIL, 3.0, 18.0, "Hemiepiphytic climber whose split leaves let wind and light pass through."),
    sp("Philodendron gloriosum", "velvet philodendron", "Araceae", GrowthForm::SingleTip, VectorKind::GreenStem, SOIL, 0.6, 1.5, "Creeping terrestrial stem sending up huge velvety heart-shaped leaves."),
    sp("Philodendron verrucosum", "warty philodendron", "Araceae", GrowthForm::SingleTip, VectorKind::GreenStem, SOIL, 2.0, 8.0, "Climbing aroid with bristly petioles and iridescent ribbed blades."),
    sp("Anthurium regale", "royal anthurium", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 0.6, 1.4, "Velvet-green cordate leaves with bold pale veins."),
    sp("Aechmea fasciata", "urn plant", "Bromeliaceae", GrowthForm::Rosette, VectorKind::Fibrous, EPI, 0.4, 0.8, "Tank bromeliad catching rain and leaf-litter nutrients in its rosette."),
    sp("Amorphophallus titanum", "titan arum", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 1.8, 4.0, "Giant solitary divided leaf rising from a huge underground tuber."),
    sp("Amorphophallus gigas", "giant arum", "Araceae", GrowthForm::Rosette, VectorKind::GreenStem, SOIL, 2.0, 4.5, "Towering mottled petiole supporting a wide umbrella of leaflets."),
    // Ferns & expansion-lifestyle species (Epiphytes, Carnivores, Parasites)
    sp("Nepenthes bicalcarata", "fanged pitcher plant", "Nepenthaceae", GrowthForm::SingleTip, VectorKind::GreenStem, CARN, 2.0, 15.0, "Climbing carnivorous pitcher plant; trades nectar with swimming ants."),
    sp("Nepenthes ampullaria", "flask pitcher plant", "Nepenthaceae", GrowthForm::SingleTip, VectorKind::GreenStem, CARN, 1.5, 10.0, "Clusters squat pitchers in leaf litter to digest falling forest debris."),
    sp("Phalaenopsis amabilis", "moon orchid", "Orchidaceae", GrowthForm::Rosette, VectorKind::Succulent, EPI, 0.25, 0.6, "Bark-clinging epiphyte with fleshy roots and long-lasting white blooms."),
    sp("Cattleya labiata", "crimson cattleya", "Orchidaceae", GrowthForm::Rosette, VectorKind::Succulent, EPI, 0.3, 0.6, "Epiphytic orchid storing water in ribbed pseudobulbs."),
    sp("Vanda coerulea", "blue vanda", "Orchidaceae", GrowthForm::SingleCrown, VectorKind::Succulent, EPI, 0.4, 1.0, "Sun-loving canopy epiphyte with dangling aerial roots."),
    sp("Oncidium varicosum", "dancing lady orchid", "Orchidaceae", GrowthForm::Rosette, VectorKind::Succulent, EPI, 0.3, 0.7, "Epiphyte sending out branching sprays of bright yellow flowers."),
    sp("Paphiopedilum sanderianum", "slipper orchid", "Orchidaceae", GrowthForm::Rosette, VectorKind::GreenStem, EPI, 0.3, 0.7, "Cliff- and moss-dwelling orchid with ribbon-like petals."),
    sp("Vanilla planifolia", "vanilla", "Orchidaceae", GrowthForm::SingleTip, VectorKind::Succulent, EPI, 5.0, 20.0, "Vigorous climbing orchid anchoring to trunks with aerial roots."),
    sp("Drosera adelae", "lance-leaved sundew", "Droseraceae", GrowthForm::Rosette, VectorKind::GreenStem, CARN, 0.15, 0.35, "Shaded-bank carnivore trapping gnats on sticky glistening tentacles."),
    sp("Drosera burmannii", "tropical sundew", "Droseraceae", GrowthForm::Rosette, VectorKind::GreenStem, CARN, 0.04, 0.12, "Tiny rosette carnivore with snap-tentacles to supplement poor soil N."),
    sp("Pteris ensiformis", "sword brake fern", "Pteridaceae", GrowthForm::Rosette, VectorKind::Fibrous, SOIL, 0.25, 0.6, "Slender silver-banded fern thriving in damp mossy crevices."),
    sp("Nephrolepis exaltata", "Boston fern", "Nephrolepidaceae", GrowthForm::Rosette, VectorKind::Fibrous, SOIL, 0.4, 1.0, "Arching pinnate fronds forming lush clumps on logs and humus."),
    sp("Asplenium nidus", "bird's nest fern", "Aspleniaceae", GrowthForm::Rosette, VectorKind::Fibrous, EPI, 0.5, 1.3, "Epiphytic rosette funneling falling leaves into its own root sponge."),
    sp("Adiantum tenerum", "maidenhair fern", "Pteridaceae", GrowthForm::Rosette, VectorKind::Fibrous, SOIL, 0.3, 0.7, "Delicate fan-shaped leaflets on wiry black stems."),
    sp("Vriesea splendens", "flaming sword", "Bromeliaceae", GrowthForm::Rosette, VectorKind::Fibrous, EPI, 0.4, 0.8, "Banded tank bromeliad sending up a flat scarlet flower spike."),
    sp("Neoregelia carolinae", "blushing bromeliad", "Bromeliaceae", GrowthForm::Rosette, VectorKind::Fibrous, EPI, 0.25, 0.5, "Rosette whose inner leaves flush crimson when ready to bloom."),
    sp("Rafflesia arnoldii", "corpse lily", "Rafflesiaceae", GrowthForm::Rosette, VectorKind::GreenStem, PARA, 0.15, 0.4, "Rootless holoparasite living inside Tetrastigma vines; steals all nutrients."),
    sp("Rhizanthes lowii", "Rhizanthes", "Rafflesiaceae", GrowthForm::Rosette, VectorKind::GreenStem, PARA, 0.12, 0.3, "Subterranean vine parasite emerging only as a star-shaped bloom."),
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
