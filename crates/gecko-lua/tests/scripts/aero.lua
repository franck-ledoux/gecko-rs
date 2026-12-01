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

-- And on through the layers beyond: down the line of points out along the
-- diagonal from the box's corner — four cells a layer — the second
-- layer's first cell as long as the last one under it, where layers spaced
-- evenly beyond the first would make a jump of ten times. Not the third's:
-- its four cells, going on from the second's last of 1.2, would shrink
-- outwards; they are even instead.
local function line()
  local out = {}
  for _, p in ipairs(points()) do
    local t = (p[1] + p[2] + p[3]) / 3
    local off = math.sqrt((p[1] - t) ^ 2 + (p[2] - t) ^ 2 + (p[3] - t) ^ 2)
    if t > 0.5 and off < 1e-3 then
      out[#out + 1] = radius(p)
    end
  end
  table.sort(out)
  return out
end
local r = line()
assert(#r == 13, #r .. " points along the diagonal")
local function grows(at)
  return (r[at + 1] - r[at]) / (r[at] - r[at - 1])
end
assert(math.abs(grows(5) - 1) < 0.1, "a cell " .. grows(5) .. " times the one under it, at " .. r[5])
for at = 10, 12 do
  assert(math.abs(grows(at) - 1) < 0.01, "the third layer's cells uneven, at " .. r[at])
end
ok, why = pcall(gecko.aero_block, { vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1, wall = 0.1 })
assert(not ok and tostring(why):find("thinner than the first layer"), tostring(why))

-- How many cells across each layer, from the vehicle out: eight, twelve
-- and four, the vehicle's faces in four by four. Enough of them in the
-- second that its last is thinner than the third's even cells: the
-- grading goes on unbroken across both tops.
gecko.undo()
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1, wall = 0.002, segments = { 8, 12, 4 } })
gecko.mesh({ segments = 4 })
assert(gecko.quality().cells == 96 * 16 * 24, gecko.quality().cells .. " cells")
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out")
r = line()
assert(#r == 25, #r .. " points along the diagonal")
for _, top in ipairs({ 9, 21 }) do
  assert(math.abs(grows(top) - 1) < 0.1, "a cell " .. grows(top) .. " times the one under it, at " .. r[top])
end

-- The first cell of each layer told: the second's a twentieth, where it
-- would otherwise go on from the first's last of 0.067. The third's goes
-- on from the second's, or would: its cells would shrink, and are even.
gecko.undo()
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1, wall = { 0.002, 0.05 } })
assert(not said:find("as thick as the layer"), said)
gecko.mesh({ segments = 4 })
r = line()
assert(math.abs((r[6] - r[5]) / 0.05 - 1) < 0.1, "the second layer's first cell " .. r[6] - r[5])
assert(math.abs(grows(11) - 1) < 0.01, "the third layer's cells uneven, at " .. r[11])
-- A first cell as thick as its layer is said.
gecko.undo()
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1, wall = { 0.002, 5 } })
assert(said:find("first cell of layer 2, 5, is as thick as the layer"), said)
gecko.undo()
for _, bad in ipairs({
  { { wall = { 0.002, 0.1, 0.1, 0.1 } }, "at most" },
  { { wall = {} }, "at least one" },
  { { wall = { 0.002, -1 } }, "some thickness" },
  { { segments = { 4, 4, 4, 4 } }, "at most" },
  { { segments = { 4, 0 } }, "at least one cell" },
}) do
  local o = { vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1 }
  for k, v in pairs(bad[1]) do
    o[k] = v
  end
  ok, why = pcall(gecko.aero_block, o)
  assert(not ok and tostring(why):find(bad[2]), tostring(why))
end

-- Curved, the blocks are drawn as they are built: the block edges on the
-- sphere follow it, and a picture of them is not the straight one.
gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1 })
local function picture(name)
  gecko.render(SCRATCH .. "/" .. name, { view = "front", cut = { 0, -1, 0, 0 }, center = { 0.7, 0, 0.7 }, radius = 0.4, width = 200, height = 200 })
  local f = io.open(SCRATCH .. "/" .. name, "rb")
  local bytes = f:read("a")
  f:close()
  return bytes
end
local straight = picture("straight.png")
gecko.set_degree(3)
local curved = picture("curved.png")
gecko.set_degree(1)
assert(picture("again.png") == straight, "degree 1 drawn otherwise the second time")
assert(curved ~= straight, "the curved blocks drawn straight")

-- The fields it was steered by, for ParaView.
local wrote = gecko.export_fields(SCRATCH .. "/fields.vtk")
assert(wrote:find("bytes written"), wrote)
local head = io.open(SCRATCH .. "/fields.vtk"):read("l")
assert(head == "# vtk DataFile Version 3.0", head)

-- A front too coarse for the first layer: the box cut once each way, its
-- faces a quarter of the sphere's side, which bulges between their nodes
-- by more than the first layer is thick. Its top straight, its cells
-- fold; curved like the vehicle, they do not.
gecko.reset()
gecko.load_geometry(FIXTURES .. "/spheres.msh")
gecko.box_geometry({ surfaces = { 1 }, margin = 0 })
for axis = 1, 3 do
  halve(axis)
end
outside = {}
for _, f in ipairs(gecko.faces()) do
  local c = f.center
  if math.abs(math.abs(c[1]) - 1) < 1e-9 or math.abs(math.abs(c[2]) - 1) < 1e-9 or math.abs(math.abs(c[3]) - 1) < 1e-9 then
    outside[#outside + 1] = f.id
  end
end
assert(#outside == 24, #outside .. " faces outside")
gecko.classify_face(outside, 2, 1, { down = true })
said = gecko.aero_block({ vehicle = { 1 }, far = { 2 }, layers = 3, first = 0.1 })
assert(said:find("unless the blocks are curved"), said)
gecko.mesh({ segments = 4 })
assert(gecko.quality().inverted > 0, "a coarse front's straight first layer folds nowhere")
gecko.set_degree(3)
gecko.mesh({ segments = 4 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out, the layers curved")
gecko.set_degree(1)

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
-- round: `drum.msh` is a cylinder of radius one and height two — its side
-- surface 1, its top 2, its bottom 3, its rims curves 101 and 102 — in a
-- sphere of radius 6, surface 4. The box round it cut four times along each
-- axis, and each node of its outside put on what it covers: the box's top
-- and bottom edges go onto the rims, sixteen edges a rim, and its faces
-- follow their nodes.
--
-- The rims have to be curves of their own. A sharp edge inside one surface
-- is rounded off when the facets are read — nothing marks it — and the
-- mesh points near it go out onto the rounding, through a first layer as
-- thin as this one.
gecko.reset()
gecko.load_geometry(FIXTURES .. "/drum.msh")
gecko.box_geometry({ surfaces = { 1, 2, 3 }, margin = 0 })
for axis = 1, 3 do
  halve(axis)
  halve(axis)
end
-- Each node of the box's outside onto what `place` says it covers.
local function put_outside(place)
  for _, n in ipairs(gecko.nodes()) do
    local p = n.pos
    if math.max(math.abs(p[1]), math.abs(p[2]), math.abs(p[3])) > 1 - 1e-9 then
      local dim, tag = place(p)
      gecko.classify_node({ n.id }, dim, tag)
    end
  end
end
put_outside(function(p)
  local cap = math.abs(math.abs(p[3]) - 1) < 1e-9
  local rim = math.abs(math.abs(p[1]) - 1) < 1e-9 or math.abs(math.abs(p[2]) - 1) < 1e-9
  if cap and rim then
    return 1, p[3] > 0 and 102 or 101
  end
  if cap then
    return 2, p[3] > 0 and 2 or 3
  end
  return 2, 1
end)
local onto = 0
for _, f in ipairs(gecko.faces()) do
  if f.on and f.on.dim == 2 then
    onto = onto + 1
  end
end
assert(onto == 96, onto .. " faces on the drum")

-- Without the patterns: a block a face, layer after layer.
said = gecko.aero_block({ vehicle = { 1, 2, 3 }, far = { 4 }, layers = 4, first = 0.05, insertions = false })
assert(not said:find("folds"), said)
assert(gecko.stats().blocks == 4 * 96, "four shells of 96 blocks: " .. gecko.stats().blocks)
gecko.undo()

-- With them: on the second layer, a block on each of the 32 edges of the
-- rims, which puts two more faces on the front for each — so 64 more
-- blocks on each of the two layers after.
said = gecko.aero_block({ vehicle = { 1, 2, 3 }, far = { 4 }, layers = 4, first = 0.05, wall = 0.002 })
local _, corners = said:gsub("a corner round a loop of 16 edges", "")
assert(corners == 2, said)
assert(gecko.stats().blocks == 96 + (96 + 32) + 2 * (96 + 64), "blocks: " .. gecko.stats().blocks)
for _, b in ipairs(gecko.blocking().blocks) do
  assert(b.jacobian > 0.1, "block " .. b.id .. " has a corner of " .. b.jacobian)
end
-- The far field still takes the whole of the last layer.
for _, f in ipairs(gecko.faces()) do
  if radius(f.center) > 5.5 then
    assert(f.on and f.on.tag == 4, "a face of the far field on " .. tostring(f.on and f.on.tag))
  end
end
-- And the mesh, graded from the wall, has no cell inside out.
gecko.mesh({ segments = 6 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out round the drum")
-- Curved, the layers too: round the rims, where the patterns put nodes
-- beside the field's way, each layer's top is the one under it moved.
gecko.set_degree(3)
gecko.mesh({ segments = 6 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out round the drum, curved")
gecko.set_degree(1)

-- A box: `crate.msh` is a cube of side two — its sides surfaces 1 to 6
-- (x-, x+, y-, y+, z-, z+), its edges curves 101 to 112, its corners points
-- 201 to 208 — in a sphere of radius 6, surface 7. The box round it, cut
-- the same, is on it node for node, and every edge of it is a corner:
-- paths of corners, four edges long, meeting three at a time at its eight
-- corners.
gecko.reset()
gecko.load_geometry(FIXTURES .. "/crate.msh")
gecko.box_geometry({ surfaces = { 1, 2, 3, 4, 5, 6 }, margin = 0 })
for axis = 1, 3 do
  halve(axis)
  halve(axis)
end
-- How many of a node's coordinates are on the cube's sides says what it
-- is on: three a corner, two an edge, one a side.
put_outside(function(p)
  local on = {}
  for k = 1, 3 do
    if math.abs(math.abs(p[k]) - 1) < 1e-9 then
      on[#on + 1] = k
    end
  end
  local function plus(k)
    return p[k] > 0 and 1 or 0
  end
  if #on == 3 then
    return 0, 201 + 4 * plus(1) + 2 * plus(2) + plus(3)
  end
  if #on == 2 then
    local axis = 6 - on[1] - on[2]
    return 1, 100 + 4 * (axis - 1) + 2 * plus(axis % 3 + 1) + plus((axis + 1) % 3 + 1) + 1
  end
  return 2, 2 * on[1] - (p[on[1]] < 0 and 1 or 0)
end)
said = gecko.aero_block({ vehicle = { 1, 2, 3, 4, 5, 6 }, far = { 7 }, layers = 4, first = 0.05, wall = 0.002 })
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
    assert(f.on and f.on.tag == 7, "a face of the far field on " .. tostring(f.on and f.on.tag))
  end
end
gecko.mesh({ segments = 6 })
assert(gecko.quality().inverted == 0, gecko.quality().inverted .. " cells inside out round the box")
