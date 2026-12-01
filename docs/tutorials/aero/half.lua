-- A half model: the vehicle cut in two by its plane of symmetry, its
-- blocks curved, its cells graded across the boundary layer and on through
-- the transition. `aero_tuto.msh`: the far field, half a sphere of radius
-- 10, is surface 1; the plane of symmetry, y = 0, surfaces 2 (x < 0) and 3
-- (x > 0); the vehicle, standing on the plane, a cone from radius 1.5 at
-- y = 0 to 0.5 at y = 4, surface 4, and a hemisphere of radius 0.5 on it,
-- surface 5. Curves 7 and 8 are where the cone meets the plane, 9 and 11
-- where it meets the cap; points 3 and 4 are at x = 0 on the first, 5 and 6
-- on the second. `aero_tuto_fine.msh` is the same, its cone and cap
-- faceted sixteen times finer by `refine.py`.
local grid = dofile("box.lua")

-- The box round the vehicle, its outside put on it: its bottom, on the
-- plane, has its rim on the cone's foot and the rest on nothing — it is
-- inside the vehicle; its top's rim goes on the cone's top, the rest of
-- its top on the cap, its sides on the cone.
local function front(file)
  gecko.reset()
  gecko.set_degree(1)
  gecko.load_geometry(file)
  local function zero(x) return math.abs(x) < 1e-9 end
  grid(4, { 4, 5 }, function(p)
    local rim = zero(math.abs(p[1]) - 1.5) or zero(math.abs(p[3]) - 1.5)
    if zero(p[2]) then
      if not rim then return nil end
      if zero(p[1]) then return 0, p[3] > 0 and 3 or 4 end
      return 1, p[1] < 0 and 7 or 8
    end
    if p[2] > 4.4 then
      if not rim then return 2, 5 end
      if zero(p[1]) then return 0, p[3] > 0 and 6 or 5 end
      return 1, p[1] < 0 and 9 or 11
    end
    return 2, 4
  end)
end

-- Four layers: the boundary layer, 0.05 thick, in ten cells from 0.002;
-- the transition, in 24 going on from them; then six and six.
local layers = {
  vehicle = { 4, 5 }, far = { 1 }, symmetry = { 2, 3 }, layers = 4, first = 0.05,
  wall = 0.002, segments = { 10, 24, 6, 6 },
}

front("aero_tuto_fine.msh")
gecko.render("half-front.png", { view = { 1, 1, 1.5 }, center = { 0, 2, 0 }, radius = 3, width = 800, height = 600 })
print(gecko.aero_block(layers))

-- The blocks in the plane of symmetry, seen from beneath it.
gecko.render("half-plane.png", { show = { "blocks" }, view = { 0, -1, 0 }, center = { 0, 0, 0 }, radius = 10.5, width = 800, height = 800 })

-- Curved, and cut along x = 0: the vehicle's half towards the camera
-- left out.
gecko.set_degree(3)
gecko.render("half-curved.png", { show = { "blocks" }, view = { -1, 0, 0 }, cut = { -1, 0, 0, 0 }, center = { 0, 2.5, 0 }, radius = 3.5, width = 800, height = 800 })

gecko.mesh({ segments = 6 })
local q = gecko.quality()
print(string.format("degree 3: %d cells, %d inside out, scaled Jacobian from %.3f", q.cells, q.inverted, q.min))
gecko.render("half-mesh.png", { view = { 0, -1, 0 }, center = { 0, 0, 0 }, radius = 5, width = 800, height = 800 })
-- At the cone's foot, in the plane: the boundary layer and the cells on.
gecko.render("half-wall.png", { view = { 0, -1, 0 }, center = { 1.6, 0, 0.1 }, radius = 0.15, width = 800, height = 800 })

-- How thick each cell is out along the x axis, in the plane: from the
-- cone's foot at x = 1.5 to the far field.
gecko.export_vtk("half-mesh.vtk")
local xs, reading = {}, 0
for line in io.lines("half-mesh.vtk") do
  local count = line:match("^POINTS (%d+)")
  if count then
    reading = tonumber(count)
  elseif reading > 0 then
    local x, y, z = line:match("^(%S+) (%S+) (%S+)$")
    x, y, z = tonumber(x), tonumber(y), tonumber(z)
    if math.abs(y) < 1e-9 and math.abs(z) < 1e-3 and x > 1 then
      xs[#xs + 1] = x
    end
    reading = reading - 1
  end
end
table.sort(xs)
local sizes, worst = {}, 1
for i = 2, #xs do
  sizes[#sizes + 1] = string.format("%.3f", xs[i] - xs[i - 1])
  if i > 2 then
    local a, b = xs[i - 1] - xs[i - 2], xs[i] - xs[i - 1]
    worst = math.max(worst, a / b, b / a)
  end
end
print(string.format("along the x axis: %d cells, no two next to each other more than %.2f times apart", #sizes, worst))
print("  " .. table.concat(sizes, " "))
print(gecko.export_curved_vtk("half-blocks.vtk"))

-- The same on the geometry as it came: the cap's facets sag from the
-- hemisphere by up to 0.031, fifteen times the first cell.
front("aero_tuto.msh")
gecko.aero_block(layers)
gecko.set_degree(3)
gecko.mesh({ segments = 6 })
q = gecko.quality()
print(string.format("as it came, degree 3: %d cells, %d inside out", q.cells, q.inverted))
gecko.render("half-coarse.png", { below = 0, view = { -1, 0, 0 }, cut = { -1, 0, 0, 0 }, center = { 0, 4.1, 0 }, radius = 0.7, width = 800, height = 800 })
