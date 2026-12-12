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
# Single-plant cards of a species' mature plant (Franz, 2026-12-12): genus_species_hero.png is the
# plain plant, genus_species_habit.png the same plant flowering and fruiting (with labels and inset
# sketches, which are left out). PHLOEM_NEW_CARDS points elsewhere.
NEW_CARDS = os.environ.get("PHLOEM_NEW_CARDS", os.path.join(ROOT, "workspace", "new flow assets"))
PLAIN_OUT = os.path.join(OUT, "plain")
CELL = 512

# (binomial, common name, growth form: tree, palm, shrub, herb, understory, life-stage card:
#  "life" or "life_p2", how many plants stand on it). Understory plants are scenery on the forest
#  floor, never neighbours of the simulation.
# Species kept in the table (saved games refer to cards by position) but no longer given to
# plants. Franz, 2026-12-12: the coffee plant is too garish; understory species will replace it.
RETIRED = ["Coffea arabica"]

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


def main_plant(path):
    """The one plant on a single-plant card, cut out: the biggest group of plant pixels (labels,
    titles and inset sketches of flowers or seeds stand apart from it and are left out)."""
    im = Image.open(path).convert("RGB")
    a = np.asarray(im, dtype=np.float32) / 255
    m = mask_of(a)
    h, w = m.shape
    n = 256
    small = np.asarray(Image.fromarray((m * 255).astype(np.uint8)).resize((n, n), Image.BOX)) > 40
    small = np.asarray(Image.fromarray((small * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(3))) > 127
    label = np.zeros((n, n), dtype=np.int32)
    sizes = [0]
    for y0 in range(n):
        for x0 in range(n):
            if not small[y0, x0] or label[y0, x0]:
                continue
            k = len(sizes)
            label[y0, x0] = k
            stack, size = [(y0, x0)], 0
            while stack:
                y, x = stack.pop()
                size += 1
                for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    yy, xx = y + dy, x + dx
                    if 0 <= yy < n and 0 <= xx < n and small[yy, xx] and not label[yy, xx]:
                        label[yy, xx] = k
                        stack.append((yy, xx))
            sizes.append(size)
    if len(sizes) < 2:
        sys.exit(f"no plant found on {path}")
    best = int(np.argmax(sizes))
    keep_small = Image.fromarray(((label == best) * 255).astype(np.uint8)).resize((w, h), Image.NEAREST)
    keep = m & (np.asarray(keep_small) > 127)
    # A name label under the plant may touch its mound: rows at the bottom that are mostly grey
    # lettering (hardly any coloured pixels) are cut off, up to the mound.
    sat = sat_of(a)
    rows_with = np.where(keep.any(axis=1))[0]
    for r in rows_with[::-1]:
        row = keep[r]
        if (row & (sat > 0.2)).sum() >= 0.3 * row.sum():
            break
        keep[r] = False
    mm = Image.fromarray((keep * 255).astype(np.uint8))
    mm = mm.filter(ImageFilter.MedianFilter(5)).filter(ImageFilter.MaxFilter(7)).filter(ImageFilter.MinFilter(7)).filter(ImageFilter.GaussianBlur(1.0))
    rgba = im.convert("RGBA")
    rgba.putalpha(mm)
    # The whole card with the plant cut out, and the plant's box on it: a hero and its habit are
    # drawn at the same size and place, so both are cut with one box (see mature_pass).
    return rgba, mm.point(lambda v: 255 if v > 60 else 0).getbbox()


def place_in_cell(strip, s, c):
    """Fit a cut-out into stage cell s, standing on the cell's bottom edge, centred, with its
    cardboard edge (as the life-stage cut-outs)."""
    sc = min((CELL - 14) / c.size[0], (CELL - 8) / c.size[1])
    c = c.resize((max(1, int(c.size[0] * sc)), max(1, int(c.size[1] * sc))), Image.LANCZOS)
    c = add_cardboard_edge(c)
    strip.paste(Image.new("RGBA", (CELL, CELL), (0, 0, 0, 0)), (s * CELL, 0))
    strip.alpha_composite(c, (s * CELL + (CELL - c.size[0]) // 2, CELL - c.size[1]))


def save_strip(strip, path):
    strip.quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.FLOYDSTEINBERG).save(path, optimize=True)


def mature_pass(rows):
    """Where a species has a hero card, its mature stage becomes the hero (the plain strip, in
    assets/paper/plain) and, with a habit card, the habit plant (the painted strip). The mature
    stage's fill and blocks are planned on both outlines together, so either strip fits them."""
    os.makedirs(PLAIN_OUT, exist_ok=True)
    out = []
    for name, common, form, fname, fills, stage_blocks in rows:
        low = name.lower()
        hero = os.path.join(NEW_CARDS, f"{low}_hero.png")
        habit = os.path.join(NEW_CARDS, f"{low}_habit.png")
        plain_path = os.path.join(PLAIN_OUT, fname)
        if not os.path.exists(hero):
            if os.path.exists(plain_path):
                os.remove(plain_path)
            out.append((name, common, form, fname, fills, stage_blocks, None))
            continue
        strip = Image.open(os.path.join(OUT, fname)).convert("RGBA")
        plain = strip.copy()
        hero_im, box = main_plant(hero)
        habit_im = None
        if os.path.exists(habit):
            habit_im, hbox = main_plant(habit)
            if habit_im.size == hero_im.size:
                # One box for both, so the plant keeps its size and place when it flowers.
                box = (min(box[0], hbox[0]), min(box[1], hbox[1]), max(box[2], hbox[2]), max(box[3], hbox[3]))
            else:
                print(f"WARNING {name}: hero and habit cards differ in size; cut separately")
        place_in_cell(plain, 3, hero_im.crop(box))
        if habit_im is not None:
            place_in_cell(strip, 3, habit_im.crop(box if habit_im.size == hero_im.size else hbox))
            save_strip(strip, os.path.join(OUT, fname))
        save_strip(plain, plain_path)
        fills, stage_blocks = list(fills), list(stage_blocks)
        a = np.maximum(np.asarray(strip.crop((3 * CELL, 0, 4 * CELL, CELL)).getchannel("A")), np.asarray(plain.crop((3 * CELL, 0, 4 * CELL, CELL)).getchannel("A")))
        ys, xs = np.where(a >= 128)
        fills[3] = ((int(xs.max()) - int(xs.min()) + 1) / CELL, (int(ys.max()) - int(ys.min()) + 1) / CELL)
        stage_blocks[3] = plan_blocks(a, form, 3)
        print(f"{name:28} mature stage: hero{' and habit' if os.path.exists(habit) else ''}")
        out.append((name, common, form, fname, fills, stage_blocks, f"plain/{fname}"))
    return out


def add_cardboard_edge(im, px=3):
    """Add a 2-3 px die-cut kraft/cream cardboard rim around the cut-out with a subtle
    top-left bevel highlight and bottom-right shadow edge."""
    w, h = im.size
    canvas = Image.new("RGBA", (w + px * 2, h + px), (0, 0, 0, 0))
    canvas.paste(im, (px, px))
    arr = np.asarray(canvas, dtype=np.float32)
    alpha = arr[..., 3]
    # Softened mask for smooth directional bevel normals on the cut edge.
    outer_img = canvas.getchannel("A").filter(ImageFilter.MaxFilter(px * 2 + 1))
    outer = np.asarray(outer_img, dtype=np.float32)
    blur = np.asarray(outer_img.filter(ImageFilter.GaussianBlur(1.5)), dtype=np.float32)
    gy, gx = np.gradient(blur)
    # Top-left sun direction (-0.7, -0.7): positive dot = lit edge, negative = shadow edge.
    bevel = np.clip((-gx - gy) / 40.0, -1.0, 1.0)
    base_rgb = np.array([212.0, 198.0, 170.0], dtype=np.float32)
    lit_rgb = np.array([235.0, 226.0, 204.0], dtype=np.float32)
    shd_rgb = np.array([170.0, 152.0, 124.0], dtype=np.float32)
    t = bevel[..., None]
    edge_rgb = np.where(t >= 0, base_rgb + t * (lit_rgb - base_rgb), base_rgb + (-t) * (shd_rgb - base_rgb))
    # Blend the printed plant over the cardboard backing so the 1px transition reads as a crisp cut.
    plant_a = np.clip(alpha / 255.0, 0.0, 1.0)[..., None]
    out_rgb = edge_rgb * (1.0 - plant_a) + arr[..., :3] * plant_a
    out_a = np.maximum(alpha, outer)
    out = np.dstack([np.clip(out_rgb, 0, 255), np.clip(out_a, 0, 255)]).astype(np.uint8)
    return Image.fromarray(out, "RGBA")


def out_box(c0, r0, c1, r1, cell=CELL):
    return (c0 / cell - 0.5, 1.0 - r1 / cell, c1 / cell - 0.5, 1.0 - r0 / cell)


def clamp_box(c0, r0, c1, r1, bounds):
    bc0, br0, bc1, br1 = bounds
    return (max(bc0, int(c0)), max(br0, int(r0)), min(bc1, int(c1)), min(br1, int(r1)))


def find_split_cols(mask, c0, c1, r0, r1, n):
    """Find n-1 column split points near equal thirds/halves, nudged toward local mass valleys."""
    w = c1 - c0
    if w < 24 or n <= 1:
        return []
    col_mass = mask[r0:r1, c0:c1].sum(axis=0).astype(np.float32)
    splits = []
    for k in range(1, n):
        target = int(w * k / n)
        lo = max(4, target - max(4, w // 10))
        hi = min(w - 4, target + max(4, w // 10))
        if hi <= lo:
            splits.append(c0 + target)
        else:
            best = lo + int(np.argmin(col_mass[lo:hi]))
            splits.append(c0 + best)
    return splits


def plan_blocks(alpha, form, stage):
    """Analyse the cut-out's silhouette in a 512x512 cell and return a shape-guided list of
    modular blocks: (rect(x0,y0,x1,y1), pivot(px,py), z_layer, role(0=base,1=canopy), order)."""
    mask = alpha >= 128
    ys, xs = np.where(mask)
    if len(xs) == 0:
        return [((-0.5, 0.0, 0.5, 1.0), (0.0, 0.0), 0.0, 0, 0)]
    c0, c1 = int(xs.min()), int(xs.max()) + 1
    r0, r1 = int(ys.min()), int(ys.max()) + 1
    bounds = (c0, r0, c1, r1)
    w, h = c1 - c0, r1 - r0
    cx = (c0 + c1) * 0.5 / CELL - 0.5
    y_bot = 1.0 - r1 / CELL
    pad = 8  # slight seam overlap so swaying blocks never reveal hairline gaps

    blocks = []
    if form in ("herb", "understory"):
        # Broad-leaved herbs (e.g. Alocasia): 1-2 blocks as seedlings, 2-3 petiole/leaf blocks later.
        n = 1 if (stage == 0 and w < h * 0.65) else (3 if w > h * 0.72 and stage >= 2 else 2)
        splits = find_split_cols(mask, c0, c1, r0, r1, n)
        edges = [c0] + splits + [c1]
        z_layers = [0.0, -0.025, 0.03]
        for i in range(len(edges) - 1):
            bc0, br0, bc1, br1 = clamp_box(edges[i] - pad, r0, edges[i + 1] + pad, r1, bounds)
            if bc1 - bc0 < 4 or br1 - br0 < 4:
                continue
            rect = out_box(bc0, br0, bc1, br1)
            # Petioles bend from near the shared root/base centre.
            piv = (cx, y_bot + 0.03)
            blocks.append((rect, piv, z_layers[i % len(z_layers)], 0 if i == 0 else 1, i))
    elif form == "palm":
        # Trunk block + 2-3 frond-fan blocks pivoted at the crownshaft neck.
        row_w = []
        for r in range(r0, r1):
            row_xs = np.where(mask[r, c0:c1])[0]
            row_w.append(int(row_xs.max() - row_xs.min()) if len(row_xs) else 0)
        row_w = np.array(row_w, dtype=np.float32)
        trunk_r = r0 + int(h * 0.42)
        if h > 40 and len(row_w) > 10:
            bot_w = max(8.0, float(np.median(row_w[int(len(row_w) * 0.65) :])))
            wide = np.where(row_w[: int(len(row_w) * 0.7)] > bot_w * 1.75)[0]
            if len(wide):
                trunk_r = r0 + int(wide.max()) + 4
        trunk_r = max(r0 + 8, min(r1 - 8, trunk_r))
        # Trunk
        tbox = clamp_box(c0, trunk_r - pad, c1, r1, bounds)
        blocks.append((out_box(*tbox), (cx, y_bot), 0.0, 0, 0))
        # Fronds
        n_fronds = 2 if stage == 0 else 3
        splits = find_split_cols(mask, c0, c1, r0, trunk_r, n_fronds)
        edges = [c0] + splits + [c1]
        y_neck = 1.0 - trunk_r / CELL
        z_layers = [-0.03, 0.04, -0.01]
        for i in range(len(edges) - 1):
            fc0, fr0, fc1, fr1 = clamp_box(edges[i] - pad, r0, edges[i + 1] + pad, trunk_r + pad, bounds)
            if fc1 - fc0 < 4 or fr1 - fr0 < 4:
                continue
            blocks.append((out_box(fc0, fr0, fc1, fr1), (cx, y_neck), z_layers[i % len(z_layers)], 1, i + 1))
    else:
        # Trees & shrubs: stage 0 = 1-2 leaf blocks; stage 1 = stem + 2 twig blocks;
        # stage 2 = trunk + 3 branch blocks; stage 3 = trunk + 4 layered canopy blocks.
        if stage == 0:
            n = 2 if w > h * 0.7 else 1
            splits = find_split_cols(mask, c0, c1, r0, r1, n)
            edges = [c0] + splits + [c1]
            for i in range(len(edges) - 1):
                bc0, br0, bc1, br1 = clamp_box(edges[i] - pad, r0, edges[i + 1] + pad, r1, bounds)
                blocks.append((out_box(bc0, br0, bc1, br1), (cx, y_bot), 0.015 * i, i, i))
        else:
            trunk_r = r0 + int(h * (0.58 if stage == 1 else 0.54))
            tbox = clamp_box(c0, trunk_r - pad, c1, r1, bounds)
            blocks.append((out_box(*tbox), (cx, y_bot), 0.0, 0, 0))
            y_fork = 1.0 - trunk_r / CELL
            if stage == 1:
                splits = find_split_cols(mask, c0, c1, r0, trunk_r, 2)
                edges = [c0] + splits + [c1]
                for i in range(len(edges) - 1):
                    bc0, br0, bc1, br1 = clamp_box(edges[i] - pad, r0, edges[i + 1] + pad, trunk_r + pad, bounds)
                    blocks.append((out_box(bc0, br0, bc1, br1), (cx, y_fork), -0.02 if i == 0 else 0.03, 1, i + 1))
            elif stage == 2:
                mid_r = r0 + int((trunk_r - r0) * 0.45)
                splits = find_split_cols(mask, c0, c1, mid_r, trunk_r, 2)
                edges = [c0] + splits + [c1]
                for i in range(len(edges) - 1):
                    bc0, br0, bc1, br1 = clamp_box(edges[i] - pad, mid_r - pad, edges[i + 1] + pad, trunk_r + pad, bounds)
                    blocks.append((out_box(bc0, br0, bc1, br1), (cx, y_fork), -0.025 if i == 0 else 0.025, 1, i + 1))
                top_box = clamp_box(c0, r0, c1, mid_r + pad, bounds)
                blocks.append((out_box(*top_box), (cx, 1.0 - mid_r / CELL), 0.04, 1, 3))
            else:
                # Mature: lower-left, lower-right, upper-left, upper-right canopy sections.
                mid_r = r0 + int((trunk_r - r0) * 0.5)
                z_grid = [(-0.04, 0.035), (-0.015, 0.055)]
                order = 1
                for row_i, (ra, rb) in enumerate([(mid_r - pad, trunk_r + pad), (r0, mid_r + pad)]):
                    splits = find_split_cols(mask, c0, c1, max(r0, ra), min(r1, rb), 2)
                    edges = [c0] + splits + [c1]
                    py = y_fork if row_i == 0 else (1.0 - mid_r / CELL)
                    for col_i in range(len(edges) - 1):
                        bc0, br0, bc1, br1 = clamp_box(edges[col_i] - pad, ra, edges[col_i + 1] + pad, rb, bounds)
                        if bc1 - bc0 < 4 or br1 - br0 < 4:
                            continue
                        rect = out_box(bc0, br0, bc1, br1)
                        px = (rect[0] + rect[2]) * 0.35 + cx * 0.65
                        blocks.append((rect, (px, py), z_grid[row_i][col_i % 2], 1, order))
                        order += 1

    if not blocks:
        blocks = [(out_box(c0, r0, c1, r1), (cx, y_bot), 0.0, 0, 0)]
    return blocks


def main():
    # --mature: only put the hero and habit cards into the strips already made (no life cards needed).
    mature_only = "--mature" in sys.argv
    blocks_only = "--blocks-only" in sys.argv or mature_only
    os.makedirs(OUT, exist_ok=True)
    rows = []
    for k, (name, common, form, kind, expect) in enumerate(SPECIES):
        fname = f"{name}.png"
        out_png = os.path.join(OUT, fname)
        if blocks_only:
            if not os.path.exists(out_png):
                continue
            strip = Image.open(out_png).convert("RGBA")
            fills = []
            stage_blocks = []
            for s in range(4):
                cell = strip.crop((s * CELL, 0, (s + 1) * CELL, CELL))
                alpha = np.asarray(cell.getchannel("A"))
                ys, xs = np.where(alpha >= 128)
                if len(xs):
                    fills.append(((int(xs.max()) - int(xs.min()) + 1) / CELL, (int(ys.max()) - int(ys.min()) + 1) / CELL))
                else:
                    fills.append((0.5, 0.5))
                stage_blocks.append(plan_blocks(alpha, form, s))
            rows.append((name, common, form, fname, fills, stage_blocks))
            continue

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
        stage_blocks = []
        for s, box in enumerate(boxes):
            c = cut(im, box)
            sc = min((CELL - 14) / c.size[0], (CELL - 8) / c.size[1])
            c = c.resize((max(1, int(c.size[0] * sc)), max(1, int(c.size[1] * sc))), Image.LANCZOS)
            c = add_cardboard_edge(c)
            # Standing on the cell's bottom edge, centred.
            strip.alpha_composite(c, (s * CELL + (CELL - c.size[0]) // 2, CELL - c.size[1]))
            fills.append((c.size[0] / CELL, c.size[1] / CELL))
            cell = strip.crop((s * CELL, 0, (s + 1) * CELL, CELL))
            stage_blocks.append(plan_blocks(np.asarray(cell.getchannel("A")), form, s))
        # A 256-colour palette (alpha kept) looks the same on these painted cut-outs at a quarter of
        # the size: the strips are built into the game.
        strip.quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.FLOYDSTEINBERG).save(out_png, optimize=True)
        rows.append((name, common, form, fname, fills, stage_blocks))
        if found != expect:
            print(f"WARNING {name}: expected {expect} plants on the card, found {found}")
        print(f"{name:28} {found} stages found, kept 4:", " ".join(f"{w:.2f}x{h:.2f}" for w, h in fills))
    if not blocks_only:
        # Strips of species no longer in the table go.
        keep = {r[3] for r in rows}
        for n in os.listdir(OUT):
            if n.endswith(".png") and n not in keep:
                os.remove(os.path.join(OUT, n))
    rows = mature_pass(rows)
    with open(TABLE, "w", newline="\r\n") as f:
        f.write("//! Generated by tools/make_paper.py from Franz's life-stage cards; do not edit by hand.\n")
        f.write("//! One strip per species in src/sim/flora.rs (same order): four stage cut-outs (seedling,\n")
        f.write("//! sapling, juvenile, mature), their cell fill (w, h), and shape-guided modular blocks.\n\n")
        f.write("use super::paper::{PaperBlock, PaperCard};\n\n")
        f.write("pub const CARDS: &[PaperCard] = &[\n")
        for name, common, form, fname, fills, stage_blocks, plain in rows:
            fl = ", ".join(f"({w:.3f}, {h:.3f})" for w, h in fills)
            bl_strs = []
            for sb in stage_blocks:
                items = ", ".join(
                    f"PaperBlock {{ rect: [{r[0]:.3f}, {r[1]:.3f}, {r[2]:.3f}, {r[3]:.3f}], pivot: [{p[0]:.3f}, {p[1]:.3f}], z: {z:.3f}, role: {role}, order: {ord_} }}"
                    for (r, p, z, role, ord_) in sb
                )
                bl_strs.append(f"&[{items}]")
            pl = f'Some(include_bytes!("../../assets/paper/{plain}"))' if plain else "None"
            f.write(f'    PaperCard {{ strip: include_bytes!("../../assets/paper/{fname}"), plain: {pl}, fill: [{fl}], blocks: [{", ".join(bl_strs)}] }},\n')
        f.write("];\n")
    if not blocks_only:
        with open(FLORA, "w", newline="\r\n") as f:
            f.write("//! Generated by tools/make_paper.py from Franz's life-stage cards; do not edit by hand.\n")
            f.write("//! The real species the game can draw, by binomial: their common name and growth form.\n")
            f.write("//! src/game/paper_cards.rs holds their paper cut-outs in the same order.\n\n")
            f.write("#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n")
            f.write("pub enum FloraForm {\n    Tree,\n    Palm,\n    Shrub,\n    Herb,\n    /// Scenery on the forest floor, never a neighbour of the simulation.\n    Understory,\n}\n\n")
            f.write("pub struct Flora {\n    /// The species' only identifier, e.g. \"Hura crepitans\".\n    pub binomial: &'static str,\n    pub common: &'static str,\n    pub form: FloraForm,\n}\n\n")
            f.write("pub const FLORA: &[Flora] = &[\n")
            for name, common, form, fname, fills, _, _ in rows:
                f.write(f'    Flora {{ binomial: "{name.replace("_", " ")}", common: "{common}", form: FloraForm::{form.capitalize()} }},\n')
            f.write("];\n\n")
            f.write("/// Species kept in the table (saved games refer to it by position) but no longer given to plants.\n")
            f.write("pub const RETIRED: &[&str] = &[" + ", ".join(f'"{n}"' for n in RETIRED) + "];\n\n")
            f.write("/// Whether a species of the table is retired.\n")
            f.write("pub fn retired(i: usize) -> bool {\n    FLORA.get(i).is_some_and(|f| RETIRED.contains(&f.binomial))\n}\n")
        print("wrote", FLORA)
    print("wrote", TABLE)


if __name__ == "__main__":
    main()
