-- Merging pieces of a geometry: docs/user-guide/geometry.md. Each model
-- labelled, before and after gecko.merge_smooth().
local L = dofile("lib.lua")
local DATA = "../../crates/gecko-geom/tests/data/"

for _, model in ipairs({ { "cylinder", { 1, -1.4, 1.1 } }, { "B47", nil } }) do
  gecko.reset()
  gecko.load_cad(DATA .. model[1] .. ".gcad")
  local view = model[2] and { view = model[2] } or {}
  L.shot("merge-" .. model[1]:lower() .. "-before", view)
  print(gecko.merge_smooth())
  L.shot("merge-" .. model[1]:lower() .. "-after", view)
end
