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


if __name__ == "__main__":
    random.seed(3)
    bark()
    moss_and_lichen()
    crown()
