//! A surface blocked along its cross field, and the field shown.

use gecko_cmd::{Command, Session};

fn loaded(name: &str) -> Session {
    let path = format!(
        "{}/../gecko-geom/tests/data/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut s = Session::new().unwrap();
    s.apply(Command::LoadGeometry {
        msh: std::fs::read_to_string(path).unwrap(),
        name: name.to_string(),
    })
    .expect("a geometry");
    s
}

fn json(text: String) -> serde_json::Value {
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_disk_is_blocked_into_five_faces_on_what_they_lie_on() {
    let mut s = loaded("frame_disk.msh");
    let out = s
        .apply(Command::FrameFieldBlocking { surface: 1 })
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(out.message.contains("5 faces, 8 nodes"), "{}", out.message);
    assert!(
        out.message
            .contains("4 singularities of three and 0 of five"),
        "{}",
        out.message
    );
    assert!(s.script().contains("gecko.frame_field_blocking(1)"));

    // Every face on the surface; the nodes on the rim on its curves, the
    // four inside on the surface; the sides along the rim on curves.
    let faces = json(s.faces_json());
    let faces = faces.as_array().unwrap();
    assert_eq!(faces.len(), 5);
    let nodes = json(s.nodes_json());
    let on_surface = nodes
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["on"]["dim"] == 2)
        .count();
    let on_curves = nodes
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["on"]["dim"] == 1)
        .count();
    assert_eq!((on_surface, on_curves), (4, 4), "{nodes}");
    let edges = json(s.edges_json());
    let along = edges
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["on"]["dim"] == 1)
        .count();
    assert_eq!(along, 4, "{edges}");

    // Meshed as a sheet: five faces of sixteen quadrangles, on the disk.
    let meshed = s.apply(Command::Mesh { segments: 4 }).unwrap();
    assert!(
        meshed.message.contains("80 quadrangles"),
        "{}",
        meshed.message
    );
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{q}");

    // One step of undo takes it all away.
    s.apply(Command::Undo).unwrap();
    assert_eq!(json(s.faces_json()).as_array().unwrap().len(), 0);
}

#[test]
fn the_field_is_shown_and_hidden_and_not_scripted() {
    let mut s = loaded("frame_octant.msh");
    let out = s
        .apply(Command::ShowCrossField { surface: Some(1) })
        .unwrap();
    assert!(
        out.message.contains("1 singularity of three and 0 of five"),
        "{}",
        out.message
    );
    assert!(out.message.contains("3 quadrangles"), "{}", out.message);
    let shown = json(s.overlays_json());
    let field = shown["overlays"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["id"] == "cross-field-1")
        .expect("the field drawn")
        .clone();
    assert!(field["lines"].as_array().unwrap().len() > 100);
    // Its singularity, four triangles; its three lines, over the top.
    assert_eq!(field["triangles"].as_array().unwrap().len(), 4 * 9);
    assert!(!field["threads"].as_array().unwrap().is_empty());
    assert!(!s.script().contains("cross_field"));

    s.apply(Command::ShowCrossField { surface: None }).unwrap();
    let shown = json(s.overlays_json());
    assert!(shown["overlays"]
        .as_array()
        .unwrap()
        .iter()
        .all(|o| o["id"] != "cross-field-1"));
}

#[test]
fn what_cannot_be_done_is_said_and_nothing_changes() {
    let mut s = loaded("frame_square.msh");
    let e = s
        .apply(Command::FrameFieldBlocking { surface: 9 })
        .unwrap_err();
    assert!(e.to_string().contains("no surface is tagged 9"), "{e}");
    assert_eq!(json(s.faces_json()).as_array().unwrap().len(), 0);
    let mut empty = Session::new().unwrap();
    assert!(empty
        .apply(Command::FrameFieldBlocking { surface: 1 })
        .is_err());
}

#[test]
fn a_surface_next_to_one_blocked_already_shares_its_sides() {
    // An ell, and a square glued to its left side. The ell's line from
    // its inside corner ends half way up the side they share; the square,
    // blocked after it, has to cut itself there too, though its own field
    // has nothing to say there, and use the ell's nodes and edges.
    let mut s = loaded("frame_ell_square.msh");
    let ell = s
        .apply(Command::FrameFieldBlocking { surface: 1 })
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(ell.message.contains("3 faces, 8 nodes"), "{}", ell.message);
    let square = s
        .apply(Command::FrameFieldBlocking { surface: 2 })
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(square.message.contains("2 faces"), "{}", square.message);
    assert!(
        square
            .message
            .contains("2 of them shared with the blocks already next to it"),
        "{}",
        square.message
    );
    // Eight nodes of the ell's and three new ones, and one sheet of five
    // faces: 11 - 15 + 5 = 1. Laid apart, the two would have a seam of
    // two more edges, or of more nodes.
    assert_eq!(json(s.nodes_json()).as_array().unwrap().len(), 11);
    assert_eq!(json(s.edges_json()).as_array().unwrap().len(), 15);
    assert_eq!(json(s.faces_json()).as_array().unwrap().len(), 5);

    // Meshed, the two are one sheet, with no seam.
    let meshed = s.apply(Command::Mesh { segments: 4 }).unwrap();
    assert!(
        meshed.message.contains("80 quadrangles"),
        "{}",
        meshed.message
    );
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{q}");
}

#[test]
fn a_surface_that_cannot_match_the_blocks_next_to_it_cuts_them() {
    // The square first: one face, its side along the ell one edge. The
    // ell's line from its inside corner comes to the middle of that edge,
    // and the ell cannot be cut into quadrangles whose sides are it whole.
    // It is fitted by cutting: the square is cut in two where the line
    // comes, and the two are one sheet — as blocked the other way round.
    let mut s = loaded("frame_ell_square.msh");
    s.apply(Command::FrameFieldBlocking { surface: 2 })
        .unwrap_or_else(|e| panic!("{e}"));
    let out = s
        .apply(Command::FrameFieldBlocking { surface: 1 })
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        out.message
            .contains("fitted by cutting: 0 cuts across it, 1 cut into the blocks next to it"),
        "{}",
        out.message
    );
    assert_eq!(json(s.faces_json()).as_array().unwrap().len(), 5);
    let meshed = s.apply(Command::Mesh { segments: 4 }).unwrap();
    assert!(
        meshed.message.contains("80 quadrangles"),
        "{}",
        meshed.message
    );
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{q}");
}

#[test]
fn a_composite_surface_is_blocked_whole() {
    // The ell and the square merged into one surface, a bigger ell: blocked
    // as one, asked for by either piece. The curve between them is inside
    // it now, and the line from the inside corner runs across it, to the
    // far side; no node is on it.
    let mut s = loaded("frame_ell_square.msh");
    s.apply(Command::Merge {
        dim: 2,
        tags: vec![1, 2],
    })
    .unwrap();
    let out = s
        .apply(Command::FrameFieldBlocking { surface: 2 })
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(out.message.contains("3 faces, 8 nodes"), "{}", out.message);
    let faces = json(s.faces_json());
    let faces = faces.as_array().unwrap();
    assert_eq!(faces.len(), 3);
    let merged = &faces[0]["on"]["tag"];
    assert!(merged.as_i64().unwrap() < 0, "{merged}");
    assert!(faces.iter().all(|f| &f["on"]["tag"] == merged));
    let nodes = json(s.nodes_json());
    for n in nodes.as_array().unwrap() {
        assert!(
            n["pos"][0].as_f64().unwrap().abs() > 1e-6,
            "{n} on the seam"
        );
    }
    let meshed = s.apply(Command::Mesh { segments: 4 }).unwrap();
    assert!(
        meshed.message.contains("48 quadrangles"),
        "{}",
        meshed.message
    );
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{q}");
}

fn count(s: &Session) -> (usize, usize, usize) {
    (
        json(s.nodes_json()).as_array().unwrap().len(),
        json(s.edges_json()).as_array().unwrap().len(),
        json(s.faces_json()).as_array().unwrap().len(),
    )
}

#[test]
fn the_chord_of_quadrangles_through_a_lit_edge_is_taken_out() {
    // A square of one face, cut into two by two: no block anywhere. The
    // sheet through an edge is a chord of two quadrangles; taking it out
    // closes the two sides it was between onto each other.
    let mut s = loaded("frame_square.msh");
    s.apply(Command::FrameFieldBlocking { surface: 1 }).unwrap();
    // An edge whose two ends are both low along an axis: on that side.
    let on_side = |s: &Session, axis: usize| -> u32 {
        let nodes = json(s.nodes_json());
        let low: f64 = nodes
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["pos"][axis].as_f64().unwrap())
            .fold(f64::INFINITY, f64::min);
        let at = |id: &serde_json::Value| {
            nodes
                .as_array()
                .unwrap()
                .iter()
                .find(|n| &n["id"] == id)
                .unwrap()["pos"][axis]
                .as_f64()
                .unwrap()
        };
        let edges = json(s.edges_json());
        edges
            .as_array()
            .unwrap()
            .iter()
            .find(|e| {
                (at(&e["nodes"][0]) - low).abs() < 1e-9 && (at(&e["nodes"][1]) - low).abs() < 1e-9
            })
            .unwrap()["id"]
            .as_u64()
            .unwrap() as u32
    };
    for axis in [1, 0] {
        let edge = on_side(&s, axis);
        s.apply(Command::SplitSheet { edge, at: 0.5 }).unwrap();
    }
    assert_eq!(count(&s), (9, 12, 4));
    let edge = json(s.edges_json()).as_array().unwrap()[0]["id"]
        .as_u64()
        .unwrap() as u32;
    s.apply(Command::RemoveSheet { edge, close: true })
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(count(&s), (6, 7, 2));
    let meshed = s.apply(Command::Mesh { segments: 2 }).unwrap();
    assert!(
        meshed.message.contains("8 quadrangles"),
        "{}",
        meshed.message
    );
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{q}");

    // Left open, the two quadrangles go and nothing closes.
    s.apply(Command::Undo).unwrap();
    s.apply(Command::RemoveSheet { edge, close: false })
        .unwrap();
    assert_eq!(count(&s).2, 2);
}

#[test]
fn a_corner_sharper_than_45_degrees_holds_one_quadrangle() {
    // A right triangle, its corners 90°, 70° and 20°. The smoothest field
    // takes the 20° corner for a flat point of the boundary — its two
    // sides' crosses an eighth of a turn apart the short way — and has no
    // singularity: one region of three corners, refused. Turning the long
    // way round it, as round a right angle, it has one of three inside,
    // and three quadrangles, the sharp corner a corner of one of them.
    let mut s = loaded("frame_sharp.msh");
    let out = s
        .apply(Command::FrameFieldBlocking { surface: 1 })
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(out.message.contains("3 faces"), "{}", out.message);
    assert!(
        out.message.contains("1 singularity of three and 0 of five"),
        "{}",
        out.message
    );
    let meshed = s.apply(Command::Mesh { segments: 4 }).unwrap();
    assert!(
        meshed.message.contains("48 quadrangles"),
        "{}",
        meshed.message
    );
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{q}");
}

/// Surface 21 of an aircraft model, coarse: 422 triangles a thousand units
/// across, with a corner of 32°, one of 69° and one of 141°. Blocked, and
/// meshed, with no cell turned inside out.
fn blocks_into(name: &str, faces: &str) {
    blocks_surface(name, 21, faces, "2 singularities of three and 0 of five");
}

/// Blocks `surface` of `name` along its cross field into `faces`, with
/// `singular` singularities, and meshes it with no cell turned inside out.
fn blocks_surface(name: &str, surface: i32, faces: &str, singular: &str) {
    let mut s = loaded(name);
    let out = s
        .apply(Command::FrameFieldBlocking { surface })
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(out.message.contains(faces), "{name}: {}", out.message);
    assert!(out.message.contains(singular), "{name}: {}", out.message);
    s.apply(Command::Mesh { segments: 4 }).unwrap();
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{name}: {q}");
}

#[test]
fn a_line_into_a_singularity_joins_the_arm_it_travels_along() {
    // A triangle and a half out, the line from one singularity to the other
    // is nearer one arm's ray and travels along another. Taken by the
    // first, it left the second free, followed back out beside it: two
    // lines side by side, crossing, and regions of three and five corners.
    // The curves of the surfaces next to it come with it: their corners
    // send lines in.
    blocks_into("frame_prime21.msh", "13 faces");
}

#[test]
fn a_corner_the_field_takes_for_flat_is_no_corner_of_a_region() {
    // The surface alone. Its corner of 141° is within 45° of flat, so the
    // field turns nowhere there and sends no line out; counted a corner of
    // the region round it all the same, that region had five.
    blocks_into("frame_prime21_alone.msh", "4 faces");
}

/// The end of a hull, flat, its two tips rounded off: a lens 600 units
/// across. On the coarse triangles a tip turns 42° at its node, on the
/// fine ones 18°, and both times within 45° of flat; over a twentieth of
/// the surface round it, it turns as a corner of 85° and of 107°. Taken
/// for flat, the field had a singularity at each tip, and more on the
/// fine triangles: regions of three corners on the coarse ones, of twelve
/// on the fine. Each tip a corner, rounded off, both block alike.
#[test]
fn a_corner_rounded_off_is_a_corner_however_finely_it_is_cut() {
    for name in ["frame_hytrv1_coarse.msh", "frame_hytrv1_fine.msh"] {
        blocks_surface(name, 1, "7 faces", "2 singularities of three and 0 of five");
    }
}

/// The nose of the hull: a dome on an ellipse 80 units by 40, its boundary
/// smooth, so the field has four singularities of three. On 76 triangles
/// it found three, and the regions round them did not close; on those
/// cut in four it finds the four, as on the finer triangles of the model.
#[test]
fn a_field_short_of_the_singularities_its_corners_call_for_is_worked_out_finer() {
    for name in ["frame_hytrv3_coarse.msh", "frame_hytrv3_fine.msh"] {
        blocks_surface(
            name,
            3,
            "10 faces",
            "4 singularities of three and 0 of five",
        );
    }
}

/// Blocks the surfaces of `s` in turn, each expected to go through.
fn block_all(s: &mut Session, surfaces: &[i32]) -> Vec<String> {
    surfaces
        .iter()
        .map(|&surface| {
            s.apply(Command::FrameFieldBlocking { surface })
                .unwrap_or_else(|e| panic!("surface {surface}: {e}"))
                .message
        })
        .collect()
}

/// A double ellipsoid, eight surfaces closed round. Its ends and sides
/// blocked first — 3, 1, 5 and 8 — the fields of the strips between them,
/// 2 and 7, cannot be fitted to the points those left on their curves:
/// two lines in from one side and one from the other cross on the way.
/// Each strip is blocked as if alone, one quadrangle, and the two are cut
/// to fit: the strip across at each of their points, theirs through their
/// faces at each of its. Every curve two blocked surfaces share is then
/// one row of edges, each the side of a face of each.
#[test]
fn a_surface_its_field_cannot_fit_is_fitted_by_cutting() {
    let mut s = loaded("frame_double_ellipsoid.msh");
    let said = block_all(&mut s, &[3, 1, 5, 8, 2, 7]);
    for (surface, message) in [(2, &said[4]), (7, &said[5])] {
        assert!(
            message.contains("fitted by cutting"),
            "surface {surface}: {message}"
        );
    }
    // The faces each edge is a side of.
    let mut held: std::collections::HashMap<gecko_core::CellId, usize> =
        std::collections::HashMap::new();
    for (_, edges) in s.blocking().faces() {
        for e in edges {
            *held.entry(e).or_default() += 1;
        }
    }
    assert!(held.values().all(|&n| n <= 2), "an edge with three faces");
    // The curves both of whose surfaces are blocked.
    let between = [1, 3, 4, 5, 7, 8, 9, 15];
    let mut shared = 0;
    for (edge, _, _, on) in s.blocking().edges() {
        if let Some(on) = on.filter(|o| o.dim == gecko_geom::CURVE && between.contains(&o.tag)) {
            assert_eq!(held.get(&edge), Some(&2), "an edge on curve {}", on.tag);
            shared += 1;
        }
    }
    assert!(shared > 0);
    s.apply(Command::Mesh { segments: 4 }).unwrap();
}

/// How thin each face of the blocking on a surface is: its narrower width,
/// between the middles of two opposite sides, over its wider.
fn thinnest_on(s: &Session, surface: i32) -> f64 {
    let b = s.blocking();
    let at: std::collections::HashMap<_, _> = b.nodes().collect();
    let mid = |p: [f64; 3], q: [f64; 3]| [0, 1, 2].map(|i| (p[i] + q[i]) / 2.0);
    let apart =
        |p: [f64; 3], q: [f64; 3]| (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>().sqrt();
    b.faces()
        .filter(|(f, _)| b.face_class(*f).is_some_and(|o| o.tag == surface))
        .map(|(f, _)| {
            let p = b.face_cells(f).unwrap().0.map(|n| at[&n]);
            let u = apart(mid(p[0], p[3]), mid(p[1], p[2]));
            let v = apart(mid(p[0], p[1]), mid(p[3], p[2]));
            u.min(v) / u.max(v)
        })
        .fold(1.0, f64::min)
}

/// Fitting by cutting bends the strip's layout onto the points already
/// on its curves, however far, and cuts the blocks next to it only where
/// it has more points than they do, through the middle of a row: they gain
/// few faces, and none thinner than they had. Cutting them where the
/// layout's points were made slivers of one in twenty and more.
#[test]
fn fitting_by_cutting_spares_the_blocks_next_to_it() {
    let mut s = loaded("frame_double_ellipsoid.msh");
    block_all(&mut s, &[3, 1, 5, 8]);
    let (faces, thinnest) = (s.blocking().faces().count(), thinnest_on(&s, 8));
    let said = block_all(&mut s, &[2, 7]);
    for message in &said {
        // '..., N cut(s) into the blocks next to it'
        let into: usize = message
            .split(" cut")
            .collect::<Vec<_>>()
            .iter()
            .rev()
            .nth(1)
            .and_then(|m| m.rsplit(' ').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(usize::MAX);
        assert!(into <= 2, "{message}");
    }
    assert!(s.blocking().faces().count() <= faces + 30);
    assert!(thinnest_on(&s, 8) >= thinnest * 0.99);
    for surface in [2, 7] {
        assert!(thinnest_on(&s, surface) > 1.0 / 8.0, "surface {surface}");
    }
}

/// The last surface of the double ellipsoid closes it, and every cut across
/// it runs round the body and back into it somewhere else: refused, saying
/// why both ways failed, and the blocks next to it left as they were.
#[test]
fn a_surface_cutting_cannot_fit_leaves_its_neighbours_as_they_were() {
    let mut s = loaded("frame_double_ellipsoid.msh");
    block_all(&mut s, &[3, 1, 5, 8, 2, 7, 4]);
    let before = (s.blocking().faces().count(), s.blocking().edges().count());
    let e = s
        .apply(Command::FrameFieldBlocking { surface: 6 })
        .unwrap_err()
        .to_string();
    assert!(e.contains("by cutting failed too"), "{e}");
    assert_eq!(
        (s.blocking().faces().count(), s.blocking().edges().count()),
        before
    );
}

#[test]
fn the_medial_axis_is_shown_and_hidden_and_not_in_the_script() {
    let mut s = loaded("frame_ell.msh");
    let before = s.script();
    let show = |surface| Command::ShowMedialAxis {
        surface,
        tolerance: None,
        size: None,
        quads: None,
    };
    let out = s.apply(show(Some(1))).unwrap();
    assert!(
        out.message.contains("7 branches, 5 ends and 3 branchings"),
        "{}",
        out.message
    );
    let drawn = |s: &Session| {
        json(s.overlays_json())["overlays"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["id"] == "medial-axis-1")
            .cloned()
    };
    let axis = drawn(&s).expect("the axis drawn");
    assert!(!axis["threads"].as_array().unwrap().is_empty());
    assert!(!axis["lines"].as_array().unwrap().is_empty());
    assert_eq!(s.script(), before);

    // The quadrangles it gives, instead of the sides of its pieces.
    let out = s
        .apply(Command::ShowMedialAxis {
            surface: Some(1),
            tolerance: None,
            size: None,
            quads: Some(0.2),
        })
        .unwrap();
    assert!(out.message.contains(" quadrangles with sides about "));
    assert_eq!(json(s.faces_json()).as_array().unwrap().len(), 0);
    assert_eq!(s.script(), before);

    // Over the cross field, not instead of it.
    s.apply(Command::ShowCrossField { surface: Some(1) })
        .unwrap();
    assert!(drawn(&s).is_some());
    s.apply(show(None)).unwrap();
    assert!(drawn(&s).is_none());
    let e = s.apply(show(Some(9))).unwrap_err();
    assert!(e.to_string().contains("no surface is tagged 9"), "{e}");
}

#[test]
fn a_planar_surface_is_blocked_along_its_medial_axis_and_meshed() {
    let mut s = loaded("frame_ring.msh");
    let block = |size| Command::MedialAxisBlocking {
        surface: 1,
        size,
        tolerance: None,
    };
    let out = s.apply(block(None)).unwrap_or_else(|e| panic!("{e}"));
    assert!(out.message.contains("medial axis"), "{}", out.message);
    assert!(s.script().contains("gecko.medial_axis_blocking(1)"));
    let faces = json(s.faces_json()).as_array().unwrap().len();
    s.apply(Command::Mesh { segments: 5 }).unwrap();
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{q}");

    // Not over blocks that are there.
    let e = s.apply(block(None)).unwrap_err();
    assert!(e.to_string().contains("has blocks on it already"), "{e}");
    assert_eq!(json(s.faces_json()).as_array().unwrap().len(), faces);

    s.apply(Command::Undo).unwrap();
    assert_eq!(json(s.faces_json()).as_array().unwrap().len(), 0);
    s.apply(block(Some(0.25))).unwrap();
    assert!(s
        .script()
        .contains("gecko.medial_axis_blocking(1, { size = 0.25 })"));

    let mut bent = loaded("frame_octant.msh");
    let e = bent.apply(block(None)).unwrap_err();
    assert!(e.to_string().contains("not planar"), "{e}");
}

/// A circle in few sides is meshed on the smooth curve they stand for, and
/// what is between the two on the plane of the surface: put back on the
/// sides, it would be behind the boundary.
#[test]
fn a_fine_mesh_of_a_coarse_planar_surface_is_not_folded() {
    for name in ["medial_disk16.msh", "frame_ring.msh", "frame_disk.msh"] {
        let mut s = loaded(name);
        s.apply(Command::MedialAxisBlocking {
            surface: 1,
            size: None,
            tolerance: None,
        })
        .unwrap();
        for segments in [4, 10, 40] {
            s.apply(Command::Mesh { segments }).unwrap();
            let q = json(s.quality_json_named("scaled_jacobian,quads"));
            assert_eq!(q["inverted"], 0, "{name} in {segments}: {q}");
        }
    }
}

/// Two planar surfaces side by side, blocked along their medial axes at
/// once: node to node where they meet, with no cut.
#[test]
fn planar_surfaces_are_blocked_together() {
    let all = |surfaces: &[i32]| Command::MedialAxisBlockings {
        surfaces: surfaces.to_vec(),
        size: None,
        tolerance: None,
    };
    let n = |list: String| json(list).as_array().unwrap().len() as i64;
    let one_sheet = |s: &Session, what: &str| {
        let (nodes, edges, faces) = (n(s.nodes_json()), n(s.edges_json()), n(s.faces_json()));
        assert_eq!(nodes - edges + faces, 1, "{what}");
    };
    let mut s = loaded("frame_ell_square.msh");
    let out = s.apply(all(&[])).unwrap();
    assert!(
        out.message.contains("2 surfaces blocked together"),
        "{}",
        out.message
    );
    assert!(
        s.script().contains("gecko.medial_axis_blocking()"),
        "{}",
        s.script()
    );
    one_sheet(&s, &out.message);
    s.apply(Command::Mesh { segments: 5 }).unwrap();
    let q = json(s.quality_json_named("scaled_jacobian,quads"));
    assert_eq!(q["inverted"], 0, "{q}");

    // Nothing is left to do, and one blocked is not done again.
    let e = s.apply(all(&[])).unwrap_err();
    assert!(e.to_string().contains("no planar surface"), "{e}");
    let e = s.apply(all(&[1, 2])).unwrap_err();
    assert!(e.to_string().contains("has blocks on it already"), "{e}");
    while n(s.faces_json()) > 0 {
        s.apply(Command::Undo).unwrap();
    }

    // One with blocks next to it already is fitted to them.
    s.apply(all(&[1])).unwrap();
    assert!(s.script().contains("gecko.medial_axis_blocking({1})"));
    let out = s.apply(all(&[])).unwrap();
    assert!(
        out.message.contains("1 more fitted to the blocks"),
        "{}",
        out.message
    );
    one_sheet(&s, &out.message);

    let mut bent = loaded("frame_octant.msh");
    let e = bent.apply(all(&[1])).unwrap_err();
    assert!(e.to_string().contains("not planar"), "{e}");
}

/// Two planar surfaces side by side, blocked along their medial axes one
/// after the other, whichever is first: node to node where they meet.
#[test]
fn a_planar_surface_is_fitted_to_the_blocks_next_to_it() {
    for (first, then) in [(1, 2), (2, 1)] {
        // Coarse next to fine, and fine next to coarse.
        for size in [None, Some(0.3)] {
            let mut s = loaded("frame_ell_square.msh");
            let block = |surface, size| Command::MedialAxisBlocking {
                surface,
                size,
                tolerance: None,
            };
            s.apply(block(first, size)).unwrap();
            let out = s.apply(block(then, None)).unwrap();
            let what = format!("{first} then {then}, {size:?}: {}", out.message);
            assert!(out.message.contains("shared with the blocks"), "{what}");
            s.apply(Command::Mesh { segments: 5 }).unwrap();
            let q = json(s.quality_json_named("scaled_jacobian,quads"));
            assert_eq!(q["inverted"], 0, "{what}: {q}");

            // One sheet with no hole in it: a seam between the two, where
            // they did not share a node or an edge, would be one.
            let n = |list: String| json(list).as_array().unwrap().len() as i64;
            let (nodes, edges, faces) = (n(s.nodes_json()), n(s.edges_json()), n(s.faces_json()));
            assert_eq!(nodes - edges + faces, 1, "{what}");
        }
    }
}
