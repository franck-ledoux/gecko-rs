-- Blocking round a box standing on a slab, on a fine front: the field is
-- read off a grid coarser than the first layer is thick.
--
-- `box_on_slab.msh`: the sphere of radius 10, surface 1, the far field;
-- the slab, four across and one thick, with a box two across and one high
-- standing in its middle — surfaces 2 to 12, the vehicle.
local vehicle = { 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12 }

-- The box round the vehicle cut in eight along each axis, and the blocks
-- over the slab but beside the box taken away: cells half a unit across
-- and a quarter high, their outside on the vehicle.
local function front()
  gecko.reset()
  gecko.load_geometry(FIXTURES .. "/box_on_slab.msh")
  gecko.box_geometry({ surfaces = vehicle, margin = 0 })
  local function halve(axis)
    local at = {}
    for _, n in ipairs(gecko.nodes()) do
      at[n.id] = n.pos
    end
    local cuts = {}
    for _, e in ipairs(gecko.edges()) do
      local p, q = at[e.nodes[1]], at[e.nodes[2]]
      local along = true
      for k = 1, 3 do
        if k ~= axis and (math.abs(p[k] - q[k]) > 1e-9 or math.abs(p[k]) > 1e-9) then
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
  for axis = 1, 3 do
    for _ = 1, 3 do
      halve(axis)
    end
  end
  local beside = {}
  for _, b in ipairs(gecko.blocks()) do
    local c = b.center
    if c[3] > 1 and (c[1] < 1 or c[1] > 3 or c[2] < 1 or c[2] > 3) then
      beside[#beside + 1] = b.id
    end
  end
  gecko.remove_blocks(beside)
  assert(gecko.stats().blocks == 320, gecko.stats().blocks .. " blocks")
  -- A tolerance well under a cell: the model's span is the far field's.
  gecko.classify({ tolerance = 0.002 })
end

-- A first layer a tenth thick, on a grid of cells four tenths: a tenth
-- off the slab's sides, `phi` read off the grid dips as a way out crosses
-- into the next cell, and the way goes on through it. A twentieth thick,
-- on a finer grid: at the box's foot, a twentieth off the slab and the
-- box both, every corner of the grid's cell is inside the vehicle, and
-- the node goes on straight, as it came up, until the field takes it.
for _, c in ipairs({ { first = 0.1, resolution = 48 }, { first = 0.05, resolution = 64 } }) do
  front()
  local said = gecko.aero_block({
    vehicle = vehicle,
    far = { 1 },
    layers = 2,
    first = c.first,
    resolution = c.resolution,
  })
  assert(said:find("2 layers of blocks", 1, true), said)
  gecko.mesh({ segments = 1 })
  local q = gecko.quality("scaled_jacobian")
  assert(q.inverted == 0, "first " .. c.first .. ": " .. q.inverted .. " inside out")
end
