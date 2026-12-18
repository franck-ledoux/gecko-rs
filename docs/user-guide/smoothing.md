# Smoothing

A blocking attached to a model is rarely a *tidy* blocking: edges end up
long in one place and short in another, and corners end up less square than
they could be. Press `R` and every node moves to where the blocks round it
are as near cubes as they can be — as far as its classification allows.

```lua
gecko.smooth{ rounds = 5, share = 0.5 }
```

## What it aims at

Every block is scored, and the smoothing lowers the sum of the scores. Two
parts to a block's score, each of them 1 for a cube of any size and growing
from there:

- **Square corners.** At each of the eight corners, how far the three edges
  leaving it are from square, measured on the edges' directions alone. It
  grows without bound as a corner folds flat, so a cell is not turned inside
  out on the way to anywhere.
- **Even spacing.** The mean squared edge over the volume to the two
  thirds. Square corners alone say nothing about where a straight cut
  through a row of blocks sits — every place makes the same rectangles — and
  this does: two blocks between fixed ends score best at the same size.

Neither part changes when a block is scaled, so nothing is gained by
shrinking: a blocking free to slide over a surface does not walk into a
point, as a Laplacian's would. A quadrangle of a patch is scored the same
way, one dimension down.

## Symmetric, and safe

Every node's move is worked out **from the same positions**, and they are
taken together: the answer does not depend on which node was looked at
first, so a configuration that is symmetric stays symmetric, and a cut put
down off the middle of a symmetric one goes to the middle.

Each node's move is a Newton step on its own score, carrying part of the
last round's direction with it so that a correction keeps travelling along
a row of nodes. All the moves are then scaled by **one** length — `share`
of the way for the first round, and from then on twice what was last taken
— halved until the whole scores better and no corner has fallen below a
scaled Jacobian of 0.2 (or, if one was already below that, until none is
worse than it was). The score's wall alone is not enough: a step can jump
clean over it.

The consequence worth knowing: on a blocking that is already as good as it
gets, smoothing does **nothing**, and says so — *already settled*, with how
many nodes were free to move. A cube's corners are right angles and its edges
even, and there is no move that improves on that. *Nothing moved* is the other
case: no node is free at all.

Symmetric in the moves is not symmetric in the result unless the geometry is
too. Nodes on the boundary follow what the faceting samples, and a circle
drawn with 31 segments has one mirror, not four: a blocking smoothed round it
drifts, slowly, along the directions the sampling breaks. Mesh the part with a
multiple of four segments round a hole that should be four-fold.

## Untangling first

A block **turned inside out** — a corner folded through, the way projecting a
rough blocking onto curved geometry can leave one — has no score worth
lowering: the score grows without bound as a corner folds flat, from either
side, so a corner already through is walled in there. One such block used to
stop the whole smoothing.

So a round that starts with anything tangled **untangles** instead: every
corner is charged for how far its volume falls short of a tenth of what a cube
of the block's size would have — nothing for a corner already past that, and
more the further it has folded, with no wall anywhere. The floor on the worst
corner is set aside while it does, since mending a broken block takes room
from the ones round it. Once nothing is tangled, the rounds go back to
squaring blocks up.

Which way a block's corners ought to turn is read from how it is joined to its
neighbours, not from its own volume: a block turned inside out as a whole
looks, by its volume alone, like a sound one numbered the other way round.

What it cannot mend is a fold **inside** a block: a face projected onto a
curve that bulges further than the block next to it is thick. The blocks'
corners are all a smoothing moves.

It takes rounds. A blocking far from where it settles may need twenty or
thirty — the rounds slider goes to 30, and `R` again picks up where the last
left off.

## What the classification decides

| the node                                                       | what it does                     |
| -------------------------------------------------------------- | -------------------------------- |
| frozen                                                         | stays                            |
| on a geometric corner                                          | stays — its entity is a point    |
| on a curve, or a [side](faces.md#sides-a-curve-made-of-curves) | moves, then is projected onto it |
| on a surface                                                   | moves, then is projected onto it |
| on the **boundary** of the blocking, following nothing         | stays                            |
| inside the blocking, following nothing                         | moves freely                     |

The last two are the pair that matters, and the second of them is the rule
people are surprised by until they think about it. An interior node has
blocks all round it and nothing to fall off. A node on the outside of the
blocking that is classified on nothing has **no surface to be kept on** — so
moving it would pull the blocking away from the model it is meant to follow.
Classify it, and it joins in.

A node is projected onto what it is classified on *before* the move is weighed, so
what gets judged is the point the node would actually end up at. And a
classification the node cannot satisfy without spoiling the cells round it
leaves it where it is: the smoother will not tear a blocking to satisfy a
curve.

## Smoothing by averaging

The score above is not convex, and from a start that is a little off — two
cuts put down not quite either side of the middle — or a start with blocks
inside out, it can settle somewhere a symmetric part would not have it: on a
pipe with a branch, a blocking a twentieth of the radius off its mirror came
out of thirty rounds lopsided by half the radius. For that there is a second
smoother, picked in the settings panel under *smoother*, or from a script:

```lua
gecko.smooth{ rounds = 30, share = 0.5, method = "laplace" }
```

Each node goes `share` of the way towards the **middle of the nodes an edge
joins it to**, every move worked out from the same positions: a plain
average, one answer whatever the start, and a symmetric blocking stays
symmetric. What a node follows, it is averaged along — a node on a curve
over its neighbours along that curve, one on a surface over those along
that surface, and put back onto it; a node inside takes every neighbour. The
same nodes move as for the other smoother.

An average knows nothing of right angles, and at a concave corner it can
lie outside the blocks round the node. So it is guarded: a node whose move
would leave one of its blocks with a corner below a scaled Jacobian of 0.5 —
or, for a block already below that, worse than it was — stays where it was
that round. Half and not lower, because an average pulls an o-grid's blocks
towards the pipe's axis, and with a floor of 0.2 it took them there.

On the pipe with a branch, cut a twentieth off the middle, through the same
script of eleven smoothings of 30 rounds — how far the furthest node ends
from its mirror image, radius 1:

| every smoothing                       | off its mirror | worst block |
| ------------------------------------- | -------------- | ----------- |
| towards cubes                         | 0.10           | 0.55        |
| by averaging                          | 0.07           | 0.44        |
| by averaging, then 30 rounds of cubes | 0.06           | 0.53        |

Averaging first, then a round of the other to square the blocks up, is the
way to use it. At a degree above 1 it moves the corners only, and each
cell's shape follows them as it does a move.

![The pipe with a branch, in section at z = 0, before smoothing.](img/smooth-branch-before.png){ width="49%" } ![After eight smoothings towards cubes.](img/smooth-branch-cubes.png){ width="49%" }

![After eight smoothings by averaging.](img/smooth-branch-laplace.png){ width="49%" } ![Averaged, then one smoothing towards cubes.](img/smooth-branch-laplace-cubes.png){ width="49%" }

*The pipe with a branch in section at z = 0, its cuts a little off the middle: as built; smoothed towards cubes; smoothed by averaging; and averaged, then squared up. Below, its mesh.*

![The mesh of the pipe with a branch, averaged then squared up.](img/smooth-branch-mesh.png)

## Smoothing the mesh

`R` smooths the **blocking**: a few dozen corners, each block towards a
cube. Once it has settled — "already settled — none of the free nodes has
anywhere better to go" — pressing it again does nothing, and the mesh is
as good as the blocks make it.

`⇧R` goes on from there, on the **mesh**: every node of it towards where
each hexahedron is as near a cube as it can be, with the same aim and the
same two sliders. The quadrangles of [faces that bound no
block](meshing.md#faces-that-bound-no-block) go with them, each towards a
square, measured as `R` measures the quadrangles of a surface blocking:
against the way it faced when the smoothing began, so that one cannot be
folded over on the way.

```lua
gecko.mesh{ segments = 14 }
gecko.smooth_mesh{ rounds = 21, share = 0.2 }
```

- **Every node moves**, block corners and the lines between blocks
  included: the mesh stops following the block lines where that makes
  better cells.
- A node **on the model slides along it**: a node of a face on a surface
  stays on the surface, one of an edge along a curve on the curve.
- Two kinds stay: a **frozen** corner, and a node on the **outside** of the
  mesh that follows nothing — with nothing to slide along, it could only
  move by changing the shape of the model. The rim of a sheet of
  quadrangles is its outside: a side only one quadrangle has.
- **The blocking is not touched.** Meshing again starts over from the
  blocks, and anything that changes the blocking drops the smoothed mesh
  as it drops any mesh.
- It is a step of **undo**, which puts the mesh back as it was.

It is not the same optimiser underneath. The blocking's moves every node
together and takes a step only when no cell anywhere got worse; over a
mesh, one of thirty thousand cells always does, and nothing would move. The
mesh's takes each node on its own, weighed against its own cells: a step is
taken when they improve and none of them falls below the floor that was
not already there. Node after node, in the order they are numbered — the
same answer every time, but not symmetric the way the blocking's is.

It takes a while — a mesh of thirty thousand nodes is about a second and
a half a round — so the page runs it **in the background**, a slice of
nodes at a time:

- the readout says how far it has got: `smoothing the mesh — round 3 of 21, 40%`;
- the mesh is drawn again at the end of every round;
- the model can be turned and looked at meanwhile;
- **`Esc` stops it** at the end of the round under way, and anything else
  you do ends it there too.

A smoothing stopped is written in the script as the rounds it ran, so the
script replays to the same mesh — which is why it stops at the end of a
round and not in the middle of one.

A script run in the page's console — typed, or opened as a `.lua` — does
the same: at `gecko.smooth_mesh` it waits while the page runs the
smoothing a slice at a time, and goes on with the next line once it ends,
whether it ran all its rounds or `Esc` stopped it. Meanwhile the console
takes no other line. The terminal's `gecko run` smooths in one go, and
ends where the page does.

A cell made bad by the blocking — a block folded over, a corner on the
wrong entity — is mended there, not here.

## Dragging a node does not smooth

A drag moves **the node you have hold of**, and the ones you had picked with
it, and nothing else. For a while it also smoothed outwards from it, ring by
ring; that came out again. What you want of a drag is the node under the
pointer, and a neighborhood rearranging itself around it is a surprise
rather than a help.

Smoothing is something you ask for: `R`, or `gecko.smooth`, when the
blocking is where you want it and you want it tidied.

!!! note "Determinism, and how it is checked"
    Every move is worked out from the same positions, so the answer does
    not depend on how the cells happen to be stored. The score uses nothing
    but the four operations and square roots — its one cube root is worked
    out by hand — so the terminal and the page round alike: the same script
    is run in both and the bytes it produces are compared.
