-- Pillowing: docs/user-guide/pillowing.md.
local L = dofile("lib.lua")
local DATA = "../../crates/gecko-geom/tests/data/"
local ISO = { view = { 1, -1.4, 1.1 } }

local function faces_where(test)
  local out = {}
  for _, f in ipairs(gecko.faces()) do
    if test(f.center) then out[#out + 1] = { f.id, f.block } end
  end
  return out
end

-- One face of a cube: two blocks.
gecko.reset()
gecko.create_cube{ origin = { 0, 0, 0 }, size = 1 }
print(gecko.pillow(faces_where(function(c) return c[3] > 0.99 end)))
L.shot("pillow-one-face", ISO)

-- All six faces: the cube drawn in, inside a shell of six; in section.
gecko.reset()
gecko.create_cube{ origin = { 0, 0, 0 }, size = 1 }
print(gecko.pillow(faces_where(function() return true end)))
L.shot("pillow-six-faces", { view = "front", cut = { 0, -1, 0, -0.5 } })

-- The top of a slab of nine.
gecko.reset()
L.grid(3, 3, 1)
print(gecko.pillow(faces_where(function(c) return c[3] > 0.99 end)))
L.shot("pillow-slab-iso", ISO)
L.shot("pillow-slab", { view = "front", cut = { 0, -1, 0, -1.5 } })

-- Two blocks of a slab picked: the layer round them, with their outer
-- faces and without; from above, and in section.
local function two(outer)
  gecko.reset()
  L.grid(3, 3, 1)
  -- the middle block and the one in front of it
  local mid, front = L.face({ 1.5, 1.5, 1 }).block, L.face({ 1.5, 0.5, 1 }).block
  print(gecko.pillow_blocks({ mid, front }, { outer = outer }))
end
two(true)
L.shot("pillow-blocks-outer", { view = "top", cut = { 0, 0, 1, 0.5 } })
two(false)
L.shot("pillow-blocks-inner", { view = "top", cut = { 0, 0, 1, 0.5 } })

-- Inside the model: the face between two cubes, the layer between them.
gecko.reset()
L.grid(2, 1, 1)
local between = L.face({ 1, 0.5, 0.5 })
print(gecko.pillow({ { between.id, between.block } }))
L.shot("pillow-inside", { view = "front", cut = { 0, -1, 0, -0.5 } })

-- On the geometry: the top of a box round a cylinder, its corners on the
-- rims. The four corners drawn in slide down the wall; the copies left
-- on the top keep the rim.
gecko.reset()
gecko.load_cad(DATA .. "cylinder.gcad")
gecko.box_geometry{ margin = 0 }
for _, z in ipairs({ 0, 2 }) do
  local rim = gecko.closest({ 1, 0, z }).curve
  local four = {}
  for _, node in ipairs(gecko.nodes()) do
    if math.abs(node.pos[3] - z) < 0.5 then four[#four + 1] = node.id end
  end
  gecko.classify_node(four, 1, rim.tag)
end
print(gecko.pillow(faces_where(function(c) return c[3] > 1.99 end)))
L.shot("pillow-cylinder-top", { view = { 1, -1.4, 0.8 }, show = { "geometry", "blocks" } })
