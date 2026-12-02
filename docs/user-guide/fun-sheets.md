# Fun sheets

A **fun sheet** is a layer of blocks along surfaces of the model, the same
distance from them all the way along. It is how a blocking captures a
surface: one layer of blocks per surface, which is what a fundamental
blocking asks for (Ledoux & Shepherd, *Topological and geometrical
properties of hexahedral meshes*, Engineering with Computers, 2010).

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

## Curved

At a degree above 1, every edge of the inner side is put on the offset of
the surfaces too, and every face of it is the Coons patch of its edges.
That is exact on a cylinder, and only near on a sphere: on a face that
spans a sixth of it, the middle sags by a quarter of the depth. The
blocks are valid; their shape is the smoothing's to take further. It is
quick on purpose — under two seconds for 384 faces round a sphere, in a
release build on a laptop — so that it can be used as you build.

## What is not done yet

- **A 2-fun sheet**: faces on the surfaces that stop inside the blocking,
  away from its outer boundary. The sheet is refused, naming the edge where
  they stop; it will be closed by the shortest surface through the blocks.
- **3-fun sheets**, a pair along a series of curves.
- The page: for now, from a script.
