# Chords

A **sheet** is a layer; a **chord** is a thread. Both are dual to the blocks:
a sheet is what a family of parallel edges sweeps out, and a chord is the
curve that goes in at one face of a block, out at the face opposite, and on
into whatever is glued there.

Exactly one chord runs through any face — a face has one pair of opposite
faces across its own block — which is why **one click names one**. Click a
face and hold `⇧`, and the chord through it lights up.

## What the walk is

In at a face, out at the face opposite, through it into the block glued on
the other side, and again. It stops in two ways:

- at the **boundary**, where nothing is glued on to go to. The walk goes both
  ways from the face it was asked about, so a chord ending at two boundaries
  comes back whole however it was clicked;
- when it **closes into a ring**, coming back to the face it started from.

Which block a face was clicked on does not change its chord. An internal face
has one on each side and the thread crosses it once either way — a property of
walking both ways, not a coincidence.

!!! note "A chord that meets itself is refused"
    A chord can come back through a block it has already crossed, by a
    different pair of faces. Removing that would take one block away twice,
    and laying a layer along it would ask one block to shrink in directions
    it has already shrunk in. Both are refused, with the face named.

    A **ring** is not this: it crosses each of its blocks once and comes back
    to the start. Rings are fine.

## Removing a chord

Select a face and press `⇧Del`. Every block the chord crosses goes, one
[removal](gluing.md#removing-a-block) after another, so whatever each of them
was glued to comes out closed again. A chord taken out of the middle of a
blocking leaves a **tunnel** with sound walls, not a hole needing repair.

![A slab of three by three blocks.](img/chord-slab.png){ width="49%" } ![The row through its middle removed: a tunnel.](img/chord-removed.png){ width="49%" }

*A slab of nine blocks, and the chord through the middle of its left side removed.*

From a script:

```lua
local faces = gecko.faces()
gecko.remove_chord(faces[1].id, faces[1].block)
```

The status line says how many blocks went, before and after.

## An o-grid along a chord

Select a face and press `⇧P`. What is pillowed is the chord's **side**: the
four faces of each of its blocks that the chord does not cross. Each of those
blocks draws its four side faces in and a ring of four new blocks fills the
space, so a cross-section of the chord goes from one block to five.

That is the o-grid — the pattern for putting a boundary layer round a hole, or
for getting a decent mesh out of a cylinder.

![Three by three by three blocks seen end on, the middle row wrapped in an o-grid.](img/chord-ogrid.png)

*The middle row of a 3 × 3 × 3 grid, end on, after `⇧P`: each of its blocks is now five.*

```lua
gecko.pillow_chord(face, block)
```

**The two ends stay where they are.** The faces at the ends of the chord are
deliberately left out of the patch, so the tube is open at both ends. A node
on an end face belongs to two of the side faces and to nothing else, so it
moves along the mitre of those two: inwards across the chord, and not one bit
along it. A chord ending on the model's surface keeps its ends flush with it.

Pillowing moves nodes, so the rules of [pillowing a
patch](pillowing.md#what-happens-to-the-classification) apply: the copy left
behind keeps what the node was pinned to, the node drawn in slides on what the
cells beside it are on, and an o-grid that would take one of them off the
model is refused. The `tolerance` is no longer read; scripts that pass it
still run.

## Collapsing a chord

Select two nodes that are **opposite corners of a face** and press `⇧C`:

```lua
gecko.collapse_chord(a, b)
```

The chord through that face is flattened along that diagonal and goes. In
each of its blocks, the two edges along the chord that start from the
diagonal's corners become one, so the block is flat. Its four sides close
onto each other two by two, each pair sharing the edge that was not on the
diagonal, and the blocks either side of them are glued face to face. A
side on the outside closes onto its partner, which is on the outside
afterwards. In a section, every quadrangle of the chord folds along a
diagonal.

![The slab from above: nine blocks.](img/chord-slab-top.png){ width="49%" }
![The middle block collapsed along the diagonal of its top face.](img/chord-collapsed-top.png){ width="49%" }

![The slab after the collapse: eight blocks, one piece.](img/chord-collapsed.png)

*A slab of 3 × 3 blocks from above, before and after collapsing the chord through the middle block's top face along its diagonal from (1, 1, 1) to (2, 2, 1). The slab is one block high, so the chord is that block alone: it goes, the two corners of the diagonal become one node halfway — at the top and at the bottom — and the blocks round it close onto each other two by two, still one piece.*

Each pair of nodes made one goes where the model lets it:

| The two nodes are on            | The node they become                                  |
| ------------------------------- | ----------------------------------------------------- |
| nothing                         | halfway between them                                  |
| one thing, or one on nothing    | on it, projected from halfway                         |
| two things that share something | on what they share: the curve between two surfaces, … |
| two things that share nothing   | **refused**: the top and bottom rims of a cylinder    |

A frozen node stays where it is, and two frozen ones apart refuse the
collapse. So does a block or a face outside the chord that holds both nodes
of a pair: it would be flattened too. Refused, nothing changes. Opening a
chord, the other way round, is to come.

## Showing a chord

As a [sheet](sheets.md#showing-a-sheet) is shown, and with the same options:

```lua
gecko.show_chord(face, block, { mode = { "primal", "dual" } })
gecko.show_chord(face, block, { mode = "mesh" })                       -- all its cells
gecko.show_chord(face, block, { mode = "mesh", column = { 5, 5 } })   -- one column of them
gecko.show_chords_of(block)                                            -- the three through a block
gecko.show_all_chords{ mode = "dual" }                                 -- every chord, one color each
```

As for sheets, a show replaces what was shown unless given `add = true`,
and `gecko.hide` takes one `id`, a list of them, or nothing for all.

| mode     | what is drawn                                                                                |
| -------- | -------------------------------------------------------------------------------------------- |
| `primal` | its blocks, solid                                                                            |
| `dual`   | the line through the middles of the faces it crosses — over everything, since it runs inside |
| `mesh`   | its cells of the mesh — all of them, or one column, followed from block to block             |

`column = { i, j }` counts from 1 across the chord, in the frame of the
block it was named from; from there the column is followed through the
faces between the blocks, whichever way each of them is turned. `gradient`
colors each block by the size of the faces the chord crosses. The colors
are those of [sheets](sheets.md#colors).

![A chord shown primal and dual: its three blocks, and the line through them.](img/show-chord.png){ width="49%" }
![A chord and a sheet shown dual together, crossing.](img/show-chord-and-sheet.png){ width="49%" }

![All its cells of the mesh.](img/show-chord-mesh-all.png){ width="49%" }
![One column of its cells of the mesh.](img/show-chord-mesh.png){ width="49%" }

## Chords and sheets together

|                     | sheet                                    | chord                                   |
| ------------------- | ---------------------------------------- | --------------------------------------- |
| named by            | an edge                                  | a face, and the block it was clicked on |
| what it is          | a layer of blocks                        | a thread of blocks                      |
| closure             | the opposite **edge** in a quadrangle    | the opposite **face** in a block        |
| removing it         | the two sides end up glued to each other | leaves a tunnel                         |
| the other operation | [cut it in two](sheets.md)               | wrap it in an o-grid                    |

A chord is the intersection of two sheets, which is worth knowing when a
blocking surprises you: three chords run through every block, one per pair of
opposite faces.
