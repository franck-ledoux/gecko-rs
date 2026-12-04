-- What the picture scripts share. Each script is run from this folder by
-- docs/pictures.sh, so the models are at ../tutorials/… and the pictures
-- go to ../user-guide/img/.
local L = {}

L.IMG = "../user-guide/img/"
L.SIZE = { width = 900, height = 600 }

--- A picture, at the guide's size, with whatever options are given.
function L.shot(name, options)
  local o = { width = L.SIZE.width, height = L.SIZE.height }
  for k, v in pairs(options or {}) do o[k] = v end
  gecko.render(L.IMG .. name .. ".png", o)
end

--- Glue every pair of faces that sit on the same four corners.
function L.weld()
  local seen, pairs_ = {}, {}
  for _, f in ipairs(gecko.faces()) do
    local key = string.format("%.4f/%.4f/%.4f", f.center[1], f.center[2], f.center[3])
    if seen[key] then pairs_[#pairs_ + 1] = { seen[key], f.id } else seen[key] = f.id end
  end
  for _, p in ipairs(pairs_) do gecko.glue_faces(p[1], p[2]) end
end

--- `nx` by `ny` by `nz` cubes of side `size` from `origin`, welded.
function L.grid(nx, ny, nz, size, origin)
  size = size or 1
  origin = origin or { 0, 0, 0 }
  for i = 0, nx - 1 do
    for j = 0, ny - 1 do
      for k = 0, nz - 1 do
        gecko.create_cube{ origin = { origin[1] + i * size, origin[2] + j * size, origin[3] + k * size }, size = size }
      end
    end
  end
  L.weld()
end

--- The node at a point.
function L.node(p)
  for _, n in ipairs(gecko.nodes()) do
    if math.abs(n.pos[1] - p[1]) + math.abs(n.pos[2] - p[2]) + math.abs(n.pos[3] - p[3]) < 1e-6 then
      return n.id
    end
  end
  error("no node at " .. table.concat(p, ", "))
end

--- The face whose centre is nearest a point, and its block.
function L.face(p)
  local best, d = nil, math.huge
  for _, f in ipairs(gecko.faces()) do
    local e = (f.center[1] - p[1]) ^ 2 + (f.center[2] - p[2]) ^ 2 + (f.center[3] - p[3]) ^ 2
    if e < d then best, d = f, e end
  end
  return best
end

return L
