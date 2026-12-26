"""Each demo's still, cut to what it paints, as a WebP: what its page shows when it has no animation.

`docs --verdict <dir>` (and `--dark`) draws every demo alone and saves `<dir>/<page>/<Demo>/ours.png` (2x), with
Chrome's shot to judge it by or without. Give it a directory of its own: it writes a verdict.json there, which is empty
without Chrome's shots.

    uv run --with pillow python stills.py <that dir> <out dir> <light|dark>

Writes <out dir>/<page>/<Demo>.webp and <out dir>/stills.json ({page: {demo: {width, height}}}, 1x sizes).
"""

import json
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageChops

SCALE = 2
MARGIN = 8 * SCALE
INK = 8


def still(png: Path):
    """The picture cut to its ink and a margin; None when it paints nothing."""
    img = Image.open(png).convert("RGB")
    r, g, b = ImageChops.difference(img, Image.new("RGB", img.size, img.getpixel((0, 0)))).split()
    ink = ImageChops.lighter(ImageChops.lighter(r, g), b).point(lambda v: 255 if v > INK else 0).getbbox()
    if ink is None:
        return None
    x0, y0, x1, y1 = ink
    return img.crop((max(0, x0 - MARGIN), max(0, y0 - MARGIN), min(img.width, x1 + MARGIN), min(img.height, y1 + MARGIN)))


def main():
    shots, out, mode = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]

    def one(png: Path):
        page, demo = png.parent.parent.name, png.parent.name
        img = still(png)
        if img is None:
            print(f"{mode} {page} {demo}: paints nothing")
            return None
        target = out / page / f"{demo}.webp"
        target.parent.mkdir(parents=True, exist_ok=True)
        img.save(target, quality=90, method=4)
        return page, f"{demo}.vue", {"width": round(img.width / SCALE), "height": round(img.height / SCALE)}

    with ThreadPoolExecutor() as pool:
        done = [d for d in pool.map(one, sorted(shots.glob("*/*/ours.png"))) if d]
    manifest = {}
    for page, demo, size in done:
        manifest.setdefault(page, {})[demo] = size
    out.mkdir(parents=True, exist_ok=True)
    (out / "stills.json").write_text(json.dumps(manifest, indent=1))
    print(f"{mode}: {len(done)} stills")


if __name__ == "__main__":
    main()
