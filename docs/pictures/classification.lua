-- Classification: docs/user-guide/classification.md. One box round a
-- cylinder, classified four ways, and the mesh each gives.
local L = dofile("lib.lua")
local DATA = "../../crates/gecko-geom/tests/data/"
local MESH = { show = { "geometry", "mesh" }, color = "block" }

local function boxed()
  gecko.reset()
  gecko.load_cad(DATA .. "cylinder.gcad")
  gecko.box_geometry{ margin = 0.1 }
end
local function rims(zs)
  for _, z in ipairs(zs) do
    local rim = gecko.closest({ 1, 0, z }).curve
    local four = {}
    for _, node in ipairs(gecko.nodes()) do
      if math.abs(node.pos[3] - z) < 0.5 then four[#four + 1] = node.id end
    end
    gecko.classify_node(four, 1, rim.tag)
  end
end
local function report(label)
  gecko.mesh{ segments = 8 }
  local f = gecko.fidelity()
  local q = gecko.quality()
  print(string.format("%-12s curves followed %d/%d, skin within %.3f, min scaled Jacobian %.2f",
    label, f.curves.followed, f.curves.checked, f.skin.max, q.min))
end

-- On nothing: the mesh is the box's.
boxed()
report("nothing")
L.shot("class-nothing", MESH)

-- The bottom corners on the bottom rim only.
boxed()
rims({ 0 })
report("bottom")
L.shot("class-bottom", MESH)

-- All eight corners on the rims: every edge and face follows.
boxed()
rims({ 0, 2 })
report("rims")
L.shot("class-rims", MESH)
L.shot("class-rims-top", { show = { "mesh" }, color = "quality", view = "top" })

-- And a layer along the wall: the corners off the rim.
local wall = gecko.closest({ 1, 0, 1 }).surface.tag
gecko.fun_sheet{ surfaces = { wall } }
report("fun sheet")
L.shot("class-fun-top", { show = { "mesh" }, color = "quality", view = "top" })
