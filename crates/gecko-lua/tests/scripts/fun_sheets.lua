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
gecko.fun_sheet{ surfaces = { wall }, share = 0.5 }
for _, node in ipairs(gecko.nodes()) do
  local r = math.sqrt(node.pos[1] ^ 2 + node.pos[2] ^ 2)
  if math.abs(r - 1) > 1e-6 then
    assert(math.abs((1 - r) / (1 - radius) - 1.5) < 1e-9, "half, not a third: r = " .. r)
  end
end
assert(gecko.script():find("gecko.fun_sheet{ surfaces = {" .. wall .. "}, share = 0.5 }", 1, true),
  gecko.script())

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
