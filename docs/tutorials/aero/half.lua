-- A half model: a vehicle on its plane of symmetry, its blocks curved, its
-- cells graded from the wall through the transition. half.gcad: the plane
-- y = 0 is face 1, the far field face 2, the vehicle's cap face 3 and its
-- cone face 4; edge 1 is where the cone stands on the plane, edge 6 where
-- the cap meets the cone.
local grid = dofile("box.lua")

-- The box round the vehicle, its outside put on it. Its bottom is on the
-- plane: its rim onto the cone's foot, the rest inside the vehicle, on
-- nothing. Its top: its rim onto the cap's edge, the rest onto the cap.
-- Its sides onto the cone.
local function front()
  gecko.reset()
  gecko.set_degree(1)
  gecko.load_cad("half.gcad")
  grid(4, { 3, 4 }, function(p, faces)
    if p[2] < 1 then
      if faces > 1 then return 1, 1 end
      return nil
    end
    if p[2] > 4.4 then
      if faces > 1 then return 1, 6 end
      return 2, 3
    end
    return 2, 4
  end)
end

-- The cells' thickness out along the x axis, in the plane, from the cone's
-- foot to the far field, written to `csv` for chart.py; and the largest
-- ratio of two cells side by side.
local function along_x(csv, name)
  gecko.export_vtk("half-mesh.vtk")
  local xs, reading = {}, 0
  for line in io.lines("half-mesh.vtk") do
    local count = line:match("^POINTS (%d+)")
    if count then
      reading = tonumber(count)
    elseif reading > 0 then
      local x, y, z = line:match("^(%S+) (%S+) (%S+)$")
      x, y, z = tonumber(x), tonumber(y), tonumber(z)
      if math.abs(y) < 1e-9 and math.abs(z) < 0.01 * x and x > 1 then
        xs[#xs + 1] = x
      end
      reading = reading - 1
    end
  end
  os.remove("half-mesh.vtk")
  table.sort(xs)
  local sizes, worst = {}, 1
  for i = 2, #xs do
    csv:write(string.format("\"%s\",%.6f,%.6f\n", name, xs[i - 1] - xs[1], xs[i] - xs[i - 1]))
    sizes[#sizes + 1] = string.format("%.3f", xs[i] - xs[i - 1])
    if i > 2 then
      local a, b = xs[i - 1] - xs[i - 2], xs[i] - xs[i - 1]
      worst = math.max(worst, a / b, b / a)
    end
  end
  return sizes, worst
end

-- Four layers: the boundary layer, 0.05 thick, in ten cells from 0.002;
-- the transition in 24; then six and six.
local options = {
  vehicle = { 3, 4 }, far = { 2 }, symmetry = { 1 }, layers = 4, first = 0.05,
  wall = 0.002, segments = { 10, 24, 6, 6 },
}

front()
gecko.render("half-front.png", { view = { 1, 1, 1.5 }, center = { 0, 2, 0 }, radius = 3, width = 800, height = 600 })
print(gecko.aero_block(options))
-- The blocks in the plane, seen from beneath it.
gecko.render("half-plane.png", { show = { "blocks" }, view = { 0, -1, 0 }, center = { 0, 0, 0 }, radius = 10.5, width = 800, height = 800 })

gecko.set_degree(3)
-- Cut along x = 0: the vehicle's half towards the camera left out.
gecko.render("half-curved.png", { show = { "blocks" }, view = { -1, 0, 0 }, cut = { -1, 0, 0, 0 }, center = { 0, 2.5, 0 }, radius = 3.5, width = 800, height = 800 })
gecko.mesh({ segments = 6 })
local q = gecko.quality()
print(string.format("degree 3: %d cells, %d inside out, scaled Jacobian from %.3f", q.cells, q.inverted, q.min))
assert(q.inverted == 0, "a cell inside out")
gecko.render("half-mesh.png", { view = { 0, -1, 0 }, center = { 0, 0, 0 }, radius = 5, width = 800, height = 800 })
-- At the cone's foot, in the plane.
gecko.render("half-wall.png", { view = { 0, -1, 0 }, center = { 1.6, 0, 0.1 }, radius = 0.15, width = 800, height = 800 })
local csv = io.open("half.csv", "w")
csv:write("setting,from,thickness\n")
local sizes, worst = along_x(csv, "segments = {10, 24, 6, 6}")
print(string.format("segments = {10, 24, 6, 6}: %d cells along x, neighbours at most %.2f times apart", #sizes, worst))
assert(worst < 1.2, "the transition is not smooth")
print("  " .. table.concat(sizes, " "))

print(gecko.export_curved_vtk("half-blocks.vtk"))

-- The transition in ten cells instead.
front()
options.segments = { 10, 10, 6, 6 }
gecko.aero_block(options)
gecko.set_degree(3)
gecko.mesh({ segments = 6 })
sizes, worst = along_x(csv, "segments = {10, 10, 6, 6}")
print(string.format("segments = {10, 10, 6, 6}: %d cells along x, neighbours at most %.2f times apart", #sizes, worst))
assert(worst > 2, "the jump at the transition's end is gone")
print("  " .. table.concat(sizes, " "))
csv:close()
