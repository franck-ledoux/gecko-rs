"""Draw sphere.csv or half.csv, written by sphere.lua and half.lua, as an
SVG: how thick each cell is against how far out from the wall, both on a
log scale, where cells growing by one ratio make a straight line.

    python3 chart.py sphere      writes sphere.svg (no packages needed)
    python3 chart.py half        writes half.svg
"""

import csv
import math
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).parent
NAME = sys.argv[1] if len(sys.argv) > 1 else "sphere"
# The cells, in the first setting, after which each layer's top is.
TOPS = {"sphere": [4, 8], "half": [10, 34]}[NAME]
TITLE = {
    "sphere": "Cell thickness along the diagonal, from the wall out",
    "half": "Cell thickness along the x axis in the plane, from the wall out",
}[NAME]
W, H = 760, 440
LEFT, RIGHT, TOP, BOTTOM = 70, 24, 64, 56
# The validated categorical slots 1 and 2, light and dark.
LIGHT = ["#2a78d6", "#eb6834", "#1baf7a"]
DARK = ["#3987e5", "#d95926", "#199e70"]

rows = defaultdict(list)
with open(HERE / f"{NAME}.csv") as f:
    for r in csv.DictReader(f):
        rows[r["setting"]].append((float(r["from"]), float(r["thickness"])))
low = 0.0
series = {
    name: [(a - low + t / 2, t) for a, t in cells] for name, cells in rows.items()
}
first = rows[next(iter(rows))]
tops = [first[k][0] - low for k in TOPS]

X0, X1, Y0, Y1 = 5e-4, 10.0, 1e-3, 2.0
lx = lambda x: LEFT + (math.log10(x) - math.log10(X0)) / (math.log10(X1) - math.log10(X0)) * (W - LEFT - RIGHT)
ly = lambda y: H - BOTTOM - (math.log10(y) - math.log10(Y0)) / (math.log10(Y1) - math.log10(Y0)) * (H - TOP - BOTTOM)

out = [
    f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" '
    'font-family="system-ui, sans-serif" font-size="12">',
    "<style>",
    ":root{--bg:#fcfcfb;--ink:#0b0b0b;--ink2:#52514e;--grid:#e4e3df;"
    + "".join(f"--s{k}:{c};" for k, c in enumerate(LIGHT))
    + "}",
    "@media (prefers-color-scheme: dark){:root{--bg:#1a1a19;--ink:#f0efec;--ink2:#c3c2b7;--grid:#383835;"
    + "".join(f"--s{k}:{c};" for k, c in enumerate(DARK))
    + "}}",
    "text{fill:var(--ink2)} .t{fill:var(--ink);font-size:14px;font-weight:600}",
    "</style>",
    f'<rect width="{W}" height="{H}" fill="var(--bg)"/>',
    f'<text class="t" x="{LEFT}" y="24">{TITLE}</text>',
]
for d in range(-3, 1):
    v = 10.0**d
    out.append(f'<line x1="{LEFT}" x2="{W - RIGHT}" y1="{ly(v):.1f}" y2="{ly(v):.1f}" stroke="var(--grid)"/>')
    out.append(f'<text x="{LEFT - 8}" y="{ly(v) + 4:.1f}" text-anchor="end">{v:g}</text>')
    out.append(f'<line y1="{TOP}" y2="{H - BOTTOM}" x1="{lx(v):.1f}" x2="{lx(v):.1f}" stroke="var(--grid)"/>')
    out.append(f'<text x="{lx(v):.1f}" y="{H - BOTTOM + 18}" text-anchor="middle">{v:g}</text>')
for k, top in enumerate(tops, 1):
    out.append(
        f'<line y1="{TOP}" y2="{H - BOTTOM}" x1="{lx(top):.1f}" x2="{lx(top):.1f}" '
        'stroke="var(--ink2)" stroke-dasharray="4 4"/>'
    )
    out.append(f'<text x="{lx(top) + 6:.1f}" y="{TOP + 12}">top of layer {k}</text>')
out.append(f'<text x="{(LEFT + W - RIGHT) / 2}" y="{H - 14}" text-anchor="middle">distance from the vehicle</text>')
out.append(
    f'<text transform="translate(18 {(TOP + H - BOTTOM) / 2}) rotate(-90)" text-anchor="middle">cell thickness</text>'
)
# Legend, one row above the plot.
x = LEFT
for k, name in enumerate(series):
    out.append(f'<circle cx="{x + 5}" cy="44" r="5" fill="var(--s{k})"/>')
    out.append(f'<text x="{x + 15}" y="48" style="fill:var(--ink)">{name}</text>')
    x += 40 + 6.4 * len(name)
for k, (name, pts) in enumerate(series.items()):
    path = " ".join(f"{'M' if i == 0 else 'L'}{lx(a):.1f},{ly(t):.1f}" for i, (a, t) in enumerate(pts))
    out.append(f'<path d="{path}" fill="none" stroke="var(--s{k})" stroke-width="2"/>')
    for a, t in pts:
        out.append(
            f'<circle cx="{lx(a):.1f}" cy="{ly(t):.1f}" r="4" fill="var(--s{k})" stroke="var(--bg)" stroke-width="2">'
            f"<title>{name}: a cell {t:.4f} thick, {a:.4f} out</title></circle>"
        )
out.append("</svg>")
(HERE / f"{NAME}.svg").write_text("\n".join(out) + "\n")
print(f"{NAME}.svg: {sum(len(p) for p in series.values())} cells of {len(series)} settings")
