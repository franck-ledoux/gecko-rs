-- The box round the vehicle, cut in a grid of `n` by `n` by `n` blocks
-- (`n` a power of two), and its outside put on the vehicle: the front the
-- layers are laid from. `place(p, faces)` says where the node of the box's
-- outside at `p` goes — a dimension and a tag: a corner of the vehicle, a
-- curve or a surface of it, or nothing — and the edges and faces follow
-- their nodes. `faces` is how many of the box's faces the node is on: 1
-- inside a face, 2 along an edge of the box, 3 at a corner.
local function grid(n, vehicle, place)
  gecko.box_geometry({ surfaces = vehicle, margin = 0 })
  -- The box's lowest corner, where every cut line starts from.
  local low = { math.huge, math.huge, math.huge }
  for _, node in ipairs(gecko.nodes()) do
    for k = 1, 3 do
      low[k] = math.min(low[k], node.pos[k])
    end
  end
  local function halve(axis)
    local at = {}
    for _, node in ipairs(gecko.nodes()) do
      at[node.id] = node.pos
    end
    local cuts = {}
    for _, e in ipairs(gecko.edges()) do
      local p, q = at[e.nodes[1]], at[e.nodes[2]]
      local along = true
      for k = 1, 3 do
        if k ~= axis and (math.abs(p[k] - q[k]) > 1e-9 or math.abs(p[k] - low[k]) > 1e-9) then
          along = false
        end
      end
      if along then
        cuts[#cuts + 1] = e.id
      end
    end
    for _, e in ipairs(cuts) do
      gecko.split_sheet(e, 0.5)
    end
  end
  local times = math.floor(math.log(n, 2) + 0.5)
  for axis = 1, 3 do
    for _ = 1, times do
      halve(axis)
    end
  end
  -- The faces on the outside of the box: on the vehicle, pulled down onto it.
  local high = { -math.huge, -math.huge, -math.huge }
  for _, node in ipairs(gecko.nodes()) do
    for k = 1, 3 do
      high[k] = math.max(high[k], node.pos[k])
    end
  end
  -- Each node of the outside onto its entity, and pulled onto it.
  local count = 0
  for _, node in ipairs(gecko.nodes()) do
    local p = node.pos
    -- How many of the box's faces it is on: 1 inside a face, 2 along an
    -- edge, 3 at a corner.
    local faces = 0
    for k = 1, 3 do
      if math.abs(p[k] - low[k]) < 1e-9 or math.abs(p[k] - high[k]) < 1e-9 then
        faces = faces + 1
      end
    end
    if faces > 0 then
      local dim, tag = place(p, faces)
      -- Nothing: a node on no part of the vehicle, left where it is.
      if dim then
        gecko.classify_node({ node.id }, dim, tag)
        count = count + 1
      end
    end
  end
  return count
end

return grid
