# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["cadquery-ocp==8.0.1.1.0"]
# ///
"""The tutorial's two geometries, exact, made with OpenCascade:

    uv run geometry.py

- sphere.gcad: the space between a sphere of radius 1, the vehicle, and
  one of radius 5, the far field;
- half.gcad: half the space round a vehicle standing on its plane of
  symmetry, y = 0 — a cone from radius 1.5 at y = 0 to 0.5 at y = 4 under
  a hemisphere of radius 0.5 — out to a hemisphere of radius 10.

Each surface is one face of the solid; the tags it gets are printed.
"""

import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "scripts"))
import step_to_gcad as g  # noqa: E402

from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut  # noqa: E402
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire  # noqa: E402
from OCP.BRepPrimAPI import BRepPrimAPI_MakeRevol, BRepPrimAPI_MakeSphere  # noqa: E402
from OCP.GC import GC_MakeArcOfCircle  # noqa: E402
from OCP.gp import gp_Ax1, gp_Dir, gp_Pnt  # noqa: E402

# How far the triangles drawn with it may be from the exact surfaces. Only
# for drawing and as first guesses: every point is projected exactly.
DEFLECTION = 0.01


def spheres():
    cut = BRepAlgoAPI_Cut(BRepPrimAPI_MakeSphere(5.0).Shape(), BRepPrimAPI_MakeSphere(1.0).Shape())
    cut.Build()
    return cut.Shape()


def half():
    """A profile in the plane z = 0, turned round the y axis."""

    def p(x, y):
        return gp_Pnt(x, y, 0)

    def line(a, b):
        return BRepBuilderAPI_MakeEdge(p(*a), p(*b)).Edge()

    def arc(a, m, b):
        return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(p(*a), p(*m), p(*b)).Value()).Edge()

    c = math.sqrt(0.5)
    wire = BRepBuilderAPI_MakeWire()
    for e in [
        line((1.5, 0), (10, 0)),  # the plane
        arc((10, 0), (10 * c, 10 * c), (0, 10)),  # the far field
        line((0, 10), (0, 4.5)),  # the axis
        arc((0, 4.5), (0.5 * c, 4 + 0.5 * c), (0.5, 4)),  # the cap
        line((0.5, 4), (1.5, 0)),  # the cone
    ]:
        wire.Add(e)
    profile = BRepBuilderAPI_MakeFace(wire.Wire()).Face()
    return BRepPrimAPI_MakeRevol(profile, gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 1, 0))).Shape()


for name, shape in [("sphere", spheres()), ("half", half())]:
    doc = g.gcad(shape, DEFLECTION, source=f"the aero tutorial's {name}, made by geometry.py")
    g.write(doc, HERE / f"{name}.gcad")
    print(f"{name}.gcad")
    for f in doc["faces"]:
        nodes = f["triangulation"]["nodes"]
        r = [round(math.dist(n, (0, 0, 0)), 2) for n in nodes]
        ys = [round(n[1], 2) for n in nodes]
        print(f"  face {f['tag']}: distance from origin {min(r)} to {max(r)}, y {min(ys)} to {max(ys)}")
    for e in doc["edges"]:
        pl = e["polyline"]
        if pl:
            print(f"  edge {e['tag']}: from {[round(x, 2) for x in pl[0]]} via {[round(x, 2) for x in pl[len(pl) // 2]]}")
