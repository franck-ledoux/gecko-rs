-- A face is on a surface only where the surface is.
--
-- `chimney.msh`: a slab 3 × 3 × 1 with a round chimney on it, radius 0.5
-- and 1 high. Surface 2 is the slab's top, and it has a round hole where the
-- chimney stands; curve 301 is the rim of the hole, surface 8 the
-- chimney's top.
gecko.load_geometry(FIXTURES .. "/chimney.msh")

local function face_at(c)
  for _, f in ipairs(gecko.faces()) do
    local d = math.abs(f.center[1] - c[1]) + math.abs(f.center[2] - c[2]) + math.abs(f.center[3] - c[3])
    if d < 0.2 then
      return f
    end
  end
  error("no face near " .. table.concat(c, ", "))
end

-- Nine blocks in the slab; the middle one under the chimney. Its top, the
-- "floor", has every edge on surface 2, and is over the hole.
gecko.box_geometry({ surfaces = { 1, 2, 3, 4, 5, 6 }, margin = 0 })
gecko.split_sheet(0, 1 / 3)
gecko.split_sheet(3328, 1 / 2)
gecko.split_sheet(768, 2 / 3)
gecko.split_sheet(8192, 1 / 2)
gecko.classify()

local floor = face_at({ 1.5, 1.5, 1 })
assert(floor.on == nil, "the floor over the hole was put on surface " .. tostring(floor.on and floor.on.tag))
-- And the faces of the slab's top round it are on it still.
assert(face_at({ 0.5, 0.5, 1 }).on.tag == 2, "a face of the slab's top lost it")

-- Its corners onto the rim, a block grown up the chimney, and the chord of
-- the two pillowed: nothing holds the floor's corners to surface 2, so
-- they go in.
gecko.classify_node({ 4352, 5632, 6400, 7680 }, 1, 301)
gecko.extrude_face(floor.id, floor.block, 1)
local top = face_at({ 1.5, 1.5, 2 })
gecko.classify_face({ top.id }, 2, 8, { down = true })
assert(face_at({ 1.5, 1.5, 1 }).on == nil, "the floor, between two blocks now, is on something")
local ok, why = pcall(gecko.pillow_chord, top.id, top.block)
assert(ok, "the chord up the chimney was not pillowed: " .. tostring(why))
