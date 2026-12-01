# Blocking round a vehicle

Two examples of `gecko.aero_block`:

- a **sphere**, where each option is shown on its own;
- a **half vehicle** on its plane of symmetry, with curved blocks and graded cells.

Each option is listed in full in [the user guide](../../user-guide/aero.md).

## Running the scripts

Everything is in `docs/tutorials/aero/`:

- `sphere.lua` and `half.lua`, the two examples;
- `box.lua`, which builds the front;
- `chart.py`, which draws the charts;
- `geometry.py`, which made the two exact geometries, `sphere.gcad` and
  `half.gcad`, with OpenCascade.

```bash
cargo install --path crates/gecko-cli    # once, from the root of gecko-rs
cd docs/tutorials/aero
gecko run sphere.lua
python3 chart.py sphere
```

**Why exact geometries.** A wall cell 0.002 thick needs a wall known
better than that. Facets can sag from the true surface by far more: in the
`.msh` this example was first made from, the cap's facets sagged by 0.031.
In a `.gcad` every point is projected onto the exact surface.

## Example 1: a sphere

A sphere of radius 1 (face 2) inside one of radius 5 (face 1). The layers
grow from **the front**: quadrangles on the vehicle. Here the front is the
outside of a 4 × 4 × 4 box, put onto the sphere:

```lua
local grid = dofile("box.lua")
gecko.load_cad("sphere.gcad")
grid(4, { 2 }, function() return 2, 2 end)   -- every node of the box's outside onto face 2
```

![The front](sphere-front.png)

| Option             | What it sets                                | Result on the sphere                        |
| ------------------ | ------------------------------------------- | ------------------------------------------- |
| `layers`, `first`  | how many layers, and how thick the first is | 288 blocks, 3 layers                        |
| `wall`             | the thickness of the first cell             | cells from 0.002, none inside out           |
| `segments`         | the number of cells across each layer       | a smooth progression from wall to far field |
| `gecko.set_degree` | straight blocks (1) or curved ones (3)      | 2880 cells inside out at 1, none at 3       |

### `layers` and `first`

```lua
gecko.aero_block{ vehicle = {2}, far = {1}, layers = 3, first = 0.1 }
```

The first layer is laid `first` = 0.1 out from the vehicle. The other layers
follow a field from the vehicle to the far field, and the last one lies on
the far field. The 64 blocks inside the vehicle are removed. In section:

![Three layers](sphere-layers.png)

### `wall`

```lua
gecko.aero_block{ vehicle = {2}, far = {1}, layers = 3, first = 0.1, wall = 0.002 }
gecko.mesh{ segments = 6 }
```

The first cell is 0.002 thick, and the cells grow from it across the first
layer: 62208 cells, none inside out, scaled Jacobian from 0.84.

![The cells at the wall](sphere-wall.png)

### `segments`

One number, or one per layer from the vehicle out. Without it, every layer
has the mesh's `segments`. Here each layer is meshed with four cells:

```lua
gecko.aero_block{ …, wall = 0.002 }                          -- blue
gecko.aero_block{ …, wall = 0.002, segments = {8, 12, 4} }   -- orange
```

![Cell thickness, from the wall out](sphere.svg)

- **Blue.** The second layer goes from 0.07 to 1.2 in four cells. The third
  layer cannot start with a cell that thick and still grow, so its cells
  are even, at 0.5.
- **Orange.** Each layer starts where the one under it ended, and the cells
  grow by 1.5, then 1.26, then 1.12.

`wall` can also be a list: one first cell for each layer.

### The degree

A coarse front, 2 × 2 × 2: the sphere bulges 0.12 past its faces, more than
the first layer's 0.1, and `aero_block` warns about it.

```lua
gecko.set_degree(3)
gecko.mesh{ segments = 4 }
```

- **Degree 1:** the blocks' edges are straight, and the first layer's cells
  cross the sphere. 2880 of 43328 cells are inside out (red).
- **Degree 3:** every block is a cubic. Its faces on the vehicle follow it,
  and each layer's top follows the layer under it. No cell is inside out.

![Degree 1](sphere-degree-1.png)

![Degree 3](sphere-degree-3.png)

![The curved blocks](sphere-curved.png)

The 2 × 2 × 2 front folds at the box's edges, so `aero_block` inserts
blocks there and says so. The `insertions` option controls this.

## Example 2: a half vehicle

`half.gcad` is half of the space round a vehicle, cut by its plane of
symmetry y = 0:

- face 1: the plane;
- face 2: the far field, a hemisphere of radius 10;
- the vehicle, standing on the plane: face 4, a cone from radius 1.5 down to
  0.5, and face 3, a hemisphere of radius 0.5 on top of it;
- edge 1: where the cone meets the plane;
- edge 6: where the cone meets the cap.

**The front.** The box's bottom lies on the plane, inside the vehicle.
Only its rim is placed, on edge 1; the rest stays where it is. The rim of
the box's top goes on edge 6, the rest of the top on the cap, and the
sides on the cone. See `front()` in `half.lua`.

![The front](half-front.png)

**The options:**

```lua
gecko.aero_block{
  vehicle = {3, 4}, far = {2}, symmetry = {1}, layers = 4,
  first = 0.05, wall = 0.002, segments = {10, 24, 6, 6},
}
gecko.set_degree(3)
gecko.mesh{ segments = 6 }
```

| Option                         | What it does here                                                   |
| ------------------------------ | ------------------------------------------------------------------- |
| `symmetry = {1}`               | treats the plane as a mirror, not a wall; nodes over it slide on it |
| `first = 0.05`, `wall = 0.002` | a boundary layer 0.05 thick, starting with a cell of 0.002          |
| `segments = {10, 24, 6, 6}`    | 10 cells across the boundary layer, 24 across the transition        |
| `set_degree(3)`                | every block curved, from the vehicle out                            |

**Result:** 320 blocks and 132480 cells, none inside out.

### `symmetry`

The field the layers follow is computed for the whole model: the vehicle
and the far field together with their mirror images. Each node laid over
the plane is put on it, and the far field's rim takes the last layer's
nodes. The blocks in the plane, seen from below:

![The blocks in the plane of symmetry](half-plane.png)

### Curved

Cut along x = 0. Each layer's top follows the one under it, around the
nose too:

![Curved blocks](half-curved.png)

![The mesh in the plane](half-mesh.png)

### Grading the transition

The second layer, the transition, runs from 0.05 out to about 2.9. Its
`segments` decide how fast its cells grow. The chart shows the cells along
the x axis in the plane, from the cone's foot:

![Cell thickness along the x axis](half.svg)

- **`{10, 24, 6, 6}`** (blue): the cells grow by 1.18 each step, from the
  wall to the far field. No cell is more than 1.19 times its neighbour.
- **`{10, 10, 6, 6}`** (orange): the transition's ten cells must grow 1.7
  times each step. Its last cell, 1.2, is 2.7 times the next one.

At the wall, in the plane, the ten boundary-layer cells are followed by the
transition's:

![The cells at the cone's foot](half-wall.png)

The worst cells, with a scaled Jacobian of 0.013, are in the blocks over the
four corners where the box's top meets the cap's edge. The front's corner
faces there are almost flat.

## Your own vehicle

- **Geometry.** Use a `.gcad` if you can: `uv run scripts/step_to_gcad.py part.step part.gcad`, see [Geometry](../../user-guide/geometry.md). In a
  `.msh`, the facets must be much finer than the first cell. Sharp edges
  must be curves of their own, or they are rounded off.
- **Front.** Any quadrangles on the vehicle, every node on it, the edges
  along its sharp edges on its curves.
- **Check** the message `aero_block` prints: block count, insertions, bulge
  warning. Also check `gecko.quality()`, and `gecko.render(file, { below = 0 })`, which draws every cell inside out in red.
- **Not handled yet:** places where folds of different kinds meet, such as
  the inside edge of an L, a step or a fin.
