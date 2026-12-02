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

Two things differ:

- **One depth.** Each face would give a depth of its own, `share` of its
  block; the sheet takes their mean, everywhere.
- **Parallel.** Each node drawn in goes that depth from every surface it
  was on: straight in from one, to where the offsets of two cross at a
  corner, and along a neighbouring surface it slides on to where it is
  that far from the surface it left.

On a cylinder, boxed, its box's corners on the rims, a sheet along the
wall puts the four inner corners on one smaller circle; with the top too,
the corners round the top go as far below it as they are in from the wall.

## When it cannot end on the surface: a 2-fun sheet

At each edge of its border the sheet ends on the face of the outer
boundary beyond, and its nodes slide along that face. That works where the
edge is **convex** — one block round it, a box's edge. Where the face
beyond is **flush** with the sheet's, or rises from it at a **concave**
edge, a node would have to leave it; the sheet cannot end there.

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

The depth is still the surface's: `share` of the blocks along it,
averaged over its faces alone.

## Curved

At a degree above 1, every edge of the inner side is put on the offset of
the surfaces too, and every face of it is the Coons patch of its edges.
That is exact on a cylinder, and only near on a sphere: on a face that
spans a sixth of it, the middle sags by a quarter of the depth. The
blocks are valid; their shape is the smoothing's to take further. It is
quick on purpose — under two seconds for 384 faces round a sphere, in a
release build on a laptop — so that it can be used as you build.

## What is not done yet

- **3-fun sheets**, a pair along a series of curves.

## Trying it

`docs/tutorials/fun-sheets/` has the two models above and a script for
each, to paste into the page's console once the model is open
(`gecko.load_cad("step.gcad")` from there, or the Open button):
`cylinder.lua` for 1-fun sheets, `step.lua` for 2-fun ones. Each says
which surfaces to pick and what `P` does with them.
