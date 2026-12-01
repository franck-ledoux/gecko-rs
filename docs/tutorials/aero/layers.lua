-- How many cells across each layer, and how thick the first of each:
-- three settings on the sphere, the cells along the diagonal from the
-- box's corner written to `layers.csv` for `chart.py` to draw.
local grid = dofile("box.lua")

gecko.load_geometry("spheres.msh")
grid(4, { 1 }, function() return 2, 1 end)

-- The distances from the vehicle of the mesh's points on the diagonal
-- x = y = z, from the file the mesh is written to.
local function diagonal()
  gecko.export_vtk("layers.vtk")
  local out, reading = {}, 0
  for line in io.lines("layers.vtk") do
    local count = line:match("^POINTS (%d+)")
    if count then
      reading = tonumber(count)
    elseif reading > 0 then
      local x, y, z = line:match("^(%S+) (%S+) (%S+)$")
      x, y, z = tonumber(x), tonumber(y), tonumber(z)
      local t = (x + y + z) / 3
      if t > 0.5 and math.sqrt((x - t) ^ 2 + (y - t) ^ 2 + (z - t) ^ 2) < 1e-3 then
        out[#out + 1] = math.sqrt(x * x + y * y + z * z) - 1
      end
      reading = reading - 1
    end
  end
  os.remove("layers.vtk")
  table.sort(out)
  return out
end

local settings = {
  { name = "wall only", picture = "layers-wall.png", wall = 0.002 },
  { name = "cells per layer", picture = "layers-segments.png", wall = 0.002, segments = { 8, 12, 4 } },
  { name = "first cell per layer", picture = "layers-firsts.png", wall = { 0.002, 0.02, 0.2 }, segments = { 8, 12, 8 } },
}
local csv = io.open("layers.csv", "w")
csv:write("setting,from,thickness\n")
for _, s in ipairs(settings) do
  print(gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1, wall = s.wall, segments = s.segments }))
  gecko.mesh({ segments = 4 })
  local q = gecko.quality()
  print(string.format("%s: %d cells, %d inside out, scaled Jacobian from %.3f", s.name, q.cells, q.inverted, q.min))
  local d = diagonal()
  local sizes = {}
  for k = 2, #d do
    csv:write(string.format("%s,%.6f,%.6f\n", s.name, d[k - 1], d[k] - d[k - 1]))
    sizes[#sizes + 1] = string.format("%.3f", d[k] - d[k - 1])
  end
  print("  along the diagonal: " .. table.concat(sizes, " "))
  -- In section, from the vehicle out along the diagonal.
  gecko.render(s.picture, { view = "front", cut = { 0, -1, 0, 0 }, center = { 1.6, 0, 1.6 }, radius = 1.6, width = 800, height = 800 })
  gecko.undo()
end
csv:close()
