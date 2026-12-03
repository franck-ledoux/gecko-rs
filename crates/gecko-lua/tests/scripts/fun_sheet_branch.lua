-- A fun sheet along the wall of a branch that goes on through the pipe it
-- leaves: no block turned inside out.
--
-- `branch.msh` (scripts/make_branch_fixture.py): a pipe of radius 1 along x
-- from 0 to 5, and a branch of radius 0.5 along y from x = 2.5; surface 4 is
-- the branch's wall. The blocking is the one a user built on the page: the
-- pipe boxed and o-gridded, cut either side of the branch, the branch
-- o-gridded and extruded. Along surface 4 the sheet cannot end where the
-- branch meets the pipe, and goes on through the pipe to its far wall.
--
-- Two things used to turn blocks inside out, fourteen of them here:
-- - the faces it goes on through were drawn in by the branch wall's depth,
--   through blocks of the pipe far thinner than that;
-- - and that depth, a third of the branch's blocks on the mean, is deeper
--   than its o-grid's ring at the corners of the square inside it.
-- Now the first are drawn in no deeper than their own blocks, and the sheet
-- is laid thinner while it would invert anything — and says so.
gecko.load_geometry(FIXTURES .. "/branch.msh")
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
gecko.smooth{ rounds = 30, share = 0.55 }
assert(gecko.blocking().summary.inverted_blocks == 0, "sound before the sheet")

local said = gecko.fun_sheet{ surfaces = { 4 } }
assert(said:find("2-fun sheet along S4: 4 faces and 12 through the blocks", 1, true), said)
local after = gecko.blocking().summary
assert(after.blocks == 44, said)
assert(after.inverted_blocks == 0,
  after.inverted_blocks .. " blocks inside out after: " .. said)
assert(after.worst_block.jacobian > 0.3, "worst block " .. after.worst_block.jacobian)
assert(said:find("thinner than", 1, true), "laid at the depth asked for: " .. said)
