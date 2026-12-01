-- A sphere in a sphere: the blocks, layer by layer, then the cells graded
-- from the wall. `spheres.msh`: the vehicle, a sphere of radius 1, is
-- surface 1; the far field, one of radius 5, surface 2.
local grid = dofile("box.lua")

gecko.load_geometry("spheres.msh")
-- The box round the sphere, four by four by four, its outside on the
-- sphere: every node of it onto surface 1.
print("nodes on the vehicle: " .. grid(4, { 1 }, function() return 2, 1 end))
gecko.render("sphere-front.png", { view = "iso", center = { 0, 0, 0 }, radius = 1.3, width = 800, height = 600 })

print(gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1 }))
-- Everything with y < 0 — the half towards the camera — left out: the
-- layers seen in section.
gecko.render("sphere-blocks.png", { view = "front", cut = { 0, -1, 0, 0 }, width = 800, height = 800 })

-- The same, with the cells graded from a first cell two thousandths thick.
gecko.undo()
print(gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1, wall = 0.002 }))
gecko.mesh({ segments = 6 })
local q = gecko.quality()
print(string.format("%d cells, %d inside out, scaled Jacobian from %.3f", q.cells, q.inverted, q.min))
gecko.render("sphere-mesh.png", { view = "front", cut = { 0, -1, 0, 0 }, width = 800, height = 800 })
gecko.render("sphere-wall.png", {
  view = "front", cut = { 0, -1, 0, 0 }, center = { 0.72, 0, 0.72 }, radius = 0.15,
  width = 800, height = 800,
})
