# Phloem: Roadmap

Milestones are small enough to play and test after each one. Checked items are done; see WORKLOG.md for what happened when.

## 0.0.1: Playable base
- [x] Repo, VISION.md, ROADMAP.md, WORKLOG.md
- [x] Simulation core (pure Rust, headless, unit tested)
  - [x] Climate: days, seasons, sun path, temperature, rain, humidity, VPD, daylight PAR
  - [x] Soil: generated grid with 4 strata, water capacity from texture, rocks, nitrogen, organic matter; rain, percolation, evaporation, sideways moisture diffusion, mineralization
  - [x] Light: shared leaf-area voxel grid; Beer-Lambert extinction along the sun's path through the day plus diffuse sky
  - [x] Player plant: phytomer by phytomer; DNA-driven L-system growth (phyllotaxis, branch angle, apical dominance, shade avoidance); per-phytomer sugar with phloem flow; xylem path resistance; leaf aging and shedding; pipe-model stem thickening; roots and stored sugar; nitrogen pool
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

## 0.0.2: First contact
From Franz's first play: he was lost on entering the game.
- [x] Seed choice screen: three seeds from random DNA, a preview of each one's first season above and below ground, tendencies in plain words, Reroll, optional name. No species name or plant-type label for your plant
- [x] Starts paused at the slowest speed, in the morning, looking at your plant
- [x] Your plant marked by a ring and its name; Home button and key glide back to the starting view
- [x] Two layers: Above, and Below (cut-away soil cross-section with your roots)
- [x] Autopilot: makes the daily choices and explains each in the log; touching a control hands the plant back; remembered between sessions
- [x] HUD rebuilt in the design language of Franz's other apps: real buttons, tooltips on every control, no hint text
- [x] No console window; warnings, errors and crashes go to an anonymized phloem.log; a crash is mentioned at the next start
- [x] "Treasury" renamed Stored sugar

## 0.0.3: Keeping your plant
- [x] Saving: each game is one file that saves itself (on closing, each new season, on planting) and on Save or Ctrl+S
- [x] Continue (the latest game) and Load (every game) on the seed screen; unreadable files are shown, explained and left alone
- [x] In-game Guide (F1 / H / button): every control, number and idea; tooltips come from it; tests keep it complete; What's new per version

## 0.0.4: Updates while playing
- [x] Dev launcher: new builds are staged and swapped in the next time the game starts; the open game is never touched

## 0.0.5: Save history
- [x] Earlier points per game in tiers, chosen in Settings; History in Load; playing from a point makes a copy
- [x] Compressed saves

## 0.0.6: Gaea mode
- [x] Developer panel: switch weather, pests, rivals, seasons, noon and the light grid; fills; speeds 6 and 7; weather on call
- [x] Keep on seeds when rerolling

## 0.0.7: Neighbours
- [x] Neighbours' roots in Below; deciduous rivals colour and go bare (drawing only); no messages for your own clicks

## 0.0.8 and 0.0.9: Feel and look
- [x] Art pass (palette, leaf shapes, bark, ground), grass sway, dew and pollen particles
- [x] Leaf sway on your own plant (0.0.9)

## 0.0.10: Real winter and manual saves
- [x] Deciduous rivals drop their leaves; better autopilot; Save as with manual saves

## 0.0.11 to 0.0.14: Art
- [x] Wildflowers, rain and snow, mushrooms, butterflies, fireflies, branching trees, puddles, mist, birds; the rainforest art (Gaea look switch); bare winter trees

## 0.0.15 to 0.0.16: Rainforest biome and dipterocarps
- [x] Biomes as data (climate, soil, species pool, events); the place is chosen on the seed screen (Woodland or Rainforest); old saves load as Woodland
- [x] Rainforest climate: about 5 degrees from the equator, 12 h days, warm, no frost; one dry season of about three months that ends when the rains return
- [x] Rest cue for plants (none, cold, dry): aestivation in the dry season, drought-deciduous leaves, a store warning before the dry season, an autopilot that knows the dry season
- [x] Laterite soil, mostly evergreen neighbours, Late rains and Early rains, dry-season look; the Gaea switch turns a game into a rainforest
- [x] DNA strings tolerate future genes; seeds come from a separate source (ready for fixed species later)
- [x] Dipterocarp canopy crowns, double-sided fronds, pale fast-rotting rainforest snags, storm log ground fix (0.0.16)

## 0.0.21 onward: Shoebox diorama and personality (current)
Agreed 2026-12-10 (Franz, with Gemini's review): go all-in on the botanical paper-collage diorama, then deepen play.
- [x] Neighbours as paper cut-outs from the life-stage cards (rainforest); warm paper backdrop, moss-and-litter floor
- [x] Art pass: your plant in the paper style, contact shadows under cut-outs, props as cut-outs (the understory cards; rocks, mounds and logs stay textured 3D), fixed diorama camera angles, warm HUD
- [x] Rival personalities: each neighbour wears an ecological moniker read from its real traits (Fast Pioneer, Deep Drinker, Shade Lurker, Sky Racer, Slow Fortress, Careful Saver, Wide Sprawler, Root Miser, Steady Generalist), and a Neighbourhood ledger of the top shade and root competitors with their trend. Chemical Bully waits until neighbours use root toxins too
- [x] The same monikers on the seed screen: each seed choice is introduced by its character, not only numbers
- [x] Early fungus contract (pulled forward from 0.0.19): one network met in year 1, sugar for nitrogen and soil sensed ahead, a rival courting it too (the Fungus setting; the suitor in the Neighbourhood ledger)
- [x] Steer the roots: click the soil in Below; the root zone stretches toward the spot (densest at its far end), 2 cm a day while growing, for sugar; rock stops it; the autopilot steers toward rich or damp soil when short
- [x] First flower and seed: from the second to fourth year (DNA: soft wood and many seeds flower young), early in a growing season with sugar to spare; tips stop growing, insects pollinate on warm dry days, fruit ripens on stored sugar; Flowers setting; a life moment, not a win
- [x] The cards by binomial (Genus_species_kind.jpg); 59 species cut into paper; rainforest neighbours are real species of their growth form, named by binomial
- [ ] Cardboard diorama graphics pass (1080p 60 fps target; see `SPECIES_WORKFLOW.md` for adding species using the Meristem-First `PlantBody` + `PlantWays` model):
  - [x] Phase 1: baked die-cut cardboard edges (`tools/make_paper.py`), gently V-folded/curved card meshes with facet shading, hand-placed standee lean, and sun-stretched floor shadows (`src/game/paper.rs`)
  - [x] Phase 2: shader-driven travelling breeze sway and cursor-hover rustle
  - [x] Phase 3: shape-guided block cutting and stop-motion modular growth on invisible branch anchors
  - [x] Phase 4: botanical species database (literature max heights/habits per species) and clickable field-guide info cards on neighbours
- [x] DNA as values that each have a payoff and a cost, acclimation in one life and inheritance across a lineage (DNA_DESIGN.md steps 1 to 4, 0.0.27): gene table read by name, Foraging reach and Reserve margin, acclimation of three values, species table with ways of living
- [x] Seeds become your offspring in the plot (lineage), and runners; how seeds travel comes from the species (animals, drop, wind, exploding pods, water) (0.0.27, watch only)
- [x] DNA step 5, the new values: flowering eagerness, fungus terms, toxin strength, hardening speed, ready defence, each with its two tests (0.0.27)
- [x] DNA: two tests each for the older values (root share, shade stretch, leaf power, leaf life, internode, branching and leader, wood density, seed number) (0.0.32)
- [x] Steering the roots turns easily and names every hold-up (0.0.27, after Franz's test)
- [x] Play on as one of your seedlings (a player choice, 0.0.35: click any plant of your lineage to fork to it while your previous plant stays alive in the plot)
- [x] Later dilemmas: ant pact, seedling start split, emergency leaf drop (0.0.33-0.0.34)

## 0.0.19: Early game
- [x] Choose where the seed sprouts: Clearing, Shade, Rock
- [x] Snails: an early grazer that eats low leaves; Defence puts them off
- [x] Soil exploration: Water and Nitrogen maps show only soil the roots have felt; finds are named
- [x] First-season milestones: short log lines for firsts (true leaf, first branch, first weather survived, growing past a neighbour, height marks) (0.0.24)
- [x] Spend the seed's reserves: at sprouting, split the seed sugar between a leaf-first and a root-first start (0.0.33: Balanced, Broad leaves, Tall stem, Deep roots)
- [x] Early fungus encounter: done as the early fungus contract (see 0.0.21)
- [x] Draw a cue for poisoned neighbours (Toxin): a violet ring, wisps and crosses (0.0.23)

## 0.0.18: Defence and Reserve
- [x] Defence slider (aphids settle less, feed and breed less; costs leaf upkeep) and Reserve slider (growth now against stores for the rest); the autopilot uses both
- [x] Toxin slider: first step of allelopathy (roots weaken small neighbours for sugar); parasites, espionage and drawing it are still to do
- [x] Rainforest art: four styles each for palms, tree ferns and big-leaf herbs; stronger dry-season brown
- [x] `--shots DIR` makes the folder or stops with an error

## 0.0.17: Core gameplay loop base
- [x] Real night-minimum frost stress, cold hardiness, tender spring leaves, and working Late Frost damage
- [x] Rest plan choice (Auto / Drop / Keep, key R) for winter and dry season, with leaf sugar/nitrogen resorption and Autopilot support
- [x] Root-mass-weighted competition in contested soil, daily shade/root threat attribution, Canopy war reveal, and rose competing roots in Below
- [x] Informed pruning and HUD clarity: Net today, Stored vs. rest need, meter stress ticks, lasting weather/forecast chip, branch balance & storm-joint safety on hover, Ctrl+hover 3D prune preview, stem strain cue, Below soil/root hover, and season summaries
- [x] Biome-aware rival seeding window (rainforest seeds in the wet season)

## Plant Studio: planned settings (shown as "planned" rows in the Studio, 0.0.61)
The Studio has one page per stage: 1 Structure (PlantBody), 2 Life (PlantWays and DNA), 3 Look (visual skin). These settings have a place on those pages but are not built in the game yet. When built, each species' defaults come from the published literature for that species, or from its genus (or family) where the species is not described.
- [ ] Plant group: flowering (angiosperm) or cone-bearing (gymnosperm): cones instead of flowers and fruit (Life)
- [ ] Flower type: tepals (sepals as petals: lilies, magnolias, Annona) (Life)
- [ ] Flower type: florets in a head (Asteraceae: sunflowers, daisies) (Life)
- [ ] Flower type: spathe and spadix (aroids: Alocasia, Anthurium, Monstera, Amorphophallus) (Life)
- [ ] Flower type: catkins (small plain wind flowers) (Life)
- [ ] Flower stalk length: sessile to long pedicel (Life)
- [ ] Flowers per head: single, cluster, spike, panicle (Life)
- [ ] Pollinator lure: colour, scent, nectar (sugar cost, more visits), deceit (no reward, fewer visits) (Life)
- [ ] Fruit type: berry, drupe, capsule, pod, nut, samara; today the fruit shape follows Seed travel (Life)
- [ ] Runner style: clumping (phalanx) or spreading (guerrilla), with reach and frequency per species (Life)
- [ ] Leaf outline designer: oval, lance, heart, lobed, needle, or drawn; today it comes from the Hue gene or the leaf picture (Look)
- [ ] Spines and needles: cactus areoles, leaves become spines, stem prickles, with length (Look)
- [ ] Stem thickness in the simulation; today it changes only the drawing (Structure)

## Shelved (Franz, 2026-12-14)
Taken out of the game on purpose; not to be shown, offered or summarised until Franz brings them back.
- Special feeding: epiphytes, carnivorous traps, root parasitism. The simulation code stays (`lifestyles.rs`, `NutrientFlags`) but every plant keeps the flags off (`Plant::true_nutrients`, `CustomPlant::normalize`); the Studio feeding switches and their Guide entries are gone.
- Root nodules (nitrogen fixers), shelved in 0.0.63: the code stays (`Plant::nodules`, `NutrientFlags::fixes_nitrogen`, its tests) but no species fixes nitrogen and there is no Nodules button or Guide entry. Design (0.0.62): only real fixers, nodules grow over 21 days and die back in 10, upkeep every growing day, fix only what the soil did not give that day at about 10 g sugar per g N, stop in cold or dry soil. The old rule let stored N run away (about 10x).

## Later: Rainforest growth forms
- Lianas, creeping figs, epiphytes, carnivorous plants as new growth forms (rivals first, then perhaps as the player's plant)
- Choosing the player's plant or character (fixed species, mixed sources)

## Next: Feel and look, continued
- Concept art and textures from Gemini
- Tuning pass on pacing and balance from Franz's play

## 0.1: Seasons bite
- Frost stress and winter dormancy choices (deciduous vs evergreen trade-off)
- Storage before winter, spring flush from reserves
- Allometric stem buckling, structural weight limits, broken branches, leaf wear

## 0.2: Underground diplomacy
- Root architecture for the player (explore the soil). 0.0.2 draws the roots in the Below layer from root mass, spread and depth; here they become a real, steerable system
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
- More biomes (desert, alpine, wetland)
- Music system (generative arrangement of a human-made theme)
- Vegetable Garden beginner mode with the Gardener NPC
