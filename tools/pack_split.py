"""Pack the split paper cards the way tools/make_paper.py packs the card strips: 256 colours,
Floyd-Steinberg dither, optimised PNG. Run after `phloem --split-cards DIR`:

  python -I tools/pack_split.py DIR
[Claude]
"""
import os, sys
from PIL import Image

def main(folder):
    n = 0
    for name in sorted(os.listdir(folder)):
        if not name.lower().endswith(".png"):
            continue
        path = os.path.join(folder, name)
        im = Image.open(path).convert("RGBA")
        im.quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.FLOYDSTEINBERG).save(path, optimize=True)
        n += 1
    print("packed", n, "cards in", folder)

if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python -I tools/pack_split.py DIR")
    main(sys.argv[1])
