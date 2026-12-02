-- A pair of 3-fun sheets, to try on the page: open twin.gcad first
-- (gecko.load_cad("twin.gcad") in the console, or the Open button), then
-- paste this into the console. It makes two cubes side by side on the
-- twin's two, glued, and puts their faces on its surfaces.
--
-- Then M, to pick on the geometry, and:
--
-- - the curve under the box where the two bottoms meet, P: a sheet on each
--   side of the face between the cubes, touching all along it, each
--   ending on the bottom on its own side and on the top.
-- - any of the four curves at x = 1 gives the same pair; all four
--   together too.
-- - a curve at the box's ends, P: refused — one block holds the faces on
--   both sides of it, and there is no face between blocks to start from.
--
-- ⌘Z undoes one, to try the next.
-- Run outside the page, it opens twin.gcad itself.
if not gecko.geometry() then
  gecko.load_cad("twin.gcad")
end
gecko.create_cube{ origin = { 0, 0, 0 }, size = 1 }
gecko.create_cube{ origin = { 1, 0, 0 }, size = 1 }
local between = {}
for _, face in ipairs(gecko.faces()) do
  if math.abs(face.center[1] - 1) < 1e-9 then
    between[#between + 1] = face.id
  end
end
gecko.glue_faces(between[1], between[2])
gecko.classify()
