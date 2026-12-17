"""Regenerate the transparent, multi-resolution Windows icon with Python 3."""

from pathlib import Path
import math
import re
import struct
import zlib


ROOT = Path(__file__).resolve().parents[1]
GRID = 64
SAMPLES = 8
LEVELS = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)


def mark():
    src = (ROOT / "src/logo.rs").read_text(encoding="utf-8")
    for name, ink in (("SPINE", "APRICOT"), ("CROSS", "APRICOT"), ("CROWN", "PALE")):
        body = re.search(rf"const {name}: .*?= \[(.*?)\];", src, re.S)[1]
        shape = [(int(x), int(y)) for x, y in re.findall(r"\((\d+), (\d+)\)", body)]
        assert len(shape) == 4
        colour = re.search(rf"const {ink}: u32 = 0x([0-9a-f]{{6}});", src)[1]
        yield shape, bytes.fromhex(colour)


def tile(size):
    # Subpixel scanlines produce a distinct antialiased edge at each Windows scale.
    colours = [bytes(3)]
    width = size * SAMPLES
    mask = bytearray(width * width)
    for poly, colour in mark():
        colours.append(colour)
        edges = list(zip(poly, poly[1:] + poly[:1]))
        for row in range(width):
            y = (row + 0.5) * GRID / width
            cuts = sorted(
                x1 + (x2 - x1) * (y - y1) / (y2 - y1)
                for (x1, y1), (x2, y2) in edges
                if min(y1, y2) <= y < max(y1, y2)
            )
            if cuts:
                start, end = [math.ceil(x * width / GRID - 0.5) for x in cuts]
                pos = row * width
                mask[pos + start:pos + end] = bytes([len(colours) - 1]) * (end - start)
    output = bytearray()
    for row in range(size):
        output.append(0)  # PNG scanline filter
        for x in range(0, width, SAMPLES):
            counts = [0] * len(colours)
            for j in range(SAMPLES):
                offset = (row * SAMPLES + j) * width + x
                for k in mask[offset:offset + SAMPLES]:
                    counts[k] += 1
            covered = SAMPLES * SAMPLES - counts[0]
            # All three shapes are separated or share the same pigment.
            counts[0] = 0
            output.extend(colours[counts.index(max(counts))])
            output.append(round(covered * 255 / SAMPLES**2))
    return bytes(output)


def chunk(kind, payload):
    return (struct.pack(">I", len(payload)) + kind + payload
            + struct.pack(">I", zlib.crc32(kind + payload)))


def png(size):
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(tile(size), 9)) + chunk(b"IEND", b""))


def build_icon():
    index = bytearray(struct.pack("<HHH", 0, 1, len(LEVELS)))
    images = bytearray()
    for size in LEVELS:
        data = png(size)
        offset = 6 + 16 * len(LEVELS) + len(images)
        index.extend(struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0,
                                 1, 32, len(data), offset))
        images.extend(data)
    (ROOT / "assets/forge.ico").write_bytes(index + images)


if __name__ == "__main__":
    build_icon()
