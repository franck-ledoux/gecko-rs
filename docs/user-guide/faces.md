# Faces on their own

A blocking of a volume can start as a blocking of its **surface**:
quadrangles laid on the geometry, cut into a grid, then raised into
blocks. So a face can exist without a block round it — drawn, picked, cut,
classified and undone like anything else.

The whole of it on a plate with a hole: four quadrangles laid round the
hole on the top, welded into one patch; the patch cut all the way round;
raised through the plate into eight blocks; meshed.

![Four quadrangles laid round the hole, one patch.](img/page-faces-ring.png){ width="49%" }
![The patch cut all the way round: eight faces.](img/page-faces-cut.png){ width="49%" }

![The patch raised through the plate: eight blocks.](img/page-faces-raised.png){ width="49%" }
![Its mesh.](img/faces-plate-mesh.png){ width="49%" }

```lua
gecko.load_cad("plate.gcad")
local r = math.sqrt(0.5)
local out = { {-2,-2,1}, {2,-2,1}, {2,2,1}, {-2,2,1} }   -- the square
local inn = { {-r,-r,1}, {r,-r,1}, {r,r,1}, {-r,r,1} }   -- the hole, at 45°
for i = 1, 4 do
  local j = i % 4 + 1
  gecko.add_face({ out[i], out[j], inn[j], inn[i] })     -- welded as it goes
end
gecko.classify()
gecko.split_sheet(edge, 0.5)              -- an edge from the hole to a corner
gecko.extrude_patch(gecko.faces()[1].id, -1)
gecko.classify()
gecko.mesh{ segments = 6 }                -- worst scaled Jacobian 0.71
```

## A patch

Faces welded edge to edge make a **patch**: faces with no block on either
side, joined through the edges they share. A pick carries a patch like a
block, the status line says which you hold, and the operations that need
an inside — a chord, a pillow — refuse a patch and say so. A block is only
made by a command that makes one: six faces welded into a closed box are
still a patch.

A patch is not meshed: `E` passes it over; raise it first.

## Laying a quadrangle on a surface

`M` to aim at the geometry, click a surface, `Q`:

```lua
gecko.face_on_surface(2)
```

![A quadrangle laid on B10's bottom surface by Q, its corners on the surface's own corners.](img/page-faces-quad.png){ width="49%" }

Its four corners are the corners of the surface's boundary whose interior
angle is **nearest a right angle**, in boundary order, and it comes back
classified: corners on those corners, sides on the curves between them,
the face on the surface. A surface with fewer than four corners is refused
— a disc, a cylinder — rather than a corner being invented.

### Sides: a curve made of curves

A side between two chosen corners often runs along **several** curves,
through the corners that were not chosen. It is then one entity of its own,
a **composite** named once over its curves — `side 1 (curves 11, 12)` in
the status line — and it behaves like a curve: a node on it slides along the
whole of it, and the mesh follows it.

The same run of curves is always the same side, so a script replays. A side
is never guessed: proximity never answers one, and a cell is on a side only
when it was put there, was cut from a cell that was, or has its ends on it
and nothing else holds them all. The same goes for a face across several
surfaces — see [on several entities at once](classification.md#on-several-entities-at-once).

## Laying a quadrangle on four points

`⇧Q`, and four clicks: the way to pave a surface whose own corners are no
use — a disc, a long strip, a side you want five blocks along. Each click
puts a corner

- **on an existing handle** under the pointer, which is how a quadrangle is
  laid against another and welded to it — the handle **on** the geometry,
  not one inside the material behind it;
- otherwise **on the geometry**, a corner before a curve before a surface.

The [halo](interface.md#the-halo) rings what a click would take. The
corners placed are marked, a side follows the pointer, and from the third
corner the quadrangle is whole on screen before the click that closes it.
`Esc` gives up, `⌫` takes back the last corner. While it lasts, nothing of
the blocking answers the pointer.

```lua
gecko.add_face({ {0,0,0}, {1,0,0}, {1,1,0}, {0,1,0} }, {
  on = { { dim = 0, tag = 3 }, { dim = 1, tag = 8 }, false, false },
  surface = 9,
})
```

The corners come back classified from the clicks — `false` for one on
nothing — and the face settles on the surface its corners share. Where they
share none, pick the surface first (`M`, click it) and `⇧Q` lays the face on
it.

**Welded to what it was laid against.** A side whose two points were both
already nodes, joined by an edge with no face on its other side, is welded:
paving a surface builds **one** patch, raised by one drag. The quadrangle
is turned to agree with its neighbours whichever way round it was clicked,
the neighbour does not move, and the status line says how many sides were
welded.

`gecko.add_slab(corners, { thickness = -0.1 })` lays a thin **block** on four
points instead, welded the same way; the sign of the thickness says which
side the material is on. It has no key: four clicks say neither the side nor
the thickness.

## A ribbon of faces between edges

`⇧W`, for a row of faces between edges already there — across a strip
whose two long sides are cut already, say. Two edges are two sides of a
face, so a face is laid from them alone:

- **The first face: two clicks.** An edge, then the edge across from it.
  The face goes on their four nodes, its other two sides joining their
  ends the short way round, so that it is not twisted.
- **Every face after: one click.** The edge that runs on from the last
  face, along either side of the ribbon. The edge across from it is
  found — the one running on the same way from the face's other corner,
  on the same curve as the face's side there — and the face is laid
  between the two, welded to the one before.
- A click on an edge that does not touch the last face starts a new
  ribbon from it; `Esc` ends.

A surface picked when it starts is the surface the faces are on. In a
script, the first face and each one after:

```lua
gecko.add_face_between(40704, 51200)   -- two edges across a strip
gecko.add_face_along(40960, 28672)               -- the next one, beside face 28672
```

A face between two edges that meet at a node would be a triangle, and is
refused; so is one on four nodes a face is on already.

## Blocking a surface along its cross field

One quadrangle fits a surface with four corners. Most surfaces want
several, and where they go is what a **cross field** says: four directions
at right angles at every point of the surface, running along its boundary
and turning as little as they can inside. It is GMDS's frame field and
singularity graph, on a surface curved or flat.

```lua
gecko.load_geometry("disk.msh")
gecko.frame_field_blocking(1)
-- 'surface 1 blocked along its cross field: 5 faces, 8 nodes; 4
--  singularities of three and 0 of five, 8 lines of the field, 4 sides
--  along the boundary'
```

In the page, pick the surfaces (`M`, click them) and press `⇧F`: each is
blocked, one step of undo apiece.

Where the field cannot run smoothly it has **singularities**: points three
quadrangles meet at, or five. A disk has four of three; a quarter of a
sphere, one. From each singularity a **line of the field** leaves in each
of its three or five directions, and from each corner of the boundary that
is not a right angle — the inside corner of an L — one leaves in each
direction of the cross there that is not along the boundary. Each line is
followed until it reaches the boundary or another singularity. Where two
lines cross, the crossing is a corner too.

Those lines and the boundary cut the surface into quadrangles, and each is
laid as a face, sharing its sides with its neighbours. Every cell is told
what it is on: a node at a corner of the model on that corner, one where a
line meets the boundary on that curve, the others and the faces on the
surface; a side along the boundary on its curve — on a **side** of several
curves when it runs past a corner the boundary barely turns at, as
`gecko.face_on_surface` names them. Mesh it, and every face is meshed into
quadrangles on the surface ([Faces that bound no
block](meshing.md#faces-that-bound-no-block)).

![The cross field of a disk: a cross a triangle, its four singularities of three in red, and the lines leaving them in orange.](img/cross-field-disk.png)

*The cross field of a disk, shown with `⇧G`. The four singularities are
where the field turns a quarter of a turn round; the lines leave them and
cut the disk into five quadrangles.*

![The disk blocked along its field, and meshed.](img/cross-field-disk-blocked.png)

*The same disk blocked along its field, and meshed: a square in the middle
and four round it.*

![An eighth of a sphere blocked into three faces round one singularity, and meshed.](img/cross-field-octant.png)

*On a curved surface the same: an eighth of a sphere has three right-angled
corners, one singularity of three in the middle, and three faces.*

**Sharp corners.** A corner sharper than 45° — the 20° tip of a long thin
triangle — is the corner of one quadrangle, squeezed into it, as a right
angle is. The field turns round it the long way, a little at each node
along a quarter of the shorter side each way, so that a triangle of
corners 90°, 70° and 20° has its singularity of three and three faces.
Near such a corner the field runs a little off the boundary. On a surface
whose triangles are coarse for it — the corner within a few of them — the
lines may still not cut it into quadrangles, and it is refused, as
before.

**Corners rounded off.** Whether a corner turns is judged over a stretch
of the boundary round it a twentieth of the surface across (the square
root of its area), not at its one node. The tip of a hull rounded off
over a few triangles turns 42° at its node on coarse triangles and 18° on
fine ones, both within 45° of flat; over that stretch it turns as a
corner of 85° or 107°, and is a corner, of one face, however finely it is
cut. The field turns there as round a sharp corner, where the boundary
rounds. A corner sharp at its node is judged at its node, as before.

**The same field on finer triangles.** The field is smoothed over a
length of the shape — 7% of it across — not of its triangles, so cutting
them finer does not change it. Its singularities are counted against
those its corners call for: four less one for each right angle on a disk.
Short — a dome on 76 triangles, with three of the four it needs — the
field is worked out again on its triangles each cut in four, twice at
most, and the finer one taken if it has them.

**Merged surfaces.** A surface merged from several
([merging](geometry.md#merging-pieces-of-it)) is blocked as one: the field runs over all its
pieces, across the curves between them, and the faces are on the merged
surface. Name it by its tag or by any of its pieces' — `⇧F` on a piece
of it blocks the whole. A node at a corner a merged curve swallowed goes
on that curve.

**Showing the field.** `⇧G` shows the cross field of the picked surface —
or `gecko.show_cross_field(tag)` — and `⇧G` again, or
`gecko.hide_cross_field()`, stops. A cross a triangle, each singularity a
diamond, red for three and blue for five, and in orange the lines the
surface would be cut along. The status line says how many singularities
there are and how many quadrangles the lines make, or why they make none.
Showing it changes nothing: it is not a step of undo, and not in the
script.

**How the field is made** — in more depth, with the choices behind it and
where they come from, in [The cross field: how, and
why](cross-field.md). Fixed along the boundary, and inside the
smoothest one there is — GMDS's Laplace solve — then pulled towards a
cross of the same strength everywhere, a short diffusion and a
renormalisation over and over: a bare Laplace solve puts all four
singularities of a disk on top of each other in the middle. On a curved
surface, each node has its own tangent plane, and a cross is carried from
one to the next turned by the angle between their planes.

**A boundary nothing reaches.** A ring — a disk with a hole, the side of
a cylinder — has no singularity and no corner that turns, and nothing
would cut it: four lines are sent across it from one rim, a quarter of the
way round from each other, and it comes out as four faces.

**Next to surfaces already blocked.** A surface is blocked to fit the
blocks already on the curves it shares with others, so that the faces of
the two meet side to side, on the same nodes and the same edges — one
sheet, with no seam:

- the points of those blocks on its boundary are corners of its faces,
  their nodes the same nodes;
- between two of them a side of theirs runs along, the boundary is one
  side of one face, the same edge: a line of the field coming to it there
  is bent to the nearer of the two;
- one no line comes to sends a line in along the field, as the side of a
  rectangle next to a disk does, so that it is cut where the disk is.

```lua
gecko.load_geometry("ell_and_square.msh")
gecko.frame_field_blocking(1)   -- the L: its line ends half way up the side they share
gecko.frame_field_blocking(2)   -- the square: cut there too, into two faces
-- '... 8 sides along the boundary, 2 of them shared with the blocks
--  already next to it'
```

A corner of the model another surface's boundary comes to — where two
surfaces meet a third — is a corner of a face even where this surface's
boundary runs on straight through it: blocks of the other two will end
there. A line ending close to one is taken to it.

**Fitting by cutting.** Where the field cannot fit — two lines sent in
from opposite sides cross on the way, or a line comes to the middle of a
side of theirs — the surface is blocked as if the blocks next to it were
not there, then bent and cut to fit them. The blocks already there are
left alone as far as they can be: it is the new surface that gives way.

- **Bent.** On each curve they share, between two points both sides
  already have — the curve's ends, its corners — its own points and
  theirs are paired in order along it, and its own slide onto theirs,
  however far: a whole row of its faces widens or narrows to fit.
- **Cut across.** Each point of theirs left over cuts its faces across,
  as a sheet is cut ([Cutting a patch](#cutting-a-patch)), from there to
  the far side.
- **Theirs cut, only where it must.** Where it has more points on a
  stretch than they do, a point of its own left over cuts the row of
  theirs it lies along in two, through the middle — never where the
  point is, which may be next to one of their sides and leave a sliver
  — and the cut runs on through every face joined to them. The point
  then slides onto the new node.

Cut by cut, until both sides of every curve they share have the same
points; then its faces are laid on theirs. The status line says how many
cuts went each way.

```lua
gecko.load_geometry("ell_and_square.msh")
gecko.frame_field_blocking(2)   -- the square: one face
gecko.frame_field_blocking(1)   -- the L: its line comes to the middle of the square's side
-- '... its field did not fit them, so it was fitted by cutting: 0 cuts
--  across it, 1 cut into the blocks next to it'
```

A cut that crosses a row of faces twice — round a closed body it can —
cuts the face it crosses twice into four.

**The order counts, less.** Fitting by cutting makes the order matter
less, but the order still picks how many cuts there are: block first the
surfaces whose fields have most to say — singularities, holes, inside
corners — and the plain ones after. When a surface cannot be fitted
either way, it is refused, saying why both ways, and nothing changes.
Bending lines to fit can leave a face a little out of square:
`gecko.smooth_mesh` after meshing straightens it.

What it does not do yet:

- **The last surface of a closed body, sometimes.** A cut into the
  blocks next to the surface that closes a body can run round it and come
  back into the surface's other side, which then needs a cut of its own,
  and so on: after 64 cuts it is refused, saying so. On the double
  ellipsoid it depends on the triangles: on one mesh of it all eight
  surfaces are blocked, one after the other; on a coarser one the last is
  refused.

- **Sharp corners on coarse triangles.** A corner sharper than 45° is
  the corner of one face, but only where a few triangles reach into it:
  within one or two, the field cannot turn there, and the face it makes
  has three corners — refused, and said. Thin slivers between other
  surfaces, meshed coarsely, are where this happens.

- **A field with the right singularities in the wrong places.** The
  count is checked, not where they are: a singularity of five where the
  lines from it cannot reach the boundary cleanly — surface 36 of an
  aircraft — is refused, and said. A rounded corner in a face can also
  leave a cell turned inside out at it, once meshed: `gecko.quality` says
  so.

- **Lines that wind round.** A line that never reaches the boundary or a
  singularity — going round a cylinder — is refused, and said.

- **One surface at a time.** Blocks next to it are fitted, not changed: a
  side of theirs a line of this surface's field must cut through is not
  split.

- **All of a line, to the boundary.** As GMDS's original builder, every
  line is followed to its end, so a singularity's line cuts the surface all
  the way across, and a surface with many can come out as many thin faces.

## The medial axis of a planar surface

The **medial axis** of a surface is where the circles that fit inside it and
touch its boundary at two places or more have their centres: its skeleton.
`gecko.show_medial_axis(tag)` shows it for a surface lying in a plane, from
the [console](scripting.md), and `gecko.hide_medial_axis()` stops.

![Of an L: an end in each corner turning out, and bent round the one turning in.](img/medial-ell.png){ width="49%" }
![Of a ring: one branch, all the way round.](img/medial-ring.png){ width="49%" }

![Of a thin triangle.](img/medial-sharp.png){ width="49%" }
![Of a rounded shape: three rounded ends.](img/medial-round.png){ width="49%" }

Showing it changes nothing: it is not a step of undo, and not in the script.
[Blocking along it](#blocking-a-planar-surface-along-its-medial-axis) is.

It is cut into pieces, joined to the boundary by the grey lines, and each
piece is coloured by the angle its two touching points are seen at from it:

| colour | where                          | what quadrangles would do there |
| ------ | ------------------------------ | ------------------------------- |
| green  | that angle is 135° or more     | run along it, one each side     |
| red    | it is less                     | have it along their diagonals   |
| blue   | the axis ends in a corner      | one, in the corner              |
| purple | the axis ends in a rounded end | three, round the end            |

**Simplified.** Any bump on a boundary gives the axis a branch, and so does
each side of a circle meshed in straight ones. Rather than cutting branches
off, the boundary is moved until it has none — drawn dark grey — and no
point of it further than a **tolerance**: 1% of the surface's own length,
the square root of its area, or what the mesh's own straight sides are off
their curves where that is more. The message says how far it did move.
A corner turning 45° or more is never moved.

```lua
gecko.show_medial_axis(12, { tolerance = 0.5, size = 4 })
```

`tolerance` sets it, in the model's units: more takes more of the detail
away, and `0` leaves every branch. `size` is the length of a piece, a tenth
of the surface's own length when not given.

**The quadrangles it gives.** `quads` shows, in place of the grey lines, the
quadrangles the axis cuts the surface into, with sides about so long:

```lua
gecko.show_medial_axis(12, { quads = 4 })
```

A template is laid on each piece, by its colour, and each side of it is then
given a whole number of sides of the mesh, so that the quadrangles meet side
to side. The message says how many there are and how many points are
irregular. Corners turning out have one quadrangle and every ring of the
boundary is kept, however long the sides asked for; where the quadrangles
could not be that long, they are made shorter and the message says what
they are.

They are shown as they first come, to see what the axis gives: not smoothed,
a long side cutting across the curve it stands for, and a corner turning in
with no point on it, maybe. The blocking puts all that right.

A surface further off its mean plane than 0.01% of its length is refused,
and one whose boundary touches or crosses itself; both are said.

## Blocking a planar surface along its medial axis

`gecko.medial_axis_blocking(tag)` cuts a surface lying in a plane into
quadrangles along its medial axis, and lays each as a face, from the
[console](scripting.md):

```lua
gecko.medial_axis_blocking(1)                  -- as few as will do
gecko.medial_axis_blocking(1, { size = 4 })    -- with sides about so long
```

![Of an L.](img/medial-blocks-ell.png){ width="49%" }
![Of a ring.](img/medial-blocks-ring.png){ width="49%" }

![Of a thin triangle.](img/medial-blocks-sharp.png){ width="49%" }
![Of a rounded shape.](img/medial-blocks-round.png){ width="49%" }

The boundary is kept as it is in the model: a node on every corner it turns
at by 45° or more, the others along its curves, every side of a block along
the boundary on the curve or the curves it stands for. Inside, the nodes are
smoothed so that the corners of the blocks are as square as they can be.

With no size, the longest sides are tried first, then shorter ones until no
block is folded or too badly shaped and no side stands for more than about a
third of a circle. Lines of blocks that serve nothing are then taken out.
`tolerance` is that of the [axis](#the-medial-axis-of-a-planar-surface).

**Beside the [cross field](#blocking-a-surface-along-its-cross-field).** It
is for planar surfaces only, and needs no triangulation finer than the
boundary: the axis comes from the boundary alone. On a surface with many
holes it gives more blocks than a blocking made by hand would have.

**Several at once.** Give a list of surfaces, or none for every planar one
with no blocks on it yet:

```lua
gecko.medial_axis_blocking()                   -- every planar surface
gecko.medial_axis_blocking({ 1, 2, 5 })        -- these
gecko.medial_axis_blocking({}, { size = 4 })   -- every one, sides about so long
```

![Every planar surface of a bracket, blocked at once.](img/medial-blocks-together.png){ width="60%" }

How many blocks go along each curve is chosen for both its surfaces before
any is laid, so they meet node to node and nothing is cut to fit. **Do this
first when several surfaces meet**: one after the other, each is fitted to
the last by cuts that run on through the others, and on whole parts that
leaves about a third more blocks, some of them very thin. Every corner of
the model gets a node, even one a boundary goes straight on through. A
surface that cannot be done with the rest, or that has blocks next to it
already, is fitted to them afterwards; the message names any that could not
be. A part with many thin shapes can take some seconds.

**Next to blocks already there.** The surface is fitted to them, so that the
two meet node to node. Several layouts are tried, with sides from half as
long as theirs to nearly three times, and the one kept leaves the
fewest blocks in all, those next to it counted as they end up cut, unless it
is badly shaped and another is not three times as fine. Its nodes slide along the
shared curves onto theirs. A node of theirs left over cuts the layout
across; one of the layout's left over cuts their row, evenly. What is inside
is then smoothed round the nodes they share. The message says how many cuts
there were each way.

![An L, blocked after the square on its left.](img/medial-blocks-beside.png){ width="60%" }

- **It can be refused.** A cut into the blocks next to it runs on through
  theirs, and may come back into the surface somewhere else, so that the two
  never match. Nothing is changed then. Blocking the surfaces in another
  order, or giving a `size`, may do — or all at once, as above.
- **A cut may turn cells over in the other blocks.** The edge it makes is
  straight, and across a block with a curved side it may cross the curve.
  `gecko.set_degree(3)` bends it and often puts that right;
  `gecko.smooth()` does not. Otherwise, block the one with the curved side
  last.
- **A cusp has flat cells.** Where two curves meet with no angle between
  them, or nearly, the cells in the tip are flat whatever the blocks, and a
  fine mesh may turn a few over there. Look at the
  [quality](meshing.md) of the mesh.
- **Small features stay.** A hole has at least four blocks round it,
  however small, and what is close to it has blocks as thin.

## Taking one away

Pick a face and press `Del` — or `gecko.remove_face(id)`. A face of a
**patch** goes, and the faces round it keep their cells; a face of a
**block** is how you point at the block, and the block goes. Pick several
faces of patches and `Del` takes them all, as one step of undo —
`gecko.remove_faces({ id, … })`.

**A chord of quadrangles.** Click an edge of a patch: the edges parallel
to it across the sheet light up, as a sheet of blocks does. `Del` takes
out the quadrangles between them, and the two sides they were between
close onto each other — each lit edge shrinks to a node, at a corner or on
a curve one of its ends is on, or half way. `gecko.remove_sheet(edge)`;
`gecko.remove_sheet(edge, false)` takes the quadrangles out and leaves the gap.

## Raising it into blocks

Drag a face of a patch as you would a face of a block, and **the whole patch
comes up**, one block per face — either way, a sheet having no inside:

```lua
gecko.extrude_patch(face, 0.5)   -- or -0.5, the other way
```

All of it or none: half a patch raised would leave its other half welded to
a block along one edge and to nothing along the others. Each node moves
along the mitre of the faces meeting there, so neighbouring blocks share
their new corners; the blocks are glued along every shared edge; and the
patch becomes their bottoms, keeping what it was classified on — which is
what keeps the blocking on the geometry once it is a volume.

## Cutting a patch

As for blocks: drag along an edge, or `gecko.split_sheet(edge, 0.5)`. In two
dimensions the sheet through an edge is that edge, the one opposite, and on
through whatever is welded there; the two halves stay one patch, and a node
the cut makes keeps what the edge was on — a side included.
