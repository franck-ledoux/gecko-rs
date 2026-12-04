# Sheets

A **sheet** is a layer of blocks running through the blocking, and any edge
crossing that layer names it. It is what a cut splits in two and what a
removal takes out, so the first thing to know is which blocks a given edge
reaches.

**Click an edge**, and the whole sheet through it lights up: every edge of
it, thickened. The readout says how many edges it runs along and **how many
blocks** it covers — a sheet that turns a corner through a glued neighbour
can reach further than it looks. Click the edge again, press `Esc`, or click
the background to put it out.

## Which edges make a sheet

Start from the edge you picked. In each face that holds it, take the edge
**opposite** it in that face; then the edges opposite those, in every face
that holds them; and so on, until no new edge turns up. The edges found are
the sheet's edges — four in each of its blocks, all running the same way,
shared where two blocks meet — and the blocks they run through are the
sheet's blocks.

On a single cube, the edge you pick and the three parallel to it: four
edges, and cutting the sheet halves the cube.

![One cube: the edge picked and the three parallel to it, lit.](img/page-sheet-cube.png){ width="49%" }

Two cubes glued side by side show how a sheet goes on, or does not, through
the face they share:

- an edge **in the shared face** is held by faces of both cubes, so the
  walk crosses into the second: six edges, four in each cube with the two
  in the shared face counted once — a layer of both cubes;
- an edge **across** the shared face is held by no face of the other cube:
  the shared face has no edge running that way. Four edges, and the sheet
  stays in its own cube.

![Two cubes, an edge in the shared face: the sheet crosses both.](img/page-sheet-two-seam.png){ width="49%" }
![Two cubes, an edge across the shared face: the sheet stays in one.](img/page-sheet-two-across.png){ width="49%" }

In a grid, one edge names a whole layer: in 3 × 3 × 3 cubes, an edge across
the middle layer lights its nine blocks, and only those. A sheet can also close
into a **ring**: round the o-grid of a [chord](chords.md#an-o-grid-along-a-chord)
the four blocks of the ring make one sheet with no end.

![Three by three by three cubes: one edge lights the nine blocks of its layer.](img/page-sheet-grid.png){ width="49%" }
![An o-grid seen from above: the sheet of its four ring blocks closes on itself.](img/page-sheet-ring.png){ width="49%" }

## Why the direction matters

Each edge of a sheet comes back with a direction, and they all agree.

That is not decoration. A sheet is cut at one parameter, and the same `t` has
to mean the same side of the sheet on every edge of it. In a quadrangle
A→B→C→D the edge opposite AB is CD — but the corners that correspond are A↔D
and B↔C, so AB traversed A→B matches CD traversed **D→C**, the other way
round the cycle.

Getting that wrong does not fail. It cuts alternate cells at `t` and `1 − t`,
and the sheet comes out as a concertina: something you notice by counting, not
by looking. Which is why the direction is carried through the walk, from face to face,
and why it is tested on its own.

A sheet that comes back to an edge it has already seen and disagrees about
which way round it runs is not orientable — it meets itself. That is refused,
and said, rather than cut badly.

## Cutting

**Press an edge and drag along it.** The sheet lights up as you press, the
cut follows the pointer, and letting go cuts.

While you drag, every edge of the sheet is drawn in two colors: from its
start up to the cut in one, beyond it in the other. The join between the two
*is* the plane. One edge would not be enough — what the parameter does to the
rest of the sheet is the thing worth seeing before committing to it.

Pressing and letting go without moving lights the sheet rather than cutting
it: a click is cheap to make by accident. A cut is one step of undo.

The parameter is clamped just short of either end: a cut at 0 or 1 is not a
cut, and the kernel refuses it.

From a script:

```lua
gecko.create_cube()
local edge = gecko.edges()[1].id
gecko.split_sheet(edge, 0.25)
gecko.stats()   -- {nodes = 12, edges = 20, faces = 11, blocks = 2}
```

![Eight cubes in a 2 × 2 × 2 grid.](img/sheet-grid.png){ width="49%" } ![Its bottom sheet cut in two: four blocks become eight.](img/sheet-split.png){ width="49%" }

*A cut goes through the whole sheet: every block of the bottom layer of a 2 × 2 × 2 grid is cut at the same height.*

## Taking a sheet out

The bin button, or `Del`, with a sheet lit: the whole layer of blocks goes,
and what was glued to either end of it ends up glued to the other.

The seam lands **half way** between where the two faces were, so the gap
closes from both sides rather than one being dragged onto the other. A cap
with nothing behind it is a cap on the model's surface — there is nothing to
close against, so the model simply loses that layer.

Which face meets which is a question about the blocks, not about where
anything is. Each block of the layer has two caps, the faces the sheet does
not cross, and its edges across the layer say which corner of one cap
answers to which of the other. All of it is read before the layer goes.

The seam is then **settled before it is welded**: every pair of nodes the
welds will merge is grouped — a corner where four seams meet is in four
pairs — and each group written to its own average. The two faces of a seam
coincide exactly after that, and what one seam does does not depend on
what the one before it did.

From a script, `gecko.remove_sheet(edge)`.

## Leaving the gap

`N`, with a sheet lit, or `gecko.remove_sheet(edge, false)`: the layer goes
and **nothing closes behind it**. The two walls it was between stay exactly
where they are, unglued, and the model keeps its shape and gains a slot —
which is where a crack, a seal or a second part goes. A layer closed over
is a layer you have to cut again to get one.

It also asks less of the sheet, since nothing has to meet anything: the
caps are counted, to say that the sheet really is a layer, and what lies
behind them is not looked at at all.

A sheet that comes back round onto itself is refused: one of its own blocks
is on the far side of a cap, and there is no outside to close against. That
is checked for the whole sheet **before** anything is removed, so a refusal
leaves the model exactly as it was rather than part-way through.

## Standing in one layer

`J`, with a sheet lit: the view narrows to that layer of blocks and nothing
else — its blocks, its faces, its edges, its corners. `←` and `→` step to
the layer next door, `Esc` comes back out.

What it is for: a face in the middle of a hundred blocks cannot be clicked
on through the ninety-nine in front of it, and taking them off the screen is
the whole of the remedy. So it is a place to stand rather than a mode to be
in — picking, dragging and every edit work in here exactly as they do
outside, and what changes is only what is on screen.

An edit can take the layer away, or give its cells other names. The layer is
read again after every change, and one that has gone puts you back out
rather than leaving you looking at nothing.

!!! note "Which layer is next door, and how it knows where it came from"
    A layer is capped at either end by a face its sheet does not cross.
    Through a cap is the block next door, and the edge of **that** block
    running out of the face they share names the layer it belongs to. There
    are two such layers and neither of them is "left": the one to step to is
    whichever is not the one you came from, and that is how an arrow keeps
    going the same way.

    Which means a layer has to be recognisable. It has as many names as it
    has edges, and which one you are handed depends on where you were
    pointing — so a layer is named by the **least** of its sheet's edges,
    and two readings of the same layer agree. Named by the edge that
    happened to cross the block next door, the third step of a walk goes
    back the way it came.

## What a cut does to names

Everything the sheet touches is replaced. Each split edge becomes two new
edges, each crossed face two new faces, each crossed block two new blocks —
and none of them inherits the name of what it came from. That is what a split
means here: what comes out is new cells, not a cell and a claimant to an old
name.

Cells the sheet does not touch keep their names. The corner keys survive
throughout, so the cells that had a corner go on recognizing it.

## And the other dual thing

A sheet is a layer, and the thread crosswise through the blocks is a
**chord** — named by a face rather than an edge, and with two operations of
its own. See [Chords](chords.md).
