# Phloem: Roadmap

Milestones are small enough to play and test after each one. Checked items are done; see WORKLOG.md for what happened when.

## 0.0.1: Playable base (current)
- [x] Repo, VISION.md, ROADMAP.md, WORKLOG.md
- [x] Simulation core (pure Rust, headless, unit tested)
  - [x] Climate: days, seasons, sun path, temperature, rain, humidity, VPD, daylight PAR
  - [x] Soil: generated grid with 4 strata, water capacity from texture, rocks, nitrogen, organic matter; rain, percolation, evaporation, sideways moisture diffusion, mineralization
  - [x] Light: shared leaf-area voxel grid; Beer-Lambert extinction along the sun's path through the day plus diffuse sky
  - [x] Player plant: phytomer by phytomer; DNA-driven L-system growth (phyllotaxis, branch angle, apical dominance, shade avoidance); per-phytomer sugar with phloem flow; xylem path resistance; leaf aging and shedding; pipe-model stem thickening; roots and root treasury; nitrogen pool
  - [x] Rivals: summarized plants (herb, shrub, tree) on the same rules; shared light and root competition; seeding, death, self-thinning
- [x] 3D view (Bevy): isometric camera (rotate, zoom, pan), diorama ground slab with visible soil strata, day/night sun with shadows, seasonal colours
- [x] Player plant drawn in detail; health shown on the plant (droop = water, yellow = nitrogen/age, pale = shade)
- [x] Rivals drawn as instanced simple shapes (with cut-away so they never hide your plant)
- [x] Controls: stomata slider, root-vs-shoot priority, wake/pinch buds, prune; pause and speeds 1-5
- [x] Map modes: light, moisture, nitrogen
- [x] Hover info on leaves, buds and rivals; event log
- [x] Fair random events: forecasts, capped damage (dry spell, heat wave, late frost, storm, aphids, soaking rain); autumn store warning
- [x] Autumn bud set and storage, winter dormancy, self-pruning of bare branches, thrift when reserves are low
- [x] Lush ground cover (grass and fern tufts)
- [x] Smoke test (`phloem --smoke-test`): runs hidden, simulates, exits 0

## 0.0.2: Feel and look
- Art pass (palette, leaf shapes, bark, ground), leaf sway, dew and pollen particles
- Concept art and textures from Gemini
- Tuning pass on pacing and balance from Franz's play

## 0.1: Seasons bite
- Frost stress and winter dormancy choices (deciduous vs evergreen trade-off)
- Storage before winter, spring flush from reserves
- Allometric stem buckling, structural weight limits, broken branches, leaf wear

## 0.2: Underground diplomacy
- Root architecture for the player (explore the soil, visible root map mode)
- Mycorrhizal fungi as diplomacy and trade: negotiate terms (sugar for nitrogen, phosphorus, water), keep or break deals, compete with rivals for the same fungus
- The fungal network as trade routes and intelligence between plants
- Nitrogen fixation
- Progression: early survival basics fade as reserves grow; diplomacy opens up

## 0.3: Warfare and diplomacy
- Allelopathy (chemical warfare), parasitic espionage
- Insects: pest recruitment, mercenary ants, pollinators, floral deception
- Rival AI strategies readable and counterable

## 0.4: Lineage and empire
- Flowering, pollination, seed: sexual reproduction mixes DNA with other plants
- Propagation as a fork: play on as a seed while the original plant lives; return to the original if the new one dies
- Asexual reproduction: cuttings, rhizomes, runners, cut-off pieces; little DNA change, start more mature
- Cuttings and seeds as vassals; managing several plants
- Crop and coconut imperialism

## 0.5: The world
- Multiple biomes
- Music system (generative arrangement of a human-made theme)
- Vegetable Garden beginner mode with the Gardener NPC
- Save and load
