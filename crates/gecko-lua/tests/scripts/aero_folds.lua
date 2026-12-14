-- Blocking round a vehicle whose front folds both ways: an L-shaped slab,
-- four across and one thick, inside a sphere.
--
-- `ell_slab.msh`: the sphere of radius 10, surface 1, the far field; the
-- slab's eight faces, surfaces 2 to 9, the vehicle. The edge inside the L
-- is an end, and at its top and bottom two corners meet it.
local vehicle = { 2, 3, 4, 5, 6, 7, 8, 9 }

-- The box round the slab cut into four by four blocks, and the four in
-- the L's notch taken away: twelve blocks, their outside on the slab.
local function slab()
  gecko.reset()
  gecko.load_geometry(FIXTURES .. "/ell_slab.msh")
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
  for axis = 1, 2 do
    halve(axis)
    halve(axis)
  end
  local notch = {}
  for _, b in ipairs(gecko.blocks()) do
    if b.center[1] > 2 and b.center[2] > 2 then
      notch[#notch + 1] = b.id
    end
  end
  gecko.remove_blocks(notch)
  assert(gecko.stats().blocks == 12, gecko.stats().blocks .. " blocks")
  gecko.classify({ tolerance = 0.02 })
end

-- Eight layers: the second is thin enough for the patterns. The corners
-- round the outline and the end inside the L are laid together, a block
-- filling the corner where two corners meet the end.
slab()
local said = gecko.aero_block({ vehicle = vehicle, far = { 1 }, layers = 8, first = 0.1, resolution = 48 })
assert(said:find("corners and ends along 38 edges, two corners meeting an end at 2 nodes", 1, true), said)
gecko.mesh({ segments = 2 })
local q = gecko.quality("scaled_jacobian")
assert(q.inverted == 0 and q.min > 0.2, "inverted " .. q.inverted .. ", worst " .. q.min)

-- Without them, the cells in the L's inside edge are crushed.
slab()
gecko.aero_block({ vehicle = vehicle, far = { 1 }, layers = 8, first = 0.1, resolution = 48, insertions = false })
gecko.mesh({ segments = 2 })
local flat = gecko.quality("scaled_jacobian")
assert(flat.min < 0.01, "worst without the patterns " .. flat.min)

-- Three layers: the second, halfway to the far field, is too thick for
-- the patterns, whose blocks would cross. The layers are laid again
-- without them, and that is said.
slab()
said = gecko.aero_block({ vehicle = vehicle, far = { 1 }, layers = 3, first = 0.1, resolution = 48 })
assert(said:find("did not fit the second layer", 1, true), said)
assert(not said:find("meeting an end", 1, true), said)

-- Curved, the edges going up follow the field's way out from the slab,
-- bending round it, rather than being chords: by more than three
-- thousandths of their length, each of hundreds.
slab()
gecko.set_degree(3)
gecko.aero_block({ vehicle = vehicle, far = { 1 }, layers = 8, first = 0.1, resolution = 48 })
-- How far from the slab: an edge going up gets further from it along
-- its length; one across a layer, hardly.
local function away(p)
  local d = math.huge
  for _, tag in ipairs(vehicle) do
    d = math.min(d, gecko.closest(p, { dim = 2, tag = tag }).distance)
  end
  return d
end
local bent = 0
for _, e in ipairs(gecko.edge_curves().edges) do
  local p = e.points
  local a, b = p[1], p[#p]
  local d = { b[1] - a[1], b[2] - a[2], b[3] - a[3] }
  local length = math.sqrt(d[1] ^ 2 + d[2] ^ 2 + d[3] ^ 2)
  if e.free and math.abs(away(b) - away(a)) > 0.8 * length then
    local most = 0
    for _, x in ipairs(p) do
      local t = ((x[1] - a[1]) * d[1] + (x[2] - a[2]) * d[2] + (x[3] - a[3]) * d[3]) / length ^ 2
      local off = 0
      for k = 1, 3 do
        off = off + (x[k] - a[k] - t * d[k]) ^ 2
      end
      most = math.max(most, math.sqrt(off) / length)
    end
    if most > 0.003 then
      bent = bent + 1
    end
  end
end
assert(bent > 200, bent .. " edges going up bent")
gecko.mesh({ segments = 2 })
q = gecko.quality("scaled_jacobian")
assert(q.inverted == 0, q.inverted .. " cells inside out, curved")
