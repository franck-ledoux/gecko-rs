-- Curved blocks round an ellipsoid. `ellipsoid.msh`: the vehicle, an
-- ellipsoid of half-axes 2, 1 and 1 along x, y and z, is surface 1; the
-- far field, a sphere of radius 8, surface 2.
local grid = dofile("box.lua")

gecko.load_geometry("ellipsoid.msh")
-- The box round it, four by four by four — blocks twice as long as they
-- are wide, as the ellipsoid is — its outside on surface 1.
grid(4, { 1 }, function() return 2, 1 end)
print(gecko.aero_block({
  vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1,
  wall = 0.005, segments = { 8, 10, 4 },
}))

-- The blocks at one end, in section: straight at degree 1...
local tip = { show = { "blocks" }, view = "front", cut = { 0, -1, 0, 0 }, center = { 1.9, 0, 0.35 }, radius = 0.55, width = 800, height = 800 }
gecko.render("ellipsoid-1.png", tip)
-- ...and following the vehicle at degree 3.
print(gecko.set_degree(3))
gecko.render("ellipsoid-3.png", tip)
gecko.render("ellipsoid-blocks.png", { show = { "blocks" }, view = { 1, -2, 1 }, cut = { 0, -1, 0, 0 }, center = { 0, 0, 0 }, radius = 2.8, width = 800, height = 600 })

gecko.mesh({ segments = 6 })
local q = gecko.quality()
print(string.format("degree 3: %d cells, %d inside out, scaled Jacobian from %.3f", q.cells, q.inverted, q.min))
gecko.render("ellipsoid-mesh.png", { view = "front", cut = { 0, -1, 0, 0 }, center = { 0, 0, 0 }, radius = 2.6, width = 800, height = 600 })

-- For ParaView: the blocks as cubic Lagrange hexahedra, and the mesh.
print(gecko.export_curved_vtk("ellipsoid-blocks.vtk"))
print(gecko.export_vtk("ellipsoid-mesh.vtk"))

-- A front too coarse for the first layer: the box cut two by two by two.
-- The ellipsoid bulges between its nodes by more than the first layer is
-- thick, and the message says so.
gecko.reset()
gecko.set_degree(1)
gecko.load_geometry("ellipsoid.msh")
grid(2, { 1 }, function() return 2, 1 end)
print(gecko.aero_block({
  vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1,
  wall = 0.005, segments = { 8, 10, 4 },
}))
local tipped = { below = 0, view = "front", cut = { 0, -1, 0, 0 }, center = { 1.7, 0, 0.5 }, radius = 0.7, width = 800, height = 800 }
for _, degree in ipairs({ 1, 3 }) do
  gecko.set_degree(degree)
  gecko.mesh({ segments = 6 })
  q = gecko.quality()
  print(string.format("coarse, degree %d: %d cells, %d inside out, scaled Jacobian from %.3f", degree, q.cells, q.inverted, q.min))
  gecko.render("ellipsoid-coarse-" .. degree .. ".png", tipped)
end
gecko.render("ellipsoid-coarse-blocks.png", { show = { "blocks" }, view = "front", cut = { 0, -1, 0, 0 }, center = { 1.7, 0, 0.5 }, radius = 0.7, width = 800, height = 800 })
