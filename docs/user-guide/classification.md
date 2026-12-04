# Classification

A block structure is meant to follow a geometry. **Classification** says
which part of the geometry each part of the blocking is attached to: a node
on a corner of the model, an edge along a curve, a face on a surface. It is
what the mesh follows: a cell on nothing is meshed where its corners put
it, a cell on the model is meshed on it.

A classified node stays on what it is classified on. Dragged, a node on a
surface slides over that surface; a node on a corner does not move at all.

## What it does to the mesh

One box round a cylinder, meshed with 8 segments, classified four ways:

![The box, on nothing: its mesh is a box.](img/class-nothing.png){ width="49%" }
![Its four bottom corners on the bottom rim.](img/class-bottom.png){ width="49%" }

![All eight corners on the two rims: the mesh is the cylinder.](img/class-rims.png){ width="49%" }
![The same from above, by quality: four poor cells at the corners.](img/class-rims-top.png){ width="49%" }

| classified                       | curves followed | mesh off the skin by | worst cell |
| -------------------------------- | --------------- | -------------------- | ---------- |
| nothing                          | 0 of 3          | 0.564                | 1.00       |
| the four bottom corners on a rim | 1 of 3          | 0.564                | 0.14       |
| all eight corners on the rims    | 3 of 3          | 0.000                | 0.14       |
| the same, and a fun sheet        | 3 of 3          | 0.000                | 0.71       |

Only **nodes** were put anywhere. Every edge and face followed from them:
the edges between two corners on a rim went on the rim, the faces between
the rims on the wall, the top and bottom on the discs — and the mesh of
each cell went with it. With the bottom corners alone, the bottom follows
the cylinder and the top stays the box's.

The rims put the box's corners **on** the boundary, where the wall and the
disc meet in a straight line through the corner cell: the four red cells
above, a scaled Jacobian of 0.14. A layer along the wall moves the corners
off it — a [fun sheet](fun-sheets.md), and the worst cell is 0.71:

![With a fun sheet along the wall, from above.](img/class-fun-top.png){ width="49%" }

## With the mouse

|                           |                                               |
| ------------------------- | --------------------------------------------- |
| click a node              | pick it, or put it out again                  |
| hold `W` and drag         | catch every handle inside the band            |
| drag a picked handle      | move every picked node with it                |
| `A`                       | put the picked nodes on the picked entities   |
| `K`, or the magnet button | put the whole blocking on whatever is nearest |
| `L`                       | lock the picked nodes, or let them go         |
| `U`                       | take the picked cells off the geometry        |

A cell of the blocking and the entity it goes onto sit at the same pixels.
Point first: the one a click would take glows and is named in the readout
— see [the halo](interface.md#the-halo). A curve is reached within a few
pixels of it, whatever the model measures.

A node **dropped** near the model takes hold of it: drag a corner onto a
surface, let go, and it is classified on that surface and pulled onto it.
How near is **snap** in the settings panel.

### The fast way onto a model

`K` puts the whole blocking on whatever is nearest, which is right until it
is not: a corner of a box can be nearer the wall than the rim it is meant
to follow. `A` says where things go. For the cylinder, per rim:

1. **Catch the four corners**: hold `W` (or shift) and drag a band round
   them. It takes everything inside, the handles on the far side included —
   easiest in the X, Y or Z view, where the model is seen flat on.
1. **Pick the rim**: `M` to aim at the geometry, then click it. A curve wins
   over the surfaces it bounds.
1. **`A`**: the four go on the rim and are projected onto it, each to its
   nearest point.

It is one step of undo, and both selections are let go afterwards. `Esc`
lets go of them by hand.

### Reading it off the screen

Nodes, edges and faces each take one of three colorings, from their own
box in the drawer: **uniform**, **id** (a color per cell), or **class** — a
color per kind of thing it is on:

|              |                       |
| ------------ | --------------------- |
| on a corner  | pink                  |
| on a curve   | magenta               |
| on a surface | violet                |
| on nothing   | the group's own color |

`H` shows them. A **frozen** node is drawn as a cube rather than a ball, in
whatever color the coloring gives it. The readout counts the nodes on the
model, which is what you are working towards.

## From a script

```lua
gecko.load_geometry("part.msh")
gecko.box_geometry()                       -- one block, standing clear of the shape
gecko.classify()                           -- everything near enough, as K
gecko.classify_node({a, b, c, d}, 1, 205)  -- four nodes on curve 205, as A
gecko.classify_edge(e, 1, 205)             -- an edge, by hand
gecko.classify_face(f, 2, 7)               -- a face on surface 7
```

`classify{ tolerance = 0.02 }` does the whole blocking at once; the
tolerance is a **share of the geometry's size**, not a length. Every
`classify_*` takes one id or a list.

## The rules

**A node** is classified by proximity, dimension by dimension, stopping at
the lowest dimension with anything inside the tolerance — a node near a
corner of the model goes on the corner, not on the curves or surfaces
through it — and is then **pulled onto** what it is on.

**An edge** is never classified by proximity. It goes on the
lowest-dimensional entity holding both its ends' classifications:

| its two ends                     | the edge                                              |
| -------------------------------- | ----------------------------------------------------- |
| on one curve                     | that curve                                            |
| on two curves of a surface       | that surface                                          |
| sharing nothing                  | nothing                                               |
| one on nothing, one on the model | what it already had, if that end agrees; else nothing |
| both on nothing                  | nothing                                               |

**A face** goes on what its four edges agree on — and only where that
surface **is**: a face across a hole has every edge on the surface round
the hole and none of the surface under it. So a face is also measured:
from its middle, the nearest point of the surface has to lie along the
face's normal. A face over a hole, or in front of a wall, is on nothing.

**Inside the blocking**, an edge or face is on nothing, whatever its ends
are on: a face with a block on each side is in the material, and every
entity of the geometry is on its boundary.

Two more rules keep a long session on the model:

- **A cell keeps what nothing contradicts.** An edge with one end let go —
  a pillow draws nodes into the material — keeps its curve until the other
  end disagrees.
- **Nothing is handed out on partial evidence.** A cell on nothing stays
  there until its whole boundary agrees.

All of it is redone after anything that touches the model, and costs
little: it reads which entity contains which, and measures nothing but the
faces.

!!! warning "A rule that can surprise"
    An edge whose two ends are the two ends of one curve goes on that
    curve, even when it is a straight chord across a gap the curve goes
    round. On a U-shaped curve, the edge across the mouth of the U is put
    on the U — and a sheet or a smoothing that moves its nodes then has
    nowhere to take them. Put such an edge where it belongs by hand, on
    the surface it lies in: `gecko.classify_edge(e, 2, s)`.

## On several entities at once

An edge can run along **two curves**, across the corner where they meet,
and a face across **two surfaces**. Inference never says so; it is said by
hand, as a list:

```lua
gecko.classify_edge({514, 5889}, 1, {2, 4})   -- along curves 2 and 4
gecko.classify_face(4609, 2, {2, 3})          -- across surfaces 2 and 3
gecko.classify_node(n, 1, {2, 4})             -- an end, sliding along both
```

The list is named once, as a [composite](faces.md), and the status line
says it: `side 1 (curves 2, 4)`, `patch 2 (surfaces 2, 3)`. Put the ends on
first, then the edge, then the face: what a cell's boundary does not
already allow is refused.

### Laying a face down

A face put on a surface usually **covers** it, its corners on the
surface's rim and its sides along it. `{ down = true }` puts them all
there at once — each corner onto a corner of the rim within the snap
tolerance, or else onto the rim curve it is nearest, and each side along
the curve its ends share:

```lua
gecko.classify_face(512, 2, {2, 3}, { down = true })
```

`A` on picked faces does this. With the mouse: `M`, click every curve or
surface the face spans, then `A`.

## Moving, freezing, letting go

Dragging a picked handle moves every picked node by the same offset, each
along what it is on; a frozen one stays, and the readout says how many.

**Frozen** nodes do not move — not for a drag, a classification or a
smoothing — until thawed. A move of one is refused, not ignored.

```lua
gecko.freeze_node{a, b, c}      -- and gecko.thaw_node
gecko.unclassify_node(n)        -- off the model: it stays where it is
gecko.unclassify_edge({514, 5889})
gecko.unclassify_face(512)
```

Dragging a classified node away does not free it; `U` or `unclassify_*`
does. An edge or face taken off is **kept** off until it is put somewhere
by hand or `classify()` decides everything again. A face on the wrong
surface needs no taking off: pick it, pick what it should be on, `A`.

## When the blocks change

**A cut** gives the pieces what was cut: an edge on a curve becomes two
edges and a node on that curve, the node pulled onto it. A face cut from
one on a surface is on that surface — unless the piece lies over a hole,
and then it is on nothing.

**A pillow** leaves a copy of each node where it was, on what it was on,
and draws the original in, sliding on what the cells still beside it are
on — see [Pillowing](pillowing.md#what-happens-to-the-classification).

**A node made** where there is nothing to inherit — inside a pillow, say —
is offered to the nearest entity within the reach the last `classify` was
given. A block you have just made is left alone however exactly it sits on
the model: dropping a cube on a geometry is not a statement that it
follows it.

Blocks themselves are not classified.
