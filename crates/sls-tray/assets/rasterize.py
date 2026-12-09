#!/usr/bin/env python3
"""Render the committed C3 symbol rasters from the geometry of sls-symbol.svg.

The tile geometry below mirrors sls-symbol.svg exactly; keep both in sync.
Uses only the Python standard library so raster provenance needs no external
tool. Output: black-with-alpha rasters; macOS recolors both the menu bar
template and the menu header (marked as a template image) at runtime.
"""

import struct
import zlib

CANVAS = 512
# Tiles as (x, y, width, height): the pinwheel stagger measured from the
# approved C3 reference — tall tiles on the top-left and bottom-right.
TILES = [
    (134, 139, 117, 124),
    (261, 139, 117, 95),
    (134, 277, 117, 95),
    (261, 247, 117, 125),
]
RADIUS = 30
SUPERSAMPLE = 8

EXPORTS = [
    ("sls-menubar-template.png", 36),
    ("sls-menu-symbol.png", 72),
]


def covered(x, y):
    for tx, ty, tw, th in TILES:
        if tx <= x < tx + tw and ty <= y < ty + th:
            cx = min(max(x, tx + RADIUS), tx + tw - RADIUS)
            cy = min(max(y, ty + RADIUS), ty + th - RADIUS)
            if (x - cx) ** 2 + (y - cy) ** 2 <= RADIUS**2:
                return True
    return False


def alpha_rows(size):
    step = CANVAS / (size * SUPERSAMPLE)
    for py in range(size):
        row = bytearray()
        for px in range(size):
            hits = 0
            for sy in range(SUPERSAMPLE):
                for sx in range(SUPERSAMPLE):
                    x = (px * SUPERSAMPLE + sx + 0.5) * step
                    y = (py * SUPERSAMPLE + sy + 0.5) * step
                    if covered(x, y):
                        hits += 1
            row += bytes((0, 0, 0, hits * 255 // (SUPERSAMPLE**2)))
        yield b"\x00" + bytes(row)


def chunk(kind, payload):
    return (
        struct.pack(">I", len(payload))
        + kind
        + payload
        + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)
    )


def render(path, size):
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    body = zlib.compress(b"".join(alpha_rows(size)), 9)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", body)
        + chunk(b"IEND", b"")
    )
    with open(path, "wb") as target:
        target.write(png)


def main():
    for name, size in EXPORTS:
        render(name, size)


if __name__ == "__main__":
    main()
