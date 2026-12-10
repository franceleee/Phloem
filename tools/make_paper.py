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
CARDS = os.path.join(ROOT, "workspace", "flow assets 2k")
OUT = os.path.join(ROOT, "assets", "paper")
TABLE = os.path.join(ROOT, "src", "game", "paper_cards.rs")
CELL = 512

# (name in the game, a piece of the card's file name, growth form: tree, palm, shrub, herb,
#  how many plants stand on the card)
SPECIES = [
    ("rubber tree", "Rubber_tree_life_stages", "tree", 4),
    ("Brazil nut", "Brazil_nut_life_stages_specimen", "tree", 4),
    ("cannonball tree", "Cannonball_tree_life_stages_75028d3b", "tree", 5),
    ("mango", "Mango_plant_life", "tree", 4),
    ("hog plum", "Spondias_mombin_life", "tree", 4),
    ("giant mahang", "Macaranga_gigantea_plant_life", "tree", 4),  # pole stage: see USE
    ("jequitiba-rosa", "Cariniana_legalis_specimen_stages", "tree", 5),
    ("walking palm", "Walking_palm_life_stages_79e08e66_2K.jpg", "palm", 5),
    ("acai palm", "_palm_life_stages_card_37575b4d_2K.jpg", "palm", 5),
    ("coffee", "Coffee_plant_life", "shrub", 5),
    ("giant taro", "Giant_taro_life", "herb", 5),
    ("monkey pot", "Monkey_pot_tree_life", "tree", 5),
    ("Ceara rubber", "Manihot_glaziovii_life_stages_card", "tree", 5),
    ("Licuala palm", "Licuala_grandis_life_stages", "palm", 5),
    ("royal palm", "Royal_palm_life_stages_specimen", "palm", 5),
    ("moriche palm", "Moriche_palm_life_stages", "palm", 5),
    ("quina", "Cinchona_officinalis_life_cycle", "shrub", 5),
    ("Alocasia amazonica", "Alocasia_amazonica_life-cycle_chart", "herb", 5),
    ("Caladium", "Caladium_bicolor_life-cycle_chart", "herb", 5),
    ("Calathea", "Calathea_makoyana_life-cycle_chart", "herb", 5),
    ("Philodendron gloriosum", "Philodendron_gloriosum_life_cycl", "herb", 5),
    ("Anthurium regale", "Anthurium_regale_life_stages", "herb", 5),
    ("urn bromeliad", "Aechmea_fasciata_life_cycle_chart", "herb", 5),
    ("giant arum", "Giant_arum_life_stages", "herb", 5),
    # Understory: small plants for the forest floor (props), never neighbours of the simulation.
    ("pitcher plant", "Pitcher_plant_life_stages", "understory", 5),
    ("Nepenthes ampullaria", "Nepenthes_ampullaria_life_stages", "understory", 5),
    ("moon orchid", "Phalaenopsis_amabilis_life_stage", "understory", 5),
    ("sundew", "Drosera_adelae_life_stages", "understory", 5),
    ("tree fern", "Fern_life_cycle_chart_93c1ceb2", "understory", 5),
    ("scarlet star", "Botanical_life-cycle_chart_of_Gu", "understory", 5),
    ("flaming sword", "Botanical_life-cycle_chart_of_Vr", "understory", 5),
    ("vanilla", "Vanilla_orchid_life_stages", "understory", 5),
]


# Stages to use instead of the last four, where one does not cut cleanly (the giant mahang's
# pole stage has a near-white stem that reads as paper, so its sapling stands in for it).
USE = {"giant mahang": [0, 1, 1, 3], "moon orchid": [0, 1, 2, 2]}


def card(piece):
    for n in sorted(os.listdir(CARDS)):
        if piece in n:
            return Image.open(os.path.join(CARDS, n)).convert("RGB")
    sys.exit(f"card not found: {piece}")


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
    for k, (name, piece, form, expect) in enumerate(SPECIES):
        im = card(piece)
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
        fname = f"{len(rows):02}.png"
        strip.save(os.path.join(OUT, fname), optimize=True)
        rows.append((name, form, fname, fills))
        if found != expect:
            print(f"WARNING {name}: expected {expect} plants on the card, found {found}")
        print(f"{name:16} {found} stages found, kept 4:", " ".join(f"{w:.2f}x{h:.2f}" for w, h in fills))
    with open(TABLE, "w", newline="\r\n") as f:
        f.write("//! Generated by tools/make_paper.py from Franz's life-stage cards; do not edit by hand.\n")
        f.write("//! Each species: its name, growth form, the strip of four stage cut-outs (seedling, sapling,\n")
        f.write("//! juvenile, mature), and per stage the share of its square cell the cut-out fills (w, h).\n\n")
        f.write("use super::paper::{PaperCard, PaperForm};\n\n")
        f.write("pub const CARDS: &[PaperCard] = &[\n")
        for name, form, fname, fills in rows:
            fl = ", ".join(f"({w:.3f}, {h:.3f})" for w, h in fills)
            f.write(f'    PaperCard {{ name: "{name}", form: PaperForm::{form.capitalize()}, strip: include_bytes!("../../assets/paper/{fname}"), fill: [{fl}] }},\n')
        f.write("];\n")
    print("wrote", TABLE)


if __name__ == "__main__":
    main()
