-- A sphere of radius 1 in one of radius 5, each option of aero_block in
-- turn. sphere.gcad: the far field is face 1, the vehicle face 2.
local grid = dofile("box.lua")

-- The box round the sphere, n by n by n, its outside put on the sphere.
local function front(n)
  gecko.reset()
  gecko.set_degree(1)
  gecko.load_cad("sphere.gcad")
  grid(n, { 2 }, function() return 2, 2 end)
end
local function report(what)
  local q = gecko.quality()
  print(string.format("%s: %d cells, %d inside out, scaled Jacobian from %.2f", what, q.cells, q.inverted, q.min))
  return q
end
-- In section: the half with y < 0 left out.
local function section(file, more)
  local options = { view = "front", cut = { 0, -1, 0, 0 }, width = 800, height = 800 }
  for k, v in pairs(more or {}) do
    options[k] = v
  end
  gecko.render(file, options)
end

-- The front, then three layers.
front(4)
gecko.render("sphere-front.png", { view = "iso", center = { 0, 0, 0 }, radius = 1.3, width = 800, height = 600 })
print(gecko.aero_block({ vehicle = { 2 }, far = { 1 }, layers = 3, first = 0.1 }))
section("sphere-layers.png", { show = { "blocks" } })

-- wall: the first cell 0.002 thick.
gecko.undo()
gecko.aero_block({ vehicle = { 2 }, far = { 1 }, layers = 3, first = 0.1, wall = 0.002 })
gecko.mesh({ segments = 6 })
assert(report("wall = 0.002").inverted == 0, "a cell inside out at the wall")
section("sphere-wall.png", { center = { 0.72, 0, 0.72 }, radius = 0.06 })

-- segments: how many cells across each layer. The thickness of each cell
-- near the diagonal x = y = z, written to sphere.csv for chart.py.
local function diagonal()
  gecko.export_vtk("diagonal.vtk")
  local out, reading = {}, 0
  for line in io.lines("diagonal.vtk") do
    local count = line:match("^POINTS (%d+)")
    if count then
      reading = tonumber(count)
    elseif reading > 0 then
      local x, y, z = line:match("^(%S+) (%S+) (%S+)$")
      x, y, z = tonumber(x), tonumber(y), tonumber(z)
      local t = (x + y + z) / 3
      if t > 0.5 and math.sqrt((x - t) ^ 2 + (y - t) ^ 2 + (z - t) ^ 2) < 0.01 * t then
        out[#out + 1] = math.sqrt(x * x + y * y + z * z) - 1
      end
      reading = reading - 1
    end
  end
  os.remove("diagonal.vtk")
  table.sort(out)
  return out
end
local csv = io.open("sphere.csv", "w")
csv:write("setting,from,thickness\n")
for _, s in ipairs({
  { name = "segments = 4 (the mesh's)" },
  { name = "segments = {8, 12, 4}", segments = { 8, 12, 4 } },
}) do
  gecko.undo()
  gecko.aero_block({ vehicle = { 2 }, far = { 1 }, layers = 3, first = 0.1, wall = 0.002, segments = s.segments })
  gecko.mesh({ segments = 4 })
  local d, sizes = diagonal(), {}
  for k = 2, #d do
    csv:write(string.format("\"%s\",%.6f,%.6f\n", s.name, d[k - 1], d[k] - d[k - 1]))
    sizes[#sizes + 1] = string.format("%.3f", d[k] - d[k - 1])
  end
  print(s.name .. ": " .. table.concat(sizes, " "))
end
csv:close()

-- The degree, on a coarse front: two by two by two.
front(2)
print(gecko.aero_block({ vehicle = { 2 }, far = { 1 }, layers = 3, first = 0.1, wall = 0.005, segments = { 8, 10, 4 } }))
for _, degree in ipairs({ 1, 3 }) do
  gecko.set_degree(degree)
  gecko.mesh({ segments = 4 })
  local q = report("degree " .. degree)
  -- Straight blocks cross the sphere; curved ones follow it.
  assert((q.inverted == 0) == (degree == 3), "degree " .. degree .. ": " .. q.inverted .. " inside out")
  section("sphere-degree-" .. degree .. ".png", { below = 0, center = { 0, 0, 0 }, radius = 1.5 })
end
section("sphere-curved.png", { show = { "blocks" }, center = { 0, 0, 0 }, radius = 1.5 })
