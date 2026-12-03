-- A face across a bend of a flat surface is over it.
--
-- `quarter_ring.msh`: a quarter of a ring about z, radii 3 to 5, from z = 0
-- to 2. Surfaces 31 and 32 are its bottom and top, flat quarters of an
-- annulus; 33 and 34 its inner and outer walls; corners 1 to 8.
--
-- One block across the whole quarter. The middle of its top face's four
-- corners is at radius 2.83, inside the inner wall and beside the top in
-- the top's own plane; the face as it will lie, its sides on the arcs, is
-- on the top. It is over the top, and not over nothing.
gecko.load_geometry(FIXTURES .. "/quarter_ring.msh")

local corner = {
  { 3, 0, 0 }, { 5, 0, 0 }, { 0, 5, 0 }, { 0, 3, 0 },
  { 3, 0, 2 }, { 5, 0, 2 }, { 0, 5, 2 }, { 0, 3, 2 },
}
gecko.add_block(corner)
for _, n in ipairs(gecko.nodes()) do
  for tag, c in ipairs(corner) do
    if math.abs(n.pos[1] - c[1]) + math.abs(n.pos[2] - c[2]) + math.abs(n.pos[3] - c[3]) < 1e-9 then
      gecko.classify_node(n.id, 0, tag)
    end
  end
end
gecko.classify()

local function face_at(c)
  for _, f in ipairs(gecko.faces()) do
    local d = math.abs(f.center[1] - c[1]) + math.abs(f.center[2] - c[2]) + math.abs(f.center[3] - c[3])
    if d < 0.2 then
      return f
    end
  end
  error("no face near " .. table.concat(c, ", "))
end

for _, want in ipairs({
  { at = { 2, 2, 2 }, tag = 32, what = "the top" },
  { at = { 2, 2, 0 }, tag = 31, what = "the bottom" },
  { at = { 1.5, 1.5, 1 }, tag = 33, what = "the inner wall" },
  { at = { 2.5, 2.5, 1 }, tag = 34, what = "the outer wall" },
}) do
  local f = face_at(want.at)
  assert(f.on and f.on.dim == 2 and f.on.tag == want.tag,
    want.what .. " face is on " .. (f.on and (f.on.dim .. "/" .. f.on.tag) or "nothing") .. ", not surface " .. want.tag)
end
