# Scripting

The console is in the page: `;`, or the chevron in the toolbar. It is a
real Lua 5.4 interpreter, running in a WebAssembly module beside the
kernel's, so loops and conditionals drive the model the same way the mouse
does.

```lua
for i = 1, 3 do
  gecko.create_cube{ origin = {i * 1.5, 0, 0} }
end
```

Enter runs what you have typed; shift-enter makes a new line. The arrows
walk back through what you have run. `Esc` puts the console away — and a
key pressed into it is **typing**, console or not, so the application's own
shortcuts are asleep while it has the focus. Click the model to wake them.

## The session writes itself down

Every command the interface sends appears in the console as the line of Lua
that would have made it:

```
gecko.create_cube{ origin = {0, 0, 0}, size = 1 }   ← the button
> gecko.box_geometry{ margin = 0 }                   ← typed
```

So the history is one list whichever door you used. `gecko.script()` reads
it back, and **save** writes it out as a `.lua` you can run again. **save
blocking**, beside it, writes the blocks alone, without the history or the
geometry: see [Another geometry under the same
blocks](geometry.md#another-geometry-under-the-same-blocks).

An undo takes its line **off** rather than writing `gecko.undo()`: what
comes out is a recipe for where the session now is, not a diary of
everything anybody tried.

## Running one again

**Open** takes a `.lua` as well as a `.msh` — the same button, since "open"
is the same question whether the file is a model to work on or a session to
play back. Dropping a script on the window does the same.

The session is **emptied first**. A script describes a session from nothing
— it starts by making a cube or opening a geometry — so run on top of a
model it would describe something else. Blocks, geometry and mesh all go,
and the console says so before the script's own output.

It is **one step of undo**: the reset and the whole replay come back off
together if it was the wrong file.

A script that opens a geometry by name needs that file within reach. In the
terminal that is the folder you ran `gecko` in; in the page, **drop the
`.msh` and the `.lua` together** — a dropped file is kept by name, and the
script finds it there.

!!! note "A geometry is named, not carried"
    `gecko.load_geometry("cylinder.msh")` sends the *contents* of the file
    to the kernel, because a browser has no path to give. The script keeps
    the **name**, so the `.msh` has to be beside the script when it runs
    again. The header the file is written with says so.

## Writing it

Required arguments are positional; optional ones live in a table at the
end. That is why `gecko.mesh{ segments = 8 }` has no brackets — Lua's own
shorthand for a call with one table.

|                                                                                                                                             |                                                                                                          |
| ------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| `gecko.create_cube{ origin = {0,0,0}, size = 1 }`                                                                                           | and `add_block{ … }` with eight corners                                                                  |
| `gecko.face_on_surface(tag)`                                                                                                                | a quadrangle on a geometric surface                                                                      |
| `gecko.frame_field_blocking(tag)`                                                                                                           | a geometric surface cut into quadrangles along its cross field, each a face                              |
| `gecko.show_cross_field(tag)`, `gecko.hide_cross_field()`                                                                                   | the cross field of a surface shown, or not                                                               |
| `gecko.medial_axis_blocking(tag, { size, tolerance })`                                                                                      | a planar surface cut into quadrangles along its medial axis, each a face                                 |
| `gecko.medial_axis_blocking({ tags }, { size, tolerance })`                                                                                 | several planar surfaces at once, or every one with no tag, meeting node to node                          |
| `gecko.show_medial_axis(tag, { tolerance, size, quads })`, `gecko.hide_medial_axis()`                                                       | the medial axis of a planar surface shown, or not                                                        |
| `gecko.add_face({ {x,y,z}, … }, { on = …, surface = … })`                                                                                   | one by hand, welded to what it is laid against                                                           |
| `gecko.add_slab({ {x,y,z}, … }, { thickness = … })`                                                                                         | a thin block on four points, welded the same way                                                         |
| `gecko.remove_face(id)`                                                                                                                     | one face of a patch                                                                                      |
| `gecko.extrude_patch(face, 0.5)`                                                                                                            | the whole sheet, into blocks; ± either way                                                               |
| `gecko.smooth{ rounds = 5, share = 0.5 }`                                                                                                   | every block towards a cube, geometry respected; `method = "laplace"` averages instead                    |
| `gecko.smooth_mesh{ rounds = 5, share = 0.5 }`                                                                                              | every node of the mesh likewise; the blocking untouched                                                  |
| `gecko.aero_block{ vehicle = {1}, far = {2}, layers = 4, first = 0.05 }`                                                                    | layers of blocks from the vehicle to the far field — see [Blocking around a vehicle](aero.md)            |
| `gecko.remove_block(id)`, `gecko.glue_faces(a, b)`                                                                                          |                                                                                                          |
| `gecko.remove_blocks({ id, … })`                                                                                                            | several, as one step                                                                                     |
| `gecko.extrude_face(face, block, height)`                                                                                                   |                                                                                                          |
| `gecko.pillow({ {face, block}, … })`                                                                                                        | a bare `face` has its block found                                                                        |
| `gecko.pillow_blocks({ id, … }, { outer = true })`                                                                                          | round the blocks, towards them                                                                           |
| `gecko.fun_sheet{ surfaces = { tag, … }, share = 1/3 }`                                                                                     | a layer along surfaces, parallel to them — see [Fun sheets](fun-sheets.md)                               |
| `gecko.remove_chord(face, block)`                                                                                                           | the whole thread through a face                                                                          |
| `gecko.pillow_chord(face, block)`                                                                                                           | an o-grid along it                                                                                       |
| `gecko.split_sheet(edge, 0.5)`, `gecko.remove_sheet(edge[, close])`                                                                         | `close = false` leaves the gap open                                                                      |
| `gecko.set_segments(edge, 8)`                                                                                                               | on the whole sheet                                                                                       |
| `gecko.move_node(id, {x,y,z}, { carrying = {…}, snap = 0 })`                                                                                | moves those nodes and nothing else                                                                       |
| `gecko.classify_node(ids, dim, tag)`, `unclassify_node(ids)`                                                                                | one id or a list                                                                                         |
| `gecko.classify_edge(ids, dim, tag)`, `classify_face(ids, dim, tag)`                                                                        | `tag` may be a list, taken as one                                                                        |
| `gecko.unclassify_edge(ids)`, `unclassify_face(ids)`                                                                                        | kept on nothing until put back                                                                           |
| `gecko.merge_curves(tags)`, `merge_surfaces(tags)`                                                                                          | one entity standing in for the pieces                                                                    |
| `gecko.merge_smooth{ angle }`                                                                                                               | merges what meets within `angle`°, 10 by default                                                         |
| `gecko.classify_face(ids, dim, tag, { down = true })`                                                                                       | corners and sides onto the rim too                                                                       |
| `gecko.freeze_node(ids)`, `gecko.thaw_node(ids)`                                                                                            |                                                                                                          |
| `gecko.load_geometry(path)`, `gecko.clear_geometry()`                                                                                       |                                                                                                          |
| `gecko.load_cad(path)`                                                                                                                      | an exact geometry, from a `.gcad`                                                                        |
| `gecko.save_blocking(path)`, `gecko.load_blocking(path)`                                                                                    | the blocks alone, as a `.gblock`: [Another geometry](geometry.md#another-geometry-under-the-same-blocks) |
| `gecko.symmetry_planes()`, `gecko.show_planes{...}`, `gecko.mirror{ plane }`, `gecko.symmetrize{ plane }`, `gecko.symmetrize_mesh{ plane }` | planes of symmetry, and the blocks and the mesh made symmetric: [Planes of symmetry](symmetry.md)        |
| `gecko.help(name)`                                                                                                                          | how a function is called and what it does: [Help](#help)                                                 |
| `gecko.files()`                                                                                                                             | what can be opened by name here                                                                          |
| `gecko.box_geometry{ surfaces = {…}, margin = 0.02 }`                                                                                       | 2% round each half-side by default                                                                       |
| `gecko.classify{ tolerance = 0.02 }`                                                                                                        |                                                                                                          |
| `gecko.mesh{ segments = 10 }`, `gecko.clear_mesh()`                                                                                         |                                                                                                          |
| `gecko.export_vtk(path)`                                                                                                                    | meshes first if it has to                                                                                |
| `gecko.set_degree(3)`                                                                                                                       | every block of that degree, 1 to 8: [Curved blocks](curved.md)                                           |
| `gecko.export_curved_vtk(path)`                                                                                                             | the blocks as Lagrange hexahedra, at a degree above 1                                                    |
| `gecko.export_fields(path)`                                                                                                                 | the fields the last `aero_block` was steered by, for ParaView                                            |
| `gecko.move_control(cell, id, {i, …}, {x,y,z})`                                                                                             | a control point inside a curved cell on nothing                                                          |
| `gecko.undo()`, `gecko.set_history(n)`                                                                                                      |                                                                                                          |
| `gecko.show_sheet(edge, { mode, color, gradient, others, layer })`                                                                          | a sheet shown `primal`, `dual` or `mesh`: [Showing a sheet](sheets.md#showing-a-sheet)                   |
| `gecko.show_chord(face, block, { … column })`                                                                                               | a chord likewise: [Showing a chord](chords.md#showing-a-chord)                                           |
| `gecko.show_sheets_of(block, { … })`, `gecko.show_chords_of(block, { … })`                                                                  | the three through a block                                                                                |
| `gecko.show_all_sheets{ … }`, `gecko.show_all_chords{ … }`                                                                                  | every one of them; with `add = true` kept beside what is shown                                           |
| `gecko.shown()`, `gecko.hide(id)`                                                                                                           | what is shown; `hide()` for all of it                                                                    |
| `gecko.group(name, blocks, { written = true })`                                                                                             | put blocks in a group, making it if there is none of that name                                           |
| `gecko.ungroup(name, blocks)`                                                                                                               | take them out; the group stays                                                                           |
| `gecko.rename_group(name, to)`, `gecko.drop_group(name)`                                                                                    |                                                                                                          |
| `gecko.reset()`                                                                                                                             | an empty session: no blocks, no geometry, no mesh — one step of undo                                     |

And the reads, each a plain table:

| read                                                 | what it gives                                                                                 |
| ---------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| `nodes()`, `edges()`, `faces()`, `blocks()`          | every cell: its id, where it is, what it is on                                                |
| `stats()`                                            | the counts                                                                                    |
| `groups()`                                           | each group: `name`, `blocks`, whether it is `written` to the VTK                              |
| `entities()`                                         | every entity of the geometry, `{dim, tag}`                                                    |
| `sheet(edge)`                                        | the sheet through an edge: its `edges`, `blocks` and `segments`                               |
| `sheet_cells(edge)`                                  | the same sheet cell by cell — `nodes`, `edges`, `faces`, `blocks`, and the blocks `beside` it |
| `chord(face, block)`                                 | the chord through a face: its `blocks` and the `edges` along it                               |
| `quality(metric)`, `fidelity{ tolerance = 0.25 }`    | the mesh measured: see [Meshing](meshing.md#how-good-it-is)                                   |
| `edge_curves()`, `face_patches()`, `block_volumes()` | at a degree above 1, each curved edge, face and block: degree, control points, knots, weights |
| `curved_quality()`                                   | the curved blocks measured: see [Curved blocks](curved.md#is-it-sound)                        |
| `vtk()`                                              | the mesh as VTK text, or `nil` with none                                                      |
| `script()`                                           | the session written out as Lua                                                                |
| `geometry()`, `polyline(curve)`, `closest(point)`    | what each entity of the geometry is, in numbers — to plan a blocking from                     |
| `blocking()`                                         | the whole structure and what is wrong with it                                                 |

A picture is `render("view.png", { … })`, from a terminal. The last two
rows and `render` are in [Scripts run by programs](programs.md).

```lua
for _, node in ipairs(gecko.nodes()) do
  if node.on == nil then              -- on nothing: nil, not a sentinel
    gecko.freeze_node(node.id)
  end
end
```

A refusal from the kernel is raised as a Lua error, so a chunk stops where
it went wrong rather than carrying on over a mistake. `pcall` catches it if
that is what you want.

## Help

`gecko.help("show_sheet")` — or `gecko.help(gecko.show_sheet)` — says how a
function is called, what it does, and which page of this guide says the
rest:

```
> gecko.help("split_sheet")
gecko.split_sheet(edge, at)
Cut the sheet through an edge in two, at `at` along it, from 0 to 1.
https://franck-ledoux.github.io/gecko-rs/user-guide/sheets/#cutting
```

`gecko.help()` lists every function, one line each. It works the same in
the page and from a terminal.

In the page's console, **Tab** completes what you are typing — `gecko.sh`
becomes `gecko.show_`, and the functions it could be are listed under the
line; a click on one puts it in. Once the name is a function, or while you
are between its brackets, its call and what it does are shown there too,
with a link to its page here. Completion reaches any table, not only
`gecko`: what a script defined, and Lua's own `string`, `math` and the rest.

The book in the toolbar opens this guide, in a tab of its own.

## Without a browser

The same API, the same scripts, from a terminal:

```bash
gecko run sweep.lua
```

```lua
gecko.load_geometry("cylinder.msh")
gecko.box_geometry{ margin = 0 }
for _, n in ipairs({ 2, 4, 8 }) do
  gecko.mesh{ segments = n }
  local m = gecko.stats().mesh
  print(string.format("%d segments: %d hexahedra", n, m.hexes))
  gecko.export_vtk(string.format("mesh-%d.vtk", n))
end
```

`gecko run sweep.lua --json` writes the run up as one JSON object instead —
what it printed and returned, and the mesh's quality and fidelity — for a
program to read; see [Scripts run by programs](programs.md).

`gecko run` and the page are **two sessions**, not one: a script run in the
terminal shows nothing, and a script run in the console is the one you
watch. What they are not is two implementations — the binding is one trait
four methods wide, and a test runs the same script through both hosts and
checks the bytes it produces agree.

## Files

A script opens a file **by name**. What a name reaches depends on where the
page came from:

| where it came from                        | what a name reaches                                       |
| ----------------------------------------- | --------------------------------------------------------- |
| the terminal (`gecko run`)                | the working directory; absolute paths in full             |
| served by `gecko` on your machine         | the folder `gecko` was started in; absolute paths in full |
| a static host, such as the published page | the files you handed the page                             |

`gecko.files()` lists them, wherever you are.

### On the published page: hand it the file first

**Drop a file on the window**, or open it with the toolbar's button, and
from then on a script opens it by name:

```lua
gecko.load_geometry("cylinder.msh")   -- dropped a moment ago
gecko.box_geometry{ margin = 0.05 }
gecko.classify()
```

A folder written in front of the name is ignored — `data/cylinder.msh`
finds the same file — because on a page there is no folder for it to be
wrong about.

!!! note "Why it has to be handed over, rather than asked for"
    A browser cannot open `/home/you/cylinder.msh` by name, and should not
    be able to: that is a boundary, not a gap. The picker that *could* ask
    the reader for one cannot be used here — it is **asynchronous**, and
    Lua asks for a file in the middle of a loop with no way to hand the
    event loop back. A file already in the page needs no waiting, which is
    why what you hand over is kept rather than read and thrown away.

Writing is the mirror of it: `gecko.export_vtk("mesh.vtk")` writes a file
when you launched the app yourself, and hands the browser a **download**
when you are using the published page.

!!! note "A read that fails is not a path that was not absolute enough"
    It is the first thing anyone tries, so the message says what to do
    instead, and `gecko.files()` says what the page is holding.
