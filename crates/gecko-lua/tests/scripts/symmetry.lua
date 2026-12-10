-- A half model: the vehicle and the far field cut in two by a plane of
-- symmetry. `dome.msh`: the vehicle, a hemisphere of radius 1 standing on
-- the plane y = 0, is surface 4; the far field, one of radius 5, surface 1;
-- the plane between them surfaces 2 (x < 0) and 3 (x > 0). Curves 7 and 8
-- are the vehicle's foot, 2 and 4 the far field's, 5 and 6 the plane's
-- seams along z; points 3 and 4 at (0, 0, +-1), 1 and 2 at (0, 0, +-5).
gecko.load_geometry(FIXTURES .. "/dome.msh")

-- The box round the vehicle, four by four by four, its outside put on it:
-- its bottom, on the plane, has its rim on the vehicle's foot and the
-- rest on nothing, inside the vehicle.
gecko.box_geometry({ surfaces = { 4 }, margin = 0 })
local function halve(axis)
  local at = {}
  for _, n in ipairs(gecko.nodes()) do
    at[n.id] = n.pos
  end
  local low = { -1, 0, -1 }
  local cuts = {}
  for _, e in ipairs(gecko.edges()) do
    local p, q = at[e.nodes[1]], at[e.nodes[2]]
    local along = true
    for k = 1, 3 do
      if k ~= axis and (math.abs(p[k] - q[k]) > 1e-9 or math.abs(p[k] - low[k]) > 1e-9) then
        along = false
      end
    end
    if along then
      cuts[#cuts + 1] = e.id
    end
  end
  for _, e in ipairs(cuts) do
    gecko.split_sheet(e, 0.5)
  end
end
for axis = 1, 3 do
  halve(axis)
  halve(axis)
end
local function zero(x)
  return math.abs(x) < 1e-9
end
for _, n in ipairs(gecko.nodes()) do
  local p = n.pos
  local rim = zero(math.abs(p[1]) - 1) or zero(math.abs(p[3]) - 1)
  if zero(p[2]) then
    if rim then
      if zero(p[1]) then
        gecko.classify_node({ n.id }, 0, p[3] > 0 and 3 or 4)
      else
        gecko.classify_node({ n.id }, 1, p[1] < 0 and 7 or 8)
      end
    end
  elseif rim or zero(p[2] - 1) then
    gecko.classify_node({ n.id }, 2, 4)
  end
end

-- The plane has to be one.
local ok, why = pcall(gecko.aero_block, { vehicle = { 4 }, far = { 1 }, symmetry = { 1 }, first = 0.1 })
assert(not ok and tostring(why):find("in one plane"), tostring(why))

local said = gecko.aero_block({
  vehicle = { 4 }, far = { 1 }, symmetry = { 2, 3 }, layers = 3, first = 0.1, resolution = 32,
})
-- The front: four sides of 16 faces and a top of 16.
assert(gecko.stats().blocks == 3 * 80, "blocks: " .. gecko.stats().blocks .. "; " .. said)

-- Every node on the plane is on it, and on what it should be: on the far
-- field's rim at the last layer, on the plane's seams along z, and
-- elsewhere on the plane's halves.
local planar = { [2] = true, [3] = true }
for _, n in ipairs(gecko.nodes()) do
  local p = n.pos
  if zero(p[2]) and math.sqrt(p[1] ^ 2 + p[3] ^ 2) > 1 + 1e-6 then
    assert(n.on, "a node on the plane on nothing, at " .. p[1] .. ", " .. p[3])
    local r = math.sqrt(p[1] ^ 2 + p[3] ^ 2)
    if r > 4.9 then
      assert(n.on.dim <= 1, "a node on the far field's rim on " .. n.on.dim .. ":" .. n.on.tag)
    elseif math.abs(p[1]) < 1e-6 then
      assert(n.on.dim == 1 and (n.on.tag == 5 or n.on.tag == 6), "a node on a seam on " .. n.on.dim .. ":" .. n.on.tag)
    else
      assert(n.on.dim == 2 and planar[n.on.tag], "a node on the plane on " .. n.on.dim .. ":" .. n.on.tag)
      assert((p[1] < 0) == (n.on.tag == 2), "a node on the wrong half of the plane, at x = " .. p[1])
    end
  end
  assert(p[2] > -1e-9, "a node below the plane, at y = " .. p[2])
end
-- The faces on it: one a layer for each of the front's 16 edges there.
local on_plane = 0
for _, f in ipairs(gecko.faces()) do
  if zero(f.center[2]) then
    assert(f.on and f.on.dim == 2 and planar[f.on.tag], "a face in the plane on " .. tostring(f.on and f.on.tag))
    on_plane = on_plane + 1
  end
end
assert(on_plane == 3 * 16, on_plane .. " faces on the plane")

-- The field is the whole model's, the plane a mirror: round a hemisphere
-- in a hemisphere, the middle layer is a hemisphere too — on the plane as
-- off it.
local low, high = math.huge, 0
for _, n in ipairs(gecko.nodes()) do
  local r = math.sqrt(n.pos[1] ^ 2 + n.pos[2] ^ 2 + n.pos[3] ^ 2)
  if r > 1.3 and r < 4.7 then
    low, high = math.min(low, r), math.max(high, r)
  end
end
assert(high - low < 0.05, "the middle layer from radius " .. low .. " to " .. high)

-- The mesh stays on its side of the plane, and is sound — curved too.
gecko.mesh({ segments = 2 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out")
local file = SCRATCH .. "/dome.vtk"
gecko.export_vtk(file)
local reading = 0
for line in io.lines(file) do
  local count = line:match("^POINTS (%d+)")
  if count then
    reading = tonumber(count)
  elseif reading > 0 then
    local _, y = line:match("^(%S+) (%S+) (%S+)$")
    assert(tonumber(y) > -1e-9, "a point of the mesh below the plane, at y = " .. y)
    reading = reading - 1
  end
end
gecko.set_degree(3)
gecko.mesh({ segments = 2 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out, curved")
-- In the plane, the first layer's top is curved as the vehicle's foot
-- is, a tenth out: its points at radius 1.1, where its chords would dip
-- to 1.08.
gecko.export_vtk(file)
local low = math.huge
reading = 0
for line in io.lines(file) do
  local count = line:match("^POINTS (%d+)")
  if count then
    reading = tonumber(count)
  elseif reading > 0 then
    local x, y, z = line:match("^(%S+) (%S+) (%S+)$")
    local r = math.sqrt(tonumber(x) ^ 2 + tonumber(z) ^ 2)
    if math.abs(tonumber(y)) < 1e-9 and r > 1.07 and r < 1.13 then
      low = math.min(low, r)
    end
    reading = reading - 1
  end
end
assert(low > 1.09, "the first layer's top in the plane at radius " .. low)

-- The half mirrored across the plane into the whole, and made symmetric
-- about it: the plane the dome was cut along is listed as a cut. Graded
-- off the vehicle this time — the edges going up in the plane are their
-- own images, graded from the vehicle.
-- Back to the box round the vehicle, before the blocks round it.
for _ = 1, 4 do
  if gecko.stats().blocks == 64 then
    break
  end
  gecko.undo()
end
assert(gecko.stats().blocks == 64 and gecko.stats().degree == 1, "back to the box")
local cut
for _, p in ipairs(gecko.symmetry_planes()) do
  if p.kind == "cut" then
    cut = p.number
  end
end
said = gecko.aero_block({
  vehicle = { 4 }, far = { 1 }, symmetry = { 2, 3 }, layers = 3, first = 0.1, resolution = 32, wall = 0.01,
})
local half = gecko.stats().blocks
said = gecko.mirror(cut)
assert(gecko.stats().blocks == 2 * half, said)
assert(said:find("the images on nothing: the model stops at this plane"), said)
-- In the plane, between the vehicle's foot and the far field's rim, the
-- nodes are inside the whole now: off the plane's halves and its seams.
for _, n in ipairs(gecko.nodes()) do
  local r = math.sqrt(n.pos[1] ^ 2 + n.pos[3] ^ 2)
  if zero(n.pos[2]) and r > 1 + 1e-6 and r < 4.9 then
    assert(n.on == nil, "a node inside on " .. tostring(n.on and (n.on.dim .. ":" .. n.on.tag)))
  end
end
-- Its nodes on the vehicle, and their images on nothing — there is no
-- model below the plane — are as symmetric as the model lets them be.
said = gecko.symmetrize(cut)
assert(said:find("made symmetric about"), said)
for _, n in ipairs(gecko.nodes()) do
  if n.pos[2] < -1e-9 then
    assert(n.on == nil, "an image below the plane on " .. tostring(n.on and n.on.tag))
  end
end
-- And the mesh too, to the last digit.
gecko.mesh({ segments = 2 })
said = gecko.symmetrize_mesh(cut)
assert(said:find("the mesh made symmetric"), said)
