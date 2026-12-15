# Blocking a fluid domain by advancing front

A design note, written before the code and meant to be argued with. It
brings into gecko the algorithm of Claire Roche's thesis — *Hexahedral
curved block-structured mesh generation for atmospheric re-entry*
(Université Paris-Saclay, 2024) — and of the paper that follows it,
*Automatic curved block structure and hexahedral mesh generation for
hypersonic CFD* (C. Roche, J. Breil, S. Calderan, T. Hocquellet,
F. Ledoux, CMAME 461, 2026). Its reference implementation is the `aero`
module of [GMDS](https://github.com/LIHPC-Computational-Geometry/gmds),
which is what this note was written from.

## What it does

Given a vehicle, the quadrangles of its block structure, and the far-field
surface round it, it fills the fluid between them with hexahedral blocks,
**layer by layer**, from the vehicle outwards:

1. two distances over the domain — from the vehicle, `d_int`, and from
   the far field, `d_out` — and the field that runs from 0 on the one to
   1 on the other:

   ```text
   φ = d_int / (d_int + d_out)
   ```

1. a direction to extrude along: the gradient of φ, or of `d_int` near the
   vehicle;

1. a layer at a time: every node of the front follows the direction until
   it reaches the layer's level, and the blocks of the layer are laid
   between the front and where its nodes went. The first layer stops at a
   distance `δ` from the vehicle, the thickness of the boundary layer; the
   others at even steps of φ up to 1, the far field;

1. where the front folds — a corner, an end, a reversal — patterns that
   insert or merge blocks, so that the blocks stay square as the front
   grows from the vehicle's shape to the far field's;

1. the blocks smoothed, curved onto the vehicle, and meshed with the cells
   graded towards the wall.

## What gecko does differently

**The fields live on a grid, not on a tetrahedral mesh.** gecko has no
volume mesh of the fluid, and making one is a mesher of its own. A uniform
grid over the far field's box carries the three fields, read anywhere by
trilinear interpolation:

- **the distances are exact at the grid's nodes**, by closest-point
  queries against the surfaces' triangles through a bounding-volume
  hierarchy — the faceted geometry has none, and projecting by looking at
  every triangle is fine for a block's nodes and hopeless for a million
  points. For one vehicle, the segment from a point to its nearest point
  on it never crosses it, so `d_int` is the distance through the fluid
  exactly; `d_out` can differ from it in the vehicle's shadow, which bends
  the field a little and changes nothing else;
- **the grid is where the direction is smoothed.** The gradient of an
  exact distance jumps across the medial axis — in a concave region,
  where the streamlines matter most. GMDS gets its smoothing from a
  least-squares gradient on tetrahedra; here a few steps of diffusion on
  the vector field do the same, and say how much;
- **the first layer does without it.** `δ` is thin, and that close to the
  wall the direction to the nearest point of the vehicle — its normal — is
  the best there is.

**The vehicle's quadrangles are whatever the blocking has on it**: the
faces of a patch laid on the vehicle, or the faces of blocks already
there that lie on it. **The far field is a surface of the loaded
geometry**, named by its tags, as the vehicle is.

## The plan

1. **The fields** — *done.* The grid, the exact distances, φ, its gradient and its
   smoothing, and streamlines by fourth-order Runge–Kutta to a level of φ.
   Written for ParaView by `gecko.export_fields`; not drawn in the page
   yet. Tested on a sphere inside a sphere, where φ is known:
   `(r − a) / (b − a)`.

   Within a cell of the wall the grid says little. A cell with corners
   inside the vehicle reads φ off the others only, so φ can dip as a
   streamline crosses into the next cell: `follow` and `reach` go on
   through two half-cell steps that do not climb before giving up. And
   where every corner of a cell is inside — a node of a thin first layer
   in a concave corner — nothing can be read: the node goes on straight,
   as it came up from the node under it, until the field takes it
   (`Fields::follow_on`). Without either, a fine front round a box on a
   plate was refused, one node having nowhere to go.

1. **Layers without patterns** — *done*, as `gecko.aero_block`. One block per face of the front, the
   layers at their levels, the last one on the far field and classified on
   it, then smoothing. A convex vehicle — a sphere, a capsule — is blocked
   end to end.

1. **The front classified, and the edge patterns** — *done for loops.*
   Each edge of the front is named by the angle between the normals of
   its two faces, oriented the way its nodes go: corner in \[45°, 135°)
   where the fold is convex, end there where it is concave, reversal from
   135°, side otherwise. An edge gets its pattern only on a closed **loop**
   of edges of its kind — a node of it with exactly two folded edges, both
   of the kind — of more than four edges, and, for an end, four faces round
   each node; a path that stops at a node where folds meet waits for the
   node patterns. On a loop:

   - a **corner** splits each node in three — one out along the faces on
     each side, one between — and lays a block on each edge, standing on
     it: the front grows by two rows;
   - an **end** lays one block on the two faces at each edge, and the
     nodes beside the loop go where the loop's own nodes were going: the
     front loses two rows;
   - a **reversal** splits each node in five and lays two blocks on each
     edge, round the fold: four rows.

   As in GMDS, only the second layer has patterns, and only when it is not
   the last. Every node a pattern adds is put on the layer's level along a
   straight line of its own (`Fields::reach`), not along the field.

1. **The node patterns** — *done where three folds of one kind meet, and
   where corners and ends meet — two and one, one and two, two and two,
   three and three — and where a reversal meets two corners or two ends:
   all of GMDS's.*
   The folded edges are taken a connected set at a time, and a set is
   laid when every node of it is on two of its edges — a path — or on
   three, all its edges are of one kind, and the front is plain round
   each node: as many sides round it as folded edges through it, one
   face a side where three meet. Then:

   - where three **corners** meet — a box's corner seen from outside —
     the node is split in seven: one out along each of its three sides,
     one between each two, and one between all three, the apex; a block
     stands on each edge as on a loop, and one more fills the corner
     between the three edges' blocks. The front gains three faces there;

   - where three **ends** meet — a box's corner seen from inside — its
     three faces and the node where that node goes make one block, and the
     nodes next to it on the paths, with the nodes beside them, go there
     too: the paths' blocks then meet it face to face. A path of ends
     needs three edges at least between two such nodes.

   - where **two corners meet an end** — the top and the bottom of the
     inside edge of an L — as GMDS's `PatternNode2Corner1End`: the end's
     two faces each alone on its side, and the far node of each corner
     edge on a path of corners. The end is laid as on a path, its node
     going out between the two corners rather than along the field,
     which at the inside of a fold runs up its middle. The two corner
     edges get no block of their own: one block stands on the end's,
     from the node, the two corners' far nodes and the end's node, up to
     a node over the node, one over each far node and their shared
     diagonal over the end's node — a prism of its bottom. Each corner
     path then starts at its far node, which takes the end's node for its
     side along the end and the shared diagonal for its own.

   - where **a corner meets two ends** — the foot of a box's upright edge
     on a plate — as GMDS's `PatternNode1Corner2End`: the corner's two
     faces each alone on its side, between it and an end; three faces on
     the plate between the two ends; and the corner's far node on a path
     of corners. One block stands on the middle of the three, from the
     node and the face's other three corners, up to the corner's far node
     and where those three go: the corner edge is one of its edges, and
     gets no block of its own. Each end's block takes, over the node, not
     where the node goes — nowhere — but where the node beside it on the
     plate goes: a corner of the foot's block. The corner path above then
     starts at the far node, its side along each wall and its diagonal
     those same three nodes. Nothing rises from the node: its five faces
     are eaten, two by each end and the middle one by the foot's block.

   - where **two corners meet two ends**, in turn round the node — two
     bars crossing, one on the other, at the corners of the square they
     touch on — as GMDS's `PatternNode2Corner2End`: four sides round the
     node of one face and two in turn, each corner's two faces one on each
     size of side, each end's too, and each corner's far node on a path of
     corners. A block stands on each corner's face on a side of two; the
     two share the face from the node over to where it goes, between the
     corners' far nodes, and the corner edges get no block of their own.
     Each end's block takes over the node where its face with no corner
     has its node beside the node going, as at a foot. Each corner path
     starts at its far node: its side along its own face of two where the
     node goes, along its face alone where the other block's node beside
     the node goes, its diagonal where that block's node across goes.

   - where **three corners meet three ends**, in turn round the node — a
     tower standing in the inside corner of an L — as GMDS's
     `PatternNode3Corner3End`: six faces, one between each two edges, and
     each corner's far node on a path of corners. One block fills the
     corner between the three corner edges: the node, their far nodes,
     where the node goes, and over each end a node of its own, out between
     the two corners either side of it and where the node goes. The
     corner edges get no block of their own; each end's block takes its
     node over the node; each corner path starts at its far node, its
     sides the nodes over the ends either side of it, its diagonal where
     the node goes.

   - where **two corners meet a reversal** — the top of a sharp edge — as
     GMDS's `PatternNode2Corner1Reversal`: three faces, each alone on its
     side, and the reversal's far node on a path of reversals. The node is
     split as along both folds: a node out along each side, the reversal's
     middle and its nodes between, each corner's diagonal; and the two
     blocks closing the tip, one over each of the reversal's faces, share
     the face from the node out to its middle and to an apex over the
     corners' face, each with one more node over its own face. The corner
     and reversal patterns on its edges then meet those blocks face to
     face.

   - where **two ends meet a reversal** — the root of a sharp edge on a
     body — as GMDS's `PatternNode2End1Reversal`: the reversal's two faces
     each alone on its side, four faces of the body on the other, and the
     reversal's far node on a path of reversals. Beyond each end's face on
     the body lies one more, the two meeting at a node beside the node; a
     block stands on each, the two sharing the face from the reversal's
     far node down to the node and out to that node beside it. The
     reversal edge gets no blocks of its own; each end's block takes over
     the node where its face's node beside the node goes, as at a foot;
     and the reversal path starts at its far node, its sides, its nodes
     between and its middle where the nodes of the two blocks' bodies go.

   Gecko's reversal pattern finds a node's other side by the edge's other
   face, not as the side that is not the first: at a tip there are three.
   A set is laid when its only nodes of mixed kind are such; any other mix
   is left alone, and laid a block a face.

   The patterns' nodes go out along straight lines a layer thick, which
   cross on a layer thick for the vehicle's folds. If the second layer
   then has a block twisted — its corners turning both ways — or a layer
   on it cannot be laid, `aero_block` goes back to before the second
   layer and lays the layers again without patterns, and says so.

1. **The mesh** — *grading done.* An edge can carry a grading: from which
   end, and how long the first cell there is, along the chord; the cells
   grow by the one ratio that fills it. The mesher spaces the edge's
   points so, and inside a face or a block each way's share is blended
   from the edges that way — bilinearly from the two sides of a face, the
   four edges of a block — rather than taken even: over a curved wall an
   even share puts the first row of points a tenth of the bow off it, and
   the first cell, a thousandth thick, inside out. A blocking with no
   graded edge is meshed exactly as before.

   An edge's first cell is either a length, or **continued**: as long as
   the last cells of the graded edges ending where it starts, on average.
   It is worked out when the mesh is made, down the line, because how many
   cells each edge has is only known then. An edge that continues nothing
   — or a loop of edges each continuing the next — is spaced evenly.
   `aero_block` with `wall` grades the first layer's edges off the vehicle
   from a first cell that long, and every later layer's edges up from the
   one below as continued: one progression from the wall to the far field,
   whatever each layer is cut into — unless the cell gone on from is
   longer than the edge's cells all the same: then they are, rather than
   shrinking outwards. `segments` counts each layer's cells, and `wall` as
   a list sets each layer's first. The edges a pattern adds between its
   own nodes are not graded.

   The blocks all keep a high degree: no degree is chosen per block. The
   mesh is written with gecko's VTK writers, not CGNS: no HDF5 to depend
   on, and the page writes it as well.

1. **Curved layers** — *done.* At a degree above 1 a cell on nothing is
   by default its chord, the Coons patch of its edges, the volume of its
   faces: a layer's top would be its corners joined, however the vehicle
   under it bulges. So `aero_block` gives each layer's top a shape, kept
   as a difference from that default (`shaped`), cubic, and raised or
   lowered to whatever degree the blocks are built at — nothing at
   degree 1.

   Each node a layer adds is over one node of the layer under it: the
   other end of its edge up. An edge or face of a layer's top whose
   corners are all over the corners of an edge or face under it is that
   cell **carried up**: points of the cell under it on a grid of its
   parameters, each moved as its corners were — the first layer's out to
   `first` from the vehicle, by the blend of its corners' moves and then
   onto that distance; a later one's along the field to the layer's level
   — and the cell's inside fitted to them, its boundary kept
   (`Spline::fit_interior`). Edges first, then faces on them. The
   vehicle's own cells are taken right after the first layer is laid,
   before anything is on the far field, each its default fitted to points
   of it projected onto the vehicle: what the curved blocks make of them,
   near enough, for a fraction of the cost of building them.

   Round a fold the field fans out, and a pattern's nodes are put along
   straight lines of their own, not along it: a corner carried up lands
   far from its node. Where one lands further than a tenth of the cell's
   size, the cell under it is moved by its corners' moves instead — its
   bend kept, where its corners went.

   The edges going up, from the second layer, follow the field: from the
   node under, `Fields::follow` in 24 steps of `phi` to the level of the
   node over, resampled at even steps of length — what their cells are
   graded along — and moved, the more the further along, by as far as
   that misses the node over (the last layer's, put onto the far field).
   The first layer's go square off the vehicle and stay straight, and so
   does an edge that misses its node by more than a tenth of its length:
   a pattern's. The cells over nothing, which a pattern inserted, stay
   as they are: their default put onto the layer's level of `phi` along
   the field was tried, and turned cells next to them inside out on the
   L-shaped slab.

1. **Planes of symmetry** — *done, up to three at right angles.* Each
   surface named is checked flat, and those in one plane taken together
   (`symmetry_planes`); the field is computed on the vehicle and the far
   field with their images under every subset of the planes' mirrors —
   two, four or eight copies, turned over when the number of mirrors is
   odd. The rest is as for one plane, below: the topology walk that puts
   a node on a plane finds, under a corner of the vehicle on two planes,
   the curve they share.

   One plane first: the plane's surfaces,
   checked to be in one plane, are a mirror: the field is computed on the
   vehicle and the far field each with its mirror image, so it is the
   whole model's and its direction is along the plane on it. The front
   stops at the plane, on the vehicle's curves there. After the layers,
   each node over the plane is put on it from the node under it, by the
   model's topology: under a curve or corner of both the vehicle and the
   plane, the lowest entity containing it that is of the plane and not of
   the vehicle — the plane's surface beside a curve, its seam from a
   corner; under one of the plane, the same; on the last layer, where
   that meets the far field (`Model::destination`). The classification is
   then settled before the layers are curved, the curving keeping a shape
   for what an edge is on.

Nothing in it needs polyhedra or T-junctions: every pattern lays
conforming hexahedra, so this and [the polyhedral work](polyhedral.md)
do not wait for each other.
