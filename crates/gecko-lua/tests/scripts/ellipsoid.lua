-- The degree, on a front coarse for the vehicle. `ellipsoid.msh`: an
-- ellipsoid of half-axes 2, 1 and 1, surface 2, the vehicle; a sphere of
-- radius 8, surface 1, the far field round it.
gecko.load_geometry(FIXTURES .. "/ellipsoid.msh")

-- The box round the vehicle, cut once along each axis, and its outside put
-- on the vehicle: two by two quadrangles a side, a quarter of the ellipse
-- each way — the vehicle bulging up to 0.18 from them.
gecko.box_geometry({ surfaces = { 2 }, margin = 0 })
-- Its corners: the vehicle's triangles' box, near ±2, ±1, ±1.
local low, high = { math.huge, math.huge, math.huge }, { -math.huge, -math.huge, -math.huge }
for _, n in ipairs(gecko.nodes()) do
  for k = 1, 3 do
    low[k] = math.min(low[k], n.pos[k])
    high[k] = math.max(high[k], n.pos[k])
  end
end
for axis = 1, 3 do
  local at = {}
  for _, n in ipairs(gecko.nodes()) do
    at[n.id] = n.pos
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
for _, n in ipairs(gecko.nodes()) do
  local outside = false
  for k = 1, 3 do
    outside = outside or math.abs(n.pos[k] - low[k]) < 1e-9 or math.abs(n.pos[k] - high[k]) < 1e-9
  end
  if outside then
    gecko.classify_node({ n.id }, 2, 2)
  end
end

-- A first layer thinner than the vehicle bulges: at degree 1, said.
local box = #gecko.blocks()
local said = gecko.aero_block({ vehicle = { 2 }, far = { 1 }, layers = 3, first = 0.05 })
assert(said:find("at degree 1, where a block is its corners, its cells fold"), said)

-- Straight, the first layer's cells cross the vehicle, and the mesh says
-- why. Quadratic, the cells along the wall are moved onto it with the
-- points of the wall itself — the quadratic faces miss it by more than a
-- cell is thick — and none is inside out; nor at degree 3.
local meshed = gecko.mesh({ segments = 4 })
assert(gecko.quality().inverted > 0, "straight blocks fold")
assert(meshed:find("gecko.set_degree%(2%) or more lays the mesh"), meshed)
for _, degree in ipairs({ 2, 3 }) do
  gecko.set_degree(degree)
  meshed = gecko.mesh({ segments = 4 })
  local q = gecko.quality()
  assert(q.inverted == 0, "degree " .. degree .. ": " .. q.inverted .. " inside out")
  assert(not meshed:find("set_degree"), meshed)
end

-- Laid at degree 2, nothing to warn of: the layers taken away — the
-- meshes, the degrees and the layers undone — and laid again.
for _ = 1, 10 do
  if #gecko.blocks() == box then
    break
  end
  gecko.undo()
end
assert(#gecko.blocks() == box, #gecko.blocks() .. " blocks")
gecko.set_degree(2)
said = gecko.aero_block({ vehicle = { 2 }, far = { 1 }, layers = 3, first = 0.05 })
assert(not said:find("bulges"), said)
