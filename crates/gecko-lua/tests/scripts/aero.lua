-- Blocking the fluid between a vehicle and the far field, layer by layer.
--
-- `spheres.msh`: a sphere of radius 1, surface 1, the vehicle; and one of
-- radius 5, surface 2, the far field round it.
local function radius(p)
  return math.sqrt(p[1] ^ 2 + p[2] ^ 2 + p[3] ^ 2)
end

-- What a script can be refused for, before anything is laid.
gecko.load_geometry(FIXTURES .. "/spheres.msh")
local ok, why = pcall(gecko.export_fields, SCRATCH .. "/fields.vtk")
assert(not ok and tostring(why):find("no fields"), tostring(why))
ok, why = pcall(gecko.aero_block, { vehicle = { 1 }, far = { 2 }, first = 0.1 })
assert(not ok and tostring(why):find("no face is on the vehicle"), tostring(why))

-- The box round the vehicle cut four times along each axis, and its outside
-- put on the vehicle: a cube-sphere of four by four quadrangles a side —
-- fine enough for a first layer a tenth thick, the vehicle bulging by much
-- less than that between two nodes.
gecko.box_geometry({ surfaces = { 1 }, margin = 0 })
local function halve(axis)
  -- Every edge along the axis on the box's corner line, cut in two.
  local at = {}
  for _, n in ipairs(gecko.nodes()) do
    at[n.id] = n.pos
  end
  local cuts = {}
  for _, e in ipairs(gecko.edges()) do
    local p, q = at[e.nodes[1]], at[e.nodes[2]]
    local along = true
    for k = 1, 3 do
      if k ~= axis and (math.abs(p[k] - q[k]) > 1e-9 or math.abs(p[k] + 1) > 1e-9) then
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
assert(gecko.stats().blocks == 64, "a box of four by four by four: " .. gecko.stats().blocks)
local outside = {}
for _, f in ipairs(gecko.faces()) do
  local c = f.center
  if math.abs(math.abs(c[1]) - 1) < 1e-9 or math.abs(math.abs(c[2]) - 1) < 1e-9 or math.abs(math.abs(c[3]) - 1) < 1e-9 then
    outside[#outside + 1] = f.id
  end
end
assert(#outside == 96, #outside .. " faces outside")
gecko.classify_face(outside, 2, 1, { down = true })
ok, why = pcall(gecko.aero_block, { vehicle = { 1 }, far = { 2 }, layers = 1, first = 0.1 })
assert(not ok and tostring(why):find("at least two layers"), tostring(why))

local said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1 })
assert(not said:find("bulges"), said)
-- The box is inside the vehicle and goes; three shells of 96 blocks stay.
assert(gecko.stats().blocks == 3 * 96, "three shells of 96 blocks: " .. gecko.stats().blocks)

-- Four spheres of nodes: the vehicle, the first layer a tenth out — of the
-- facets, which sit a little inside the sphere — the middle one halfway
-- out in the share of the way, and the far field.
local shells = { 1.0, 1.095, 2.99, 5.0 }
-- Exact on the vehicle, the first layer and the far field; the middle one
-- is where the grid put it, within its interpolation.
local within = { 0.02, 0.02, 0.05, 0.02 }
local count = { 0, 0, 0, 0 }
for _, n in ipairs(gecko.nodes()) do
  local r = radius(n.pos)
  local found = false
  for k, want in ipairs(shells) do
    if math.abs(r - want) < within[k] then
      count[k] = count[k] + 1
      found = true
    end
  end
  assert(found, "a node at radius " .. r)
end
for k = 1, 4 do
  assert(count[k] == 98, count[k] .. " nodes at radius " .. shells[k])
end
-- The vehicle's faces are on it still, and the last layer's on the far
-- field.
for _, f in ipairs(gecko.faces()) do
  local r = radius(f.center)
  if r > 4.5 then
    assert(f.on and f.on.tag == 2, "a face of the far field on " .. tostring(f.on and f.on.tag))
  elseif r < 1.0 then
    assert(f.on and f.on.tag == 1, "a face of the vehicle on " .. tostring(f.on and f.on.tag))
  end
end

gecko.mesh({ segments = 4 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out")

-- Every point of the mesh, from the file it is written to.
local function points()
  local file = SCRATCH .. "/aero.vtk"
  gecko.export_vtk(file)
  local out, reading = {}, 0
  for line in io.lines(file) do
    local count = line:match("^POINTS (%d+)")
    if count then
      reading = tonumber(count)
    elseif reading > 0 then
      local x, y, z = line:match("^(%S+) (%S+) (%S+)$")
      out[#out + 1] = { tonumber(x), tonumber(y), tonumber(z) }
      reading = reading - 1
    end
  end
  return out
end
-- How many points of the mesh are within a quarter of a hundredth of the
-- vehicle: with the cells across the first layer all the same, those on
-- it and no others — the nearest off it are a hundredth out or more.
local function hugging()
  local count = 0
  for _, p in ipairs(points()) do
    if radius(p) < 1.2 and gecko.closest(p, { dim = 2, tag = 1 }).distance < 0.0025 then
      count = count + 1
    end
  end
  return count
end
local on_it = hugging()
assert(on_it > 0)

-- Graded from the wall, the first cell two thousandths thick: a point off
-- the vehicle that close for every point on it.
gecko.undo()
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1, wall = 0.002 })
gecko.mesh({ segments = 4 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out")
assert(hugging() == 2 * on_it, hugging() .. " points hug the vehicle, not " .. 2 * on_it)
ok, why = pcall(gecko.aero_block, { vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1, wall = 0.1 })
assert(not ok and tostring(why):find("thinner than the first layer"), tostring(why))

-- The fields it was steered by, for ParaView.
local wrote = gecko.export_fields(SCRATCH .. "/fields.vtk")
assert(wrote:find("bytes written"), wrote)
local head = io.open(SCRATCH .. "/fields.vtk"):read("l")
assert(head == "# vtk DataFile Version 3.0", head)

-- A patch rather than blocks: one face on top of the vehicle, wound
-- however it was, laid upwards all the same — towards the fluid.
gecko.reset()
gecko.load_geometry(FIXTURES .. "/spheres.msh")
local s = 0.5
local z = math.sqrt(1 - 2 * s * s)
gecko.add_face({ { -s, -s, z }, { -s, s, z }, { s, s, z }, { s, -s, z } }) -- wound downwards
ids = {}
for _, f in ipairs(gecko.faces()) do
  ids[#ids + 1] = f.id
end
gecko.classify_face(ids, 2, 1, { down = true })
-- The face is flat and the vehicle bulges 0.29 above it in the middle:
-- the first layer has to be thicker than that, or its cells fold — and
-- the message says so when it is not.
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 2, first = 0.2 })
assert(said:find("bulges up to 0.2"), said)
gecko.undo()
gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 2, first = 0.5 })
assert(gecko.stats().blocks == 2, "a column of two blocks: " .. gecko.stats().blocks)
for _, n in ipairs(gecko.nodes()) do
  assert(n.pos[3] > 0.5, "a node below the patch, at " .. n.pos[3])
end
gecko.mesh({ segments = 2 })
assert(gecko.quality().inverted == 0, "cells inside out")

-- A cylinder, whose rims fold the front by a right angle all the way
-- round: `drum.msh` is a cylinder of radius one and height two, surface 1,
-- in a sphere of radius 6, surface 2. The box round it cut four times
-- along each axis, its outside put on it: the box's top and bottom edges
-- go onto the rims, sixteen edges a rim.
gecko.reset()
gecko.load_geometry(FIXTURES .. "/drum.msh")
gecko.box_geometry({ surfaces = { 1 }, margin = 0 })
for axis = 1, 3 do
  halve(axis)
  halve(axis)
end
outside = {}
for _, f in ipairs(gecko.faces()) do
  local c = f.center
  if math.abs(math.abs(c[1]) - 1) < 1e-9 or math.abs(math.abs(c[2]) - 1) < 1e-9 or math.abs(math.abs(c[3]) - 1) < 1e-9 then
    outside[#outside + 1] = f.id
  end
end
assert(#outside == 96, #outside .. " faces outside")
gecko.classify_face(outside, 2, 1, { down = true })

-- Without the patterns: a block a face, layer after layer.
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 4, first = 0.05, insertions = false })
assert(not said:find("folds"), said)
assert(gecko.stats().blocks == 4 * 96, "four shells of 96 blocks: " .. gecko.stats().blocks)
gecko.undo()

-- With them: on the second layer, a block on each of the 32 edges of the
-- rims, which puts two more faces on the front for each — so 64 more
-- blocks on each of the two layers after.
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 4, first = 0.05 })
local _, corners = said:gsub("a corner round a loop of 16 edges", "")
assert(corners == 2, said)
assert(gecko.stats().blocks == 96 + (96 + 32) + 2 * (96 + 64), "blocks: " .. gecko.stats().blocks)
for _, b in ipairs(gecko.blocking().blocks) do
  assert(b.jacobian > 0.1, "block " .. b.id .. " has a corner of " .. b.jacobian)
end
-- The far field still takes the whole of the last layer.
for _, f in ipairs(gecko.faces()) do
  if radius(f.center) > 5.5 then
    assert(f.on and f.on.tag == 2, "a face of the far field on " .. tostring(f.on and f.on.tag))
  end
end

-- A box: `crate.msh` is a cube of side two, surface 1, in a sphere of
-- radius 6, surface 2. The box round it, cut the same, is on it face for
-- face, and every edge of it is a corner: paths of corners, four edges
-- long, meeting three at a time at its eight corners.
gecko.reset()
gecko.load_geometry(FIXTURES .. "/crate.msh")
gecko.box_geometry({ surfaces = { 1 }, margin = 0 })
for axis = 1, 3 do
  halve(axis)
  halve(axis)
end
outside = {}
for _, f in ipairs(gecko.faces()) do
  local c = f.center
  if math.abs(math.abs(c[1]) - 1) < 1e-9 or math.abs(math.abs(c[2]) - 1) < 1e-9 or math.abs(math.abs(c[3]) - 1) < 1e-9 then
    outside[#outside + 1] = f.id
  end
end
gecko.classify_face(outside, 2, 1, { down = true })
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 4, first = 0.05 })
assert(said:find("corners along 48 edges, meeting three at a time at 8 nodes", 1, true), said)
-- A block on each of the 48 edges and the 8 corners, on the second layer:
-- the front then has two more faces an edge and three a corner.
local grown = 96 + 2 * 48 + 3 * 8
assert(gecko.stats().blocks == 96 + (96 + 48 + 8) + 2 * grown, "blocks: " .. gecko.stats().blocks)
for _, b in ipairs(gecko.blocking().blocks) do
  assert(b.jacobian > 0.1, "block " .. b.id .. " has a corner of " .. b.jacobian)
end
for _, f in ipairs(gecko.faces()) do
  if radius(f.center) > 5.5 then
    assert(f.on and f.on.tag == 2, "a face of the far field on " .. tostring(f.on and f.on.tag))
  end
end
