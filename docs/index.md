# gecko-rs

### [▶ Open gecko in your browser](https://franck-ledoux.github.io/gecko-rs/app/)

Nothing to install: the page carries the kernel and a Lua interpreter, and
runs on a static host. Everything works there except the filesystem — a
script that reads a file is told there is none, and one that writes gets a
download.

______________________________________________________________________

A tool for building **block structures** and meshing them with hexahedra: put a
handful of blocks round a geometry, lay them on its surfaces, curves and
corners, and every block becomes a structured grid of cells that follows the
part.

The block structure is an explicit complex of cells — nodes, edges, faces and
blocks, each with an identity of its own — because only a cell that exists can
carry a curve, a surface or a classification, and those are what let a block
structure follow a geometry rather than merely sit near it.

One kernel, in one place: **the page**. It carries the kernel compiled to
wasm and a Lua 5.4 interpreter beside it, so the mouse and a script drive the
same session with nothing between them and no server anywhere.

```bash
./setup     # once: toolchains, emsdk, node packages
./build     # the kernel, the interpreter, the page, the binary
./gecko     # open it
```

That is for working on it. To **use** it, there is nothing to build:
[open it in your browser](https://franck-ledoux.github.io/gecko-rs/app/).

```lua
gecko.load_geometry("cylinder.msh")
gecko.box_geometry{ margin = 0 }

for _, node in ipairs(gecko.nodes()) do
  if node.pos[3] < 0.5 then
    gecko.classify_node(node.id, 1, 201)
  end
end

gecko.mesh{ segments = 8 }
gecko.export_vtk("mesh.vtk")
```

The same script runs in the console, in the page, or from a terminal with
`gecko run script.lua` — and a test checks the two hosts produce the same
bytes. See [Scripting](user-guide/scripting.md).

## What it can do today

- **read a geometry**: a gmsh surface mesh (MSH 2.2), reconstructed as
  smooth surfaces under its facets, or an **exact** `.gcad` made from a STEP
  file — surfaces, curves and corners, pieces merged where they meet
  smoothly;
- **build**: a cube, a box round a geometry or round picked surfaces, a
  block grown out of a face, quadrangles laid on the surfaces and extruded;
- **edit**: glue and remove blocks, cut a sheet or take it out, remove a
  chord, wrap one in an o-grid or **collapse** it, pillow faces or blocks —
  with undo, settable;
- **capture the boundary**: **fun sheets**, a layer along surfaces parallel
  to them (1-fun, or 2-fun going on through the blocks), and pairs of 3-fun
  sheets round curves;
- **classify**: put nodes on corners, curves and surfaces by hand or by
  proximity, slide them along what they follow, freeze them;
- **smooth**: the blocks towards cubes, or by averaging, and the mesh
  itself;
- **curve the blocks**: any degree up to 8, NURBS edges and faces following
  the geometry;
- **block round a vehicle**: graded layers from its surface out to a far
  field;
- **mesh**: every block discretised by transfinite interpolation, measured
  (scaled Jacobian, skewness, aspect ratio) and checked against the
  geometry, written out as VTK;
- **look at it**: every group shown, colored, faded and shrunk on its own,
  one view or four, a picture saved at publication size — or drawn from a
  terminal with `gecko.render`;
- **script**: loops and conditionals over all of it, the session's own
  history written back out as Lua, and `gecko run --json` for programs that
  run scripts.

Not there yet: opening a chord; blocks that meet with a continuous tangent
at degree 2 and up; grading a sheet by hand.

## Where to look next

- [The interface](user-guide/interface.md) — the toolbar, the keys, the panels.
- [Scripting](user-guide/scripting.md) — the console, the API, `gecko run`.
- [Architecture](developer-guide/architecture.md) — why there is one door into
  the kernel, and what that buys.
- [Building](developer-guide/building.md) — the toolchain and the one command
  that runs everything.
- [Testing](developer-guide/testing.md) — the tiers, and what belongs in each.

## Licence

AGPL-3.0-only. Section 13 is not decoration here: `gecko`
**serves the interface over HTTP**, so anyone deploying a modified version
owes its source to the people connecting to it.
