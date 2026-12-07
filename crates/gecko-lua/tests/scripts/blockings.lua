-- A blocking carried from one geometry to the next.
--
-- Loading a geometry keeps the blocks and drops what they were classified
-- on; `save_blocking` writes the blocks alone, and `load_blocking` reads
-- them back over whatever geometry is loaded — on nothing, to be
-- classified again.

gecko.load_geometry(FIXTURES .. "/cube.msh")
gecko.box_geometry{ margin = 0 }
gecko.classify()
gecko.group("all", { gecko.blocks()[1].id })

local saved = gecko.save_blocking(SCRATCH .. "/cube.gblock")
assert(saved == "the blocking written to " .. SCRATCH .. "/cube.gblock", saved)

-- A new geometry: the block stays, on nothing.
local said = gecko.load_geometry(FIXTURES .. "/cylinder.msh")
assert(said:find("the 1 block kept, on nothing — classify again", 1, true), said)
assert(gecko.stats().blocks == 1)
gecko.classify()

-- Read back into an empty session over the cylinder.
gecko.reset()
gecko.load_geometry(FIXTURES .. "/cylinder.msh")
said = gecko.load_blocking(SCRATCH .. "/cube.gblock")
assert(said:find("^cube%.gblock loaded — 1 block, 8 nodes, on nothing"), said)
assert(gecko.stats().blocks == 1)
assert(gecko.groups()[1].name == "all", "the group came back")
assert(gecko.script():find('gecko.load_blocking("cube.gblock")', 1, true), gecko.script())

-- A file that is not one is refused, saying why.
local f = io.open(SCRATCH .. "/broken.gblock", "w")
f:write('{"gecko_blocking": 1, "nodes": [[0,0,0]], "blocks": [[0,1,2,3,4,5,6,7]]}')
f:close()
local ok, err = pcall(gecko.load_blocking, SCRATCH .. "/broken.gblock")
assert(not ok and tostring(err):find("broken.gblock is not a block structure: there is no node 1", 1, true),
  tostring(err))
assert(gecko.stats().blocks == 1, "and nothing changed")
