-- The blocking of the display tutorial: an eighth of a sphere of radius 1
-- (quarter_sphere.msh, made by gmsh from quarter_sphere.geo), boxed, its
-- corners put on the sphere's curves, the three faces of the box on the
-- sphere pillowed, three cuts, and smoothing. Twenty blocks.
--
-- Written by gecko from a session on the page; run it with
-- `gecko run blocking.lua`, or paste it into the console once the model
-- is open. tour.lua starts from it.
if not gecko.geometry() then
  gecko.load_geometry("quarter_sphere.msh")
end
gecko.box_geometry({ margin = 0.01 })
gecko.classify({ tolerance = 0.055 })
gecko.move_node(512, {0.6838133566395965, 0.7532236473259666, -0.08878406873400246}, { snap = 0.055 })
gecko.move_node(512, {0.6722008526942043, 0.7402260662755229, -0.000014126199727959587}, { snap = 0.055 })
gecko.classify_node({512}, 1, 2)
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.classify_node({1792}, 1, 1)
gecko.move_node(1280, {1.005132060106995, -0.004673700409387638, 1.0051429301736512}, { snap = 0.055 })
gecko.classify_node({1280}, 1, 3)
gecko.classify_node({1536}, 2, 1)
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.pillow({{1024, 0}, 768, 256})
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.split_sheet(3328, 0.534675288145692)
gecko.split_sheet(5376, 0.5056997601966523)
gecko.split_sheet(6144, 0.5538539343448626)
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.smooth{ rounds = 30, share = 0.55 }
gecko.smooth{ rounds = 30, share = 0.55 }
