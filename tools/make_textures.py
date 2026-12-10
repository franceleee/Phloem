"""Make Phloem's painted textures from Franz's Flow botanical cards (workspace\flow-cards,
git-ignored). Writes seamless, grey (tint-ready) PNGs to assets/textures/, which the game embeds.

  python -I tools/make_textures.py

Bark, moss and lichen: one panel each from the 2K cards (workspace\flow assets 2k), made seamless by
crossfading each edge into the opposite one.
Crown: paper leaves cut out of card crowns (by colour: green-ish, not the cream paper or brown
twigs) and laid down in many overlapping layers with soft drop shadows, wrapping at the edges,
like the cards' paper-cut collages. Both are turned to grey so the game's season and health
colours tint them. [Claude]
"""
import os, random, sys
import numpy as np
from PIL import Image, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CARDS = os.path.join(ROOT, "workspace", "flow-cards")
CARDS_2K = os.path.join(ROOT, "workspace", "flow assets 2k")
OUT = os.path.join(ROOT, "assets", "textures")


def card(prefix, contains="", folder=CARDS):
    for n in sorted(os.listdir(folder)):
        if n.startswith(prefix) and contains in n:
            return Image.open(os.path.join(folder, n)).convert("RGB")
    sys.exit(f"card not found: {prefix} {contains}")


def panel(prefix, contains, box, size, mean, spread, name):
    """A seamless grey texture from one panel of a 2K card (box measured on a 2576-wide preview)."""
    im = crop_display(card(prefix, contains, CARDS_2K), box).resize(size, Image.LANCZOS)
    a = np.asarray(im, dtype=np.float32) / 255
    save(to_grey(seamless(a), mean, spread), name)


def crop_display(im, box, display_width=2576):
    """Crop with a box measured on a 2576-wide preview of the card."""
    w = im.size[0] / display_width
    return im.crop(tuple(int(v * w) for v in box))


def seamless(a, overlap=0.2):
    """Crossfade each edge strip into the opposite edge, so the image wraps without a seam."""
    def axis(a, ax):
        n = a.shape[ax]
        o = int(n * overlap)
        body = np.take(a, range(0, n - o), axis=ax).copy()
        head = np.take(a, range(0, o), axis=ax)
        tail = np.take(a, range(n - o, n), axis=ax)
        t = np.linspace(0, 1, o)
        t = t.reshape([-1 if i == ax else 1 for i in range(a.ndim)])
        blended = head * t + tail * (1 - t)
        idx = [slice(None)] * a.ndim
        idx[ax] = slice(0, o)
        body[tuple(idx)] = blended
        return body
    return axis(axis(a, 0), 1)


def to_grey(a, mean, spread):
    """Luminance, rescaled to a given mean and spread (0..1), as RGB so the game reads it as colour."""
    lum = a[..., 0] * 0.3 + a[..., 1] * 0.59 + a[..., 2] * 0.11
    lum = (lum - lum.mean()) / (lum.std() + 1e-6)
    g = np.clip(mean + lum * spread, 0, 1)
    return np.repeat(g[..., None], 3, axis=2)


def save(a, name):
    os.makedirs(OUT, exist_ok=True)
    Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8), "RGB").save(os.path.join(OUT, name), optimize=True)
    print("wrote", name, a.shape[1], "x", a.shape[0])


def bark():
    # The Brazil nut card's deeply furrowed bark (2K).
    panel("Brazil_nut_specimen_card_caf8", "", (735, 495, 915, 1090), (600, 1680), 0.86, 0.15, "bark.png")


def moss_and_lichen():
    # Feather moss mat and the script-marked crustose lichen from the lichens and mosses cards (2K).
    panel("Rainforest_lichens_and_mosses", "c85bc44b", (2140, 580, 2330, 990), (600, 1280), 0.86, 0.15, "moss.png")
    panel("Rainforest_lichens_and_mosses", "c85bc44b", (200, 450, 430, 950), (600, 1280), 0.86, 0.15, "lichen.png")
    # A soft mossy grain for the ground: the cushion moss mat, low contrast, so the floor's own
    # colours (season, moisture, litter, the map views' colours are kept plain) stay in charge.
    panel("Rainforest_lichens_and_mosses", "2d225671", (2095, 570, 2395, 970), (768, 1024), 0.93, 0.08, "floor.png")


def paper_floor():
    """Richer moss-and-litter collage for the paper-diorama floor: seamless moss mat layered with
    subtle cut-paper leaves and soft drop shadows, tinted warm-neutral so the ground's season and
    moisture colours stay in charge."""
    random.seed(11)
    size = 768
    # Base: cushion moss panel, richer contrast than the classic floor grain.
    im = crop_display(card("Rainforest_lichens_and_mosses", "2d225671", CARDS_2K), (2095, 570, 2395, 970)).resize((size, size), Image.LANCZOS)
    base_rgb = seamless(np.asarray(im, dtype=np.float32) / 255)
    base_grey = to_grey(base_rgb, 0.88, 0.12)
    # Give a subtle warm paper-collage tint (keeps greens and dry browns natural).
    warm = base_grey * np.array([1.02, 1.00, 0.94], dtype=np.float32)
    tile = Image.fromarray((np.clip(warm, 0, 1) * 255).astype(np.uint8), "RGB").resize((size, size), Image.LANCZOS).convert("RGBA")
    canvas = Image.new("RGBA", (size * 3, size * 3))
    for dx in (0, size, 2 * size):
        for dy in (0, size, 2 * size):
            canvas.paste(tile, (dx, dy))

    # Gather small leaf silhouettes from the 2K specimen cards for scattered paper litter.
    leaf_srcs = [
        ("Cariniana_legalis_specimen_card", (1120, 340, 1530, 750)),
        ("Cashew_specimen_card", (800, 535, 1210, 1100)),
        ("Brazil_nut_specimen_card_caf8", (1010, 390, 1575, 1200)),
        ("Annona_reticulata_specimen_card", (95, 265, 545, 960)),
    ]
    sprigs = []
    for prefix, box in leaf_srcs:
        src = cutout(crop_display(card(prefix, "", CARDS_2K), box))
        bb = src.getchannel("A").point(lambda v: 255 if v > 40 else 0).getbbox()
        src = src.crop(bb)
        # Convert to warm neutral greyscale with subtle paper grain so it blends with wet & dry ground.
        rgb = np.asarray(src.convert("RGB"), dtype=np.float32) / 255
        al = np.asarray(src.getchannel("A"), dtype=np.float32) / 255
        lum = rgb[..., 0] * 0.3 + rgb[..., 1] * 0.59 + rgb[..., 2] * 0.11
        on = al > 0.5
        lum = (lum - lum[on].mean()) / (lum[on].std() + 1e-6)
        g = np.clip(0.84 + lum * 0.14, 0, 1)
        out = np.dstack([g * 1.03, g * 0.99, g * 0.90, al * 0.55])
        sprigs.append(Image.fromarray((np.clip(out, 0, 1) * 255).astype(np.uint8), "RGBA"))

    for _ in range(95):
        p = random.choice(sprigs)
        sc = random.uniform(0.08, 0.18)
        w = max(12, int(p.size[0] * sc))
        h = max(12, int(p.size[1] * sc))
        p = p.resize((w, h), Image.LANCZOS).rotate(random.uniform(0, 360), resample=Image.BICUBIC, expand=True)
        # Vary tone slightly (some darker humus leaves, some paler dry ones).
        tone = random.uniform(0.76, 1.04)
        pa = np.asarray(p, dtype=np.float32) / 255
        pa[..., :3] = np.clip(pa[..., :3] * tone, 0, 1)
        p = Image.fromarray((pa * 255).astype(np.uint8), "RGBA")
        shadow = Image.new("RGBA", p.size, (32, 28, 22, 0))
        shadow.putalpha(p.getchannel("A").point(lambda v: int(v * 0.38)).filter(ImageFilter.GaussianBlur(2.5)))
        x, y = random.randint(0, size - 1), random.randint(0, size - 1)
        for dx in (0, size, 2 * size):
            for dy in (0, size, 2 * size):
                canvas.alpha_composite(shadow, (x + dx + 3, y + dy + 4))
                canvas.alpha_composite(p, (x + dx, y + dy))

    out_tile = canvas.crop((size, size, 2 * size, 2 * size)).convert("RGB")
    a = np.asarray(out_tile, dtype=np.float32) / 255
    save(a, "paper_floor.png")


def leaf_cutouts():
    """Paper leaves from two card crowns: pixels that are green enough and not cream or twig."""
    srcs = [
        crop_display(card("Rainforest_trees_growing_aa68ebe6"), (2080, 230, 2480, 520)),
        crop_display(card("Botanical_species_card_showcasin", "e02229a8"), (160, 400, 580, 700)),
    ]
    pieces = []
    for im in srcs:
        a = np.asarray(im, dtype=np.float32) / 255
        r, g, b = a[..., 0], a[..., 1], a[..., 2]
        # Leaf paper: clearly greener than blue and not the pale cream card (which is warm and bright).
        green = (g > r * 0.92) & ((g - b) > 0.13) & (g < 0.8)
        mask = Image.fromarray((green * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(0.8))
        rgba = im.copy()
        rgba.putalpha(mask)
        W, H = im.size
        for _ in range(40):
            s = random.randint(70, 130)
            x, y = random.randint(0, W - s), random.randint(0, H - s)
            p = rgba.crop((x, y, x + s, y + s))
            if np.asarray(p)[..., 3].mean() > 90:
                pieces.append(p)
    return pieces


def crown():
    random.seed(7)
    size = 512
    pieces = leaf_cutouts()
    canvas = Image.new("RGBA", (size * 3, size * 3), (40, 58, 36, 255))
    for _ in range(900):
        p = random.choice(pieces).rotate(random.uniform(0, 360), resample=Image.BICUBIC, expand=True)
        k = random.uniform(0.7, 1.3)
        p = p.resize((max(8, int(p.size[0] * k)), max(8, int(p.size[1] * k))), Image.BICUBIC)
        x, y = random.randint(0, size), random.randint(0, size)
        shadow = Image.new("RGBA", p.size, (20, 30, 20, 0))
        shadow.putalpha(p.getchannel("A").point(lambda v: v * 0.55).filter(ImageFilter.GaussianBlur(4)))
        # Paste into the middle tile and its neighbours so the centre tile wraps seamlessly.
        for dx in (0, size, 2 * size):
            for dy in (0, size, 2 * size):
                canvas.alpha_composite(shadow, (x + dx + 5, y + dy + 6))
                canvas.alpha_composite(p, (x + dx, y + dy))
    tile = canvas.crop((size, size, 2 * size, 2 * size)).convert("RGB")
    a = np.asarray(tile, dtype=np.float32) / 255
    save(to_grey(a, 0.87, 0.15), "crown.png")


def blank(im, box):
    """Paint a box (in the image's own pixels, scaled from a 2576-wide preview) with paper, to drop
    a title or label that sits inside a crop."""
    im = im.copy()
    w = im.size[0] / max(1, im.size[0])
    Image.Image.paste(im, (236, 228, 212), tuple(int(v * w) for v in box))
    return im


def cutout(im, pale=False):
    """Leaves and stems off the cream card: the paper and its soft shadows are pale and dull, the
    plant is saturated (green leaves, brown stems). Returns RGBA with a soft edge."""
    a = np.asarray(im, dtype=np.float32) / 255
    mx, mn = a.max(axis=2), a.min(axis=2)
    sat = (mx - mn) / (mx + 1e-6)
    r, g = a[..., 0], a[..., 1]
    # Leaves: green and fairly saturated. Stems: strongly saturated or dark. Shadows on the paper
    # are warm and dull, so they fall out.
    fg = ((g >= r * 0.95) & (sat > 0.2)) | (sat > 0.42) | (mx < 0.33)
    if pale:
        # Silver-banded or pale leaves: any pixel at all greener than red (the cream paper is
        # warmer than it is green, so it stays out).
        fg |= (g > r * 1.01) & (sat > 0.06)
    m = Image.fromarray((fg * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(5))
    # Open (drop specks), then close (fill the pale holes olive leaves leave), then soften.
    m = m.filter(ImageFilter.MinFilter(5)).filter(ImageFilter.MaxFilter(5))
    m = m.filter(ImageFilter.MaxFilter(11)).filter(ImageFilter.MinFilter(11)).filter(ImageFilter.GaussianBlur(1.0))
    rgba = im.convert("RGBA")
    rgba.putalpha(m)
    return rgba


def rectified_leaf(prefix, box, size=512):
    """One whole leaf from a card, unrolled: each row of the leaf (tip at the top) is stretched to
    the full width, so midrib, veins and the darker rim reach the edges of any leaf outline the
    game draws. Grey, opaque."""
    im = crop_display(card(prefix, "", CARDS_2K), box)
    a = np.asarray(im, dtype=np.float32) / 255
    mx, mn = a.max(axis=2), a.min(axis=2)
    leaf = ((mx - mn) / (mx + 1e-6)) > 0.3
    # The midrib runs straight down the card: the column where the leaf is brightest on average
    # (the pale rib), searched near the middle of the leaf.
    lum = a.mean(axis=2) * leaf
    cols = lum.sum(axis=0)
    w = a.shape[1]
    xm = int(w * 0.3) + int(np.argmax(cols[int(w * 0.3) : int(w * 0.7)]))
    rows = []
    half = size // 2
    for y in range(a.shape[0]):
        xs = np.nonzero(leaf[y])[0]
        if len(xs) < 12 or xs.min() >= xm - 4 or xs.max() <= xm + 4:
            continue
        x0, x1 = xs.min() + 1, xs.max() - 1
        # Each half stretched on its own, so the midrib stays in the middle.
        left = Image.fromarray((a[y : y + 1, x0:xm] * 255).astype(np.uint8)).resize((half, 1), Image.LANCZOS)
        right = Image.fromarray((a[y : y + 1, xm:x1] * 255).astype(np.uint8)).resize((size - half, 1), Image.LANCZOS)
        rows.append(np.concatenate([np.asarray(left, dtype=np.float32), np.asarray(right, dtype=np.float32)], axis=1) / 255)
    sheet = np.concatenate(rows, axis=0)
    sheet = np.asarray(Image.fromarray((sheet * 255).astype(np.uint8)).resize((size, size), Image.LANCZOS), dtype=np.float32) / 255
    g = to_grey(sheet, 0.88, 0.13)
    return np.dstack([g, np.ones(g.shape[:2], dtype=np.float32)])


def leaf_atlas():
    """Four leaf sprays cut from the 2K specimen cards, grey with alpha, in a 2 x 2 block for the
    crowns' paper-leaf cards (top two thirds of the atlas); below them a single veined leaf (the
    coffee card's), unrolled, and its mirror image, for every drawn leaf blade (your plant's, big
    rainforest leaves, palm and fern leaflets), and a bottom row of ground cover (fern, grass).
    The top-left 32 px are opaque white: geometry
    without its own texture coordinates (lianas, petioles, props) samples there and keeps its colour."""
    sprays = [
        ("Cariniana_legalis_specimen_card", (1120, 340, 1530, 750)),
        ("Cashew_specimen_card", (800, 535, 1210, 1100)),
        ("Brazil_nut_specimen_card_caf8", (1010, 390, 1575, 1200)),
        ("Annona_reticulata_specimen_card", (95, 265, 545, 960)),
    ]
    cell = 512
    atlas = Image.new("RGBA", (cell * 2, cell * 4), (0, 0, 0, 0))
    for k, (prefix, box) in enumerate(sprays):
        src = cutout(crop_display(card(prefix, "", CARDS_2K), box))
        bb = src.getchannel("A").point(lambda v: 255 if v > 40 else 0).getbbox()
        src = src.crop(bb)
        s = (cell - 24) / max(src.size)
        src = src.resize((max(1, int(src.size[0] * s)), max(1, int(src.size[1] * s))), Image.LANCZOS)
        rgb = np.asarray(src.convert("RGB"), dtype=np.float32) / 255
        alpha = np.asarray(src.getchannel("A"), dtype=np.float32) / 255
        lum = rgb[..., 0] * 0.3 + rgb[..., 1] * 0.59 + rgb[..., 2] * 0.11
        on = alpha > 0.5
        lum = (lum - lum[on].mean()) / (lum[on].std() + 1e-6)
        g = np.clip(0.85 + lum * 0.13, 0, 1)
        out = np.dstack([g, g, g, alpha])
        tile = Image.fromarray((out * 255).astype(np.uint8), "RGBA")
        x0 = (k % 2) * cell + (cell - tile.size[0]) // 2
        y0 = (k // 2) * cell + (cell - tile.size[1]) // 2
        atlas.alpha_composite(tile, (x0, y0))
    a = np.asarray(atlas).copy()
    vein = (rectified_leaf("Coffea_arabica_specimen_card", (160, 262, 530, 950), cell) * 255).astype(np.uint8)
    a[cell * 2 : cell * 3, :cell] = vein
    # Beside it, a feathery spray of moss (Thuidium, lichens and mosses card): the conifers' needles.
    fs = cutout(crop_display(card("Rainforest_lichens_and_mosses", "c85bc44b", CARDS_2K), (1010, 330, 1575, 1230)))
    fs = fs.crop(fs.getchannel("A").point(lambda v: 255 if v > 40 else 0).getbbox())
    sc = (cell - 8) / max(fs.size)
    fs = fs.resize((max(1, int(fs.size[0] * sc)), max(1, int(fs.size[1] * sc))), Image.LANCZOS)
    frgb = np.asarray(fs.convert("RGB"), dtype=np.float32) / 255
    fal = np.asarray(fs.getchannel("A"), dtype=np.float32) / 255
    flum = frgb[..., 0] * 0.3 + frgb[..., 1] * 0.59 + frgb[..., 2] * 0.11
    flum = (flum - flum[fal > 0.5].mean()) / (flum[fal > 0.5].std() + 1e-6)
    fg = np.clip(0.85 + flum * 0.13, 0, 1)
    ftile = (np.dstack([fg, fg, fg, fal]) * 255).astype(np.uint8)
    a[cell * 2 : cell * 3, cell:] = 0
    fx, fy = cell + (cell - ftile.shape[1]) // 2, cell * 2 + (cell - ftile.shape[0]) // 2
    a[fy : fy + ftile.shape[0], fx : fx + ftile.shape[1]] = ftile
    # Bottom row: ground cover, standing on the cell's bottom edge: the sword brake fern, silver
    # banded (Pteris ensiformis card, 2K; Franz: not the too-common Boston fern) and a grassy clump
    # of pleated straps (Spathoglottis, ground orchid card).
    cover = [
        (cutout(blank(crop_display(card("Specimen_card_of_fern_73bcc012", "", CARDS_2K), (80, 90, 1440, 960)), (950, 0, 1500, 240)), pale=True), 0),
        (cutout(crop_display(card("Botanical_orchid_species_card_7196b5ea"), (1290, 690, 1890, 1015))), 1),
    ]
    for src, k in cover:
        bb = src.getchannel("A").point(lambda v: 255 if v > 40 else 0).getbbox()
        src = src.crop(bb)
        s = min((cell - 8) / src.size[0], (cell - 8) / src.size[1])
        src = src.resize((max(1, int(src.size[0] * s)), max(1, int(src.size[1] * s))), Image.LANCZOS)
        rgb = np.asarray(src.convert("RGB"), dtype=np.float32) / 255
        alpha = np.asarray(src.getchannel("A"), dtype=np.float32) / 255
        lum = rgb[..., 0] * 0.3 + rgb[..., 1] * 0.59 + rgb[..., 2] * 0.11
        on = alpha > 0.5
        lum = (lum - lum[on].mean()) / (lum[on].std() + 1e-6)
        g = np.clip(0.85 + lum * 0.13, 0, 1)
        tile = (np.dstack([g, g, g, alpha]) * 255).astype(np.uint8)
        x0 = k * cell + (cell - tile.shape[1]) // 2
        y0 = cell * 4 - tile.shape[0] - 2
        region = a[y0 : y0 + tile.shape[0], x0 : x0 + tile.shape[1]]
        keep = tile[..., 3:4] > region[..., 3:4]
        a[y0 : y0 + tile.shape[0], x0 : x0 + tile.shape[1]] = np.where(keep, tile, region)
    a[:32, :32] = (255, 255, 255, 255)
    os.makedirs(OUT, exist_ok=True)
    Image.fromarray(a, "RGBA").save(os.path.join(OUT, "leaves.png"), optimize=True)
    print("wrote leaves.png", a.shape[1], "x", a.shape[0])


if __name__ == "__main__":
    random.seed(3)
    bark()
    moss_and_lichen()
    paper_floor()
    leaf_atlas()
