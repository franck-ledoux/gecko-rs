-- A cylinder: its rims fold the front by a right angle all the way round,
-- and the second layer puts a block in the gap along each. `drum.msh`: a
-- cylinder of radius 1 and height 2 — its side surface 1, its top 2, its
-- bottom 3, its rims curves 101 (bottom) and 102 (top) — in a sphere of
-- radius 6, surface 4.
local grid = dofile("box.lua")

gecko.load_geometry("drum.msh")
grid(4, { 1, 2, 3 }, function(p)
  local cap = math.abs(math.abs(p[3]) - 1) < 1e-9
  local rim = math.abs(math.abs(p[1]) - 1) < 1e-9 or math.abs(math.abs(p[2]) - 1) < 1e-9
  if cap and rim then return 1, p[3] > 0 and 102 or 101 end -- the box's top and bottom edges
  if cap then return 2, p[3] > 0 and 2 or 3 end             -- its top and bottom
  return 2, 1                                                -- its sides
end)
gecko.render("drum-front.png", { view = "iso", center = { 0, 0, 0 }, radius = 1.6, width = 800, height = 600 })

local section = { view = "front", cut = { 0, -1, 0, 0 }, center = { 0, 0, 0 }, radius = 2.2, width = 800, height = 800 }

-- Without the patterns first, to see what they are for.
print(gecko.aero_block({ vehicle = { 1, 2, 3 }, far = { 4 }, layers = 4, first = 0.05, insertions = false }))
gecko.render("drum-plain.png", section)
gecko.undo()

print(gecko.aero_block({ vehicle = { 1, 2, 3 }, far = { 4 }, layers = 4, first = 0.05, wall = 0.002 }))
gecko.render("drum-blocks.png", section)
gecko.render("drum-far.png", { view = "front", cut = { 0, -1, 0, 0 }, width = 800, height = 800 })

gecko.mesh({ segments = 6 })
local q = gecko.quality()
print(string.format("%d cells, %d inside out, scaled Jacobian from %.3f", q.cells, q.inverted, q.min))
gecko.render("drum-rim.png", { view = "front", cut = { 0, -1, 0, 0 }, center = { 1, 0, 1 }, radius = 0.4, width = 800, height = 800 })
