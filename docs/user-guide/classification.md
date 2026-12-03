# Classification

A block structure is meant to follow a geometry. **Classification** is the
statement of which part of the geometry each part of the blocking is attached to: a
corner of a block on a corner of the model, an edge along a curve, a node
free to slide over a surface.

Once a cell is classified, it stays there. Moving a node classified on a
surface slides it over that surface; moving one classified on a corner does
not move it at all, its entity being a single point.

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

A press and release on a handle without moving it is a pick; anything
further is still a drag. Locking and unclassifying are things you *say*
about a node, so one has to be nameable without being moved.

A cell of the blocking and the cell of the model it goes onto sit at the same
pixels, which is what makes both clicks awkward. Point first: the one a click
would take glows and is named in the readout — see
[the halo](interface.md#the-halo).

A geometric curve is reached within a few **pixels** of it, whatever the model
measures. It used to be a tenth of a world unit, which is no tolerance at all:
on a model a hundred units across it made a curve thinner than the line drawn
for it, and on a model one unit across it swallowed the surface behind it.

### The fast way onto a model

`K` puts the whole blocking on whatever is nearest, which is right until it
is not: the corners of a box round a cylinder are nearer the tube than the
circle they are meant to follow. `A` is how you say where they go.

For a cylinder, per circle:

1. **Catch the four corners.** Hold `W` — or shift — and drag a band round
   them. It takes everything *inside* it, including the handles on the far
   side of the model, which is what you want when the four you are after
   are the four at the bottom. Clicking them one by one does the same
   thing, and either adds to what is already picked.

   The band is read through the camera of the pane it was **begun** in, so
   it works in the X, Y and Z views as well as in the 3-D one — and in
   those, where the model is seen flat on, it is usually easier to see
   which four you are catching.

1. **Pick the circle.** `M` to aim at the geometry, then click it. Curves
   are pickable now, and a curve wins over the surfaces it bounds.

1. **`A`.** All four go on that curve and are **projected onto it** — each
   to its own nearest point, which for the corners of a box is the four
   points at 45°, 135°, 225° and 315°.

Both selections are let go afterwards, because the next four corners and
the next curve are the next gesture. It is one command and so **one step of
undo**, and the edges and faces above those nodes settle once rather than
four times.

The two selections are held at the same time and survive `M`: they are made
in different modes and used together. `Esc` is how you let go of both.

### Reading it off the screen

Nodes, edges and faces each take one of **three colorings**, from their own
box in the drawer:

|             |                                                 |
| ----------- | ----------------------------------------------- |
| **uniform** | one color for the group, from its swatch        |
| **id**      | a color per cell, from its stable name          |
| **class**   | a color per *kind* of thing it is classified on |

The third is the classification one, and it is four colors rather than one
per entity:

|              |                       |
| ------------ | --------------------- |
| on a corner  | pink                  |
| on a curve   | magenta               |
| on a surface | violet                |
| on nothing   | the group's own color |

`H` shows them, read off the theme so the card cannot come to disagree with
the screen.

## What keeps itself up to date

Three rules, and between them they are why a long session does not quietly
come off the model.

**A cell keeps what nothing contradicts.** An edge is classified from its
two ends and a face from its four edges, but neither is *cleared* because
one of them went quiet: the ones still speaking have to disagree first. An
edge with nothing classified at either end is a different matter — that is
the inside of the model, where a pillow draws nodes in and an extrusion
raises them — and it does give up what it had.

**Nothing is handed out on partial evidence.** A cell that was on nothing
stays on nothing until its whole boundary agrees: the diagonal of a face
has one end on a curve too, and it is not on that curve.

**A node made among nodes that are on the model is judged by where it is.**
A cut inherits what the edge it cut was on, which costs nothing and is
exact — but a node made where there was nothing to inherit used to land on
the geometry claiming nothing, and everything through it was cleared. Such
a node is now offered to the nearest entity within the reach the last
[`classify`](#putting-the-blocking-on-the-model) was given. A block you have just
**made** is left alone, however exactly it sits on the model: dropping a
cube on a geometry is not a statement that the cube follows it.

The three are a **ramp**: the lightness falls and the hue turns the same
way all along it, so they read as one family while staying far enough apart
to be told at a glance. They were three violets of one hue until 0.1.2, and
nobody could tell a corner from a curve — measured in OKLab, the nearest
pair of them was 11 units in the dark theme and 6 in the light, against 22
and 20 now. Each is also kept clear of the color an unclassified cell
wears, which the old deep violet was 7 units from.

!!! note "Why not the color of the entity itself"
    It was, and it was a mistake. A block face painted the color of the
    very surface it is classified on, and then drawn on top of that surface, is two
    things nobody can tell apart — and on a cylinder, where every face of
    the bounding box is classified on some surface, the whole blocking disappeared
    into the geometry.

    What you read off this coloring is whether the blocking has taken
    hold of the geometry, and that is a question with four answers.

A **frozen** node is drawn as a **cube** rather than a ball, in whatever
color the coloring gives it. Being out of play is not a kind of
classification — it is a thing about the cell — so it is said with the
shape of the handle, which leaves the color free to go on saying what the
node is classified on or which node it is. It was a gray of its own until 0.1.2, and
gray hid the two things the coloring is there for. It cannot be dragged at
all — letting it be dragged and having the
kernel refuse would show it moving and snapping back, which reads as a bug
rather than as a locked node.

The readout counts how many nodes are on the model, which is the thing you
are working towards.

## Putting the blocking on the model

The usual order is: [box the geometry](geometry.md#a-box-round-it), pull the
box roughly onto the shape, then classify.

```lua
gecko.load_geometry("part.msh")
gecko.box_geometry()   -- one block, standing clear of the shape
...                    -- drag its corners onto the model
gecko.classify()       -- and pin what is near enough
```

`classify(tolerance=0.02)` does the whole blocking at once. The tolerance is
a **share of the geometry's own size**, not a length: a figure in millimeters
is right for exactly one model.

There is a second way in, and it is the one you use with the mouse: **a node
dropped near the model takes hold of it**. Drag a corner onto a surface, let
go, and it is classified on that surface and pulled onto it.

## How a node is classified

By **proximity**, dimension by dimension, stopping at the lowest dimension
with anything inside the tolerance. A node near a corner of the model is put
on the corner — not on the three curves through it, nor on the surfaces, all
of which are just as near.

Then it is **pulled onto** what it was classified on. Saying a node is on a
corner and leaving it a millimeter away would be a label rather than a fact.

## Inside the blocking

An edge or a face **inside** the blocking is on nothing, whatever its ends
are on: a face with a block on each side, and an edge every face round
which is one. They are in the material, and every entity of the geometry
is on its boundary.

The ends cannot tell. A block sliced off-centre along a cylinder has a
chord across the inside where the cuts meet, with both ends on the wall —
and an edge with two ends on the wall goes on the wall. Pulled onto it,
the two blocks either side fold over the same part of the wall, and the
mesh inside them turns inside out.

## How an edge is classified

Never by proximity. An edge goes on the **lowest-dimensional entity
containing both its ends' classifications**:

| Its two ends                   | The edge                                                                    |
| ------------------------------ | --------------------------------------------------------------------------- |
| on one curve                   | that curve                                                                  |
| on two curves of a face        | that face                                                                   |
| sharing nothing                | nothing                                                                     |
| one unclassified, one speaking | **what it already had**, if that end agrees — and nothing if it had nothing |
| neither classified             | nothing                                                                     |

The fourth row is what keeps a long session on the model: an operation that
rightly lets go of a node — a pillow draws four of them into the material —
used to wipe every edge that touched one, though none of those edges had
moved. What a cell was told stands until something contradicts it. The last
row is the other side of that: an edge with nothing at either end is inside
the model, and keeping what it used to follow is what tears a mesh out
through the surface.

The rest is what keeps an edge coherent with its own corners, which
proximity cannot. Sampling one point of an edge can land it on a curve neither of its
endpoints touches — a diagonal across a face passes nowhere near any curve,
and a search from its midpoint would say "surface" for the right reason by
luck and "curve" for the wrong reason just as often.

It costs nothing to keep up to date, so it is redone after **anything** that
touches the model: two table lookups and an intersection per edge, and no
geometry is measured.

!!! note "What contains what is read, not measured"
    A corner is on a curve when its own node *is* one of the curve's nodes; a
    curve is on a surface when every one of its nodes is one of the
    surface's. Integer set membership — no tolerance, nothing ambiguous.

    `$Elements` states nowhere which curve bounds which surface, so this has
    to be recovered, and it is recovered the way the C++ does it. It assumes
    the faceting is **conformal**: a curve's nodes are the same node numbers
    as its bounding surface's. True of any `.msh` gmsh wrote from one CAD
    model; false of one assembled from parts meshed separately, where it
    reports fewer containments and never wrong ones.

## How a face is classified

The same way, from its four edges, and with one thing an edge does not
need: a face is on a surface only where the surface **is**. Its four edges
can all be on a surface that has a hole in the middle, and the face across
the hole has every boundary that allows the surface and none of it under
it.

So the face is measured. From its middle to the nearest point of the
surface, the way has to run along the face's normal, give or take 60°:

- a face **on** a curved surface is a flat quadrangle across it, and its
  middle is off the surface by a sag, along the normal;
- a face **over a hole** has its nearest point on the rim, sideways;
- a face **in front of a wall** has its nearest point straight ahead,
  sideways too.

The last two are on nothing.

A coarse face across a **bend of a flat surface** — one block over a
quarter of an annulus in the top of a curved wall — has its corners'
middle inside the bend, beside the surface in the surface's own plane, and
would read as in front of a wall. So when the corners' middle fails, the
face is measured again from where it will lie: the middle of the patch on
its four sides, each side's middle put on the curve or surface the side is
on. Its sides run along the arcs, and that middle is on the surface. A
face over a hole fails both ways, its sides running round the rim.

A face cut from one that was on a surface —
the half of it that lies over the hole — is let go the same way.

That is what makes the chord up a chimney pillowable. The face between the
slab and the chimney is crossed by the chord, and its corners take it with
them as they go in: on the slab's top, they would have to stay on a surface
that is only outside the rim, and the pillow would be refused.

## On several entities at once

An edge of a shell often runs along **two curves** — across the corner
where they meet — and a face across **two surfaces**. Inference never says
so: the diagonal of a face has the same two ends as the side beside it, and
a cell is only ever *given* one entity. So it is said by hand:

```lua
gecko.classify_edge({514, 5889}, 1, {2, 4})   -- along curves 2 and 4
gecko.classify_face(4609, 2, {2, 3})          -- across surfaces 2 and 3
gecko.classify_node(n, 1, {2, 4})             -- an end, sliding along both
```

The several are named once, as a [composite](faces.md), and the cell is put
on that. The same list in any order is the same composite, and the status
line prints it by what it is made of:

- `side 1 (curves 2, 4)` for curves,
- `patch 2 (surfaces 2, 3)` for surfaces.

It is **kept** for as long as the cell's boundary allows it: an edge whose
ends are on curve 2, curve 4 or a corner of either, a face whose edges are
each on something inside surfaces 2 or 3 — and an edge on curves 2 and 4
lies inside surfaces 2 and 3 when each curve bounds one of them, though no
single surface holds both. What the boundary does **not** already allow is
refused, saying what the ends or edges are on: the next settling would take
it straight back. Put the ends on first, then the edge, then the face.

### Laying a face down

A face put on a surface usually **covers** it: its corners belong on the
surface's rim and its sides along it. Saying so puts the lot there at once:

```lua
gecko.classify_face(512, 2, {2, 3}, { down = true })
```

Each corner goes to the nearest point of the rim — onto a corner of the rim
if one is within the snap tolerance, or else onto the rim curve it landed
on — and each side onto the curve its two ends share, or onto the two
curves meeting at a corner of the rim that its ends are on, taken as one.
The rim is the curves on which exactly one of the surfaces lies, so the seam
between two of them is inside it. `A` on picked faces does this.

With a [merged](geometry.md#merging-pieces-of-it) geometry it is one
gesture for the whole of a side of the blocking: on a shell whose rim is
curves 2 and 4 and whose inside is surfaces 2 and 3, merged, the bottom face
of the box laid down on surface 2 takes its four corners onto the rim and its
four sides along it.

With the mouse it is the same `A` as for nodes. Press `M` and click every
curve (or surface) it spans, then press `A` with the cells picked: nodes if
any are picked, else the edge whose sheet is lit, else the picked faces. The
entities have to be of one dimension, and the button stays grey until they
are.

What is built **inside** such a cell follows it. A pillow opening onto a
face on surfaces 2 and 3 draws that face's corners in along the patch, and
the faces and edges it leaves in that plane have ends that are themselves on
the patch, with nothing else holding them all: those go on the patch too.
Ends that merely *touch* a composite — two corners at the ends of a side —
never give a cell that side.

[`classify()`](#putting-the-blocking-on-the-model) decides everything
again, and that includes these.

## Cutting something that is classified

Cut an edge lying on a curve and you get **a node and two edges, all three
on that curve** — and the node is *pulled onto* it, not merely labeled with
it. On a curve that bends between the edge's two ends, the straight middle
of the edge is nowhere near the curve, and leaving the node there would be
the same empty label a classification without a projection always is.

Cutting a face does the same one dimension up: the edge and the two faces
that replace it are on whatever the face was on.

!!! note "Written down for the node and the new edge"
    Those two are the ones nothing else could work out. A node has no
    boundary to infer from at all. A new edge across a face has both ends
    on that face's boundary, and a boundary shared with whatever else it
    bounds says nothing about which side of it the edge is on — which is
    exactly the cylinder's end disc.

    The halves follow from the rule already there: they have the inherited
    cell at one end and an old corner at the other, and those agree.

Where the boundary is **not** fully classified the inference says so rather
than guessing: cut a face with an unclassified edge and the pieces are on
nothing. A face whose boundary is not on the model is not on the model.

## Moving them together

Dragging a handle that is picked moves **every** picked node by the same
offset; dragging one that is not moves it alone and leaves the selection
where it is.

What each node does with that offset is its own business, exactly as for a
drag of one: a node on a curve slides along that curve, a node on a surface
over that surface, a node on nothing goes where it is put and looks around
when it lands. A frozen node in the selection stays where it is — not
moving is what frozen means — and the readout says how many were left.

The offset is the one **asked for**, read before anything moves: a dragged
node that is itself on a curve lands short of the pointer, and the others
must not then move by that shortfall.

It is one command, so it is one step of undo for one gesture.

## Freezing

A frozen node does not move. Not for a drag, not for a classification, not
for anything, until it is thawed.

```lua
gecko.freeze_node(n)          -- and gecko.thaw_node(n)
gecko.freeze_node{a, b, c}    -- one node or several, here as everywhere
```

With the mouse: pick the nodes and press `L`. A mixed selection is frozen
rather than thawed — the key makes them agree, and agree the way most of a
gesture is meant.

A move of a frozen node is **refused** rather than quietly ignored: a caller
told nothing would go on believing it happened. `classify()` leaves frozen
nodes out altogether — classification is followed by a projection, and a
projection is a move.

## Coming off the model

Dragging a classified node away does not free it. Freeing it is something you
say:

```lua
gecko.unclassify_node(n)        -- it stays where it is, and may go anywhere
gecko.classify_node(n, 1, 205)  -- or put it by hand: a curve, tag 205
gecko.classify_node({a, b, c, d}, 1, 205)   -- or four of them, in one act
```

A constraint that gave way when pulled hard enough would be a constraint you
could not rely on.

An edge or a face comes off the same way, and is **kept** off: its ends or
edges would otherwise hand straight back what they imply, after the very
next command. It stays on nothing until it is put somewhere by hand, or
`classify()` decides everything again.

```lua
gecko.unclassify_edge({514, 5889})
gecko.unclassify_face(512)
```

`U` reads the selection as `A` does: the picked nodes, else the edge whose
sheet is lit, else the picked faces.

A face on the wrong surface does not need taking off first: pick it, pick
what it should be on, and `A` puts it there.

With the mouse: pick the nodes and press `U`. They stay where they are and
may now go anywhere — and when you drop one somewhere else it takes hold of
whatever is nearest *there*, which is the point of freeing it when the
nearest thing here was the wrong one. How near it has to come is **snap**
in the settings panel.

## When a block moves under it

Two operations move nodes and so have to decide what they are on again.

**A cut** hands the pieces what was cut: the node in the middle of a cut
edge is on what that edge was on, and is projected onto it. See
[Cutting something that is classified](#cutting-something-that-is-classified).

**Pillowing** leaves a copy of each node where it was and draws the original
in. The copy keeps the classification, being the one still on the geometry;
the node drawn in slides on what the cells still beside it are on, and a
pillowing that would take one of those cells off the model is refused — see
[Pillowing](pillowing.md#what-happens-to-the-classification).

## What is not classified

Blocks. The rule extends to them unchanged — a block on the
lowest-dimensional entity containing all six of its faces' — though with
only volumes at that dimension there is little to say until the geometry
has any. Nothing fits a curved edge onto its curve yet either: a classified
edge is still a straight line between its two ends.
