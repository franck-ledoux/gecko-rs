# Fun sheets

Four small models, each with a script that builds its blocks, to try
[fun sheets](../../user-guide/fun-sheets.md) on:

- a **cylinder**, for a 1-fun sheet along its wall and top;
- an **L** of three cubes, for 2-fun sheets that go on through the blocks;
- **twin** boxes, for a pair of 3-fun sheets round a curve;
- a **pipe with a branch**, for a 2-fun sheet through a real blocking, and
  the two [smoothings](../../user-guide/smoothing.md) after it.

## Running the scripts

Everything is in `docs/tutorials/fun-sheets/`: `cylinder.lua`, `step.lua`,
`twin.lua` and `branch.lua`, and the models they open.

**On the page**: open the model (the Open button, or drop it on the
window), paste the script into the console (`;`), then `M` to pick on the
geometry, click what the script's header says, and `P`. `⌘Z` takes the
sheet back, to try the next.

**In a terminal**: each script opens its model itself when none is open,
so add the sheet at the end and run it:

```bash
cd docs/tutorials/fun-sheets
gecko run step.lua
```

```lua
-- appended to step.lua
print(gecko.fun_sheet{ surfaces = { 11 } })
gecko.render("floor.png", { view = "front", cut = { 0, -1, 0, -0.5 } })
```

## Example 1: a cylinder

`cylinder.lua` boxes the cylinder with its box's corners on the two rims:
one block, its four sides on the wall. Pick the wall, `P`: a sheet one
depth in from it all round — the four inner corners on one smaller circle.

![The boxed cylinder from above.](../../user-guide/img/fun-cylinder-before.png){ width="49%" }
![A 1-fun sheet along its wall.](../../user-guide/img/fun-cylinder-wall.png){ width="49%" }

Pick the top as well before `P`, and the sheet turns the corner: the nodes
round the top go as far below it as they are in from the wall.

![In section, a sheet along the wall and the top.](../../user-guide/img/fun-cylinder-wall-top.png)

At degree 3 (`gecko.set_degree(3)`, or **degree** in the settings) the
sheet's inner side is curved too, parallel to the wall.

## Example 2: an L of three cubes

`step.lua` puts three cubes on the L of `step.gcad` and their faces on its
surfaces. Where the face beyond a sheet's border is flush with it or rises
from it, the sheet cannot end, and goes on through the blocks as straight
as it can: a 2-fun sheet.

![The L in section.](../../user-guide/img/fun-step.png)

| Pick                                  | The sheet                                                 |
| ------------------------------------- | --------------------------------------------------------- |
| the floor of the step, S11            | straight on under the tower, at the floor's level         |
| the bottom under the right cube, S13  | up between the cubes, to the floor of the step            |
| the bottom under the left cube, S9    | up between the cubes, then under the tower                |
| both halves of the bottom, S9 and S13 | stays on them: a 1-fun sheet, its border convex all round |

![Along the floor of the step.](../../user-guide/img/fun-step-floor.png){ width="49%" }
![Along the bottom under the right cube.](../../user-guide/img/fun-step-right.png){ width="49%" }

![Along the bottom under the left cube.](../../user-guide/img/fun-step-left.png){ width="49%" }
![Along both halves of the bottom.](../../user-guide/img/fun-step-bottom.png){ width="49%" }

## Example 3: twin boxes

`twin.lua` puts two cubes side by side on `twin.gcad`. Pick the curve
where the two bottoms meet, `P`: a pair of sheets, one each side of the
face between the cubes, touching all along it, each ending on the bottom
on its own side and on the top.

![Two cubes side by side, in section.](../../user-guide/img/fun-twin.png){ width="49%" }
![The pair of 3-fun sheets.](../../user-guide/img/fun-twin-pair.png){ width="49%" }

## Example 4: a pipe with a branch

`branch.lua` blocks a pipe with a branch the way a user did on the page:
the pipe boxed and wrapped in an o-grid, cut either side of the branch —
a little off the middle — and the branch wrapped and extruded. Pick the
branch's wall, S4, `P`. Where the branch meets the pipe the sheet cannot
end, and goes on through the pipe to its far wall: *a 2-fun sheet along
S4: 4 faces and 12 through the blocks*.

Then smooth. In section at z = 0, as built, then after eight smoothings
towards cubes:

![As built, in section.](../../user-guide/img/smooth-branch-before.png){ width="49%" }
![Smoothed towards cubes.](../../user-guide/img/smooth-branch-cubes.png){ width="49%" }

and with the **smoother** in the settings on *averaging*, then one round
towards cubes to square the blocks up:

![Smoothed by averaging.](../../user-guide/img/smooth-branch-laplace.png){ width="49%" }
![Averaged, then squared up.](../../user-guide/img/smooth-branch-laplace-cubes.png){ width="49%" }

![The mesh.](../../user-guide/img/smooth-branch-mesh.png)

The two smoothings and why there are two: [Smoothing](../../user-guide/smoothing.md#smoothing-by-averaging).
