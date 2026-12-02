//! Fun sheets: a layer along surfaces of the model, at one distance from
//! them, checked against the cylinder's closed form — the wall is r = 1
//! (surface 1), the top z = 2 (surface 2), the bottom z = 0 (surface 3).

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

/// The cylinder, boxed, its box's corners on the two rims: one block whose
/// sides are on the wall and whose ends are on the top and the bottom.
fn rimmed() -> Session {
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
    s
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

fn radius(p: [f64; 3]) -> f64 {
    (p[0] * p[0] + p[1] * p[1]).sqrt()
}

/// The nodes the sheet drew in: every one off the wall.
fn inner(s: &Session) -> Vec<[f64; 3]> {
    nodes(s)
        .into_iter()
        .map(|(_, p)| p)
        .filter(|p| (radius(*p) - 1.0).abs() > 1e-6)
        .collect()
}

#[test]
fn a_sheet_along_the_wall_is_one_distance_from_it() {
    let mut s = rimmed();
    let reply = apply(&mut s, json!({ "op": "fun_sheet", "surfaces": [1] }));
    let message = reply["outcome"]["message"].as_str().unwrap();
    assert!(
        message.contains("1-fun sheet along S1: 4 faces"),
        "{message}"
    );
    // One block, its four sides pillowed: five blocks.
    assert!(message.ends_with("5 blocks"), "{message}");

    let inner = inner(&s);
    assert_eq!(inner.len(), 8, "{inner:?}");
    // A third of the block's reach, centre to side: the box's corners are
    // on the rims at 45°, so a side's middle is 1/√2 from the axis.
    let d = 2.0 * std::f64::consts::FRAC_1_SQRT_2 / 3.0;
    // To the rims' own projection, which put the corners there.
    let r = radius(inner[0]);
    assert!((r - (1.0 - d)).abs() < 1e-5, "r = {r}, not {}", 1.0 - d);
    for p in &inner {
        // The same distance everywhere: parallel to the wall.
        assert!((radius(*p) - r).abs() < 1e-9, "{p:?} is not at r = {r}");
        // And the ends slid along the top and the bottom, still on them.
        assert!(
            p[2].abs() < 1e-9 || (p[2] - 2.0).abs() < 1e-9,
            "{p:?} left its end"
        );
    }
}

#[test]
fn a_sheet_along_two_surfaces_turns_the_corner_at_one_distance_from_both() {
    let mut s = rimmed();
    let reply = apply(&mut s, json!({ "op": "fun_sheet", "surfaces": [1, 2] }));
    let message = reply["outcome"]["message"].as_str().unwrap();
    assert!(message.contains("along S1, S2: 5 faces"), "{message}");

    let inner = inner(&s);
    assert_eq!(inner.len(), 8, "{inner:?}");
    // The depth, from a node of the bottom: there it is only the wall's.
    let bottom: Vec<&[f64; 3]> = inner.iter().filter(|p| p[2].abs() < 1e-9).collect();
    assert_eq!(bottom.len(), 4, "{inner:?}");
    let d = 1.0 - radius(*bottom[0]);
    // Each of the five faces' own share of the block, averaged: four sides
    // of 1/√2 and the top's 1, a third of twice each.
    let mean = 2.0 * (4.0 * std::f64::consts::FRAC_1_SQRT_2 + 1.0) / 5.0 / 3.0;
    assert!((d - mean).abs() < 1e-5, "d = {d}, not the mean {mean}");
    for p in &inner {
        assert!(
            (1.0 - radius(*p) - d).abs() < 1e-9,
            "{p:?} is not {d} off the wall"
        );
        // At the top, as far from the top as from the wall: the mitre.
        if p[2] > 1.0 {
            assert!(
                (2.0 - p[2] - d).abs() < 1e-9,
                "{p:?} is not {d} under the top"
            );
        }
    }
}

#[test]
fn a_bigger_share_makes_a_thicker_sheet() {
    let depth = |share: f64| {
        let mut s = rimmed();
        apply(
            &mut s,
            json!({ "op": "fun_sheet", "surfaces": [1], "share": share }),
        );
        1.0 - radius(inner(&s)[0])
    };
    let (thin, thick) = (depth(0.2), depth(0.4));
    assert!((thick / thin - 2.0).abs() < 1e-9, "{thin} then {thick}");
}

#[test]
fn a_sheet_along_nothing_or_without_a_model_is_refused() {
    let mut s = rimmed();
    let reply: Value = serde_json::from_str(
        &s.apply_json(&json!({ "op": "fun_sheet", "surfaces": [42] }).to_string()),
    )
    .unwrap();
    assert_eq!(reply["ok"], false);
    assert!(reply["error"]
        .as_str()
        .unwrap()
        .contains("no face of the blocking is on S42"));

    let mut bare = Session::new().unwrap();
    apply(
        &mut bare,
        json!({ "op": "create_cube", "origin": [0.0, 0.0, 0.0], "size": 1.0 }),
    );
    let reply: Value = serde_json::from_str(
        &bare.apply_json(&json!({ "op": "fun_sheet", "surfaces": [1] }).to_string()),
    )
    .unwrap();
    assert_eq!(reply["ok"], false);
}

#[test]
fn the_journal_says_it_and_undo_takes_it_back() {
    let mut s = rimmed();
    let blocks = |s: &Session| {
        let v: Value = serde_json::from_str(&s.stats_json()).unwrap();
        v["blocks"].as_u64().unwrap()
    };
    apply(
        &mut s,
        json!({ "op": "fun_sheet", "surfaces": [1], "share": 0.25 }),
    );
    assert_eq!(blocks(&s), 5);
    let script = s.script();
    assert!(
        script.contains("gecko.fun_sheet{ surfaces = {1}, share = 0.25 }"),
        "{script}"
    );
    apply(&mut s, json!({ "op": "undo" }));
    assert_eq!(blocks(&s), 1);
}

/// The sample points of the faces of the inner side: every face drawn
/// wholly inside the wall's band, the bottom and the top not reaching it.
fn inner_faces(s: &Session) -> Vec<Vec<[f64; 3]>> {
    let v: Value = serde_json::from_str(&s.face_patches_json()).unwrap();
    v["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            f["points"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| [0, 1, 2].map(|k| p[k].as_f64().unwrap()))
                .collect::<Vec<_>>()
        })
        .filter(|pts| pts.iter().all(|p| radius(*p) > 0.4 && radius(*p) < 0.9))
        .collect()
}

#[test]
fn curved_the_inner_side_is_parallel_to_the_wall_all_over_not_only_at_its_corners() {
    let mut s = rimmed();
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    apply(&mut s, json!({ "op": "fun_sheet", "surfaces": [1] }));
    let d = 1.0 - radius(inner(&s)[0]);

    // Its edges, end to end.
    let v: Value = serde_json::from_str(&s.edge_curves_json()).unwrap();
    let mut edges = 0;
    for e in v["edges"].as_array().unwrap() {
        let pts: Vec<[f64; 3]> = e["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [0, 1, 2].map(|k| p[k].as_f64().unwrap()))
            .collect();
        let ends = [pts[0], pts[pts.len() - 1]];
        if ends.iter().all(|p| (1.0 - radius(*p) - d).abs() < 1e-9) {
            edges += 1;
            for p in &pts {
                let off = (1.0 - radius(*p) - d).abs();
                assert!(off < 2e-4 * d, "edge {}: {p:?} is {off} off", e["edge"]);
            }
        }
    }
    // Four round the bottom, four round the top, four up the side.
    assert_eq!(edges, 12);

    // Its four faces, all over.
    let faces = inner_faces(&s);
    assert_eq!(faces.len(), 4);
    for pts in &faces {
        for p in pts {
            let off = (1.0 - radius(*p) - d).abs();
            assert!(off < 1e-3 * d, "{p:?} is {off} off");
        }
    }

    // And meshed, nothing inside out.
    apply(&mut s, json!({ "op": "mesh", "segments": 2 }));
    let q: Value = serde_json::from_str(&s.quality_json_named("")).unwrap();
    assert_eq!(q["inverted"], 0, "{q}");
}

#[test]
fn curved_round_a_sphere_the_inner_side_is_near_parallel_and_quick() {
    // On a sphere the edges are put on the offset and each face is the
    // Coons patch of its edges: near enough for the structure, which is
    // what an interactive tool wants first; a smoothing takes up the rest.
    // The sphere is radius 1.5 (surface 1), the box's corners all on it.
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/sphere.gcad"), "name": "sphere.gcad" }),
    );
    apply(&mut s, json!({ "op": "box_geometry", "margin": 0.0 }));
    let all: Vec<u64> = nodes(&s).iter().map(|(id, _)| *id).collect();
    apply(
        &mut s,
        json!({ "op": "classify_node", "nodes": all, "on": { "dim": 2, "tag": 1 } }),
    );
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let reply = apply(&mut s, json!({ "op": "fun_sheet", "surfaces": [1] }));
    let message = reply["outcome"]["message"].as_str().unwrap();
    assert!(
        message.contains("6 faces") && message.ends_with("7 blocks"),
        "{message}"
    );

    let norm = |p: [f64; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    let inner: Vec<f64> = nodes(&s)
        .iter()
        .map(|(_, p)| norm(*p))
        .filter(|r| (r - 1.5).abs() > 1e-6)
        .collect();
    assert_eq!(inner.len(), 8);
    let r = inner[0];
    assert!(inner.iter().all(|x| (x - r).abs() < 1e-9), "{inner:?}");
    let d = 1.5 - r;

    let sampled = |v: &Value, key: &str| -> Vec<(u64, Vec<[f64; 3]>)> {
        v[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let pts = c["points"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [0, 1, 2].map(|k| p[k].as_f64().unwrap()))
                    .collect();
                (
                    c[if key == "edges" { "edge" } else { "face" }]
                        .as_u64()
                        .unwrap(),
                    pts,
                )
            })
            .filter(|(_, pts): &(u64, Vec<[f64; 3]>)| pts.iter().all(|p| norm(*p) < 1.2))
            .collect()
    };
    // The twelve edges of the inner side, on the offset.
    let edges = sampled(
        &serde_json::from_str(&s.edge_curves_json()).unwrap(),
        "edges",
    );
    assert_eq!(edges.len(), 12);
    for (e, pts) in &edges {
        for p in pts {
            let off = (norm(*p) - r).abs();
            assert!(off < 2e-3 * d, "edge {e}: {p:?} is {off} off");
        }
    }
    // Its six faces, only near it: each the Coons patch of its edges,
    // which on a face spanning a sixth of a sphere sags in the middle by
    // a quarter of the depth (0.26 measured). A bound against it getting
    // worse, not a goal — the shape is the smoothing's to take up.
    let faces = sampled(
        &serde_json::from_str(&s.face_patches_json()).unwrap(),
        "faces",
    );
    assert_eq!(faces.len(), 6);
    for (f, pts) in &faces {
        for p in pts {
            let off = (norm(*p) - r).abs();
            assert!(off < 0.3 * d, "face {f}: {p:?} is {off} off");
        }
    }
    apply(&mut s, json!({ "op": "mesh", "segments": 2 }));
    let q: Value = serde_json::from_str(&s.quality_json_named("")).unwrap();
    assert_eq!(q["inverted"], 0, "{q}");
}
