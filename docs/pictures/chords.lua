-- Chords: docs/user-guide/chords.md.
local L = dofile("lib.lua")
local ISO = { view = { 1, -1.4, 1.1 } }

-- The chord through a face of a 3 × 3 × 1 slab: a row of three blocks.
local function slab()
  gecko.reset()
  L.grid(3, 3, 1)
end
slab()
L.shot("chord-slab", ISO)

-- Removed: a tunnel.
local f = L.face({ 0, 1.5, 0.5 })
print(gecko.remove_chord(f.id, f.block))
L.shot("chord-removed", ISO)

-- Wrapped in an o-grid: a cross-section of one block becomes five.
gecko.reset()
L.grid(3, 3, 3)
f = L.face({ 0, 1.5, 1.5 })
print(gecko.pillow_chord(f.id, f.block))
L.shot("chord-ogrid", { view = "left" })

-- Collapsed along a diagonal of the middle block's top face: the chord
-- through that face is the middle block alone, and the slab stays whole.
slab()
L.shot("chord-slab-top", { view = "top" })
local a, b = L.node({ 1, 1, 1 }), L.node({ 2, 2, 1 })
print(gecko.collapse_chord(a, b))
L.shot("chord-collapsed-top", { view = "top" })
L.shot("chord-collapsed", ISO)
