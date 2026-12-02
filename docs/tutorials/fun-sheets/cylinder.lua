-- A 1-fun sheet, to try on the page: open cylinder.gcad first (the Open
-- button), then paste this into the console. It boxes the cylinder and
-- puts the box's corners on the two rims: one block, its sides on the wall.
--
-- Then: M to pick on the geometry, click the wall, P. The four corners of
-- the layer's inner side are on one smaller circle. Click the top too
-- before P, and the layer turns the corner, as far below the top as it is
-- in from the wall. Raise the degree (gecko.set_degree(3)) before P to see
-- the inner side curved.
-- Run outside the page, it opens cylinder.gcad itself.
if not gecko.geometry() then
  gecko.load_cad("cylinder.gcad")
end
gecko.box_geometry{ margin = 0 }
for _, z in ipairs({ 0, 2 }) do
  local rim = gecko.closest({ 1, 0, z }).curve
  local four = {}
  for _, node in ipairs(gecko.nodes()) do
    if math.abs(node.pos[3] - z) < 0.5 then four[#four + 1] = node.id end
  end
  gecko.classify_node(four, 1, rim.tag)
end
