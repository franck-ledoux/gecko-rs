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
is let go.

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

- The faces and the insides of the mesh are still the transfinite
  interpolation of their edges, projected: the patches and the volumes are
  drawn, checked and written out, not meshed from.
- Two blocks meet along a face, but not smoothly across it: continuity of
  the tangent between blocks is for later.
