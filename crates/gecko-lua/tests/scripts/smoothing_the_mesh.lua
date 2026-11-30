-- Smoothing the mesh rather than the blocks.
--
-- The box round a cylinder, its corners on the two rims and cut through
-- the middle: a mesh that follows the wall, with the cells by the rims
-- squeezed where the box's corners were pulled round onto the circles.
gecko.load_geometry(FIXTURES .. "/cylinder.msh")
gecko.box_geometry({ margin = 0 })
gecko.classify_node({ 0, 256, 512, 768 }, 1, 201)
gecko.classify_node({ 1024, 1280, 1536, 1792 }, 1, 202)
gecko.split_sheet(2048, 1 / 2)

-- Nothing to smooth before there is a mesh, and the message says so.
local ok, why = pcall(gecko.smooth_mesh, { rounds = 5 })
assert(not ok and tostring(why):find("no mesh"), "smoothed a mesh that is not there: " .. tostring(why))

gecko.mesh({ segments = 8 })
-- The cells in the best band of the histogram. The worst ones, where a
-- corner of the box went round onto a rim, are as the circle makes them.
local function good(q)
  return q.histogram[#q.histogram]
end
local before = gecko.quality()
local blocks = gecko.stats().nodes

gecko.smooth_mesh({ rounds = 10, share = 0.5 })
local after = gecko.quality()
assert(after.min > before.min, string.format("the worst cell went from %.3f to %.3f", before.min, after.min))
assert(good(after) > good(before), good(before) .. " good cells before, " .. good(after) .. " after")
assert(gecko.stats().nodes == blocks, "the blocking changed")

-- Every node on the wall is still on it: radius 1, along z.
local file = SCRATCH .. "/smoothed.vtk"
gecko.export_vtk(file)
local text = io.open(file):read("a")
local count = tonumber(text:match("POINTS (%d+)"))
local body = text:match("POINTS %d+ %a+\n(.-)\nCELLS")
local outside = 0
for x, y in body:gmatch("(%S+) (%S+) %S+") do
  local r = math.sqrt(tonumber(x) ^ 2 + tonumber(y) ^ 2)
  assert(r < 1 + 1e-6, "a node went through the wall, at radius " .. r)
  if r > 1 - 1e-6 then
    outside = outside + 1
  end
end
assert(count > 0 and outside > 0, "no node on the wall to check")

-- One step back is the mesh as it was meshed.
gecko.undo()
local back = gecko.quality()
assert(math.abs(back.min - before.min) < 1e-12 and good(back) == good(before), "undo did not give the mesh back")
