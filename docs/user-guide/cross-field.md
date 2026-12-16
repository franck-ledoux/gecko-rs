# The cross field: how, and why

[Blocking a surface along its cross field](faces.md#blocking-a-surface-along-its-cross-field)
says what it does. This page says how, which choices gecko makes along the
way, why, and where they come from. One aim runs through them: **the
blocks depend on the shape, not on the triangles it was given as.** The
same surface, triangulated coarsely or finely, should be cut into the same
quadrangles.

## The four steps

The pipeline is GMDS's, after Kowalski, Ledoux and Frey \[1\]:

1. **A cross field** on the triangles: four directions at right angles at
   each node, along the boundary, and turning as little as they can inside.
1. **Its singularities**: the triangles the field turns a quarter of a turn
   round — three quadrangles meet there, or five.
1. **Lines of the field** (separatrices) from each singularity and from
   each corner that sends one, followed until they reach the boundary or
   another singularity.
1. **The regions** the lines and the boundary cut the surface into, each
   of which should have four corners: the faces.

The survey of Bommes et al. [2] places this family of methods among the
others for quadrangular meshing; Vaxman et al. [3] survey the fields
themselves.

## A cross as one number

A cross has no first arm: θ, θ + 90°, θ + 180° and θ + 270° are the same
cross. Raised to the fourth power, all four give one complex number,
`u = e^{4iθ}`, and a field of crosses is a field of such numbers, with no
arm to choose anywhere — the representation of Ray et al. [4] and Knöppel
et al. [5]. Everything that places a point is computed with these numbers,
multiplied and square-rooted; angles are measured only to choose, never to
place.

On a curved surface each node has its own tangent plane, and a cross is
carried from one node to the next turned by the angle between their planes
along the edge — the discrete connection of [5].

## The smoothest field, made unit

Fixed along the boundary, the field inside is the one that changes least
from node to node: a Laplace solve with cotangent weights, as GMDS does
[1]. Alone, it puts all four singularities of a disk on top of each other
in the middle, where the field vanishes. So it is then pulled towards a
field of length one everywhere, by the Merriman–Bence–Osher scheme \[6\]:
diffuse a short time τ, make every cross unit again, and repeat. That is
how Viertel and Osting compute cross fields [7]; it approximates the
Ginzburg–Landau problem of Beaufort et al. [8], whose small length ε plays
the part of √τ.

**Our choice: τ is a length of the shape.** τ is a time, so √τ is a
length: how far the field is smoothed before it is pulled back to unit
length — how close two singularities can sit, how near the boundary one
can be. gecko used to take it from the triangles, twice their mean side.
Cut the triangles finer and τ shrank with them, and the field changed: on
the flat end of a hull, the same lens 600 units across, the field had four
singularities on its coarse triangles and eight on finer ones.

| Mean side of a triangle | √τ, from the triangles | Singularities (three / five) | √τ, from the shape | Singularities (three / five) |
| ----------------------: | ---------------------: | ---------------------------: | -----------------: | ---------------------------: |
|                    15.4 |                   30.9 |                        4 / 0 |                 30 |                        4 / 0 |
|                     7.7 |                   15.4 |                        6 / 2 |                 30 |                        4 / 0 |
|                     5.9 |                   11.8 |                        6 / 2 |                 30 |                        4 / 0 |
|                     3.0 |                    5.9 |                        6 / 2 |                 30 |                        4 / 0 |

*The same surface on four triangulations, its tips still taken for flat
(see below). With √τ fixed at 30, the field has the same singularities on
all four.*

So √τ is now 7% of the surface's own length, the square root of its area,
and twice the mean side of a triangle only where the triangles are
coarser than that: the field cannot be smoother than its triangles can
show. The 7% was chosen over 0 (from the triangles alone), 3, 5 and 9% on the surfaces of the hull and
of an aircraft: the one that loses no surface and blocks every
triangulation of the hull.

## How many singularities

The count is not the field's to choose. A cross field along a boundary
obeys a Poincaré–Hopf theorem \[4\]: with the indices of the corners of the
boundary [9, 10], counting each singularity of three as one and each of
five as minus one,

```
threes − fives = 4 χ − Σ over the corners (2 − n)
```

where χ is the Euler characteristic of the surface — one for a disk — and
n the number of quadrangles a corner holds: its angle over 90°, rounded,
at least one. A disk with no corner has four singularities of three; a
square, none; a lens with two sharp tips, two.

**Our choice: check the count, and cut finer if it is short.** The field
is solved, its singularities summed, and the sum compared with the
formula. Too few means the triangles were too coarse for the field to turn
as the shape asks — a singularity lost between them. The field is then
solved again on the same triangles each cut in four, twice at most, and
the finer field taken if it has the count. The nose of the hull, a dome on
an ellipse, is the case: on 76 triangles the field found three of its four
singularities; on the triangles cut in four, it finds all four.

![The dome on 76 triangles, with three singularities and no blocks; the same dome on its triangles cut in four, with four singularities and ten faces.](img/cross-field-dome-refined.png)

*Left, the dome on its 76 triangles: three singularities of three, and
the regions round them do not close. Right, solved again on the triangles
each cut in four: four singularities, and ten faces.*

The new nodes are on the triangles, not on the shape: the field needs them
only to turn, and the faces are laid on the surface as before.

## Corners

**A sharp corner** — sharper than 45° — holds one quadrangle, as a right
angle does. Its two sides' crosses differ by less than an eighth of a turn
the short way, and the smoothest field would take it for a flat point of
the boundary. So along a quarter of the shorter side each way, the crosses
on the boundary turn the long way round it instead, as round a right
angle.

**Our choice: a corner is judged over a stretch of the shape, not at its
node.** Whether the boundary turns at a corner used to be read from the
two triangle sides at its node. A tip rounded off over a few triangles
turns there by a little at each node, and by how much depends on the
triangles: the tips of the hull's flat end turn 42° at their node on
coarse triangles and 18° on fine ones — both within 45° of flat, so both
were taken for flat points, and the field had to put a singularity at each
tip to turn round it. Summed over the stretch of boundary 5% of the
surface's length on each side — the boundary's turn on a curved surface
is the sum of its triangles' angles at each node, so it is the turn on the
surface — the tip turns as a corner of 85° on the coarse triangles and
107° on the fine: a corner of one quadrangle on both.

![The tip of the hull's flat end on coarse and on fine triangles: the angle at the node is 138° and 162°; over the stretch round it, 85° and 107°.](img/cross-field-tip-angle.png)

*One tip of the flat end, on its coarse and its fine triangles. The angle
at the node, between the two sides there (black, dashed), is 138° on one
and 162° on the other: flat, both times. The stretch round it is shaded;
the sides leaving it (orange, dashed) meet at 85° and 107°: a corner, both
times.*

At a corner rounded off, the crosses on the boundary follow it as it
turns, less a whole turn of `u` shared out where it turns: the field turns
at the rounding as it turns at a sharp corner. A corner sharp at its node
— a reflex corner of 288°, say — is judged at its node, as before: the
stretch round it would add the turn of its sides, and change how many
quadrangles it holds.

![The flat end of the hull, coarse and fine, before and after: before, singularities at the tips and no blocks; after, two singularities and seven faces on both.](img/cross-field-hull-end.png)

*The flat end of the hull. Top, as it was: tips taken for flat, a
singularity at each, and more on the fine triangles — refused both times.
Bottom, tips taken for corners: two singularities of three and the same
seven faces on both.*

## What depends on what

| Length                                    | Measured on   | Why                                                         |
| ----------------------------------------- | ------------- | ----------------------------------------------------------- |
| The stretch a corner is judged over       | the shape: 5% | whether a corner turns is a question about the shape        |
| How far the field is smoothed (√τ)        | the shape: 7% | where the singularities go is a question about the shape    |
| A step along a line of the field          | the triangles | Heun's method must not step over a triangle                 |
| How near a singularity a line is taken in | the triangles | a singularity is placed to within a triangle, and no better |

The last two are numerics: they make the answer accurate, not different.

## Following the lines

Each line is followed with Heun's method, a step of a third of a triangle
at a time, as GMDS's original builder does [1], and taken into a
singularity it comes within one and a half triangles of — along the arm it
is travelling along, not the arm its ray happens to be nearer. GMDS also
has a discrete builder, which finds the lines as paths along the edges of
the triangles that best follow the field and then picks a set of them that
do not cross; it does not depend on step sizes at all, and is a candidate
for where the tracing here still fails. It would not fix a field with the
wrong singularities, though — the count and the corners above come first.

## References

1. N. Kowalski, F. Ledoux, P. Frey. *A PDE based approach to multidomain
   partitioning and quadrilateral meshing.* Proceedings of the 21st
   International Meshing Roundtable, Springer, 2013.
1. D. Bommes, B. Lévy, N. Pietroni, E. Puppo, C. Silva, M. Tarini,
   D. Zorin. *Quad-mesh generation and processing: a survey.* Computer
   Graphics Forum 32(6), 2013.
1. A. Vaxman, M. Campen, O. Diamanti, D. Panozzo, D. Bommes,
   K. Hildebrandt, M. Ben-Chen. *Directional field synthesis, design, and
   processing.* Computer Graphics Forum 35(2), 2016.
1. N. Ray, B. Vallet, W. C. Li, B. Lévy. *N-symmetry direction field
   design.* ACM Transactions on Graphics 27(2), 2008.
1. F. Knöppel, K. Crane, U. Pinkall, P. Schröder. *Globally optimal
   direction fields.* ACM Transactions on Graphics 32(4), 2013.
1. B. Merriman, J. K. Bence, S. J. Osher. *Motion of multiple junctions: a
   level set approach.* Journal of Computational Physics 112(2), 1994.
1. R. Viertel, B. Osting. *An approach to quad meshing based on harmonic
   cross-valued maps and the Ginzburg–Landau theory.* SIAM Journal on
   Scientific Computing 41(1), 2019.
1. P.-A. Beaufort, J. Lambrechts, F. Henrotte, C. Geuzaine,
   J.-F. Remacle. *Computing cross fields: a PDE approach based on the
   Ginzburg–Landau theory.* Procedia Engineering 203, 26th International
   Meshing Roundtable, 2017.
1. G. Bunin. *A continuum theory for unstructured mesh generation in two
   dimensions.* Computer Aided Geometric Design 25(1), 2008.
1. H. J. Fogg, C. G. Armstrong, T. T. Robinson. *Automatic generation of
   multiblock decompositions of surfaces.* International Journal for
   Numerical Methods in Engineering 101(13), 2015.
