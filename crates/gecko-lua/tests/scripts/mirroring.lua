-- Planes of symmetry: found on a half model, shown, and a block structure
-- mirrored across one and made symmetric about one. `dome.msh`: a
-- hemisphere of radius 1 standing on y = 0 inside a far field of radius 5,
-- both cut along y = 0, the floor surfaces 2 and 3.
gecko.load_geometry(FIXTURES .. "/dome.msh")

local planes = gecko.symmetry_planes()
local cut, across
for _, p in ipairs(planes) do
  if p.kind == "cut" then
    cut = p
  elseif math.abs(math.abs(p.normal[1]) - 1) < 1e-9 then
    across = p
  end
end
assert(#planes == 3, "planes: " .. #planes)
assert(planes[#planes] == cut, "the cut after the mirrors")
assert(math.abs(math.abs(cut.normal[2]) - 1) < 1e-9 and #cut.surfaces == 2)
assert(across and across.kind == "mirror" and across.off < 1e-3)

local said = gecko.show_planes()
assert(said == "3 planes shown", said)
assert(gecko.show_planes(cut.number) == "1 plane shown")
assert(gecko.hide_planes() == "no plane shown")
local ok, why = pcall(gecko.show_planes, 9)
assert(not ok and tostring(why):find("there is no plane 9"), tostring(why))

-- A box round the dome, resting on the floor: its bottom in the plane.
gecko.box_geometry({ surfaces = { 4 }, margin = 0 })
said = gecko.mirror({ plane = cut.number })
assert(gecko.stats().blocks == 2 and gecko.stats().nodes == 12, said)
assert(said:find("4 nodes in the plane shared, 1 face glued along it"), said)
assert(said:find("the images on nothing: the model stops at this plane"), said)
for _, n in ipairs(gecko.nodes()) do
  assert(math.abs(math.abs(n.pos[2]) - 1) < 1e-9 or math.abs(n.pos[2]) < 1e-12, "y " .. n.pos[2])
end
-- In the script as the plane itself, not its number.
assert(gecko.script():find("gecko.mirror{ plane = { point = {", 1, true), gecko.script())

-- The box spans x = 0, so it cannot be mirrored across it.
ok, why = pcall(gecko.mirror, across.number)
assert(not ok and tostring(why):find("on both sides of the plane"), tostring(why))

-- Off symmetric, by a node moved; made symmetric again, about the cut
-- plane. The node is on nothing, so it goes halfway to its image's mirror.
local moved
for _, n in ipairs(gecko.nodes()) do
  if n.pos[2] > 0.5 and n.pos[1] > 0 and n.pos[3] > 0 then
    moved = n
  end
end
gecko.move_node(moved.id, { moved.pos[1] + 0.2, moved.pos[2] + 0.1, moved.pos[3] })
-- And the upper block cut finer across the plane than its image.
local function pos(id)
  for _, n in ipairs(gecko.nodes()) do
    if n.id == id then
      return n.pos
    end
  end
end
for _, e in ipairs(gecko.edges()) do
  local p, q = pos(e.nodes[1]), pos(e.nodes[2])
  if p[2] > -1e-9 and q[2] > -1e-9 and math.abs(p[2] - q[2]) > 0.5 then
    gecko.set_segments(e.id, 6)
    break
  end
end
said = gecko.symmetrize({ plane = cut.number, mesh = 4 })
assert(said:find("4 edges given the segments of their images"), said)
assert(said:find("made symmetric about"), said)
assert(said:find("the mesh made symmetric"), said)
local at = {}
for _, n in ipairs(gecko.nodes()) do
  at[#at + 1] = n.pos
end
for _, p in ipairs(at) do
  local found = false
  for _, q in ipairs(at) do
    if math.abs(p[1] - q[1]) + math.abs(p[2] + q[2]) + math.abs(p[3] - q[3]) < 1e-12 then
      found = true
    end
  end
  assert(found, "no image for " .. p[1] .. ", " .. p[2] .. ", " .. p[3])
end
assert(gecko.stats().mesh ~= nil, "meshed")

-- A layer cut into the upper block only: three blocks, one below and two
-- above, and nothing makes that symmetric.
local up
for _, e in ipairs(gecko.edges()) do
  local p, q
  for _, n in ipairs(gecko.nodes()) do
    if n.id == e.nodes[1] then
      p = n.pos
    elseif n.id == e.nodes[2] then
      q = n.pos
    end
  end
  if p[2] > -1e-9 and q[2] > -1e-9 and math.abs(p[2] - q[2]) > 0.5 then
    up = e.id
  end
end
gecko.split_sheet(up, 0.5)
assert(gecko.stats().blocks == 3)
ok, why = pcall(gecko.symmetrize, cut.number)
assert(not ok and tostring(why):find("not the mirror image"), tostring(why))

-- A plane given rather than numbered.
ok, why = pcall(gecko.mirror, { plane = { point = { 0, 0, 0 } } })
assert(not ok and tostring(why):find("is not a plane"), tostring(why))
