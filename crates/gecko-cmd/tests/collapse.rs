//! Collapsing a chord from a session: two opposite corners of a face, and
//! the merged nodes put where the model lets them be.

use gecko_cmd::Session;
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

fn refused(s: &mut Session, command: Value) -> String {
    let reply: Value = serde_json::from_str(&s.apply_json(&command.to_string())).unwrap();
    assert_eq!(reply["ok"], false, "{reply}");
    reply["error"].as_str().unwrap().to_string()
}

fn nodes(s: &Session) -> Vec<(u64, [f64; 3])> {
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    nodes
        .iter()
        .map(|n| {
            (
                n["id"].as_u64().unwrap(),
                [0, 1, 2].map(|k| n["pos"][k].as_f64().unwrap()),
            )
        })
        .collect()
}

fn faces(s: &Session) -> Vec<Value> {
    serde_json::from_str(&s.faces_json()).unwrap()
}

fn blocks(s: &Session) -> u64 {
    let v: Value = serde_json::from_str(&s.stats_json()).unwrap();
    v["blocks"].as_u64().unwrap()
}

/// The cylinder, boxed, the box's corners on the rims, and the box cut in
/// two across x: two blocks, each with two faces on the wall.
fn cylinder_in_two() -> Session {
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/cylinder.gcad"), "name": "cylinder.gcad" }),
    );
    apply(&mut s, json!({ "op": "box_geometry", "margin": 0.0 }));
    for z in [0.0, 2.0] {
        let closest: Value =
            serde_json::from_str(&s.closest_json(&json!({ "point": [1.0, 0.0, z] }).to_string()))
                .unwrap();
        let rim = closest["curve"]["tag"].as_i64().unwrap();
        let four: Vec<u64> = nodes(&s)
            .iter()
            .filter(|(_, p)| (p[2] - z).abs() < 0.5)
            .map(|(id, _)| *id)
            .collect();
        apply(
            &mut s,
            json!({ "op": "classify_node", "nodes": four, "on": { "dim": 1, "tag": rim } }),
        );
    }
    // An edge along x, cut in its middle.
    let edges: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    let at: std::collections::HashMap<u64, [f64; 3]> = nodes(&s).into_iter().collect();
    let along_x = edges
        .iter()
        .find(|e| {
            let (p, q) = (
                at[&e["nodes"][0].as_u64().unwrap()],
                at[&e["nodes"][1].as_u64().unwrap()],
            );
            (p[0] - q[0]).abs() > 4.0 * (p[1] - q[1]).abs() && (p[2] - q[2]).abs() < 1e-6
        })
        .unwrap();
    apply(
        &mut s,
        json!({ "op": "split_sheet", "edge": along_x["id"], "at": 0.5 }),
    );
    s
}

/// The node where `pick` is true; panics unless exactly one is.
fn the_node(s: &Session, pick: impl Fn([f64; 3]) -> bool) -> u64 {
    let found: Vec<u64> = nodes(s)
        .into_iter()
        .filter(|(_, p)| pick(*p))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found[0]
}

/// Two opposite corners of the top face of the block at x > 0: both on
/// the top rim.
fn top_diagonal(s: &Session) -> (u64, u64) {
    let a = the_node(s, |p| {
        p[0] > 0.3 && p[1] < -0.3 && (p[2] - 2.0).abs() < 1e-6
    });
    let b = the_node(s, |p| {
        p[0].abs() < 0.3 && p[1] > 0.3 && (p[2] - 2.0).abs() < 1e-6
    });
    (a, b)
}

/// Two opposite corners of a face on the wall, on the side y < 0 between
/// the cut and the box's corner at x > 0: one on each rim.
fn wall_diagonal(s: &Session) -> (u64, u64) {
    let a = the_node(s, |p| p[0] > 0.3 && p[1] < -0.3 && p[2].abs() < 1e-6);
    let b = the_node(s, |p| {
        p[0].abs() < 0.3 && p[1] < -0.3 && (p[2] - 2.0).abs() < 1e-6
    });
    (a, b)
}

#[test]
fn down_the_cylinder_the_column_folds_and_the_merged_nodes_stay_on_their_rims() {
    // The chord through the top face of one half goes down to the bottom:
    // its diagonal joins two nodes of the top rim, and the pair under it
    // two of the bottom rim. Each merged node is on the rim its two were.
    let mut s = cylinder_in_two();
    let (a, b) = top_diagonal(&s);
    let reply = apply(&mut s, json!({ "op": "collapse_chord", "a": a, "b": b }));
    let message = reply["outcome"]["message"].as_str().unwrap();
    assert!(
        message.contains("1 block gone, 2 pairs of nodes made one"),
        "{message}"
    );
    assert_eq!(blocks(&s), 1);
    // Every node still on a rim: on the circle, at the top or the bottom.
    for (_, p) in nodes(&s) {
        let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
        assert!((r - 1.0).abs() < 1e-6, "{p:?} is off the rim");
        assert!(p[2].abs() < 1e-9 || (p[2] - 2.0).abs() < 1e-9, "{p:?}");
    }
    assert!(
        s.script()
            .contains(&format!("gecko.collapse_chord({a}, {b})")),
        "{}",
        s.script()
    );
    apply(&mut s, json!({ "op": "undo" }));
    assert_eq!(blocks(&s), 2);
}

#[test]
fn across_the_wall_from_rim_to_rim_there_is_nowhere_for_a_merged_node() {
    // A wall face's diagonal joins the top rim to the bottom one: no point
    // is on both, and a node merged onto the wall between them would take
    // a node off each rim.
    let mut s = cylinder_in_two();
    let (a, b) = wall_diagonal(&s);
    let error = refused(&mut s, json!({ "op": "collapse_chord", "a": a, "b": b }));
    assert!(error.contains("different parts of the model"), "{error}");
    assert_eq!(blocks(&s), 2);
}

#[test]
fn two_corners_side_by_side_are_not_a_diagonal_of_anything() {
    let mut s = cylinder_in_two();
    let a = the_node(&s, |p| p[0] > 0.3 && p[1] < -0.3 && p[2].abs() < 1e-6);
    let b = the_node(&s, |p| p[0].abs() < 0.3 && p[1] < -0.3 && p[2].abs() < 1e-6);
    let error = refused(&mut s, json!({ "op": "collapse_chord", "a": a, "b": b }));
    assert!(
        error.contains("not opposite corners of any face"),
        "{error}"
    );
}

#[test]
fn two_nodes_on_parts_of_the_model_that_share_nothing_refuse_the_collapse() {
    // The twin's two cubes: the face between them, from its bottom front
    // corner to its top back one — two corners of the model with no curve
    // or surface in common.
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/twin.gcad"), "name": "twin.gcad" }),
    );
    for origin in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]] {
        apply(
            &mut s,
            json!({ "op": "create_cube", "origin": origin, "size": 1.0 }),
        );
    }
    let between: Vec<u64> = faces(&s)
        .iter()
        .filter(|f| (f["center"][0].as_f64().unwrap() - 1.0).abs() < 1e-9)
        .map(|f| f["id"].as_u64().unwrap())
        .collect();
    apply(
        &mut s,
        json!({ "op": "glue_faces", "first": between[0], "second": between[1] }),
    );
    apply(&mut s, json!({ "op": "classify" }));
    let node = |p: [f64; 3]| {
        nodes(&s)
            .into_iter()
            .find(|(_, q)| (0..3).all(|k| (q[k] - p[k]).abs() < 1e-9))
            .unwrap()
            .0
    };
    let (a, b) = (node([1.0, 0.0, 0.0]), node([1.0, 1.0, 1.0]));
    let before = s.stats_json();
    let error = refused(&mut s, json!({ "op": "collapse_chord", "a": a, "b": b }));
    assert!(error.contains("different parts of the model"), "{error}");
    assert_eq!(s.stats_json(), before);
}
