#!/usr/bin/env python3
"""Render the committed Aestra Cell Mesh template rasters from aestra-tray-template.svg.

Geometry is read from the adjacent canonical Cell Mesh SVG master (outlined outer
hexagons with even-odd inner openings); no superseded C3 pinwheel coordinates
remain. Uses only the Python standard library. Output: black-with-alpha rasters
that macOS recolors for light and dark appearances when marked as templates.
"""

import re
import struct
import xml.etree.ElementTree as ET
import zlib
from pathlib import Path

ASSETS = Path(__file__).resolve().parent
MASTER = ASSETS / "aestra-tray-template.svg"
SUPERSAMPLE = 8
EXPORTS = [
    ("aestra-menubar-template-36.png", 36),
    ("aestra-menu-symbol-72.png", 72),
]
SVG_NS = {"svg": "http://www.w3.org/2000/svg"}


def geometry():
    """Read the square viewBox canvas and even-odd subpaths from the Cell Mesh SVG."""
    root = ET.parse(MASTER).getroot()
    view_box = [float(part) for part in root.attrib.get("viewBox", "").split()]
    if len(view_box) != 4 or view_box[2] <= 0 or view_box[2] != view_box[3]:
        raise ValueError(f"{MASTER.name} must declare a positive square viewBox")
    canvas = view_box[2]
    group = root.find("svg:g", SVG_NS)
    if group is None:
        raise ValueError(f"{MASTER.name} has no symbol group")
    transform = group.attrib.get("transform", "")
    match = re.fullmatch(
        r"translate\(([-\d.]+)\s+([-\d.]+)\)\s+scale\(([-\d.]+)\)",
        transform,
    )
    if match is None:
        raise ValueError(f"unsupported Cell Mesh group transform in {MASTER.name}: {transform!r}")
    tx, ty, scale = (float(value) for value in match.groups())
    shapes = []
    for path in group.findall("svg:path", SVG_NS):
        tokens = re.findall(r"[MLZmlz]|-?\d+(?:\.\d+)?", path.attrib["d"])
        subpaths = []
        index = 0
        while index < len(tokens):
            if tokens[index] in ("M", "L"):
                if tokens[index] == "M":
                    subpaths.append([])
                subpaths[-1].append(
                    (
                        tx + scale * float(tokens[index + 1]),
                        ty + scale * float(tokens[index + 2]),
                    )
                )
                index += 3
            elif tokens[index] == "Z":
                index += 1
            else:
                raise ValueError(f"unsupported Cell Mesh path token: {tokens[index]}")
        for points in subpaths:
            shapes.extend(zip(points, points[1:] + points[:1]))
    if not shapes:
        raise ValueError(f"{MASTER.name} contains no Cell Mesh path edges")
    return canvas, shapes


def covered(edges, x, y):
    crossings = 0
    for (x1, y1), (x2, y2) in edges:
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            crossings += 1
    return crossings % 2 == 1


def alpha_rows(canvas, edges, size):
    step = canvas / (size * SUPERSAMPLE)
    for py in range(size):
        row = bytearray()
        for px in range(size):
            hits = 0
            for sy in range(SUPERSAMPLE):
                for sx in range(SUPERSAMPLE):
                    x = (px * SUPERSAMPLE + sx + 0.5) * step
                    y = (py * SUPERSAMPLE + sy + 0.5) * step
                    if covered(edges, x, y):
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


def render(path, canvas, edges, size):
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    body = zlib.compress(b"".join(alpha_rows(canvas, edges, size)), 9)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", body)
        + chunk(b"IEND", b"")
    )
    path.write_bytes(png)


def main():
    canvas, edges = geometry()
    for name, size in EXPORTS:
        render(ASSETS / name, canvas, edges, size)


if __name__ == "__main__":
    main()
