-- Geometry, sheets, pillowing, meshing and curved blocks:
-- docs/user-guide/{geometry,sheets,pillowing,meshing,curved}.md.
local L = dofile("lib.lua")
local DATA = "../../crates/gecko-geom/tests/data/"
local ISO = { view = { 1, -1.4, 1.1 } }

-- Geometry: a part of the Mambo benchmark, every entity labelled.
gecko.reset()
gecko.load_cad(DATA .. "B10.gcad")
L.shot("geometry-b10")
gecko.box_geometry{ margin = 0.1 }
L.shot("geometry-b10-boxed")

-- Sheets: a 2 × 2 × 2 grid, and one of its sheets cut in two.
gecko.reset()
L.grid(2, 2, 2)
L.shot("sheet-grid", ISO)
local b = gecko.blocking()
local pos = {}
for _, n in ipairs(b.nodes) do pos[n.id] = n.pos end
for _, e in ipairs(b.edges) do
  local p, q = pos[e.nodes[1]], pos[e.nodes[2]]
  if math.abs(p[3] - q[3]) > 0.5 and p[3] < 0.5 and q[3] < 1.5 then
    print(gecko.split_sheet(e.id, 0.5))
    break
  end
end
L.shot("sheet-split", ISO)

-- Pillowing: the top of a 3 × 3 × 1 slab, a layer laid under it.
gecko.reset()
L.grid(3, 3, 1)
local top = {}
for _, f in ipairs(gecko.faces()) do
  if f.center[3] > 0.99 then top[#top + 1] = { f.id, f.block } end
end
print(gecko.pillow(top))
L.shot("pillow-slab", { view = "front", cut = { 0, -1, 0, -1.5 } })

-- Meshing: the cylinder boxed, its corners on the rims, an o-grid, and a
-- mesh coloured by quality; then at degree 3, curved to the wall.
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
local wall = gecko.closest({ 1, 0, 1 }).surface.tag
gecko.fun_sheet{ surfaces = { wall } }
L.shot("mesh-cylinder-blocks-top", { view = "top" })
gecko.set_degree(3)
gecko.mesh{ segments = 8 }
L.shot("curved-cylinder-mesh-top", { view = "top" })
L.shot("curved-cylinder-blocks-top", { view = "top", show = { "blocks" } })
