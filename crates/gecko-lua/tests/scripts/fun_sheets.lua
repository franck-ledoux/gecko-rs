-- A fun sheet: a layer of blocks along surfaces of the model, at one
-- distance from them. The cylinder of radius 1 and height 2, exact, boxed,
-- its box's corners on the two rims: one block, its sides on the wall.

local GCAD = FIXTURES .. "/../../../gecko-geom/tests/data/cylinder.gcad"

local function rimmed()
  gecko.reset()
  gecko.load_cad(GCAD)
  gecko.box_geometry{ margin = 0 }
  for _, z in ipairs({ 0, 2 }) do
    local rim = gecko.closest({ 1, 0, z }).curve
    local four = {}
    for _, node in ipairs(gecko.nodes()) do
      if math.abs(node.pos[3] - z) < 0.5 then four[#four + 1] = node.id end
    end
    gecko.classify_node(four, 1, rim.tag)
  end
  return gecko.closest({ 1, 0, 1 }).surface.tag, gecko.closest({ 0.5, 0, 2 }).surface.tag
end

-- Along the wall: its four faces, each a new block.
local wall, top = rimmed()
local said = gecko.fun_sheet{ surfaces = { wall } }
assert(said:find("1-fun sheet along S" .. wall .. ": 4 faces", 1, true), said)
assert(gecko.stats().blocks == 5, "the block and four along the wall")

-- Every node drawn in is one distance from the wall: the same radius.
local radius
for _, node in ipairs(gecko.nodes()) do
  local r = math.sqrt(node.pos[1] ^ 2 + node.pos[2] ^ 2)
  if math.abs(r - 1) > 1e-6 then
    radius = radius or r
    assert(math.abs(r - radius) < 1e-9, "a node at " .. r .. ", another at " .. radius)
  end
end
assert(radius and radius < 1, "nodes drawn in")

-- Thicker: `share` of the blocks behind, a third by default.
rimmed()
gecko.fun_sheet{ surfaces = { wall }, share = 0.4 }
for _, node in ipairs(gecko.nodes()) do
  local r = math.sqrt(node.pos[1] ^ 2 + node.pos[2] ^ 2)
  if math.abs(r - 1) > 1e-6 then
    assert(math.abs((1 - r) / (1 - radius) - 1.2) < 1e-9, "0.4, not a third: r = " .. r)
  end
end
assert(gecko.script():find("gecko.fun_sheet{ surfaces = {" .. wall .. "}, share = 0.4 }", 1, true),
  gecko.script())

-- Half is too thick for one block: its corners, drawn in from two sides
-- at once, would meet on the axis and come out of it anywhere — four of
-- the five blocks inside out, every node at the right radius. It is laid
-- thinner, and says so.
rimmed()
local said = gecko.fun_sheet{ surfaces = { wall }, share = 0.5 }
assert(said:find("thinner than 0.7071 so that no block turns inside out", 1, true), said)
assert(gecko.blocking().summary.inverted_blocks == 0, said)

-- Along the wall and the top together: one sheet turning the corner.
rimmed()
said = gecko.fun_sheet{ surfaces = { wall, top } }
assert(said:find("5 faces", 1, true), said)
assert(gecko.stats().blocks == 6)

-- Along nothing the blocking is on: refused, and nothing changes.
rimmed()
local ok, err = pcall(gecko.fun_sheet, { surfaces = { 42 } })
assert(not ok and tostring(err):find("no face of the blocking is on S42", 1, true), tostring(err))
assert(gecko.stats().blocks == 1)

-- A 2-fun sheet: an L of three unit cubes (step.gcad), the sheet along the
-- bottom of the right one. The bottom goes on flush under the left cube,
-- so the sheet cannot end there: it turns up between the two cubes, the
-- only way on, and goes straight up to the floor of the step.
local STEP = FIXTURES .. "/../../../gecko-geom/tests/data/step.gcad"
gecko.reset()
gecko.load_cad(STEP)
for _, origin in ipairs({ { 0, 0, 0 }, { 1, 0, 0 }, { 0, 0, 1 } }) do
  gecko.create_cube{ origin = origin, size = 1 }
end
local function glue(axis, at, other)
  local pair = {}
  for _, face in ipairs(gecko.faces()) do
    if math.abs(face.center[axis] - at) < 1e-9 and face.center[other] < 1 then
      pair[#pair + 1] = face.id
    end
  end
  gecko.glue_faces(pair[1], pair[2])
end
glue(1, 1, 3)
glue(3, 1, 1)
gecko.classify()
local under = gecko.closest({ 1.5, 0.5, 0 }).surface.tag
said = gecko.fun_sheet{ surfaces = { under } }
assert(said:find("2-fun sheet along S" .. under .. ": 1 face and 1 through the blocks", 1, true), said)
gecko.mesh{ segments = 2 }
assert(gecko.quality().inverted == 0)

-- A pair of 3-fun sheets: two cubes side by side (twin.gcad), every face of
-- each kept. Under the box, the curve where the two bottoms meet flush;
-- round it, a sheet either side of the face between the cubes, the two
-- touching all along it.
gecko.reset()
gecko.load_cad(FIXTURES .. "/../../../gecko-geom/tests/data/twin.gcad")
gecko.create_cube{ origin = { 0, 0, 0 }, size = 1 }
gecko.create_cube{ origin = { 1, 0, 0 }, size = 1 }
local between = {}
for _, face in ipairs(gecko.faces()) do
  if math.abs(face.center[1] - 1) < 1e-9 then between[#between + 1] = face.id end
end
gecko.glue_faces(between[1], between[2])
gecko.classify()
local flat = gecko.closest({ 1, 0.5, 0 }).curve.tag
said = gecko.fun_sheet{ curves = { flat } }
assert(said:find("a pair of 3-fun sheets round C" .. flat .. ": 1 face between them", 1, true), said)
assert(gecko.stats().blocks == 4)
-- Round the box's own edge, one block holds both sides: no pair.
local box_edge = gecko.closest({ 0, 0.5, 0 }).curve.tag
ok, err = pcall(gecko.fun_sheet, { curves = { box_edge } })
assert(not ok and tostring(err):find("one block round it", 1, true), tostring(err))
