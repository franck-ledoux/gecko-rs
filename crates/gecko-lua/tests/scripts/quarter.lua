-- A quarter model: the vehicle and the far field cut by two planes of
-- symmetry, y = 0 and z = 0. `quarter.msh`: the vehicle, a quarter of a
-- sphere of radius 1, is surface 4; the far field, a quarter of one of
-- radius 5, surface 1; the plane y = 0 surface 2, the plane z = 0 surface 3.
-- The vehicle meets y = 0 along curves 7 (x < 0) and 8 (x > 0), z = 0 along
-- curve 9; the two planes meet along curves 5 and 6; points 4 and 5 at
-- (±1, 0, 0), 6 at (0, 0, 1).
gecko.load_geometry(FIXTURES .. "/quarter.msh")

-- The box round the vehicle, four by four by four, its outside put on it:
-- its bottom and its back, on the planes, have their rims on the vehicle's
-- feet and the rest on nothing, inside the vehicle.
gecko.box_geometry({ surfaces = { 4 }, margin = 0 })
local low = { -1, 0, 0 }
local function halve(axis)
  local at = {}
  for _, n in ipairs(gecko.nodes()) do
    at[n.id] = n.pos
  end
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
  local onx = zero(math.abs(p[1]) - 1)
  if zero(p[2]) and zero(p[3]) then
    if onx then
      gecko.classify_node({ n.id }, 0, p[1] < 0 and 5 or 4)
    end
  elseif zero(p[2]) then
    if zero(p[1]) and zero(p[3] - 1) then
      gecko.classify_node({ n.id }, 0, 6)
    elseif onx or zero(p[3] - 1) then
      gecko.classify_node({ n.id }, 1, p[1] < 0 and 7 or 8)
    end
  elseif zero(p[3]) then
    if onx or zero(p[2] - 1) then
      gecko.classify_node({ n.id }, 1, 9)
    end
  elseif onx or zero(p[2] - 1) or zero(p[3] - 1) then
    gecko.classify_node({ n.id }, 2, 4)
  end
end

local said = gecko.aero_block({
  vehicle = { 4 }, far = { 1 }, symmetry = { 2, 3 }, layers = 3, first = 0.1, resolution = 32,
})
-- The front: the box's three sides off the planes, 64 faces.
assert(gecko.stats().blocks == 3 * 64, "blocks: " .. gecko.stats().blocks .. "; " .. said)
-- Every node on a plane on it, and on what it should be: where the two
-- planes meet, on their curves; on the far field's rim at the last layer.
local bad = 0
for _, n in ipairs(gecko.nodes()) do
  local p = n.pos
  local r = math.sqrt(p[1] ^ 2 + p[2] ^ 2 + p[3] ^ 2)
  assert(p[2] > -1e-9 and p[3] > -1e-9, "a node below a plane, at " .. p[2] .. ", " .. p[3])
  if r > 1 + 1e-6 and (zero(p[2]) or zero(p[3])) then
    if not n.on then
      bad = bad + 1
    elseif zero(p[2]) and zero(p[3]) then
      assert(n.on.dim <= 1 and (n.on.dim == 0 or n.on.tag == 5 or n.on.tag == 6),
        "a node where the planes meet on " .. n.on.dim .. ":" .. n.on.tag)
    elseif r < 4.9 then
      assert(n.on.dim == 2 and n.on.tag == (zero(p[2]) and 2 or 3) or n.on.dim == 1,
        "a node on a plane on " .. n.on.dim .. ":" .. n.on.tag)
    end
  end
end
assert(bad == 0, bad .. " nodes on a plane on nothing")

-- The field is the whole model's, both planes mirrors: round a sphere the
-- middle layer is a sphere too, on the planes and where they meet as
-- elsewhere — a wall would bend it.
local lowest, highest = math.huge, 0
for _, n in ipairs(gecko.nodes()) do
  local r = math.sqrt(n.pos[1] ^ 2 + n.pos[2] ^ 2 + n.pos[3] ^ 2)
  if r > 1.3 and r < 4.7 then
    lowest, highest = math.min(lowest, r), math.max(highest, r)
  end
end
assert(highest - lowest < 0.05, "the middle layer from radius " .. lowest .. " to " .. highest)

-- Sound, straight and curved.
gecko.mesh({ segments = 2 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out")
gecko.set_degree(3)
gecko.mesh({ segments = 2 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out, curved")

-- Planes of symmetry have to be at right angles: the far field is no plane.
gecko.reset()
gecko.load_geometry(FIXTURES .. "/quarter.msh")
local ok, why = pcall(gecko.aero_block, { vehicle = { 4 }, far = { 1 }, symmetry = { 2, 1 }, first = 0.1 })
assert(not ok and tostring(why):find("surface 1 is not in one plane"), tostring(why))
