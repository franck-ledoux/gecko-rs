# Showing sheets and chords

A blocking is understood by its **sheets** — the layers of blocks running
through it — and its **chords**, the rows of blocks threading it. This
tutorial shows them on one blocking, every way Gecko can: as blocks
(`primal`), as their middle surface or line (`dual`), and as their cells of
the mesh (`mesh`).

Everything is in `docs/tutorials/showing/`:

- `quarter_sphere.msh` — an eighth of a sphere of radius 1, meshed by gmsh
  from `quarter_sphere.geo`;
- `blocking.lua` — its blocking: a box, its corners on the sphere's curves,
  the three faces on the sphere pillowed, three cuts, smoothing. Twenty
  blocks, written by Gecko from a session on the page;
- `tour.lua` — every step below, each writing its picture.

```bash
cd docs/tutorials/showing
gecko run tour.lua
```

**In the page**: open `quarter_sphere.msh`, paste `blocking.lua` into the
console (`;`), then any of the lines below.

![The blocking: twenty blocks in an eighth of a sphere.](step-blocking.png)

The names used below — edge 17664, face 8448 of block 258, block 2 — are
the ones `blocking.lua` always makes. For another blocking, `gecko.shown()`
says what each sheet or chord shown is, and the page's readout names the
cell under the pointer.

## 1. Every sheet

```lua
gecko.show_all_sheets{ mode = "dual" }
```

![The seven sheets, dual, one color each.](step-all-sheets.png)

Seven sheets, one color each. `show_all_sheets` answers with the list —
an `id` for each, its color, its blocks:

```text
   1  sheet   8 blocks  #f08c14
   2  sheet   8 blocks  #149696
   3  sheet  12 blocks  #8c50c8
   …
```

The dual of a sheet is its **middle surface**: in each of its blocks, the
quadrangle through the midpoints of the four edges the sheet crosses. The
purple one runs flat across the bottom, through twelve blocks; the
yellow one is the layer the pillow laid under the sphere.

## 2. The pillow's layer, in two shells

The pillow laid one layer of blocks under the sphere, and a cut then split
it through its thickness: two sheets, one inside the other.

```lua
gecko.show_sheet(17664, { mode = "dual", color = "orange" })
gecko.show_sheet(17408, { mode = "dual", color = "teal", others = "hidden" })
```

![The outer shell, dual.](step-outer-shell.png){ width="49%" }
![The inner shell, the rest of the blocking hidden.](step-inner-shell.png){ width="49%" }

Each `show_sheet` **replaces** what was shown, as Cubit's *draw sheet*
does. `others = "hidden"` leaves the rest of the blocking out rather than
fading it.

## 3. One sheet, three ways

The flat layer of twelve blocks, as its blocks, as its middle surface, and
as its cells of the mesh — all of them, or one layer:

```lua
gecko.show_sheet(513, { mode = "primal", color = "purple" })
gecko.show_sheet(513, { mode = "dual", color = "purple" })
gecko.show_sheet(513, { mode = "mesh", color = "purple" })
gecko.show_sheet(513, { mode = "mesh", layer = 5, color = "purple" })
```

![The twelve blocks, primal.](step-sheet-primal.png){ width="49%" }
![Their middle surface, dual.](step-sheet-dual.png){ width="49%" }
![All their cells.](step-sheet-mesh-all.png){ width="49%" }
![The fifth layer of their cells.](step-sheet-mesh.png){ width="49%" }

Mesh mode meshes first if there is no mesh, at ten segments by default.
Without `layer` it draws every cell of the sheet's blocks, 12 000 here;
with `layer = 5`, the fifth layer of ten across the sheet, 1200 cells.
`gecko.clear_mesh()` takes the mesh away again.

## 4. The three sheets through a block

```lua
gecko.show_sheets_of(2, { mode = "dual" })
```

![The three dual sheets through block 2, green, yellow and red.](step-sheets-of.png)

One along each of the block's three directions, in green, yellow and red,
as Cubit draws them.

## 5. Chords

A chord is the row of blocks through a face, named by the face and the
block it was taken from. Its dual is the line through the middles of the
faces it crosses, drawn over everything:

```lua
gecko.show_chord(8448, 258, { mode = { "primal", "dual" }, color = "blue" })
gecko.show_all_chords{ mode = "dual" }
```

![One chord: its four blocks and its line.](step-chord.png){ width="49%" }
![Every chord, dual: eighteen lines.](step-all-chords.png){ width="49%" }

And its cells of the mesh: all of them, or one column, followed from block
to block:

```lua
gecko.show_chord(8448, 258, { mode = "mesh", color = "blue" })
gecko.show_chord(8448, 258, { mode = "mesh", column = { 5, 5 }, color = "blue" })
```

![Every cell of the chord's four blocks: 4000 of them.](step-chord-mesh-all.png){ width="49%" }
![One column of the chord's cells: forty of them.](step-chord-mesh.png){ width="49%" }

## 6. Several at once, and hiding some

`add = true` keeps what is shown; `gecko.hide` takes one `id`, a list of
them, or nothing for all.

```lua
local outer = gecko.show_sheet(17664, { mode = "dual", color = "orange" })
local chord = gecko.show_chord(8448, 258, { mode = "dual", color = "blue", add = true })
local three = gecko.show_sheets_of(2, { mode = "dual", add = true })
gecko.hide({ three[1].id, three[2].id, three[3].id })
```

![The outer shell, a chord and the three sheets of block 2, together.](step-together.png){ width="49%" }
![The three sheets hidden: the shell and the chord left.](step-hidden.png){ width="49%" }

## 7. How thick, block by block

```lua
gecko.show_sheet(17664, { mode = "primal", gradient = true })
```

![The outer shell colored by thickness, purple thin to yellow thick.](step-gradient.png)

Each block colored by its thickness across the sheet, from purple for the
thinnest through teal to yellow for the thickest: where the pillow's layer
is thin under the sphere, and where it is thick.

## 8. Curved

At degree 3 the blocks follow the sphere, and so do their middle
surfaces:

```lua
gecko.set_degree(3)
gecko.show_sheet(17664, { mode = "dual", color = "orange" })
gecko.show_sheet(17408, { mode = "dual", color = "teal", add = true })
```

![The two shells at degree 3, curved like the sphere.](step-curved.png)

## In the page

The same lines in the console draw the same things in the page, the rest of
the blocking faded: the outer shell dual and a chord, primal and dual.

![The page: the outer shell's middle surface in orange, a chord's blocks and line in blue.](page.png)

## What to know

- **Options** are words, checked: a misspelt mode, choice or option is
  refused, saying what there is — `"dula" is not a mode: the modes are "primal", "dual" and "mesh"`. The whole list is in
  [Showing a sheet](../../user-guide/sheets.md#showing-a-sheet).
- **Colors** are fourteen names — red, orange, yellow, green, teal, cyan,
  blue, purple, magenta, pink, brown, gray, black, white — or any
  `"#rrggbb"`: see [Colors](../../user-guide/sheets.md#colors).
- **What is shown is not the model**: no step of undo, nothing in the
  session's script, and it goes when the topology changes — a cut or a
  pillow makes the sheet something else.
- **`gecko.render`** draws what is shown, as `tour.lua` does.
