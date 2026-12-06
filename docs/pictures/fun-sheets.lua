-- Fun sheets: docs/user-guide/fun-sheets.md.
local L = dofile("lib.lua")
local DIR = "../tutorials/fun-sheets/"

-- A 1-fun sheet along a cylinder's wall: boxed, the box's corners on the
-- rims, then the layer.
local function rimmed()
  gecko.reset()
  gecko.load_cad(DIR .. "cylinder.gcad")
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
local wall, top = rimmed()
L.shot("fun-cylinder-before", { view = "top" })
gecko.fun_sheet{ surfaces = { wall } }
L.shot("fun-cylinder-wall", { view = "top" })
rimmed()
gecko.fun_sheet{ surfaces = { wall, top } }
L.shot("fun-cylinder-wall-top", { view = "front", cut = { 0, -1, 0, 0 } })

-- 2-fun sheets on the L of three cubes.
local function step()
  gecko.reset()
  gecko.load_cad(DIR .. "step.gcad")
  for _, origin in ipairs({ { 0, 0, 0 }, { 1, 0, 0 }, { 0, 0, 1 } }) do
    gecko.create_cube{ origin = origin, size = 1 }
  end
  L.weld()
  gecko.classify()
end
local VIEW = { view = "front", cut = { 0, -1, 0, -0.5 } }
step()
L.shot("fun-step", VIEW)
for _, case in ipairs({ { "fun-step-floor", { 11 } }, { "fun-step-right", { 13 } }, { "fun-step-left", { 9 } }, { "fun-step-bottom", { 9, 13 } } }) do
  step()
  print(gecko.fun_sheet{ surfaces = case[2] })
  L.shot(case[1], VIEW)
end

-- A pair of 3-fun sheets round the curve between two cubes' tops.
gecko.reset()
gecko.load_cad(DIR .. "twin.gcad")
gecko.create_cube{ origin = { 0, 0, 0 }, size = 1 }
gecko.create_cube{ origin = { 1, 0, 0 }, size = 1 }
L.weld()
gecko.classify()
L.shot("fun-twin", { view = "front", cut = { 0, -1, 0, -0.5 } })
local curve = gecko.closest({ 1, 0.5, 1 }).curve.tag
print(gecko.fun_sheet{ curves = { curve } })
L.shot("fun-twin-pair", { view = "front", cut = { 0, -1, 0, -0.5 } })

-- B10: an o-grid round a pipe in a box. Along one side of the box the
-- sheet is one block: the corner block's diagonal faces halve the box's
-- right-angled edges, and the nodes slide down the box's sides beyond.
gecko.reset()
gecko.load_cad("../../crates/gecko-geom/tests/data/B10.gcad")
gecko.box_geometry{ margin = 0.01 }
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.classify{ tolerance = 0.055 }
gecko.pillow_chord(0, 0, { tolerance = 0.02 })
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.classify{ tolerance = 0.055 }
L.shot("fun-ogrid", { view = "top" })
print(gecko.fun_sheet{ surfaces = { 4 } })
L.shot("fun-ogrid-side", { view = "top" })
