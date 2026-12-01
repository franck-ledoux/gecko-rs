"""Refine the vehicle of aero_tuto.msh: each triangle of the cone (surface 4)
and of the cap (surface 5) cut in four, `LEVELS` times, the new nodes put
on the true shapes — the cone of radius 1.5 - y/4 round the y axis, the
hemisphere of radius 0.5 centred at (0, 4, 0) — and the curves along them
(7 to 11) cut to match. The plane's triangles along the cone's foot
(curves 7 and 8) are fanned to the new nodes there, so that the plane
still meets the cone at the same nodes; the rest of the plane and the far
field are left as they are.

    python3 refine.py            writes aero_tuto_fine.msh

Why: the cap's facets sag from the hemisphere by up to 0.031, the cone's
by up to 0.017 — more than ten times a first cell of 0.002, and a mesh can
follow the wall no closer than the wall it is given.
"""

import math
from pathlib import Path

HERE = Path(__file__).parent
LEVELS = 2
SURFACES = {4, 5}
CURVES = {7, 8, 9, 10, 11}


def cone(p):
    x, y, z = p
    r = math.hypot(x, z)
    # The nearest point of the cone r = 1.5 - y/4: along its normal.
    n = (1.0, 0.25)  # in (r, y), unnormalised
    d = (r - (1.5 - 0.25 * y)) / math.hypot(*n) ** 2
    r2, y2 = r - d * n[0], y - d * n[1]
    return (x * r2 / r, y2, z * r2 / r) if r > 0 else (x, y2, z)


def cap(p):
    x, y, z = p
    d = math.dist(p, (0.0, 4.0, 0.0))
    return (x * 0.5 / d, 4.0 + (y - 4.0) * 0.5 / d, z * 0.5 / d)


def circle(radius, height):
    def onto(p):
        x, _, z = p
        r = math.hypot(x, z)
        return (x * radius / r, height, z * radius / r)

    return onto


ONTO = {
    4: cone,
    5: cap,
    7: circle(1.5, 0.0),
    8: circle(1.5, 0.0),
    9: circle(0.5, 4.0),
    11: circle(0.5, 4.0),
    10: lambda p: p,  # a straight line of the cone
}

lines = (HERE / "aero_tuto.msh").read_text().split("\n")
i = lines.index("$Nodes")
nodes = [tuple(map(float, l.split()[1:4])) for l in lines[i + 2 : i + 2 + int(lines[i + 1])]]
j = lines.index("$Elements")
elements = [list(map(int, l.split())) for l in lines[j + 2 : j + 2 + int(lines[j + 1])]]
# (type, tag, node numbers from 1)
elements = [(e[1], e[4], e[5:]) for e in elements]


def node(p):
    nodes.append(p)
    return len(nodes)


for _ in range(LEVELS):
    curve_of = {}
    for kind, tag, ns in elements:
        if kind == 1 and tag in CURVES:
            curve_of[frozenset(ns)] = tag
    middle = {}

    def mid(a, b, surface):
        key = frozenset((a, b))
        if key not in middle:
            pa, pb = nodes[a - 1], nodes[b - 1]
            m = tuple((pa[k] + pb[k]) / 2 for k in range(3))
            middle[key] = node(ONTO[curve_of.get(key, surface)](m))
        return middle[key]

    out = []
    for kind, tag, ns in elements:
        if kind == 2 and tag in SURFACES:
            a, b, c = ns
            ab, bc, ca = mid(a, b, tag), mid(b, c, tag), mid(c, a, tag)
            out += [(2, tag, [a, ab, ca]), (2, tag, [ab, b, bc]), (2, tag, [ca, bc, c]), (2, tag, [ab, bc, ca])]
        elif kind == 1 and tag in CURVES:
            a, b = ns
            m = middle.get(frozenset((a, b))) or node(ONTO[tag](tuple((nodes[a - 1][k] + nodes[b - 1][k]) / 2 for k in range(3))))
            middle[frozenset((a, b))] = m
            out += [(1, tag, [a, m]), (1, tag, [m, b])]
        else:
            out.append((kind, tag, ns))
    elements = out

# The plane's triangles with a side on the cone's foot: a fan from their
# third corner to the nodes that side is now cut at, in order along it.
foot = {}
for kind, tag, ns in elements:
    if kind == 1 and tag in (7, 8):
        for a, b in ((ns[0], ns[1]), (ns[1], ns[0])):
            foot.setdefault(a, []).append(b)


def along(a, b):
    """The nodes of the foot from `a` to `b`, the shorter way: a side cut
    into 2 ** LEVELS pieces."""
    paths = [[a]]
    for _ in range(2**LEVELS):
        paths = [p + [n] for p in paths for n in foot.get(p[-1], []) if n not in p]
        done = [p for p in paths if p[-1] == b]
        if done:
            return done[0]
    return None


fanned = []
for kind, tag, ns in elements:
    if kind == 2 and tag in (2, 3):
        for k in range(3):
            a, b, c = ns[k], ns[(k + 1) % 3], ns[(k + 2) % 3]
            path = along(a, b) if a in foot and b in foot else None
            if path and len(path) > 2:
                fanned += [(2, tag, [path[i], path[i + 1], c]) for i in range(len(path) - 1)]
                break
        else:
            fanned.append((kind, tag, ns))
    else:
        fanned.append((kind, tag, ns))
elements = fanned

text = ["$MeshFormat", "2.2 0 8", "$EndMeshFormat", "$Nodes", str(len(nodes))]
text += ["%d %.17g %.17g %.17g" % (k + 1, *p) for k, p in enumerate(nodes)]
text += ["$EndNodes", "$Elements", str(len(elements))]
text += ["%d %d 2 0 %d %s" % (k + 1, kind, tag, " ".join(map(str, ns))) for k, (kind, tag, ns) in enumerate(elements)]
text += ["$EndElements", ""]
(HERE / "aero_tuto_fine.msh").write_text("\n".join(text))
print("aero_tuto_fine.msh: %d nodes, %d elements" % (len(nodes), len(elements)))
