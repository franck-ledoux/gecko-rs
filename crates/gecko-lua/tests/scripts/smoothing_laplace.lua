-- Smoothing by averaging: `method = "laplace"`, each node towards the
-- middle of its neighbours, every move from the same positions.

-- A cube cut in three along each axis: twenty-seven blocks, eight nodes
-- inside, free.
gecko.create_cube{ origin = { 0, 0, 0 }, size = 3 }
local function along(axis, length)
  local b = gecko.blocking()
  local pos = {}
  for _, n in ipairs(b.nodes) do pos[n.id] = n.pos end
  for _, e in ipairs(b.edges) do
    local p, q = pos[e.nodes[1]], pos[e.nodes[2]]
    local d = { q[1] - p[1], q[2] - p[2], q[3] - p[3] }
    local only = true
    for k = 1, 3 do
      if k ~= axis and math.abs(d[k]) > 1e-9 then only = false end
    end
    if only and math.abs(math.abs(d[axis]) - length) < 1e-9 then return e.id end
  end
end
for axis = 1, 3 do
  gecko.split_sheet(along(axis, 3), 1 / 3)
  gecko.split_sheet(along(axis, 2), 1 / 2)
end
assert(gecko.stats().blocks == 27, "27 blocks, not " .. gecko.stats().blocks)

-- One node inside pushed off, and the average brings it back.
local lone
for _, n in ipairs(gecko.blocking().nodes) do
  local p = n.pos
  if p[1] > 0.5 and p[1] < 1.5 and p[2] > 0.5 and p[2] < 1.5 and p[3] > 0.5 and p[3] < 1.5 then lone = n end
end
gecko.move_node(lone.id, { 1.3, 1.2, 0.8 })
local said = gecko.smooth{ rounds = 100, share = 0.5, method = "laplace" }
assert(said:find("by averaging", 1, true), said)
for _, n in ipairs(gecko.blocking().nodes) do
  if n.id == lone.id then
    for k = 1, 3 do
      assert(math.abs(n.pos[k] - 1) < 1e-3, "back to 1, not " .. n.pos[k])
    end
  end
end
assert(gecko.blocking().summary.inverted_blocks == 0)

-- The script says which smoothing it was; the other one says nothing more.
gecko.smooth{ rounds = 2 }
local script = gecko.script()
assert(script:find('gecko.smooth{ rounds = 100, share = 0.5, method = "laplace" }', 1, true), script)
assert(script:find("gecko.smooth{ rounds = 2, share = 0.5 }", 1, true), script)
