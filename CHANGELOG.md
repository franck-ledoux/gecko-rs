# Changelog

Versions are what a reader can download, and this is what they get. Dates are
the day a tag was cut.

## Unreleased

- **The medial axis of a planar surface, shown.**
  `gecko.show_medial_axis(tag)` draws it simplified, cut into pieces and
  coloured by its medial angle, with where each piece goes on the
  boundary. With `quads`, it shows the quadrangles the axis gives,
  meeting side to side.

- **A planar surface blocked along its medial axis.**
  `gecko.medial_axis_blocking(tag)` cuts it into as few quadrangles as
  will do, or with sides about a `size`, with a node on every corner the
  boundary turns at. Next to blocks already there, the layout that
  leaves the fewest blocks in all is fitted to them, node to node.

- **Planar surfaces blocked all at once.**
  `gecko.medial_axis_blocking()` does every planar surface of the model,
  and `gecko.medial_axis_blocking({ 1, 2 })` these: how many blocks go
  along each curve is chosen for both its surfaces together, so that
  nothing is cut to fit. On whole parts that is about a quarter fewer
  blocks than one surface after another, without the thin ones the cuts
  left.

- **Cuts into the blocks next to a surface are evenly spaced.** Where a
  side of theirs needed two new nodes or more, each cut went through the
  middle of what was left, the nodes ending up at a half and three
  quarters. They are now at a third and two thirds, whichever way the
  surface is blocked.

- **A fine mesh of a coarse planar surface is no longer folded at its
  boundary.** Where a curve is in few sides, the points of the mesh
  between a side and the smooth curve it stands for were put back on the
  side, behind those on the boundary. They are kept on the plane.

- **A script smoothing the mesh no longer freezes the page.** In the
  console, `gecko.smooth_mesh` ran in one go on the page's own thread: on
  a mesh of three million cells that was minutes with nothing drawn. The
  script now waits while the page smooths a slice at a time, as the key
  does — the readout says how far it has got, `Esc` stops it at the end of
  the round, and the script goes on after it.

## 0.4.5

0.4.4 was tagged but never released: its help card ran past the bottom
of a 900 × 700 window on another machine's fonts. Everything it had is
here.

- **A curved edge no longer loops after the blocking is smoothed.** A
  bend was kept as a fixed offset from the cell's straight shape, and a
  smoothing that turned or shortened the cell left the offset as it was:
  after an aero blocking and 27 smoothings, 23 edges came out more than
  30% longer than their chords at degree 2, one twice as long, looping. A
  bend now keeps where its cell's corners were, and is turned and scaled
  as they have been since; the same script leaves every edge within 5%
  of its chord, as it was right after `gecko.aero_block`.

- **The help card fits a 900 × 700 window again**, with the ribbon's
  `⇧W` on it: shorter lines, and `⇧X`, `⇧Y`, `⇧Z` said in the row for
  `X`, `Y`, `Z`.

- **Putting a point on a finely meshed surface is fast.** The nearest
  triangle was found by looking at every one, and a far field of 618,000
  triangles made each `gecko.smooth` of 580 nodes take two and a half
  minutes. A tree of boxes round each surface's triangles and each
  curve's segments, built the first time it is needed, finds the same
  triangle looking at a handful: the same smoothing takes 0.06 s, and
  lands every node where it did. Everything that puts nodes on the
  geometry gains — cuts, `aero_block`, classification.

- **A ribbon of faces between edges.** `⇧W`: an edge, the edge across
  from it, and a face is laid between them; after that one click a face —
  the edge running on from the last face, the one across found. In a
  script, `gecko.add_face_between(edge, edge)` and
  `gecko.add_face_along(edge, face)`. Four clicks a face become one.

## 0.4.3

- **Fitting by cutting spares the blocks next to a surface.** The surface
  being fitted gives way: its points along a curve it shares slide onto
  theirs, in order, however far, and their blocks are cut only where it
  has more points than they do — through the middle of a row, not beside
  one of their sides. Blocking the double ellipsoid's strips 2 and 7 cuts
  their neighbours 3 times rather than 8, with no face thinner than 1:8
  where there were slivers of 1:24; all eight of its surfaces can now be
  blocked in turn. A surface whose cuts come back round a closed body is
  refused saying so.

- **Fitting by cutting leaves no seam.** A cut into the blocks next to a
  surface put its new node on the curve at a share of the straight side it
  cut. Along a curved side that could land it past the layout's next point,
  and the faces laid between the two crossed: laid beside the blocks
  rather than welded to them, a seam of open edges along the curve. The
  flat base of a double ellipsoid, blocked last but one, left ten. The
  layout's points now slide onto their nodes in order along the curve, so
  they cannot cross, and a fit that would still lay a side its neighbours
  do not have is refused, not laid.

## 0.4.2

- **A surface whose cross field cannot fit the blocks next to it is
  fitted by cutting**: blocked as if they were not there, then its faces
  and theirs cut across, sheet by sheet, where the other has a point on a
  curve they share — a point close to one of theirs slid onto it — until
  both sides match. The strips of a double ellipsoid between its blocked
  ends and sides, refused before, are blocked; an L blocked after the
  square next to it cuts the square in two, as blocking it first would.
- **A cut through a row of loose faces that crosses itself** cuts the face
  it crosses twice into four, rather than being refused.

## 0.4.1

- **Cross-field blocking where two singularities are joined, on coarse
  triangles**: a line coming into a singularity joins the arm it travels
  along, not the arm whose ray it happens to be nearer, a triangle or so
  out. Taken by the wrong arm, it left the right one free, to be followed
  back out beside it and cross it: regions of three and five corners, and
  the surface refused. Surface 21 of an aircraft, 422 triangles a thousand
  units across, is now 13 faces.

- **A boundary corner within 45° of flat is no corner of a region**: the
  field sends no line from it, and the regions now agree. A corner of 141°
  counted as one gave the region round it five.

- **Cross-field blocking that does not depend on how finely the surface
  is cut**:

  - a corner rounded off over a few triangles is a corner, judged over a
    stretch of the boundary a twentieth of the surface across, not at its
    node. The tips of a hull's flat end, 42° off flat at their node on
    coarse triangles and 18° on fine ones, were taken for flat, and the
    end refused at both; it is now 7 faces at both.
  - the field is smoothed over a length of the shape, 7% of it across, not
    of its triangles.
  - a field without the singularities its corners call for is worked out
    again on its triangles cut in four, twice at most. The nose of the
    hull, a dome on 76 triangles, had three of its four singularities; it
    is now 10 faces, as on finer triangles.

  Of an aircraft's 108 surfaces, 85 are blocked, up from 83.

## 0.4.0

- **Cross-field blocking of a surface with a corner sharper than 45°**:
  the corner is the corner of one quadrangle, as a right angle is, rather
  than a flat point of the boundary. A triangle of corners 90°, 70° and
  20° — surface 3 of B21 — gets its singularity of three and three faces;
  it used to be refused, one region of three corners.
- **Aero blocking where corners and ends meet, in every mix**: GMDS's
  node patterns where a corner meets two ends — the foot of a box on a
  plate, of a fin's leading edge — two corners meet two ends — where two
  bars cross, one on the other — and three corners meet three ends — a
  tower in an L's inside corner — and a reversal meets two corners or
  two ends — the top and the root of a thin fin's sharp leading edge —
  join the two corners and an end already laid: all of GMDS's. A box on
  a plate is laid with its patterns, its top, its uprights and its foot
  together. They used to be laid one block a face, and the
  cells round the foot turned inside out.
- **Aero blocking on a fine front**: a node a fraction of the field's grid
  cell off the vehicle, where φ dips or cannot be read, is carried on
  rather than refused with "has nowhere to go".
- **Curved meshes keep their cells along the wall the right way out**: a
  curved face or block's inside points are moved with its boundary's,
  where those are put onto the geometry, rather than left on a curve that
  only comes near it. Aero layers at degree 2 on a coarse front no longer
  fold — 113 cells inside out round an ellipsoid, none now. At degree 1,
  `aero_block` and `gecko.mesh` say when the first layer folds, and that
  degree 2 or more curves it.
- **Aero blocking of a quarter or an eighth model**: `symmetry` takes the
  surfaces of two or three planes at right angles, each a mirror; the
  nodes where two planes meet go on the curve they share.
- **A chord of quadrangles is taken out**: an edge of a patch lit, `Del`
  — or `gecko.remove_sheet(edge)` — takes out the quadrangles across it
  and closes the two sides onto each other. It used to do nothing.
- **`Del` takes every face of a patch picked**, not the first alone, as
  one step — `gecko.remove_faces`.
- **Groups hold entities of the geometry**: surfaces, curves and corners,
  picked and put in a group with **+**, are hidden with it — not drawn, not
  picked — and **geometry in no group** hides the rest.
  `gecko.group(name, blocks, { surfaces = …, curves = …, corners = … })`.
- **Faces that bound no block are meshed**, into quadrangles: a surface
  blocking, or a sheet beside the blocks, gets its mesh with the
  hexahedra, sharing their nodes along common edges. Drawn with the skin
  and lit from either side, counted in the status bar, written to VTK as
  `VTK_QUAD` cells with the face each came out of, and drawn by
  `gecko.render`. They used to be left out of the mesh altogether.
- **Quality of quadrangles**: the scaled Jacobian, skewness and aspect
  ratio of a quadrangle, as Verdict defines them. Meshing says the worst of
  each kind; the Mesh section asks for **cells** — hexahedra or
  quadrangles — when the mesh has both, and its histogram, threshold and
  worst cell follow; `gecko.quality(metric, "quads")` from a script.
- **A surface blocked along its cross field**: `⇧F`, or
  `gecko.frame_field_blocking(tag)` — GMDS's frame field and singularity
  graph, on a surface curved or flat. The smoothest cross field along the
  boundary, its singularities, the lines of the field from them and from
  the corners that are not right angles, and the quadrangles they cut the
  surface into, laid as faces sharing their sides and classified on the
  model. `⇧G`, or `gecko.show_cross_field(tag)`, shows the field, its
  singularities and its lines. Sharp corners and lines that wind round are
  refused, and said. A merged surface is blocked as one, across the
  curves between its pieces.
- **Aero layers' edges going up are curved** along the field at a degree
  above 1, from the second layer: they bend round the vehicle as its way
  out does, instead of being chords.
- **Aero blocking round an L, a step or a fin**: where two corners of the
  front meet an end — the inside edge of an L — `aero_block` lays GMDS's
  two-corners-and-an-end pattern, a block filling the corner, and lays the
  corners and the end round the whole outline with it, where before the
  whole outline was laid a block a face. Round an L-shaped slab, the worst
  cell goes from 0.0004 to 0.25 in scaled Jacobian. When the second layer
  is too thick for the patterns, the layers are laid again without them,
  and the message says so, rather than stopping on a face glued twice.
- **Cross-field blocking fits the blocks next to it**: a surface sharing
  curves with surfaces already blocked uses their nodes and edges along
  them, bends the lines of its field to their points, and sends lines in
  from those no line reaches, so the faces meet with no seam. A corner of
  the model where another surface's boundary meets this one's is always a
  corner of a face. A rim reached at one or two points only is cut at a
  third, instead of coming out as two faces on the same four corners.
- **Smoothing the mesh smooths its quadrangles** too, `⇧R` or
  `gecko.smooth_mesh`: each towards a square, sliding over what its face is
  on, the rim of a sheet that follows nothing held in place.

## 0.3.11

- **Curves and surfaces merged by hand with `K`**: aiming at the geometry
  (`M`), pick two curves or more, or two surfaces or more, and `K` merges
  them into one — the pieces you choose, where `⇧K` finds what meets
  smoothly. Aiming at the blocks, `K` classifies as before, and so does the
  toolbar's button.
- **A merge grows**: merging a merge with more pieces — picked in the
  page, or named by its tag or a piece in `merge_curves` /
  `merge_surfaces` — takes it in whole, and what was on it follows. It used
  to be refused, *surface 40 is merged already*.
- **Zooming in on a small part of a big model**: the camera comes as close
  as the geometry's facets allow, not only a block's size. With no blocks,
  or blocks much bigger than the detail, it used to stop a third of the
  model's size away — six thousand units short of a strip twenty-seven wide
  on an aircraft — and the strip stayed a line.
- **The near clipping plane follows the camera**: it stands at a share of
  the distance to what the camera orbits rather than at a fixed
  hundred-thousandth of the model, so the depth buffer can tell close
  surfaces apart from afar — the two skins of a thin wing, whose triangles
  could show through each other.

## 0.3.10

- **A section** in the page: the *Section* fold of the display panel cuts
  the model with any plane, leaving out the blocks, mesh cells and
  geometry triangles beyond it, whole, so the inside of a blocking and of
  its mesh can be seen and worked on — the rule `gecko.render`'s `cut`
  already followed. The plane is a point and a normal, as in ParaView:
  typed, set along an axis or the line of sight, or dragged in the view —
  a ball for the point, an arrow for the normal, the translucent sheet to
  slide it along the normal.
- **The mesh's faces shaded the way they face**: each face of the mesh
  is wound outward from its own cell, left-handed cells too, and shaded
  by that. It used to be turned away from the middle of the whole mesh,
  which turned inside out every face looking back towards it — a groove's
  walls, the steps a section leaves — and shaded them as dark as holes.
- **Gliding follows the pointer**: a right-button or `ctrl` drag slides
  the model a pixel for a pixel, at any size and zoom. It was a fixed
  hundredth of a model unit a pixel — three times too fast on a unit cube
  and a crawl on a model a hundred across.

## 0.3.9

- **0.3.8, published**: its release stopped short of publishing, on a test
  of the planes panel that the wider fonts of the build machine failed. The
  buttons of a plane's row now wrap their words onto two lines rather than
  spill out of the button, whatever the font. Otherwise 0.3.8 as it was.

## 0.3.8

- **Planes of symmetry**: `gecko.symmetry_planes()` finds the planes a
  model is its own mirror image in, and the flat faces a half model was
  cut along; `gecko.show_planes()` draws them, each a tinted sheet fitted
  to the model with the section where it cuts the model and, in the page,
  its name. In the page, the *Planes of symmetry* fold of the side panel:
  the planes found, another typed in by a point and a normal, and the two
  tolerances.

- **Mirroring a half**: `gecko.mirror{ plane = 3 }` puts the image of every
  block across a plane, glued to it along the plane, with its segments,
  gradings, frozen nodes and groups; across a mirror of the model, each
  image on the image of what its cell is on.

- **Making a blocking symmetric**: `gecko.symmetrize{ plane = 1 }` pairs
  every block with its image, from how the blocks hold together, and moves
  the nodes until each side is the other's mirror image — or says where
  the two sides stop matching. `gecko.symmetrize_mesh` makes the mesh
  symmetric to the last digit, and `mesh = true` does it with either.

## 0.3.7

- **A blocking carried to another geometry**: opening a geometry keeps the
  blocks, their segments, grading, groups and frozen nodes, and drops what
  they were classified on — the old model's surfaces and curves — with its
  composites and curved shapes, to be classified again. So does clearing
  it. An undo puts both back.

- **Blockings saved**: `gecko.save_blocking("b.gblock")` writes the blocks
  alone, with no geometry, and `gecko.load_blocking("b.gblock")` reads them
  back over whatever geometry is loaded. In the page, *save blocking* in
  the console and *Open* for a `.gblock`.

- **Help and completion**: `gecko.help("show_sheet")` says how a function
  is called, what it does and which page of the guide says the rest;
  `gecko.help()` lists them all. In the page's console, Tab completes the
  name being typed — from the interpreter itself, so any table — and the
  function being typed shows its call and description under the line, with
  a link to the guide.

- **The guide from the page**: a book in the toolbar opens the
  documentation.

## 0.3.6

- **Sheets and chords shown**, as Cubit's *draw sheet* does:
  `gecko.show_sheet(edge, { mode })` and `gecko.show_chord(face, block, { mode })`, each `primal` (its blocks), `dual` (a sheet's mid-surface, a
  chord's centre line) or `mesh` (every cell of its blocks, or one layer
  or column of them), the rest faded; `show_sheets_of` and `show_chords_of` for the
  three through a block, in Cubit's green, yellow and red;
  `show_all_sheets` and `show_all_chords` for every one; `shown()`, and
  `hide` of one, a list, or all. As in Cubit, a show replaces what was
  shown unless given `add = true`. Above degree 1 the dual follows the blocks as built; with
  `gradient`, each block colored by its thickness. Not part of the model:
  no undo, nothing in the script, dropped with a change of topology. In the
  page and in `gecko.render`.

- **Colors listed**: the fourteen names a shown sheet or chord takes are in
  the guide, and a word that is none of them is refused with the list.

- Fixed: a fun sheet along a side of a box with an o-grid round a pipe
  went round the whole corner block — four blocks — rather than being the
  one block along the side. A sheet now ends wherever the face of the
  outer boundary beyond its edge is square to it, whatever blocks stand
  round the edge between the two: its nodes slide on that face and those
  blocks go with them.

- **Smoothing by averaging**: `gecko.smooth{ method = "laplace" }`, or
  *smoother* in the settings panel for `R`. Each node towards the middle
  of its neighbours along what it follows, every move from the same
  positions — one answer whatever the start, so a symmetric blocking stays
  symmetric — and guarded: no block left with a corner below a scaled
  Jacobian of 0.5 that was above it. Best followed by a round of the usual
  smoothing, which it gives a sound start.

- Fixed: a fun sheet could turn blocks inside out, fourteen on a pipe with
  a branch. The faces a 2-fun sheet goes on through are drawn in no deeper
  than their own blocks allow; and a sheet that would still invert blocks
  is laid again thinner, and says how thick it is. On a boxed cylinder a
  sheet half as deep as the blocks used to put its four corners at the
  right radius and all on one side, four blocks of five inside out.

- A fun sheet that goes on through the blocks and comes back onto itself
  is refused saying why it went on: the edge it could not end at, and the
  face of the outer boundary beyond it — flush or concave, and on what.
  It said only which edge had three faces of the sheet, often far from
  the cause.

## 0.3.5

- **Collapsing a chord**: select two opposite corners of a face and press
  `⇧C`, or `gecko.collapse_chord(a, b)`. The column of blocks through the
  face flattens along that diagonal and goes, the blocks either side glued
  face to face; each pair of nodes made one goes onto what their two
  entities share, and where they share nothing the collapse is refused.

- **Fun sheets**: `gecko.fun_sheet{ surfaces, share }` lays a layer of
  blocks along every face on the surfaces, one distance from them all the
  way along — the mean of `share` of the blocks behind — turning a corner
  where two of them meet, its edges sliding on the surfaces beside it.
  Curved, its inner edges are on the offset of the surfaces too, and it is
  quick enough to use as you build. Where the surface's border is flush
  with the next face or concave, the sheet cannot end there and goes on
  through the blocks, as straight as it can, to where it can: a 2-fun
  sheet. On the page, `P` with surfaces of the geometry picked. With
  `curves`, a **pair of 3-fun sheets** round them, laid at once and
  touching all along the faces between them, going on through the blocks
  until both can end; round a convex curve, or a concave one with three
  blocks, it is refused. `P` lays it with curves picked.

- Fixed: a coarse face across a bend of a flat surface — a block over a
  quarter of an annulus in the top of a curved wall — was put on nothing
  since 0.3.2, its corners' middle lying inside the bend. Such a face is
  measured again from where it will lie, its sides on the arcs, and is on
  the surface.

## 0.3.4

- **Blocking around a vehicle**: `gecko.aero_block{ vehicle, far, layers, first }` fills the fluid between a vehicle and a far-field surface with
  layers of blocks, from the faces on the vehicle outwards — the
  advancing-front method of Claire Roche's thesis. The fields it is
  steered by live on a grid, and `gecko.export_fields` writes them for
  ParaView. Where the front folds round a closed loop — the rim of a
  cylinder, a groove, the edge of a plate — the second layer inserts or
  merges blocks: a corner, an end or a reversal. Where three folds of one
  kind meet — a box's corner, from outside or from inside — it does too;
  where folds of different kinds meet, not yet. With `wall`, the cells
  are graded from a first cell that thin at the vehicle, on through every
  layer to the far field; `segments` sets how many cells each layer has,
  and `wall` as a list the first cell of each. Curved — at a degree above
  1 — each layer's top follows the one under it, from the vehicle out: a
  front too coarse for the first layer straight can do curved. With
  `symmetry`, the model is half of one, cut along a plane: the field is
  the whole model's, and the layers' nodes over the plane stay on it.
- **A section in a picture**: `gecko.render(…, { cut = {nx, ny, nz, d} })`
  leaves out what is beyond the plane and draws the rest whole, its
  insides where the cut opened them.
- **A tutorial**, two examples on exact geometries: a sphere, each option
  of `aero_block` with what it gives, and a half vehicle on its plane of
  symmetry, curved and graded through the transition — with the scripts
  that draw its pictures and charts.
- **Fixed: projection onto a surface that closes on itself.** Just past a
  seam, a point of an exact geometry could be projected onto the seam
  instead, up to 0.07 radians away on a cone.
- **Fixed: curved faces on an exact surface.** A face whose sides carry
  extra knots — pieces of a curve across its knots — was left as its
  Coons patch, up to 0.01 off the surface, when it should have been
  fitted onto it.
- **Curved blocks in pictures**: above degree 1, `gecko.render` draws the
  blocks' edges and faces as they are built, not as their corners.
- **Graded edges**: an edge's cells can grow from one end by one ratio,
  from a first cell of a given length or from the last cells of the
  graded edges ending where it starts; the faces and blocks across graded
  edges follow them, over curved walls too. An edge going on from a cell
  too long for it to grow from has its cells even.

## 0.3.3

- **Smoothing the mesh**: `⇧R`, or `gecko.smooth_mesh{ rounds, share }`.
  Every node of the mesh towards where each hexahedron is as near a cube
  as it can be — block corners and lines included, the nodes on the model
  sliding along it, frozen corners and the outside that follows nothing
  held. The blocking is not touched, and undo puts the mesh back. The
  page runs it in the background, saying how far it has got and drawing
  the mesh after every round; `Esc` stops it at the end of a round.
- An edge or a face inside the blocking is on nothing. A chord across a
  cylinder, where two cuts meet inside it, has both ends on the wall and
  was put on it; pulled onto the wall, the blocks either side of it folded
  over the same part of it, thousands of cells inside out, and a degree
  raised made their inner faces wrong.

## 0.3.2

- The control-net switches moved from the settings panel to the display
  drawer, in a **Control nets** section of their own.
- A face is on a surface only where the surface is: one over a hole the
  surface has, or in front of a wall, is on nothing, though its four edges
  allow the surface. A face cut from one on a surface, or left between two
  blocks by an extrusion, used to keep it, and its corners could then not
  be pillowed in.
- A geometry thousands of units across stays on screen. The camera's far
  plane was fixed at ten thousand units, and framing stands back 1.8
  diagonals: a capsule 6700 across showed while the camera glided out, and
  vanished when it settled. The clipping planes, and the distance the split
  views look from, now follow the model's size.
- An extrusion names the nodes it makes the same way every time. It used
  to name them in a hash map's order, different in every session, so a
  script replayed after one could move other nodes than the ones it was
  written for.

## 0.3.1

- **The curved blocks' page code tested headless.** The tag of 0.3.0 failed
  its CI on the page's coverage floor, 71.7% under 72%: the curved faces,
  the control nets and their handles, and the cut aimed along curves were
  reached only by the browser tests, which cannot map every line back from
  the bundle. Unit tests through a real viewer now reach them; nothing else
  changed.

## 0.3.0

- **Curved edges.** A degree for the whole blocking, 1 to 8, under
  Operations in the settings panel and as `gecko.set_degree(p)`. Above 1,
  every edge is a NURBS curve following what it is on — the exact piece of
  a curve of a `.gcad` where the degree allows, a fit otherwise, the
  section of a surface by a plane — with one knot vector per sheet. The
  page draws the curves, and picks an edge where it is drawn.
- **Curved faces.** At a degree above 1 every face is the Coons patch of
  its edges' curves, exact for rational ones, its inside refitted onto its
  surface if it is on one. The page draws it as a grid of its points and
  picks it there; its halo goes round its curved sides.
- **Curved blocks.** Every block the transfinite volume of its faces'
  patches; two glued blocks share their face's control points exactly.
  Every sheet's knots are kept their own mirror's mirror, to the bit, so
  that a face read the other way round has the very same knots.
- **The curved blocks written out**, `gecko.export_curved_vtk(path)`: one
  VTK Lagrange hexahedron per block, in a legacy file of version 5.1 —
  checked with VTK 9.6.2.
- **Is a curved block sound.** A button in the mesh's section, and
  `gecko.curved_quality()`: the Jacobian sampled through every block, and
  how many are inverted. All of it in
  [Curved blocks](docs/user-guide/curved.md).
- **A mesh along the curved edges.** At a degree above 1 the mesh's nodes
  along an edge are on its curve, evenly spaced by length. The faces and
  insides are still interpolated from them.
- **A curved cell keeps what it is made.** A cell on nothing keeps the
  difference between what it is and its default shape, so a bent edge
  keeps its bend when a corner of it moves; a difference survives a change
  of degree, raised exactly or fitted. See
  [Curved blocks](docs/user-guide/curved.md).
- **A cut of a curved blocking is an iso-surface of it**, and leaves it
  exactly where it was: the halves are the parts of the blocks they cover.
  The aimed cut is drawn along the curved edges, and aimed along them.
- **A pillow of a curved blocking** pulls its nodes in along the blocks'
  parameters: the blocks behind it keep exactly the part of themselves they
  still cover, and the layer is fitted to them.
- **The mesh is laid in the curved faces and blocks**, not only along the
  curved edges.
- **Smoothing a curved blocking smooths its control nets** too, the nodes
  and the control points inside its free cells together.
- **Control nets on screen**, of edges, faces and blocks, and their inside
  control points dragged by hand; `gecko.move_control`, and the
  `block_volumes()` read.
- nurbs-rs 0.3.0: splines of weighted points — differences, splits,
  iso-surfaces, interior fits.
- nurbs-rs 0.2.0: volumes, Coons patches, transfinite interpolation, fits.

## 0.2.11

- **The check against the geometry measures against the smooth geometry.**
  Since 0.2.10 the mesh is projected onto a reconstruction under the
  facets, but the check still measured against the facets: a mesh on the
  smooth circle cut inside the polygon's corners and read as off it. On
  Mambo B1 the two rims of the hole, followed more closely than before,
  were reported as not followed. Curves, the skin and the geometry samples
  are now all measured against the reconstruction the mesh is put on.
- **An exact geometry, in the library.** `gecko_geom::cad::CadGeometry`: a
  boundary representation whose edges are NURBS curves and whose faces are
  NURBS surfaces, from [nurbs-rs](https://github.com/franck-ledoux/nurbs-rs)
  0.1.1. Faces whole or trimmed by loops of their edges, across a periodic
  seam too; projection onto a vertex, an edge or a face, exact to 1e-10;
  incidence read from the topology; the nearest entity, as for the faceted
  model. No session uses one yet.
- **An exact geometry as fast as a faceted one.** Mambo's B47 and its
  blocking script, 6.5 s on its `.gcad` and 6.4 s on its `.msh`, where the
  `.gcad` took 24: nurbs-rs 0.1.3 evaluates without allocating and once per
  Newton step, to the same bits.
- **A faceted session no slower for it.** Ranking the entities a cell could
  be on measured a lone candidate for nothing, for every cell after every
  command: B47's `.msh` had gone from 6.3 s to 14.
- **The skin of a mesh on an exact geometry measured on the right face.**
  A point of a face beside a rim was measured off the neighbouring face
  when that face's smooth surface was the nearer: four thousandths off on
  B47, where it is on the part.
- **An exact geometry in a session.** `gecko.load_cad("part.gcad")`, or a
  `.gcad` opened or dropped in the page: drawn from its tessellation, and
  everything else worked out on the NURBS — a node put on a face is on it to
  the last digits, and the fidelity check measures the skin on the exact
  faces. The same blocking of a cylinder on its `.msh` and its `.gcad`:
  the same classification, the skin on the cylinder to 1e-15 rather than
  3e-3, and as good a mesh.
- **Curves on surfaces, faceted, by their segments.** A curve is on a
  surface when every one of its segments is a side of the surface's
  triangles, no longer merely when its nodes are the surface's: a straight
  curve of one segment had its two ends on every surface meeting it at both
  corners.
- **The `.gcad` format, and `scripts/step_to_gcad.py`.** A STEP file to an
  exact geometry: healed, every curve and surface made a NURBS by
  OpenCascade, each edge's curve in each face's parameters, and a
  tessellation within a deflection of the shapes. `uv run` fetches
  OpenCascade's Python bindings for the script; gecko itself never needs
  them. `gecko_geom::gcad::read` reads the file, and refuses another format
  or version by name. Tested on a plate with a hole, a cylinder, a sphere,
  a cone, and Mambo's B10 and B47.

## 0.2.10

- **`gecko run --json`.** A run written up as one JSON object on stdout:
  whether the script got to the end and why not, what it printed and
  returned, the counts, the mesh under all three quality metrics and held
  against the geometry. Written when the script fails too, of the session as
  it was at the error.

- **The geometry, described.** `gecko.geometry()` gives every entity its
  size, what it touches, and its shape when it has a simple one — a line or
  a circle for a curve; a plane, a cylinder or a sphere for a surface, with
  the numbers that pin it down and which way it turns. A merge is described
  as one entity, and its pieces each on their own. `gecko.polyline(tag)`
  gives a curve's nodes in order, and `gecko.closest(point)` the nearest
  corner, curve and surface.

- **Pictures without a browser.** `gecko.render("view.png", { … })` draws
  the geometry, the blocks or the mesh in software and writes a PNG: from a
  named view or any direction, the mesh coloured by quality or by block, the
  cells below a threshold drawn over everything, and every entity labelled
  with its tag. From a terminal; the page has its camera button.

- **The block structure, written up.** `gecko.blocking()`, and `blocking`
  in the `--json` report, give every block with its corners and its own
  quality, every node, edge, face and sheet with what it is classified on,
  and the problems found before anything is meshed: blocks inverted or poor,
  outer faces and nodes that follow nothing — saying what each corner is on
  — nodes off their entity, and the corners, curves and surfaces of the
  geometry nothing follows. Written even when the script fails.

- **`merge_smooth` no longer merges across a crease because of a sliver.**
  A triangle as good as flat — or one on an edge as good as a point, as a
  mesher leaves where a CAD export put two corners on one spot — has no
  direction to fold in, and read as one it folded up to 180°, which made
  every crease round its surface look smooth: on Mambo B1 meshed at half
  size, the top, bottom and end faces merged into the wall across their 90°
  edges. Such triangles are now left out of what a surface's own folding
  is measured by.

- **Nodes are kept on a smooth curve or surface, not on the facets.** The
  faceting is a sampling: at every node of a curve a quadratic through its
  neighbours, at every node of a surface a quadratic height over its tangent
  plane, and a point projected onto the facets is lifted onto them. A node
  sliding round a circle no longer catches on every side of the polygon, so
  smoothing round a hole no longer settles wherever it happened to start —
  on a symmetric part it comes out symmetric to within what the faceting
  breaks. Flat faces and straight curves are unchanged.

- **Smoothing says when a blocking has settled.** It said "nothing moved —
  every node is held" of a blocking whose nodes were free and simply had
  nowhere better to go; that is now *already settled*, with how many were
  free.

## 0.2.9

- **Quality in three named metrics.** The mesh's quality is read in the
  **scaled Jacobian**, the **skewness** or the **aspect ratio**, picked at the
  top of the quality figures, each with its own histogram, threshold and
  worst cell, and the mesh colored by quality in the one picked. The count
  of cells turned inside out is shown whichever it is.
  `gecko.quality("skewness")` from a script; the fields are renamed with it
  — `beyond` and `thresholds` for `below`, `worst.value` for
  `worst.quality` — and the meshing message now says
  `min scaled Jacobian`.

- **A bar of the histogram draws its own cells.** Click one to see only the
  cells in its range, wherever they are; click it again to stop.

- **A release is the source code, and the site.** Releases no longer carry
  binaries or `gecko-web.zip`: the page is the application, and every release
  publishes it. Build the local binary yourself to work on files from a
  folder. A release also goes out sooner, since the tag no longer runs the
  checks again over a commit `main` has just passed.

## 0.2.8

- **A mesh checked against its geometry.** Under the quality figures, a
  check measures how far the mesh's skin is from the surfaces, how far the
  surfaces are from the skin — which catches a feature the blocking never
  made — and whether every curve has mesh edges running along it and every
  corner a node on it, each against a tolerance that is a share of the
  element size. What is missed can be drawn in red, and the camera flown to
  the worst of it. `gecko.fidelity{ tolerance = … }` from a script. Seams a
  merge of surfaces took inside it are not checked.

- **The README and the front page say what gecko-rs is.** They described it
  as a port built on a combinatorial map, which it has not been since 0.2.0.

- **The mesh's quality, measured and shown.** Every hexahedron's scaled
  Jacobian — the worst of its eight corners — is measured when it is meshed,
  and meshing says the worst cell and how many are inverted. The Mesh section
  of the display panel shows the worst and the mean, a histogram, the cells
  below a threshold drawn whole wherever they are, and a button that flies to
  the worst cell; the mesh can be colored by quality. `gecko.quality()` gives
  the same figures to a script, with the worst blocks listed.

- **Smoothing untangles blocks turned inside out instead of stopping.** A
  corner's score grows without bound as it folds flat, from either side, so a
  corner already folded through was walled in on the wrong side; and a block
  inverted as a whole had its handedness read off its own volume and passed
  for sound. One such block stopped the whole smoothing — on a rough blocking
  of a real part it moved nothing at all. A round that starts with anything
  tangled now lowers how far each corner's volume falls short of a tenth of a
  cube's, with no wall anywhere, and the blocks' handedness comes from how
  they are joined. On that part every block came out sound.

- **The wheel zooms towards the pointer, and a far-away part no longer keeps
  the camera off the rest.** How close the camera could come was a share of
  the whole model's diagonal, so a cube put fifty units from a shell two units
  across kept it seventeen units from either; and the wheel zoomed towards the
  middle of the screen, which after framing both was empty space. The closest
  approach is now a share of a typical block edge, and the wheel heads for the
  surface under the pointer.

## 0.2.7

- **Smoothing aims at cubes, and is symmetric.** It used to move each node
  towards the middle of its neighbors, one node after another in the order
  of their names, keeping a move only if that node's worst corner got no
  worse — so the answer depended on the naming, a symmetric blocking came
  out lopsided, and nodes stopped part way. It now lowers one score for the
  whole blocking: per corner, how far from square, without bound as it
  folds flat; per block, how unevenly spaced. Every move is worked out from
  the same positions and taken together, so a symmetric configuration stays
  symmetric and a cut put down off the middle goes to the middle. No corner
  falls below a scaled Jacobian of 0.2, or below where it started. It takes
  more rounds than before to settle.
- The help card fits a 900 by 700 window on a machine whose fonts set it
  taller, which stopped 0.2.6's site from being published.

## 0.2.6

- **An edge along several curves, a face across several surfaces.**
  `gecko.classify_edge(edges, 1, {2, 4})` puts edges on curves 2 and 4
  taken as one, and `gecko.classify_face(faces, 2, {2, 3})` faces on two
  surfaces; `classify_node` takes a list the same way, for the ends of
  such an edge. Inference never gives a cell more than one entity, so this
  is said by hand, and kept for as long as the cell's boundary allows it —
  a class the boundary does not already allow is refused, saying what the
  ends or edges are on. `classify()` decides everything again, these
  included.
- An edge on several curves may bound a face on several surfaces even when
  no one surface holds both curves.
- **`A` puts an edge or faces on what is picked, and on several of it.**
  Pick curves or surfaces with `M`, then `A`: the picked nodes as before,
  else the edge whose sheet is lit, else the picked faces. The entities
  have to be of one dimension.
- Messages and errors name a cell by its number — `node 3`, not
  `node CellId(3)` — the number a script names it by.
- **`U` takes an edge or faces off the geometry, and keeps them off.** The
  picked nodes as before, else the edge whose sheet is lit, else the picked
  faces. An edge or face taken off stays on nothing through every settling
  until `A` puts it somewhere or `classify()` decides again;
  `gecko.unclassify_edge` and `gecko.unclassify_face` from a script.
- **A pillow opening onto a face on several surfaces leaves its new cells
  there.** The faces and edges it makes in that face's plane were on
  nothing: the settling never gave a cell a composite. It now gives one
  when the cell's ends or edges are themselves on it and nothing else holds
  them all.
- **Pieces of the geometry are merged.** `gecko.merge_curves`,
  `gecko.merge_surfaces`, or `⇧M` on picked entities, run a curve or a
  surface a CAD export cut in two back into one, standing in for its pieces
  everywhere: `classify` puts the blocking on it, a click on a piece picks
  it, and the joins it swallowed — a seam, the corners of a rim — are no
  longer anywhere a node can be.
- **What meets smoothly is merged for you.** `gecko.merge_smooth()`, or
  `⇧K`: surfaces across a curve within 10° of flat, curves at a corner
  within 10° of straight beyond how much they turn anyway. It says what it
  merged and the nearest miss. How far from smooth still counts is *merge
  within* in the settings panel.
- **A seam down one surface is merged into it.** The cut a CAD export
  leaves down a cylinder, with the same surface on both sides, goes into
  the surface, and the corners at its ends go onto the closed rims through
  them. A crease is measured against how much each surface folds anyway
  between its own triangles, so a coarsely faceted cylinder is no crease.
- **A merge is drawn and picked as one entity**, in one color, named by its
  pieces; the seams and corners it swallowed are not drawn.
- **A face is laid down on what it covers.** `classify_face(…, { down = true })`, and `A` on picked faces, takes the face's corners onto the rim
  of the surfaces and its sides along it, in the same gesture.

## 0.2.5

Blocks are picked as blocks.

- **A click on the Blocks layer picks the block.** It is lit, every face of
  it, and more clicks add more. `Del` takes them all, as one step, and `P`
  pillows round them. A click picks whatever is drawn nearest: a face on
  the Faces layer is a face. A face of a block is no longer how a block is
  taken away — `Del` on one says to pick the block.
- **A pillowing round a set of blocks.** The pillow surface is their
  boundary and the layer goes towards them, checked as any other. Their
  faces on the outer boundary are part of it unless *pillowing blocks takes
  their outer faces* is unticked. `gecko.pillow_blocks(blocks, { outer = … })` from a script; `gecko.remove_blocks(blocks)` takes several away.
- **A pillow surface of faces has its sides found.** The page says the side
  of the first face only, the one it was clicked from, and the kernel
  carries it across the rest; a closed surface given none takes its inside.
  `gecko.pillow` takes a bare face as well as a `{face, block}` pair.

## 0.2.4

Pillowing, given rules. What can be pillowed is now checked before a node
moves, and a pillowing never takes a cell beside it off the model.

- **A pillow surface has to be one.** The faces picked for a pillow are
  refused, naming the face or the edge at fault, when they are in more than
  one piece, branch along an edge, take both sides of themselves, stop at an
  edge inside the block structure rather than on its outer boundary, or —
  closed — take their outside.
- **The cells beside a pillow surface keep their classification.** A node
  drawn in used to be placed again by proximity, and a node at the edge of a
  pillow surface in the middle of a wall left the wall, taking the faces
  beside it off it and denting the mesh. It now slides on what those cells
  are on — a wall, or the curve where two walls meet — and when that leaves
  it nowhere to go, the pillowing is refused and the node named. The refusal
  offers the blocks behind the pillow surface instead when those would pass,
  and the page selects their faces, so `P` again pillows them.
  The `tolerance` of `pillow` and `pillow_chord` is no longer read.
- **A click on a face between two blocks takes the block behind it.** With
  internal faces shown, such a face is drawn once, and a click took the block
  of whichever side the view listed first: of the faces between two layers,
  clicked from the same side, some came out as faces of the layer below and
  some of the layer above, and pillowing them was refused for taking both
  sides. It is now the block on the far side of the face, as for a face on
  the outside; with a group hidden, the block still shown.
- **A pillow surface refused for taking two sides says which faces.** The
  message names the edge, and the two faces along it with the block each
  was picked from, as plain numbers.
- **A script with an empty list in it runs.** `gecko.group("A", {})` — which
  the page writes into the history when a group is emptied — was refused
  with "invalid type: map, expected u32", so a saved script stopped there.
  An empty Lua table is now read as an empty list.
- **Edges are drawn in the color of what they are on.** Colored by
  classification, an edge could wear the color of another edge — a curve's
  edge drawn as on a surface, and the other way round — and the later half
  of the edges the plain wireframe's color. The wireframe read its color
  table two entries per edge where it was given one.
- **A pillow surface across a ring of blocks is no longer refused.** A wall
  from a hole's wall to the outer wall, across the blocks round the hole, was
  refused because the blocks on either side still reach each other the other
  way round. The two sides are now told apart round each node of the pillow
  surface.

## 0.2.3

One fix to 0.2.2's halo, found because two tests began running past their
minute: its glow was costing more than half the frame rate whenever it was
on.

- **Navigation stays fluid with a halo on screen.** The halo's glow cost
  every frame a blurred pass, which took a cube from 52 frames a second to
  21 whenever the pointer rested on the model — felt exactly while
  orbiting, zooming or dragging, when nobody reads a halo. The light now
  goes out while the view or a dragged handle moves and comes back once
  things are still, drawn once per still picture rather than every frame;
  the ball and the thread stay drawn throughout. It is also no longer drawn
  into the corner triad, which wore a small copy of it.

## 0.2.2

Picking, made something you can see before you do it. The cell a click
would take lights up under the pointer and is named, which is what
classifying and laying quadrangles needed most: a corner of a block and a
corner of the model are a pixel apart from most angles.

- **A halo under the pointer.** The cell a click would take glows before
  the click, and the readout names it — `picking blocks — node 42`,
  `picking geometry — curve 7`. A ball around a node or a geometric point,
  a thread along an edge or a curve, a frame round the sides of a face or
  the border of a surface: a light around the cell rather than a tint over
  it, so it never covers what you are looking at. It works in both picking
  modes and while a quadrangle is being laid, where it follows laying's own
  preference for a handle that is on the geometry; a node being dragged
  takes its halo with it.

  It is drawn from the same answer the click acts on, so it refuses
  whatever the click refuses: nothing behind an opaque model, nothing a
  group filter is holding back, nothing on a layer that is off. How far it
  reaches is the `halo` slider under *Drawing* in the Settings panel, its
  color the `halo` swatch under *Colors*, and the box that turns it off is
  beside the triad.

- **A geometric curve can be pointed at.** Its pick tolerance was a tenth
  of a **world unit**: on a model a hundred units across that is thinner
  than the line drawn for the curve, so a curve you could see could not be
  hit — and on a model one unit across curves swallowed the clicks meant
  for the surface behind them. It is now a few pixels, like every other
  target, whatever the model measures.

- **The sides of a quadrangle being laid show again.** Laying remakes its
  provisional side at every movement of the pointer, and throwing one away
  took down the colors texture every one-color line shares — so after the
  first movement, neither those sides nor any other plain-colored line was
  drawn again. Found because the halo went dark the same way.

## 0.2.1

Three things that were wrong in 0.2.0, each found by using it. A filter that
could empty the window and never said so, a neighbour that came away from an
o-grid, and a pointer that reached through a solid model.

- **A solid model hides what is behind it from the pointer.** With the faces
  drawn opaque, a click still reached the handles and the edges on the far
  side and inside: the pick asked only the handles and the wireframe, never
  the surface, so the ray went straight through a shell you could not see
  through.

  A pick is now stopped by whatever is drawn **opaque**, tested against the
  meshes actually on screen. That is what makes it follow the picture rather
  than the model: shrinking the blocks opens gaps and the ray goes through
  them, hiding a layer or filtering a group takes the surface out of the
  scene and out of this with it, and a translucent shell stops nothing —
  what you can see you may still pick. The discretised mesh goes on letting
  clicks through, by the `isPickable` it already carried.

  A mark drawn **on** the shell is kept: handles and the wireframe are sized
  in pixels, so a handle on a front corner stands proud of the surface by a
  world amount that depends on the distance and on which camera is looking,
  and an edge runs exactly along the face it borders. That slack is worked
  out for both kinds of camera, the quad panes being orthographic.

  The band is deliberately untouched: a lasso means everything inside it,
  the far side included, which is what you want when the corners you are
  after are the ones at the back.

  Measured, by taking it away: all twelve edges of a cube answer instead of
  ten, and all four corners behind an opaque face answer instead of none.

- **A block beside a pillowed one stays welded to the layer.** Grow a cube
  out of one side of another and run an o-grid along the first, and four
  edges of the neighbour ran from its own far corners into the middle of
  the pillowed block, crossing the surface they should have stopped at.

  Pillowing a face another block is behind lets go of the far side and
  leaves it a copy of every node of the patch to hold on to, because the
  nodes it was holding are about to be pushed inwards. The far side's
  blocks and its faces were moved onto those copies; its **edges** were
  not. Only the patch's own edges were copied, and an edge running *away*
  from the patch is a copy of nothing — so it kept naming a node that then
  moved, and the faces and the edges gave two accounts of the same model.

  Edges wholly on the far side now follow their blocks and faces, by the
  same "wholly on the far side" rule the faces already used. Measured, by
  taking it away: the new test names the four edges, and nothing else in
  the suite moves.

- **A group filter no longer outlives the session, and admits to itself
  while it lives.** Decook "blocks in no group" once and every later visit
  to that address opened blind: the readout counted one block, eight nodes,
  six faces and twelve edges, and the window stayed empty. Nothing on screen
  said why — the only witness was a checkbox in a drawer that is shut by
  default — and `localStorage` is per origin and per browser, so the same
  gecko drew on one and not on the next, which is how it was found.

  `hiddenGroups` is a list of group **names**, and a name belongs to a
  model, not to a browser. The page always opens without a model, so a
  stored name could only ever be applied to a *different* one than the one
  it was written for: hide a `fluid` in one model and the next model's
  `fluid` arrived hidden. It is now dropped on the way in and scrubbed on
  the way out, and the readout carries the filter in amber for as long as
  it is holding something back — plainly, when it is hiding all of it.

  Measured, by putting the persistence back: the two new tests fall and the
  six around them pass.

## 0.2.0

The block structure stops being a combinatorial map and becomes an explicit
complex of cells: the same model in 25 times less memory, a redraw 190 times
faster, and `honeycomb` out of the lock file. Not a line of the test suite
changed. [The design note](developer-guide/cellular.md) says why, with the
measurements that decided it — and with the three of its own predictions
that did not hold.

And two new ways onto a surface: a quadrangle laid on four corners you
click, welded to what it was laid against, and several faces that grow into
blocks together rather than one at a time.

- **The block structure is an explicit complex of cells, and `honeycomb` is
  out of the lock file.** The same model in **25 times less memory**:
  19 903 bytes a block became 802, measured by the same counting allocator
  over the same grid, with the cells alone 19 414 against 550.

  The cause was never the combinatorial map as an idea. It was that **a cell
  attribute is paid for by the dart**: ten `fast-stm` transactional
  variables per dart, twenty-four darts a block, about eighty-four bytes and
  two allocations each to hold a `u32`. The representation worked against
  the one extension this project is heading for, which is attaching a curve
  to every edge.

  Four arenas now, and nothing else is state. A node, an edge, a face and a
  block are plain data; everything that climbs — a node's edges, an edge's
  faces, "does this edge exist already" — is derived and cached, and a cache
  is not state, so `snapshot` is a derive where it was seventy lines of
  hand-written dart copying. Three facts carry the rest:

  - **a face has none, one or two sides**, and its corners are wound as side
    0 sees them, outward. Side 1 reads the same list backwards, and that is
    the whole of the orientation question — no twist byte, nothing stored
    that can come to disagree with the structure it describes.
  - **a name is a slot and the generation it was packed with**, so nothing
    is ever renamed, and a name handed out before a slot was reused cannot
    come back designating the cell that took its place.
  - **welding two faces leaves one face that both blocks name.** Conformity
    stops being something maintained and becomes something structural: there
    is nothing to keep in agreement because there is nothing in two places.

  Not a line of the test suite changed. That was the point of confining
  honeycomb first: the suite spoke only of named cells, so it described the
  structure being written as well as the one being replaced, and it is what
  the nine stages were measured against — 43 of its tests passing at the
  start, 330 of 330 at the end. A differential bench ran both engines on the
  same scripts and compared every answer after every step, which caught five
  divergences no test had thought to ask about.

  **And it is faster by a long way, which was not the point but is the
  thing anybody will notice.** The page's whole scene buffer, at five
  hundred blocks: **73.1 ms to 0.38 ms**. The light buffer that goes out on
  every pointer move, which is why dragging a node felt slow: **6.9 ms to
  18 µs**. Measured by the same bench over both engines, on models that
  match byte for byte, and none of it is a change to the drawing code — it
  is the same buffers read out of cells instead of out of darts.

  Taking a layer of blocks out was the one operation that still scaled
  badly, because a weld rewrote every reference to the corners it merges by
  sweeping the whole structure, and a layer welds a seam per block: at eight
  thousand blocks, 111 ms of the 124 that took. An index of who holds each
  node and each edge, built once for the operation and carried through the
  welds, brings it to 22.9 ms — and every operation is now linear in the
  blocks it touches.

  **What this costs anyone outside the kernel:** `agree.lua`'s three pinned
  numbers moved, and one of them is the mesh itself — 45 hexahedra where it
  had 36. That script asks for whichever edge the structure lists first and
  sets its sheet to two segments, and that is a different edge in an arena
  from what it was in a map, so the sheet runs a different way. The mesh a
  blocking produces is unchanged; what moved is a choice the script left to
  the representation. [The design note](developer-guide/cellular.md) has the
  measurements, the two conventions that had to be settled, and the three of
  its own predictions that did not hold.

- **The combinatorial map is reachable from nowhere but the one file that owns
  it.** Not a change to what the program does: a change to what the rest of it
  is allowed to know, and the precondition for replacing the representation
  without touching anything above it.

  `honeycomb` now appears in `blocking.rs`, in the trait implementations
  `attributes.rs` owes it, and in the two test files that are **about** the
  representation and have moved into `src/` to say so. Nowhere else, and **no
  public signature mentions a map identifier**. The accessors that spoke the
  map's language are `pub(crate)` and suffixed `_of`; the names they occupied
  take a `CellId`, and cells are listed by name. `Hex` moved in beside the
  tables it reads, so the mesher no longer walks beta functions to recover a
  hexahedron's frame — it reads the block's own corners. `BlockFace` gave up
  the volume identifier it carried for speed and carries the two answers that
  were asked of it instead. `BlockingError` reports the map's failures as words
  rather than as its types, so honeycomb is not in the signature of everything
  that can fail.

  The three thousand lines of tests now speak only of named cells, which is
  what makes them an oracle for the structure to come rather than a description
  of the one being replaced. The mesh file is unchanged byte for byte.

- **A quadrangle is laid on four corners you click, welded to what it was
  laid against.** `⇧Q`, beside the `Q` that lays one on a whole surface's own
  corners. Lay them one after another along a surface and what grows is one
  patch, which a single drag raises into blocks of one height — one step per
  node along the mitre, welded along every shared edge, which
  `extrude_patch` already did.

  A side is welded when the two points it was laid on were both already
  nodes of the model, an edge joins them, and that edge has no face on its
  other side. There is no question of *which* face: a side of an open sheet
  carries one, so a free edge between two given points is the answer or
  there is none. Two coincident sheets put two free edges between the same
  two points, and then the side is left free rather than welded to a guess.

  **Which way round you click does not matter.** β₂ joins two darts running
  opposite ways along one edge, so a quadrangle wound the other way from its
  neighbour could not be welded to it as it stands — and a sheet has no
  inside, so which way round it is says nothing anybody meant. Each side
  with a neighbour votes and the quadrangle is turned to agree. The corners
  still come back in the order they were clicked.

  The neighbour does not move, and the node and the side that survive keep
  its name, its class and its freeze. The corners are classified from the
  clicks in the same command. The quadrangle itself and its sides are
  settled the way everything else is, from their boundary — four corners all
  on one surface leave the face on it with nobody saying so — and a surface
  picked before the laying starts is how to say it when that cannot work,
  the corners being on curves of two different surfaces or on nothing.

  The handle a click reaches while laying is the one **on the geometry**. A
  block resting on a surface has a node inside the material a fraction of a
  pixel behind each of the ones on it, and that one is never the corner
  anybody meant.

  What the mode draws, after trying it on a real model: a mark twice the
  size of a handle rather than a sphere a world unit across, which on a
  twenty-unit model was the size of a block; a thinner side from the last
  corner placed to wherever the pointer is, running on from there back to
  the first once three are down, so the quadrangle is whole before the click
  that closes it; and the pointer aimed at the geometry for the duration, so
  that no edge of a block lights up under it offering a cut the mode cannot
  take. The pointer is handed back as it was found.

- **A thin block laid by hand was the wrong primitive, and `⇧Q` no longer
  lays one.** Worth recording rather than quietly replacing, because the
  design note had decided the opposite.

  Five of them laid along the boundary of a surface, by hand, do not work.
  A block has an inside, so placing one means saying which side the material
  is on and how thick it is, and four clicks say neither: along the boundary
  the winding alternated from one to the next, so consecutive blocks sat on
  opposite sides of the surface and were correctly refused a weld; the
  thickness, a share of each quadrangle's own diagonal, came out between
  0.35 and 0.61 on a model whose features are two units; and two clicks in
  five reached the node inside the material instead of the one on the
  surface, landing a corner a thickness off the model, classified on
  nothing.

  `gecko.add_slab` stays in the language, welding included — a lone slab is
  a reasonable thing to script. [The design note](developer-guide/cellular.md)
  says what overturning its first decision costs the structure to come.

- **A thin block is laid on four corners you click.** `⇧Q`, beside the `Q`
  that lays one on a whole surface's own corners.

  Each click puts a corner where the pointer is: on an existing handle if it
  is near one, which is how a slab comes to be laid *against* another;
  otherwise on the geometry, corners before curves before surfaces — which is
  what the tolerance is made of, a corner being a small ball and a curve a
  thin ribbon, so a click only reaches one by being near it. What is on
  screen says how far along it is: a mark, then a side, then two, and at the
  fourth the block. `Esc` gives up and `⌫` takes back the last corner.

  A block and not a face, because a face on its own has no inside and
  everything that follows wants one. The thickness is signed — the sign picks
  which side the material is on — and defaults to a tenth of the quadrangle's
  own shortest diagonal, so "thin" means the same thing whatever the model is
  measured in.

  The four corners on the geometry arrive **already classified**, in the same
  command, rather than in a second step somebody could forget. The four inside
  the material follow nothing, and the session is told so: each is next to a
  classified corner, and the settling that puts fresh nodes on the model would
  otherwise pull them onto the surface and leave the slab no thickness at all.

  **And it is welded to what it was laid against**, so that paving a surface
  builds one blocking and not a heap of blocks in the same place. A side is
  welded when the two points it was laid on were both already nodes of the
  model and an edge joins them — which clicking two of a neighbour's handles
  makes true. A slab's edge has two faces of its own, the broad face it was
  laid on and the thin side, and they are told apart by **which way they
  lean**: from the middle of the shared edge toward the middle of their other
  two corners. The thin side leans into the material, the way the new side
  does; the broad face leans across. The neighbour does not move — the new
  slab comes onto the old face and adopts its thickness, because two slabs a
  tenth of their own diagonal thick are not equally thick and the one being
  laid is the one with no claim. Where two faces lean the same way the side
  is left free rather than welded to a guess, and so is a slab thickened the
  other way: back to back is not the same as side by side.

- **A recorded slab replays.** The script writer spells a corner that
  follows nothing `false` — a `nil` inside a Lua table literal would end the
  list there and make the fourth corner the third — and the reader was
  refusing it: `invalid type: boolean false, expected struct Spot`, on the
  page's own script, at the first corner laid on nothing. A script that
  cannot be replayed is a record of nothing. `true` is still refused, because
  reading it as "nothing" would be reading a mistake as a meaning.

- **Several faces grow into blocks at once, welded where they meet.** Drag
  any one of the selected faces and they all go up, in one command.

  Not a loop over one-at-a-time, and the difference is the point. Two faces
  that meet along an edge raise that edge **once**: the corners it holds are
  shared, so the places they go to are shared, and the blocks they become
  have a face in common rather than two faces in the same place. That face is
  then welded. Raised one after the other, the same two faces leave 16 nodes
  and 16 faces, two slabs leaning on each other; raised together, 14 and 15.

  Each face grows along **its own** normal, which is what an extrusion means,
  and a corner on several of them goes along the mitre so that it ends up the
  full height clear of every face it was on. On a flat patch that is the
  plain normal; on a right-angled crease it is the diagonal, which is what
  makes the two copies meet in the first place.

  Three chosen faces on one edge are refused rather than welded arbitrarily:
  which two of the three blocks meet is not a question with an answer.

  `gecko.extrude_face` takes either shape now — `(face, block, height)` for
  one, or `({{f, b}, …}, height)` for several — and a session that grew one
  block still writes itself out as one face.

- **A selected face can be slid instead of grown from.** Hold `⌥` and drag
  it: the corners move, and no block is built.

  `⇧` was the obvious modifier and is the wrong one — it bands, and held
  over a face it lights that face's chord. `⌥` is free by construction here:
  the shortcut table refuses every press that carries it.

  A slide is a **translation**, which is why one normal serves however many
  faces are selected: a node two selected faces share would otherwise have
  two places to go, and a drag is one gesture with one direction in it. It
  is previewed by moving the nodes in the working copy, as dragging a handle
  is, so what you aim at is the model with the face where you are putting
  it rather than a ghost of something else — and it is committed as one
  `move_node` carrying the rest, so one gesture is one step of undo and each
  corner still does what its own classification allows.

  A drag may also now begin from **any** of the selected faces rather than
  the first: several are selected precisely so one gesture can act on all of
  them, and which one the pointer is over is not a choice anybody made.

- **The mesher no longer keeps a table the size of the mesh it builds.**
  Every mesh node used to be an entry in a `HashMap<Site, u32>`, which is
  what made two blocks share the nodes on the face between them. It was also
  the one table here that grows with the mesh rather than with the blocking:
  measured at a hundred million cells it is gigabytes, and it is why a mesh
  that size could not be built in a tab at all.

  A node's number is arithmetic now. Each cell of the blocking owns a
  contiguous run of numbers — one for a corner, `n - 1` along an edge,
  `(na-1)(nb-1)` across a face, `(ni-1)(nj-1)(nk-1)` through a block — and the
  runs are laid end to end. Two blocks sharing a face reach the same number
  for a shared point without consulting anything, because they reach the same
  cell and count inside it the same way. The tables that remain are sized by
  the blocking: a hundred thousand entries to number a billion nodes.

  Measured on 64 blocks, at ten and at twenty segments an axis:

  |        | held      | at the peak    |
  | ------ | --------- | -------------- |
  | before | 86 B/cell | **139 B/cell** |
  | after  | 62 B/cell | **62 B/cell**  |

  The peak and what is held are now the same number, the transient table
  having gone. Extrapolated to a hundred million cells, 13.8 GB of peak
  becomes 6.2 GB — still too much to hold, which the streaming mesher is
  for, but no longer twice too much before it starts.

  The file is unchanged, byte for byte: the numbering was deliberately laid
  out in the order the three passes already placed their points in, so
  `agree.lua` passes on the digests it always had.

  Each face's lattice and each block's frame are also worked out once and
  kept, rather than asked for again by the pass that follows — six walks of
  the map per block, for lattices that cannot change while a mesh is being
  built.

- **Four tests the coverage figure asked for.** The light node buffer — the one that goes out on every
  pointer move — was exercised only by the browser, and it holds the same
  eight lines of node encoding as the full view; two tests now hold the two
  encoders against each other, on an origin neither would have chosen and
  on a blocking where the group masks are not nought.

  The other two are about smoothing a **patch**: faces laid on a surface
  with no block under them yet. There the measure that refuses a move
  cannot be the corner of a hexahedron, because there is no hexahedron —
  it is the folding of a quadrangle. Every node of an open patch is free to
  walk inwards, and taking that measure away collapses a two-by-two patch
  into a point in three rounds. Measured, by taking it away.

## 0.1.6

Two faults in the shaded hollows that 0.1.5 shipped: a face of the boundary
drawn black, and four views that drew it in the wrong place.

- **A face of the boundary came out pitch black under the shading.**
  Reported with a script of seven lines: one quadrangle of the outside,
  black, where everything round it was shaded properly.

  A face shared by two blocks is drawn once, under one of them, so a block
  can end up contributing a **single** face to what is drawn, its
  neighbours having claimed the other five. The normals were turned
  outward by asking the drawn quadrangles which way was out — and a lone
  flat quadrangle cannot answer that: its own middle lies in its own
  plane, so the question came out exactly zero and the kernel's winding,
  which points into the block, was kept. A hemisphere aimed into the solid
  finds the solid.

  The block's own center answers it, and the surface builder has had it
  all along — it is what a shrink pulls towards, computed from all six of
  a block's faces whether they are drawn or not. Each quadrangle is now
  turned to face away from that, one at a time, so there is no vote left
  to be ambiguous.

- **The shaded hollows are no longer wrong when the window is split.**
  Reported of the four-view split: no shading in the X, Y and Z panes, and
  the 3-D one wrong. It was wrong because the shading is computed over the
  whole canvas while that camera owns a quarter of it, so the occlusion of
  the model was drawn in the empty space beside it.

  Neither way round works, and both were measured: attached to all four
  cameras, each pane's output wipes the one before it and the window goes
  black; told to respect the panes, every one of them draws itself at a
  quarter size in a corner. The shading waits for a single view now. The
  switch stays on and the faces stay opaque while you are in four views —
  what you asked for is what you get back the moment the window is one
  again — and the readout says so rather than leaving a ticked box and a
  flat picture to explain each other.

## 0.1.5

A sheet that comes out without leaving a hole, one layer of blocks to stand
in and walk, and a model whose shape can be read rather than inferred.

- **Taking a sheet out could leave a hole.** Reported of a model built by
  cutting: one layer of sixteen could not be removed, and the refusal cost
  seven blocks.

  Closing a seam merges pairs of nodes by averaging them, so a corner two
  seams share had already moved when the second seam was asked — and the
  map measures the two faces before it joins them, to refuse a pair that
  does not run opposite ways. The pair at fault passed that test at -0.0123
  when it was read and failed it at +0.0028 once its neighbor had pulled
  its corners half way. By then the layer was gone.

  The seam is settled **before** the first sew now rather than by the sews:
  every pair of nodes they will merge is read off the map, grouped, and each
  group written to its own average. The two faces of a seam then coincide
  exactly and no later seam can pull them apart. The measurement that stood
  in for this is gone with it — which face meets which is read off the map,
  as it always should have been.

- **A command that fails leaves the model alone.** The state before it was
  already copied for the undo; it is copied even with the history switched
  off, and put back when the command gives up. An operation that stops half
  way would otherwise leave the model with a hole in it and the reply saying
  nothing happened.

- **A sheet can be taken out without closing behind it.** `N` with a sheet
  lit, or `gecko.remove_sheet(edge, false)`: the two walls the layer was
  between stay where they are, unglued, so the model keeps its shape and
  gains a slot. A layer closed over is a layer you have to cut again to get
  one.

- **A lit sheet stops where the picture does.** A sheet runs through the
  whole model, and a filter — a group hidden, or one layer being looked at
  — shows part of it. Lit over the part that is off screen, it was a thread
  hanging in the air beside the thing you were working on. It is lit over
  the edges the wireframe draws, by the same reckoning, and the marks a cut
  is aimed with go with it.

- **The arrow keys no longer turn the view.** Babylon hands an arc-rotate
  camera the arrows of its own accord: a binding this application never
  asked for, which its own table of shortcuts does not print and could not
  have shown you. It went unnoticed until the arrows were given a job —
  every step from one layer to the next turned the view as well. The view
  moves with the pointer, and with the keys that say they move it.

- **One layer of blocks, on its own.** `J` with a sheet lit narrows the view
  to that layer — its blocks, faces, edges and corners and nothing else —
  and `←` and `→` step to the layer next door; `Esc` comes back out. A face
  in the middle of a hundred blocks cannot be clicked on through the
  ninety-nine in front of it, and taking them off the screen is the whole of
  the remedy, so this is a place to stand rather than a mode to be in: every
  edit works in here exactly as it does outside, and a layer an edit takes
  away puts you back out.

  A layer is named by the **least** of its sheet's edges. It has as many
  names as it has edges, and which one you are handed depends on where you
  were pointing — so without that, the one beside you is not recognisable as
  the one you came from, and the third step of a walk goes back the way it
  came.

- **A lit sheet is no longer drawn over everything.** It runs through the
  model, so a sheet at the back of a hundred blocks read exactly like one at
  the front. It is drawn with the blocking now — hidden by what is in front
  of it, tinted by the faces it lies behind — and pulled a hair towards the
  camera, because its lines are edges of the model drawn a second time and
  the depth test between two things at the same depth decides nothing.

- **Shaded hollows.** A switch in the drawer's **Colors** section shades each
  pixel of a surface by how enclosed it is — ambient occlusion, computed in
  screen space — so a pocket, a notch or a re-entrant corner reads as one.
  It makes the faces opaque while it is on and hands the transparency back
  when it goes off: there is nothing to shade on a surface you can see
  through.

  Its reach is a share of the model's own diagonal rather than a fixed
  distance, which is what lets it read the same on a unit cube and on a part
  in millimetres. Below full opacity it does nothing at all: the buffer
  it reads holds one depth and one normal per pixel, and a surface you can
  see through puts several surfaces on that pixel. The wireframe and the node handles are kept out of it: left
  in, a line lying along an edge of the model shades the faces either side of
  it, and on a grid of twenty-seven blocks that alone darkens three quarters
  as many pixels again.

- **The mark a cut is aimed with is hidden by the model too.** The lit
  sheet stopped being drawn over everything in this version; the mark along
  it did not. It is drawn on every edge of the sheet at once, so a cut aimed
  at the far side of the model came out in front of the blocks it runs
  behind — a lot of red in the wrong place. It is drawn with the blocking
  now, a little in front of the sheet it lies along, which it has to win
  against: the two are the same edges at the same depth.

- **A second light, from one side.** A hemispheric light shades a surface by
  how far it faces *up*, and the four walls of a block all face sideways — so
  they came out exactly the same color and a block read as a flat outline
  with a lid. A dim directional light, fixed in the world rather than carried
  by the camera, is what makes the corner between two walls visible.

- **The surfaces' normals point out of the model.** They are computed from
  the winding of the kernel's quadrangles, which points in. Nothing had ever
  read them — a two-sided material flips a back-facing normal before it
  lights it — until the shading above read them out of a geometry buffer,
  pointed its hemisphere into the solid, and found the solid everywhere.

## 0.1.4

Groups of blocks, the display settled around them, and editing that keeps
up with a model of a hundred blocks.

- **Editing is no longer quadratic in the size of the model.** Reported as
  "every operation is far too slow past a hundred blocks", and measured:
  at a hundred and twenty-five blocks the view buffer took 3.2 seconds, a
  read of the faces 3.1, and a cut 0.6. They take 60 ms, 63 ms and 125 ms
  now. On B10, a cut at forty blocks went from 181 ms to 40.

  Then, reported again of pillowing: a chord pillowed on a
  hundred-and-fifty-block grid took **7.5 seconds**, and takes **57 ms**.
  Laying that grid out in the kernel went from 9 seconds to 44 ms.

  - **Walking the map was the whole of it.** This map answers "which cell
    is this dart in?" by walking the dart's orbit, and its own iterators
    ask that **once per dart** — so listing the nodes walked every node's
    orbit once for each dart of it. The kernel goes up the darts once now
    and marks each orbit off as it walks it, which is one walk per cell;
    and it does so inside a single transaction, because a single β lookup
    in this map is a transaction of its own and that, rather than the
    walking, was most of the cost. Naming the cells of a model went from
    27 ms to 2.9.
  - **Finding the face of a block at four given corners** read every face
    in the map. A pillow does that a few hundred times — once per wall
    between two layers it has laid — so it is read from the one block now.
  - **Laying a block and gluing a face each named the cells of the whole
    map** afterwards, to catch whatever the operation left unnamed. A block
    laid can only have left its own cells unnamed, and a face sewn its own
    face, edges and nodes; so each looks only there. The names come out in
    the same order either way, which matters: a name is what a script says,
    and renumbering would make every script written before mean something
    else. There is a test with the names in it.
  - Finding a cell **by name** walked the whole map, and the walks were
    inside loops: once per quadrangle to ask which groups its block is in
    and whether it is a patch, once per node a cut makes to put it back on
    the geometry. A face of a block now carries the volume it belongs to,
    which the caller already had in hand, and a name is looked up from a
    hint — where that name was last seen — checked against the cell's own
    tag, falling back to the walk.
  - The **geometry's bounding box** was worked out again after every edit,
    walking every point of the model to find a number that cannot have
    changed. It is worked out once per geometry now.

- American spelling throughout — `color`, `center`, `neighbor`, `behavior`,
  `gray` — in the code, the interface, the documentation and the keys a
  script reads. **A script that reads `face.centre` must now read
  `face.center`.**

- **Groups of blocks.** A group is a part of the model you have named: a set
  of blocks, and with them everything they are made of — a face, an edge or
  a node is in a group when a block it bounds is. A block can be in several
  at once, and sixty-four groups is what a session holds.

- A **Groups** band in the display drawer has a row each: show it, rename it
  in place, put the selected blocks in or take them out, and forget it. The
  last row is the blocks in no group, which is how the unnamed part of a
  model is hidden.

- A group marked **written** becomes a variable of the mesh: one cell array
  per group, named after it, holding 1 for the cells of its blocks. One
  array per group rather than one number per cell, because a cell can be in
  several and a column of numbers could only name one.

- A fourth **coloring**, `group`, for nodes, edges, faces and blocks alike —
  and the colorings are a list now rather than a row of boxes, since four
  of them do not fit across the drawer.

- Membership lives on the block itself, one bit each, so the model carries
  it: cutting a block in two leaves both halves in whatever it was in, and
  welding two gives the result both their groups. Nothing recomputes it and
  nothing can go stale.

- **The local server says how long its answers may be kept**: never for the
  page, for ever for the bundle under `assets/`, whose name carries a hash
  of what is in it. A reply with no freshness on it is one a browser may
  guess about, and guessing wrong here means rebuilding and seeing the
  application you had before.

- A cell is drawn when **any** block it bounds is drawn, so hiding a group
  leaves the blocks beside it whole — a shared edge stays because the block
  still on screen still needs it.

- `gecko.group`, `gecko.ungroup`, `gecko.rename_group`, `gecko.drop_group`
  and the `gecko.groups()` read, so a session's groups are in its script and
  replay with it.

## 0.1.3

Three things from a session with it, and one of them took the measuring.

- **A session no longer bleeds classification.** A node an operation makes
  among nodes that are on the model is now put on the model too, when it is
  near enough — the same question `classify` asks, asked at the moment the
  node appears. Before, a node made where there was nothing to inherit
  landed on the geometry claiming nothing, every edge through it was
  cleared, and anything cut out of *those* inherited nothing in turn.
  Measured on one session: twenty of seventy-two nodes sat on the model
  claiming nothing and a fifth of the edges had been cleared because of
  them; the same session now ends with none and with thirty more edges
  classified.
- The reach it is judged by is the one the **last `classify` was given**,
  not a number in the kernel: somebody working at five percent means five
  percent.
- And the limit, which is the other half of it: a block somebody has just
  **made** is never pinned behind their back, however exactly it sits on
  the geometry. Dropping a cube on a model is not a statement that the cube
  follows it.
- **An edge keeps what nothing contradicts.** It used to be cleared the
  moment either end stopped being classified — so a pillow, which rightly
  lets go of the four nodes it draws into the material, wiped every edge
  that touched one of them though none had moved. Now the end that is still
  classified has to disagree before the edge gives anything up, and an edge
  with nothing at either end — the inside of the model — still goes.
  Nothing is handed to an edge from one end alone. Faces follow the same
  rule, one dimension up.
- **The handles can be hidden**, like edges, faces and blocks — and hidden,
  they are out of the pointer's way as well: a handle you cannot see but
  can still grab moves the model with nothing on screen to say what you took
  hold of.
- The mesh's controls sit directly in their band: the **skin** fold inside
  it is gone. A mesh has no groups to tell apart, so the fold was a step to
  open before reaching three controls.

## 0.1.2

Smoothing, a session you can replay, and a handful of things from using it.

- **`R` smooths the blocking**: every node towards the middle of its
  neighbors, as far as its classification allows. A node on a curve slides
  along the curve, one on a surface over the surface, one on a geometric
  corner stays, and so does one on the outside of the blocking that is
  classified on nothing — it has no surface to be kept on, and moving it
  would pull the blocking off the model. How many passes and how far each
  one goes are two sliders under *Operations*.
- **Smart**, in the sense the word has in the literature as well as in the
  slider: a move is taken only if it does not make the worst corner of the
  cells round that node any worse, measured by the scaled Jacobian. A plain
  Laplacian on a concave boundary turns cells inside out; this does not. On
  a blocking that is already as good as it gets it does nothing, and says
  so.
- **Dragging a node still moves only that node** (and whatever was picked
  with it). Smoothing outwards from a drag, ring by ring, was built for this
  release and taken out again before it: what you want of a drag is the node
  under the pointer, and a neighborhood rearranging itself around it is a
  surprise rather than a help.
- A **frozen** node is drawn as a **cube** rather than a ball, in whatever
  color the coloring gives it. It was gray of its own until now, which hid
  the two things the coloring is for — which node it is, and what it
  follows. Being out of play is a thing about the cell, so it is said with
  the shape. The color panel has one fewer swatch for it.
- **Open takes a `.lua`**, and replays it from an empty session: blocks,
  geometry and mesh go first, because a script describes a session from
  nothing and run on top of a model it would describe something else. The
  console opens, since that is where a script talks. One step of undo takes
  the reset and the whole replay back together. `gecko.reset()` is the same
  thing from a script. Dropping a `.lua` on the window works too — and
  dropping the `.msh` beside it is how a script that opens a geometry by
  name finds it.
- **`E` takes the mesh away again.** Before, the only thing that got rid of
  a mesh was editing the blocking, so a mesh was something you could put on
  screen and not take off. The **show** box in the display panel is still
  the other thing: that one hides it and keeps it.
- **`⇧Esc` drops the last thing you picked** and leaves the rest. `Esc`
  clears the whole selection, which is a lot to pay for one wrong click in a
  selection that took a while to build. It knows which of the selections
  your last click went to, so mixing nodes, faces, edges and geometric
  entities does not confuse it.
- **The classification colors are told apart.** They were three violets of
  one hue and a corner looked like a curve: measured in OKLab, the nearest
  pair was 11 units in the dark theme and 6 in the light. They are a ramp
  now — pink, magenta, violet, the lightness falling and the hue turning the
  same way — at 22 and 20, and each stays clear of the color an
  unclassified cell wears, which the old deep violet was 7 from. The
  measurement is a test, so they cannot be quietly harmonized back together.
- **How big the blocking is drawn is a setting**: *handles* and *edges*
  under *Drawing*, in pixels on the screen. The wireframe is a ribbon rather
  than a GL line to make the second of those possible at all — a GL line is
  one pixel wide whatever anybody asks for. Measured on a blocking of 1500
  edges, the ribbon costs about 2% more to rebuild and 1.5% more per frame
  than the line it replaces at the default width, and 10% more per frame at
  the widest setting the panel offers.
- **Nodes, edges and faces start colored by their classification.** Putting
  the blocking onto the model is what a session is for, so what each cell is
  attached to is the thing worth seeing first. Blocks keep their own
  coloring, being classified on nothing.
- **A bounding box hugs the model**: 2% of each half-side rather than 10%,
  in the kernel's default as well as in the drawer, because pulling its
  faces onto the surfaces nearby is the first thing anybody does with a box.
- **"follows" is gone** — this codebase's word for a cell's classification,
  which meant nothing to anybody else. The drawer says `class`, the fold
  line says `classification`, and the help card and the guide say "what a
  cell is classified on".
- **Fixed**: the blocking was drawn an origin-shift away from the model
  after an edit that took a lot of it out — a removed sheet, say. Everything
  in the scene is sent rebased on one origin so that f32 coordinates stay
  small, and the blocking's own view was choosing an origin of its own, over
  the blocking alone: a smaller world than the one the session settles over,
  and so one that walks past its own threshold first. The mesh and the
  geometry never heard about the new center, so they stayed where they were
  and the block structure jumped. The view now takes the origin it is given.
  The page also fetches the geometry and the mesh again when the origin does
  move, which it had no reason to do before: neither buffer had changed, only
  the middle of the scene they are drawn around.
- **Fixed**: `gecko.move_node` dropped its `smooth` option without a word,
  so a script — and the session's own replayed history — got the plain move
  where a drag had rippled. The reference had documented the option all
  along.
- **Fixed**: a table returned to the console printed only eight of its
  fields, in hash order, so `gecko.stats()` hid `blocks` behind an ellipsis
  as soon as `patches` joined the table. Twenty-four fields print now, list
  entries in index order and named ones in name order, so adding a field no
  longer moves the others.

## 0.1.1

A readable help card, and a window that says which gecko it is.

- The card of shortcuts **fits the window**. It had grown past the bottom of
  the screen — at 1280×800 it wanted 1087 pixels and had 670 — because one
  group had reached twenty shortcuts. The keys that act on the geometry and
  the ones about meshing are groups of their own now, and the card lays them
  out in columns the browser balances rather than in a grid that aligns its
  rows. Measured at three ordinary window sizes: nothing to scroll at any of
  them.
- The **name and version** are on the card's title and at the left of the
  readout along the bottom, taken from the kernel itself — the same number a
  release is tagged with.

## 0.1.0

The first release. A blocking toolkit that runs in a browser tab, scripted in
Lua, with a kernel on a 3-dimensional combinatorial map.

### The application

- **One page, carrying everything.** The kernel compiled to wasm and a Lua
  5.4 interpreter beside it, so the mouse and a script drive the same session
  with nothing in between — and a static host is all it needs.
- **A script console**, with the session's own history in it: every
  interactive operation writes the Lua line that would repeat it, and the
  whole session saves as a script that runs.
- `gecko` on this machine: serves the page, opens it, and gives a script real
  files to read and write. `gecko run script.lua` runs one with no browser.

### Blocks

- Blocks made, glued, removed and extruded; **sheets** cut and removed;
  **chords** removed, and wrapped in an **o-grid** along their whole length.
- Gluing welds each pair of corners **at the point between them**, with
  classification overriding it: a frozen corner does not move, and a welded
  corner lands on the more constrained of the two entities — the curve where
  two surfaces meet, rather than either of them.

### Blocking a surface first

- A **quadrangle laid on a geometric surface**: pick it, press `Q`, and the
  four corners the boundary turns a right angle at become a face already
  classified — corners on corners, face on the surface, each side on the
  curves between two chosen corners.
- A side that runs along several curves is one entity, a **composite**, so a
  node slides along the whole of it and the mesher follows it.
- Those faces are cut, removed and welded like anything else, and a whole
  connected sheet of them is **extruded into blocks** in one go — either
  way, since a sheet has no inside — with the blocks glued to each other
  along the faces the shared edges were raised into.
- **Pillowing** a patch of faces, which draws the picked blocks in and lays a
  layer into the space, leaving the model's surface where it was.
- Five steps of **undo**, and the depth is a setting.

### Geometry and meshing

- A gmsh surface mesh as the geometry, with corners, curves and surfaces
  recovered from it, and a bounding box built round the whole model or round
  the surfaces you choose.
- **Classification** by proximity for nodes and by inference for edges and
  faces, projection onto whatever a cell is pinned to, and nodes frozen
  against being moved at all.
- **Transfinite meshing** of every block — Coons patches, then Gordon volumes,
  each projected before the level above reads it — with the segment count a
  property of the sheet, and export as a VTK legacy file.

### Files

- In a terminal, a name is a name. In a page **drop the file on the window**
  or open it with the toolbar, and a script opens it by name from then on: a
  browser cannot be given a path, so the file goes the other way.
- `gecko.files()` says what can be opened by name wherever the script runs.

### The interface

- Four views at once (3D, X, Y, Z), a lasso over the node handles, drag
  several nodes together, and every operation on the keyboard as well as in
  the toolbar.
- Colors, shrink, visibility and the geometry's groups all adjustable and
  remembered; a picture saved at the size you ask for.
