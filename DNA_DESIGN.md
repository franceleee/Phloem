# Phloem: DNA design

Status: steps 1 to 4 of section 10 and the new values of step 5 built in 0.0.27 (2026-12-12, [Claude]); left of step 5: the two tests for each older value. Franz's answers are in section 11. Notes from building are in section 12.

## 1. The idea in one paragraph

A plant's DNA is a set of values. Each value fixes how the plant responds, by itself, to what happens around it: rain, drought, shade, a grazer, the rest season, a neighbour, a rich patch of soil. No value is simply good: each one pays off in some conditions and costs in others. The player sets the direction (the sliders, steering the roots); the values decide how the plant carries that out between the player's choices, where it overshoots and where it holds back. Over one life the way the values are expressed drifts with what the plant goes through, and over a lineage the DNA itself drifts toward whatever worked. So every small decision builds up.

Example (Franz): a plant with a high foraging reach grows its roots, runners and tendrils further and finds more. The cost: it spends a little ahead of its stores, so when the dry season comes it has eaten into the reserve it meant to keep.

## 2. Rules for every value

1. **A payoff and a cost.** Every value names the conditions where a high setting wins and the conditions where a low setting wins. If we cannot name both, it is not a value (it is a fixed species trait or a look).
2. **Plant words, not personality words.** Names say what the plant physically does ("foraging reach", "water caution", "reserve margin"), never "brave", "greedy" or "adventurous".
3. **Real biology.** Each value matches something real plants vary in (a reaction norm: how a trait responds to its surroundings). Numbers are believable rather than exactly balanced.
4. **The player steers, the values carry out.** A value never overrides a player setting. It shapes how the setting is carried out: how far, how fast, how much margin, how much overshoot.
5. **One place.** Every value lives in one table (section 8). Systems read it by name, never by position.

## 3. Three layers

| Layer | What it holds | Changes |
|---|---|---|
| Species | Fixed ways of living (section 5) and, for each value, a typical setting and a range. Keyed by the binomial, e.g. *Hura crepitans*. | Never in play |
| DNA | Where this one plant sits inside its species' range, value by value. | Only between generations (mixing, mutation) |
| Expression | What the DNA comes out as today: DNA value plus acclimation (section 6), inside the species range. | Slowly, over the plant's life |

A plant with no species (old saves, the current random seeds) is an unnamed wild plant whose ranges are the full ranges.

## 4. The values

Each value: what it does, what it reacts to, payoff, cost, what acclimates it. "Gene" names today's gene where one exists (it keeps its meaning).

### Roots and water
| Value | Does | Pays off | Costs | Acclimates with |
|---|---|---|---|---|
| Foraging reach (new) | How far roots, runners and tendrils push out, and how much the plant spends ahead of its stores to do it | Patchy soil, rich finds, meeting the fungus early | A dry season or cold snap finds the stores a little lower than the Reserve setting asked for | Steering the roots out; finds that paid off raise it, a rest started short lowers it |
| Root share (gene 7) | Share of new sugar sent below | Dry or poor soil | Slower to the light; shaded by faster neighbours | Long thirst or nitrogen shortage raise it; long shade lowers it |
| Water caution (gene 10) | How early the stomata close as the soil dries | Sudden droughts, heat waves | Long wet spells: closes too early and makes less sugar | Droughts survived raise it; long wet seasons lower it |

### Light and leaves
| Value | Does | Pays off | Costs | Acclimates with |
|---|---|---|---|---|
| Shade stretch (gene 6) | How much new shoots stretch in shade | A gap opens overhead | The gap closes: thin, weak stems that break in storms | Time spent shaded |
| Leaf power (gene 8) | Sugar per leaf area in full light | Open, sunny spots | Costs nitrogen and upkeep; a loss in shade | Light level (sun leaves vs shade leaves) |
| Leaf turnover (gene 9, leaf life) | Short-lived cheap leaves or long-lived costly ones | Changing light, grazers (cheap to lose) | Poor soil: every new leaf costs nitrogen | Grazing and nitrogen supply |

### Form
| Value | Does | Pays off | Costs | Acclimates with |
|---|---|---|---|---|
| Internode length (gene 0) | Height gained per new node | Racing for light | Weaker stem, more storm damage | Shade (with shade stretch) |
| Branching and leader (genes 4, 5) | Many side shoots or one leader | Bushy: holds ground, survives grazing; leader: wins height | Bushy: shades itself; leader: one broken top costs a lot | Losing the top (grazers, storms) wakes side buds |
| Wood density (gene 11) | Dense, strong wood or soft, quick wood | Storms, long life, rot | Slower and costlier growth, later flowering | Storm damage raises it |
| Leaf size, leaf angle, branch angle (genes 1, 2, 3) | Shape of the canopy | Size: more light per leaf; angles: less self-shading | Size: more water lost, more storm damage | None (fixed form) |

### Stores and timing
| Value | Does | Pays off | Costs | Acclimates with |
|---|---|---|---|---|
| Reserve margin (new) | How much extra the plant keeps back beyond what the coming rest needs, and how firmly it holds to the Reserve setting | Long droughts, hard winters, late frosts | Good years: grows slower than neighbours that spend it all | A rest that ran short raises it; rests ended with plenty left lower it |
| Flowering eagerness (new; today flowering age comes from genes 11 and 13) | How young and how readily it flowers, how many flowers per spare sugar | Short lives, open ground, many chances | A bad year: fruit dropped, stores run thin before the rest | A good season's spare sugar raises it a little; dropped fruit lowers it |
| Hardening speed (new; today's frost hardiness is a fixed rate) | How fast the plant toughens to cold or drought when it comes | Sudden cold snaps or dry spells | Hardened tissue grows slower; a false alarm costs growth | None (this sets how fast other values acclimate) |

### Defence and chemistry
| Value | Does | Pays off | Costs | Acclimates with |
|---|---|---|---|---|
| Ready defence (new) | Defence kept up all the time versus raised only after an attack | Grazers or aphids come often | Quiet years: sugar spent on nothing. Low: the first bite hurts before defence comes up | Attacks raise it; quiet seasons lower it |
| Toxin strength (new) | How strong the root toxins are per sugar spent | Crowded soil, small neighbours | Toxins leak into its own soil and slow its own fungus partner | Using the Toxin setting |
| Fungus terms (new) | How much sugar it offers its fungus per nitrogen | Poor soil, a rival courting the same fungus | Rich soil: paying for what the roots could take for free | Nitrogen shortage raises it |

### Seeds
| Value | Does | Pays off | Costs | Acclimates with |
|---|---|---|---|---|
| Seed number vs seed size (gene 13, fecundity) | Many small seeds or a few big ones | Many: open ground, far travel. Big: shade, poor soil, a strong start | Many: each seedling starts weak. Big: few chances | None (set by DNA) |

Look (gene 12, hue) is not a value: it has no payoff or cost. It stays a gene so lineages look related.

## 5. Ways of living (fixed per species)

These are choices, not values. The species sets them; mutation never changes them (a Hura never turns wind-dispersed). Each way is one row of data (distance, direction, sugar per seed, what the weather does), so adding a way means adding a row.

| Way | Choices |
|---|---|
| Pollination | Insects (coloured petals, warm dry days), wind (small plain flowers, no insects needed, less fruit set), self (no partner needed, less mixing) |
| Seed travel | Animals eat the fruit (far, scattered), heavy fruit drops (under the parent), wind (downwind, far, many small seeds), exploding pods (medium range, all round, dry days), water (downhill to damp ground), ants (short, into rich spots) |
| Runners | None, runners above ground, rhizomes below, corms or bulbs |
| Growth form | Tree, shrub, herb, palm, climber, epiphyte, fern (spores instead of flowers) |
| Flowering season | Any growing season, start of the wet season, after a dry spell, once in a lifetime (big and then dies) |

Examples from the species list: *Hura crepitans* exploding pods; *Mangifera indica* animals; *Bertholletia excelsa* heavy fruit (in the wild carried and buried by agoutis); *Cinchona officinalis* winged seeds on the wind; *Mauritia flexuosa* water; *Nephrolepis exaltata* runners and spores.

## 6. How choices build up in one life (acclimation)

- Each value has an acclimation, a small shift added to the DNA value. Expression = DNA value + acclimation, clamped inside the species range.
- The acclimation is capped (draft: plus or minus 15% of the value's range): a plant can harden, it cannot turn into a different plant.
- What moves it is listed per value ("acclimates with"). It moves slowly: a full shift takes years of the same conditions (Franz), and it fades slowly back toward zero when the conditions stop (draft: half of it gone in about two years).
- Player choices count. Steering the roots out again and again raises foraging reach; running the Reserve setting low through a hard rest that went fine lowers the reserve margin. So the plant's expression comes to reflect both its surroundings and how it was played.
- The DNA itself does not change in a life. That is real: plants harden and acclimate, they do not rewrite their genes.

## 7. How choices build up over generations

- **Seeds:** one copy of each gene (Franz; two copies as in real plants may come later). The child's DNA mixes the mother and a father of the same species (pollen from a plant within reach, by the pollination way). With no partner, a self-pollinating species uses its own pollen; others set no seed. Each value then gets a small mutation (draft: about 3% of its range), clamped to the species range. Ways of living never mutate.
- **Carried over from the mother:** a seed starts with a share of the mother's acclimation (draft: a quarter), fading over its first year. Real plants do this: a mother that went through drought makes seeds that cope better with drought.
- **Runners:** the same DNA as the parent, and the parent's acclimation in full at the moment it roots (it grew from the parent's own tissue). From then on it acclimates on its own.
- **Selection:** nothing extra. The offspring that live and reproduce pass their values on; the others do not. A lineage drifts toward what worked where it grew and under how it was played.
- **No hybrids:** pollen only from the same species.

## 8. How it is built (so it keeps building up)

- **One gene table** (src/sim/dna.rs): each entry has a stable id, a name, a group (section 4), a kind (range or choice), its range, its codon slot, the words for low and high, the payoff and cost in one line each, and what acclimates it. The Guide and the tooltips read the words from it.
- **Codon slots are append-only.** A new value takes the next free slot and is never moved or reused. A missing slot reads as the middle of its range, so a new value's range is chosen so that the middle is today's behaviour. Old saves keep loading and keep behaving as before.
- **Read by name.** Systems ask `plant.value(Gene::WaterCaution)` (the expression, with acclimation), never `dna.gene(10)`. Today's `gene(11)` and `gene(13)` reads move over in the first step.
- **Saved:** the acclimation per value, `#[serde(default)]` (zero for old saves).
- **Species table** (src/sim/species.rs, new): binomial, ways of living, and per value a typical setting and a range. One row per species, like a biome.
- **Two tests per value, required.** One scenario where a high setting does better than a low one, and one where it does worse. A value without both is not merged. This is what keeps every value a real trade-off as systems pile on.
- **A new system must say** which values it reads and which events it feeds into acclimation, in the gene table, so the table stays the one picture of the DNA.

## 9. What the player sees

Hidden (Franz): no bars, no numbers. As in the real world, the player comes to feel the values over the years from how the plant behaves.
- Seed screen: the tendencies, as now, in plant words.
- Behaviour shows it: the roots reach a little further than asked, the stores come out of the dry season a little lower, the stomata close a little earlier. The existing panels (stores, water, roots) already show these results.
- Log: rare lines that describe what the plant did, never the value ("Your roots went further than the soil strictly needed this year."), at most a few a year.
- Lineage: offspring are told apart by how they grow and fare, not by a readout.

## 10. Order of work

1. Gene table and read-by-name; move today's reads over. No change in play (tests prove it).
2. Acclimation layer with the first three values that have a clear payoff and cost: foraging reach, reserve margin, water caution.
3. Species table with the ways of living and five or six species, one per way.
4. Offspring: seeds and runners, using sections 5 and 7. Lineage ledger.
5. The remaining values one at a time, each with its two tests.

## 11. Decisions (Franz, 2026-12-11)

1. **One copy of each gene** to start; two copies may come later.
2. **First species:** *Hura crepitans*, *Mangifera indica*, *Bertholletia excelsa*, *Cinchona officinalis*, *Mauritia flexuosa*, *Nephrolepis exaltata*.
3. **Acclimation shows over years,** not within a season.
4. **Hidden:** no bars or numbers; the player feels the values over time from how the plant behaves (section 9).
5. Open: **VISION.md section 11** still says your plant has no species name, which contradicts species-bound play (decided 2026-12-10).

## 12. Notes from building (0.0.27)

- **Pollen from beyond the plot.** Section 7 says a plant with no partner sets no seed unless it takes its own pollen. On a small plot your plant usually has no partner of its species, so the father is the nearest grown plant of your line within about 15 m, else a wild plant of the species from beyond the plot (its typical values, give or take). Own-pollen species are their own father.
- **Your plant's species.** It is the species its DNA is closest to when it sprouts (Franz, 2026-12-11), saved with the plant. Older saves have none: they keep the full ranges and use the closest species for their ways of living.
- **The player's plant is still the procedural placeholder**, so a plant closest to the moriche palm or the Boston fern is drawn branching. A fern makes no flowers: it sheds spores (weak seeds) and makes runners.
- **Offspring are neighbours** simulated in summary, marked as your line; they do not acclimate. The carried acclimation (a quarter from the mother, all of it for a runner) is ready in `Acclim::carried` for when you can play on as one of them.
- **Foraging reach's cost** shows as upkeep of wide, thin roots and spending further into the stores; extra root mass was tried first but made the stores larger (more roots, a bigger sink), so it was dropped.
- **Values whose low end is not "less of today".** Toxin strength, hardening speed and ready defence add a cost that did not exist before (leaking toxins, slower hardened growth, defence held back until bitten). So that a missing value still behaves as before, that cost only applies on one side of the middle, and the other side is the cheaper, weaker choice. Each still has its two tests between a low and a high setting.
- **Middle.** A missing slot reads the neutral codon, 32 of 63 (`genes::MIDDLE`, about 0.508), not 0.5; every new value's effect is measured from it, so old plants behave exactly as before.
