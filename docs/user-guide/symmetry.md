# Planes of symmetry

Many models are symmetric — an aircraft or a re-entry vehicle about its
middle plane — and so should their blocks and their mesh be. Gecko finds
the planes a model is symmetric about, shows them, and does two things
with one:

- **mirror** a block structure built on one side of the plane, gluing its
  image to it along the plane — the way to block a half model and end up
  with the whole;
- **make symmetric** a block structure that is already whole, moving its
  nodes until each side is the mirror image of the other.

Both are undone by undo, and both go into the script.

## Finding them

```lua
for _, p in ipairs(gecko.symmetry_planes()) do
  print(p.number, p.kind, p.point[1], p.point[2], p.point[3], p.normal[1], p.normal[2], p.normal[3])
end
-- 1  mirror  0 0 0  1 0 0
-- 2  mirror  0 0 0  0 0 1
-- 3  cut     0 0 0  0 1 0
```

Each plane has a number, which the functions below take, and is one of two
kinds:

| kind     | what it is                                                                                                                                        |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| `mirror` | the model is its own mirror image in it: every node of the model reflects onto the model                                                          |
| `cut`    | a flat face of the model, one surface or several in one plane, with the whole model on one side and meeting it square: where a half model was cut |

Mirrors come first. Each one says by how much the model misses being its
own image, `off`, as a share of the model's size; each cut, the
`surfaces` in it.

**How they are found.** The planes tried as mirrors go through the middle
of the model, square to the three axes and to its principal directions —
the directions it spreads most and least along. A plane of symmetry goes
through the middle of what it is a symmetry of, and is square to one of
those directions when they are distinct. A plane is a mirror when every
node of the model reflects to within `tolerance` of the model — 0.5% of its
size unless you say, which is what a coarse faceting sags by:

```lua
gecko.symmetry_planes{ tolerance = 0.001 }   -- stricter
```

In the page, that is the **planes found within** field at the bottom of
the fold, as a percentage: 0.5 unless you change it.

A mirror also pairs the model's **entities**: which surface, curve and
corner is the image of which. That is what the blocks mirrored across it
are classified with. An entity that has none — a seam on one side that
the other side has not got — is left without one; the plane is a mirror
all the same.

A **cut** is a flat face the model meets square all round: a half model
does, along the plane it was cut along, since its other half is its
mirror image. So does the flat end of a cylinder, which is half of one
twice as long; a flat facet of a curved hull does not, and is not listed.

![The half dome the tests use: the far field, cut in half along y = 0, and the three planes found.](img/symmetry-planes.png)

*A half model: a dome standing on the plane it was cut along, inside a far
field cut likewise — here the far field, seen from outside. Its two
mirrors, x = 0 (orange) and z = 0 (blue), and the cut, y = 0 (green).*

## Showing them

```lua
gecko.show_planes()        -- all of them
gecko.show_planes{ 1, 3 }  -- two
gecko.show_planes{ { point = { 0, 0, 0 }, normal = { 1, 1, 0 } } }  -- any plane
gecko.hide_planes()
```

Each is drawn in a color of its own: a tinted sheet a little larger than
the model, outlined, and — brighter — the section where it cuts the model,
which is where the two halves meet. In the page its name hangs at a corner
of the sheet. In the
page, the **Planes of symmetry** fold of the side panel lists them — the
list is drawn up when the fold is opened — with a box to show each.
Showing a plane changes nothing: it is not a step of undo, and it is not
in the script.

A plane gecko did not find goes in the **Another plane** box under the
list: a point on it and its normal, three numbers each. It has the same box
to show it and the same two buttons as a found one.

## Mirroring a half

```lua
gecko.mirror{ plane = 3 }
-- 'mirrored across the plane through (0, 0, 0) square to (0, 1, 0):
--  240 blocks made, 64 nodes in the plane shared, 48 faces glued along it;
--  the images on nothing: the model stops at this plane, ...'
```

Every block gets its image across the plane. The blocks have to be on
**one side** of it: a node within `tolerance` of the plane — a thousandth
of the model's size unless you say — is taken as in it, put exactly in it,
and shared by a block and its image, so the two halves are one structure,
glued along the plane. A node beyond it on either side, and the mirroring
is refused with the nodes that are.

The images keep everything that was said of their blocks: how many
segments each edge is cut into and how it is graded, which nodes are
frozen, which groups each block is in. What they are classified on
depends on what the plane is to the model:

- across a **mirror**, each image goes on the image of what its cell is
  on — a node on the left wing's tip on the right wing's;
- across a **cut**, there is no model on the other side, and the images
  are on nothing. The faces, edges and nodes in the plane that were on its
  surfaces are inside the model now, and come off them too. Load the whole
  model next: the blocks are kept, on nothing, to be classified onto it —
  see [Another geometry under the same blocks](geometry.md#another-geometry-under-the-same-blocks).

![A blocking laid round the half dome by gecko.aero_block, the cut plane shown.](img/symmetry-half.png)

*The half: the blocks `gecko.aero_block` lays round the dome, on the plane
it was cut along — see [Blocking around a vehicle](aero.md#the-options).*

![The same blocking mirrored across the cut: the whole.](img/symmetry-mirrored.png)

*Mirrored across it: the whole, its two halves glued along the plane.*

In the page, the **mirror the blocks** button of a plane's row. The
`tolerance` is the **in the plane within** field at the bottom of the fold,
as a percentage: 0.1 unless you change it.

## Making a blocking symmetric

```lua
gecko.symmetrize{ plane = 3 }
-- 'made symmetric about the plane through (0, 0, 0) square to (0, 1, 0):
--  292 pairs of nodes and 64 in the plane; the farthest moved 0.002,
--  0.015% of the model'
```

For a block structure that is whole but only roughly symmetric. First
gecko works out **which node is the image of which** — not from where the
nodes are, which is only roughly right, but from how the blocks hold
together: a pairing that takes every block onto a block, turned inside
out as a mirror turns it, and that undone is itself. It is grown from one
block and an image tried for it, across faces, block by block. A
structure as regular as a grid is its own image in several ways; the one
kept is the nearest to the reflection in the plane, and each block and
its image have to be on the two sides of it.

Then each node and its image are put halfway between where each is and
where the other's reflection is, and a node that is its own image goes
into the plane. A node on the model is put back on it; a frozen node
stays, and its image goes to its mirror image. Each edge and its image are
given the larger of their two segment counts, and the grading one of them
has.

It is **refused**, and nothing moves, when:

- the blocks are not the mirror image of each other — not the same
  topology on both sides. The message says where it stopped matching:
  *block 12 has block 30 beside it across a face, where its image, block
  41, has nothing*;
- a node is on one thing of the model and its image on another that is not
  that thing's image. Across a cut, a node on the model and its image on
  nothing is as symmetric as the model allows;
- two frozen images are not mirror images of each other;
- two edges that are each other's images are graded differently, or an
  edge across the plane is graded from one end.

In the page, the **make symmetric** button of a plane's row.

## The mesh

The mesh of a symmetric block structure is symmetric as far as the mesher
is, which is up to rounding. When it has to be symmetric to the last
digit, as a solver's symmetry condition wants, make it so:

```lua
gecko.mesh{ segments = 8 }
gecko.symmetrize_mesh{ plane = 3 }
-- 'the mesh made symmetric about the plane ...: 1183 nodes and their
--  images placed'
```

Each mesh node and its image are found by the blocks they are in, and put
exactly at each other's mirror image; a node that is its own image, in the
plane. Or ask for it with the operation: `mesh = true` meshes the result
and makes the mesh exact, `mesh = 8` with eight segments an edge.

```lua
gecko.mirror{ plane = 3, mesh = true }
gecko.symmetrize{ plane = 1, mesh = 8 }
```

In the page, the **then mesh, exactly symmetric** box under the planes.

![A section of the mesh of the whole blocking, at z = 0: the same above and below the plane y = 0.](img/symmetry-mesh.png)

*A section of the mesh, made exactly symmetric about y = 0.*

## What it does not do yet

- **One plane at a time.** A quarter model is mirrored twice, once across
  each plane.
- **Curved cells keep their own shapes.** Above degree 1, a curved cell
  that was given a shape of its own does not carry it to its image, which
  comes out with the default shape.
- **Only blocks are paired.** `mirror` mirrors faces that bound no block
  too, but `symmetrize` pairs blocks, and refuses a node that is in none.
