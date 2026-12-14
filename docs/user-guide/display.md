# Appearance and the triad

Both modes share one viewer, so everything here applies to the static page and
to one served by `gecko` alike.

## Two panels

The toolbar carries two, and they answer two different questions:

- the **sliders** icon, or `Tab`, opens **Display** — everything on this
  page: what is drawn, in what color, how far through it you can see;
- the **cog**, or `,`, opens **Settings** — what the operations *do*: the
  margin a bounding box leaves, how near a node has to come to be taken by
  an entity, how many steps of undo. Those are in
  [The interface](interface.md#the-settings-panel).

Only one is open at a time: they are drawn in the same place.

## Folding

Every section of the display panel folds, and so does every group inside
**Cells**, **Geometry** and **Mesh**. A folded group is one line carrying what you
reach for without thinking — its **show** box, its name, and a digest of how
it is drawn right now (`classification · 35%`, or `hidden`). Open it for the rest.

Within a band only one group is open at a time, so the panel stays the height
of one group however many there are. **Cells** and **Geometry** start
unfolded, **Colors** and **Picture** put away, and what you leave open is
remembered like every other preference.

## Colors

The drawer's **Colors** section has one swatch per colorable thing —
background, nodes, edges, faces, blocks, and the geometry's corners, curves
and surfaces — and two presets, **Dark** and
**Light** (`D` swaps them). The face and block swatches are what the
**one color** mode below uses; colored by id they are ignored. The light
preset
exists because "change the background" nearly always means "I need a light one
for a figure", and setting three swatches by hand to get there is tedious.

The panel is generated from the theme's own keys, so a color added later needs
no new markup.

!!! note "Your colors, not the session's"
    A theme is **view state, not kernel state**. It never goes through
    `Session::apply`, and it is remembered by your browser rather than by
    the session — so two tabs may legitimately look nothing alike. The kernel
    says what exists; it has no business knowing what color you like it.

    The flip side: clearing site data forgets them, and they do not follow you
    to another machine.

## Shaded hollows

**Shaded hollows**, in the **Colors** section, shades each pixel of a surface
by how enclosed it is: the inside of a pocket, a notch or a re-entrant corner
goes darker than an open wall. It is
[screen-space ambient occlusion](https://en.wikipedia.org/wiki/Screen_space_ambient_occlusion),
the algorithm Babylon ships, and it is for looking at a shape — reading the
form of a blocking, or taking a figure — rather than for editing.

**It opens the faces as it goes on, and hands the transparency back when it
goes off.** The two are one setting because one is useless without the other:
there is nothing to shade on a surface you can see through. Opaque faces are
also not what you want while working, since the wireframe and the handles are
*inside* the model, which is why this is a switch rather than the default.

Two things are worth knowing about how it behaves:

- **It is measured against the model, not against the drawing of it.** The
  wireframe and the node handles are kept out of the shading. Left in, each
  line lying along an edge of the model shades the faces either side of it,
  and the model comes out sooty along every edge.
- **Its reach follows the model.** How far it looks around a pixel is a share
  of the model's own diagonal, worked out afresh whenever the model changes
  shape — so it reads the same on a unit cube and on a part in millimetres.
  Fixed distances, which is what the algorithm takes, either find nothing or
  black the picture out.

**Below full opacity it does nothing at all.** The slider is still yours
while the shading is on, and pulling it back down fades the shading out
rather than shading a translucent model: the buffer the algorithm reads
holds one depth and one normal per pixel, and a surface you can see through
puts several surfaces on that pixel. Nothing says which of them the pixel
*is*. Doing it anyway reads half the model off a face pointing away from the
camera and blacks it out, so transparent surfaces are kept out of the buffer
and the shading quietly stops where you can see through.

**It waits while the window is split.** The shading belongs to one camera,
and a camera drawing into a corner of the canvas is more than the algorithm
can follow: in [four views](#four-views) it was not merely missing from the
three orthographic panes, it was *wrong* in the 3-D one — the occlusion of
the model landed in the empty space beside it. Attaching it to all four
cameras instead makes each pane wipe the one before it and the window goes
black; telling it to respect the panes makes each one draw itself at a
quarter size in a corner. So in four views the faces stay as the switch left
them, the switch stays on, and the shading comes back with the single view.

It needs multiple render targets. On a browser without them the switch says
so and comes straight back off.

## Faces and blocks

Each has its own box in the panel, and the two are independent: either, both,
or neither.

| Control                          | What it does                                                                                                                                |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| **show**                         | draw this group at all                                                                                                                      |
| **color by: one color**          | one color for the whole group, taken from its swatch                                                                                        |
| **color by: its id**             | a color per cell, from its stable name                                                                                                      |
| **color by: its classification** | a color per kind of geometric entity, by what the cell is classified on — see [Classification](classification.md#reading-it-off-the-screen) |
| **color by: its group**          | a color per [group](#groups-of-blocks) it is in — the lowest one, since a cell can be in several and a pixel can be one color               |
| **opacity**                      | transparency, per group                                                                                                                     |
| **shrink**                       | pull each cell towards its own center                                                                                                       |

**color by** is one list rather than a row of boxes: there are four ways to
color a cell of the blocking, and four boxes do not fit across the drawer.
The geometry's own groups and the mesh offer the first two only — a
geometry is the thing a blocking is put on rather than part of it, and a
mesh is what the blocking was for.

Nodes and edges take the same colorings, and both can be **hidden**:
a hundred blocks is a thousand handles over the model, and looking at the
shape of a blocking is a thing you do as much as working on it. Hidden
handles are out of the pointer's way as well — they cannot be clicked,
dragged, or caught in a band — because a handle you cannot see but can
still grab moves the model with nothing on screen to say what you took hold
of. **Blocks** take only the first two colorings: a block is classified on
nothing, a surface mesh having no volumes to put it on.

**They are the same surfaces.** A block is bounded by its faces, so with both
on at full size you are looking at one shape colored two ways. Shrinking is
what makes the pair worth having: pull the blocks in and they become separate
solids floating inside a translucent skin of faces.

Each kind of cell shrinks towards **its own** center, which is why the three
sliders do visibly different things. A face pulls towards the middle of that
face, so it shrinks within its own plane and the model keeps its outline. A
block pulls towards the middle of the block, so the whole thing narrows. An
edge pulls towards its own midpoint, leaving a gap at each corner.

!!! note "Which pass each thing is drawn in"
    Transparency is sorted **per mesh**, back to front by how far the
    mesh's middle is from the camera, and that is a guess. A geometry
    surface and the block face following it have their middles in almost
    the same place, so which was drawn first flipped as the view turned.

    The geometry and the blocking are drawn in separate passes now — the
    geometry first — which settles it. They share one depth buffer, so
    what is genuinely in front still wins. An extrusion preview is drawn
    over everything, on purpose: it is half inside the block it grows
    from, and is a thing being shown to you rather than a thing that is
    there.

    A lit sheet was drawn over everything too, for the same reason, and
    that was wrong. It runs **through** the model, and one at the back of
    a hundred blocks then read exactly like one at the front. It is drawn
    with the blocking now: hidden by what is in front of it, tinted by the
    faces it lies behind, which is what tells you where it runs. It is
    pulled a hair towards the camera in depth, because its lines *are*
    edges of the model drawn a second time and the depth test between two
    things at the same depth decides nothing.

    The mark a cut is aimed with goes the same way. It is drawn along the
    sheet's own edges, on every edge at once, so over everything it said a
    cut lands at the back of the model as loudly as at the front — and
    that is a lot of red in the wrong place. It is pulled twice as far
    towards the camera as the sheet, which it has to win against: the two
    are the same edges at the same depth.

    Within one pass the per-mesh guess is still a guess. Two translucent
    things of about the same size in about the same place cannot be sorted
    correctly by their middles, and the remedy is to turn one of them down
    or off.

!!! note "One mesh per block"
    Transparency is drawn back to front, and Babylon sorts **meshes** — it
    does nothing about the triangles inside one. Every cell in a single mesh
    left it nothing to sort: a block behind another could be drawn over it,
    and a block's own far side over its near side. Each block is its own
    mesh now, and each is drawn inside-out before outside-in, which settles
    the other half. The cost is a draw call per block, which is the trade to
    revisit when there are thousands of them.

### Color by id

The color comes from the cell's **stable name**, and three things follow from
that being the rule rather than a position in a list:

- a cell keeps its color for as long as it exists;
- adding a block recolors nothing — the hue is a function of the name alone,
  not of how many cells there are;
- a face and a block that happen to share a number do not share a color.

Names are never reused, so over a long session the hues drift and two distant
names can land near each other. That is the trade for stability; the
alternative is a palette that renumbers behind you.

### Edges

The wireframe has a **show** box of its own and a shrink slider, and `3`
switches it. Shrinking it to a tenth leaves a dotted outline, which is a
different thing from no wireframe at all — hence two controls rather than
one standing in for the other.

### Internal faces

**internal faces** (`I`) decides whether faces with a block on each side are
drawn.
Blocks are unaffected: each keeps its own six, or shrinking one would open it.

A face is internal when it turns up twice in the surface, once per block —
derived from the model rather than declared, so it cannot disagree with it.
Nothing is internal until two blocks are [glued](gluing.md).

!!! note "Dragging a slider does not rebuild the scene"
    Moving opacity, shrink or coloring rewrites the mesh's buffers in place.
    Only a change that alters the *shape* — showing or hiding a group, hiding
    internal faces, a new model — builds a new mesh. Rebuilding on every
    mouse-move is what makes a slider stutter and the model blink while you
    drag.

!!! note "Where the wireframe went"
    The edges run exactly along the faces, so at full opacity the depth test
    has nothing to separate them and the wireframe disappears into the
    surface. The surfaces are drawn with a small depth bias to stop that. If
    you ever see edges flicker in and out, that bias is the thing to look at.

## Groups of blocks

A **group** is a part of the model you have named: a set of blocks, and with
them everything they are made of — a face, an edge or a node is in a group
when a block it bounds is. A block can be in several groups at once, and
sixty-four groups is the most a session holds.

A group holds **entities of the geometry** too — surfaces, curves and
corners — to hide part of the model while you work on the rest. Pick them
(`M`, click them) and press **+**, or **from selection** for a new group;
hide the group and they are neither drawn nor picked. They never reach the
mesh. **geometry in no group**, under the rows, hides everything of the
geometry not named yet: put what you are working on in a group and untick
it. A piece of a merged surface or curve is held as the merge, as it is
drawn.

```lua
gecko.group("aside", {}, { written = false, surfaces = { 3, 4 }, curves = { 12 } })
gecko.ungroup("aside", {}, { curves = { 12 } })
```

The **Groups** band has a row each: a show box, the group's color, its
name, how many blocks are in it, whether it is written into the mesh, and
three buttons — put the selected blocks in, take them out, forget the
group. Show the **Blocks** layer and click the blocks first; with faces
selected instead, the blocks they were picked on are taken.

|               |                                                                                                                              |
| ------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| **show**      | draw the cells of this group. A cell in several groups is drawn while any of them is shown                                   |
| **name**      | type over it to rename; the name is what a script says and what the mesh variable is called                                  |
| **written**   | write this group into the mesh as a variable of its own. Off makes it a way of looking at part of the model and nothing more |
| **+** / **−** | put the selected blocks — and entities of the geometry — in, or take them out. The group stays either way                    |
| **×**         | forget the group. The blocks stay                                                                                            |

The last row, **blocks in no group**, is how you hide everything that has
not been named yet.

Forgetting a group frees its color for the next one. Cutting a block in two
leaves both halves in whatever it was in, and welding two blocks gives the
result both their groups: the model carries this through its own operations
rather than having it recomputed, so there is nothing to go stale.

## A section

The **Section** fold looks inside the model. Tick **cut through the
model**: the plane goes through the middle of the model, square to x. It is
set, as in ParaView, by a **point** on it and its **normal**, and the side
the normal points to is the side left out. Type them in the fold, or take
the plane in the view:

- the **ball** is the point: drag it and the plane goes with it, in the
  plane of the screen;
- the **arrow** is the normal: drag its head and the plane turns about the
  ball;
- the **sheet**, translucent and outlined, is the plane: drag it and it
  slides along its normal, the way the arrow points or back.

The camera stands aside while you drag. Turn the view to drag in another
direction: the ball and the arrow's head move in the plane of the screen.

**X**, **Y** and **Z** point the normal along an axis, **camera** along
the line of sight — a cut square to the screen, seen face on — **middle**
puts the point back at the middle of the model, and **other side** turns
the normal round, to keep the other half. **show the plane to drag** hides
the ball, the arrow and the sheet and keeps the cut.

What has its middle beyond the plane is left out: whole blocks, with their
faces, edges and nodes; whole cells of the mesh; whole triangles of the
geometry. What is left is drawn entire rather than sliced, so the blocks
the cut opened show their faces, and the mesh its cells, where the cut
went through. It is the rule `cut` follows in
[`gecko.render`](programs.md), so a picture and the page agree on what a
section shows.

![The blocks round the dome of Planes of symmetry, meshed, cut square to x at the middle: the half beyond left out, and the cells of the mesh where the cut went through.](img/section.png)

*The blocking round the dome of [Planes of symmetry](symmetry.md), meshed
and cut square to x through its middle (drawn by `gecko.render`, without
the plane to drag): whole cells, colored by block, and
the vehicle's hollow at the heart of it.*

A block left out is out of reach too: what you can click is what is drawn.
A section is a way of looking, like a group hidden — not a step of undo and
not in the script — and it stays as it is while you edit: a node dragged
across the plane does not take its blocks away mid-drag. A mesh built while
it is on comes cut.

## The mesh

**Mesh** carries the last mesh built — shown or not, one color or one per
block, and how far through it you can see. The element grid is drawn over it
in the edge color, which is the half of the picture that says what the
discretisation did. See [Meshing](meshing.md).

Its three controls sit directly in the band, with no fold of their own: a
mesh has no groups to tell apart, so the fold was a step to open before
reaching them and a heading saying "skin" over the only thing a mesh can be
drawn as.

## The geometry

The three groups a [geometry](geometry.md) is drawn in — surfaces, curves and
corners — take the same **show / color by / opacity** controls, and no
shrink. They are on that page rather than this one, because what the tags mean
is the larger half of the story.

## A lit sheet

A [sheet](sheets.md) you have clicked is drawn **thickened**, along the
edges the wireframe draws and nowhere else: what is in front of it hides
it, and the faces it lies behind tint it, which is what tells you where it
runs through the model. A group hidden or a layer looked at alone hides
that part of the sheet too. Its width is in pixels, so it reads the same
close up and from across the model, and the marks a cut is aimed with are
drawn with it.

## Node handles

The spheres marking nodes keep a **constant size on screen**, whatever the zoom
and however many blocks there are.

That is less obvious than it sounds. Sizing them in the model's own units is
wrong in both directions: tied to the model's extent they balloon as blocks are
added, until a corner marker is half the width of its own cube; tied to a
block's edge they vanish once the model is big enough to be framed from far
away. A handle is something you aim at, so the thing that has to stay fixed is
how big it is where you are aiming.

## Zoom

The wheel changes the distance by a **share of what is left**, not by a fixed
number of model units.

A fixed step is the same distance however near you are, which is wrong at both
ends: far out it barely moves, and close in one notch is a leap straight
through the model and out the far side. The camera also stops a little short
of the model rather than reaching the point it orbits — an orbit camera that
arrives at its own center has nothing left to turn around, and the view flips.

It zooms **towards what the pointer is over**, not towards the middle of the
screen: the point it orbits moves onto that surface as you go in. After framing
two parts far apart, the middle of the screen is the empty space between them;
pointing at one and turning the wheel takes you to it.

How near the camera may come is a share of a typical block edge, and how far a
multiple of the model's size. Both follow the model: build a block from a
script and the limits move with it, without the camera being yanked anywhere.
A part placed far away makes the model bigger but not its blocks, so it does
not keep the camera off the rest.

## Gliding

Dragging with the **right button**, or with `ctrl` held, slides the view
left, right, up and down, and the model **follows the pointer**: what was
under it at the start of the drag is under it at the end, whatever the
model's size and however far in you have zoomed. It drifts on a little
after you let go.

The slide used to be a fixed number of model units for a pixel, which was
right for a model ten units across and a crawl on one a hundred across, a
tyre in millimeters, where a drag across the whole screen moved it a few
percent. Like the zoom, it is now a share of what you are looking at. In
the four views each pane slides at its own zoom.

## Recentring

**Recenter view** (`F`) brings the whole model into view, and **leaves the
direction alone**. Where the model is and how far away it has to be come
from its own bounds; which way round you are looking at it from is yours, and
the triad is what changes that. A recentring that also swung the view back to
some default angle would mean re-aiming after every use.

It **glides** rather than cutting, eased in and out, for the same reason the
triad swings: a camera that teleports leaves you working out which way round
the model ended up. A second recentring replaces the first rather than racing
it, and any inertia left over from a gesture is stopped first — otherwise it
would go on nudging the camera while the glide moved it, and the two would
land somewhere neither meant.

It is the only control that moves the camera on purpose. Edits do not, except
for creating a cube, which glides too.

## Four views

`V`, or the grid button, splits the window into four: the 3-D view top
left, and beside and below it three views looking straight down **X**, **Y**
and **Z**.

They are four cameras on **one scene**. Moving a node moves it in all four
because it is the same node — there is nothing keeping them in step, and so
nothing that can fall out of step. Only the cameras differ.

The three axis views are **orthographic**: no perspective, so two things the
same size are drawn the same size wherever they are. That is what makes them
worth having for lining anything up, and it is why their zoom moves the
extent they show rather than a distance.

### What each view answers for

The pane the pointer is over is the one that answers. Clicks, drags and
every verb work in all four — the pick goes through that pane's own camera —
and the camera controls are attached to that pane alone, so a drag turns one
view rather than all of them.

Each pane zooms and pans on its own, as in any CAD package: frame one
closely while another still holds the whole model. `F` reframes all four at
once.

### Dragging in the plane

In an axis view a node is dragged **in the plane of the screen**: two
coordinates move and the third cannot. Placing a corner becomes a matter of
looking at it rather than of guessing how far away it ended up.

!!! note "Said, not inherited"
    An orthographic camera locked to an axis already faces that plane, so
    leaving the constraint out would look the same today. It is stated
    anyway, which makes it a property of the pane rather than a coincidence
    of where the camera happens to be pointing.

The 3-D view is unchanged: a drag there follows the camera's own facing
plane, which is oblique to the axes, and all three coordinates move.

!!! note "One mesh, four zooms"
    A node handle is one sphere shown in four views, so it cannot be the
    right number of pixels across in all of them at once — but it can be
    resized **between** them. It is rescaled once per camera rather than
    once per frame, each camera's render happening after its own turn to
    adjust it.

    Sizing it for whichever pane the pointer was in left it the size of a
    block in a pane zoomed in further, which is what it looked like.

## The orientation triad

Bottom right, and switched on and off with **X/Y/Z triad** in the drawer, or
`T`.

It is not a picture of the axes — it is a second camera on a corner viewport,
sharing the main view's rotation exactly. Which is also what makes it
clickable.

**Clicking an axis puts the camera on it**, so you end up looking at the plane
opposite: click X and you see the YZ plane, Y gives XZ, Z gives XY. All six
directions are reachable — the large ball on each axis is the positive end, the
small dim one the negative.

The view **swings** into place rather than jumping. A jump is faster and leaves
you working out which way round the model ended up.

Hiding the triad also makes it unpickable, so it is not quietly in the way of
clicks in that corner.

!!! warning "One known rough edge"
    The corner viewport is drawn over the model. A node that happens to sit
    behind it can still be grabbed and dragged, because the drag is handled by
    the main camera's own picking. The corner is small and usually over empty
    space, so this is noted rather than worked around.
