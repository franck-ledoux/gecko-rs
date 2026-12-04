-- Smoothing: docs/user-guide/smoothing.md. The pipe with a branch of the
-- tests, blocked as a user did it: the pipe o-gridded and cut either side
-- of the branch a little off the middle, the branch o-gridded, extruded
-- and given a fun sheet along its wall. Then the two smoothings.
local L = dofile("lib.lua")
local SECTION = { view = "top", cut = { 0, 0, 1, 0 } }

local function branch()
  gecko.reset()
  gecko.load_geometry("../../crates/gecko-lua/tests/fixtures/branch.msh")
  gecko.merge_smooth()
  gecko.box_geometry({ surfaces = { 1 }, margin = 0.01 })
  gecko.classify_node({ 256, 512, 1280, 1536 }, 1, 3)
  gecko.classify_node({ 0, 768, 1024, 1792 }, 1, 2)
  gecko.smooth{ rounds = 30, share = 0.55 }
  gecko.pillow_chord(1280, 0)
  gecko.smooth{ rounds = 30, share = 0.55 }
  gecko.split_sheet(3584, 0.3840327821692139)
  gecko.split_sheet(11008, 0.3557943562114391)
  gecko.pillow_chord(14080, 3584)
  gecko.classify_node({ 5888, 7936, 7424, 5376 }, 1, 4)
  gecko.extrude_face(14080, 3584, 1.0860461375919743)
  gecko.fun_sheet{ surfaces = { 4 } }
end

branch()
L.shot("smooth-branch-before", SECTION)
for _ = 1, 8 do gecko.smooth{ rounds = 30, share = 0.55 } end
L.shot("smooth-branch-cubes", SECTION)

branch()
for _ = 1, 8 do gecko.smooth{ rounds = 30, share = 0.55, method = "laplace" } end
L.shot("smooth-branch-laplace", SECTION)
gecko.smooth{ rounds = 30, share = 0.55 }
L.shot("smooth-branch-laplace-cubes", SECTION)
gecko.mesh{ segments = 6 }
L.shot("smooth-branch-mesh", { view = { 1, -1.2, 1 } })
