//! What each function of the `gecko` table is for: how it is called, one
//! or two lines on what it does, and the page of the user guide that says
//! the rest.
//!
//! One table, read three ways: `gecko.help(name)` in any host, the page's
//! console as you type, and a test that fails when a function of the
//! `gecko` table has no entry here — or an entry names a function, or a
//! page of the guide, that is not there.

/// Where the user guide is published. Each entry's page is a path under it.
pub const DOCS: &str = "https://franck-ledoux.github.io/gecko-rs/";

/// One function of the `gecko` table.
pub struct Help {
    pub name: &'static str,
    /// How it is called: required arguments positional, optional ones in
    /// the table at the end.
    pub call: &'static str,
    pub what: &'static str,
    /// The page of the guide, under [`DOCS`], with its anchor.
    pub page: &'static str,
}

const fn h(name: &'static str, call: &'static str, what: &'static str, page: &'static str) -> Help {
    Help {
        name,
        call,
        what,
        page,
    }
}

/// Every function, in the order the guide's reference table has them.
pub const HELP: &[Help] = &[
    // --- making and unmaking blocks
    h(
        "create_cube",
        "gecko.create_cube{ origin = {x,y,z}, size = 1 }",
        "One block: an axis-aligned cube of side `size`, `origin` its lowest corner.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "add_block",
        "gecko.add_block{ {x,y,z}, … }",
        "One block on eight corners: the bottom four anticlockwise seen from above, then the top four above them.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "face_on_surface",
        "gecko.face_on_surface(tag)",
        "A quadrangle laid on a surface of the geometry, its corners on the surface's corners or sides.",
        "user-guide/faces/#laying-a-quadrangle-on-a-surface",
    ),
    h(
        "frame_field_blocking",
        "gecko.frame_field_blocking(tag)",
        "A surface of the geometry cut into quadrangles along its cross field — its singularities and the lines of the field from them — each laid as a face.",
        "user-guide/faces/#blocking-a-surface-along-its-cross-field",
    ),
    h(
        "show_cross_field",
        "gecko.show_cross_field(tag)",
        "Show the cross field of a surface: a cross a triangle, its singularities of three (red) and five (blue), and the lines it would be blocked along.",
        "user-guide/faces/#blocking-a-surface-along-its-cross-field",
    ),
    h(
        "hide_cross_field",
        "gecko.hide_cross_field()",
        "Stop showing the cross field.",
        "user-guide/faces/#blocking-a-surface-along-its-cross-field",
    ),
    h(
        "medial_axis_blocking",
        "gecko.medial_axis_blocking(tag or { tags }, { size = …, tolerance = … })",
        "A planar surface of the geometry cut into quadrangles along its medial axis, each laid as a face: as few as will do, or with sides about the size given. Fitted to the blocks already next to it, cutting them where it must. With several, or with none for every planar one, they are done together and nothing is cut.",
        "user-guide/faces/#blocking-a-planar-surface-along-its-medial-axis",
    ),
    h(
        "show_medial_axis",
        "gecko.show_medial_axis(tag, { tolerance = …, size = …, quads = … })",
        "Show the medial axis of a planar surface, simplified by moving its boundary by at most the tolerance and cut into pieces of about the size: green where quadrangles run along it, red along their diagonals, blue at corners, purple at rounded ends. With quads, the quadrangles it gives, with sides about so long.",
        "user-guide/faces/#the-medial-axis-of-a-planar-surface",
    ),
    h(
        "hide_medial_axis",
        "gecko.hide_medial_axis()",
        "Stop showing the medial axis.",
        "user-guide/faces/#the-medial-axis-of-a-planar-surface",
    ),
    h(
        "add_face",
        "gecko.add_face({ {x,y,z}, … }, { on = …, surface = … })",
        "One quadrangle on four points, welded to the faces it is laid against; `on` says what each corner follows, `surface` what the face is on.",
        "user-guide/faces/#laying-a-quadrangle-on-four-points",
    ),
    h(
        "add_face_between",
        "gecko.add_face_between(edge, edge, { surface = … })",
        "One quadrangle between two edges already there, on their four nodes; edge after edge, a ribbon of faces.",
        "user-guide/faces/#a-ribbon-of-faces-between-edges",
    ),
    h(
        "add_face_along",
        "gecko.add_face_along(edge, face, { surface = … })",
        "The next face of a ribbon: beside `face`, from `edge`, which runs on from one of its corners, to the edge across from it.",
        "user-guide/faces/#a-ribbon-of-faces-between-edges",
    ),
    h(
        "add_slab",
        "gecko.add_slab({ {x,y,z}, … }, { on = …, thickness = … })",
        "A thin block on four points, welded like a face; `thickness` signed, the other side for a negative one.",
        "user-guide/faces/#laying-a-quadrangle-on-four-points",
    ),
    h(
        "remove_face",
        "gecko.remove_face(face)",
        "Take one face of a patch away. A face of a block is refused: remove the block.",
        "user-guide/faces/#taking-one-away",
    ),
    h(
        "remove_faces",
        "gecko.remove_faces({ face, … })",
        "Take several faces of patches away, as one step.",
        "user-guide/faces/#taking-one-away",
    ),
    h(
        "extrude_patch",
        "gecko.extrude_patch(face, height)",
        "Raise the whole patch the face is in into a layer of blocks, `height` thick; negative for the other side.",
        "user-guide/faces/#raising-it-into-blocks",
    ),
    h(
        "remove_block",
        "gecko.remove_block(block)",
        "Take one block away.",
        "user-guide/gluing/#removing-a-block",
    ),
    h(
        "remove_blocks",
        "gecko.remove_blocks({ block, … })",
        "Take several blocks away, as one step of undo.",
        "user-guide/gluing/#removing-a-block",
    ),
    h(
        "glue_faces",
        "gecko.glue_faces(first, second)",
        "Weld two free faces of blocks into one, their corners paired up, the seam where the classification says.",
        "user-guide/gluing/#from-a-script",
    ),
    h(
        "extrude_face",
        "gecko.extrude_face(face, block, height) or gecko.extrude_face({ {face, block}, … }, height)",
        "Grow a block out of a free face; several at once are welded where they meet.",
        "user-guide/gluing/#growing-a-block-out-of-a-face",
    ),
    h(
        "reset",
        "gecko.reset()",
        "An empty session: no blocks, no geometry, no mesh. One step of undo.",
        "user-guide/scripting/#writing-it",
    ),
    // --- pillows, chords, fun sheets
    h(
        "pillow",
        "gecko.pillow({ {face, block}, … }, { tolerance = … })",
        "A layer of blocks laid under a set of faces — pairs from gecko.faces(); a bare face has its block found.",
        "user-guide/pillowing/#doing-it",
    ),
    h(
        "pillow_blocks",
        "gecko.pillow_blocks({ block, … }, { outer = true })",
        "A layer of blocks round a set of blocks, inside them; `outer = false` leaves out their faces on the boundary.",
        "user-guide/pillowing/#round-blocks",
    ),
    h(
        "fun_sheet",
        "gecko.fun_sheet{ surfaces = { tag, … }, curves = { tag, … }, share = 1/3 }",
        "A layer of blocks along surfaces or curves of the geometry, parallel to them, `share` of the blocks' thickness deep.",
        "user-guide/fun-sheets/#what-it-does",
    ),
    h(
        "remove_chord",
        "gecko.remove_chord(face, block)",
        "Take away the whole row of blocks through a face, starting from that block.",
        "user-guide/chords/#removing-a-chord",
    ),
    h(
        "pillow_chord",
        "gecko.pillow_chord(face, block, { tolerance = … })",
        "An o-grid along the row of blocks through a face.",
        "user-guide/chords/#an-o-grid-along-a-chord",
    ),
    h(
        "collapse_chord",
        "gecko.collapse_chord(a, b)",
        "Collapse the chord through the face whose opposite corners are nodes `a` and `b`, along that diagonal: its blocks go.",
        "user-guide/chords/#collapsing-a-chord",
    ),
    // --- sheets
    h(
        "split_sheet",
        "gecko.split_sheet(edge, at)",
        "Cut the sheet through an edge in two, at `at` along it, from 0 to 1.",
        "user-guide/sheets/#cutting",
    ),
    h(
        "remove_sheet",
        "gecko.remove_sheet(edge[, close])",
        "Take the sheet through an edge out; `close = false` leaves the gap open.",
        "user-guide/sheets/#taking-a-sheet-out",
    ),
    h(
        "set_segments",
        "gecko.set_segments(edge, segments)",
        "How many mesh segments along the edge — and so along every edge of its sheet.",
        "user-guide/meshing/#how-many-segments",
    ),
    // --- nodes and classification
    h(
        "move_node",
        "gecko.move_node(node, {x,y,z}, { carrying = { node, … }, snap = … })",
        "Move a node, and the nodes it carries by as much; snapped onto the geometry within `snap`, 0 for not at all.",
        "user-guide/classification/#moving-freezing-letting-go",
    ),
    h(
        "classify",
        "gecko.classify{ tolerance = 0.02 }",
        "Put every node, edge and face near enough the geometry on it; `tolerance` a share of the model's size.",
        "user-guide/classification/#from-a-script",
    ),
    h(
        "classify_node",
        "gecko.classify_node(nodes, dim, tag)",
        "Put one node or a list on a corner (dim 0), a curve (1) or a surface (2).",
        "user-guide/classification/#from-a-script",
    ),
    h(
        "classify_edge",
        "gecko.classify_edge(edges, dim, tag)",
        "Put edges on a curve or a surface; `tag` may be a list, taken as one.",
        "user-guide/classification/#on-several-entities-at-once",
    ),
    h(
        "classify_face",
        "gecko.classify_face(faces, dim, tag, { down = true })",
        "Put faces on a surface; `tag` may be a list; `down = true` puts their corners and sides on its rim too.",
        "user-guide/classification/#laying-a-face-down",
    ),
    h(
        "unclassify_node",
        "gecko.unclassify_node(nodes)",
        "Take nodes off the geometry.",
        "user-guide/classification/#moving-freezing-letting-go",
    ),
    h(
        "unclassify_edge",
        "gecko.unclassify_edge(edges)",
        "Take edges off the geometry, and keep them off until put back.",
        "user-guide/classification/#moving-freezing-letting-go",
    ),
    h(
        "unclassify_face",
        "gecko.unclassify_face(faces)",
        "Take faces off the geometry, and keep them off until put back.",
        "user-guide/classification/#moving-freezing-letting-go",
    ),
    h(
        "freeze_node",
        "gecko.freeze_node(nodes)",
        "Hold nodes where they are: nothing moves them, smoothing included.",
        "user-guide/classification/#moving-freezing-letting-go",
    ),
    h(
        "thaw_node",
        "gecko.thaw_node(nodes)",
        "Let frozen nodes move again.",
        "user-guide/classification/#moving-freezing-letting-go",
    ),
    // --- the geometry
    h(
        "load_geometry",
        "gecko.load_geometry(path)",
        "Open a gmsh surface mesh, `.msh`, as the geometry. The blocks stay, on nothing.",
        "user-guide/geometry/#opening-one",
    ),
    h(
        "load_cad",
        "gecko.load_cad(path)",
        "Open an exact geometry, `.gcad`. The blocks stay, on nothing.",
        "user-guide/geometry/#an-exact-geometry-the-gcad-format",
    ),
    h(
        "clear_geometry",
        "gecko.clear_geometry()",
        "Drop the geometry. The blocks stay, on nothing.",
        "user-guide/geometry/#dropping-it",
    ),
    h(
        "box_geometry",
        "gecko.box_geometry{ surfaces = { tag, … }, margin = 0.02 }",
        "One block round the geometry, or round some of its surfaces; `margin` a share of each half-side.",
        "user-guide/geometry/#a-box-round-it",
    ),
    h(
        "merge_curves",
        "gecko.merge_curves({ tag, … })",
        "Run curves together into one, for the whole model.",
        "user-guide/geometry/#merging-pieces-of-it",
    ),
    h(
        "merge_surfaces",
        "gecko.merge_surfaces({ tag, … })",
        "Run surfaces together into one, for the whole model.",
        "user-guide/geometry/#merging-pieces-of-it",
    ),
    h(
        "merge_smooth",
        "gecko.merge_smooth{ angle = 10 }",
        "Merge every pair of curves or surfaces that meet within `angle` degrees.",
        "user-guide/geometry/#merging-pieces-of-it",
    ),
    h(
        "files",
        "gecko.files()",
        "What can be opened by name here: the working directory, or the files handed to the page.",
        "user-guide/scripting/#files",
    ),
    // --- blockings saved
    h(
        "save_blocking",
        "gecko.save_blocking(path)",
        "Write the blocks alone to a `.gblock`: no geometry, no classification, no history.",
        "user-guide/geometry/#another-geometry-under-the-same-blocks",
    ),
    h(
        "load_blocking",
        "gecko.load_blocking(path)",
        "Read a `.gblock` in place of the blocks there are, over the geometry loaded, on nothing.",
        "user-guide/geometry/#another-geometry-under-the-same-blocks",
    ),
    // --- smoothing, meshing, curving
    h(
        "smooth",
        "gecko.smooth{ rounds = 5, share = 0.5, method = \"laplace\" }",
        "Move every free node towards blocks as cubic as they can be, the geometry respected; `method = \"laplace\"` averages instead.",
        "user-guide/smoothing/#what-it-aims-at",
    ),
    h(
        "smooth_mesh",
        "gecko.smooth_mesh{ rounds = 5, share = 0.5 }",
        "Smooth every node of the mesh likewise; the blocks are not touched.",
        "user-guide/smoothing/#smoothing-the-mesh",
    ),
    h(
        "aero_block",
        "gecko.aero_block{ vehicle = { tag, … }, far = { tag, … }, layers = 4, first = 0.05, … }",
        "Layers of blocks from a vehicle's surfaces out to the far field; also `wall`, `resolution`, `smoothing`, `insertions`, `segments`, `symmetry`.",
        "user-guide/aero/#the-options",
    ),
    h(
        "mesh",
        "gecko.mesh{ segments = 10 }",
        "Mesh every block, `segments` along each edge nobody has said otherwise of.",
        "user-guide/meshing/#how-many-segments",
    ),
    h(
        "clear_mesh",
        "gecko.clear_mesh()",
        "Drop the mesh.",
        "user-guide/meshing/#looking-at-it",
    ),
    h(
        "export_vtk",
        "gecko.export_vtk(path[, segments])",
        "Write the mesh as a VTK file, meshing first if it has to.",
        "user-guide/meshing/#writing-it-out",
    ),
    h(
        "set_degree",
        "gecko.set_degree(degree)",
        "Build every block at this degree, 1 to 8: above 1 their edges are NURBS following the geometry.",
        "user-guide/curved/#edges",
    ),
    h(
        "move_control",
        "gecko.move_control(cell, id, { i, … }, {x,y,z})",
        "Move a control point inside a curved edge, face or block on nothing, by its place in the cell's net.",
        "user-guide/curved/#control-nets",
    ),
    h(
        "export_curved_vtk",
        "gecko.export_curved_vtk(path)",
        "Write the curved blocks as VTK Lagrange hexahedra, at a degree above 1.",
        "user-guide/curved/#writing-it-out",
    ),
    h(
        "export_fields",
        "gecko.export_fields(path)",
        "Write the fields the last aero_block was steered by, for ParaView.",
        "user-guide/aero/#what-it-does",
    ),
    // --- groups
    h(
        "group",
        "gecko.group(name, { block, … }, { written = true, surfaces = { … }, curves = { … }, corners = { … } })",
        "Put blocks in a group, made if there is none of that name, and entities of the geometry, hidden with it; `written` says whether it reaches the mesh file.",
        "user-guide/meshing/#groups-in-the-file",
    ),
    h(
        "ungroup",
        "gecko.ungroup(name, { block, … }, { surfaces = { … }, curves = { … }, corners = { … } })",
        "Take blocks, or entities of the geometry, out of a group; the group stays.",
        "user-guide/meshing/#groups-in-the-file",
    ),
    h(
        "rename_group",
        "gecko.rename_group(name, to)",
        "Call a group something else.",
        "user-guide/meshing/#groups-in-the-file",
    ),
    h(
        "drop_group",
        "gecko.drop_group(name)",
        "Do away with a group; its blocks stay.",
        "user-guide/meshing/#groups-in-the-file",
    ),
    // --- shown
    h(
        "show_sheet",
        "gecko.show_sheet(edge, { mode, color, gradient, others, layer, alpha, add })",
        "Show the sheet through an edge — `mode` \"primal\" (its blocks), \"dual\" (its middle surface) or \"mesh\" (its cells) — the rest faded.",
        "user-guide/sheets/#showing-a-sheet",
    ),
    h(
        "show_chord",
        "gecko.show_chord(face, block, { mode, color, gradient, others, column, alpha, add })",
        "Show the chord through a face likewise: its blocks, its centre line or its cells.",
        "user-guide/chords/#showing-a-chord",
    ),
    h(
        "show_sheets_of",
        "gecko.show_sheets_of(block, { … })",
        "Show the three sheets through a block, in green, yellow and red.",
        "user-guide/sheets/#showing-a-sheet",
    ),
    h(
        "show_chords_of",
        "gecko.show_chords_of(block, { … })",
        "Show the three chords through a block.",
        "user-guide/chords/#showing-a-chord",
    ),
    h(
        "show_all_sheets",
        "gecko.show_all_sheets{ … }",
        "Show every sheet, one colour each.",
        "user-guide/sheets/#showing-a-sheet",
    ),
    h(
        "show_all_chords",
        "gecko.show_all_chords{ … }",
        "Show every chord, one colour each.",
        "user-guide/chords/#showing-a-chord",
    ),
    h(
        "shown",
        "gecko.shown()",
        "What is shown: an `id`, what it is, its colour and its blocks, for each.",
        "user-guide/sheets/#showing-a-sheet",
    ),
    h(
        "hide",
        "gecko.hide(id) or gecko.hide({ id, … }) or gecko.hide()",
        "Stop showing one, a list, or everything shown.",
        "user-guide/sheets/#showing-a-sheet",
    ),
    // --- going back
    h(
        "undo",
        "gecko.undo()",
        "Go back one step.",
        "user-guide/interface/#going-back",
    ),
    h(
        "set_history",
        "gecko.set_history(steps)",
        "How many steps of undo are kept.",
        "user-guide/interface/#going-back",
    ),
    // --- the reads
    h(
        "nodes",
        "gecko.nodes()",
        "Every node: its `id`, where it is (`pos`), what it is `on`, whether it is frozen.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "edges",
        "gecko.edges()",
        "Every edge: its `id`, its two `nodes`, what it is `on`.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "faces",
        "gecko.faces()",
        "Every face: its `id`, its `block` (or the `patch` it is in), its `center`, what it is `on`.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "blocks",
        "gecko.blocks()",
        "Every block: its `id` and its `center`.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "stats",
        "gecko.stats()",
        "The counts: blocks, nodes, edges, faces, the geometry's entities, the mesh, the history.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "groups",
        "gecko.groups()",
        "Each group: its `name`, its `blocks`, whether it is `written` to the mesh file.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "entities",
        "gecko.entities()",
        "Every entity of the geometry, as `{dim, tag}`.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "sheet",
        "gecko.sheet(edge)",
        "The sheet through an edge: its `edges`, `blocks` and `segments`.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "sheet_cells",
        "gecko.sheet_cells(edge)",
        "The same sheet cell by cell: `nodes`, `edges`, `faces`, `blocks`, and the blocks `beside` it.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "chord",
        "gecko.chord(face, block)",
        "The chord through a face: its `blocks` and the `edges` along it.",
        "user-guide/scripting/#writing-it",
    ),
    h(
        "quality",
        "gecko.quality([metric], [cells])",
        "One metric of the mesh, the scaled Jacobian when none is named: `min`, `max`, `mean`, the `worst` cells, a `histogram`. Of the hexahedra, or of the quadrangles of the faces that bound no block with `\"quads\"`.",
        "user-guide/meshing/#how-good-it-is",
    ),
    h(
        "fidelity",
        "gecko.fidelity{ tolerance = 0.25 }",
        "How faithfully the mesh follows the geometry; `tolerance` a share of the local element size.",
        "user-guide/meshing/#how-faithfully-it-follows-the-geometry",
    ),
    h(
        "edge_curves",
        "gecko.edge_curves()",
        "At a degree above 1, each curved edge: degree, control points, knots, weights.",
        "user-guide/curved/#control-nets",
    ),
    h(
        "face_patches",
        "gecko.face_patches()",
        "At a degree above 1, each curved face, likewise.",
        "user-guide/curved/#control-nets",
    ),
    h(
        "block_volumes",
        "gecko.block_volumes()",
        "At a degree above 1, each curved block, likewise.",
        "user-guide/curved/#control-nets",
    ),
    h(
        "curved_quality",
        "gecko.curved_quality()",
        "The curved blocks measured: whether each is sound, and how far from it.",
        "user-guide/curved/#is-it-sound",
    ),
    h(
        "vtk",
        "gecko.vtk()",
        "The mesh as VTK text, or nil when there is none.",
        "user-guide/meshing/#writing-it-out",
    ),
    h(
        "script",
        "gecko.script()",
        "The session written out as Lua: what it would take to get here.",
        "user-guide/scripting/#the-session-writes-itself-down",
    ),
    h(
        "geometry",
        "gecko.geometry()",
        "Every entity of the geometry in numbers: size, incidence, shape — to plan a blocking from.",
        "user-guide/programs/#the-geometry-described",
    ),
    h(
        "polyline",
        "gecko.polyline(curve)",
        "A curve's nodes, in order.",
        "user-guide/programs/#the-geometry-described",
    ),
    h(
        "closest",
        "gecko.closest({x,y,z}, { dim, tag })",
        "The nearest corner, curve and surface to a point — or the nearest point of one entity.",
        "user-guide/programs/#the-geometry-described",
    ),
    h(
        "blocking",
        "gecko.blocking()",
        "The whole block structure — blocks, nodes, edges, faces, sheets — and what looks wrong with it.",
        "user-guide/programs/#the-block-structure-written-up",
    ),
    h(
        "render",
        "gecko.render(path, { view, show, below, … })",
        "A PNG picture of the session, drawn without a browser: from a terminal, with `gecko run`.",
        "user-guide/programs/#pictures-without-a-browser",
    ),
    h(
        "help",
        "gecko.help([name])",
        "How a function is called and what it does, with the page of the guide; every function, without a name.",
        "user-guide/scripting/#help",
    ),
    // --- planes of symmetry
    h(
        "symmetry_planes",
        "gecko.symmetry_planes{ tolerance = 0.005 }",
        "The model's planes of symmetry, numbered: its mirrors, then the flat faces it could have been cut along.",
        "user-guide/symmetry/#finding-them",
    ),
    h(
        "show_planes",
        "gecko.show_planes{ 1, 3 }",
        "Show planes — numbers from `symmetry_planes`, or `{ point = ..., normal = ... }` — all of them when none are named.",
        "user-guide/symmetry/#showing-them",
    ),
    h(
        "hide_planes",
        "gecko.hide_planes()",
        "Stop showing the planes.",
        "user-guide/symmetry/#showing-them",
    ),
    h(
        "mirror",
        "gecko.mirror{ plane = 2, tolerance = 0.001, mesh = true }",
        "Put the image of every block across a plane, glued to it along the plane; the blocks have to be on one side of it.",
        "user-guide/symmetry/#mirroring-a-half",
    ),
    h(
        "symmetrize",
        "gecko.symmetrize{ plane = 2, mesh = true }",
        "Move the nodes so that the blocks are their own mirror image in a plane, segments and gradings with them.",
        "user-guide/symmetry/#making-a-blocking-symmetric",
    ),
    h(
        "symmetrize_mesh",
        "gecko.symmetrize_mesh{ plane = 2 }",
        "Make the mesh exactly symmetric about a plane the blocks are symmetric about.",
        "user-guide/symmetry/#the-mesh",
    ),
];

/// The entry for a name.
pub fn find(name: &str) -> Option<&'static Help> {
    HELP.iter().find(|h| h.name == name)
}

/// One function, as `gecko.help(name)` says it: the call, what it does,
/// where to read more.
pub fn one(h: &Help) -> String {
    format!("{}\n{}\n{DOCS}{}", h.call, h.what, h.page)
}

/// Every function, one line each.
pub fn all() -> String {
    let wide = HELP.iter().map(|h| h.name.len()).max().unwrap_or(0);
    let mut out: Vec<String> = HELP
        .iter()
        .map(|h| format!("{:wide$}  {}", h.name, first_sentence(h.what)))
        .collect();
    out.sort();
    out.push(format!(
        "\ngecko.help(\"name\") for one of them; the guide is at {DOCS}"
    ));
    out.join("\n")
}

/// What a name that is not one is answered with: the ones it could have
/// meant.
pub fn unknown(name: &str) -> String {
    let near: Vec<&str> = HELP
        .iter()
        .map(|h| h.name)
        .filter(|n| n.starts_with(name) || n.contains(name) || name.contains(n))
        .collect();
    if near.is_empty() {
        format!("there is no gecko.{name}: gecko.help() lists them all")
    } else {
        format!(
            "there is no gecko.{name}; did you mean {}?",
            near.join(", ")
        )
    }
}

fn first_sentence(what: &str) -> &str {
    match what.find(". ") {
        Some(at) => &what[..=at],
        None => what,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How mkdocs makes an anchor of a heading: lower case, the words
    /// joined by hyphens, everything but letters, digits, `-` and `_`
    /// dropped.
    fn slug(heading: &str) -> String {
        let kept: String = heading
            .trim()
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_')
            .collect();
        kept.split_whitespace().collect::<Vec<_>>().join("-")
    }

    #[test]
    fn every_entry_points_at_a_heading_of_the_guide() {
        let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
        let mut wrong = Vec::new();
        for h in HELP {
            let (page, anchor) = h.page.split_once("/#").expect("a page and an anchor");
            let text = std::fs::read_to_string(docs.join(format!("{page}.md")))
                .unwrap_or_else(|e| panic!("{}: {page}.md: {e}", h.name));
            let found = text
                .lines()
                .filter(|l| l.starts_with('#'))
                .any(|l| slug(l.trim_start_matches('#')) == anchor);
            if !found {
                wrong.push(format!("{} → {}", h.name, h.page));
            }
        }
        assert!(wrong.is_empty(), "no such heading:\n{}", wrong.join("\n"));
    }

    #[test]
    fn names_are_there_once_and_calls_name_them() {
        for (k, h) in HELP.iter().enumerate() {
            assert!(
                HELP[k + 1..].iter().all(|o| o.name != h.name),
                "{} twice",
                h.name
            );
            assert!(
                h.call.starts_with(&format!("gecko.{}", h.name)),
                "{}: {}",
                h.name,
                h.call
            );
        }
    }
}
