-- Faces on their own: docs/user-guide/faces.md. The plate with a hole,
-- paved round the hole with four quadrangles, cut, raised and meshed. The
-- page draws the patches (docs/pictures/page.mjs); this draws the mesh.
local L = dofile("lib.lua")
gecko.load_cad("../../crates/gecko-geom/tests/data/plate.gcad")
local r = math.sqrt(0.5)
local out = { { -2, -2, 1 }, { 2, -2, 1 }, { 2, 2, 1 }, { -2, 2, 1 } }
local inn = { { -r, -r, 1 }, { r, -r, 1 }, { r, r, 1 }, { -r, r, 1 } }
for i = 1, 4 do
  local j = i % 4 + 1
  gecko.add_face({ out[i], out[j], inn[j], inn[i] })
end
gecko.classify()
local b = gecko.blocking()
local pos = {}
for _, n in ipairs(b.nodes) do pos[n.id] = n.pos end
for _, e in ipairs(b.edges) do
  local p, q = pos[e.nodes[1]], pos[e.nodes[2]]
  if math.abs(math.sqrt(p[1] ^ 2 + p[2] ^ 2) - math.sqrt(q[1] ^ 2 + q[2] ^ 2)) > 0.5 then
    gecko.split_sheet(e.id, 0.5)
    break
  end
end
print(gecko.extrude_patch(gecko.faces()[1].id, -1))
gecko.classify()
gecko.mesh{ segments = 6 }
print(gecko.quality().min)
L.shot("faces-plate-mesh", {})
