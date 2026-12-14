//! The art palette: one soft, slightly muted set of colours for the whole diorama
//! (terrarium look, not photorealism). Everything drawn picks its colours from here,
//! so the plant, the rivals, the ground and the sky always match.

use bevy::prelude::*;

// Foliage
/// Fresh spring leaves.
pub const LEAF_YOUNG: Color = Color::srgb(0.64, 0.80, 0.36);
/// Leaf short of nitrogen or ageing.
pub const LEAF_YELLOW: Color = Color::srgb(0.86, 0.77, 0.34);
/// Dying leaf.
pub const LEAF_DEAD: Color = Color::srgb(0.62, 0.40, 0.20);
/// Shaded leaf (pale).
pub const LEAF_PALE: Color = Color::srgb(0.76, 0.83, 0.64);
/// Thirsty leaf (dull grey-green).
pub const LEAF_DRY: Color = Color::srgb(0.47, 0.49, 0.37);
/// Midrib and veins, mixed lightly into the leaf colour.
pub const VEIN: Color = Color::srgb(0.90, 0.95, 0.72);
/// Autumn colours for rival crowns and leaf litter.
pub const AUTUMN_ORANGE: Color = Color::srgb(0.84, 0.50, 0.20);
pub const AUTUMN_RED: Color = Color::srgb(0.70, 0.28, 0.18);
pub const WINTER_CROWN: Color = Color::srgb(0.45, 0.42, 0.35);

// Stems and bark
pub const STEM_GREEN: Color = Color::srgb(0.44, 0.57, 0.28);
pub const BARK_TAN: Color = Color::srgb(0.52, 0.40, 0.27);
pub const BARK_OLD: Color = Color::srgb(0.43, 0.37, 0.33);
pub const BARK_FURROW: Color = Color::srgb(0.27, 0.21, 0.17);

// Ground
pub const GRASS_SPRING: Color = Color::srgb(0.45, 0.64, 0.32);
pub const GRASS_SUMMER: Color = Color::srgb(0.52, 0.62, 0.28);
pub const GRASS_AUTUMN: Color = Color::srgb(0.64, 0.54, 0.29);
pub const GRASS_WINTER: Color = Color::srgb(0.55, 0.54, 0.40);
pub const BARE_SOIL: Color = Color::srgb(0.43, 0.32, 0.22);
pub const MOSS: Color = Color::srgb(0.30, 0.42, 0.20);
pub const WET_SOIL: Color = Color::srgb(0.24, 0.25, 0.17);
pub const ROCK: Color = Color::srgb(0.60, 0.58, 0.54);
pub const ROCK_DARK: Color = Color::srgb(0.47, 0.46, 0.44);
/// Soil strata on the diorama walls, top to bottom.
pub const STRATA: [Color; 4] = [Color::srgb(0.36, 0.26, 0.18), Color::srgb(0.50, 0.37, 0.25), Color::srgb(0.60, 0.46, 0.34), Color::srgb(0.46, 0.44, 0.42)];
/// Grass and fern tufts (four tones, mixed with the season's grass).
pub const TUFTS: [Color; 4] = [Color::srgb(0.32, 0.56, 0.24), Color::srgb(0.42, 0.63, 0.27), Color::srgb(0.27, 0.50, 0.30), Color::srgb(0.50, 0.61, 0.24)];
/// Fallen leaves on the ground.
pub const LITTER: [Color; 4] = [Color::srgb(0.60, 0.42, 0.22), Color::srgb(0.72, 0.52, 0.24), Color::srgb(0.52, 0.34, 0.22), Color::srgb(0.66, 0.60, 0.34)];

// Rainforest
/// Dark, damp forest floor.
pub const FOREST_FLOOR: Color = Color::srgb(0.27, 0.36, 0.20);
/// Red tropical soil where the floor is bare.
pub const LATERITE: Color = Color::srgb(0.55, 0.32, 0.22);
/// Ground cover tones in the rainforest.
pub const RF_TUFTS: [Color; 4] = [Color::srgb(0.20, 0.42, 0.20), Color::srgb(0.27, 0.50, 0.22), Color::srgb(0.16, 0.36, 0.24), Color::srgb(0.32, 0.48, 0.18)];
/// The rainforest floor deep in the dry season: brown, dusty, covered in dry leaves.
pub const RF_DRY_FLOOR: Color = Color::srgb(0.50, 0.40, 0.26);
/// Ground cover in the dry season, dulled and yellowed.
pub const RF_DRY_TUFTS: Color = Color::srgb(0.52, 0.50, 0.30);
/// Drought-deciduous crowns yellowing and browning as the dry season sets in.
pub const RF_DRY_CROWN: Color = Color::srgb(0.70, 0.56, 0.26);
/// The fresh, pale-bronze flush of new leaves when the rains return.
pub const RF_FLUSH: Color = Color::srgb(0.70, 0.74, 0.36);

// Other biomes (Desert, Wetland, Alpine)
pub const DESERT_FLOOR: Color = Color::srgb(0.76, 0.65, 0.45);
pub const DESERT_SOIL: Color = Color::srgb(0.68, 0.54, 0.36);
pub const WETLAND_FLOOR: Color = Color::srgb(0.26, 0.40, 0.25);
pub const WETLAND_SOIL: Color = Color::srgb(0.24, 0.20, 0.16);
pub const ALPINE_FLOOR: Color = Color::srgb(0.46, 0.56, 0.38);
pub const ALPINE_SOIL: Color = Color::srgb(0.50, 0.50, 0.52);
/// Biome-specific tuft palettes (Desert sage/straw, Wetland emerald/teal, Alpine olive/tussock).
pub const DESERT_TUFTS: [Color; 4] = [Color::srgb(0.66, 0.60, 0.36), Color::srgb(0.56, 0.58, 0.38), Color::srgb(0.72, 0.62, 0.38), Color::srgb(0.50, 0.54, 0.36)];
pub const WETLAND_TUFTS: [Color; 4] = [Color::srgb(0.20, 0.46, 0.28), Color::srgb(0.26, 0.54, 0.30), Color::srgb(0.18, 0.40, 0.32), Color::srgb(0.32, 0.52, 0.24)];
pub const ALPINE_TUFTS: [Color; 4] = [Color::srgb(0.42, 0.52, 0.32), Color::srgb(0.50, 0.56, 0.34), Color::srgb(0.38, 0.48, 0.34), Color::srgb(0.56, 0.54, 0.36)];
/// Biome rock material tints (sandstone ochre in Desert, cool granite slate in Alpine).
pub const DESERT_ROCK_TINT: Color = Color::srgb(1.12, 0.88, 0.66);
pub const ALPINE_ROCK_TINT: Color = Color::srgb(0.88, 0.91, 0.96);
/// Deep reflective peat-bog water pool for Wetland.
pub const WETLAND_PUDDLE: Color = Color::srgb(0.22, 0.31, 0.28);
/// Biome wildflower palettes.
pub const DESERT_FLOWERS: [Color; 4] = [Color::srgb(0.98, 0.78, 0.18), Color::srgb(0.94, 0.44, 0.24), Color::srgb(0.96, 0.92, 0.78), Color::srgb(0.96, 0.58, 0.22)];
pub const WETLAND_FLOWERS: [Color; 4] = [Color::srgb(0.98, 0.84, 0.20), Color::srgb(0.52, 0.42, 0.86), Color::srgb(0.96, 0.95, 0.90), Color::srgb(0.90, 0.48, 0.68)];
pub const ALPINE_FLOWERS: [Color; 4] = [Color::srgb(0.24, 0.48, 0.94), Color::srgb(0.97, 0.97, 0.95), Color::srgb(0.92, 0.42, 0.64), Color::srgb(0.98, 0.86, 0.32)];

// Sky and light
pub const SKY_DAY: Color = Color::srgb(0.64, 0.79, 0.88);
pub const SKY_DUSK: Color = Color::srgb(0.95, 0.68, 0.48);
pub const SKY_NIGHT: Color = Color::srgb(0.07, 0.09, 0.18);
/// Hazy sky of a heat wave.
pub const SKY_HAZE: Color = Color::srgb(0.86, 0.84, 0.74);
pub const SKY_OVERCAST: Color = Color::srgb(0.72, 0.74, 0.76);
/// Warm botanical-plate paper backdrop (matches the handmade cream paper of Franz's Flow cards).
pub const PAPER_DAY: Color = Color::srgb(0.93, 0.90, 0.82);
pub const PAPER_DUSK: Color = Color::srgb(0.92, 0.78, 0.63);
pub const PAPER_NIGHT: Color = Color::srgb(0.11, 0.13, 0.21);
pub const PAPER_HAZE: Color = Color::srgb(0.94, 0.88, 0.76);
pub const PAPER_OVERCAST: Color = Color::srgb(0.86, 0.84, 0.78);
/// Soft, warm-sage ground cover tones for the paper diorama (avoids harsh dark silhouettes).
pub const PAPER_RF_TUFTS: [Color; 4] = [Color::srgb(0.42, 0.56, 0.34), Color::srgb(0.50, 0.62, 0.36), Color::srgb(0.38, 0.52, 0.38), Color::srgb(0.54, 0.60, 0.34)];
pub const PAPER_RF_DRY_TUFTS: Color = Color::srgb(0.68, 0.62, 0.42);
/// Tea-water / mossy rainforest pool for the paper diorama (replaces glossy blue puddles).
pub const PAPER_PUDDLE: Color = Color::srgb(0.30, 0.35, 0.28);

// Small things in the air
pub const POLLEN: Color = Color::srgb(1.0, 0.92, 0.55);
pub const DEW: Color = Color::srgb(0.85, 0.95, 1.0);
/// Wildflower petals (white, yellow, violet, pink) and the rainforest's (red, orange, magenta, gold).
pub const FLOWERS: [Color; 4] = [Color::srgb(0.97, 0.96, 0.92), Color::srgb(0.98, 0.85, 0.30), Color::srgb(0.62, 0.48, 0.88), Color::srgb(0.96, 0.62, 0.74)];
pub const RF_FLOWERS: [Color; 4] = [Color::srgb(0.90, 0.22, 0.18), Color::srgb(0.98, 0.55, 0.15), Color::srgb(0.85, 0.25, 0.60), Color::srgb(0.98, 0.78, 0.20)];
/// Stem and centre: vertex colours, multiplied by the petal colour of the material.
pub const FLOWER_STEM: Color = Color::srgb(0.36, 0.52, 0.26);
pub const FLOWER_CENTRE: Color = Color::srgb(0.85, 0.62, 0.18);
/// Shoot tips: growing, gone hungry, resting for winter.
pub const TIP_FRESH: Color = Color::srgb(0.70, 0.86, 0.40);
pub const TIP_STARVED: Color = Color::srgb(0.48, 0.36, 0.22);
pub const WINTER_BUD: Color = Color::srgb(0.55, 0.26, 0.20);
/// Aphids: pale yellow-green, a few darker ones.
pub const APHID: Color = Color::srgb(0.72, 0.86, 0.36);
pub const APHID_DARK: Color = Color::srgb(0.30, 0.36, 0.18);
/// Grass in a drought.
pub const DRY_GRASS: Color = Color::srgb(0.74, 0.66, 0.42);
/// Hoar frost on the ground.
pub const FROST: Color = Color::srgb(0.86, 0.90, 0.94);
/// A dead tree left standing.
pub const SNAG: Color = Color::srgb(0.58, 0.56, 0.52);
/// A dead rainforest tree: bleached pale by sun and rot.
pub const RF_SNAG: Color = Color::srgb(0.76, 0.73, 0.67);
/// Seed fluff drifting in late summer.
pub const SEED_FLUFF: Color = Color::srgb(0.97, 0.96, 0.90);
pub const PUDDLE: Color = Color::srgb(0.42, 0.52, 0.60);
/// Cut end of a log.
pub const WOOD_END: Color = Color::srgb(0.80, 0.68, 0.50);
pub const BIRD: Color = Color::srgb(0.20, 0.20, 0.24);
pub const MIST: Color = Color::srgba(0.92, 0.94, 0.96, 0.16);
pub const MUSHROOM_STEM: Color = Color::srgb(0.92, 0.88, 0.80);
pub const MUSHROOM_CAP: Color = Color::srgb(0.62, 0.38, 0.24);
/// Butterfly wings (four kinds).
pub const BUTTERFLY: [Color; 4] = [Color::srgb(0.98, 0.78, 0.25), Color::srgb(0.95, 0.95, 0.88), Color::srgb(0.90, 0.48, 0.20), Color::srgb(0.35, 0.55, 0.95)];
pub const FIREFLY: Color = Color::srgb(0.85, 1.0, 0.45);
/// Soil your roots have not felt yet, on the Water and Nitrogen maps.
pub const UNEXPLORED: Color = Color::srgb(0.30, 0.31, 0.34);
/// Snails: a pale grey-tan body and a brown shell.
pub const SNAIL_BODY: Color = Color::srgb(0.70, 0.64, 0.52);
pub const SNAIL_SHELL: Color = Color::srgb(0.58, 0.40, 0.24);
/// Snail shell: the dark spiral bands, the pale lip at the mouth, the dark eye tips.
pub const SNAIL_BAND: Color = Color::srgb(0.30, 0.19, 0.12);
pub const SNAIL_LIP: Color = Color::srgb(0.86, 0.78, 0.62);
pub const SNAIL_EYE: Color = Color::srgb(0.16, 0.13, 0.11);
/// Dried slime trail: a pale silver sheen on the ground.
/// Caterpillars: soft leaf green with a pale flank stripe, dark back spots and a brown head.
pub const CATERPILLAR: Color = Color::srgb(0.46, 0.66, 0.22);
pub const CATERPILLAR_STRIPE: Color = Color::srgb(0.90, 0.90, 0.62);
pub const CATERPILLAR_SPOT: Color = Color::srgb(0.12, 0.13, 0.08);
pub const CATERPILLAR_HEAD: Color = Color::srgb(0.52, 0.36, 0.18);
pub const SLIME: Color = Color::srgb(0.84, 0.86, 0.88);
/// Leaf damage: the browned rim of a bite, aphid yellowing, sooty mould, honeydew drops.
pub const LEAF_BITE_EDGE: Color = Color::srgb(0.55, 0.42, 0.22);
pub const LEAF_SAPPED: Color = Color::srgb(0.86, 0.80, 0.34);
pub const SOOTY_MOULD: Color = Color::srgb(0.14, 0.14, 0.12);
pub const HONEYDEW: Color = Color::srgb(0.86, 0.74, 0.40);
/// Winged aphids' pale wings.
pub const APHID_WING: Color = Color::srgb(0.90, 0.94, 0.92);
/// Mercenary ants (Ant pact): dark red-brown head and body, near-black gaster.
pub const ANT_BODY: Color = Color::srgb(0.38, 0.14, 0.08);
pub const ANT_GASTER: Color = Color::srgb(0.10, 0.07, 0.06);
/// Butterflies: dark body, the dark band round the wing edge, the eyespot ring and its pupil.
pub const BUTTERFLY_BODY: Color = Color::srgb(0.12, 0.10, 0.10);
pub const BUTTERFLY_MARGIN: Color = Color::srgb(0.14, 0.11, 0.10);
pub const BUTTERFLY_EYE_RING: Color = Color::srgb(0.98, 0.86, 0.36);
pub const BUTTERFLY_EYE: Color = Color::srgb(0.10, 0.12, 0.30);
/// Birds: two kinds (a dark songbird with a warm breast, a pale-bellied green one), beaks and eyes.
pub const BIRD_BREAST: Color = Color::srgb(0.84, 0.46, 0.22);
pub const BIRD_GREEN: Color = Color::srgb(0.30, 0.52, 0.32);
pub const BIRD_PALE: Color = Color::srgb(0.88, 0.86, 0.74);
pub const BIRD_BEAK: Color = Color::srgb(0.96, 0.70, 0.22);
pub const BIRD_EYE: Color = Color::srgb(0.06, 0.06, 0.07);
pub const RAIN: Color = Color::srgb(0.72, 0.80, 0.90);
pub const SNOW: Color = Color::srgb(0.96, 0.97, 1.0);
/// Snow lying on the ground (a little blue in the shade of the scene).
pub const SNOW_GROUND: Color = Color::srgb(0.90, 0.92, 0.95);

// Signals on the plant and in the soil
/// Ctrl+hover: the branch a prune would cut.
pub const PRUNE_PREVIEW: Color = Color::srgb(0.96, 0.42, 0.30);
/// Bark of an overloaded limb that may snap in a storm (blended in, never the whole colour).
pub const STEM_STRAIN: Color = Color::srgb(0.66, 0.30, 0.22);
/// Roots of a neighbour that drinks from the soil your roots reach.
pub const RIVAL_ROOT_COMPETING: Color = Color::srgb(0.80, 0.52, 0.66);
/// Extra ground props (props.rs) and the toxin ring.
pub const ANTHILL: Color = Color::srgb(0.50, 0.37, 0.26);
pub const SEED_HEAD: Color = Color::srgb(0.80, 0.68, 0.36);
pub const CLOVER_LEAF: Color = Color::srgb(0.34, 0.58, 0.28);
pub const CLOVER_BLOOM: Color = Color::srgb(0.96, 0.92, 0.94);
pub const BROMELIAD_HEART: Color = Color::srgb(0.86, 0.30, 0.22);
pub const PITCHER_LIP: Color = Color::srgb(0.62, 0.20, 0.24);
/// Nepenthes pitchers (after Franz's botanical cards): wine-red rajah, lime bicalcarata,
/// orange edwardsiana, speckles, the dark ribbed rim and the pale waxy lining.
pub const PITCHER_WINE: Color = Color::srgb(0.50, 0.14, 0.19);
pub const PITCHER_LIME: Color = Color::srgb(0.66, 0.70, 0.30);
pub const PITCHER_ORANGE: Color = Color::srgb(0.82, 0.38, 0.20);
pub const PITCHER_SPECKLE: Color = Color::srgb(0.58, 0.16, 0.20);
pub const PITCHER_RIM: Color = Color::srgb(0.42, 0.08, 0.12);
pub const PITCHER_INSIDE: Color = Color::srgb(0.80, 0.78, 0.48);
/// Aroids: dark Alocasia with silver veins, Caladium pink, plain elephant ear, Calathea's
/// silver-striped rounds, copper Alocasia, and the purplish leaf stalks.
pub const ALOCASIA_DARK: Color = Color::srgb(0.12, 0.24, 0.18);
pub const ALOCASIA_VEIN: Color = Color::srgb(0.80, 0.88, 0.78);
pub const CALADIUM_PINK: Color = Color::srgb(0.86, 0.38, 0.50);
pub const ELEPHANT_EAR: Color = Color::srgb(0.36, 0.56, 0.26);
pub const CALATHEA_BASE: Color = Color::srgb(0.30, 0.50, 0.36);
pub const CALATHEA_STRIPE: Color = Color::srgb(0.62, 0.76, 0.62);
pub const ALOCASIA_COPPER: Color = Color::srgb(0.52, 0.27, 0.26);
pub const PETIOLE_PURPLE: Color = Color::srgb(0.42, 0.28, 0.30);
pub const TERMITE: Color = Color::srgb(0.62, 0.40, 0.28);
pub const TOXIN: Color = Color::srgb(0.62, 0.36, 0.74);
/// The fungal network's ring on the ground: pale hyphae.
pub const FUNGUS: Color = Color::srgb(0.93, 0.89, 0.78);
/// Old bark furred with moss (a little, a lot) and a nitrogen-starved, pale crown.
pub const BARK_MOSSY: Color = Color::srgb(0.38, 0.40, 0.28);
pub const BARK_MOSSY_THICK: Color = Color::srgb(0.30, 0.42, 0.24);
/// Fruit and seeds on a crown: green while unripe, red when ripe.
pub const FRUIT_UNRIPE: Color = Color::srgb(0.58, 0.64, 0.26);
pub const FRUIT_RIPE: Color = Color::srgb(0.80, 0.24, 0.16);
/// Your plant's flowers: a green bud, then petals in one of five colours (picked by its DNA)
/// round a golden heart; its fruit green while growing, then one of four ripe colours.
pub const FLOWER_BUD: Color = Color::srgb(0.50, 0.62, 0.34);
pub const FLOWER_HEART: Color = Color::srgb(0.92, 0.74, 0.26);
pub const FLOWER_PETALS: [Color; 5] = [
    Color::srgb(0.97, 0.95, 0.88),
    Color::srgb(0.96, 0.84, 0.38),
    Color::srgb(0.93, 0.62, 0.72),
    Color::srgb(0.64, 0.52, 0.82),
    Color::srgb(0.86, 0.30, 0.26),
];
pub const FRUIT_GROWING: Color = Color::srgb(0.52, 0.62, 0.30);
pub const FRUIT_RIPE_KINDS: [Color; 4] = [
    Color::srgb(0.78, 0.18, 0.16),
    Color::srgb(0.30, 0.16, 0.34),
    Color::srgb(0.92, 0.56, 0.18),
    Color::srgb(0.56, 0.38, 0.22),
];
/// Where you steer your roots: a ring on the ground and a line from the stem.
pub const ROOT_TARGET: Color = Color::srgb(0.96, 0.80, 0.46);
/// Your plant: the halo on the ground under it and the dark ink outline round its leaves.
pub const PLAYER_HALO: Color = Color::srgb(0.88, 1.0, 0.62);
pub const PLAYER_RIM: Color = Color::srgb(0.10, 0.17, 0.08);
/// The plants of your line: a fainter, warmer halo under each.
pub const LINEAGE_HALO: Color = Color::srgb(0.98, 0.90, 0.58);
/// Inner view: a shoot with aphids, marked so it is found at once.
pub const APHID_MARK: Color = Color::srgb(0.98, 0.36, 0.22);
/// Young neighbours: the marker over a new shoot.
pub const SHOOT_MARK: Color = Color::srgb(0.70, 0.95, 0.40);
/// The fungal threads of a neighbour courting your fungus.
pub const SUITOR_THREAD: Color = Color::srgb(0.86, 0.46, 0.60);
/// Below: where roots cannot go (rock).
pub const ROCK_BLOCK: Color = Color::srgb(0.92, 0.32, 0.26);
/// Below: soil water and nitrogen cues on the explored soil.
pub const CUE_WATER: Color = Color::srgb(0.42, 0.70, 1.0);
pub const CUE_NITROGEN: Color = Color::srgb(0.52, 0.92, 0.42);
/// Old woodland bark crusted with pale grey-green lichen.
pub const BARK_LICHEN: Color = Color::srgb(0.52, 0.54, 0.46);
pub const LEAF_STARVED: Color = Color::srgb(0.70, 0.76, 0.46);
/// Carnivorous pitcher traps: mottled lime-crimson digestive cup (reuses `PITCHER_RIM` for the lip).
pub const PITCHER_BELLY: Color = Color::srgb(0.58, 0.64, 0.28);
/// Root parasitism haustoria threads: bright blood-crimson for rival leeches, warm amber-crimson for your taps.
pub const HAUSTORIA_LEECH: Color = Color::srgb(0.92, 0.18, 0.24);
pub const HAUSTORIA_TAP: Color = Color::srgb(0.96, 0.48, 0.22);

// Interface signals (HUD numbers and edges)
/// The cream die-cut edge of paper props (stones, mounds, wood), like the cards' edges.
pub const PAPER_EDGE: Color = Color::srgb(0.95, 0.92, 0.84);
/// Sunlight falling through a gap in the canopy (beam and floor pool).
pub const GAP_SUN: Color = Color::srgb(1.0, 0.88, 0.58);
/// A number in the plant's favour.
pub const UI_GAIN: Color = Color::srgb(0.56, 0.86, 0.52);
/// A number against the plant.
pub const UI_LOSS: Color = Color::srgb(0.94, 0.52, 0.44);
/// A store short of its need, or a hazard on the way.
pub const UI_WARN: Color = Color::srgb(0.96, 0.76, 0.32);
/// Good news: rain that helps.
pub const UI_GOOD: Color = Color::srgb(0.48, 0.78, 0.92);
/// The thin mark in a meter where stress begins.
pub const UI_METER_MARK: Color = Color::srgba(0.94, 0.95, 0.97, 0.6);

/// Straight blend between two colours in sRGB.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let a = a.to_srgba();
    let b = b.to_srgba();
    let t = t.clamp(0.0, 1.0);
    Color::srgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

/// Brighter or darker by a factor (1.0 = unchanged).
pub fn shade(c: Color, f: f32) -> Color {
    let c = c.to_srgba();
    Color::srgb((c.red * f).clamp(0.0, 1.0), (c.green * f).clamp(0.0, 1.0), (c.blue * f).clamp(0.0, 1.0))
}

/// Stable pseudo-random number in 0..1 from integers (for colour variation that never flickers).
pub fn hash01(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77).rotate_left(13);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable_and_in_range() {
        for a in 0..50 {
            for b in 0..50 {
                let h = hash01(a, b);
                assert!((0.0..1.0).contains(&h));
                assert_eq!(h, hash01(a, b));
            }
        }
    }
}
