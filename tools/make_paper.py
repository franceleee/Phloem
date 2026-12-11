"""Cut Franz's life-stage cards (workspace\\flow assets 2k) into paper plant cards for the
shoebox-diorama look. Each card shows one species growing left to right; the last four stages
(seedling, sapling, juvenile, mature) are cut out on the cream paper, kept in full colour with a
soft alpha edge, and laid side by side in one 2048 x 512 strip per species (assets/paper/).
Also writes src/game/paper_cards.rs: the species list and how much of its cell each cut-out fills.

  python -I tools/make_paper.py
[Claude]
"""
import os, sys
import numpy as np
from PIL import Image, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# The cards: workspace\flow assets 2k, named Genus_species_kind.jpg (kind: life, hero, macro, habit;
# more of one kind: _p2, _p3). PHLOEM_CARDS points elsewhere (Franz's own Phloem folder).
CARDS = os.environ.get("PHLOEM_CARDS", os.path.join(ROOT, "workspace", "flow assets 2k"))
OUT = os.path.join(ROOT, "assets", "paper")
TABLE = os.path.join(ROOT, "src", "game", "paper_cards.rs")
FLORA = os.path.join(ROOT, "src", "sim", "flora.rs")
CELL = 512

# (binomial, common name, growth form: tree, palm, shrub, herb, understory, life-stage card:
#  "life" or "life_p2", how many plants stand on it). Understory plants are scenery on the forest
#  floor, never neighbours of the simulation.
SPECIES = [
    ("Hevea_brasiliensis", "rubber tree", "tree", "life", 4),
    ("Bertholletia_excelsa", "Brazil nut", "tree", "life", 4),
    ("Couroupita_guianensis", "cannonball tree", "tree", "life", 5),
    ("Mangifera_indica", "mango", "tree", "life", 4),
    ("Spondias_mombin", "hog plum", "tree", "life", 4),
    ("Macaranga_gigantea", "giant mahang", "tree", "life", 4),
    ("Cariniana_legalis", "jequitiba-rosa", "tree", "life", 5),
    ("Lecythis_pisonis", "monkey pot", "tree", "life", 5),
    ("Manihot_glaziovii", "Ceara rubber", "tree", "life", 5),
    ("Hura_crepitans", "sandbox tree", "tree", "life", 5),
    ("Anacardium_occidentale", "cashew", "tree", "life", 5),
    ("Annona_muricata", "soursop", "tree", "life", 5),
    ("Annona_squamosa", "sugar apple", "tree", "life", 5),
    ("Annona_reticulata", "custard apple", "tree", "life", 5),
    ("Cananga_odorata", "ylang-ylang", "tree", "life", 5),
    ("Socratea_exorrhiza", "walking palm", "palm", "life", 5),
    ("Euterpe_oleracea", "acai palm", "palm", "life", 5),
    ("Licuala_grandis", "ruffled fan palm", "palm", "life", 5),
    ("Roystonea_regia", "royal palm", "palm", "life", 5),
    ("Mauritia_flexuosa", "moriche palm", "palm", "life", 5),
    ("Coffea_arabica", "coffee", "shrub", "life", 5),
    ("Cinchona_officinalis", "quina", "shrub", "life", 5),
    ("Gardenia_taitensis", "tiare", "shrub", "life", 5),
    ("Warszewiczia_coccinea", "wild poinsettia", "shrub", "life", 5),
    ("Alocasia_macrorrhizos", "giant taro", "herb", "life", 5),
    ("Alocasia_amazonica", "Amazonian elephant ear", "herb", "life", 5),
    ("Alocasia_zebrina", "zebra alocasia", "herb", "life", 5),
    ("Alocasia_cuprea", "mirror plant", "herb", "life", 5),
    ("Alocasia_reginula", "black velvet", "herb", "life", 5),
    ("Alocasia_baginda", "dragon scale", "herb", "life", 5),
    ("Alocasia_sanderiana", "kris plant", "herb", "life", 5),
    ("Caladium_bicolor", "caladium", "herb", "life", 5),
    ("Calathea_makoyana", "peacock plant", "herb", "life", 5),
    ("Calathea_orbifolia", "round-leaf calathea", "herb", "life", 5),
    ("Calathea_zebrina", "zebra plant", "herb", "life", 5),
    ("Goeppertia_insignis", "rattlesnake plant", "herb", "life", 5),
    ("Maranta_leuconeura", "prayer plant", "herb", "life", 5),
    ("Monstera_deliciosa", "monstera", "herb", "life", 5),
    ("Philodendron_gloriosum", "velvet philodendron", "herb", "life", 5),
    ("Philodendron_verrucosum", "warty philodendron", "herb", "life", 5),
    ("Anthurium_regale", "royal anthurium", "herb", "life", 5),
    ("Aechmea_fasciata", "urn plant", "herb", "life", 5),
    ("Amorphophallus_titanum", "titan arum", "herb", "life", 5),
    ("Amorphophallus_gigas", "giant arum", "herb", "life", 5),
    ("Nepenthes_bicalcarata", "fanged pitcher plant", "understory", "life", 5),
    ("Nepenthes_ampullaria", "flask pitcher plant", "understory", "life", 5),
    ("Phalaenopsis_amabilis", "moon orchid", "understory", "life", 5),
    ("Cattleya_labiata", "crimson cattleya", "understory", "life", 5),
    ("Vanda_coerulea", "blue vanda", "understory", "life", 5),
    ("Oncidium_varicosum", "dancing lady orchid", "understory", "life", 5),
    ("Paphiopedilum_sanderianum", "slipper orchid", "understory", "life", 5),
    ("Vanilla_planifolia", "vanilla", "understory", "life", 5),
    ("Drosera_adelae", "lance-leaved sundew", "understory", "life", 5),
    ("Drosera_burmannii", "tropical sundew", "understory", "life", 5),
    ("Pteris_ensiformis", "sword brake fern", "understory", "life", 5),
    ("Nephrolepis_exaltata", "Boston fern", "understory", "life", 5),
    ("Asplenium_nidus", "bird's nest fern", "understory", "life", 5),
    ("Adiantum_tenerum", "maidenhair fern", "understory", "life", 5),
    ("Guzmania_lingulata", "scarlet star", "understory", "life", 5),
    ("Vriesea_splendens", "flaming sword", "understory", "life", 5),
    ("Neoregelia_carolinae", "blushing bromeliad", "understory", "life", 5),
    ("Tillandsia_cyanea", "pink quill", "understory", "life", 5),
    ("Rafflesia_arnoldii", "corpse lily", "understory", "life_p2", 5),
    ("Rhizanthes_lowii", "Rhizanthes", "understory", "life", 5),
]
# Left out until the card is reshot: Dracontomelon_dao (lettering over the juvenile and mature stages); Anthurium_crystallinum (stages broken into pieces, two plants in one cell); Platycerium_bifurcatum (stage captions sit inside the cut-outs); Sapria_himalayana (bud and open flower side by side in one stage); Balanophora_fungosa (no plant in the first stage).
# No life-stage card that cuts: Alocasia_zebrina, Maranta_leuconeura, Guzmania_lingulata, Tillandsia_cyanea
# (the stages run together). Lianas wait for a climbing growth form.


# Stages to use instead of the last four, where one does not cut cleanly (the giant mahang's
# pole stage has a near-white stem that reads as paper, so its sapling stands in for it).
# Index into the last four plants found. A first stage that is only seeds or soil, a stage with a
# caption, or a faded stage is replaced by its neighbour.
USE = {
    "Macaranga_gigantea": [0, 1, 1, 3],
    "Phalaenopsis_amabilis": [0, 1, 2, 2],
    "Aechmea_fasciata": [1, 1, 2, 2],
    "Anthurium_regale": [1, 1, 2, 3],
    "Alocasia_reginula": [1, 1, 2, 3],
    "Amorphophallus_titanum": [1, 1, 2, 3],
    "Calathea_makoyana": [0, 1, 2, 2],
    "Calathea_orbifolia": [1, 1, 2, 3],
    "Cananga_odorata": [1, 1, 2, 3],
    "Drosera_adelae": [0, 1, 1, 3],
    "Euterpe_oleracea": [0, 1, 1, 3],
}


def card(binomial, kind):
    path = os.path.join(CARDS, f"{binomial}_{kind}.jpg")
    if not os.path.exists(path):
        sys.exit(f"card not found: {path}")
    return Image.open(path).convert("RGB")


def mask_of(a):
    """The plant (and its little mound of bark and moss) against the cream paper and its soft
    shadows: anything saturated, or dark."""
    mx, mn = a.max(axis=2), a.min(axis=2)
    sat = (mx - mn) / (mx + 1e-6)
    r, g = a[..., 0], a[..., 1]
    # Green leaves (even pale ones); strongly coloured bark, fruit and flowers; dark wood. The
    # paper, its fibres and its darker vignette are warm and only mildly saturated.
    return ((g >= r * 0.97) & (sat > 0.12)) | (sat > 0.34) | (mx < 0.38)


def sat_of(a):
    mx, mn = a.max(axis=2), a.min(axis=2)
    return (mx - mn) / (mx + 1e-6)


def runs(occ, gap, min_len):
    """Index ranges where occ is true, joined across gaps shorter than `gap`."""
    out, start, last = [], None, None
    for i, v in enumerate(occ):
        if v:
            if start is None:
                start = i
            elif i - last > gap:
                out.append((start, last + 1))
                start = i
            last = i
    if start is not None:
        out.append((start, last + 1))
    return [r for r in out if r[1] - r[0] >= min_len]


def stages(im, expect):
    a = np.asarray(im, dtype=np.float32) / 255
    h, w = a.shape[:2]
    m = mask_of(a)
    # Plants stand apart left to right; find them in a band every plant crosses (below the title,
    # above the labels), then take each one's full height.
    band = m[int(h * 0.4) : int(h * 0.8)]
    # Plants stand apart left to right. Where a crown nearly touches its neighbour, look harder:
    # smaller gaps, and a column must hold more plant to count.
    for gap, thr in ((0.012, 6), (0.004, 6), (0.002, 25), (0.001, 60)):
        col_runs = runs(band.sum(axis=0) > thr, gap=int(w * gap), min_len=int(w * 0.03))
        if len(col_runs) >= expect:
            break
    found = []
    for c0, c1 in col_runs:
        rows = m[:, c0:c1].sum(axis=1) > 2
        blocks = runs(rows, gap=int(h * 0.012), min_len=int(h * 0.01))
        # Join pieces of one plant (a thin stem leaves gaps) as long as the next piece starts above
        # the label line; the labels sit near the bottom of the card.
        # Text (titles, labels) is dark grey: hardly any of its pixels are coloured. Plant pieces are.
        sat_ok = sat_of(a[:, c0:c1]) > 0.2
        def plant_like(b):
            mm = m[b[0] : b[1], c0:c1]
            return (sat_ok[b[0] : b[1]] & mm).sum() > 0.45 * max(1, mm.sum())
        blocks = [b for b in blocks if plant_like(b)]
        merged = []
        for b in blocks:
            if merged and b[0] - merged[-1][1] < h * 0.06 and b[0] < h * 0.84:
                merged[-1] = (merged[-1][0], b[1])
            else:
                merged.append(b)
        merged = [b for b in merged if b[1] - b[0] >= h * 0.04]
        if not merged:
            continue
        r0, r1 = max(merged, key=lambda b: b[1] - b[0])
        found.append((c0, r0, c1, r1))
    return found


def cut(im, box):
    c0, r0, c1, r1 = box
    pad = 6
    top = max(0, r0 - pad)
    crop = im.crop((max(0, c0 - pad), top, c1 + pad, r1 + pad))
    a = np.asarray(crop, dtype=np.float32) / 255
    mm = mask_of(a)
    # Title lettering just above a tall plant: dark grey and colourless, in the card's top band.
    title_rows = max(0, int(im.size[1] * 0.22) - top)
    if title_rows > 0:
        # Keep only green or strongly coloured pixels there; lettering is neither.
        s = sat_of(a)
        plant = ((a[..., 1] >= a[..., 0] * 0.97) & (s > 0.12)) | (s > 0.45)
        mm[:title_rows] &= plant[:title_rows]
        # Thin strokes of lettering vanish under an opening; leaves and twigs survive it.
        band = Image.fromarray((mm[:title_rows] * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(7)).filter(ImageFilter.MaxFilter(7))
        mm[:title_rows] &= np.asarray(band) > 127
    m = Image.fromarray((mm * 255).astype(np.uint8))
    m = m.filter(ImageFilter.MedianFilter(5)).filter(ImageFilter.MaxFilter(7)).filter(ImageFilter.MinFilter(7)).filter(ImageFilter.GaussianBlur(1.0))
    rgba = crop.convert("RGBA")
    rgba.putalpha(m)
    bb = m.point(lambda v: 255 if v > 60 else 0).getbbox()
    return rgba.crop(bb) if bb else rgba


def main():
    os.makedirs(OUT, exist_ok=True)
    rows = []
    for k, (name, common, form, kind, expect) in enumerate(SPECIES):
        im = card(name, kind)
        boxes = stages(im, expect)
        if len(boxes) < 4:
            print(f"SKIPPED {name}: found {len(boxes)} plants on the card, need 4")
            continue
        found = len(boxes)
        boxes = boxes[-4:]
        if name in USE:
            boxes = [boxes[i] for i in USE[name]]
        strip = Image.new("RGBA", (CELL * 4, CELL), (0, 0, 0, 0))
        fills = []
        for s, box in enumerate(boxes):
            c = cut(im, box)
            sc = min((CELL - 8) / c.size[0], (CELL - 4) / c.size[1])
            c = c.resize((max(1, int(c.size[0] * sc)), max(1, int(c.size[1] * sc))), Image.LANCZOS)
            # Standing on the cell's bottom edge, centred.
            strip.alpha_composite(c, (s * CELL + (CELL - c.size[0]) // 2, CELL - c.size[1]))
            fills.append((c.size[0] / CELL, c.size[1] / CELL))
        fname = f"{name}.png"
        # A 256-colour palette (alpha kept) looks the same on these painted cut-outs at a quarter of
        # the size: the strips are built into the game.
        strip.quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.FLOYDSTEINBERG).save(os.path.join(OUT, fname), optimize=True)
        rows.append((name, common, form, fname, fills))
        if found != expect:
            print(f"WARNING {name}: expected {expect} plants on the card, found {found}")
        print(f"{name:28} {found} stages found, kept 4:", " ".join(f"{w:.2f}x{h:.2f}" for w, h in fills))
    # Strips of species no longer in the table go.
    keep = {r[3] for r in rows}
    for n in os.listdir(OUT):
        if n.endswith(".png") and n not in keep:
            os.remove(os.path.join(OUT, n))
    with open(TABLE, "w", newline="\r\n") as f:
        f.write("//! Generated by tools/make_paper.py from Franz's life-stage cards; do not edit by hand.\n")
        f.write("//! One strip per species in src/sim/flora.rs (same order): four stage cut-outs (seedling,\n")
        f.write("//! sapling, juvenile, mature), and per stage the share of its square cell the cut-out fills (w, h).\n\n")
        f.write("use super::paper::PaperCard;\n\n")
        f.write("pub const CARDS: &[PaperCard] = &[\n")
        for name, common, form, fname, fills in rows:
            fl = ", ".join(f"({w:.3f}, {h:.3f})" for w, h in fills)
            f.write(f'    PaperCard {{ strip: include_bytes!("../../assets/paper/{fname}"), fill: [{fl}] }},\n')
        f.write("];\n")
    with open(FLORA, "w", newline="\r\n") as f:
        f.write("//! Generated by tools/make_paper.py from Franz's life-stage cards; do not edit by hand.\n")
        f.write("//! The real species the game can draw, by binomial: their common name and growth form.\n")
        f.write("//! src/game/paper_cards.rs holds their paper cut-outs in the same order.\n\n")
        f.write("#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n")
        f.write("pub enum FloraForm {\n    Tree,\n    Palm,\n    Shrub,\n    Herb,\n    /// Scenery on the forest floor, never a neighbour of the simulation.\n    Understory,\n}\n\n")
        f.write("pub struct Flora {\n    /// The species' only identifier, e.g. \"Hura crepitans\".\n    pub binomial: &'static str,\n    pub common: &'static str,\n    pub form: FloraForm,\n}\n\n")
        f.write("pub const FLORA: &[Flora] = &[\n")
        for name, common, form, fname, fills in rows:
            f.write(f'    Flora {{ binomial: "{name.replace("_", " ")}", common: "{common}", form: FloraForm::{form.capitalize()} }},\n')
        f.write("];\n")
    print("wrote", FLORA)
    print("wrote", TABLE)


if __name__ == "__main__":
    main()
