#!/usr/bin/env python3
"""Draws the logo and every app icon made from it.

    python3 packaging/brand/make-icons.py

Needs rsvg-convert (librsvg2-bin) and Pillow. The mark is an enso, zen's brushed
circle: one stroke that starts thick and runs out thin, with a speech bubble's tail
and two eyes. Everything is computed here, so a change of colour or shape is one edit.
"""
import io
import json
import math
import subprocess
from pathlib import Path

from PIL import Image

ASSETS = Path(__file__).resolve().parents[2] / "apps/zencord/assets"
ICONS = ASSETS / "app-icons"
SIZES = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 96, 128, 256]
RED, RED_TOP, RED_BOTTOM, INK = "#ff1e2d", "#ff4b4f", "#c80d23", "#141114"


def ring(cx, cy, radius, start, sweep, thick, thin, steps=160):
    """A brush stroke round a circle, `thick` where it starts and `thin` where it ends."""
    outer, inner = [], []
    for i in range(steps + 1):
        k = i / steps
        a = math.radians(start + sweep * k)
        half = (thick + (thin - thick) * k**1.7) / 2
        outer.append((cx + (radius + half) * math.cos(a), cy + (radius + half) * math.sin(a)))
        inner.append((cx + (radius - half) * math.cos(a), cy + (radius - half) * math.sin(a)))
    p = lambda q: f"{q[0]:.2f} {q[1]:.2f}"
    cap = lambda r, q: f"A{r:.2f} {r:.2f} 0 0 1 {p(q)}"
    path = "M" + "L".join(map(p, outer)) + cap(thin / 2, inner[-1])
    return path + "L" + "L".join(map(p, reversed(inner[:-1]))) + cap(thick / 2, outer[0]) + "Z"


def mark(color):
    """The mark on a 512 px canvas."""
    return (
        f'<g fill="{color}">'
        f'<path d="{ring(256, 246, 150, -38, 312, 62, 16)}"/>'
        '<path d="M152 330L112 432Q108 446 122 441L236 402Z"/>'
        '<rect x="186" y="196" width="42" height="92" rx="21"/>'
        '<rect x="284" y="196" width="42" height="92" rx="21"/>'
        "</g>"
    )


def svg(body, view="0 0 512 512", side=512):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}" width="{side}" height="{side}">{body}</svg>\n'


def tile(fill, color, edge=None):
    """The mark on a rounded square."""
    grad = f'<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{fill[0]}"/><stop offset="1" stop-color="{fill[1]}"/></linearGradient></defs>'
    stroke = f' stroke="{edge}" stroke-width="6"' if edge else ""
    return f'{grad}<rect x="11" y="11" width="490" height="490" rx="118" fill="url(#g)"{stroke}/>{mark(color)}'


def png(source, side):
    out = subprocess.run(["rsvg-convert", "-w", str(side), "-h", str(side)], input=source.encode(), stdout=subprocess.PIPE, check=True).stdout
    return Image.open(io.BytesIO(out)).convert("RGBA")


def write_ico(path, source):
    # Bitmaps, not PNGs: Windows draws them everywhere at the small sizes.
    images = [png(source, side) for side in SIZES]
    images[-1].save(path, "ICO", bitmap_format="bmp", sizes=[(s, s) for s in SIZES], append_images=images[:-1])


def main():
    # (1024: the installer takes exactly that size out, to scale the logo itself.)
    default = svg(tile((RED_TOP, RED_BOTTOM), "#ffffff"), side=1024)
    (ASSETS / "zencord.svg").write_text(default)
    # The mark alone, white, cropped close: the Home button colours it itself.
    (ASSETS / "mark.svg").write_text(svg(mark("#ffffff"), "68 66 376 390"))
    png(default, 256).save(ASSETS / "icon-256.png", optimize=True)
    write_ico(ASSETS / "zencord.ico", default)

    others = [
        ("light", "Light", tile(("#ffffff", "#ece8ea"), "#e0142a", "#d9d3d6")),
        ("dark", "Dark", tile(("#241c20", INK), RED)),
        ("red", "Flat Red", tile((RED, RED), "#ffffff")),
        ("mono", "Mono", tile((INK, INK), "#ffffff")),
    ]
    entries = [{"id": "default", "name": "Default", "macos": "../icon-256.png", "windows-and-linux": "../icon-256.png", "windows-ico": "../zencord.ico"}]
    for name, title, body in others:
        source = svg(body)
        png(source, 256).save(ICONS / f"windows-and-linux/{name}.png", optimize=True)
        write_ico(ICONS / f"windows-and-linux/{name}.ico", source)
        # Apple's grid: 824 of 1024 px, in the middle.
        canvas = Image.new("RGBA", (512, 512))
        canvas.alpha_composite(png(source, 412), (50, 50))
        canvas.save(ICONS / f"{name}.png", optimize=True)
        entries.append({"id": name, "name": title, "macos": f"{name}.png", "windows-and-linux": f"windows-and-linux/{name}.png", "windows-ico": f"windows-and-linux/{name}.ico", "macos_padded": True})
    (ICONS / "icons.json").write_text(json.dumps(entries, indent=2) + "\n")


if __name__ == "__main__":
    main()
