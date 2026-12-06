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

## Showing a sheet

A sheet can be kept on screen in three ways, the rest of the blocking faded
behind it, from the console or a script:

| mode     | what is drawn                                                                                                                         |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `primal` | its blocks, solid                                                                                                                     |
| `dual`   | the surface through the middles of its edges: in each block, the quadrangle through the midpoints of the four edges the sheet crosses |
| `mesh`   | its cells of the mesh — all of them, or one layer of them                                                                             |

```lua
gecko.show_sheet(edge, { mode = "dual" })                  -- or a list: { "dual", "primal" }
gecko.show_sheet{ nodes = { a, b } }                       -- by the two nodes of an edge
gecko.show_sheet(edge, { mode = "mesh", layer = 4 })       -- the fourth layer of its cells
gecko.show_sheets_of(block, { mode = "dual" })             -- the three through a block
gecko.show_all_sheets{ mode = "dual" }                     -- every sheet, one color each
gecko.shown()                                              -- what is shown
gecko.hide(id)                                             -- one; gecko.hide{ 2, 5 } some; gecko.hide() all
```

**Each show replaces what was shown**, as Cubit's *draw sheet* does; give
`add = true` to keep what is already there:

```lua
gecko.show_sheet(e1, { mode = "dual" })
gecko.show_chord(face, block, { mode = "dual", add = true })   -- the sheet stays
gecko.show_sheet(e2)                                           -- both go; only this one
```

![The page: a sheet shown dual and a chord shown primal and dual, the rest faded.](img/page-show.png)

*In the page, from the console: the sheet through the middle layer of a
3 × 3 × 3 grid shown dual, in orange, and the row through its middle shown
primal and dual, `add`ed, in blue — the chord's line drawn over its blocks.*

![A sheet of nine blocks shown primal, the rest faded.](img/show-sheet-primal.png){ width="49%" }
![The same sheet shown dual: its mid-surface.](img/show-sheet-dual.png){ width="49%" }

![All the sheet's cells of the mesh.](img/show-sheet-mesh-all.png){ width="49%" }
![One layer of the sheet's cells of the mesh.](img/show-sheet-mesh.png){ width="49%" }

![The three dual sheets through a corner block, green, yellow and red.](img/show-sheets-of.png){ width="49%" }

*A 3 × 3 × 3 grid: the sheet through an edge of its middle layer, primal and
dual; its cells in a mesh of ten segments, all of them (`mode = "mesh"`)
and the fourth layer (`layer = 4`); and the three sheets through a corner
block, in the three colors Cubit gives them.*

The options, each optional:

| option     | what it sets                                                                              | default                         |
| ---------- | ----------------------------------------------------------------------------------------- | ------------------------------- |
| `mode`     | `"primal"`, `"dual"`, `"mesh"`, or a list of them                                         | `"primal"`                      |
| `color`    | one of the [names below](#colors), or `"#rrggbb"`; three for `*_of`                       | one in turn; green, yellow, red |
| `gradient` | each block colored by its thickness across the sheet, thin to thick: purple, teal, yellow | off                             |
| `others`   | the rest of the blocking: `"faded"`, `"hidden"` or `"shown"`                              | `"faded"`                       |
| `layer`    | in mesh mode, one layer of cells, from 1 to the sheet's segment count                     | every cell of its blocks        |
| `alpha`    | how opaque it is drawn, 0 to 1                                                            | 1                               |
| `add`      | keep what is already shown rather than replace it                                         | off                             |

Each `show_*` answers with what it shows — `id`, `kind`, `of`, `mode`,
`color`, `blocks`, `edges`, `segments`, and `cells` in mesh mode; a table,
or a list of them for `show_sheets_of` and `show_all_sheets` — and
`shown()` lists everything shown. The `id`s are what `hide` takes. Mesh mode meshes first if there is no mesh, at the
segments the sheets have.

What is shown is **not the model**: it is not a step of undo, nothing of it
is written to the session's script, and it is dropped as soon as the
blocking's topology changes — a cut or a pillow makes the sheet something
else. A move keeps it, drawn again where the nodes went. `gecko.render`
draws it too.

Above degree 1 the dual is the block's own mid-surface, as it is built: on
a cylinder its outer side follows the wall rather than the chord.

![The dual of the sheet across a cylinder's five blocks, at degree 3.](img/show-curved-dual.png){ width="49%" }
![The same blocks shown with a gradient: the thin square inside the o-grid in purple.](img/show-gradient.png){ width="49%" }

### Colors

A color is one of these names, in any case, or any `"#rrggbb"`. Another
word is refused, with the list.

|                                      | name      | `#rrggbb` |
| ------------------------------------ | --------- | --------- |
| <span style="color:#dc322f">■</span> | `red`     | `#dc322f` |
| <span style="color:#f08c14">■</span> | `orange`  | `#f08c14` |
| <span style="color:#ebc81e">■</span> | `yellow`  | `#ebc81e` |
| <span style="color:#3caa46">■</span> | `green`   | `#3caa46` |
| <span style="color:#149696">■</span> | `teal`    | `#149696` |
| <span style="color:#28bedc">■</span> | `cyan`    | `#28bedc` |
| <span style="color:#2d6edc">■</span> | `blue`    | `#2d6edc` |
| <span style="color:#8c50c8">■</span> | `purple`  | `#8c50c8` |
| <span style="color:#d23caa">■</span> | `magenta` | `#d23caa` |
| <span style="color:#f082aa">■</span> | `pink`    | `#f082aa` |
| <span style="color:#8c5a32">■</span> | `brown`   | `#8c5a32` |
| <span style="color:#808080">■</span> | `gray`    | `#808080` |
| <span style="color:#141414">■</span> | `black`   | `#141414` |
| <span style="color:#f5f5f5">■</span> | `white`   | `#f5f5f5` |

Left to themselves, `show_all_*` and a show without `color` hand colors
out in turn — orange, teal, purple, red, blue, green, yellow, magenta,
cyan, brown, pink, olive, then round again; `show_sheets_of` and
`show_chords_of` take green, yellow and red, as Cubit does; `gradient`
runs from purple through teal to yellow.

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
