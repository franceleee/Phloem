# Phloem: Vision

Phloem is a grand strategy game where you are a plant. It looks like a calm garden diorama; underneath, it plays like a 4X grand strategy game (in the spirit of Europa Universalis IV), driven by real plant physiology.

This file is the yardstick. Every feature is checked against it.

## 1. The two layers
- **Surface: cozy.** Pretty, soft, relaxing. You can watch your plant grow for hours. Nothing shouts at you.
- **Underneath: deep.** Real 4X depth. Systems are never cut to make the game lighter; they are made efficient instead. If a system ever has to be simplified for performance, Franz decides.

| 4X pillar | In Phloem |
|---|---|
| Explore | Roots push into unknown soil: water pockets, nitrogen patches, rocks, buried rivals. Fungi and insects reveal what is beyond reach. |
| Expand | New phytomers, branches and roots claim territory. Cuttings and seeds found vassal plants. |
| Exploit | Stomata, sugar allocation, storing reserves before winter, trading sugar for nitrogen with fungi. |
| Exterminate | Shading rivals out, allelopathy (chemical warfare), parasites, recruiting pests and ants. |

## 2. Core metaphor
- A **phytomer** (node + leaf + axillary bud + internode) is a **province**. It earns (leaf carbon), carries (stem flow), costs upkeep, and can expand (bud).
- **Cuttings** are **vassals**.
- Sources (leaves, roots) and sinks (buds, growing tips, storage, flowers) compete for water, carbon and nitrogen.

## 3. Player in detail, rivals in the background
- **Your plant** is simulated phytomer by phytomer and drawn in full detail.
- **Rival plants** follow the same economic rules but are stored as a few numbers each (height, leaf area, root reach, reserves, health, DNA strategy) and drawn as simple instanced shapes. They are a real threat, not decoration.
- Light and soil live on one **shared grid**. Your plant reads it in detail; rivals write into it in summary. Shade and root competition are real both ways.
- Far-away rivals update less often. Late-game slowdown (EU4's known pain) is designed against from day one.

## 4. Growth and generation
- Plants grow from **DNA-driven L-systems**: the DNA string holds the growth rules (branching chance, phyllotaxis angle, internode length, leaf size, root/shoot ratio, defence investment...).
- Growth only happens where the simulation supplies sugar, water, nitrogen and turgor, so shape emerges from the world.
- Maps are generated from noise: soil strata, water pockets, rocks, nutrient patches.

## 5. The plant is the dashboard
- State is read from the plant first: drooping = water stress, yellowing = nitrogen shortage, pale/stretched = shade.
- Detail on demand: hover a leaf for its balance; a ledger for whole-plant flows; EU4-style **map modes** (light, moisture, nitrogen, root claims, rival influence).
- Systems are revealed when they matter (first winter → frost and storage; first dry season → aestivation and storage; first tall rival → canopy war; roots meet fungi → diplomacy).

## 6. Pacing (EU4-like)
- 1 tick = 1 in-game day. Pause plus speeds 1-5. Normal speed (3) is about 2 s per day, about 12 minutes per in-game year.
- Something visible happens every few days; bigger events every few weeks.
- A full campaign is a tree's lifetime (around 100 in-game years): dozens of hours. Annuals and Garden mode are shorter.
- All numbers are starting points for tuning.

## 7. Look and sound
- **Lush first.** You are one plant in a crowded, living place: dense ground cover, rivals on every side, canopy overhead. The player picks the biome when starting a new game, on the seed screen: a temperate woodland edge or a lowland tropical rainforest. A biome is data (climate + soil + species pool + events), so more (desert, alpine, wetland) can join as new table rows.
- **Rainforest (0.0.15).** Warm all year (24-30 C), 12-hour days, no frost. Its hard time is one dry season of about three months, not winter: plants aestivate (rest through the drought on stored sugar) and drought-deciduous neighbours drop their leaves. The soil is thin laterite; the nitrogen sits in the litter. Climbing and odd growth forms (lianas, creeping figs, epiphytes, carnivorous plants) come later; the rival species list and the seed source are open lists so they can join without rework.
- Stylized low-poly, soft palette: a diorama or terrarium, not photorealism.
- Art direction (Franz, 2026-12-10): follow his botanical paper-collage cards (Flow, workspace\flow-cards) as closely as possible: cut-paper leaves with printed veins and mottled shading, real bark, moss and lichen. Painted textures made from the cards tint with the game's colours.
- Warm mornings, golden afternoons, blue nights, gentle seasons. Small life: sway, dew, pollen in light.
- Music: one distinctive, pleasant earworm theme, arranged generatively from game state (time of day picks instruments, season picks key and mood, plant health adds or thins layers) so it never repeats exactly. The theme itself is human-made or licensed.

## 8. Hardware: a hard rule
- Minimum: a desktop GPU of the GeForce GTX 1080 class (8 GB video memory) and 16 GB RAM. Target 60 fps at 1080p there. (Franz, 2026-12-10: the earlier floor, a 2020 iGPU laptop, is dropped.)
- Game RAM under about 1-1.5 GB; install under about 200 MB; saves in kilobytes.
- Within that budget, painted textures, more detailed meshes and fuller sun shadows are allowed. Still no ray tracing; rivals stay instanced (shared meshes and materials).

## 9. Fair randomness
- Surprises (dry spells, heat waves, late frosts, storms, aphids, soaking rain) are forecast in the log days ahead, with a hint of what helps.
- Damage is capped. No event kills the plant outright; storms take at most a modest share of branches, aphids at most a tenth of a day's sugar.
- How much it hurts depends on the player's choices: roots, stomata, stem thickness, pruning, stored sugar. A plant fails from its own management, not from dice.
- Some events are opportunities: soaking rain, a storm toppling the rival that shaded you.
- In autumn the game warns when stores look too thin for winter, while there is still time to act. In the rainforest the same warning comes before the dry season.
- The rainforest has no frost. Its surprises follow the dry season: heat waves inside it, rains that come early or late, and storms and aphids at any time of year.

## 10. Progression: the game grows up with the plant
- **Early (seedling):** survival basics. Light, water, nitrogen, stomata, which buds to grow. Every leaf matters.
- **Middle (established):** basics fade as the plant stores reserves and buffers shocks. New layers open up:
  - **Mycorrhizal fungi as diplomacy and trade.** Fungi are the negotiating partners: sugar for nitrogen, phosphorus and water. Deals, terms, broken promises, rival plants courting the same fungus. The fungal network is the trade-route layer, linking you to other plants (allies, vassals, rivals) for exchange and for intelligence.
- **Late (mature):** reproduction and lineage.
  - **Sexual reproduction:** flowers, pollinators, seed. Mixes DNA with other plants to shuffle traits (new strategies, at the cost of uncertainty).
  - **Propagation as a fork:** you can choose to play on as one of your seeds, starting small again, while your original plant stays alive in the world. If the new seedling dies, you can return to the original.
  - **Asexual reproduction:** stem cuttings, rhizomes, runners, or any piece cut off from the main plant. Little DNA change, but the new plant starts more mature.

## 11. Interface (Franz, 2026-12-05)
- Same design language as Franz's other apps (Lalim's DESIGN_GUIDE.md): real buttons, a tooltip on every control (its name, what it does, its key), short plain labels, square corners, no hint text or key characters printed on panels. Explanations live in tooltips.
- Colours may differ from the shared ones where it makes sense (Franz, 2026-12-10): Phloem's UI may take warm botanical field-notebook tones to match the diorama, as named constants used the same way everywhere in the game.
- The game opens on the seed choice, then starts paused at the slowest speed. A fast start is the fastest way to lose a new player.
- The player always knows where their plant is: a ring and its name mark it, Home brings the view back.
- Two layers: Above (shoot, leaves, the plot) and Below (a cut-away of the soil with the roots). Roots are half of the plant's life.
- Your plant has no species name and no herb / shrub / tree label: what it becomes stays open.
- Autopilot plays the daily choices for a player who wants to watch, and explains each one in the log. Touching a control hands the plant back.

## 12. What already works (Franz's play, 2026-12-05)
Keep these when changing the game:
- The amount of micromanagement versus automation feels right.
- Weather events are a good addition.
- The stomata look after themselves (they close on their own under water stress), but the player can still close them by hand for a heat wave.
- The core loop works: growth versus sugar versus water. Players find out by playing that low nitrogen means focusing on roots.

## 13. Later systems (not in 0.0.1)
Frost stress, allometric stem buckling, broken branches and leaf wear, self-thinning, mycorrhizal broker networks, allelopathy, parasitic espionage, pest recruitment and mercenary ants, floral deception, nitrogen fixation, crop and coconut imperialism, more biomes (desert, alpine, wetland) and rainforest growth forms (lianas, creeping figs, epiphytes, carnivorous plants), Vegetable Garden beginner mode with a Gardener NPC, music system.
