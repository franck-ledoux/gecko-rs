# Blocking around a vehicle

`gecko.aero_block` fills the fluid between a vehicle and the far field round
it with blocks, **layer by layer**, from the vehicle outwards. It is the
advancing-front method of Claire Roche's thesis; how it is built here, and
what is still to come, is in [the design note](../developer-guide/aero.md),
and [the tutorial](../tutorials/aero/index.md) goes through it on a
sphere and a half vehicle, with pictures.

```lua
gecko.load_geometry("capsule.msh")      -- the vehicle, and the far field round it
-- ... faces on the vehicle: a patch laid on it, or the outside of a blocking
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 4, first = 0.05 }
```

## What it needs

- **A geometry with both surfaces in it**: the vehicle, and the far field
  — a sphere, a box, an ellipsoid round it. Each is named by its surface
  tags; a merge of several surfaces is named by its own tag.
- **Sharp edges as curves.** A faceted surface is read as something
  smooth, and an edge inside one surface is rounded off — by as much as a
  first layer is thick, and the cells along it turn inside out. Each side
  of a sharp edge a surface of its own, the edge a curve, a corner where
  three meet a point.
- **Quadrangles on the vehicle**, which are where the blocks start: every
  face on the outside of the model that is classified on the vehicle. Two
  ways to have them:
  - **a patch** laid on the vehicle — faces with no block either side;
  - **the outside of a blocking** put on it — a box round the vehicle, cut
    into a grid and its outside put on the vehicle: its outer faces laid
    down on it with `{ down = true }` when the vehicle is one smooth
    surface, or node by node onto its corners, curves and surfaces when it
    has sharp edges — as [the tutorial](../tutorials/aero/index.md) does.
    Those blocks are inside the vehicle, not in the
    fluid, and **they are taken away** once the layers are laid: while they
    stay, the faces on the vehicle have a block on each side and are taken
    for the inside of the model. The message says how many went; undo puts
    them back.

## The options

| Option       | Default | What it is                                                                                                 |
| ------------ | ------- | ---------------------------------------------------------------------------------------------------------- |
| `vehicle`    | —       | the vehicle's surface tags                                                                                 |
| `far`        | —       | the far field's surface tags                                                                               |
| `layers`     | 4       | layers of blocks, at least two: the first, and the one on the far field                                    |
| `first`      | —       | how thick the first layer is, in the geometry's units                                                      |
| `resolution` | 64      | nodes of the field's grid along the far field's longest side                                               |
| `smoothing`  | 4       | rounds of smoothing on the direction the layers are laid along; 0 for none                                 |
| `insertions` | true    | blocks inserted or merged where the front folds, on the second layer                                       |
| `wall`       | none    | how thick the first cell off the vehicle is; none for even cells — or a list, the first cell of each layer |
| `symmetry`   | none    | the surfaces of the planes the model is cut along — one, two or three: mirrors, not walls                  |
| `segments`   | none    | how many cells across each layer — one number, or a list of one a layer; none leaves it to the mesh        |

## What it does

1. **Two distances** at every node of a grid over the far field's box —
   from the vehicle, and from the far field — exact, from the triangles;
   and the share of the way between them, `φ`, 0 on the vehicle and 1 on
   the far field. The grid tells the fluid from the inside of the vehicle
   and from beyond the far field on its own; no surface is asked which way
   it faces.
1. **The first layer**, `first` out from the vehicle along the faces'
   normals, then put at that distance from it exactly.
1. **The others**, each node following the direction of `φ` — smoothed —
   to the layer's level: even steps of `φ` from where the first layer got
   to, the last one on the far field and classified on it.

Where the front **folds** — round the rim of a cylinder, along a groove,
round the edge of a plate — blocks laid one per face either open a gap or
crush into each other. With `insertions`, the second layer lays patterns
there instead:

- a **corner**, a convex fold of 45° to 135°: a block standing on each
  edge of the fold, in the gap;
- an **end**, a concave one: the two faces at each edge merged into one
  block;
- a **reversal**, a fold of 135° or more, the front turning right back:
  two blocks round each edge.

Where three folds of one kind meet at a node it lays one more:

- three corners — a box's corner seen from outside: a block filling the
  corner, between the blocks of its three edges;
- three ends — a box's corner seen from inside: the three faces there
  made one block.

And where **two corners meet an end** — at the top and the bottom of the
inside edge of an L, a step or a fin — one block fills the corner between
the end's block and the two corners'. The corners' blocks start one edge
on from there, and that block takes their place on the first edge of
each. It is GMDS's two-corners-and-an-end pattern; the corners and the
end are then laid together, round the whole outline.

Where **a corner meets two ends** — at the foot of a box standing on a
plate, or of a fin's leading edge — one block stands on the plate, on the
face between the two ends, and rises to the next node up the corner. The
corner's own blocks start from there. It is GMDS's
corner-and-two-ends pattern. Round a box on a plate, its top's corners,
its upright edges and the ends round its foot are all laid together.

Where **two corners meet two ends**, in turn — where two bars cross, one
laid on the other, at the corners of the square they touch on — two
blocks fill the valley between the two corners, each standing on a face
beside one of them. It is GMDS's two-corners-and-two-ends pattern.

Where **three corners meet three ends**, in turn — a tower standing in
the inside corner of an L — one block fills the corner between the three
corner edges, cut off over each end. It is GMDS's
three-corners-and-three-ends pattern.

Where a **reversal meets two corners or two ends** — at the top and the
root of a sharp edge, a thin fin's leading edge standing on a body — two
blocks close the tip, round the edge's end, and two stand on the body at
its root, up the edge. They are GMDS's two-corners-and-a-reversal and
two-ends-and-a-reversal patterns.

The message says which, how many edges, and how many such nodes. Folds
meeting in any other mix are not laid: those are laid one block per face,
and so is every fold connected to them.

**A layer too thick for its folds.** The patterns' nodes go out along
straight lines of their own, a layer thick. When the second layer is
thick for the vehicle's folds — three layers out to a far field ten
times the vehicle, round an L two across — those lines cross, and a
block comes out twisted or the layers on it cannot be laid. The layers
are then laid again from the second without the patterns, and the message
says so: more `layers` make the second one thinner.

```lua
gecko.aero_block{ vehicle = {2, 3, 4, 5, 6, 7, 8, 9}, far = {1}, layers = 8, first = 0.1 }
-- '... blocks inserted or merged where the front folds: corners and ends
--  along 38 edges, two corners meeting an end at 2 nodes'
```

**The cells near the wall.** A boundary layer wants cells far thinner at
the wall than anywhere else: `wall` is how thick the first one is, and
the cells across the first layer grow from it by the one ratio that fills
the layer. Each layer beyond starts with a cell as long as the last one
under it, and grows by its own ratio to its top: no jump in size from one
layer to the next — unless that cell is too long for the layer, its cells
then having to shrink outwards, and they are even instead.

```lua
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 4, first = 0.1, wall = 0.002 }
gecko.mesh{ segments = 8 }
```

How many cells each layer has is `segments`, from the vehicle out: more
in a layer, and its last cell is thinner, which the next goes on from.
And `wall` as a list is the first cell of each layer — those past its end
go on from the layer under them:

```lua
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 3, first = 0.1, wall = 0.002, segments = {8, 12, 4} }
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 3, first = 0.1, wall = {0.002, 0.02, 0.2} }
```

A first cell as thick as its layer is said in the message. Without
`segments`, a layer's cells are its sheet's — `gecko.set_segments` on one
of its edges, or the mesh's `segments`. Where the front folds, the second
layer's `segments` are also how many cells go across the rows of blocks
it inserted, all the way to the far field: those blocks have one side up
from the layer under them and the other along the front. The
[tutorial](../tutorials/aero/index.md#segments)
draws the cells two ways.

**A half model.** Cut along a plane of symmetry, the model's far field
and vehicle stop at the plane, and `symmetry` names its surfaces — all
in one plane, or it is refused:

```lua
gecko.aero_block{ vehicle = {4, 5}, far = {1}, symmetry = {2, 3}, layers = 4, first = 0.05 }
```

The field is then the whole model's, worked out on the vehicle and the
far field with their mirror images: the plane is a mirror, not a wall.
The front stops at the plane, its edges there on the vehicle's curves
where it meets the plane. Each node the layers lay over the plane goes
on it: over such a curve, onto the plane's surface beside it; over a
point of it, onto the plane's curve from there; on the last layer, onto
where that meets the far field. The edges and faces between them follow.
See the [tutorial](../tutorials/aero/index.md#example-2-a-half-vehicle).

**A quarter model, or an eighth.** Cut along two planes of symmetry at
right angles — or three — `symmetry` names the surfaces of all of them,
in any order: they are sorted into planes, each surface flat. The field
is worked out on the vehicle and the far field with their images across
each plane and each pair of them, and the nodes over a plane go on it as
above; over the curve two planes meet along, onto that curve.

```lua
gecko.aero_block{ vehicle = {4}, far = {1}, symmetry = {2, 3}, layers = 3, first = 0.1 }
```

Planes not at right angles, a surface not flat, or more than three
planes are refused, and said.

**Curved layers.** At a degree above 1 — `gecko.set_degree(3)` — the
blocks are curved: their edges and faces on the vehicle follow it. So do
the layers: `aero_block` makes the top of each one, on nothing, as curved
as the one under it — the first's at `first` from the vehicle all over,
the next ones along the field. Where a fold's patterns put nodes beside
the field's way, the layer is the one under it moved, keeping its bend.
The edges going up from the second layer follow the field's way too,
bending as it does round the vehicle, rather than being chords; the
first layer's go straight out from it.
On a front too coarse for the first layer at degree 1, the cells then
need not fold; see the
[tutorial](../tutorials/aero/index.md#the-degree). At
degree 1 it changes nothing.

A curved face only comes near the vehicle, and the mesh's points on the
vehicle are put onto it. The points inside the cells next to it are
moved with them, by as much where they touch it and less further away,
so the cells along the wall stay the right way out even where a coarse
front's quadratic faces miss the vehicle by more than a cell is thick.

The fields it was steered by can be looked at in ParaView:

```lua
gecko.export_fields("fields.vtk")   -- inner, outer, phi, the direction, and what each node is
```

## What it does not do yet

- **GMDS's mixes only.** Where corners and ends meet — two and one, one
  and two, two and two, three and three — or a reversal meets two corners
  or two ends, the patterns are laid. Any other mix is laid a block a
  face, and the blocks are stretched as the front grows. The folds next to
  a mixed node must run on at least one edge before they turn again, and
  at a foot or a root the body needs a face between the two ends, off
  every other fold.
- **The second layer has to be thin for the patterns**: no thicker than
  the front's faces are wide. Round a box on a plate, with cells a
  quarter to a half across, 40 layers lay the patterns and 16 do not.
  Where they do not fit, the layers are laid without them, and the
  message says so.
- **Straight at degree 1.** Where the vehicle bulges between two nodes
  by more than the first layer is thick, the cells of the first layer
  fold at degree 1: a block is its corners, and the vehicle rises above
  the first layer's flat top. `aero_block` says when, and by how much,
  and so does `gecko.mesh` when its cells are inside out. At degree 2
  or more the layers are curved and they do not.
- **The cells a fold's patterns insert are not curved**, nor the ones
  over them in the layers beyond, nor their edges going up: the
  patterns' nodes are put along straight lines of their own, not where
  the field leads. Put onto the layer's level of the field, those cells
  turn others inside out.
