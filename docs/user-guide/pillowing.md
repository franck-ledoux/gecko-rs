# Pillowing

Pillowing lays a **layer of blocks** along a set of faces. The blocks behind
the faces are drawn in and the layer fills the space that opens, so the
faces themselves — and the model's surface they lie on — **do not move**.

## Doing it

Pick the faces, then `P` or the pillow button. Every face picked becomes one
new block:

```lua
gecko.pillow({ {face, block}, … })   -- pairs from gecko.faces(); a bare face finds its block
```

![One face of a cube pillowed: two blocks.](img/pillow-one-face.png){ width="49%" }
![All six faces, in section: the cube drawn in, inside a shell of six.](img/pillow-six-faces.png){ width="49%" }

*One face of a cube gives two blocks — the same as cutting its sheet. All
six give seven: the cube drawn in, inside a shell of six, here cut in half.*

![The top of a slab of nine blocks pillowed.](img/pillow-slab-iso.png){ width="49%" }
![The same in section: the top stays, the blocks under it are drawn in.](img/pillow-slab.png){ width="49%" }

*The top of a slab of nine blocks: a layer of nine thin blocks under it.*

A face between two blocks can be taken from either side, and the two give
different layers: the side is the one the first face was clicked from, and it
is carried across the rest. Clicking a face again takes it back out.

## Round blocks

Pick **blocks** and press `P`: the layer goes round them, between them and
the rest — and, by default, along their faces on the outside of the model
too. Untick *pillowing blocks takes their outer faces* in the settings to
leave those out.

```lua
gecko.pillow_blocks({ 3, 4 })                    -- outer faces too
gecko.pillow_blocks({ 3, 4 }, { outer = false }) -- only between them and the rest
```

![Two blocks of a slab pillowed round, outer faces included, in section from above.](img/pillow-blocks-outer.png){ width="49%" }
![The same without their outer faces: the layer stops at the front wall.](img/pillow-blocks-inner.png){ width="49%" }

*The middle block of a slab and the one in front of it, pillowed round, in
section from above: with their outer faces the layer closes along the front
wall; without, it is open there.*

## Inside the model

A face with a block on each side works too: the layer goes between them, and
the block on the side you clicked is drawn in.

![Two cubes, the face between them pillowed: a layer between, in section.](img/pillow-inside.png){ width="49%" }

To lay a layer all along a **chord** rather than round faces picked by hand,
see [an o-grid along a chord](chords.md#an-o-grid-along-a-chord): one click,
`⇧P`.

## How thick

A third of the block behind each face, measured from the block's centre to
the face and back. Where a node is on several faces of the layer, it goes to
the **mitre** of them — as in a picture frame — so that it ends up that far
from each. A [fun sheet](fun-sheets.md) is a pillow of one thickness
everywhere, parallel to the model's surfaces.

## What can be pillowed

The faces picked must make **one surface a layer can follow**:

- **connected** through shared edges, not only through a node;
- **not branching**: no edge shared by more than two of its faces;
- **one-sided**: every face takes the same side; a closed surface — every
  face of a block — takes its inside;
- **closed, or ending on the outside** of the blocking: a layer cannot stop
  in the middle of the material.

Anything else is refused before a node moves, naming the face or edge at
fault.

## What happens to the classification

**Pillowing never takes a neighbouring cell off what it is on.** The layer
leaves a copy of each node where it was, on what it was on — frozen if it
was — and draws the original in. The node drawn in **slides** on what the
cells still beside it are on: along a wall, along the curve where two walls
meet, or anywhere if nothing beside it is on the model.

![The top of a box round a cylinder pillowed: its corners slide down the wall.](img/pillow-cylinder-top.png){ width="49%" }

*A box round a cylinder, its corners on the rims, its top pillowed: the
copies stay on the top rim, and the four corners drawn in slide down the
wall, still on it.*

When the cells beside a node leave it nowhere to go — the step would take it
straight off their surface, within 10° — the pillow is **refused** and the
node named: a layer stopping in the middle of a wall of the model. The
message then lists the faces that would pass — the faces picked, and every
face of their blocks with another block on its other side, so that the
layer goes round the blocks and comes out on the walls. On the page those
faces are picked for you: `P` again takes them.

A node on the edge of the layer is shared with blocks outside it, which it
deforms a little as it slides; a [smoothing](smoothing.md) evens that out.
