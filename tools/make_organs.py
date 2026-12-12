"""Cut a kit of parts for each species from Franz's macro cards (Genus_species_macro.jpg in
workspace\flow assets 2k, or the folder PHLOEM_CARDS names): one leaf, turned so its base is at the
bottom and its tip at the top, and a strip of bark where the card shows one. Your plant is built
from these pieces in the game (src/game/organs.rs): the leaf repeats at every node, the bark wraps
the stems. Every species with a macro card gets a kit, so any plant can wear its own card.

  python -I tools/make_organs.py [--review DIR] [Genus_species ...]

Writes assets/organs/<Genus_species>_leaf.png (and _bark.png) and src/game/organ_cards.rs.
--review DIR also writes contact sheets of the picks and of the cut pieces, to check by eye.
[Claude]
"""
import os, sys, math
import numpy as np
import cv2
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CARDS = os.environ.get("PHLOEM_CARDS", os.path.join(ROOT, "workspace", "flow assets 2k"))
OUT = os.path.join(ROOT, "assets", "organs")
TABLE = os.path.join(ROOT, "src", "game", "organ_cards.rs")

# Leaf height in the PNG (pixels), and the white patch the paper edge is drawn from: a column on
# the right, kept apart from the leaf by clear gaps so neither bleeds into the other.
LEAF_H = 256
GAP, PATCH = 6, 8

# Cards with no leaf to cut (parasites without leaves, a sheet of mosses and lichens).
SKIP = {"Mixed_mosses_lichens", "Rafflesia_arnoldii", "Rhizanthes_lowii", "Sapria_himalayana", "Balanophora_fungosa", "Guzmania_lingulata"}

# Where the automatic pick goes wrong: the leaf's base (where the stalk joins) and tip, in pixels
# of the 2752 x 1536 card, and optionally its greatest half-width. "bark": a box (x0, y0, x1, y1)
# inside the bark or trunk panel, or None for no bark.
PICKS = {
    "Anthurium_crystallinum": dict(base=(488, 1272), tip=(552, 340), hw=330),
    "Alocasia_reginula": dict(base=(450, 910), tip=(650, 290), hw=250),
    "Amorphophallus_gigas": dict(base=(1910, 664), tip=(1920, 334), hw=320, whole=True),
    "Annona_muricata": dict(base=(1070, 650), tip=(915, 395), hw=55, bark=(2360, 600, 2480, 1000)),
    "Annona_reticulata": dict(base=(385, 960), tip=(282, 296), hw=80, bark=(2310, 500, 2520, 1080)),
    "Annona_squamosa": dict(base=(450, 790), tip=(750, 644), hw=60),
    "Asplenium_nidus": dict(base=(1270, 1140), tip=(600, 340), hw=200),
    "Bertholletia_excelsa": dict(base=(1395, 1105), tip=(1650, 915), hw=110, bark=(780, 540, 980, 1080)),
    "Calathea_orbifolia": dict(base=(940, 940), tip=(1100, 400), hw=250),
    "Cananga_odorata": dict(base=(930, 585), tip=(875, 395), hw=50, bark=(2360, 520, 2540, 1000)),
    "Cattleya_labiata": dict(base=(480, 695), tip=(675, 475), hw=50),
    "Cinchona_officinalis": dict(base=(390, 1040), tip=(635, 722), hw=105, bark=(2330, 520, 2510, 1040)),
    "Coffea_arabica": dict(base=(360, 1070), tip=(350, 290), hw=180, bark=(2385, 500, 2450, 1020)),
    "Couroupita_guianensis": dict(base=(910, 840), tip=(1135, 992), hw=70, bark=(260, 480, 420, 1040)),
    "Dracontomelon_dao": dict(bark=(1280, 480, 1450, 1060)),
    "Gardenia_taitensis": dict(base=(430, 540), tip=(450, 375), hw=60, bark=(2350, 880, 2450, 1120)),
    "Goeppertia_insignis": dict(base=(232, 978), tip=(416, 504), hw=220),
    "Hura_crepitans": dict(base=(1440, 650), tip=(1480, 455), hw=95, bark=(920, 520, 1060, 1080)),
    "Lecythis_pisonis": dict(bark=(260, 500, 460, 1040)),
    "Macaranga_gigantea": dict(bark=(2350, 540, 2490, 1020)),
    "Mangifera_indica": dict(base=(370, 910), tip=(595, 395), hw=70, bark=(2310, 540, 2530, 1060)),
    "Manihot_glaziovii": dict(bark=(2375, 540, 2465, 980)),
    "Mauritia_flexuosa": dict(card="Mauritia_flexuosa_hero.jpg", base=(1500, 1300), tip=(1500, 820), hw=360, bark=(2320, 860, 2510, 1280)),
    "Nepenthes_ampullaria": dict(base=(1690, 494), tip=(1840, 704), hw=45, bark=None),
    "Oncidium_varicosum": dict(base=(600, 980), tip=(822, 872), hw=30),
    "Spondias_mombin": dict(bark=(2320, 560, 2460, 1000)),
    "Tetracera_scandens": dict(base=(350, 1020), tip=(430, 390), hw=210, bark=(1110, 460, 1210, 1020)),
    "Warszewiczia_coccinea": dict(base=(1010, 640), tip=(1310, 456), hw=90, bark=(2380, 600, 2520, 1060)),
    "Hevea_brasiliensis": dict(bark=(2340, 960, 2460, 1140)),
    "Caladium_bicolor": dict(base=(440, 430), tip=(670, 665), hw=150, bark=None),
    "Vanilla_planifolia": dict(base=(1500, 465), tip=(1612, 712), hw=60, bark=None),
}


def disk(r):
    return cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * r + 1, 2 * r + 1))


def masks(a):
    """plant: anything coloured against the cream paper (not the dark lettering); green: leaves."""
    mx, mn = a.max(2), a.min(2)
    sat = (mx - mn) / (mx + 1e-6)
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    plant = ((g >= r * 0.97) & (sat > 0.12)) | (sat > 0.34) | (mx < 0.38)
    # Silvery or white veins and markings are cool; the paper and its shadows are warm.
    plant |= (g >= r * 1.01) & (b >= g * 0.90) & (mx > 0.5)
    # Drop shadows on the paper: warm brown, smooth (leaves and bark are textured).
    lum = a.mean(2)
    std = np.sqrt(np.maximum(cv2.blur(lum * lum, (9, 9)) - cv2.blur(lum, (9, 9)) ** 2, 0))
    hue = np.degrees(np.arctan2(np.sqrt(3) * (g - b), 2 * r - g - b)) % 360
    shadow = (g < r * 0.97) & (hue > 15) & (hue < 55) & (mx < 0.7) & (std < 0.03)
    plant &= ~shadow
    green = (g >= r * 0.92) & (g >= b * 1.02) & (sat > 0.16) & (mx > 0.10)
    return plant.astype(np.uint8), green.astype(np.uint8)


def components(m, min_area, h, w):
    n, lab, st, cen = cv2.connectedComponentsWithStats(m, 8)
    out = []
    for i in range(1, n):
        x, y, bw, bh, area = st[i]
        if area < min_area or x <= 2 or y <= 2 or x + bw >= w - 2 or y + bh >= h - 2:
            continue
        if bw > 0.45 * w or bh > 0.8 * h:
            continue
        comp = (lab[y:y + bh, x:x + bw] == i).astype(np.uint8)
        cs, _ = cv2.findContours(comp, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
        c = max(cs, key=cv2.contourArea)
        sol = area / max(cv2.contourArea(cv2.convexHull(c)), 1)
        out.append(dict(i=i, box=(int(x), int(y), int(bw), int(bh)), area=int(area), sol=float(sol), cen=cen[i]))
    return out, lab


def auto_leaf(a, plant, green):
    h, w = green.shape
    g = cv2.morphologyEx(green, cv2.MORPH_CLOSE, disk(5))
    o = cv2.morphologyEx(g, cv2.MORPH_OPEN, disk(11))
    cands, lab = components(o, 12000, h, w)
    cands = [c for c in cands if c["box"][1] > h * 0.08]
    if not cands:
        return None
    best = max(cands, key=lambda c: c["area"] * c["sol"] ** 3)
    comp = (lab == best["i"]).astype(np.uint8)
    # The base: where the stalk leaves the blade (the lowest place something joins it).
    ring = cv2.dilate(comp, disk(14)) & (1 - cv2.dilate(comp, disk(3)))
    att = ring & cv2.morphologyEx(plant, cv2.MORPH_CLOSE, disk(3)) & (1 - cv2.dilate(o & (1 - comp), disk(6)))
    n, alab, ast, acen = cv2.connectedComponentsWithStats(att, 8)
    joins = [acen[i] for i in range(1, n) if 30 < ast[i, cv2.CC_STAT_AREA] < 4000]
    ys, xs = np.nonzero(comp)
    if joins:
        base = max(joins, key=lambda p: p[1])
    else:
        k = ys >= ys.max() - 3
        base = np.array([xs[k].mean(), ys.max()])
    base = np.asarray(base, dtype=np.float64)
    # The tip: the far end of the blade along the line from the base through its middle.
    mid = np.array([xs.mean(), ys.mean()])
    d = mid - base
    d /= max(np.linalg.norm(d), 1e-6)
    proj = (np.stack([xs, ys], 1) - base) @ d
    tip = base + d * proj.max()
    return dict(base=base, tip=tip, comp=comp, others=o & (1 - comp), auto=True)


def fill_veins(leaf):
    """Pale veins and flecks read as paper: close thin gaps and fill small enclosed holes, but keep
    real holes (a monstera's windows) open."""
    closed = cv2.morphologyEx(leaf, cv2.MORPH_CLOSE, disk(6))
    area = int(closed.sum())
    inv = (1 - closed).astype(np.uint8)
    n, lab, st, _ = cv2.connectedComponentsWithStats(inv, 4)
    h, w = leaf.shape
    for i in range(1, n):
        x, y, bw, bh, a = st[i]
        if x > 0 and y > 0 and x + bw < w and y + bh < h and a < area * 0.006:
            closed[lab == i] = 1
    return closed


def cut_leaf(a, plant, pick):
    """Watershed from the leaf's own interior against the paper and every other piece, so a leaf
    touching its neighbours on a spray comes away on its own. Returns the leaf upright: RGB, alpha,
    and the base's place in it."""
    h, w = plant.shape
    base, tip = np.asarray(pick["base"], float), np.asarray(pick["tip"], float)
    L = float(np.linalg.norm(tip - base))
    d = (tip - base) / L
    nrm = np.array([-d[1], d[0]])
    yy, xx = np.mgrid[0:h, 0:w]
    rel = np.stack([xx - base[0], yy - base[1]], -1)
    t = rel @ d / L
    s = np.abs(rel @ nrm)
    hw = pick.get("hw") or L * 0.6
    near = (t > -0.4) & (t < 1.15) & (s < hw * 1.3)
    plant_c = cv2.morphologyEx(plant, cv2.MORPH_CLOSE, disk(3))
    markers = np.zeros((h, w), np.int32)
    markers[cv2.erode(1 - plant_c, disk(3)) > 0] = 1
    if "comp" in pick:
        markers[cv2.erode(pick["comp"], disk(8)) > 0] = 2
        markers[(cv2.erode(pick["others"], disk(8)) > 0)] = 3
    else:
        core = (t > 0.15) & (t < 0.85) & (s < max(4, hw * 0.25))
        markers[core & (plant_c > 0)] = 2
    markers[(plant_c > 0) & ~near & (markers == 0)] = 3
    img = (a * 255).astype(np.uint8)[..., ::-1].copy()
    if pick.get("whole"):
        # A compound leaf: every leaflet inside its outline, though they do not touch.
        leaf = ((plant_c > 0) & (t > -0.05) & (t < 1.05) & (s < hw)).astype(np.uint8)
    else:
        cv2.watershed(img, markers)
        leaf = ((markers == 2) & (plant_c > 0)).astype(np.uint8)
    leaf = cv2.morphologyEx(leaf, cv2.MORPH_OPEN, disk(3))
    leaf = fill_veins(leaf)
    # Keep the piece joined to the spine only.
    n, lab, st, _ = cv2.connectedComponentsWithStats(leaf, 8)
    if n > 2 and not pick.get("whole"):
        keep = 1 + int(np.argmax(st[1:, cv2.CC_STAT_AREA]))
        leaf = (lab == keep).astype(np.uint8)
    # Turn it upright about the base.
    ang = math.degrees(math.atan2(d[0], -d[1]))
    M = cv2.getRotationMatrix2D((float(base[0]), float(base[1])), ang, 1.0)
    rgb = cv2.warpAffine((a * 255).astype(np.uint8), M, (w, h), flags=cv2.INTER_CUBIC, borderMode=cv2.BORDER_REPLICATE)
    al = cv2.warpAffine(leaf * 255, M, (w, h), flags=cv2.INTER_LINEAR)
    ys, xs = np.nonzero(al > 127)
    if len(xs) < 500:
        return None
    bx, by = float(base[0]), float(base[1])
    half = max(bx - xs.min(), xs.max() - bx) + 6
    top, bot = ys.min() - 6, ys.max() + 6
    x0, x1 = int(round(bx - half)), int(round(bx + half))
    crop_rgb = np.zeros((bot - top, x1 - x0, 3), np.uint8)
    crop_al = np.zeros((bot - top, x1 - x0), np.uint8)
    sx0, sx1 = max(x0, 0), min(x1, w)
    sy0, sy1 = max(top, 0), min(bot, h)
    crop_rgb[sy0 - top:sy1 - top, sx0 - x0:sx1 - x0] = rgb[sy0:sy1, sx0:sx1]
    crop_al[sy0 - top:sy1 - top, sx0 - x0:sx1 - x0] = al[sy0:sy1, sx0:sx1]
    # The leaf's real length along the midrib: from the base to its topmost point (a picked tip
    # may sit a little past the leaf).
    # A picked base below the leaf moves up to the leaf's lowest point.
    by = min(by, float(ys.max()))
    L = by - ys.min()
    return dict(rgb=crop_rgb, alpha=crop_al, base_y=by - top, L=L, half=half)


def leaf_png(cut):
    """The leaf scaled to LEAF_H tall, a soft 1 px de-fringed edge, and the white patch column on the right."""
    hgt, wid = cut["alpha"].shape
    k = LEAF_H / hgt
    W = max(8, int(round(wid * k)))
    rgb = cv2.resize(cut["rgb"], (W, LEAF_H), interpolation=cv2.INTER_AREA)
    al = cv2.resize(cut["alpha"], (W, LEAF_H), interpolation=cv2.INTER_AREA)
    al = cv2.GaussianBlur(al, (3, 3), 0)
    # Decontaminate edge RGB so bilinear filtering never samples cream-paper halo at leaf margins.
    solid = (al >= 220).astype(np.uint8)
    solid = cv2.erode(solid, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (3, 3)))
    if solid.any():
        _, labels = cv2.distanceTransformWithLabels((1 - solid).astype(np.uint8), cv2.DIST_L2, 3, labelType=cv2.DIST_LABEL_PIXEL)
        ys, xs = np.nonzero(solid)
        fringe = (al > 0) & (solid == 0)
        idx = np.clip(labels[fringe] - 1, 0, len(ys) - 1)
        rgb[fringe] = rgb[ys[idx], xs[idx]]
    out = np.zeros((LEAF_H, W + 2 * GAP + PATCH, 4), np.uint8)
    out[:, :W, :3] = rgb
    out[:, :W, 3] = al
    out[:, W + GAP:W + GAP + PATCH] = 255
    return out, W, k


def outline(alpha, cut, k, W):
    """The leaf's outer edge as (s, t): s across (-1 left rim .. 1 right rim of the leaf area),
    t along the midrib (0 base, 1 tip)."""
    m = (alpha > 127).astype(np.uint8)
    cs, _ = cv2.findContours(m, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
    c = max(cs, key=cv2.contourArea)
    eps = 0.004 * cv2.arcLength(c, True)
    p = cv2.approxPolyDP(c, eps, True)[:, 0, :].astype(float)
    while len(p) > 36:
        eps *= 1.3
        p = cv2.approxPolyDP(c, eps, True)[:, 0, :].astype(float)
    by, L = cut["base_y"] * k, cut["L"] * k
    return [((x + 0.5) / (W / 2) - 1.0, (by - (y + 0.5)) / L) for x, y in p]


def auto_bark(a, plant, green):
    h, w = green.shape
    mx = a.max(2)
    m = ((mx > 0.12) & (mx < 0.66) & (green == 0) & (plant > 0)).astype(np.uint8)
    m = cv2.morphologyEx(m, cv2.MORPH_CLOSE, disk(6))
    m = cv2.morphologyEx(m, cv2.MORPH_OPEN, disk(16))
    cands, lab = components(m, 40000, h, w)
    cands = [c for c in cands if c["box"][3] > 1.25 * c["box"][2] and c["box"][3] > 0.3 * h and c["sol"] > 0.75]
    if not cands:
        return None
    c = max(cands, key=lambda c: c["area"] * c["sol"])
    x, y, bw, bh = c["box"]
    comp = lab == c["i"]
    for shrink in (0.25, 0.3, 0.35, 0.4):
        x0, x1 = int(x + bw * shrink), int(x + bw * (1 - shrink))
        y0, y1 = int(y + bh * 0.12), int(y + bh * 0.62)
        if comp[y0:y1, x0:x1].mean() > 0.97 and x1 - x0 > 60:
            return (x0, y0, x1, y1)
    return None


def bark_png(a, box):
    """A strip of bark, 128 x 128, stacked over its own mirror image so it repeats without a seam."""
    x0, y0, x1, y1 = box
    strip = (a[y0:y1, x0:x1] * 255).astype(np.uint8)
    strip = cv2.resize(strip, (128, 128), interpolation=cv2.INTER_AREA)
    tile = np.concatenate([strip, strip[::-1]], 0)
    out = np.full((256, 128, 4), 255, np.uint8)
    out[..., :3] = tile
    return out


def mean_rgb(rgb, alpha):
    m = alpha > 127
    return [float(v) for v in (rgb[m].astype(np.float64).mean(0) / 255)]


def main():
    args = sys.argv[1:]
    review = None
    if "--review" in args:
        i = args.index("--review")
        review = args[i + 1]
        del args[i:i + 2]
        os.makedirs(review, exist_ok=True)
    os.makedirs(OUT, exist_ok=True)
    names = sorted(set(
        [f[:-len("_macro.jpg")] for f in os.listdir(CARDS) if f.endswith("_macro.jpg")]
        + [sp for sp, cfg in PICKS.items() if "card" in cfg and os.path.exists(os.path.join(CARDS, cfg["card"]))]
    ))
    names = [n for n in names if n not in SKIP and (not args or n in args)]
    rows, picks_th, leaves_th = [], [], []
    for sp in names:
        over = PICKS.get(sp, {})
        card_file = over.get("card", sp + "_macro.jpg")
        im = Image.open(os.path.join(CARDS, card_file)).convert("RGB")
        a = np.asarray(im, dtype=np.float32) / 255
        plant, green = masks(a)
        pick = dict(over) if "base" in over else auto_leaf(a, plant, green)
        bark = over["bark"] if "bark" in over else auto_bark(a, plant, green)
        cut = cut_leaf(a, plant, pick) if pick else None
        if review:
            t = im.copy()
            d = ImageDraw.Draw(t)
            if pick:
                (bx, by), (tx, ty) = pick["base"], pick["tip"]
                d.line([bx, by, tx, ty], fill=(255, 0, 0), width=6)
                d.ellipse([bx - 18, by - 18, bx + 18, by + 18], fill=(255, 0, 0))
                d.ellipse([tx - 18, ty - 18, tx + 18, ty + 18], fill=(0, 0, 255))
            if bark:
                d.rectangle(bark, outline=(160, 0, 255), width=8)
            t = t.resize((688, 384))
            ImageDraw.Draw(t).text((8, 8), sp + (" (auto)" if pick and pick.get("auto") else ""), fill=(200, 0, 0))
            picks_th.append(t)
        if not cut:
            print(f"{sp}: no leaf")
            continue
        png, W, k = leaf_png(cut)
        Image.fromarray(png, "RGBA").save(os.path.join(OUT, sp + "_leaf.png"), optimize=True)
        hgt = png.shape[0]
        by = cut["base_y"] * k
        L = cut["L"] * k
        area = float((png[..., 3] > 127).sum()) / (L * L)
        row = dict(sp=sp, area=area, t0=(by - hgt) / L, t1=by / L, half=(W / 2) / L, u=W / png.shape[1],
                   patch=(W + GAP + PATCH / 2) / png.shape[1], mean=mean_rgb(png[..., :3], png[..., 3]),
                   outline=outline(png[..., 3], cut, k, W), bark=None, bark_mean=None)
        if bark:
            bp = bark_png(a, bark)
            Image.fromarray(bp, "RGBA").save(os.path.join(OUT, sp + "_bark.png"), optimize=True)
            row["bark"] = True
            row["bark_mean"] = mean_rgb(bp[..., :3], bp[..., 3])
        rows.append(row)
        if review:
            th = Image.new("RGB", (256, 300), (250, 246, 236))
            lp = Image.fromarray(png, "RGBA")
            lp.thumbnail((200, 256))
            th.paste(lp, (0, 0), lp)
            if bark:
                bt = Image.fromarray(bp[..., :3]).resize((48, 96))
                th.paste(bt, (206, 0))
            ImageDraw.Draw(th).text((4, 284), sp, fill=(120, 0, 0))
            leaves_th.append(th)
    write_table(rows)
    if review:
        for s in range(0, len(picks_th), 12):
            sheet = Image.new("RGB", (688 * 3, 384 * 4), (255, 255, 255))
            for i, t in enumerate(picks_th[s:s + 12]):
                sheet.paste(t, ((i % 3) * 688, (i // 3) * 384))
            sheet.save(os.path.join(review, f"picks_{s // 12}.jpg"), quality=85)
        cols = 8
        sheet = Image.new("RGB", (256 * cols, 300 * ((len(leaves_th) + cols - 1) // cols)), (255, 255, 255))
        for i, t in enumerate(leaves_th):
            sheet.paste(t, ((i % cols) * 256, (i // cols) * 300))
        sheet.save(os.path.join(review, "leaves.jpg"), quality=88)
    print(f"{len(rows)} kits")


def write_table(rows):
    f = lambda v: f"{v:.4f}"
    lines = [
        "//! Generated by tools/make_organs.py from Franz's macro cards; do not edit by hand.",
        "//! One kit per species, keyed by its binomial: an upright leaf (and a strip of bark where",
        "//! the card has one). See src/game/organs.rs.",
        "",
        "use super::organs::OrganCard;",
        "",
        "pub const KITS: &[OrganCard] = &[",
    ]
    for r in rows:
        bark = f'Some(include_bytes!("../../assets/organs/{r["sp"]}_bark.png"))' if r["bark"] else "None"
        bm = r["bark_mean"] or [0.5, 0.4, 0.3]
        ol = ", ".join(f"[{f(s)}, {f(t)}]" for s, t in r["outline"])
        lines.append(
            f'    OrganCard {{ binomial: "{r["sp"].replace("_", " ")}", leaf: include_bytes!("../../assets/organs/{r["sp"]}_leaf.png"), '
            f'blade: [{f(r["t0"])}, {f(r["t1"])}], area: {f(r["area"])}, half: {f(r["half"])}, leaf_u: {f(r["u"])}, patch_u: {f(r["patch"])}, '
            f'leaf_mean: [{", ".join(f(v) for v in r["mean"])}], bark: {bark}, bark_mean: [{", ".join(f(v) for v in bm)}], '
            f'outline: &[{ol}] }},'
        )
    lines.append("];")
    with open(TABLE, "w", newline="\n") as fh:
        fh.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
