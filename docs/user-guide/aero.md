# Blocking around a vehicle

`gecko.aero_block` fills the fluid between a vehicle and the far field round
it with blocks, **layer by layer**, from the vehicle outwards. It is the
advancing-front method of Claire Roche's thesis; how it is built here, and
what is still to come, is in [the design note](../developer-guide/aero.md),
and [the tutorial](../tutorials/aero/index.md) goes through it on a
sphere, a cylinder and a box, with pictures.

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

| Option       | Default | What it is                                                                 |
| ------------ | ------- | -------------------------------------------------------------------------- |
| `vehicle`    | —       | the vehicle's surface tags                                                 |
| `far`        | —       | the far field's surface tags                                               |
| `layers`     | 4       | layers of blocks, at least two: the first, and the one on the far field    |
| `first`      | —       | how thick the first layer is, in the geometry's units                      |
| `resolution` | 64      | nodes of the field's grid along the far field's longest side               |
| `smoothing`  | 4       | rounds of smoothing on the direction the layers are laid along; 0 for none |
| `insertions` | true    | blocks inserted or merged where the front folds, on the second layer       |
| `wall`       | none    | how thick the first cell off the vehicle is; none for even cells           |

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

The message says which, how many edges, and how many such nodes. Folds
of **different kinds** meeting at a node — the inside edge of an L,
between two corners — are not laid yet: those are laid one block per
face, and so is every fold connected to them.

**The cells near the wall.** A boundary layer wants cells far thinner at
the wall than anywhere else: `wall` is how thick the first one is, and
the cells across the first layer grow from it by the one ratio that fills
the layer. Each layer beyond starts with a cell as long as the last one
under it, and grows by its own ratio to its top: no jump in size from one
layer to the next. How many cells a layer has is its sheet's —
`gecko.set_segments` on one of its edges, or the mesh's `segments` — and
the grading follows whatever it is when the mesh is made.

```lua
gecko.aero_block{ vehicle = {1}, far = {2}, layers = 4, first = 0.1, wall = 0.002 }
gecko.mesh{ segments = 8 }
```

The fields it was steered by can be looked at in ParaView:

```lua
gecko.export_fields("fields.vtk")   -- inner, outer, phi, the direction, and what each node is
```

## What it does not do yet

- **No insertions where folds of different kinds meet.** Round a box or
  a cylinder the patterns are laid; round an L, a step or a fin, the folds
  meet corners with ends, nothing is laid there, and the blocks are
  stretched as the front grows.
- **No curving.** The faces on the vehicle are flat and the vehicle is
  not: where it bulges between two nodes by more than the first layer is
  thick, the mesh puts the face onto the vehicle and the cells of the first
  layer fold. The message says when, and by how much — a finer front, or a
  thicker first layer, until the blocks are curved.
