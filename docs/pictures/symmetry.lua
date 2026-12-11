-- Planes of symmetry: docs/user-guide/symmetry.md. The half dome the tests
-- use: a hemisphere of radius 1 standing on the plane y = 0 it was cut
-- along, surface 4, in a far field of radius 5, surface 1; the plane
-- between them surfaces 2 and 3. Its planes shown; a blocking round the
-- vehicle laid on the half, mirrored across the cut into a whole one, and
-- its mesh made exactly symmetric.
local L = dofile("lib.lua")
local DOME = "../../crates/gecko-lua/tests/fixtures/dome.msh"

gecko.reset()
gecko.load_geometry(DOME)
local cut
for _, p in ipairs(gecko.symmetry_planes()) do
  print(p.number, p.kind, table.concat(p.normal, ", "))
  if p.kind == "cut" then
    cut = p.number
  end
end
gecko.show_planes()
L.shot("symmetry-planes", { center = { 0, 1.5, 0 }, radius = 6, view = { 1, 1.1, 1.6 }, up = { 0, 1, 0 } })

-- The blocking round the vehicle, on the half: as the tests lay it.
-- The box round the vehicle, four by four by four, its outside put on it:
-- its bottom, on the plane, has its rim on the vehicle's foot and the
-- rest on nothing, inside the vehicle.
gecko.box_geometry({ surfaces = { 4 }, margin = 0 })
local function halve(axis)
  local at = {}
  for _, n in ipairs(gecko.nodes()) do
    at[n.id] = n.pos
  end
  local low = { -1, 0, -1 }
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
for axis = 1, 3 do
  halve(axis)
  halve(axis)
end
local function zero(x)
  return math.abs(x) < 1e-9
end
for _, n in ipairs(gecko.nodes()) do
  local p = n.pos
  local rim = zero(math.abs(p[1]) - 1) or zero(math.abs(p[3]) - 1)
  if zero(p[2]) then
    if rim then
      if zero(p[1]) then
        gecko.classify_node({ n.id }, 0, p[3] > 0 and 3 or 4)
      else
        gecko.classify_node({ n.id }, 1, p[1] < 0 and 7 or 8)
      end
    end
  elseif rim or zero(p[2] - 1) then
    gecko.classify_node({ n.id }, 2, 4)
  end
end

print(gecko.aero_block({
  vehicle = { 4 }, far = { 1 }, symmetry = { 2, 3 }, layers = 3, first = 0.1, resolution = 32, wall = 0.01,
}))
gecko.show_planes(cut)
local SIDE = { center = { 0, 0, 0 }, radius = 5.5, view = { 0.3, 0.25, 1 }, up = { 0, 1, 0 } }
L.shot("symmetry-half", SIDE)
print(gecko.mirror(cut))
L.shot("symmetry-mirrored", SIDE)
print(gecko.symmetrize({ plane = cut, mesh = 4 }))
gecko.hide_planes()
L.shot("symmetry-mesh", { center = { 0, 0, 0 }, radius = 5.5, view = { 0, 0, 1 }, up = { 0, 1, 0 }, cut = { 0, 0, 1, 0 } })

-- A section, for docs/user-guide/display.md: the whole blocking and its
-- mesh, everything with its middle at x > 0 left out, seen from that side.
L.shot("section", {
  center = { 0, 0, 0 }, radius = 5.5, view = { 1, 0.7, 0.9 }, up = { 0, 1, 0 },
  show = { "blocks", "mesh" }, color = "block", cut = { 1, 0, 0, 0 },
})
