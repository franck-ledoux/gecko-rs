-- Blocks mirrored across a mirror of the model: each image goes on the
-- image of what its cell is on. `dome.msh`: the hemisphere of radius 1 on
-- y = 0, surface 4, is its own image across x = 0; its foot is curves 7
-- and 8, one each side; points 3 and 4 at (0, 0, +-1) are in the plane.
gecko.load_geometry(FIXTURES .. "/dome.msh")
local across
for _, p in ipairs(gecko.symmetry_planes()) do
  if p.kind == "mirror" and math.abs(math.abs(p.normal[1]) - 1) < 1e-9 then
    across = p
  end
end
assert(across, "the plane x = 0")

-- The box round the dome, cut in two at x = 0, the half at x < 0 taken
-- away: one block, from x = 0 to 1.
gecko.box_geometry({ surfaces = { 4 }, margin = 0 })
local function at(id)
  for _, n in ipairs(gecko.nodes()) do
    if n.id == id then
      return n.pos
    end
  end
end
for _, e in ipairs(gecko.edges()) do
  local p, q = at(e.nodes[1]), at(e.nodes[2])
  if math.abs(p[1] - q[1]) > 1.5 then
    gecko.split_sheet(e.id, 0.5)
    break
  end
end
for _, b in ipairs(gecko.blocks()) do
  if b.center[1] < 0 then
    gecko.remove_block(b.id)
  end
end
assert(gecko.stats().blocks == 1)

-- Its nodes put on the model: those on the plane's floor on the points in
-- it, the two on the foot's x > 0 side on the foot, the top on the dome.
for _, n in ipairs(gecko.nodes()) do
  local p = n.pos
  if math.abs(p[1]) < 1e-9 and math.abs(p[2]) < 1e-9 then
    gecko.classify_node({ n.id }, 0, p[3] > 0 and 3 or 4)
  elseif math.abs(p[2]) < 1e-9 then
    gecko.classify_node({ n.id }, 1, 8)
  else
    gecko.classify_node({ n.id }, 2, 4)
  end
end
local foot
for _, n in ipairs(gecko.nodes()) do
  if n.on and n.on.dim == 1 then
    foot = n.on.tag
  end
end

local said = gecko.mirror(across.number)
assert(said:find("the images on the model's mirror image"), said)
assert(gecko.stats().blocks == 2)
-- Every node off the plane has an image on the image of what it is on.
local nodes = gecko.nodes()
local images = 0
for _, n in ipairs(nodes) do
  if n.pos[1] < -1e-9 then
    images = images + 1
    local twin
    for _, m in ipairs(nodes) do
      if math.abs(m.pos[1] + n.pos[1]) + math.abs(m.pos[2] - n.pos[2]) + math.abs(m.pos[3] - n.pos[3]) < 1e-12 then
        twin = m
      end
    end
    assert(twin and twin.on and n.on, "an image on something")
    assert(n.on.dim == twin.on.dim, "of one dimension")
    if twin.on.dim == 1 then
      assert(twin.on.tag == foot and n.on.tag ~= foot, "the foot's other half: " .. n.on.tag)
    else
      assert(n.on.tag == twin.on.tag, "the dome is its own image")
    end
  end
end
assert(images == 4, "images: " .. images)
