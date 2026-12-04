-- A 2-fun sheet that goes on through the blocks, and the two smoothings,
-- to try on the page: open branch.msh first (the Open button), then paste
-- this into the console. It blocks a pipe with a branch as a user did:
-- the pipe boxed and o-gridded, cut either side of the branch a little off
-- the middle, the branch o-gridded and extruded.
--
-- Then M, click the branch's wall (S4), P: a 2-fun sheet — it cannot end
-- where the branch meets the pipe, and goes on through the pipe to its
-- far wall. Then R, with the smoother in the settings panel on "towards
-- cubes" or "averaging".
-- Run outside the page, it opens branch.msh itself.
if not gecko.geometry() then
  gecko.load_geometry("branch.msh")
end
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
