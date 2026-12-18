# Curved blocks

A block of degree 1 is the trilinear volume of its eight corners: straight
edges, flat-ish faces, and a mesh that follows the geometry only because
its nodes are projected onto it. A block of a **higher degree** is a NURBS
volume — its edges NURBS curves that follow what they are classified on,
its faces NURBS patches, its inside the volume those six faces bound.

Every block has the same degree. **degree** under Operations in the
settings panel sets it, from 1 to 8, and so does `gecko.set_degree(p)`; it
is one step of undo, and the mesh is dropped, being of the blocks it was
made from.

![A cylinder's blocks from above at degree 1: straight edges, the wall a square of chords.](img/mesh-cylinder-blocks-top.png){ width="49%" } ![The same blocks at degree 3: the outer edges follow the circle.](img/curved-cylinder-blocks-top.png){ width="49%" }

*The same five blocks round a cylinder, from above, at degree 1 and at degree 3.*

![The mesh of the curved blocks from above: every cell along the wall follows it.](img/curved-cylinder-mesh-top.png)

## Edges

An edge on nothing is its chord, raised to the degree — straight still, but
of the same kind as the rest. An edge on a curve of the geometry follows
that curve:

- on an **exact** geometry (a `.gcad`), and at a degree at least the
  curve's own, it is the piece of the curve between its two ends, exactly —
  a rim of a cylinder at degree 2 is the circular arc it is, to rounding.
  Across the seam of a closed curve the two pieces either side are joined;
- otherwise it is a fit: as close to the curve as a curve of that degree
  can be, through the edge's two ends, leaving along the curve's own
  tangents.

An edge on a surface follows the surface along the plane through its two
ends that holds the surface's normals there: a great circle on a sphere.

All the edges of a sheet share one knot vector — what a NURBS volume needs
to be one along a direction — and a mesh's nodes along a curved edge are
spaced evenly by length along it, not by its parameter.

## Faces and blocks

A face is the **Coons patch** of its four edges, exact for rational ones: a
face between two arcs of a cylinder's rims and two of its straight lines is
the piece of the cylinder they bound. A face on a surface has its inside fitted onto the surface, its
edges left where they are.

A block is the transfinite volume of its six faces. Two blocks glued along
a face share that face's control points exactly, so the two volumes meet
along it without a gap.

On screen, a curved edge is drawn as its curve and a curved face as a grid
of points of its patch; a click finds them where they are drawn. While a
node is being dragged, what it is a corner of is drawn straight until it
is let go. The mesh is laid in the curved cells too: its points along an
edge on its curve, inside a face on its patch, inside a block in its
volume.

## A cell made something else

A cell on nothing has a default shape — an edge its chord, a face the
Coons patch of its edges, a block the volume of its faces — and can be
made something else: by a cut, a pillow, a smoothing, or a hand on a
control point. What is kept is the **difference** from the default,
with where the cell's corners were when it was taken. When the corners
move, the difference is turned and scaled by the rotation and scale that
best carry them from there to where they are, so a bent edge whose corner
is dragged keeps its bend, turned and stretched with its chord. A cell
only moved keeps its difference as it was. A smoothing, which moves
nodes a lot, never leaves a cell with a bend made for another place: an
edge turned square to how it was bent does not bulge sideways into a
loop. A
cell on the geometry is the geometry's, and putting a cell on it forgets
what it was made; an edge on a surface is the exception, since the
surface does not decide which curve on it the edge is, and it keeps a
curve on the surface it was given.

A difference is kept at the degree it was made at. Going up a degree it
is raised exactly; going down, the nearest one of the lower degree is
used — and going back up gives back what there was.

## Cuts and pillows

A **cut** puts its nodes at the same parameter of every edge of the
sheet, which makes the cut an iso-surface of every block it crosses: each
half is exactly the part of the block it covers, and the face between them
is the block's iso-surface. A block cut stays where it was. A cut of a
sheet of loose faces is the same one dimension down.

A **pillow** pulls each node of the pillow surface into the blocks behind
it, a third of the way along their parameters from each pillowed face —
so the layer's inner side is an iso-surface of those blocks, and each of
them keeps exactly the part of itself it still covers: an o-grid's core is
the middle of the block it was made in. The blocks of the layer itself
are not boxes of the old blocks' parameters; they are fitted to the old
shape, by least squares on their insides.

Exact means to rounding for a block of polynomials. Beside a circle's arc
a block is rational, and the faces of its pieces are laid over their
sides at the sides' own parameters, which a rational piece does not keep:
there the pieces lie on the old block's iso-surfaces to within about
1e-4, not to the bit.

## Smoothing

`R` smooths a curved blocking in two stages. First the nodes, as at
degree 1. Then the **control nets**: every block's lattice of control
points is a small hexahedral mesh, two blocks glued along a face share
that face's points, and the nets together are one mesh, smoothed as the
blocking is — towards cubes, with the same floor under every cell's worst
corner. Its nodes are the corners of the blocking and the control points
inside its free cells, all moving together; the boundary that follows
nothing is held, and what is on the geometry stays on it.

## Control nets

In the display drawer, under **Control nets**: the control polygon of every
edge, the control net of every face, the control lattice of every block,
each in its own color. With a net drawn, the control points inside the
cells on nothing are white handles: drag one and let go, and the cell is
reshaped — one step of undo, `gecko.move_control` in the script. A
handle inside the model is taken through it: a net is drawn to be seen
through.

`gecko.move_control("face", 12, {1, 2}, {x, y, z})` does the same from a
script: a cell, `"edge"`, `"face"` or `"block"`, its name, the control
point's place in its net counted from nought, and where it goes. One on
the boundary of the cell is refused — it belongs to the cells round it —
and so is one of a cell on the geometry.

## Is it sound

A curved block can fold through itself where a straight one would not — a
face curved far enough in, towards the opposite one, crosses it. **Check the curved blocks**, in the mesh's section of the drawer,
samples every block's Jacobian and says the worst scaled Jacobian found
and how many blocks are inverted. Asked for rather than kept up to date:
the sampling grows as the cube of the degree.

`gecko.curved_quality()` gives the same, per block: the smallest
Jacobian, the smallest scaled Jacobian sampled, and the worst scaled
Jacobian of the cells of its control net, a coarser but cheaper sign of
the same thing.

## Writing it out

`gecko.export_curved_vtk("blocks.vtk")` writes every block as one **VTK
Lagrange hexahedron** of the blocking's degree, its nodes the block's
volume at evenly spaced parameters: a legacy VTK file of version 5.1 — of
an older version, VTK would number the nodes of two edges of each cell the
way it did before 9.0. Checked with VTK 9.6.2: the nodes of a face on a
cylinder are on it to 2e-5, and what VTK interpolates between them is within 1e-4
of it at degree 3.

The solver's mesh is still `gecko.export_vtk`: the blocks are the
description, this is a picture of it.

## What it does not do yet

- Two blocks meet along a face, but not smoothly across it: continuity of
  the tangent between blocks is for later.
