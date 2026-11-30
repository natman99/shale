#!/usr/bin/env python3
"""Generate `assets/shale.ico` — the Windows Start Menu icon — from `assets/shale.svg`.

The mark is the same four bedding bars everywhere (the SVG, the in-app window icon
in `crates/app/src/identity.rs`, and this `.ico`); the SVG is the source of truth and
this tool reads its `<rect>`s rather than restating them, so the icon cannot drift
into a look-alike. `identity.rs`'s `the_windows_icon_is_the_same_mark` decodes the
result and checks every entry against the same bars.

Entries are written as uncompressed 32bpp BI_RGB bitmaps rather than PNG-compressed
ones: both are legal in an `.ico`, but the raw bitmaps are the format every Windows
shell has always read, and they are what the test can check byte-wise.

Usage: python3 tools/icon_gen.py
"""

import re
import struct
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SVG = ROOT / "assets" / "shale.svg"
ICO = ROOT / "assets" / "shale.ico"

# Every size a Windows shell asks for: taskbar, Start Menu, Explorer, the small
# and large list views. 256 is deliberately absent — a 256px entry is always
# PNG-compressed, which is the encoding this file refuses to carry.
SIZES = [16, 20, 24, 32, 40, 48, 64, 128]


def read_mark() -> tuple[list[tuple[int, int, int, int]], int, tuple[int, int, int]]:
    """The bars, the grid they sit on, and the fill colour, straight out of the SVG."""
    text = SVG.read_text()
    view = re.search(r'viewBox="0 0 (\d+) \d+"', text)
    if view is None:
        raise SystemExit(f"{SVG}: no square viewBox to scale the mark onto")
    grid = int(view.group(1))
    bars: list[tuple[int, int, int, int]] = []
    colour: tuple[int, int, int] | None = None
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith("<rect"):
            continue
        attrs = dict(re.findall(r'(\w+)="([^"]*)"', line))
        bars.append(
            (
                int(float(attrs["x"])),
                int(float(attrs["y"])),
                int(float(attrs["width"])),
                int(float(attrs["height"])),
            )
        )
        fill = attrs["fill"].lstrip("#")
        rgb = tuple(int(fill[i : i + 2], 16) for i in (0, 2, 4))
        assert rgb is not None and len(rgb) == 3
        colour = (rgb[0], rgb[1], rgb[2])
    if not bars or colour is None:
        raise SystemExit(f"{SVG}: no <rect> marks found")
    return bars, grid, colour


def render(size: int, bars, grid: int, rgba) -> Image.Image:
    """One entry: the bars scaled onto a `size` px field, snapped to whole pixels."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    scale = size / grid
    for x, y, w, h in bars:
        x0, y0 = round(x * scale), round(y * scale)
        x1, y1 = round((x + w) * scale), round((y + h) * scale)
        draw.rectangle([x0, y0, max(x1, x0 + 1) - 1, max(y1, y0 + 1) - 1], fill=rgba)
    return img


def dib(img: Image.Image) -> bytes:
    """A 32bpp BI_RGB device-independent bitmap: header, bottom-up BGRA rows, AND mask."""
    w, h = img.size
    pixels = img.load()
    row_pad = (4 - (w * 4) % 4) % 4
    rows = bytearray()
    for y in range(h - 1, -1, -1):
        for x in range(w):
            r, g, b, a = pixels[x, y]
            rows += bytes((b, g, r, a))
        rows += b"\x00" * row_pad
    mask = b"\x00" * (((w + 7) // 8) * h)  # an all-zero AND mask: the alpha channel decides
    header = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, len(rows) + len(mask), 0, 0, 0, 0)
    return header + bytes(rows) + mask


def main() -> None:
    bars, grid, (r, g, b) = read_mark()
    rgba = (r, g, b, 255)
    entries = [(size, dib(render(size, bars, grid, rgba))) for size in SIZES]

    out = struct.pack("<HHH", 0, 1, len(entries))  # reserved, type icon, count
    offset = 6 + 16 * len(entries)
    for size, body in entries:
        # Width/height are one byte each, so 256 would be written as 0; we stop at 128.
        out += struct.pack("<BBBBHHII", size, size, 0, 0, 1, 32, len(body), offset)
        offset += len(body)
    for _, body in entries:
        out += body
    ICO.write_bytes(out)
    print(
        f"{ICO}: {len(out)} bytes, {len(entries)} entries "
        f"({', '.join(str(s) for s in SIZES)} px) from {len(bars)} bars on a {grid} grid"
    )


if __name__ == "__main__":
    main()
