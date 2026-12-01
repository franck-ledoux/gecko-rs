-- A box: every edge is a corner, and they meet three at a time at its
-- corners, where a block of its own fills the corner. `crate.msh`: a cube
-- of side 2 — its sides surfaces 1 to 6 (x-, x+, y-, y+, z-, z+), its edges
-- curves 101 to 112, its corners points 201 to 208 — in a sphere of radius
-- 6, surface 7.
local grid = dofile("box.lua")

gecko.load_geometry("crate.msh")
-- How many of a node's coordinates are on the cube's sides says what it is
-- on: three a corner, two an edge, one a side.
grid(4, { 1, 2, 3, 4, 5, 6 }, function(p)
  local on = {}
  for k = 1, 3 do
    if math.abs(math.abs(p[k]) - 1) < 1e-9 then on[#on + 1] = k end
  end
  local function plus(k) return p[k] > 0 and 1 or 0 end
  if #on == 3 then return 0, 201 + 4 * plus(1) + 2 * plus(2) + plus(3) end
  if #on == 2 then
    local axis = 6 - on[1] - on[2]
    return 1, 101 + 4 * (axis - 1) + 2 * plus(axis % 3 + 1) + plus((axis + 1) % 3 + 1)
  end
  return 2, 2 * on[1] - (p[on[1]] < 0 and 1 or 0)
end)

local vehicle, far = { 1, 2, 3, 4, 5, 6 }, { 7 }
local section = { view = "front", cut = { 0, -1, 0, 0 }, center = { 0, 0, 0 }, radius = 2.2, width = 800, height = 800 }
-- Through the box's corners: cut along the diagonal plane x = y, which
-- holds four of them, and looked at square on.
local corner = { view = { 1, -1, 0 }, cut = { 1, -1, 0, 0 }, center = { 1, 1, 1 }, radius = 1.2, width = 800, height = 800 }

print(gecko.aero_block({ vehicle = vehicle, far = far, layers = 4, first = 0.05, insertions = false }))
gecko.render("crate-plain.png", section)
gecko.render("crate-plain-corner.png", corner)
gecko.undo()

print(gecko.aero_block({ vehicle = vehicle, far = far, layers = 4, first = 0.05, wall = 0.002 }))
gecko.render("crate-blocks.png", section)
gecko.render("crate-corner.png", corner)

gecko.mesh({ segments = 6 })
local q = gecko.quality()
print(string.format("%d cells, %d inside out, scaled Jacobian from %.3f", q.cells, q.inverted, q.min))
gecko.render("crate-mesh.png", { view = "front", cut = { 0, -1, 0, 0 }, center = { 1, 0, 1 }, radius = 0.4, width = 800, height = 800 })
gecko.export_vtk("crate.vtk")
