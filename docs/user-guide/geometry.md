# Geometry

A block structure is meant to **follow** something. That something is a
geometry: a boundary representation of the part — its **surfaces**, the
**curves** where they meet and the **corners** where curves end — drawn
alongside the blocks so you can see what you are meshing.

It comes in two kinds:

|                    | an **exact** geometry, `.gcad`           | a **faceted** geometry, `.msh`              |
| ------------------ | ---------------------------------------- | ------------------------------------------- |
| made from          | a STEP file, once, by a script           | a gmsh surface mesh                         |
| curves, surfaces   | NURBS — the CAD model's own shapes       | segments and triangles                      |
| a node put on them | is on the true shape, to the last digits | is on a smooth surface fitted to the facets |
| which bounds which | the CAD model's topology                 | read from the nodes the facets share        |

Prefer the exact one whenever there is a STEP file: everything Gecko does
with a geometry works the same on both, and only the exact one is the part
itself.

## Opening one

The folder button, or `O`, opens either kind — and so does **dropping a
file on the window**. From a script:

```lua
gecko.load_cad("B47.gcad")
-- 'B47.gcad loaded, exact — 24 vertices, 36 edges, 15 faces, NURBS,
--  from Mambo B47.step; drawn with 420 triangles'
gecko.load_geometry("sphere.msh")
-- 'sphere.msh loaded — 2 corners, 1 curve, 1 surface (2986 triangles),
--  18220 elements of other kinds ignored'
```

![Mambo part B10 opened, every surface, curve and corner labelled with its tag.](img/geometry-b10.png)

*A part of the Mambo benchmark, B10, opened: each surface, curve and corner
labelled with the tag scripts use for it — `S` for a surface, `C` for a
curve, `P` for a corner.*

On the published page a file is one you handed over first: dropping it on
the window, or opening it with the button, keeps it under its own name so a
script can open it afterwards — see [Files](scripting.md#files). A browser
cannot be given a path; what travels is the file's contents.

## An exact geometry: the `.gcad` format

A `.gcad` is the CAD model as Gecko reads it: every curve and surface a
NURBS, the topology of the part — which faces an edge bounds, which edges
trim a face — and a tessellation to draw it with. It is made **once** from
a STEP file, by a script in the repository:

```bash
uv run scripts/step_to_gcad.py part.step part.gcad
# part.gcad: 12 vertices, 18 edges, 8 faces; deflection 0.0193 mm, tolerance 1e-07 mm
```

`uv` builds what the script needs — OpenCascade's Python bindings — on first
use and keeps it cached; nothing is installed in the repository or in the
system's Python, and Gecko itself never needs OpenCascade. On Mambo's B45 it
takes two seconds and writes 28 kilobytes.

What the script does:

1. reads the STEP file — lengths come out in **millimetres**, whatever unit
   the file was written in;
1. heals it, and sews its faces together with `--sew`, for a file whose
   faces were written apart;
1. turns every curve and surface into a NURBS, exactly — planes, cylinders,
   cones, spheres and tori included;
1. writes the topology and every NURBS out in full, with each edge's curve
   in the parameters of the faces it bounds;
1. writes a tessellation beside it, for drawing and as a first guess for
   every projection, within `--deflection` of the exact shapes — a
   thousandth of the part's diagonal by default.

The file is JSON, one entity to a line, so that two imports of a part can be
compared with `diff`:

```text
{
  "format": "gcad",
  "version": 1,
  "source": "Mambo B10.step",
  "units": "mm",
  "deflection": 0.08660254211049466,
  "tolerance": 1e-05,
  "vertices": [
    {"tag":1,"point":[0.0,0.0,10.0]},
    …
  "edges": [
    {"tag":1,"ends":[1,2],"curve":{"degree":1,"knots":[0.0,0.0,10.0,10.0], …
```

Every field is in [the format's description](../developer-guide/architecture.md#the-gcad-format).

**The tags are OpenCascade's**: the same STEP file gives the same tags, and
the same bytes, every time — but not the tags gmsh gives the same part. A
script written for a part's `.msh` names other numbers for the same curves
in its `.gcad`; read them off the labels, or from `gecko.geometry()`.

## A faceted geometry: a gmsh `.msh`

### What the file has to say

**MSH 2.2, ASCII.** gmsh writes 4.1 by default, so a 4.1 file — or a binary
one — is refused by name rather than misread; write 2.2 with
`gmsh -format msh2`.

Every element carries two tags, and it is the **second**, the elementary
entity tag, that says which entity of the part it belongs to:

| in the file               | becomes          |
| ------------------------- | ---------------- |
| triangles sharing a tag   | one **surface**  |
| lines sharing a tag       | one **curve**    |
| a point element (type 15) | a **corner**     |
| anything with tag 0       | nothing; dropped |

A corner is **read, not deduced**: which node of a faceting is a corner of
the part is a statement about the part, so it has to be in the file. The
physical groups are read and group nothing. Tetrahedra are skipped, and the
message says how many, so a file you thought was a surface and was not says
so. A file with no triangles, or whose triangles carry no entity tag, is
refused.

### What a node is put on

A circle drawn with 31 segments is a polygon, and a node held on the polygon
would be held on its flats and kinks — a smoothing reads each side as a dip
to settle in, and a symmetric part comes out lopsided. So the facets are
read as a **sampling of something smooth**: at every node a quadratic is
fitted, along a curve through its neighbours, over a surface to the
triangles round it, and a node projected onto the facets is lifted onto
those. A node of the faceting stays where it is, a flat face or a straight
curve is unchanged, and a crease between two surfaces stays a crease.

### What it cannot do

- **It is only as good as its facets.** How closely a mesh can follow a
  curved part is bounded by how finely the part was faceted; the fitted
  surface narrows that, and does not remove it. A flat end of a coarse
  cylinder stays the polygon it was given as while its rim is fitted as a
  circle, and a node between the two reads a few hundredths off — on a
  cylinder of radius 1 faceted in eight.
- **Which curve bounds which surface is read from shared nodes**, the file
  stating it nowhere: a curve is on a surface when each of its segments is a
  side of one of the surface's triangles. That holds of any file gmsh writes
  from one CAD model, and not of one assembled from parts meshed apart,
  where fewer containments are found — never wrong ones.

## Looking at it

Three groups in the drawer — **surfaces**, **curves**, **corners** — and
`4`, `5`, `6` to show and hide each, each with the controls of the blocks'
groups: **show**, **uniform** or **id** color, **opacity**. There is no
shrink: a geometry's surfaces meet along the very curves on screen.

Surfaces come up colored **by id** and translucent, in a family of greens
apart from the blocking's blues and browns, so the part and what follows it
are told apart at a glance. A geometric corner is drawn larger than a node
handle, the two often sitting on top of each other. `F` frames the geometry
with the blocks.

## Selecting entities

`M`, or the hexagon button, aims the mouse at the **geometry** instead of at
the blocks; the button and the readout say which. Click an entity to pick
it, again to put it out; the background or `Esc` lets go of the lot.
Corners, curves and surfaces are all pickable, **smallest target first**: a
curve lies on the surfaces it bounds, and it is the curve you had to aim at.

It is a mode rather than a priority, because a surface and the block faces
on it are at the same pixels. The block selection and the geometry
selection are **held at the same time** — a handful of nodes, and the
entity to put them on: see [Classification](classification.md#the-fast-way-onto-a-model).

## Merging pieces of it

A CAD model cuts a closed curve in two at a pair of corners, and a closed
surface in two along a seam: a hole is two half cylinders, its rim two
half circles. The blocking does not care — a rim is one rim — but left as
they are, the pieces make every cell on them be told by hand that it spans
two of them. So say it once, of the geometry:

```lua
gecko.merge_smooth()            -- find them: what meets smoothly
gecko.merge_curves({2, 4})      -- or by hand: one curve, curve 2+4
gecko.merge_surfaces({2, 3})    -- one surface, surface 2+3
```

![B47 as read: each hole two half cylinders, its rims cut at corners.](img/merge-b47-before.png){ width="49%" }
![B47 after merge_smooth: each hole one surface, each rim one curve.](img/merge-b47-after.png){ width="49%" }

*Mambo's B47 before and after `merge_smooth()`: each hole was two half
cylinders, with a seam down it and corners on its rims (`C1`, `C12`, `P1`
on the right); it is one surface and two whole rims after. A merge takes a
**negative** tag — `S-2`, `C-5` — in the order the merges were made.*

![The cylinder as read: a seam down the wall, a corner at each end of it.](img/merge-cylinder-before.png){ width="49%" }
![After merge_smooth: no seam, no corners.](img/merge-cylinder-after.png){ width="49%" }

*A cylinder's seam is a curve with the same surface on both sides: it goes
into the wall, and the corners where it met the rims go onto the rims.*

A merge **stands in for its pieces** from then on. Proximity finds it rather
than them, so `classify` puts the blocking on it; picking one piece picks all
of it; and the joins between the pieces — the seam, the corners — stop being
anywhere a node can be. What was already on a piece or a join is moved onto
the merge, which contains it. It is drawn as one entity, one color, named by
its pieces — `surface 2+3` — and a piece belongs to one merge. Undo takes a
merge back like anything else.

A merge **grows**: name it, by its tag or by any of its pieces, with
other pieces, and it is taken into the new merge whole —
`gecko.merge_surfaces({39, 47, 40})` after `merge_surfaces({40, 48})` makes
`surface 39+40+47+48`, and what was on `40+48` is on that now. The same
merge named again by itself is refused: there is nothing to add.

`merge_smooth` merges surfaces that meet within **10°** of flat across a
curve, then curves that meet within 10° of straight at a corner where they
are the only two left. On a faceted geometry that is measured beyond how
much the facets themselves turn — a circle drawn with 22 segments turns 16°
at every node and is no less smooth for it. It says what it merged and the
nearest miss, so a join that was nearly smooth enough is a number to raise:
`gecko.merge_smooth{ angle = 20 }`.

With the mouse, the pieces you choose yourself: `M` to aim at the
geometry, click two curves or more — or two surfaces or more — and `K`.
The status line says so once they are picked: *2 surfaces selected — K
merges them into one*. A curve and a surface together are not a merge, and
`K` says what to pick instead. Aiming at the blocks, `K` classifies as
always, whatever geometry is in hand; so does the magnet button, whichever
way you aim. `⇧M` merges the picked pieces too, in either mode.

`⇧K`, or the button beside the magnet, finds the smooth ones for you,
within **merge within** in the settings panel.

## A box round it

`B`, or the box button, adds **one block**: a box containing the geometry, or
just the surfaces selected. It is almost always the first block of a
session, to be cut and fitted onto the part afterwards. Each half-side is
grown by **2%**, so it stands clear of the part;
`gecko.box_geometry{ margin = 0 }` rests it on the part exactly.

![B10 in its box: one block round the part, the part faded behind it.](img/geometry-b10-boxed.png)

The box is square to the world: a shape round or square in section has no
preferred way up, and a box along its axes of inertia turned as it
pleased. A selection that is **flat** — one planar surface — is refused: a
box round it would have no thickness.

## Dropping it

`gecko.clear_geometry()` from a script. The blocks stay where they are,
**on nothing**, as they do when another geometry is opened: see below.

## Another geometry under the same blocks

A blocking can be built **step by step over simpler versions of the
part**: block a simplified model, open a less simplified one under the
same blocks, adapt them, and so on up to the real part. Two things make
that work.

**Opening a geometry keeps the blocks.** Every block, node position,
frozen node, number of segments, grading and group stays. What goes is
everything tied to the geometry being replaced: what each node, edge and
face was classified on, the composites named over it, the shapes of the
curved cells that followed it, and the mesh. Surface 4 of one model has
nothing to do with surface 4 of the next, so the blocks come back on
nothing, ready to be classified again:

```lua
gecko.load_geometry("B45.msh")
-- … block it …
gecko.load_geometry("B46.msh")
-- 'B46.msh loaded — 16 corners, 24 curves, 10 surfaces (20748 triangles);
--  the N blocks kept, on nothing — classify again'
-- … move nodes, cut, pillow where B46 differs …
gecko.classify()
```

An undo puts the previous geometry back, and what the blocks were
classified on with it.

**A blocking can be saved on its own** as a `.gblock` file, and read back
over any geometry:

```lua
gecko.save_blocking("b46.gblock")
-- later, in another session:
gecko.load_geometry("B47.msh")
gecko.load_blocking("b46.gblock")
-- 'b46.gblock loaded — N blocks, M nodes, on nothing: classify them onto
--  the geometry'
gecko.classify()
```

In the page, **save blocking** in the Lua console's header downloads one,
and **Open** (or dropping it on the window) reads a `.gblock` back.

A `.gblock` is a small JSON file, one line per node, edge and block, and it
holds:

| saved                                                         | why                                  |
| ------------------------------------------------------------- | ------------------------------------ |
| each node's position, and which nodes are frozen              | the shape of the blocking            |
| each block's eight nodes                                      | its topology; edges and faces follow |
| the faces that bound no block                                 | a surface blocking comes back too    |
| each edge's number of segments and grading                    | the mesh sizes you set               |
| each group: its name, whether it reaches the mesh, its blocks | your boundaries and zones            |
| the degree                                                    | what the blocks are built at         |
| a format version                                              | so that a later Gecko still reads it |

And not: the classification, the composites and the curved cells' shapes,
which all belong to a geometry; the mesh, made again from the blocks; the
history, the [script](scripting.md) is for that. Loading a blocking replaces
the one there is and keeps the geometry. Its cells get **new ids**, so a
script written against the old ones does not carry over.
