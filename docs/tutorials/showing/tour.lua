-- The display tutorial, step by step: docs/tutorials/showing/index.md.
--
--   gecko run tour.lua
--
-- Builds the blocking of blocking.lua, then shows its sheets and chords
-- in every way there is, writing a picture of each step beside this file.
-- The names below — edges, faces, blocks — are the ones blocking.lua
-- always makes; `gecko.shown()` and the page's readout give them for any
-- other blocking.
dofile("blocking.lua")

local VIEW = { 1.2, 1, 0.8 }
local function picture(name, options)
  local o = { width = 900, height = 650, view = VIEW }
  for k, v in pairs(options or {}) do o[k] = v end
  gecko.render(name .. ".png", o)
end
local function list(shown)
  for _, s in ipairs(shown) do
    print(string.format("  %2d  %-5s  %2d blocks  %s", s.id, s.kind, #s.blocks, s.color))
  end
end

-- 1. The blocking.
picture("step-blocking")

-- 2. Every sheet, dual: seven of them.
print("every sheet:")
list(gecko.show_all_sheets{ mode = "dual" })
picture("step-all-sheets")

-- 3. The pillow's layer, split in two by a cut: two shells under the
--    sphere, the outer one, then the inner one added beside it.
gecko.show_sheet(17664, { mode = "dual", color = "orange" })
picture("step-outer-shell")
gecko.show_sheet(17408, { mode = "dual", color = "teal", others = "hidden" })
picture("step-inner-shell")

-- 4. One sheet three ways: the horizontal layer of twelve blocks, as
--    blocks, as its middle surface, and as its cells — all, then one layer.
for _, mode in ipairs({ "primal", "dual" }) do
  gecko.show_sheet(513, { mode = mode, color = "purple" })
  picture("step-sheet-" .. mode)
end
local all = gecko.show_sheet(513, { mode = "mesh", color = "purple" })
print(string.format("all its cells: %d of them", all.cells))
picture("step-sheet-mesh-all")
local layer = gecko.show_sheet(513, { mode = "mesh", layer = 5, color = "purple" })
print(string.format("the fifth layer of its cells: %d of them", layer.cells))
picture("step-sheet-mesh")
gecko.clear_mesh() -- the mesh mode made one; the next pictures are of blocks

-- 5. The three sheets through one block.
gecko.show_sheets_of(2, { mode = "dual" })
picture("step-sheets-of")

-- 6. Chords: one, its blocks and its line; then every one, dual.
gecko.show_chord(8448, 258, { mode = { "primal", "dual" }, color = "blue" })
picture("step-chord")
print("every chord:")
list(gecko.show_all_chords{ mode = "dual" })
picture("step-all-chords")

-- 7. All of that chord's cells, then one column of them.
local cells = gecko.show_chord(8448, 258, { mode = "mesh", color = "blue" })
print(string.format("all its cells: %d of them", cells.cells))
picture("step-chord-mesh-all")
local column = gecko.show_chord(8448, 258, { mode = "mesh", column = { 5, 5 }, color = "blue" })
print(string.format("one column of its cells: %d of them", column.cells))
picture("step-chord-mesh")
gecko.clear_mesh()

-- 8. Together, with add; then some of it hidden.
local outer = gecko.show_sheet(17664, { mode = "dual", color = "orange" })
local chord = gecko.show_chord(8448, 258, { mode = "dual", color = "blue", add = true })
local three = gecko.show_sheets_of(2, { mode = "dual", add = true })
picture("step-together")
gecko.hide({ three[1].id, three[2].id, three[3].id })
print(string.format("after hiding the three: %d shown", #gecko.shown()))
picture("step-hidden")

-- 9. How thick the outer shell is, block by block.
gecko.show_sheet(17664, { mode = "primal", gradient = true })
picture("step-gradient")

-- 10. Curved: at degree 3 the shells follow the sphere.
gecko.set_degree(3)
gecko.show_sheet(17664, { mode = "dual", color = "orange" })
gecko.show_sheet(17408, { mode = "dual", color = "teal", add = true })
picture("step-curved")
gecko.hide()
