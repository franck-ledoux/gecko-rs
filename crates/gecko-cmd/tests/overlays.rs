//! Sheets and chords shown: primal, dual, mesh — drawn, kept out of the
//! model's history, and dropped when the topology changes.

use gecko_cmd::{Command, Session};
use serde_json::{json, Value};

/// `n` cubes each way, every touching pair glued.
fn grid(n: i32) -> Session {
    let mut s = Session::new().unwrap();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                s.apply(Command::CreateCube {
                    origin: [i as f64, j as f64, k as f64],
                    size: 1.0,
                })
                .unwrap();
            }
        }
    }
    let faces: Vec<Value> = serde_json::from_str(&s.faces_json()).unwrap();
    let mut seen: std::collections::HashMap<[i64; 3], u32> = Default::default();
    let mut pairs = Vec::new();
    for face in &faces {
        let at = face["center"].as_array().unwrap();
        let key = [0, 1, 2].map(|k| (at[k].as_f64().unwrap() * 1e4).round() as i64);
        let id = face["id"].as_u64().unwrap() as u32;
        match seen.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => pairs.push((*e.get(), id)),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(id);
            }
        }
    }
    for (first, second) in pairs {
        s.apply(Command::GlueFaces { first, second }).unwrap();
    }
    s
}

fn send(s: &mut Session, command: Value) -> Value {
    serde_json::from_str(&s.apply_json(&command.to_string())).unwrap()
}

fn shown(s: &Session) -> Vec<Value> {
    serde_json::from_str(&s.shown_json()).unwrap()
}

fn drawn(s: &Session) -> Vec<Value> {
    let all: Value = serde_json::from_str(&s.overlays_json()).unwrap();
    all["overlays"].as_array().unwrap().clone()
}

/// The edge along `axis` whose middle is nearest `p`.
fn edge_along(s: &Session, axis: usize, p: [f64; 3]) -> u32 {
    let b: Value = serde_json::from_str(&s.blocking_json()).unwrap();
    let pos: std::collections::HashMap<u64, Vec<f64>> = b["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            (
                n["id"].as_u64().unwrap(),
                n["pos"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_f64().unwrap())
                    .collect(),
            )
        })
        .collect();
    b["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| {
            let ends = e["nodes"].as_array().unwrap();
            let (a, c) = (
                &pos[&ends[0].as_u64().unwrap()],
                &pos[&ends[1].as_u64().unwrap()],
            );
            if (a[axis] - c[axis]).abs() < 0.5 {
                return None;
            }
            let d: f64 = (0..3).map(|k| (0.5 * (a[k] + c[k]) - p[k]).powi(2)).sum();
            Some((e["id"].as_u64().unwrap() as u32, d))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .unwrap()
        .0
}

/// The face whose centre is nearest `p`, and its block.
fn face_at(s: &Session, p: [f64; 3]) -> (u32, u32) {
    let faces: Vec<Value> = serde_json::from_str(&s.faces_json()).unwrap();
    let f = faces
        .iter()
        .min_by(|a, b| {
            let d = |f: &Value| {
                let c = f["center"].as_array().unwrap();
                (0..3)
                    .map(|k| (c[k].as_f64().unwrap() - p[k]).powi(2))
                    .sum::<f64>()
            };
            d(a).total_cmp(&d(b))
        })
        .unwrap();
    (
        f["id"].as_u64().unwrap() as u32,
        f["block"].as_u64().unwrap() as u32,
    )
}

#[test]
fn a_sheet_s_dual_is_one_quadrangle_per_block_through_its_edges_middles() {
    // Three cubed, the edge along z at (1, 0, 1.5): the sheet is the middle
    // layer of nine blocks, crossed by sixteen edges.
    let mut s = grid(3);
    let edge = edge_along(&s, 2, [1.0, 0.0, 1.5]);
    let reply = send(
        &mut s,
        json!({ "op": "show_sheet", "edge": edge, "mode": "dual" }),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let info = &shown(&s)[0];
    assert_eq!(info["kind"], "sheet");
    assert_eq!(info["blocks"].as_array().unwrap().len(), 9);
    assert_eq!(info["edges"].as_array().unwrap().len(), 16);
    let d = &drawn(&s)[0];
    let tris: Vec<f64> = serde_json::from_value(d["triangles"].clone()).unwrap();
    assert_eq!(tris.len(), 9 * 2 * 9, "two triangles a block");
    // Every point of it at the middle of the layer.
    for z in tris.chunks(3).map(|p| p[2]) {
        assert!((z - 1.5).abs() < 1e-12, "z = {z}");
    }
}

#[test]
fn a_chord_s_dual_runs_through_the_middles_of_its_faces_over_everything() {
    let mut s = grid(3);
    let (face, block) = face_at(&s, [0.0, 1.5, 1.5]);
    send(
        &mut s,
        json!({ "op": "show_chord", "face": face, "block": block, "mode": "dual" }),
    );
    let d = &drawn(&s)[0];
    let threads: Vec<f64> = serde_json::from_value(d["threads"].clone()).unwrap();
    assert!(!threads.is_empty());
    for p in threads.chunks(3) {
        assert!(
            (p[1] - 1.5).abs() < 1e-12 && (p[2] - 1.5).abs() < 1e-12,
            "{p:?}"
        );
    }
    let xs: Vec<f64> = threads.chunks(3).map(|p| p[0]).collect();
    assert_eq!(xs.iter().cloned().fold(f64::INFINITY, f64::min), 0.0);
    assert_eq!(xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max), 3.0);
}

#[test]
fn mesh_mode_meshes_if_need_be_and_picks_a_layer_or_a_column() {
    let mut s = grid(3);
    let edge = edge_along(&s, 2, [1.0, 0.0, 1.5]);
    let reply = send(
        &mut s,
        json!({ "op": "show_sheet", "edge": edge, "mode": "mesh", "layer": 2 }),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    // Meshed with the default ten segments: one layer of nine blocks.
    assert_eq!(shown(&s)[0]["cells"], 9 * 10 * 10);
    assert_eq!(shown(&s)[0]["segments"], 10);
    let (face, block) = face_at(&s, [0.0, 1.5, 1.5]);
    send(
        &mut s,
        json!({ "op": "show_chord", "face": face, "block": block, "mode": "mesh", "column": [3, 4], "add": true }),
    );
    assert_eq!(
        shown(&s)[1]["cells"],
        3 * 10,
        "one column through three blocks"
    );
    let refused = send(
        &mut s,
        json!({ "op": "show_sheet", "edge": edge, "mode": "mesh", "layer": 11 }),
    );
    assert_eq!(refused["ok"], false);
}

#[test]
fn the_three_sheets_of_a_block_come_in_cubit_s_three_colors() {
    let mut s = grid(2);
    let (_, block) = face_at(&s, [0.5, 0.5, 0.0]);
    send(
        &mut s,
        json!({ "op": "show_sheets_of", "block": block, "mode": "dual" }),
    );
    let colors: Vec<String> = shown(&s)
        .iter()
        .map(|o| o["color"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(colors, ["#3caa46", "#ebc81e", "#dc322f"]);
    send(
        &mut s,
        json!({ "op": "show_chords_of", "block": block, "add": true }),
    );
    assert_eq!(shown(&s).len(), 6);
}

#[test]
fn what_is_shown_is_not_in_the_history_and_goes_with_the_topology() {
    let mut s = grid(2);
    let script = s.script();
    let edge = edge_along(&s, 2, [1.0, 0.0, 0.5]);
    send(
        &mut s,
        json!({ "op": "show_sheet", "edge": edge, "color": "#123456" }),
    );
    assert_eq!(s.script(), script, "not written to the script");
    assert_eq!(shown(&s)[0]["color"], "#123456");
    // A move keeps it, and draws it again.
    let generation = |s: &Session| {
        let st: Value = serde_json::from_str(&s.stats_json()).unwrap();
        st["overlays"]["generation"].as_u64().unwrap()
    };
    let before = generation(&s);
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    let node = nodes[0]["id"].as_u64().unwrap() as u32;
    let to = nodes[0]["pos"].clone();
    let mut to: [f64; 3] = serde_json::from_value(to).unwrap();
    to[0] -= 0.1;
    send(&mut s, json!({ "op": "move_node", "node": node, "to": to }));
    assert_eq!(shown(&s).len(), 1, "a move keeps it");
    assert!(generation(&s) > before, "and has it drawn again");
    // A cut drops it.
    let cut = send(
        &mut s,
        json!({ "op": "split_sheet", "edge": edge, "at": 0.5 }),
    );
    assert_eq!(cut["ok"], true, "{cut}");
    assert!(shown(&s).is_empty(), "a cut makes the sheet something else");
}

#[test]
fn a_sheet_can_be_named_by_two_nodes_and_nonsense_is_refused() {
    let mut s = grid(1);
    let b: Value = serde_json::from_str(&s.blocking_json()).unwrap();
    let e = &b["edges"][0];
    let (a, c) = (e["nodes"][0].clone(), e["nodes"][1].clone());
    let reply = send(&mut s, json!({ "op": "show_sheet", "nodes": [a, c] }));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(shown(&s)[0]["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(
        send(
            &mut s,
            json!({ "op": "show_sheet", "edge": 3, "color": "nope" })
        )["ok"],
        false
    );
    assert_eq!(send(&mut s, json!({ "op": "hide", "id": 99 }))["ok"], false);
    assert_eq!(send(&mut s, json!({ "op": "hide" }))["ok"], true);
    assert!(shown(&s).is_empty());
}

#[test]
fn above_degree_one_a_sheet_s_dual_follows_the_blocks_as_they_are_built() {
    // A box round the cylinder of radius 1, its corners on the rims, and a
    // sheet along the wall: five blocks round the axis. The sheet across
    // the middle of all five, shown dual, at degree 1 and at degree 3.
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../gecko-geom/tests/data/cylinder.gcad"
    );
    let mut s = Session::new().unwrap();
    s.apply(Command::LoadCad {
        gcad: std::fs::read_to_string(path).unwrap(),
        name: "cylinder.gcad".into(),
    })
    .unwrap();
    send(&mut s, json!({ "op": "box_geometry", "margin": 0.0 }));
    for z in [0.0, 2.0] {
        let near: Value =
            serde_json::from_str(&s.closest_json(&json!({ "point": [1.0, 0.0, z] }).to_string()))
                .unwrap();
        let rim = near["curve"]["tag"].as_i64().unwrap();
        let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
        let four: Vec<u64> = nodes
            .iter()
            .filter(|n| (n["pos"][2].as_f64().unwrap() - z).abs() < 0.5)
            .map(|n| n["id"].as_u64().unwrap())
            .collect();
        let r = send(
            &mut s,
            json!({ "op": "classify_node", "nodes": four, "on": { "dim": 1, "tag": rim } }),
        );
        assert_eq!(r["ok"], true, "{r}");
    }
    let wall: Value =
        serde_json::from_str(&s.closest_json(&json!({ "point": [1.0, 0.0, 1.0] }).to_string()))
            .unwrap();
    let wall = wall["surface"]["tag"].as_i64().unwrap();
    assert_eq!(
        send(&mut s, json!({ "op": "fun_sheet", "surfaces": [wall] }))["ok"],
        true
    );
    let edge = edge_along(&s, 2, [1.0, 0.0, 1.0]);
    // How many points of the dual are on the wall away from the box's four
    // corners: none for straight quadrangles, whose outer sides are chords
    // between the corners at 45°; many for the block's own mid-surface.
    let on_the_wall = |s: &mut Session| {
        send(s, json!({ "op": "hide" }));
        send(
            s,
            json!({ "op": "show_sheet", "edge": edge, "mode": "dual" }),
        );
        let tris: Vec<f64> = serde_json::from_value(drawn(s)[0]["triangles"].clone()).unwrap();
        tris.chunks(3)
            .filter(|p| {
                let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
                let angle = p[1].atan2(p[0]).to_degrees().rem_euclid(90.0);
                r > 0.95 && (angle - 45.0).abs() > 10.0
            })
            .count()
    };
    assert_eq!(on_the_wall(&mut s), 0, "straight at degree 1");
    send(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let n = on_the_wall(&mut s);
    assert!(
        n > 20,
        "only {n} points of the dual on the wall at degree 3"
    );
}

#[test]
fn every_sheet_or_every_chord_at_once_and_all_of_it_hidden() {
    // Three cubed: three layers each way, nine sheets; nine rows each way,
    // twenty-seven chords.
    let mut s = grid(3);
    let reply = send(&mut s, json!({ "op": "show_all_sheets", "mode": "dual" }));
    assert_eq!(reply["ok"], true, "{reply}");
    let sheets = shown(&s);
    assert_eq!(sheets.len(), 9);
    for sheet in &sheets {
        assert_eq!(sheet["blocks"].as_array().unwrap().len(), 9);
    }
    let colors: std::collections::HashSet<String> = sheets
        .iter()
        .map(|o| o["color"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(colors.len(), 9, "one color each");
    send(&mut s, json!({ "op": "show_all_chords", "add": true }));
    assert_eq!(shown(&s).len(), 9 + 27);
    assert!(shown(&s)[9..]
        .iter()
        .all(|c| c["blocks"].as_array().unwrap().len() == 3));
    send(&mut s, json!({ "op": "hide" }));
    assert!(shown(&s).is_empty());
}

#[test]
fn a_show_replaces_what_was_shown_unless_asked_to_add_and_some_can_be_hidden() {
    let mut s = grid(2);
    let edge = edge_along(&s, 2, [1.0, 0.0, 0.5]);
    let (face, block) = face_at(&s, [0.0, 0.5, 0.5]);
    send(&mut s, json!({ "op": "show_sheet", "edge": edge }));
    send(
        &mut s,
        json!({ "op": "show_chord", "face": face, "block": block }),
    );
    assert_eq!(shown(&s).len(), 1, "as Cubit does: the sheet replaced");
    assert_eq!(shown(&s)[0]["kind"], "chord");
    send(
        &mut s,
        json!({ "op": "show_sheet", "edge": edge, "add": true }),
    );
    send(
        &mut s,
        json!({ "op": "show_sheets_of", "block": block, "add": true }),
    );
    let ids: Vec<u64> = shown(&s)
        .iter()
        .map(|o| o["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids.len(), 5);
    // Two of them hidden at once, the rest left.
    let reply = send(&mut s, json!({ "op": "hide", "id": [ids[0], ids[2]] }));
    assert_eq!(reply["ok"], true, "{reply}");
    let left: Vec<u64> = shown(&s)
        .iter()
        .map(|o| o["id"].as_u64().unwrap())
        .collect();
    assert_eq!(left, [ids[1], ids[3], ids[4]]);
    // A list naming one that is not shown changes nothing.
    assert_eq!(
        send(&mut s, json!({ "op": "hide", "id": [ids[1], 999] }))["ok"],
        false
    );
    assert_eq!(shown(&s).len(), 3);
}

/// A plane shown on the half dome: a tinted sheet a little larger than the
/// model, round-cornered and outlined, with the section where it cuts the
/// model — every point of it in the plane and on the model.
#[test]
fn a_plane_shown_is_a_sheet_fitted_to_the_model_with_its_section_on_it() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../gecko-lua/tests/fixtures/dome.msh"
    );
    let msh = std::fs::read_to_string(path).unwrap();
    let mut s = Session::new().unwrap();
    let reply = send(
        &mut s,
        json!({ "op": "load_geometry", "msh": msh, "name": "dome.msh" }),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = send(
        &mut s,
        json!({ "op": "show_planes", "planes": [{ "point": [0, 0, 0], "normal": [1, 0, 0] }] }),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let all = drawn(&s);
    let plane = all
        .iter()
        .find(|o| o["id"] == "plane-1")
        .expect("the plane drawn");
    let numbers = |key: &str| -> Vec<f64> {
        plane[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect()
    };

    // The sheet, its outline and its section all in x = 0.
    let (sheet, rim, section) = (numbers("triangles"), numbers("lines"), numbers("sections"));
    for flat in [&sheet, &rim, &section] {
        assert!(flat.chunks(3).all(|p| p[0].abs() < 1e-9));
    }
    // The far field has radius 5: the sheet reaches past it, but not far.
    let reach = sheet
        .chunks(3)
        .map(|p| p[1].abs().max(p[2].abs()))
        .fold(0.0, f64::max);
    assert!(reach > 5.0 && reach < 6.0, "{reach}");
    // A closed outline: as many pieces as points round it.
    assert_eq!(rim.len() / 6, sheet.len() / 9);
    // The section: the two half circles, radius 1 and radius 5, and the
    // floor between them, y = 0 — each point on one of them.
    assert!(section.len() / 6 > 20, "{} pieces", section.len() / 6);
    for p in section.chunks(3) {
        let r = (p[1] * p[1] + p[2] * p[2]).sqrt();
        assert!(
            (r - 1.0).abs() < 0.05 || (r - 5.0).abs() < 0.2 || p[1].abs() < 1e-9,
            "{p:?}"
        );
    }
    // Its name's corner: a corner of the sheet, at the top.
    let label = numbers("label");
    assert_eq!(label.len(), 3);
    assert!(label[1] > 5.0, "{label:?}");
    assert_eq!(plane["color"].as_array().unwrap().len(), 3);
}
