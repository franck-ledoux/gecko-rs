# The interface

The canvas owns the window. Everything else floats over it and can be put
away.

## Three layers

**A toolbar**, top left, carrying the verbs you use constantly: create a cube,
glue, remove, recenter, save a picture, settings, shortcuts. Icons with a
tooltip each, and a key each.

**Two panels**, shut unless asked for, and never both at once — they are
drawn in the same place. The sliders button, or `Tab`, opens **Display**:
colors, cells, geometry, and how a saved picture comes out. The cog, or `,`,
opens **Settings**: what the operations do. Both remember their state.

**A readout**, bottom left: the counts, which kind of thing the mouse is
aimed at and which one of them is under it, and whatever just happened.

`⇧Tab` puts all three away and brings them back. Which is cosmetic rather
than necessary — see [Pictures](#pictures) below.

## The halo

Point at the model and the cell a click would take **lights up**, and the
readout names it: `picking blocks — node 42`, or `picking geometry — curve 7`.

A ball around a node or a geometric point, a thread along an edge or a curve,
and a frame round the four sides of a face or round the border of a surface —
each of them glowing, which is what carries across a model of any color. A
light around the cell rather than a tint over it, so it never covers the thing
you are squinting at.

Two settings, each where its kind lives: **how far it reaches** is the `halo`
slider under *Drawing* in the Settings panel (the cog), in pixels like the
handles and the edges beside it; **what color it is** is the `halo` swatch
under *Colors* in the Display drawer, with one value for the dark theme and
one for the light.

It is the same answer the click acts on, not a second guess at it. So the
halo refuses whatever the click refuses: nothing behind an opaque model,
nothing in a group a filter is holding back, nothing on a layer that is
switched off. If no halo appears, the click would take nothing either.

Which is what it is for. Classifying means picking a cell of the blocking and
then a cell of the model, and those two sit at the same pixels; laying a
quadrangle means four clicks that may each land on a point, on a curve or on
a handle of a face already laid. The halo is what says which of them you are
about to get — and for laying it follows that mode's own preference for a
handle that is **on** the geometry over one a fraction of a pixel in front of
it.

The box that turns it off is in **Display → Colors**, beside the triad. Off
is for a figure.

Where several things are under the pointer, a click takes the **node**, then
the **edge**, then the **face**: the smallest target first, each being the
thing you had to aim at to hit it. An edge is reached within a few pixels of
it, however far away the camera is.

## Keyboard

`H` or `?` shows the card, which is generated from the same table the keys are
read from: it cannot describe a key that does not exist, or miss one that
does. Any key dismisses it.

The card lays its groups out in **columns the browser balances**, rather
than in a grid: a grid aligns its rows, so one long group leaves a hole
beside every short one and pushes the rest off the bottom of the screen. It
fits without scrolling on an ordinary window, which is the only state in
which anybody reads all of it, and the groups are small enough to be read
as groups — the keys that act on the geometry are their own, and so are the
ones about meshing.

Its title says **which gecko this is**, and so does the left end of the
readout along the bottom. The number comes from the kernel itself, so it
cannot disagree with the release it was built from.

|                          |                                                                               |
| ------------------------ | ----------------------------------------------------------------------------- |
| `C`                      | create a cube                                                                 |
| `O`                      | open a geometry (`.msh`) or replay a script (`.lua`)                          |
| `M`                      | aim at the geometry, or back at the blocks                                    |
| `B`                      | box the geometry, or the selected surfaces                                    |
| `K`                      | put the blocking on the geometry                                              |
| `⇧K`                     | merge what meets smoothly in the geometry, or the selected pieces             |
| `A`                      | put the selected nodes on the selected entity                                 |
| `Q`                      | lay a quadrangle on the selected surface                                      |
| `⇧Q`                     | lay a quadrangle on four corners you click                                    |
| `⇧F`                     | block the selected surfaces along their cross field                           |
| `⇧G`                     | show the selected surface's cross field, or stop                              |
| `W`-drag                 | catch every node handle inside the band                                       |
| `⌥`-drag a selected face | slide it, rather than grow a block from it                                    |
| `L`                      | lock the picked node, or let it go                                            |
| `U`                      | take the picked node off the geometry                                         |
| `G`                      | glue the two selected faces                                                   |
| `Del` `⌫`                | remove: a block, a face of a patch, or a lit sheet                            |
| `⇧Del` `⇧⌫`              | remove the whole chord through that face                                      |
| `N`                      | remove the lit sheet and leave the gap open                                   |
| `J`                      | look at the lit sheet's layer of blocks alone                                 |
| `←` `→`                  | step to the layer next door                                                   |
| `P`                      | pillow the selected faces, or a fun sheet along the selected surfaces         |
| `R`                      | smooth the blocking, as far as the geometry allows                            |
| `⇧R`                     | smooth the mesh, not the blocks                                               |
| `⇧P`                     | o-grid all along that chord                                                   |
| `⇧C`                     | collapse the chord between the two selected nodes, opposite corners of a face |
| `E`                      | mesh every block, or take the mesh away                                       |
| `⇧E`                     | write the mesh out, as VTK                                                    |
| `=` `-`                  | a segment more or fewer along every sheet nobody has set                      |
| `⌘Z`                     | take back the last change (ctrl `Z` on a PC)                                  |
| `Esc`                    | clear the selection                                                           |
| `⇧Esc`                   | drop the last thing picked, and keep the rest                                 |
| `F`                      | frame everything                                                              |
| `X` `Y` `Z`              | look down an axis, `⇧` for the negative side                                  |
| `V`                      | split into four views: 3D, X, Y and Z                                         |
| `T`                      | the X/Y/Z triad                                                               |
| `D`                      | dark or light                                                                 |
| `1` `2` `3`              | faces, blocks, edges                                                          |
| `4` `5` `6`              | geometric surfaces, curves, corners                                           |
| `I`                      | internal faces                                                                |
| `Tab`                    | display: colors, cells, geometry                                              |
| `,`                      | settings: what the operations do                                              |
| `;`                      | the script console                                                            |
| `⇧Tab`                   | hide everything                                                               |
| `S`                      | save a picture                                                                |
| `H` `?`                  | the card                                                                      |

Clicking the background clears the selection too — with nothing under the
pointer there is nothing to pick, so the click means *that one*.

Two things are deliberately left alone. A combination the table does not
claim belongs to the browser or the system: a shortcut that swallowed ⌘S
would be a bug, and alt is left out altogether, being how several keyboards
type the characters above the digits. And anything typed into a field is
typing — the color inputs and the sliders both take characters and arrow
keys, and `Tab` inside the open drawer walks its fields rather than shutting
it.

Undo is the one shortcut that takes a modifier, because it is the one
everybody already knows. Bare `Z` is a view down the Z axis and stays one.

!!! note "Why the digits are read by position"
    Letters are matched by the character they produce, so the key you press
    is the one printed on it whatever your layout. Digits cannot be: on a
    French keyboard the digit row is shifted, and the key printed `1`
    produces `&`. Those three are matched by physical position instead, so
    the card stays true.

### Letting go of one thing

`Esc` clears the whole selection, which is a lot to pay for one wrong click
in a selection that took a while to build. **`⇧Esc` drops the last thing you
picked** and leaves the rest — a node, a face, an edge or a geometric
entity, whichever of them your last click went to. Press it again for the
one before that.

Clicking something a second time still puts that one out, which is the way
to drop something that was not the last.

## The settings panel

The cog, or `,`. The ones under *Operations* are each an **argument to the
command they belong to** rather than something the kernel is holding: the
kernel's own constant is what you get when nobody says, and these are
somebody saying. The ones under *Drawing* never go near the kernel at all —
they are about the picture.

| Setting                                      | What it changes                                                                                                                                                                                                                                       |
| -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **box margin**                               | how much room a bounding box leaves round the geometry, as a share of each half-side. 0 rests it exactly on the model, 2% is the default — a box that hugs the model, since pulling its faces onto the surfaces nearby is the first thing done to one |
| **snap**                                     | how near a node has to come to a geometric entity to be taken by it, as a share of the geometry's own size. Used by `K` and by a node you drop by hand; 0 means a dropped node stays where you put it                                                 |
| **merge within**                             | how far from smooth two curves or two surfaces may meet and still be merged by `⇧K` — see [Geometry](geometry.md#merging-pieces-of-it)                                                                                                                |
| **smoothing**, **…by**                       | how many rounds `R` and `⇧R` run, and how far each one goes — see [Smoothing](smoothing.md)                                                                                                                                                           |
| **smoother**                                 | what `R` does: every block towards a cube, or each node to the middle of its neighbours — see [Smoothing by averaging](smoothing.md#smoothing-by-averaging)                                                                                           |
| **pillowing blocks takes their outer faces** | whether `P` on picked blocks lays the layer along their faces on the outside as well — see [Pillowing](pillowing.md)                                                                                                                                  |
| **segments**                                 | how many segments a sheet nobody has set is meshed into — see [Meshing](meshing.md)                                                                                                                                                                   |
| **degree**                                   | the degree every block is built at, 1 to 8: 1 for straight edges, more for NURBS that follow the geometry — see [Curved blocks](curved.md)                                                                                                            |
| **handles**                                  | how many pixels across a node of the blocking is drawn, 1 to 24. A target you can hit with a pointer, against a model you can still see                                                                                                               |
| **edges**                                    | how many pixels wide an edge of the blocking is drawn, 1 to 8. The wireframe is a ribbon rather than a GL line, which is one pixel wide whatever anybody asks                                                                                         |
| **steps**                                    | how far back `⌘Z` can go — see below                                                                                                                                                                                                                  |

Both shares are of the model rather than lengths, because a tolerance in
millimeters is right for exactly one geometry.

## Going back

`⌘Z`, or the arrow in the toolbar, puts the block structure back the way it
was before the last thing that changed it. The button is grayed out when
there is nothing to go back to, so the history is something you can see
rather than something you find out by pressing.

Five steps by default, and **steps** under **History** in the settings panel
sets it anywhere from 0 to 20. Shortening it throws the oldest states away
there and then.

What it covers is everything that changes the model: blocks created, boxed,
glued, removed, extruded and pillowed; nodes moved, frozen, classified and
unclassified; sheets cut and taken out; and loading or clearing a geometry,
which comes back with the blocks. What it does not cover is how the model is
*drawn* — colors, opacity, which groups are showing, where the camera is.
Those are not changes to anything, and they are already a key away.

!!! note "What a step costs"
    Each one is a copy of the whole block structure, which is why there is a
    number in the drawer at all rather than an unbounded stack. On a model
    of a size anyone edits by hand that is a few hundred kilobytes and about
    a tenth of what the operation itself costs — a cut of fifty blocks takes
    some eighty milliseconds, and the copy taken before it about nine. The
    geometry is **shared** rather than copied: it is read-only once loaded,
    so five steps hold five block structures and no triangles.

    What you get for that is the thing a cheaper undo cannot give: the cells
    answer to the same numbers afterwards. See
    [the architecture](../developer-guide/architecture.md) for why a replay
    of the commands would not.

## Pictures

`S`, or the camera button, saves a PNG named for the moment it was taken —
`gecko-2026-10-09-183012.png` — so a folder of them sorts the way they were
taken.

Two settings, under **Picture** in the drawer:

- **size**, as a multiple of what the canvas renders. The default is **2×**,
  which is what a figure in a paper wants; a window has fewer pixels than a
  page. On a high-density display the canvas is already twice its CSS size,
  so 2× there is a generously large image.
- **transparent background**, for dropping a figure onto a page whose color
  you do not know yet.

**The interface is never in the picture.** The scene is rendered to an
offscreen target; the toolbar and the drawer are DOM over the canvas and this
does not go near the canvas at all. Hiding them before a capture is not
something you have to remember.

The triad is not in the picture either: the capture renders through the main
camera, and the triad is a second camera on a corner viewport.

!!! note "Why the handles do not shrink at 2×"
    Node handles are sized in **pixels**, from the canvas height. Rendered
    into a target twice that size they would be worked out against the
    target's height instead, come out half as big in the model, and the
    picture would not match the screen. They are sized against the canvas
    explicitly, so the capture is the same picture with more pixels in it.
