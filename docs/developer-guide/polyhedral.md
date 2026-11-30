# Polyhedral blocks and T-junctions

A design note, written before the code and meant to be argued with. It
reopens the door [the cellular note](cellular.md) closed on purpose:
general polyhedra and T-junctions.

## What is asked

- **Blocks of any polyhedral shape**, even ones that cannot be meshed
  straight away; and **faces of any polygonal shape**.
- **T-junctions**: a face of one block against two or more faces of others.
- **Hexahedral meshes in the end.** Pyramids and tetrahedra later, inside
  some blocks.
- Which operations work on what is to be **listed**, operation by
  operation — the table below is that list, to be argued with.

## The idea: general cells, and a hexahedron as a view of them

Two things are kept apart that the structure today keeps together.

**The topology is general.** A node; an edge between two nodes; a face, a
cycle of three or more edges; a block, a closed shell of faces, each with
the side it is seen from. Nothing in it says four or six or eight.

**A T-junction is conforming topology.** A block whose top meets two
blocks above it does not have a face touching two faces: its top **is**
two faces, or one face with five or six nodes, the node of the junction
hanging on what still looks like one side. Geometrically it is a
hexahedron with a hanging node; topologically it is a polyhedron with
more than eight nodes. Gluing, walking round a cell, undo, classification
— everything that is about adjacency — stays exactly defined, because
every face is still shared by at most two blocks.

**A hexahedron is a frame laid over that.** A block may carry one: eight
of its nodes as its corners, each of its twelve logical edges as a **chain**
of edges from one corner to the next, each of its six logical faces as the
faces between four chains. A block with a frame is a hex block to every
structured algorithm — sheets, chords, the mesher, the curved blocks — and
a hanging node is a node partway along a chain. A block without one is a
polyhedron: it takes part in everything topological, and nothing
structured is asked of it. Faces likewise: a polygon may carry a quad
frame, four of its nodes as corners.

Today's blocks are the special case where every chain is one edge long,
and the frame is found rather than stored. That case keeps a fast path,
so a model of hexahedra pays nothing for the door being open.

The rule that makes frames worth having: **the frame is checked, not
trusted.** `validate()` gains: the chains of a frame are connected, end at
its corners, cover the block's edges between them, and the logical faces
close.

## The structure: two ways to write it

|                        | **A. Cells, generalised**                                                                                                                | **B. A combinatorial map of our own**                                                     |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| What changes           | `[NodeId; 4]`, `[EdgeId; 12]`, `[FaceId; 6]` become runs in shared arrays, with an orientation bit per face of a block; frames are added | darts with plain `u32` betas (16 B a dart), cell attributes stored per cell, not per dart |
| Memory                 | about what it is today for hexahedra; a polyhedron costs its incidences                                                                  | ~400 B a hex block, as measured with plain betas                                          |
| Work on the structure  | 1–2 weeks, as the cellular note estimated                                                                                                | 1–2 weeks for the map                                                                     |
| Work on the operations | each keeps its code; it learns to refuse a polyhedron, then to handle one                                                                | every operation rewritten on darts: sheets, chords, pillows, gluing, extrusion — 6+ weeks |
| Risk in a few weeks    | low: every test and script keeps running throughout                                                                                      | high: nothing works until the operations are back                                         |

**Recommended: A.** A combinatorial map would give the topology for
free, but the topology is the small part; the frames above are needed
either way, because the structured algorithms need a hexahedron to work
on, and on a map they would be written again from nothing.

## A dart interface over the cells

A combinatorial map is still the model this structure is closest to, and
with no hurry to change, storing one may well be worth it — on four
conditions: a map of our own with plain `u32` betas and attributes per
cell rather than per dart; **stable cell ids** kept by every operation,
because scripts, undo, groups and the curved shapes all name cells; a
migration behind the same `Blocking` interface, checked by differential
tests between the two engines, as the move to cells was; and the frames
above, which a map does not give either.

The way to keep that door open without paying for it now: **darts
computed, not stored.**

**A dart** is an edge of a face as one block sees it: the face, which of
its two sides, and the place in its cycle read from that side.

```rust
pub struct Dart {
    face: FaceId,
    side: u8, // 0 or 1: whose view of the face
    at: u16,  // the place in the face's cycle, as that side reads it
}
```

A hex block has twenty-four of them, six faces of four — the darts a
3-map gives it. A face of a patch, with no block either side, has its
side-0 darts and nothing beyond them.

**The three betas**, each derived from what is stored:

| beta | goes to                                                           | costs                               |
| ---- | ----------------------------------------------------------------- | ----------------------------------- |
| β1   | the next edge round the same face, the same side                  | O(1)                                |
| β2   | the other face **of the same block** at that edge, the other way  | a look through the block's faces    |
| β3   | the same edge on the other side of the face — the block next door | O(1); free where that side is empty |

and the orbits are the usual ones: a face ⟨β1, β3⟩, a block ⟨β1, β2⟩, an
edge ⟨β2, β3⟩, a node ⟨βi∘βj, i < j⟩.

**What it gives.** Algorithms can be written as dart walks from the
start: a sheet is the darts parallel to an edge, crossed from block to
block by β3 and turned within one by β1 β1; a chord is the walk through
opposite faces. The orientation question — which way a shared face is
wound for each block — is answered once, inside β3, instead of in every
operation. And a T-junction costs nothing here: its faces are ordinary
quadrangles, each shared by two blocks.

**What it does not cost.** No memory: nothing is stored that is not
stored already, bar what the derived cache keeps to make β2 quick. No
renaming: a dart is made of cell ids, which do not change, so the
attributes stay on the cells and nothing has to follow a representative
dart round the map. Edits stay cell operations; `sew3`, if it is wanted
as a name, is `glue_faces`.

**What it leaves for later.** A stored map makes every beta a read and
sewing a primitive edit. If, after phase 3, most of the code is written
as dart walks, storing the darts becomes a change **inside** the
structure, behind an interface already shaped for them — and the
differential tests are what say the two agree.

## Meshing

- **A framed block is meshed structured**, as now. A hanging node adds one
  constraint: a logical edge's segment count is the **sum** of its chain's.
  Sheets stop being independent — today each one has its own count — and
  become a small integer system: a T-junction where one edge meets two
  says `n = a + b`. Consistent systems are meshed; one that is not is
  refused, naming the junction.
- **A polyhedron without a frame is not meshed**, in the first version:
  `mesh` meshes everything else and says which blocks it left out.
- **Later**: pyramids and tetrahedra in chosen blocks; and, for the
  polyhedra whose corners all have three edges — prisms among them — one
  hexahedron per corner, which needs no new mesher.

## The operations, one by one

What each does with a polygonal face, a framed block with T-junctions, and
a polyhedron. **Phase** is when, in the plan below; "refuses" means a
message that names the cell, never a silent skip.

| Operation                                      | Framed, with T-junctions                    | Polyhedron                                 | Phase |
| ---------------------------------------------- | ------------------------------------------- | ------------------------------------------ | ----- |
| `create_cube`, `add_block`, `box_geometry`     | as now                                      | —                                          | 1     |
| `add_polyhedron` (new): faces as node cycles   | finds a frame if there is one               | yes                                        | 2     |
| `add_face`, `add_slab`, `face_on_surface`      | polygons allowed for `add_face`             | —                                          | 2     |
| `move_node`, `freeze`, `classify_*`, groups    | as now: they are about cells, not shapes    | as now                                     | 1     |
| `remove_block(s)`, `remove_face`               | as now                                      | as now                                     | 1     |
| `glue_faces`                                   | two faces of the same number of nodes       | the same                                   | 2     |
| `glue_onto` (new): one face onto several       | makes the T-junction                        | the same                                   | 3     |
| `split_sheet`                                  | crosses a T-junction along its chain        | **stops** at a polyhedron                  | 3     |
| `split_block` (new): cut one block, or a set   | leaves T-junctions on the border of the set | —                                          | 3     |
| `remove_sheet`, `remove_chord`, `pillow_chord` | along chains                                | refuses                                    | 3     |
| `pillow`, `pillow_blocks`                      | as now on quad faces                        | a layer of prisms on polygons              | 4     |
| `extrude_face`, `extrude_patch`                | as now                                      | a polygon extrudes to a prism              | 4     |
| `smooth` (blocks)                              | as now                                      | corners of three edges as now; others held | 1 / 4 |
| curved blocks, `set_degree`, `move_control`    | along the frame                             | refuses                                    | 3     |
| `mesh`, `smooth_mesh`, exports                 | with the chain constraint                   | left out, and said so                      | 1 / 3 |
| the page: drawing, picking, hover              | polygons drawn as fans                      | the same                                   | 2     |

## The plan

1. **The structure generalised, nothing else.** Variable faces and
   blocks, frames, the dart interface, `validate()`, snapshot and
   footprint. Every existing
   test and script passes unchanged, and the footprint of a hex model
   stays where it is. *1.5–2 weeks.*
1. **Polygons and polyhedra you can make and see.** `add_polyhedron`,
   polygonal patches, gluing polygons, the page drawing and picking them,
   VTK output of the blocking with polyhedral cells. *About a week.*
1. **T-junctions.** `split_block` and `glue_onto` to make them; chains in
   sheets, chords and the curved blocks; the mesher's segment constraint.
   *About two weeks.*
1. **Polyhedra in the operations.** Pillowing and extrusion of polygons,
   smoothing round corners of more than three edges.
1. **Meshing what is not a hexahedron.** Pyramids, tetrahedra, one
   hexahedron per corner.

Phases 1 to 3 are what "a few weeks" can hold; the estimates are
estimates, and the first phase will make the others sharper.

## Decided

- **A model with a polyhedron in it is meshed**, all but the polyhedra,
  and `mesh` says which blocks it left out.
- **T-junctions are made both ways**: by cutting part of a model
  (`split_block`) and by gluing one face onto several (`glue_onto`).
- **A face with a hanging node is two faces**, each a quadrangle, wherever
  only hex blocks meet. A face of more than four nodes is for a polyhedron.
