# Faces on their own

A blocking of a volume can start as a blocking of its **surface**:
quadrangles laid on the geometry, cut into a grid, then raised into
blocks. So a face can exist without a block round it — drawn, picked, cut,
classified and undone like anything else.

The whole of it on a plate with a hole: four quadrangles laid round the
hole on the top, welded into one patch; the patch cut all the way round;
raised through the plate into eight blocks; meshed.

![Four quadrangles laid round the hole, one patch.](img/page-faces-ring.png){ width="49%" }
![The patch cut all the way round: eight faces.](img/page-faces-cut.png){ width="49%" }

![The patch raised through the plate: eight blocks.](img/page-faces-raised.png){ width="49%" }
![Its mesh.](img/faces-plate-mesh.png){ width="49%" }

```lua
gecko.load_cad("plate.gcad")
local r = math.sqrt(0.5)
local out = { {-2,-2,1}, {2,-2,1}, {2,2,1}, {-2,2,1} }   -- the square
local inn = { {-r,-r,1}, {r,-r,1}, {r,r,1}, {-r,r,1} }   -- the hole, at 45°
for i = 1, 4 do
  local j = i % 4 + 1
  gecko.add_face({ out[i], out[j], inn[j], inn[i] })     -- welded as it goes
end
gecko.classify()
gecko.split_sheet(edge, 0.5)              -- an edge from the hole to a corner
gecko.extrude_patch(gecko.faces()[1].id, -1)
gecko.classify()
gecko.mesh{ segments = 6 }                -- worst scaled Jacobian 0.71
```

## A patch

Faces welded edge to edge make a **patch**: faces with no block on either
side, joined through the edges they share. A pick carries a patch like a
block, the status line says which you hold, and the operations that need
an inside — a chord, a pillow — refuse a patch and say so. A block is only
made by a command that makes one: six faces welded into a closed box are
still a patch.

A patch is not meshed: `E` passes it over; raise it first.

## Laying a quadrangle on a surface

`M` to aim at the geometry, click a surface, `Q`:

```lua
gecko.face_on_surface(2)
```

![A quadrangle laid on B10's bottom surface by Q, its corners on the surface's own corners.](img/page-faces-quad.png){ width="49%" }

Its four corners are the corners of the surface's boundary whose interior
angle is **nearest a right angle**, in boundary order, and it comes back
classified: corners on those corners, sides on the curves between them,
the face on the surface. A surface with fewer than four corners is refused
— a disc, a cylinder — rather than a corner being invented.

### Sides: a curve made of curves

A side between two chosen corners often runs along **several** curves,
through the corners that were not chosen. It is then one entity of its own,
a **composite** named once over its curves — `side 1 (curves 11, 12)` in
the status line — and it behaves like a curve: a node on it slides along the
whole of it, and the mesh follows it.

The same run of curves is always the same side, so a script replays. A side
is never guessed: proximity never answers one, and a cell is on a side only
when it was put there, was cut from a cell that was, or has its ends on it
and nothing else holds them all. The same goes for a face across several
surfaces — see [on several entities at once](classification.md#on-several-entities-at-once).

## Laying a quadrangle on four points

`⇧Q`, and four clicks: the way to pave a surface whose own corners are no
use — a disc, a long strip, a side you want five blocks along. Each click
puts a corner

- **on an existing handle** under the pointer, which is how a quadrangle is
  laid against another and welded to it — the handle **on** the geometry,
  not one inside the material behind it;
- otherwise **on the geometry**, a corner before a curve before a surface.

The [halo](interface.md#the-halo) rings what a click would take. The
corners placed are marked, a side follows the pointer, and from the third
corner the quadrangle is whole on screen before the click that closes it.
`Esc` gives up, `⌫` takes back the last corner. While it lasts, nothing of
the blocking answers the pointer.

```lua
gecko.add_face({ {0,0,0}, {1,0,0}, {1,1,0}, {0,1,0} }, {
  on = { { dim = 0, tag = 3 }, { dim = 1, tag = 8 }, false, false },
  surface = 9,
})
```

The corners come back classified from the clicks — `false` for one on
nothing — and the face settles on the surface its corners share. Where they
share none, pick the surface first (`M`, click it) and `⇧Q` lays the face on
it.

**Welded to what it was laid against.** A side whose two points were both
already nodes, joined by an edge with no face on its other side, is welded:
paving a surface builds **one** patch, raised by one drag. The quadrangle
is turned to agree with its neighbours whichever way round it was clicked,
the neighbour does not move, and the status line says how many sides were
welded.

`gecko.add_slab(corners, { thickness = -0.1 })` lays a thin **block** on four
points instead, welded the same way; the sign of the thickness says which
side the material is on. It has no key: four clicks say neither the side nor
the thickness.

## Taking one away

Pick a face and press `Del` — or `gecko.remove_face(id)`. A face of a
**patch** goes, and the faces round it keep their cells; a face of a
**block** is how you point at the block, and the block goes.

## Raising it into blocks

Drag a face of a patch as you would a face of a block, and **the whole patch
comes up**, one block per face — either way, a sheet having no inside:

```lua
gecko.extrude_patch(face, 0.5)   -- or -0.5, the other way
```

All of it or none: half a patch raised would leave its other half welded to
a block along one edge and to nothing along the others. Each node moves
along the mitre of the faces meeting there, so neighbouring blocks share
their new corners; the blocks are glued along every shared edge; and the
patch becomes their bottoms, keeping what it was classified on — which is
what keeps the blocking on the geometry once it is a volume.

## Cutting a patch

As for blocks: drag along an edge, or `gecko.split_sheet(edge, 0.5)`. In two
dimensions the sheet through an edge is that edge, the one opposite, and on
through whatever is welded there; the two halves stay one patch, and a node
the cut makes keeps what the edge was on — a side included.
