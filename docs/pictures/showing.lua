-- Sheets and chords shown: docs/user-guide/sheets.md and chords.md.
local L = dofile("lib.lua")
local ISO = { view = { 1, -1.4, 1.1 } }

--- The edge along `axis` whose middle is nearest `near`.
local function edge_along(axis, near)
  local b = gecko.blocking()
  local pos = {}
  for _, n in ipairs(b.nodes) do pos[n.id] = n.pos end
  local best, d = nil, math.huge
  for _, e in ipairs(b.edges) do
    local p, q = pos[e.nodes[1]], pos[e.nodes[2]]
    local dd = 0
    for k = 1, 3 do dd = dd + ((p[k] + q[k]) / 2 - near[k]) ^ 2 end
    if math.abs(p[axis] - q[axis]) > 0.5 and dd < d then best, d = e.id, dd end
  end
  return best
end

gecko.reset()
L.grid(3, 3, 3)
local edge = edge_along(3, { 1, 0, 1.5 })
for _, mode in ipairs({ "primal", "dual" }) do
  gecko.hide()
  gecko.show_sheet(edge, { mode = mode })
  L.shot("show-sheet-" .. mode, ISO)
end
gecko.hide()
gecko.show_sheets_of(L.face({ 0.5, 0.5, 0 }).block, { mode = "dual" })
L.shot("show-sheets-of", ISO)
gecko.hide()
local f = L.face({ 0, 1.5, 1.5 })
gecko.show_chord(f.id, f.block, { mode = { "primal", "dual" } })
L.shot("show-chord", ISO)
gecko.hide()
gecko.show_chord(f.id, f.block, { mode = "dual" })
gecko.show_sheet(edge, { mode = "dual", add = true })
L.shot("show-chord-and-sheet", ISO)
gecko.hide()
gecko.show_sheet(edge, { mode = "mesh" })
L.shot("show-sheet-mesh-all", ISO)
gecko.hide()
gecko.show_sheet(edge, { mode = "mesh", layer = 4 })
L.shot("show-sheet-mesh", ISO)
gecko.hide()
gecko.show_chord(f.id, f.block, { mode = "mesh" })
L.shot("show-chord-mesh-all", ISO)
gecko.hide()
gecko.show_chord(f.id, f.block, { mode = "mesh", column = { 5, 5 } })
L.shot("show-chord-mesh", ISO)
gecko.clear_mesh()

-- Curved: the sheet across the five blocks of a boxed cylinder with a fun
-- sheet along its wall, at degree 3 — and its gradient.
gecko.reset()
gecko.load_cad("../../crates/gecko-geom/tests/data/cylinder.gcad")
gecko.box_geometry{ margin = 0 }
for _, z in ipairs({ 0, 2 }) do
  local rim = gecko.closest({ 1, 0, z }).curve
  local four = {}
  for _, node in ipairs(gecko.nodes()) do
    if math.abs(node.pos[3] - z) < 0.5 then four[#four + 1] = node.id end
  end
  gecko.classify_node(four, 1, rim.tag)
end
gecko.fun_sheet{ surfaces = { gecko.closest({ 1, 0, 1 }).surface.tag } }
gecko.set_degree(3)
gecko.show_sheet(edge_along(3, { 1, 0, 1 }), { mode = "dual" })
L.shot("show-curved-dual", ISO)
gecko.hide()
gecko.show_sheet(edge_along(1, { 0.5, 0, 1 }), { mode = "primal", gradient = true })
L.shot("show-gradient", { view = "top" })
