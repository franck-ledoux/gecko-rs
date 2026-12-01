# Blocking round a vehicle, step by step

Three vehicles, each a step further: a **sphere**, where the layers alone
do it; a **cylinder**, whose rims fold the front and get blocks of their
own; a **box**, whose edges meet three at a time at its corners. Each has a
script beside this page that does every step and draws every picture
here, so what you see is what gecko does — run it, change it, and compare.

What every option does is in [the user guide](../../user-guide/aero.md),
and how it is built in [the design note](../../developer-guide/aero.md).

## Running the scripts

Everything is in `docs/tutorials/aero/`: the three geometries, the three
scripts, and `box.lua`, which they share.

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
under it, and grows to its own top. Six cells a layer here — set by the
mesh's `segments`, or one layer's own with `gecko.set_segments` on one of
its edges: the grading follows whatever it is when the mesh is made.

![The mesh in section, colored by quality](sphere-mesh.png)

Closer to the wall — the vehicle's own cells, the quadrangles of the far
half of the sphere seen through the hollow, on the left; the first layer's
thin cells along it; then the cells growing outwards:

![The cells thinning towards the wall](sphere-wall.png)

**What to check:** `gecko.quality()` — 62208 cells, none inside out, the
scaled Jacobian from 0.85 up. Green is good, red bad, on every picture of
the mesh.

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
its edges on the vehicle follow it rather than their chords. Here, at
degrees 2 and 3, neither the cylinder's mesh nor the box's has a cell
inside out.

**What it does not do yet.** Where folds of **different kinds** meet — the
inside edge of an L, where an end meets two corners; a step; a fin — no
pattern is laid, and the blocks there are stretched as the front grows.
The message names no loop and no path for them.
