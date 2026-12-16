"""Rebuild the checked-in Windows icon from the Rust mark. Requires Pillow."""
from pathlib import Path
import re

from PIL import Image, ImageDraw


ROOT = Path(__file__).resolve().parents[1]
GRID = 64
SCALE = 16
SIZE = GRID * SCALE
LEVELS = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]


def gradient(base, delta):
    rgb = tuple(bytes.fromhex(base))
    ramp = Image.new("RGB", (1, SIZE))
    for i in range(SIZE):
        shade = (0.5 - i / (SIZE - 1)) * delta
        ramp.putpixel((0, i), tuple(min(255, max(0, round(c + shade))) for c in rgb))
    return ramp.resize((SIZE, SIZE))


def build_icon():
    source = (ROOT / "src/logo.rs").read_text(encoding="utf-8")
    facets = re.findall(r"\(0x([\da-f]{6}),\s*\[([\d, ]+)\]\)", source)
    if len(facets) != 7:
        raise ValueError("Check the facet layout in src/logo.rs")

    shape = Image.new("L", (SIZE, SIZE))
    ImageDraw.Draw(shape).rounded_rectangle(
        (0, 0, SIZE - 1, SIZE - 1), radius=14 * SCALE, fill=255
    )
    art = gradient("23242b", 22)
    for color, path in facets:
        xy = [int(v) * SCALE for v in path.split(",")]
        mask = Image.new("L", (SIZE, SIZE))
        ink = ImageDraw.Draw(mask)
        ink.polygon(xy, fill=255)
        ink.line(xy + xy[:2], fill=255, width=2)
        art.paste(gradient(color, 46), mask=mask)
    art.putalpha(shape)
    art.save(ROOT / "assets/forge.ico", sizes=[(s, s) for s in LEVELS])


if __name__ == "__main__":
    build_icon()
