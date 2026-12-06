# Fun sheets

A **fun sheet** is a layer of blocks along surfaces of the model, the same
distance from them all the way along. It is how a blocking captures a
surface: one layer of blocks per surface, which is what a fundamental
blocking asks for (Ledoux & Shepherd, *Topological and geometrical
properties of hexahedral meshes*, Engineering with Computers, 2010).

On the page: `M` to pick on the geometry, click the surfaces, `P`. From a
script:

```lua
gecko.fun_sheet{ surfaces = { 4 } }            -- along surface 4
gecko.fun_sheet{ surfaces = { 4, 7 }, share = 0.25 }
```

| Option     | What it sets                                                          |
| ---------- | --------------------------------------------------------------------- |
| `surfaces` | the surfaces of the model: the layer goes along every face on them    |
| `share`    | how thick: this share of the blocks behind, averaged; a third if left |

## What it does

The faces of the blocking classified on the surfaces are pillowed, as in
[Pillowing](pillowing.md): the blocks behind are drawn in and the layer
fills the space. The rules there all hold — the copies left on the surface
keep its classification, and a node drawn in slides on what the cells
beside it are on, or the sheet is refused.

Three things differ:

- **One depth.** Each face would give a depth of its own, `share` of its
  block; the sheet takes their mean, everywhere.
- **Parallel.** Each node drawn in goes that depth from every surface it
  was on: straight in from one, to where the offsets of two cross at a
  corner, and along a neighbouring surface it slides on to where it is
  that far from the surface it left.
- **Never inside out.** That depth is a share of the blocks' mean reach,
  face to face; at their corners they can be far thinner — the ring of an
  o-grid round a small pipe, at the corners of the square inside it. A
  sheet that would leave more blocks inside out than there were is laid
  again thinner, by 0.7 each time, and says so: *0.1552 thick, thinner
  than 0.2217 so that no block turns inside out*. Where a 2-fun sheet goes
  on through the blocks, those faces are drawn in no deeper than their own
  blocks allow, whatever the surface's depth.

On a cylinder, boxed, its box's corners on the rims, a sheet along the
wall puts the four inner corners on one smaller circle; with the top too,
the corners round the top go as far below it as they are in from the wall.

![The cylinder from above, boxed: one block, its corners on the rims.](img/fun-cylinder-before.png){ width="49%" } ![The same with a sheet along the wall: four blocks round a smaller box.](img/fun-cylinder-wall.png){ width="49%" }

*From above: the boxed cylinder, and a 1-fun sheet along its wall. Below, in section, the sheet along the wall and the top together, turning the corner.*

![A section through the cylinder with a sheet along its wall and top.](img/fun-cylinder-wall-top.png)

## When it cannot end on the surface: a 2-fun sheet

At each edge of its border the sheet ends on the face of the outer
boundary beyond, and its nodes slide along that face. That works where the
edge is **convex** — the face beyond stands square to the sheet's, give or
take 60°. It does not matter how many blocks stand round the edge between
the two: they hold the same nodes, and go with them. Where the face
beyond is **flush** with the sheet's, or rises from it at a **concave**
edge, a node would have to leave it; the sheet cannot end there.

An o-grid round a pipe in a box is the case of blocks in between: along a
side of the box, the side is one face of a corner block, whose diagonal
faces halve the box's edges. Beyond each diagonal is the box's next side,
square to the first: the sheet is one block, and the corners drawn in
slide down the next sides, taking the blocks beside with them.

![An o-grid round a pipe in a box, seen down the pipe.](img/fun-ogrid.png){ width="49%" } ![Along the top side: one block, its corners slid down the box's sides.](img/fun-ogrid-side.png){ width="49%" }

So it goes on into the blocks, through the faces between them, until it
reaches the outer boundary somewhere it can end, or comes round to itself:
a **2-fun sheet**, some of its blocks inside the model. It goes on **as
straight as it can**, as a sheet of hexahedra does: round each edge it is
stuck at, of the faces between blocks on the layer's side, it takes the
one nearest a half turn from its own. Round an edge with four blocks that
is the face opposite, so every block along the edge keeps its right
angles and the edge its four blocks; only where nothing straight is there
does it turn. It does not depend on how finely the blocks are cut.

On an L of three cubes:

| Along                           | The sheet                                                                                     |
| ------------------------------- | --------------------------------------------------------------------------------------------- |
| the floor of the step           | straight on under the tower, at the floor's level, to the far side                            |
| the bottom under the right cube | a quarter turn up between the cubes — flush, nothing straight — then straight up to the floor |
| the bottom under the left cube  | up between the cubes, then under the tower: straight up would end flush with its wall         |
| both halves of the bottom       | stays on them: a 1-fun sheet, its border convex all round                                     |

![The L of three cubes, in section.](img/fun-step.png)

![Along the floor of the step: straight on under the tower.](img/fun-step-floor.png){ width="49%" } ![Along the bottom under the right cube: up between the cubes.](img/fun-step-right.png){ width="49%" }

![Along the bottom under the left cube: up, then under the tower.](img/fun-step-left.png){ width="49%" } ![Along both halves of the bottom: a 1-fun sheet.](img/fun-step-bottom.png){ width="49%" }

*The L in section, then each row of the table in turn: the floor of the step, the bottom under the right cube, under the left one, and both halves of the bottom.*

The depth is still the surface's: `share` of the blocks along it,
averaged over its faces alone.

Going on can bring the sheet back onto itself — onto an edge that
already has two faces of it — and a sheet that branches cannot be laid,
so it is refused. The refusal says where it started going on: the edge
it could not end at, the face of the outer boundary beyond, how that face
stands and what it is on. A face beyond that is **flush and on nothing**
is usually part of the model no block fills — a branch pipe with no
blocks in it, its mouth a face in the wall of the pipe it leaves. Give
that part its blocks, and the sheet ends where it meets them.

## Curved

At a degree above 1, every edge of the inner side is put on the offset of
the surfaces too, and every face of it is the Coons patch of its edges.
That is exact on a cylinder, and only near on a sphere: on a face that
spans a sixth of it, the middle sags by a quarter of the depth. The
blocks are valid; their shape is the smoothing's to take further. It is
quick on purpose — under two seconds for 384 faces round a sphere, in a
release build on a laptop — so that it can be used as you build.

## Round curves: a pair of 3-fun sheets

```lua
gecko.fun_sheet{ curves = { 12 } }        -- or several: a series of curves
```

On the page: `M`, click the curves, `P`.

Two sheets are laid at once, **touching**: every block of one shares a face
with a block of the other, and those faces make one surface. It starts at
every edge on the curves, from the face between blocks nearest the
bisector of the two faces of the model along the edge, and goes on through
the blocks as straight as it can, as a 2-fun sheet does — until both
sheets can end, one on each side of it. At the curves, each sheet ends on
the faces of the model on its own side, its nodes sliding on them.

| Round                                    | The pair                                                                                                                                     |
| ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| a flat curve, two blocks round each edge | starts from the face between them, one sheet each side                                                                                       |
| a convex curve, one block round an edge  | refused: no face between blocks to start from — split the blocks first                                                                       |
| a concave curve, three blocks round it   | refused: the face nearest the middle is flush with one side, which that sheet could not end on — cut the blocks so that one splits the angle |

![Two cubes side by side on the twin model, in section.](img/fun-twin.png){ width="49%" } ![The pair of 3-fun sheets round the curve where the two bottoms meet.](img/fun-twin-pair.png){ width="49%" }

*Two cubes on the twin model, and the pair laid round the curve between their bottoms: one sheet each side of the face between the cubes.*

A pair that runs into somewhere it cannot go on — on the L, up between the
cubes into the corner of the step — is refused, and nothing is left of it.

## Trying it

`docs/tutorials/fun-sheets/` has the models above and a script for each,
to paste into the page's console once the model is open
(`gecko.load_cad("step.gcad")` from there, or the Open button):
`cylinder.lua` for 1-fun sheets, `step.lua` for 2-fun ones, `twin.lua` for
a pair of 3-fun sheets. Each says what to pick and what `P` does with it.
