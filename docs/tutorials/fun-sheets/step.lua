-- A 2-fun sheet, to try on the page: open step.gcad first (the Open
-- button), then paste this into the console. It makes an L of three cubes
-- on the L of step.gcad, glued, and puts their faces on its surfaces.
--
-- Then M, to pick on the geometry, and:
--
-- - the bottom under the right cube (S13), P: it goes on flush under the
--   left one, so the sheet cannot end there — it turns up between the
--   cubes, to the floor of the step. A 2-fun sheet.
-- - the floor of the step (S11), P: it meets the tower's wall in a concave
--   edge; the sheet goes straight on under the tower, at the floor's
--   level, to the far side — every block keeping its right angles.
-- - the bottom under the left cube (S9), P: turning up between the cubes
--   would end flush with the tower's wall, so it goes on under the tower
--   to the left side.
-- - both halves of the bottom (S9 and S13), P: their border is convex all
--   round, and the sheet stays on them. A 1-fun sheet.
--
-- ⌘Z undoes one, to try the next.
-- Run outside the page, it opens step.gcad itself.
if not gecko.geometry() then
  gecko.load_cad("step.gcad")
end
for _, origin in ipairs({ { 0, 0, 0 }, { 1, 0, 0 }, { 0, 0, 1 } }) do
  gecko.create_cube{ origin = origin, size = 1 }
end
local function glue(axis, at, other)
  local pair = {}
  for _, face in ipairs(gecko.faces()) do
    if math.abs(face.center[axis] - at) < 1e-9 and face.center[other] < 1 then
      pair[#pair + 1] = face.id
    end
  end
  gecko.glue_faces(pair[1], pair[2])
end
glue(1, 1, 3)
glue(3, 1, 1)
gecko.classify()
