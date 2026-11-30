-- What is inside the blocking is inside the model.
--
-- The box round a cylinder (radius 1, along z from 0 to 2), its corners on
-- the two rims, sliced along the axis off-centre and across it at a third.
-- The edge where the two cuts meet is a chord across the cylinder: both
-- its ends are on the wall, and it is not. Put on the wall, the blocks
-- either side of it fold over the same part of it.
gecko.load_geometry(FIXTURES .. "/cylinder.msh")
gecko.box_geometry({ margin = 0 })
gecko.classify_node({ 0, 256, 512, 768 }, 1, 201)
gecko.classify_node({ 1024, 1280, 1536, 1792 }, 1, 202)
gecko.split_sheet(768, 0.25)
gecko.split_sheet(2048, 1 / 3)

local at = {}
for _, n in ipairs(gecko.nodes()) do
  at[n.id] = n.pos
end
local chords = 0
for _, e in ipairs(gecko.edges()) do
  local p, q = at[e.nodes[1]], at[e.nodes[2]]
  local x, y = (p[1] + q[1]) / 2, (p[2] + q[2]) / 2
  -- Its middle well inside the wall, and not on an end of the cylinder.
  if math.sqrt(x * x + y * y) < 0.5 and p[3] > 0.1 and p[3] < 1.9 then
    chords = chords + 1
    assert(e.on == nil, "edge " .. e.id .. " across the inside is on " .. tostring(e.on and e.on.tag))
  end
end
assert(chords == 1, "one chord where the cuts meet, not " .. chords)

-- No face between two blocks is on the geometry either.
local seen = {}
for _, f in ipairs(gecko.faces()) do
  if seen[f.id] then
    assert(f.on == nil, "face " .. f.id .. " between two blocks is on " .. tostring(f.on and f.on.tag))
  end
  seen[f.id] = true
end

gecko.mesh({ segments = 8 })
local q = gecko.quality()
assert(q.inverted == 0, q.inverted .. " cells inverted")
