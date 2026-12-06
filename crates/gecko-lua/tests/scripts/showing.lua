-- Sheets and chords shown: gecko.show_sheet, show_chord, show_sheets_of,
-- show_chords_of, shown, hide. What is shown is not the model: nothing in
-- the script, and gone with a change of topology.

for i = 0, 2 do for j = 0, 2 do for k = 0, 2 do
  gecko.create_cube{ origin = { i, j, k }, size = 1 }
end end end
local seen, both = {}, {}
for _, f in ipairs(gecko.faces()) do
  local key = string.format("%.4f/%.4f/%.4f", f.center[1], f.center[2], f.center[3])
  if seen[key] then both[#both + 1] = { seen[key], f.id } else seen[key] = f.id end
end
for _, p in ipairs(both) do gecko.glue_faces(p[1], p[2]) end
local script = gecko.script()

-- An edge across the middle layer along z, and a face at the end of the
-- middle row along x.
local b = gecko.blocking()
local pos = {}
for _, n in ipairs(b.nodes) do pos[n.id] = n.pos end
local edge, ends
for _, e in ipairs(b.edges) do
  local p, q = pos[e.nodes[1]], pos[e.nodes[2]]
  if math.abs(p[3] - q[3]) > 0.5 and math.abs(p[1] - 1) < 1e-9 and math.abs(p[2]) < 1e-9
    and math.min(p[3], q[3]) == 1 then
    edge, ends = e.id, e.nodes
  end
end
local face
for _, f in ipairs(gecko.faces()) do
  if f.center[1] == 0 and f.center[2] == 1.5 and f.center[3] == 1.5 then face = f end
end

local s = gecko.show_sheet(edge, { mode = "dual" })
assert(s.kind == "sheet" and #s.blocks == 9 and #s.edges == 16, "the middle layer")
assert(s.of.edge == edge and s.mode[1] == "dual" and s.segments == 10)

-- As Cubit does: a show replaces what was shown, unless `add`.
local by_nodes = gecko.show_sheet{ nodes = ends }
assert(#by_nodes.blocks == 9, "the same sheet, named by its two nodes")
assert(#gecko.shown() == 1 and gecko.shown()[1].id == by_nodes.id, "the first one replaced")

local c = gecko.show_chord(face.id, face.block, { mode = { "primal", "dual" }, color = "blue", add = true })
assert(c.kind == "chord" and #c.blocks == 3 and c.color == "#2d6edc", c.color)
local three = gecko.show_sheets_of(face.block, { mode = "dual", add = true })
assert(#three == 3 and three[1].color == "#3caa46" and three[3].color == "#dc322f")
assert(#gecko.show_chords_of(face.block, { add = true }) == 3)
assert(#gecko.shown() == 8)

-- Some hidden at once, the others left.
gecko.hide({ three[1].id, three[2].id, c.id })
assert(#gecko.shown() == 5)

local m = gecko.show_sheet(edge, { mode = "mesh", layer = 1 })
assert(m.cells == 900, "meshed at ten segments: " .. m.cells)
assert(#gecko.shown() == 1)
-- Without a layer or a column, every cell of the blocks.
assert(gecko.show_sheet(edge, { mode = "mesh" }).cells == 9000, "all ten layers")
assert(gecko.show_chord(face.id, face.block, { mode = "mesh" }).cells == 3000, "all of the chord's three blocks")
local m = gecko.show_sheet(edge, { mode = "mesh", layer = 1 })

assert(gecko.script() == script, "nothing written to the script")
assert(not pcall(gecko.show_sheet, edge, { color = "nope" }))

-- A word that is not a mode, a choice or an option is refused, saying
-- what there is: a misspelt option would otherwise pass in silence.
local function refused(f, ...)
  local ok, err = pcall(f, ...)
  assert(not ok, "should have been refused")
  return tostring(err)
end
local said = refused(gecko.show_sheet, edge, { mode = "dula" })
assert(said:find('"dula" is not a mode: the modes are "primal", "dual" and "mesh"', 1, true), said)
said = refused(gecko.show_sheet, edge, { mode = { "dual", "primall" } })
assert(said:find('"primall" is not a mode', 1, true), said)
said = refused(gecko.show_sheet, edge, { color = "orang" })
assert(said:find('"orang" is not a color: the colors are red, orange, yellow, green, teal, cyan, blue, purple, magenta, pink, brown, gray, black, white, or "#rrggbb"', 1, true), said)
said = refused(gecko.show_sheet, edge, { others = "fade" })
assert(said:find('"fade" is not a choice for others', 1, true), said)
said = refused(gecko.show_sheet, edge, { mod = "dual" })
assert(said:find('"mod" is not an option of show_sheet: its options are mode, color', 1, true), said)
said = refused(gecko.show_chord, face.id, face.block, { layer = 2 })
assert(said:find('"layer" is not an option of show_chord', 1, true), said)
said = refused(gecko.show_all_sheets, { colour = "red" })
assert(said:find('"colour" is not an option of show_all_sheets', 1, true), said)

local all = gecko.show_all_sheets{ mode = "dual" }
assert(#all == 9, "nine sheets in three cubed: " .. #all)
assert(#gecko.show_all_chords{ add = true } == 27)
assert(#gecko.shown() == 36)
gecko.hide()
assert(#gecko.shown() == 0)
gecko.show_sheet(edge)

-- A cut is another topology: nothing is left shown.
gecko.split_sheet(edge, 0.5)
assert(#gecko.shown() == 0)
