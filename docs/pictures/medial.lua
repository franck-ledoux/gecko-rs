-- The medial axis of four planar surfaces, and the blocks along it, each
-- seen square on.
local data = "../../crates/gecko-geom/tests/data/"
for name, file in pairs{
  ell = "frame_ell",
  ring = "frame_ring",
  sharp = "frame_sharp",
  round = "frame_hytrv1_fine",
} do
  gecko.reset()
  gecko.load_geometry(data .. file .. ".msh")
  gecko.show_medial_axis(1)
  gecko.render("../user-guide/img/medial-" .. name .. ".png", {
    view = gecko.geometry().surfaces[1].normal,
    width = 900,
    height = 720,
    show = { "curves" },
  })
  gecko.hide_medial_axis()
  gecko.medial_axis_blocking(1)
  gecko.mesh{ segments = 6 }
  gecko.render("../user-guide/img/medial-blocks-" .. name .. ".png", {
    view = gecko.geometry().surfaces[1].normal,
    width = 900,
    height = 720,
    show = { "mesh", "blocks" },
  })
end

-- Two surfaces side by side: the second is fitted to the blocks of the first.
gecko.reset()
gecko.load_geometry(data .. "frame_ell_square.msh")
gecko.medial_axis_blocking(2)
gecko.medial_axis_blocking(1)
gecko.mesh{ segments = 6 }
gecko.render("../user-guide/img/medial-blocks-beside.png", {
  view = gecko.geometry().surfaces[1].normal,
  width = 900,
  height = 720,
  show = { "mesh", "blocks" },
})

-- Every planar surface of a part, at once.
gecko.reset()
gecko.load_geometry(data .. "mambo_S4.msh")
gecko.medial_axis_blocking()
gecko.mesh{ segments = 4 }
gecko.render("../user-guide/img/medial-blocks-together.png", {
  view = "iso",
  width = 900,
  height = 720,
  show = { "mesh", "blocks" },
})
