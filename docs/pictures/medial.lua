-- The medial axis of four planar surfaces, each seen square on.
local data = "../../crates/gecko-geom/tests/data/"
for name, file in pairs{
  ell = "frame_ell",
  ring = "frame_ring",
  sharp = "frame_sharp",
  round = "frame_hytrv1_fine",
} do
  gecko.load_geometry(data .. file .. ".msh")
  gecko.show_medial_axis(1)
  gecko.render("../user-guide/img/medial-" .. name .. ".png", {
    view = gecko.geometry().surfaces[1].normal,
    width = 900,
    height = 720,
    show = { "curves" },
  })
end
