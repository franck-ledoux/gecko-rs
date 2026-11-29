//! Curved blocks, edges first: the blocking's degree, and every edge a NURBS
//! curve that follows what it is classified on.

use gecko_cmd::{Command, Session};
use serde_json::{json, Value};

fn fixture(path: &str) -> String {
    let at = format!("{}/../{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{at}: {e}"))
}

fn apply(s: &mut Session, command: Value) -> Value {
    let reply: Value = serde_json::from_str(&s.apply_json(&command.to_string())).unwrap();
    assert_eq!(reply["ok"], true, "{command}: {reply}");
    reply
}

fn norm(p: [f64; 3]) -> f64 {
    (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
}

fn point(v: &Value) -> [f64; 3] {
    [0, 1, 2].map(|k| v[k].as_f64().unwrap())
}

/// The cylinder of radius 1 and height 2, boxed, and the box's four corners
/// at each end put on that end's rim: the blocking of `exact.lua`.
fn rimmed(gcad: bool) -> Session {
    let mut s = Session::new().unwrap();
    if gcad {
        apply(
            &mut s,
            json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/cylinder.gcad"), "name": "cylinder.gcad" }),
        );
    } else {
        apply(
            &mut s,
            json!({ "op": "load_geometry", "msh": fixture("gecko-lua/tests/fixtures/cylinder.msh"), "name": "cylinder.msh" }),
        );
    }
    apply(&mut s, json!({ "op": "box_geometry", "margin": 0.0 }));
    for z in [0.0, 2.0] {
        let closest: Value =
            serde_json::from_str(&s.closest_json(&json!({ "point": [1.0, 0.0, z] }).to_string()))
                .unwrap();
        let rim = closest["curve"]["tag"].as_i64().unwrap();
        let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
        let four: Vec<u64> = nodes
            .iter()
            .filter(|n| (n["pos"][2].as_f64().unwrap() - z).abs() < 0.5)
            .map(|n| n["id"].as_u64().unwrap())
            .collect();
        apply(
            &mut s,
            json!({ "op": "classify_node", "nodes": four, "on": { "dim": 1, "tag": rim } }),
        );
    }
    s
}

/// The edges' curves as the page is given them.
fn curves(s: &Session) -> Vec<Value> {
    let v: Value = serde_json::from_str(&s.edge_curves_json()).unwrap();
    v["edges"].as_array().cloned().unwrap_or_default()
}

/// The edges on a curve, by name.
fn on_curves(s: &Session) -> Vec<u64> {
    let edges: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    edges
        .iter()
        .filter(|e| e["on"]["dim"] == 1)
        .map(|e| e["id"].as_u64().unwrap())
        .collect()
}

/// How far the farthest drawn point of the rim edges is from the unit circle.
fn rim_error(s: &Session) -> f64 {
    let rims = on_curves(s);
    assert_eq!(rims.len(), 8, "four edges round each rim");
    curves(s)
        .iter()
        .filter(|c| rims.contains(&c["edge"].as_u64().unwrap()))
        .flat_map(|c| c["points"].as_array().unwrap().clone())
        .map(|p| {
            let p = point(&p);
            ((p[0] * p[0] + p[1] * p[1]).sqrt() - 1.0).abs()
        })
        .fold(0.0, f64::max)
}

#[test]
fn the_degree_is_one_to_eight_and_undone_like_anything_else() {
    let mut s = Session::new().unwrap();
    assert_eq!(s.degree(), 1);
    assert_eq!(
        s.edge_curves_json(),
        "null",
        "straight edges have no curves to draw"
    );
    for bad in [0, 9] {
        let reply = s.apply_json(&json!({ "op": "set_degree", "degree": bad }).to_string());
        assert!(reply.contains("1 to 8"), "{reply}");
    }
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    assert_eq!(s.degree(), 3);
    let stats: Value = serde_json::from_str(&s.stats_json()).unwrap();
    assert_eq!(stats["degree"], 3);
    assert!(s.script().contains("gecko.set_degree(3)"), "{}", s.script());
    s.apply(Command::Undo).unwrap();
    assert_eq!(s.degree(), 1, "the undo put the old degree back");
}

#[test]
fn an_edge_on_nothing_is_its_chord_at_any_degree() {
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "create_cube", "origin": [0.0, 0.0, 0.0], "size": 1.0 }),
    );
    apply(&mut s, json!({ "op": "set_degree", "degree": 4 }));
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    let at = |id: &Value| point(&nodes.iter().find(|n| n["id"] == *id).unwrap()["pos"]);
    let edges: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    let ends: std::collections::BTreeMap<u64, ([f64; 3], [f64; 3])> = edges
        .iter()
        .map(|e| {
            (
                e["id"].as_u64().unwrap(),
                (at(&e["nodes"][0]), at(&e["nodes"][1])),
            )
        })
        .collect();
    for c in curves(&s) {
        let (a, b) = ends[&c["edge"].as_u64().unwrap()];
        assert_eq!(c["degree"], 4);
        for (i, p) in c["points"].as_array().unwrap().iter().enumerate() {
            let t = i as f64 / (gecko_cmd::curved::SAMPLES - 1) as f64;
            let want = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
            let p = point(p);
            assert!(norm([p[0] - want[0], p[1] - want[1], p[2] - want[2]]) < 1e-12);
        }
    }
}

#[test]
fn an_edge_on_an_exact_circle_is_the_circle_itself() {
    let mut s = rimmed(true);
    for degree in [2, 3, 5, 8] {
        apply(&mut s, json!({ "op": "set_degree", "degree": degree }));
        let e = rim_error(&s);
        assert!(
            e < 1e-12,
            "degree {degree}: a rim edge {e:e} off the circle"
        );
        // And the right piece of it: the short arc between the edge's
        // ends, its middle where the chord's middle points — not the rest
        // of the circle the other way round, which is on it too.
        let rims = on_curves(&s);
        for c in curves(&s)
            .iter()
            .filter(|c| rims.contains(&c["edge"].as_u64().unwrap()))
        {
            let pts = c["points"].as_array().unwrap();
            let (a, b) = (point(&pts[0]), point(&pts[pts.len() - 1]));
            let m = point(&pts[pts.len() / 2]);
            let chord = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let toward = chord[0] * m[0] + chord[1] * m[1];
            assert!(
                toward > 0.0,
                "degree {degree}: edge {} the long way round",
                c["edge"]
            );
        }
    }
}

#[test]
fn an_edge_on_a_faceted_circle_closes_in_on_it_as_the_degree_rises() {
    let mut s = rimmed(false);
    let mut errors = Vec::new();
    for degree in 2..=5 {
        apply(&mut s, json!({ "op": "set_degree", "degree": degree }));
        errors.push(rim_error(&s));
    }
    // Fitted, not exact: but nearer the circle at 5 than at 2, and near.
    assert!(errors[3] < errors[0], "{errors:?}");
    assert!(errors[3] < 1e-3, "{errors:?}");
}

#[test]
fn an_edge_on_a_sphere_follows_a_great_circle() {
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/sphere.gcad"), "name": "sphere.gcad" }),
    );
    apply(&mut s, json!({ "op": "box_geometry", "margin": 0.0 }));
    // The box's eight corners onto the sphere: its twelve edges then run
    // between two of its points, on it.
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    let all: Vec<u64> = nodes.iter().map(|n| n["id"].as_u64().unwrap()).collect();
    apply(
        &mut s,
        json!({ "op": "classify_node", "nodes": all, "on": { "dim": 2, "tag": 1 } }),
    );
    let edges: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    let on_sphere: Vec<u64> = edges
        .iter()
        .filter(|e| e["on"]["dim"] == 2)
        .map(|e| e["id"].as_u64().unwrap())
        .collect();
    assert!(!on_sphere.is_empty(), "some edges on the sphere");
    let mut last = f64::INFINITY;
    for degree in [2, 4, 6] {
        apply(&mut s, json!({ "op": "set_degree", "degree": degree }));
        let worst = curves(&s)
            .iter()
            .filter(|c| on_sphere.contains(&c["edge"].as_u64().unwrap()))
            .flat_map(|c| c["points"].as_array().unwrap().clone())
            .map(|p| (norm(point(&p)) - 1.5).abs())
            .fold(0.0, f64::max);
        assert!(worst < last, "degree {degree}: {worst:e} after {last:e}");
        last = worst;
    }
    assert!(last < 1e-4, "degree 6 within {last:e} of the sphere");
}

#[test]
fn every_edge_of_a_sheet_has_the_same_knots() {
    let mut s = rimmed(true);
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let knots: std::collections::BTreeMap<u64, Vec<f64>> = curves(&s)
        .iter()
        .map(|c| {
            let k = c["knots"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            (c["edge"].as_u64().unwrap(), k)
        })
        .collect();
    let edges: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    for e in &edges {
        let name = e["id"].as_u64().unwrap();
        let sheet: Value = serde_json::from_str(&s.sheet_json(name as u32)).unwrap();
        for other in sheet["edges"].as_array().unwrap() {
            let o = other["id"].as_u64().unwrap();
            assert_eq!(knots[&name], knots[&o], "edges {name} and {o} of one sheet");
        }
    }
    // And a rim edge, an exact piece of a circle, does have knots inside.
    let rim = on_curves(&s)[0];
    assert!(knots[&rim].len() > 8, "{:?}", knots[&rim]);
}

#[test]
fn a_curved_edge_spaces_its_mesh_points_evenly_along_its_length() {
    // At degree 1 the points are the chord's, projected onto the rim: a
    // quarter of the circle seen from inside, they bunch towards the
    // middle. Curved, they go where the arc length says.
    let spread = |degree: u32| {
        let mut s = rimmed(true);
        apply(&mut s, json!({ "op": "set_degree", "degree": degree }));
        apply(&mut s, json!({ "op": "mesh", "segments": 8 }));
        let vtk = s.mesh_vtk().unwrap();
        let points: Vec<[f64; 3]> = vtk
            .split("POINTS ")
            .nth(1)
            .unwrap()
            .lines()
            .skip(1)
            .take_while(|l| !l.starts_with("CELLS"))
            .flat_map(|l| {
                let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
                v.chunks(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>()
            })
            .collect();
        // The points of the bottom rim, by angle round the axis.
        let mut angles: Vec<f64> = points
            .iter()
            .filter(|p| {
                p[2].abs() < 1e-9 && ((p[0] * p[0] + p[1] * p[1]).sqrt() - 1.0).abs() < 1e-9
            })
            .map(|p| p[1].atan2(p[0]))
            .collect();
        angles.sort_by(f64::total_cmp);
        // Edge by edge, between the block's corners on the rim: each edge
        // spans its own angle — the box was fitted to triangles, and its
        // corners land a hair off 45° — and is even within itself.
        let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
        let mut corners: Vec<f64> = nodes
            .iter()
            .map(|n| point(&n["pos"]))
            .filter(|p| p[2].abs() < 1e-9)
            .map(|p| p[1].atan2(p[0]))
            .collect();
        corners.sort_by(f64::total_cmp);
        let mut worst = 1.0f64;
        for w in corners.windows(2) {
            let run: Vec<f64> = angles
                .iter()
                .copied()
                .filter(|a| *a >= w[0] - 1e-12 && *a <= w[1] + 1e-12)
                .collect();
            let gaps: Vec<f64> = run.windows(2).map(|g| g[1] - g[0]).collect();
            let (lo, hi) = gaps
                .iter()
                .fold((f64::INFINITY, 0.0f64), |(a, b), g| (a.min(*g), b.max(*g)));
            worst = worst.max(hi / lo);
        }
        worst
    };
    let (straight, curved) = (spread(1), spread(3));
    // Even to the arc-length table's resolution: 256 steps along each edge.
    assert!(
        curved < 1.0 + 1e-4,
        "curved: the widest gap {curved} times the narrowest"
    );
    assert!(straight > 1.2, "straight: {straight}");
}

// --- faces --------------------------------------------------------------------

fn patches(s: &Session) -> Vec<Value> {
    let v: Value = serde_json::from_str(&s.face_patches_json()).unwrap();
    v["faces"].as_array().cloned().unwrap_or_default()
}

fn points(v: &Value) -> Vec<[f64; 3]> {
    v.as_array().unwrap().iter().map(point).collect()
}

#[test]
fn a_face_is_the_coons_patch_of_its_edges_and_passes_through_them() {
    let mut s = rimmed(true);
    assert_eq!(s.face_patches_json(), "null", "at degree 1, no patches");
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let edges = curves(&s);
    let faces = patches(&s);
    assert_eq!(faces.len(), 6, "a patch for every face of the box");
    // Each patch's boundary, sampled, lies on the curves of its four edges.
    let n = gecko_cmd::curved::FACE_SAMPLES;
    for f in &faces {
        let grid = points(&f["points"]);
        let boundary: Vec<[f64; 3]> = (0..n)
            .flat_map(|i| {
                [
                    grid[i * n],
                    grid[i * n + n - 1],
                    grid[i],
                    grid[(n - 1) * n + i],
                ]
            })
            .collect();
        for p in boundary {
            let near = edges
                .iter()
                .flat_map(|c| points(&c["points"]))
                .map(|q| norm([p[0] - q[0], p[1] - q[1], p[2] - q[2]]))
                .fold(f64::INFINITY, f64::min);
            // Within the spacing of the edges' samples: on their curves.
            assert!(
                near < 0.15,
                "face {}: a boundary point {near} from every edge",
                f["face"]
            );
        }
    }
}

#[test]
fn a_face_on_the_cylinder_is_on_the_cylinder() {
    // Two arcs and two straight sides: their Coons patch is the cylinder
    // between them, exactly, before any fitting.
    let mut s = rimmed(true);
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let faces: Vec<Value> = serde_json::from_str(&s.faces_json()).unwrap();
    let side: Vec<u64> = faces
        .iter()
        .filter(|f| f["on"]["dim"] == 2 && (f["center"][2].as_f64().unwrap() - 1.0).abs() < 0.5)
        .map(|f| f["id"].as_u64().unwrap())
        .collect();
    assert_eq!(side.len(), 4, "four faces round the side");
    for f in patches(&s)
        .iter()
        .filter(|f| side.contains(&f["face"].as_u64().unwrap()))
    {
        for p in points(&f["points"]) {
            let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
            assert!(
                (r - 1.0).abs() < 1e-9,
                "face {}: {p:?} at radius {r}",
                f["face"]
            );
        }
    }
}

#[test]
fn a_face_on_a_sphere_closes_in_on_it_as_the_degree_rises() {
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/sphere.gcad"), "name": "sphere.gcad" }),
    );
    apply(&mut s, json!({ "op": "box_geometry", "margin": 0.0 }));
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    let all: Vec<u64> = nodes.iter().map(|n| n["id"].as_u64().unwrap()).collect();
    apply(
        &mut s,
        json!({ "op": "classify_node", "nodes": all, "on": { "dim": 2, "tag": 1 } }),
    );
    let mut errors = Vec::new();
    for degree in [2, 4, 6] {
        apply(&mut s, json!({ "op": "set_degree", "degree": degree }));
        let worst = patches(&s)
            .iter()
            .flat_map(|f| points(&f["points"]))
            .map(|p| (norm(p) - 1.5).abs())
            .fold(0.0, f64::max);
        errors.push(worst);
    }
    assert!(errors[2] < errors[0] / 10.0, "{errors:?}");
    assert!(errors[2] < 1e-3, "{errors:?}");
}

// --- blocks ---------------------------------------------------------------------

#[test]
fn a_blocks_volume_has_its_faces_patches_for_faces() {
    use gecko_cmd::curved::{block_volumes, edge_curves, face_patches};
    let mut s = rimmed(true);
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let blocking = s.blocking();
    let model = s
        .geometry()
        .map(|g| gecko_geom::Model::new(g, s.composites()));
    let none = gecko_cmd::shaped::Shapes::default();
    let edges = edge_curves(blocking, model.as_ref(), 3, &none);
    let patches = face_patches(blocking, model.as_ref(), 3, &edges, &none);
    let volumes = block_volumes(blocking, &patches, &none, 3);
    assert_eq!(volumes.len(), 1);
    let v = volumes.values().next().unwrap();
    // Every face of the volume is one of the patches: its control points
    // the same, in some order, to rounding — the transfinite blend gives
    // them back from sums that cancel, not untouched.
    for (d, end) in [
        (0, false),
        (0, true),
        (1, false),
        (1, true),
        (2, false),
        (2, true),
    ] {
        let mine: Vec<[f64; 3]> = v.face(d, end).points().iter().flatten().copied().collect();
        let found = patches.values().any(|p| {
            let theirs: Vec<[f64; 3]> = p.surface.points().iter().flatten().copied().collect();
            theirs.len() == mine.len()
                && mine.iter().all(|a| {
                    theirs
                        .iter()
                        .any(|b| norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]]) < 1e-12)
                })
        });
        assert!(
            found,
            "face ({d}, {end}) of the volume is none of the patches"
        );
    }
}

#[test]
fn glued_cubes_share_their_face_between_their_two_volumes() {
    use gecko_cmd::curved::{block_volumes, edge_curves, face_patches};
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "create_cube", "origin": [0.0, 0.0, 0.0], "size": 1.0 }),
    );
    apply(
        &mut s,
        json!({ "op": "create_cube", "origin": [1.0, 0.0, 0.0], "size": 1.0 }),
    );
    let faces: Vec<Value> = serde_json::from_str(&s.faces_json()).unwrap();
    let pair: Vec<u64> = faces
        .iter()
        .filter(|f| (f["center"][0].as_f64().unwrap() - 1.0).abs() < 1e-9)
        .map(|f| f["id"].as_u64().unwrap())
        .collect();
    apply(
        &mut s,
        json!({ "op": "glue_faces", "first": pair[0], "second": pair[1] }),
    );
    apply(&mut s, json!({ "op": "set_degree", "degree": 2 }));
    let blocking = s.blocking();
    let none = gecko_cmd::shaped::Shapes::default();
    let edges = edge_curves(blocking, None, 2, &none);
    let patches = face_patches(blocking, None, 2, &edges, &none);
    let volumes = block_volumes(blocking, &patches, &none, 2);
    assert_eq!(volumes.len(), 2);
    let at_one = |v: &gecko_geom::nurbs::Volume| -> Vec<[u64; 3]> {
        let f = (0..3)
            .flat_map(|d| [(d, false), (d, true)])
            .map(|(d, e)| v.face(d, e))
            .find(|f| {
                f.points()
                    .iter()
                    .flatten()
                    .all(|p| (p[0] - 1.0).abs() < 1e-12)
            })
            .expect("a face at x = 1");
        let mut pts: Vec<[u64; 3]> = f
            .points()
            .iter()
            .flatten()
            .map(|p| p.map(f64::to_bits))
            .collect();
        pts.sort();
        pts
    };
    let vs: Vec<_> = volumes.values().collect();
    assert_eq!(
        at_one(vs[0]),
        at_one(vs[1]),
        "the two volumes' faces at x = 1, bit for bit"
    );
}

#[test]
fn a_block_with_its_corners_on_a_smooth_rim_is_flat_there_and_said_so() {
    // Its four corners on each rim, two of its side faces meet at each of
    // them at a straight angle — the circle is smooth there — and the block
    // is flat along those edges: a Jacobian of nought, as the check says.
    let mut s = rimmed(true);
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let q: Value = serde_json::from_str(&s.curved_quality_json()).unwrap();
    assert_eq!(q["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(q["inverted"], 0, "flat is not folded: {q}");
    assert!(q["min_scaled"].as_f64().unwrap().abs() < 1e-9, "{q}");
}

#[test]
fn a_block_with_one_face_on_the_cylinder_is_sound_and_a_cube_in_a_sphere_is_not() {
    // A block inside the cylinder, its face at x = 1 put on it: curved
    // there, sound everywhere.
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/cylinder.gcad"), "name": "cylinder.gcad" }),
    );
    apply(
        &mut s,
        json!({ "op": "create_cube", "origin": [0.3, -0.35, 0.5], "size": 0.7 }),
    );
    let closest: Value =
        serde_json::from_str(&s.closest_json(&json!({ "point": [2.0, 0.0, 1.0] }).to_string()))
            .unwrap();
    let side = closest["surface"]["tag"].as_i64().unwrap();
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    let outer: Vec<u64> = nodes
        .iter()
        .filter(|n| (n["pos"][0].as_f64().unwrap() - 1.0).abs() < 1e-9)
        .map(|n| n["id"].as_u64().unwrap())
        .collect();
    assert_eq!(outer.len(), 4);
    apply(
        &mut s,
        json!({ "op": "classify_node", "nodes": outer, "on": { "dim": 2, "tag": side } }),
    );
    apply(&mut s, json!({ "op": "set_degree", "degree": 4 }));
    let q: Value = serde_json::from_str(&s.curved_quality_json()).unwrap();
    assert_eq!(q["inverted"], 0, "{q}");
    assert!(q["min_scaled"].as_f64().unwrap() > 0.5, "{q}");
    // Whereas one block with all six faces on a sphere is flat at its
    // corners — three great circles meet there in the sphere's tangent
    // plane — and folds beside them: what an O-grid is for, and what the
    // check has to say.
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/sphere.gcad"), "name": "sphere.gcad" }),
    );
    apply(&mut s, json!({ "op": "box_geometry", "margin": 0.0 }));
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    let all: Vec<u64> = nodes.iter().map(|n| n["id"].as_u64().unwrap()).collect();
    apply(
        &mut s,
        json!({ "op": "classify_node", "nodes": all, "on": { "dim": 2, "tag": 1 } }),
    );
    apply(&mut s, json!({ "op": "set_degree", "degree": 4 }));
    let q: Value = serde_json::from_str(&s.curved_quality_json()).unwrap();
    assert_eq!(q["inverted"], 1, "{q}");
}

#[test]
fn the_lagrange_points_are_where_vtk_wants_them() {
    use gecko_cmd::curved::lagrange_index;
    // Order 1: the eight corners, VTK's hexahedron.
    let corners = [
        (0, 0, 0),
        (1, 0, 0),
        (1, 1, 0),
        (0, 1, 0),
        (0, 0, 1),
        (1, 0, 1),
        (1, 1, 1),
        (0, 1, 1),
    ];
    for (n, (i, j, k)) in corners.iter().enumerate() {
        assert_eq!(lagrange_index(*i, *j, *k, 1), n);
    }
    // Order 2: corners, then the twelve edges' middles in VTK's order —
    // bottom 01, 12, 32, 03, top the same, then the uprights 04, 15, 26,
    // 37, round the bottom as the corners are — then the six faces −x, +x,
    // −y, +y, −z, +z, then the middle. Checked against VTK 9.6's own
    // `vtkLagrangeHexahedron::PointIndexFromIJK`, every point of every
    // order to eight.
    let edges = [
        (1, 0, 0),
        (2, 1, 0),
        (1, 2, 0),
        (0, 1, 0),
        (1, 0, 2),
        (2, 1, 2),
        (1, 2, 2),
        (0, 1, 2),
        (0, 0, 1),
        (2, 0, 1),
        (2, 2, 1),
        (0, 2, 1),
    ];
    for (n, (i, j, k)) in edges.iter().enumerate() {
        assert_eq!(
            lagrange_index(*i, *j, *k, 2),
            8 + n,
            "edge point {:?}",
            (i, j, k)
        );
    }
    let faces = [
        (0, 1, 1),
        (2, 1, 1),
        (1, 0, 1),
        (1, 2, 1),
        (1, 1, 0),
        (1, 1, 2),
    ];
    for (n, (i, j, k)) in faces.iter().enumerate() {
        assert_eq!(
            lagrange_index(*i, *j, *k, 2),
            20 + n,
            "face point {:?}",
            (i, j, k)
        );
    }
    assert_eq!(lagrange_index(1, 1, 1, 2), 26);
    // And every order up to eight numbers its points once each.
    for order in 1..=8 {
        let mut seen = vec![false; (order + 1usize).pow(3)];
        for i in 0..=order {
            for j in 0..=order {
                for k in 0..=order {
                    let n = lagrange_index(i, j, k, order);
                    assert!(!seen[n], "order {order}: {n} twice");
                    seen[n] = true;
                }
            }
        }
    }
}

#[test]
fn the_curved_blocks_go_out_as_lagrange_hexahedra() {
    let mut s = rimmed(true);
    assert!(s.curved_vtk().is_none(), "nothing curved at degree 1");
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let vtk = s.curved_vtk().unwrap();
    assert!(vtk.contains("POINTS 64 double"), "{}", &vtk[..200]);
    // The 5.1 layout: an older version has VTK renumber two edges.
    assert!(vtk.starts_with("# vtk DataFile Version 5.1\n"));
    assert!(
        vtk.contains("CELLS 2 64\nOFFSETS vtktypeint64\n0 64\nCONNECTIVITY vtktypeint64\n0 1 2 ")
    );
    assert!(vtk.contains("CELL_TYPES 1\n72\n"));
}

// --- validity ----------------------------------------------------------------

#[test]
fn a_folded_block_is_reported_and_a_sound_one_is_not() {
    use gecko_cmd::curved::validity;
    use gecko_geom::nurbs::Volume;
    let k = vec![0.0, 0.0, 1.0, 1.0];
    let cube: Vec<[f64; 3]> = (0..2)
        .flat_map(|i| (0..2).flat_map(move |j| (0..2).map(move |k| [i as f64, j as f64, k as f64])))
        .collect();
    let sound = Volume::new(
        [1, 1, 1],
        [k.clone(), k.clone(), k.clone()],
        [2, 2, 2],
        cube.clone(),
        vec![1.0; 8],
    )
    .unwrap();
    let ok = validity(&sound);
    assert!(
        (ok.scaled - 1.0).abs() < 1e-12 && (ok.net - 1.0).abs() < 1e-12 && ok.jacobian > 0.0,
        "{ok:?}"
    );
    // One corner pushed through the opposite face.
    let mut folded = cube;
    folded[7] = [-0.5, -0.5, -0.5];
    let bad = Volume::new(
        [1, 1, 1],
        [k.clone(), k.clone(), k],
        [2, 2, 2],
        folded,
        vec![1.0; 8],
    )
    .unwrap();
    let v = validity(&bad);
    assert!(v.jacobian < 0.0 && v.scaled < 0.0 && v.net < 0.0, "{v:?}");
}
