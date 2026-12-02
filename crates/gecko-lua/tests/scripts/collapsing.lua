-- Collapsing a chord: two opposite corners of a face, and the column of
-- blocks through it flattened along that diagonal and gone.

-- Three cubes in a row along y, glued: the chord along x through the
-- middle one is that cube alone.
gecko.reset()
for j = 0, 2 do
  gecko.create_cube{ origin = { 0, j, 0 }, size = 1 }
end
local function glue(at)
  local pair = {}
  for _, face in ipairs(gecko.faces()) do
    if math.abs(face.center[2] - at) < 1e-9 then pair[#pair + 1] = face.id end
  end
  gecko.glue_faces(pair[1], pair[2])
end
glue(1)
glue(2)
local function node(p)
  for _, n in ipairs(gecko.nodes()) do
    if math.abs(n.pos[1] - p[1]) + math.abs(n.pos[2] - p[2]) + math.abs(n.pos[3] - p[3]) < 1e-9 then
      return n.id
    end
  end
end

-- The middle cube's end face, from (0, 1, 0) to (0, 2, 1): its two edges
-- along x there become one, halfway. Each of its sides closes onto the
-- top or the bottom, which were on the outside: the cubes either side
-- keep their faces towards it, on the outside now, and share that edge.
local said = gecko.collapse_chord(node({ 0, 1, 0 }), node({ 0, 2, 1 }))
assert(said:find("1 block gone, 2 pairs of nodes made one", 1, true), said)
assert(gecko.stats().blocks == 2)
assert(node({ 0, 1.5, 0.5 }) and node({ 1, 1.5, 0.5 }), "merged halfway")
assert(gecko.script():find("gecko.collapse_chord(", 1, true))

-- Two corners side by side are not a diagonal.
gecko.undo()
local ok, err = pcall(gecko.collapse_chord, node({ 0, 1, 0 }), node({ 0, 2, 0 }))
assert(not ok and tostring(err):find("not opposite corners", 1, true), tostring(err))
