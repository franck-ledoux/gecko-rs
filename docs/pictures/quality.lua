-- Mesh quality: docs/user-guide/meshing.md. The box round a cylinder, its
-- corners on the rims: a mesh that follows the cylinder, with poor cells
-- where the box's corners sit on the rims. Then a fun sheet along the wall.
local L = dofile("lib.lua")
local DATA = "../../crates/gecko-geom/tests/data/"

local function rimmed()
  gecko.reset()
  gecko.load_cad(DATA .. "cylinder.gcad")
  gecko.box_geometry{ margin = 0.1 }
  for _, z in ipairs({ 0, 2 }) do
    local rim = gecko.closest({ 1, 0, z }).curve
    local four = {}
    for _, node in ipairs(gecko.nodes()) do
      if math.abs(node.pos[3] - z) < 0.5 then four[#four + 1] = node.id end
    end
    gecko.classify_node(four, 1, rim.tag)
  end
end
local function say(label)
  local q = gecko.quality()
  local s = gecko.quality("skewness")
  local a = gecko.quality("aspect_ratio")
  print(string.format("%-10s SJ min %.3f mean %.3f inverted %d | skew max %.3f | aspect max %.2f | worst at (%.2f %.2f %.2f) in block %d",
    label, q.min, q.mean, q.inverted, s.max, a.max, q.worst.center[1], q.worst.center[2], q.worst.center[3], q.worst.block))
  return q
end

rimmed()
gecko.mesh{ segments = 10 }
local q = say("rims")
L.shot("quality-rims", {})
L.shot("quality-rims-below", { below = 0.5 })
L.shot("quality-rims-section", { view = "top", cut = { 0, 0, 1, 1 } })
L.shot("quality-rims-worst", { center = q.worst.center, radius = 0.5, view = { 1, 1, 0.6 }, below = 0.3 })

gecko.fun_sheet{ surfaces = { gecko.closest({ 1, 0, 1 }).surface.tag } }
gecko.mesh{ segments = 10 }
say("fun sheet")
L.shot("quality-fun-section", { view = "top", cut = { 0, 0, 1, 1 } })
