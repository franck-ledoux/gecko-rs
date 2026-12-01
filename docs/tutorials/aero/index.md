# Blocking round a vehicle, step by step

Three vehicles, each a step further: a **sphere**, where the layers alone
do it — and how the cells are sized across them; a **cylinder**, whose
rims fold the front and get blocks of their own; a **box**, whose edges
meet three at a time at its corners. Then an **ellipsoid**, its blocks
curved; and a **half model**, cut along its plane of symmetry, curved
and graded across its boundary layer. Each has a script beside this page that does every step and
draws every picture here, so what you see is what gecko does — run it,
change it, and compare.

What every option does is in [the user guide](../../user-guide/aero.md),
and how it is built in [the design note](../../developer-guide/aero.md).

## Running the scripts

Everything is in `docs/tutorials/aero/`: the geometries; the scripts
`sphere.lua`, `layers.lua`, `drum.lua`, `crate.lua`, `ellipsoid.lua` and
`half.lua`; `box.lua`, which they share; `chart.py`, which draws what
`layers.lua` measures; and `refine.py`, which refines the half model's
vehicle.

From the root of gecko-rs, once, to put `gecko` on your path:

```bash
cargo install --path crates/gecko-cli
```

then:

```bash
cd docs/tutorials/aero
gecko run sphere.lua
```

`gecko run` is the kernel without a browser
([Running it](../../user-guide/running.md)). Each script prints what
each step said and writes its pictures here, over the ones on this page.

In the page instead: start `gecko` in that folder, and paste the lines of a
script into the console one step at a time — the blocks are drawn as they
are made, and you can turn round them.

## The front: the outside of a box on the vehicle

The layers grow from **quadrangles on the vehicle**. The simplest way to
have them is a box round the vehicle, cut into a grid, its outside put on
the vehicle — which is what `box.lua` does, with four by four by four
blocks:

```lua
local grid = dofile("box.lua")
gecko.load_geometry("spheres.msh")                -- vehicle surface 1, far field surface 2
grid(4, { 1 }, function() return 2, 1 end)        -- every node of the outside onto surface 1
```

The last argument says where each node of the box's outside goes — a
dimension and a tag — and the edges and faces follow their nodes. On a
sphere every node goes onto surface 1:

![The box's outside on the sphere](sphere-front.png)

The blocks of the box are inside the vehicle; `aero_block` takes them away
once the layers are laid, and says so.

## A sphere: layers

```lua
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 3, first = 0.1 }
```

> 3 layers of blocks from the vehicle to the far field, and the 64 blocks
> inside the vehicle taken away — 392 nodes, 288 blocks; the field on a
> grid of 66×66×66

Three layers: the first `first` = 0.1 out along the faces' normals, then
two more following the field from the vehicle to the far field, the last
one on it. The pictures leave out the half of everything towards the
camera — `cut = {0, -1, 0, 0}` leaves out what has `y < 0` — so this is
the blocking in section, the sphere's hollow in the middle:

```lua
gecko.render("sphere-blocks.png", { view = "front", cut = { 0, -1, 0, 0 } })
```

![The three layers round the sphere, in section](sphere-blocks.png)

**What to check:** 96 blocks a layer — one on each face of the front — and
the block corners on four spheres: the vehicle, the first layer a tenth
out, one halfway out, and the far field.

## Cells graded from the wall

A boundary layer wants cells far thinner at the wall than anywhere else.
`wall` is how thick the first one is:

```lua
gecko.undo()
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 3, first = 0.1, wall = 0.002 }
gecko.mesh{ segments = 6 }
```

The cells across the first layer grow from 0.002 by the one ratio that
fills it; each layer beyond starts with a cell as long as the last one
under it, and grows to its own top — unless that cell is too long for
the layer, and its cells would have to shrink outwards: then they are
all the same. Six cells a layer here, the mesh's `segments`; the next
section sets them layer by layer.

![The mesh in section, colored by quality](sphere-mesh.png)

Closer to the wall — the vehicle's own cells, the quadrangles of the far
half of the sphere seen through the hollow, on the left; the first layer's
thin cells along it; then the cells growing outwards:

![The cells thinning towards the wall](sphere-wall.png)

**What to check:** `gecko.quality()` — 62208 cells, none inside out, the
scaled Jacobian from 0.85 up. Green is good, red bad, on every picture of
the mesh.

## Sizing the cells layer by layer

Two options of `aero_block` say how the cells go across the layers, each
one number for every layer or a list of one a layer from the vehicle out:

- `segments`: how many cells across each layer;
- `wall`: how thick the first cell is — of the first layer only, as a
  number; of each layer, as a list. A layer past the end of the list goes
  on from the one under it.

`layers.lua` meshes the sphere three ways and writes how thick each cell
is along the diagonal from the box's corner to `layers.csv`;
`python3 chart.py` draws it. Both scales are logarithmic, so cells growing
by one ratio make a straight line:

```lua
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 3, first = 0.1, wall = 0.002 }
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 3, first = 0.1, wall = 0.002, segments = {8, 12, 4} }
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 3, first = 0.1, wall = {0.002, 0.02, 0.2}, segments = {8, 12, 8} }
```

![Cell thickness against distance from the vehicle, three ways](layers.svg)

- **`wall` only**, four cells a layer (the mesh's `segments = 4`). Across
  the top of the first layer the cells match, 0.067 on both sides; but
  four cells take the second layer from 0.067 to 1.2, growing 2.6 times
  from one to the next. Its last cell, 1.2, is longer than the third
  layer's four could start with and still grow, so they are even, 0.5:
  a drop of 2.4 times at the top of the second layer.
- **`segments = {8, 12, 4}`**: eight cells in the first layer, twelve in
  the second, four in the third. Each layer starts where the one under it
  left off — 0.033 and 0.42 — and the cells grow by 1.5, 1.26 and 1.11:
  one progression from the wall to the far field.
- **`wall = {0.002, 0.02, 0.2}`**: each layer's own first cell. Here the
  second starts at 0.02, thinner than the first's last of 0.033, and the
  third at 0.2. A first cell is whatever you ask: matching the one under
  it or not is up to you.

![Four cells a layer: in section, from the sphere out along the diagonal](layers-wall.png)

![Eight, twelve and four](layers-segments.png)

![Each layer's own first cell](layers-firsts.png)

**What to check:** the line printed for each — its cells along the
diagonal — and the chart. A first cell too thick for its layer is said:
"the first cell of layer 2, … is as thick as the layer is".

**At a fold**, the layer with the patterns — the second — counts more than
its own cells: the blocks it stands in each gap have one side up from the
layer under them and the other along the front, so its `segments` are
also how many cells go across the rows of blocks it inserted, out to the
far field. On the cylinder below, `segments = {8, 2, 3, 5}` puts two
cells across those rows.

## A cylinder: a block in the gap round each rim

```lua
gecko.load_geometry("drum.msh")   -- side 1, top 2, bottom 3, rims curves 101 and 102, far field 4
grid(4, { 1, 2, 3 }, function(p)
  local cap = math.abs(math.abs(p[3]) - 1) < 1e-9
  local rim = math.abs(math.abs(p[1]) - 1) < 1e-9 or math.abs(math.abs(p[2]) - 1) < 1e-9
  if cap and rim then return 1, p[3] > 0 and 102 or 101 end   -- the box's top and bottom edges
  if cap then return 2, p[3] > 0 and 2 or 3 end               -- its top and bottom
  return 2, 1                                                  -- its sides
end)
```

The box's top and bottom edges go onto the rims — **curves** — and its
faces onto the side, the top and the bottom:

![The box's outside on the cylinder](drum-front.png)

Round a rim the front turns by a right angle. Laid a block a face, the
blocks either side of a rim open a gap, which the layers after it spread
across — try it, with `insertions = false`:

![Without the patterns: the corners of the section stretched](drum-plain.png)

With the patterns, the second layer finds the two rims — **loops** of
sixteen edges each, every one a convex fold of 90° — and stands a block
on each edge, in the gap:

```lua
gecko.aero_block{ vehicle = {1, 2, 3}, far = {4}, layers = 4, first = 0.05, wall = 0.002 }
```

> … 682 nodes, 544 blocks; … blocks inserted or merged where the front
> folds: a corner round a loop of 16 edges, a corner round a loop of 16
> edges

![With them: a block in the gap at each rim](drum-blocks.png)

The front then has two more rows of faces at each rim, and every layer
after it two more blocks an edge: 96 + 128 + 160 + 160 = 544. The whole of
it, to the far field:

![The four layers out to the far field](drum-far.png)

And the mesh at a rim — the first cells thin along the side and the top,
round the rim, and the inserted block's cells beyond:

![The mesh round a rim](drum-rim.png)

**What to check:** the message names both loops; 544 blocks; the mesh
has no cell inside out. Its eight worst cells, at 0.02, are at the wall
on the rims, at 45°, 135°, 225° and 315° — where the box's corners are
pulled onto the rims, and its corner face on each cap is squashed nearly
to a triangle; 272 of the 117504 cells are below 0.2. That is the front's
doing, not the layers'.

## A box: where three corners meet

```lua
gecko.load_geometry("crate.msh")  -- sides 1 to 6, edges curves 101 to 112, corners points 201 to 208, far field 7
```

Every edge of a box is a corner, and they meet three at a time at its
eight corners: not loops but **paths** of corners between **nodes** where
three meet. `box.lua` puts each node of the box's outside on what it is
at — a corner of the cube on a point, a node along an edge on a curve, the
rest on the sides; see `crate.lua`.

In section, without the patterns and with them — at each of the four
edges cut through, a block in the gap, as round the cylinder's rims:

![Without the patterns](crate-plain.png)

![With them](crate-blocks.png)

Where three edges meet, the edges' blocks leave a gap of their own, the
size of a corner: a block more fills it, standing on the box's corner
between the three. Cut along the diagonal plane `x = y`, which goes
through four of the box's corners, and seen square on — a fan of
stretched blocks without the patterns, one block in the corner with them:

![Without the patterns: a fan at the corner](crate-plain-corner.png)

![With them: a block in the corner](crate-corner.png)

> … 850 nodes, 680 blocks; … blocks inserted or merged where the front
> folds: corners along 48 edges, meeting three at a time at 8 nodes

48 edges — twelve of the box's, four a box edge — and 8 corners: 96 +
(96 + 48 + 8) + 216 + 216 = 680 blocks.

![The mesh at an edge of the box](crate-mesh.png)

**What to check:** the message; 680 blocks; no cell inside out, the worst
at 0.54.

## Curved blocks: an ellipsoid

```lua
gecko.load_geometry("ellipsoid.msh")  -- vehicle surface 1, half-axes 2, 1, 1; far field surface 2, a sphere of radius 8
grid(4, { 1 }, function() return 2, 1 end)
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 3, first = 0.1, wall = 0.005, segments = {8, 10, 4} }
gecko.set_degree(3)
```

At degree 1 a block is its corners: its edges straight, its faces
bilinear. `gecko.set_degree(3)` makes every block a cubic NURBS volume:
an edge or a face on the vehicle follows it; the top of each layer, on
nothing, is curved as the one under it — `aero_block` made it so, out
from the vehicle; the edges going up stay straight, and each block is
the volume of its faces. The blocks at one end of the ellipsoid, in
section, at degree 1 and 3:

![Degree 1: the block edges are straight](ellipsoid-1.png)

![Degree 3: the vehicle's edges follow it, and the layers' tops follow them](ellipsoid-3.png)

![The blocks at degree 3, the near half cut away](ellipsoid-blocks.png)

The mesh is cut from the curved blocks:

![The mesh at degree 3, in section](ellipsoid-mesh.png)

**What to check:** 288 blocks; at degree 3, 76032 cells, none inside
out, the scaled Jacobian from 0.60. `ellipsoid.lua` writes the blocks as
cubic Lagrange hexahedra, `gecko.export_curved_vtk`, and the mesh,
`gecko.export_vtk`, for ParaView.

**Where it matters: a coarse front.** Cut the box two by two by two, and
the ellipsoid bulges 0.175 beyond its faces between their nodes — more
than the first layer's 0.1; the message says so. At degree 1, the first
layer's top is the faces' corners joined straight, and its cells cross
the vehicle — 5816 of 19008 inside out, in red:

![A coarse front at degree 1](ellipsoid-coarse-1.png)

At degree 3 the first layer's top is curved as the vehicle is, the next
as the first, and no cell is inside out — the scaled Jacobian from 0.64:

![The same at degree 3](ellipsoid-coarse-3.png)

![Its blocks: each layer as curved as the one under it](ellipsoid-coarse-blocks.png)

**Degree 2** is not always enough: on the coarse front, 360 cells inside
out, at the ellipsoid's ends where it is most curved. On the front of
four by four by four, none.

## A half model: curved, and graded across the boundary layer

`aero_tuto.msh` is half a model, cut along its plane of symmetry: the far
field is half a sphere of radius 10, surface 1; the plane, y = 0, is
surfaces 2 (x < 0) and 3 (x > 0); the vehicle stands on it — a cone from
radius 1.5 at its foot to 0.5 at y = 4, surface 4, under a hemisphere of
radius 0.5, surface 5. Curves 7 and 8 are the cone's foot, on the plane;
9 and 11 where it meets the cap; points 3 to 6 where those cross x = 0.

**The front.** The box round the vehicle, its outside on it as before —
except its bottom, which is on the plane: only its rim goes on the
cone's foot, the rest of it is inside the vehicle and goes nowhere
(`place` returns nothing for it). Its top's rim goes on the cone's top,
the rest of its top on the cap, its sides on the cone — see `half.lua`:

![The front on the half vehicle](half-front.png)

**The plane.** `symmetry` names the plane's surfaces:

```lua
gecko.aero_block{
  vehicle = {4, 5}, far = {1}, symmetry = {2, 3}, layers = 4, first = 0.05,
  wall = 0.002, segments = {10, 24, 6, 6},
}
```

The plane is a mirror, not a wall: the field the layers follow is the
whole model's, worked out on the vehicle and the far field with their
mirror images. Each node the layers lay over the plane goes on it —
over the cone's foot, onto the plane; over a point of it, onto the
plane's curve along z; on the last layer, onto the far field's rim — and
the edges and faces between them follow. Seen from beneath the plane:

![The blocks in the plane of symmetry](half-plane.png)

**Curved.** At degree 3 each layer's top follows the one under it, from
the vehicle out — along the plane too — and the blocks round the nose
follow it:

![Curved, cut along x = 0](half-curved.png)

**Graded.** The boundary layer is the first: 0.05 thick, in ten cells
from 0.002. The second is the transition, out to about 2.9: `segments`
gives it 24 cells, so that going on from the first's last cell its
cells grow by 1.18 a cell, and end no thicker than the third layer's
six. Out along the x axis in the plane, from the cone's foot, every cell
is within 1.19 times the one before it:

> 0.002 … 0.009 (the boundary layer, ten cells) · 0.009 … 0.453 (the
> transition, 24) · 0.444 × 6 · 0.444 … 0.532 (the last, six)

![The cells at the cone's foot, in the plane](half-wall.png)

![The mesh in the plane](half-mesh.png)

With `segments = {10, 10, 6, 6}` the transition's ten cells would have to
grow 1.7 times a cell to cross it, and the third layer's first be 2.7
times smaller than the cell under it: more cells where the layer is
thick, or a first cell of its own (`wall` as a list), is how the
transition is set.

**What to check:** 320 blocks — 80 a layer, one on each face of the
front; at degree 3, 132480 cells, none inside out. The worst, at 0.012,
are at the four corners where the box's top is on the cone's top — the
front's corner faces there are flattened against the ring, as the
cylinder's are against its rims.

**The geometry has to be finer than the cells.** On `aero_tuto.msh` as
it came, 79 cells at the cap are inside out at degree 3, whatever the
blocks do: the cap has 60 triangles, and between their corners they sag
from the hemisphere by up to 0.031 — fifteen times the first cell; the
cone's, round it, by 0.017. The mesh follows the wall it is given:

![The geometry as it came: cells inside out over the cap's facets](half-coarse.png)

`refine.py` cuts each triangle of the cone and the cap in sixteen, the
new nodes on the true cone and hemisphere, and writes
`aero_tuto_fine.msh`, which the rest uses. Better still is a geometry
meshed finely to begin with — or exact: `gecko.load_cad` reads one made
from a STEP file.

## Your own vehicle

**Sharp edges have to be curves.** A faceted surface is read as something
smooth: at every node, a normal from the triangles round it. Across an
edge of the vehicle that is one surface on both sides, nothing says it is
an edge, and it is rounded off — by a few hundredths on a box of side two,
as much as the first layer is thick, and the cells along it turn inside
out. Make each side of a sharp edge a surface of its own, and the edge a
curve (in gmsh, a `Physical Curve`); a corner where three meet, a point.
The cylinder and the box here are made so.

**The front.** Any quadrangles on the vehicle: the outside of a box put on
it, as here, or faces laid on it by hand — a patch. Every node of it on
the vehicle, the edges along its sharp edges on its curves.

**What to look at, after.**

- the message: how many blocks, which folds got patterns, and a warning if
  the vehicle bulges between two nodes more than the first layer is thick;
- `gecko.render("x.png", { below = 0, cut = {…} })`: every cell inside
  out, drawn red over everything;
- `gecko.export_vtk("mesh.vtk")` and `gecko.export_fields("fields.vtk")`
  for ParaView: the mesh, and the fields the layers followed.

**A high degree.** `gecko.set_degree(3)` before meshing curves every block:
its edges on the vehicle follow it rather than their chords, and each
layer's top follows the one under it — see the ellipsoid. A front too
coarse at degree 1 can be enough at degree 3. Here, at degrees 2 and 3,
neither the cylinder's mesh nor the box's has a cell inside out, nor the
ellipsoid's on the finer front.

**What it does not do yet.** Where folds of **different kinds** meet — the
inside edge of an L, where an end meets two corners; a step; a fin — no
pattern is laid, and the blocks there are stretched as the front grows.
The message names no loop and no path for them.
