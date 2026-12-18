//! What the free cells of a curved blocking are made, kept as differences
//! from their default shapes: by hand on a control point here, and by the
//! operations that reshape a blocking.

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

fn refused(s: &mut Session, command: Value) -> String {
    let reply: Value = serde_json::from_str(&s.apply_json(&command.to_string())).unwrap();
    assert_eq!(reply["ok"], false, "{command}: {reply}");
    reply["error"].as_str().unwrap_or_default().to_string()
}

fn point(v: &Value) -> [f64; 3] {
    [0, 1, 2].map(|k| v[k].as_f64().unwrap())
}

fn points(v: &Value) -> Vec<[f64; 3]> {
    v.as_array().unwrap().iter().map(point).collect()
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn edges(s: &Session) -> Vec<Value> {
    let v: Value = serde_json::from_str(&s.edge_curves_json()).unwrap();
    v["edges"].as_array().cloned().unwrap_or_default()
}

fn faces(s: &Session) -> Vec<Value> {
    let v: Value = serde_json::from_str(&s.face_patches_json()).unwrap();
    v["faces"].as_array().cloned().unwrap_or_default()
}

fn blocks(s: &Session) -> Vec<Value> {
    let v: Value = serde_json::from_str(&s.block_volumes_json()).unwrap();
    v["blocks"].as_array().cloned().unwrap_or_default()
}

fn named<'a>(list: &'a [Value], key: &str, name: u64) -> &'a Value {
    list.iter()
        .find(|x| x[key].as_u64() == Some(name))
        .unwrap_or_else(|| panic!("no {key} {name}"))
}

fn cube(degree: u32) -> Session {
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "create_cube", "origin": [0.0, 0.0, 0.0], "size": 1.0 }),
    );
    apply(&mut s, json!({ "op": "set_degree", "degree": degree }));
    s
}

/// A face's control point `(i, j)`, from its flat list.
fn control(face: &Value, i: usize, j: usize) -> [f64; 3] {
    let n = face["counts"][1].as_u64().unwrap() as usize;
    point(&face["control"][i * n + j])
}

#[test]
fn a_control_point_moved_bends_its_cell_and_nothing_else() {
    let mut s = cube(3);
    let before = faces(&s);
    let edges_before = edges(&s);
    let face = before[0]["face"].as_u64().unwrap();
    assert_eq!(before[0]["counts"], json!([4, 4]));
    let was = control(&before[0], 1, 1);
    let to = [was[0] + 0.1, was[1] - 0.2, was[2] + 0.3];
    let reply = apply(
        &mut s,
        json!({ "op": "move_control", "cell": "face", "id": face, "index": [1, 1], "to": to }),
    );
    assert!(
        reply["outcome"]["script"]
            .as_str()
            .unwrap()
            .starts_with(&format!(
                "gecko.move_control(\"face\", {face}, {{1, 1}}, {{0."
            )),
        "{reply}"
    );
    let after = faces(&s);
    let moved = named(&after, "face", face);
    assert!(apart(control(moved, 1, 1), to) < 1e-12);
    assert_eq!(moved["shaped"], true);
    // Every other control point of it, and every other face, where it was.
    for i in 0..4 {
        for j in 0..4 {
            if (i, j) != (1, 1) {
                assert!(apart(control(moved, i, j), control(&before[0], i, j)) < 1e-12);
            }
        }
    }
    for f in before.iter().skip(1) {
        let name = f["face"].as_u64().unwrap();
        assert_eq!(named(&after, "face", name)["control"], f["control"]);
    }
    assert_eq!(edges(&s), edges_before);
    // The block's volume has the bent face for a face: its control net
    // runs through the moved point.
    let block = &blocks(&s)[0];
    assert!(block["control"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| apart(point(p), to) < 1e-12));
    // And it is a step like any other.
    apply(&mut s, json!({ "op": "undo" }));
    assert!(s.shapes().is_empty());
    assert_eq!(faces(&s), before);
}

#[test]
fn a_bent_edge_turns_and_stretches_with_its_corners() {
    let mut s = cube(3);
    let edge = &edges(&s)[0];
    let name = edge["edge"].as_u64().unwrap();
    let c = points(&edge["control"]);
    let push = [0.0, 0.25, 0.25];
    let to = [c[1][0] + push[0], c[1][1] + push[1], c[1][2] + push[2]];
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "edge", "id": name, "index": [1], "to": to }),
    );
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    let node_at = |p: [f64; 3]| {
        nodes
            .iter()
            .find(|n| apart(point(&n["pos"]), p) < 1e-12)
            .unwrap()["id"]
            .as_u64()
            .unwrap()
    };
    let (first, last) = (node_at(c[0]), node_at(c[3]));
    let sub = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
    let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
    let off = |now: &[[f64; 3]], k: usize, t: f64| sub(now[k], lerp(now[0], now[3], t));

    // One end moved: the chord turns and stretches, and the bend with it —
    // as far off it, for its length, and at the same slant to it.
    let there = [c[0][0] - 0.3, c[0][1] + 0.1, c[0][2] - 0.2];
    apply(
        &mut s,
        json!({ "op": "move_node", "node": first, "to": there }),
    );
    let now = points(&named(&edges(&s), "edge", name)["control"]);
    assert!(apart(now[0], there) < 1e-12);
    let (was_chord, chord) = (sub(c[3], c[0]), sub(now[3], now[0]));
    let ratio = (dot(chord, chord) / dot(was_chord, was_chord)).sqrt();
    let bend = off(&now, 1, 1.0 / 3.0);
    assert!((dot(bend, bend).sqrt() - ratio * dot(push, push).sqrt()).abs() < 1e-12);
    let slant = |v: [f64; 3], w: [f64; 3]| dot(v, w) / (dot(v, v) * dot(w, w)).sqrt();
    assert!((slant(bend, chord) - slant(push, was_chord)).abs() < 1e-12);
    assert!(apart(off(&now, 2, 2.0 / 3.0), [0.0; 3]) < 1e-12);

    // The other end moved as far the same way: the edge has only moved
    // from where it was bent, and the bend is the push again.
    let shift = sub(there, c[0]);
    let other = [0, 1, 2].map(|k| c[3][k] + shift[k]);
    apply(
        &mut s,
        json!({ "op": "move_node", "node": last, "to": other }),
    );
    let now = points(&named(&edges(&s), "edge", name)["control"]);
    assert!(
        apart(off(&now, 1, 1.0 / 3.0), push) < 1e-12,
        "{:?}",
        off(&now, 1, 1.0 / 3.0)
    );
}

#[test]
fn a_cell_put_on_the_geometry_forgets_what_it_was_made() {
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "load_cad", "gcad": fixture("gecko-geom/tests/data/cylinder.gcad"), "name": "cylinder.gcad" }),
    );
    apply(&mut s, json!({ "op": "box_geometry", "margin": 0.0 }));
    // The corners on the rims, so that an edge between them can go on the
    // side.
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
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let all: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    // An edge up the side, taken off it.
    let free = all.iter().find(|e| e["on"]["dim"] == 2).unwrap()["id"]
        .as_u64()
        .unwrap();
    apply(&mut s, json!({ "op": "classify_edge", "edges": [free] }));
    let c = points(&named(&edges(&s), "edge", free)["control"]);
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "edge", "id": free, "index": [1], "to": [c[1][0], c[1][1], c[1][2] + 0.3] }),
    );
    assert_eq!(s.shapes().edges.len(), 1);
    let closest: Value =
        serde_json::from_str(&s.closest_json(&json!({ "point": [2.0, 0.0, 1.0] }).to_string()))
            .unwrap();
    let side = closest["surface"]["tag"].as_i64().unwrap();
    apply(
        &mut s,
        json!({ "op": "classify_edge", "edges": [free], "on": { "dim": 2, "tag": side } }),
    );
    assert!(s.shapes().is_empty());
    // And a cell on the geometry cannot be reshaped by hand.
    let e = refused(
        &mut s,
        json!({ "op": "move_control", "cell": "edge", "id": free, "index": [1], "to": [0.0, 0.0, 0.0] }),
    );
    assert!(e.contains("on the geometry"), "{e}");
}

#[test]
fn down_a_degree_and_back_up_gives_the_shape_back() {
    let mut s = cube(3);
    let face = faces(&s)[0]["face"].as_u64().unwrap();
    let was = control(&faces(&s)[0], 1, 2);
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "face", "id": face, "index": [1, 2], "to": [was[0] + 0.2, was[1] + 0.2, was[2] + 0.2] }),
    );
    let bent = named(&faces(&s), "face", face).clone();
    // At degree 2 the nearest quadratic: still bent, though not the same.
    apply(&mut s, json!({ "op": "set_degree", "degree": 2 }));
    let lower = named(&faces(&s), "face", face).clone();
    assert_eq!(lower["counts"], json!([3, 3]));
    let flat = cube(2);
    let middle = |f: &Value| control(f, 1, 1);
    assert!(apart(middle(&lower), middle(&faces(&flat)[0])) > 0.05);
    // At 4, the same shape exactly, more finely described.
    apply(&mut s, json!({ "op": "set_degree", "degree": 4 }));
    let higher = named(&faces(&s), "face", face).clone();
    for (p, q) in points(&higher["points"])
        .iter()
        .zip(points(&bent["points"]))
    {
        assert!(apart(*p, q) < 1e-12);
    }
    // And back at 3, what there was.
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let back = named(&faces(&s), "face", face).clone();
    for (p, q) in points(&back["control"])
        .iter()
        .zip(points(&bent["control"]))
    {
        assert!(apart(*p, q) < 1e-12);
    }
}

#[test]
fn a_control_point_on_a_boundary_or_at_degree_one_is_not_moved() {
    let mut s = cube(1);
    let e = refused(
        &mut s,
        json!({ "op": "move_control", "cell": "block", "id": 0, "index": [1, 1, 1], "to": [0.0, 0.0, 0.0] }),
    );
    assert!(e.contains("degree 1"), "{e}");
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let face = faces(&s)[0]["face"].as_u64().unwrap();
    let e = refused(
        &mut s,
        json!({ "op": "move_control", "cell": "face", "id": face, "index": [0, 1], "to": [0.0, 0.0, 0.0] }),
    );
    assert!(e.contains("boundary"), "{e}");
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "block", "id": block, "index": [1, 2, 1], "to": [0.5, 0.5, 0.5] }),
    );
    assert_eq!(s.shapes().blocks.len(), 1);
    // The command as a script line reads back as the same command.
    let script = s.script();
    assert!(script.contains("gecko.move_control(\"block\""), "{script}");
    let _ = Command::Undo;
}

// --- cuts ----------------------------------------------------------------------

/// Every node's position, by name.
fn positions(s: &Session) -> std::collections::BTreeMap<u64, [f64; 3]> {
    let nodes: Vec<Value> = serde_json::from_str(&s.nodes_json()).unwrap();
    nodes
        .iter()
        .map(|n| (n["id"].as_u64().unwrap(), point(&n["pos"])))
        .collect()
}

/// Where a point of an old volume is in its parameters, among a few
/// candidates: the corners of the box `{0, a, ½, 1 - a, 1}³`, matched by
/// position.
fn param_of(old: &gecko_geom::nurbs::Volume, x: [f64; 3], a: f64) -> [f64; 3] {
    let ts = [0.0, a, 0.5, 1.0 - a, 1.0];
    let mut best = ([0.0; 3], f64::INFINITY);
    for u in ts {
        for v in ts {
            for w in ts {
                let d = apart(old.eval(u, v, w), x);
                if d < best.1 {
                    best = ([u, v, w], d);
                }
            }
        }
    }
    assert!(
        best.1 < 1e-9,
        "{x:?} is no corner of the old block's box: {}",
        best.1
    );
    best.0
}

/// Every block now is the part of `old` its corners span, to rounding: a
/// lattice through each, mapped into the old block's parameters by its
/// corners' — which a cut makes a box.
fn halves_are_pieces_of(s: &Session, old: &gecko_geom::nurbs::Volume, a: f64) -> f64 {
    let (_, _, volumes) = s.curved();
    let at = positions(s);
    let mut worst = 0.0f64;
    for hex in s.blocking().hexes() {
        let v = &volumes[&hex.block];
        let corners: Vec<[f64; 3]> = hex
            .corners
            .iter()
            .map(|c| param_of(old, at[&(c.get().unwrap() as u64)], a))
            .collect();
        let n = 4;
        for i in 0..=n {
            for j in 0..=n {
                for k in 0..=n {
                    let (u, w1, w2) = (
                        i as f64 / n as f64,
                        j as f64 / n as f64,
                        k as f64 / n as f64,
                    );
                    // Trilinear over the corners, VTK's order.
                    let mut p = [0.0; 3];
                    let weights = [
                        (1.0 - u) * (1.0 - w1) * (1.0 - w2),
                        u * (1.0 - w1) * (1.0 - w2),
                        u * w1 * (1.0 - w2),
                        (1.0 - u) * w1 * (1.0 - w2),
                        (1.0 - u) * (1.0 - w1) * w2,
                        u * (1.0 - w1) * w2,
                        u * w1 * w2,
                        (1.0 - u) * w1 * w2,
                    ];
                    for (c, f) in corners.iter().zip(weights) {
                        for d in 0..3 {
                            p[d] += f * c[d];
                        }
                    }
                    worst = worst.max(apart(v.eval(u, w1, w2), old.eval(p[0], p[1], p[2])));
                }
            }
        }
    }
    worst
}

#[test]
fn cutting_a_bent_block_leaves_it_exactly_where_it_was() {
    let mut s = cube(3);
    // Bent everywhere a cell can be: an edge, a face, the inside.
    let edge = edges(&s)[0].clone();
    let e = points(&edge["control"]);
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "edge", "id": edge["edge"], "index": [2], "to": [e[2][0] + 0.15, e[2][1] - 0.1, e[2][2] + 0.2] }),
    );
    let face = faces(&s)[3].clone();
    let f = control(&face, 1, 2);
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "face", "id": face["face"], "index": [1, 2], "to": [f[0] - 0.2, f[1] + 0.1, f[2] + 0.1] }),
    );
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "block", "id": block, "index": [2, 1, 1], "to": [0.8, 0.2, 0.4] }),
    );
    let old = s.curved().2.into_values().next().unwrap();
    // Cut across each of the three directions in turn, the second and
    // third cutting halves already cut.
    let all: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    let a = 0.3;
    let first = axis_of(&s, &old, all[0]["id"].as_u64().unwrap(), a);
    apply(
        &mut s,
        json!({ "op": "split_sheet", "edge": all[0]["id"], "at": a }),
    );
    assert_eq!(s.blocking().hexes().len(), 2);
    let worst = halves_are_pieces_of(&s, &old, a);
    assert!(worst < 1e-12, "{worst}");
    assert!(!s.shapes().is_empty());
    // Then at the middle along the two other directions: an edge whose
    // ends differ in the old block's parameters along an axis not cut yet.
    let mut cut = vec![first];
    for blocks_after in [4, 8] {
        let now: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
        let next = now
            .iter()
            .map(|e| e["id"].as_u64().unwrap())
            .find(|e| !cut.contains(&axis_of(&s, &old, *e, a)))
            .unwrap();
        cut.push(axis_of(&s, &old, next, a));
        apply(
            &mut s,
            json!({ "op": "split_sheet", "edge": next, "at": 0.5 }),
        );
        assert_eq!(s.blocking().hexes().len(), blocks_after);
        let worst = halves_are_pieces_of(&s, &old, a);
        assert!(worst < 1e-12, "{worst}");
    }
}

/// Which of the old block's directions an edge runs along.
fn axis_of(s: &Session, old: &gecko_geom::nurbs::Volume, edge: u64, a: f64) -> usize {
    let all: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    let e = all.iter().find(|x| x["id"].as_u64() == Some(edge)).unwrap();
    let at = positions(s);
    let ends: Vec<[f64; 3]> = (0..2)
        .map(|k| param_of(old, at[&e["nodes"][k].as_u64().unwrap()], a))
        .collect();
    (0..3).find(|d| ends[0][*d] != ends[1][*d]).unwrap()
}

/// The cylinder of radius 1 and height 2, boxed, the box's corners on the
/// rims, at degree 3.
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
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    s
}

#[test]
fn a_cut_of_the_boxed_cylinder_keeps_its_rims_and_its_inside() {
    let mut s = rimmed();
    let old = s.curved().2.into_values().next().unwrap();
    let before = positions(&s);
    let all: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    // Across the axis, through an edge up the side: the new nodes are on
    // the side, and the new face across the inside is the old block's
    // iso-surface — to within how far the side's own fits are from it.
    let up = all.iter().find(|e| e["on"]["dim"] == 2).unwrap()["id"]
        .as_u64()
        .unwrap();
    apply(
        &mut s,
        json!({ "op": "split_sheet", "edge": up, "at": 0.5 }),
    );
    let at = positions(&s);
    for (n, p) in &at {
        if !before.contains_key(n) {
            assert!((p[0].hypot(p[1]) - 1.0).abs() < 1e-9, "{p:?}");
            assert!((p[2] - 1.0).abs() < 1e-9, "{p:?}");
        }
    }
    // The new face across the inside: the old block's iso-surface half
    // way up, which is the plane z = 1 inside the circle — its sides on
    // the circle, as the side surface's fits put them.
    let _ = &old;
    let across: Vec<Value> = faces(&s)
        .into_iter()
        .filter(|f| {
            points(&f["control"])
                .iter()
                .all(|p| (p[2] - 1.0).abs() < 1e-9)
        })
        .collect();
    assert_eq!(across.len(), 1);
    let grid = points(&across[0]["points"]);
    let n = across[0]["points"].as_array().unwrap().len();
    let m = (n as f64).sqrt() as usize;
    let r = |i: usize, j: usize| grid[i * m + j][0].hypot(grid[i * m + j][1]);
    for p in &grid {
        assert!(p[0].hypot(p[1]) < 1.0 + 1e-4, "{p:?}");
    }
    for (i, j) in [(0, m / 2), (m - 1, m / 2), (m / 2, 0), (m / 2, m - 1)] {
        assert!((r(i, j) - 1.0).abs() < 1e-4, "{}", r(i, j));
    }
    // Round the axis, through a rim edge: the new rim nodes are on the
    // circle exactly, the arc being the circle.
    let rim = all.iter().find(|e| e["on"]["dim"] == 1).unwrap()["id"]
        .as_u64()
        .unwrap();
    let before = positions(&s);
    let all: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    let rim = all
        .iter()
        .map(|e| e["id"].as_u64().unwrap())
        .find(|e| *e == rim)
        .unwrap_or_else(|| {
            all.iter().find(|e| e["on"]["dim"] == 1).unwrap()["id"]
                .as_u64()
                .unwrap()
        });
    apply(
        &mut s,
        json!({ "op": "split_sheet", "edge": rim, "at": 0.5 }),
    );
    let mut fresh = 0;
    for (n, p) in positions(&s) {
        if !before.contains_key(&n) && (p[2].abs() < 1e-9 || (p[2] - 2.0).abs() < 1e-9) {
            assert!((p[0].hypot(p[1]) - 1.0).abs() < 1e-12, "{p:?}");
            fresh += 1;
        }
    }
    // Four edges of the sheet in each block, two round each rim.
    assert_eq!(fresh, 4, "two new nodes on each rim");
}

#[test]
fn cutting_a_bent_loose_face_leaves_it_where_it_was() {
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "add_face", "corners": [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0], [0.0, 1.0, 0.0]] }),
    );
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    let face = faces(&s)[0].clone();
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "face", "id": face["face"], "index": [1, 2], "to": [0.6, 0.7, 0.4] }),
    );
    let old = s.curved().1.into_values().next().unwrap().surface;
    let all: Vec<Value> = serde_json::from_str(&s.edges_json()).unwrap();
    apply(
        &mut s,
        json!({ "op": "split_sheet", "edge": all[0]["id"], "at": 0.3 }),
    );
    let at = positions(&s);
    let param = |x: [f64; 3]| -> [f64; 2] {
        let ts = [0.0, 0.3, 0.7, 1.0];
        let mut best = ([0.0; 2], f64::INFINITY);
        for u in ts {
            for v in ts {
                let d = apart(old.eval(u, v), x);
                if d < best.1 {
                    best = ([u, v], d);
                }
            }
        }
        assert!(best.1 < 1e-9);
        best.0
    };
    let (_, patches, _) = s.curved();
    assert_eq!(patches.len(), 2);
    let mut worst = 0.0f64;
    for p in patches.values() {
        let c: Vec<[f64; 2]> = p
            .corners
            .iter()
            .map(|n| param(at[&(n.get().unwrap() as u64)]))
            .collect();
        for i in 0..=6 {
            for j in 0..=6 {
                let (u, v) = (i as f64 / 6.0, j as f64 / 6.0);
                let w = [(1.0 - u) * (1.0 - v), u * (1.0 - v), u * v, (1.0 - u) * v];
                let q = [0, 1].map(|d| (0..4).map(|k| w[k] * c[k][d]).sum::<f64>());
                worst = worst.max(apart(p.surface.eval(u, v), old.eval(q[0], q[1])));
            }
        }
    }
    assert!(worst < 1e-12, "{worst}");
}

// --- the mesh ------------------------------------------------------------------

/// The mesh's points, from its VTK file.
fn mesh_points(s: &Session) -> Vec<[f64; 3]> {
    let vtk = s.mesh_vtk().unwrap();
    let mut lines = vtk.lines().skip_while(|l| !l.starts_with("POINTS"));
    let n: usize = lines
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    lines
        .flat_map(|l| {
            l.split_whitespace()
                .map(|x| x.parse::<f64>().unwrap())
                .collect::<Vec<_>>()
        })
        .take(3 * n)
        .collect::<Vec<_>>()
        .chunks(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect()
}

#[test]
fn the_mesh_is_laid_in_the_bent_faces_and_blocks() {
    let mut s = cube(3);
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "block", "id": block, "index": [1, 2, 1], "to": [0.2, 0.9, 0.1] }),
    );
    let face = faces(&s)[2].clone();
    let f = control(&face, 2, 1);
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "face", "id": face["face"], "index": [2, 1], "to": [f[0] + 0.2, f[1] + 0.2, f[2] + 0.2] }),
    );
    apply(&mut s, json!({ "op": "mesh", "segments": 4 }));
    let (_, patches, volumes) = s.curved();
    let v = volumes.values().next().unwrap();
    let p = &patches[&gecko_core::ids::CellId::from_raw(face["face"].as_u64().unwrap() as u32)];
    let points = mesh_points(&s);
    let nearest = |x: [f64; 3]| {
        points
            .iter()
            .map(|q| apart(*q, x))
            .fold(f64::INFINITY, f64::min)
    };
    // The edges are straight, so a share of the way along each is the same
    // share of its parameter: the middle of the block is the volume's, and
    // of the face the patch's.
    assert!(nearest(v.eval(0.5, 0.5, 0.5)) < 1e-12);
    assert!(nearest(v.eval(0.25, 0.75, 0.5)) < 1e-12);
    assert!(nearest(p.surface.eval(0.5, 0.5)) < 1e-12);
    assert!(nearest(p.surface.eval(0.75, 0.25)) < 1e-12);
}

// --- pillows -------------------------------------------------------------------

/// A cube at degree 3, bent on an edge, a face and inside.
fn bent_cube() -> Session {
    let mut s = cube(3);
    let edge = edges(&s)[0].clone();
    let e = points(&edge["control"]);
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "edge", "id": edge["edge"], "index": [2], "to": [e[2][0] + 0.15, e[2][1] - 0.1, e[2][2] + 0.2] }),
    );
    let face = faces(&s)[3].clone();
    let f = control(&face, 1, 2);
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "face", "id": face["face"], "index": [1, 2], "to": [f[0] - 0.2, f[1] + 0.1, f[2] + 0.1] }),
    );
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "block", "id": block, "index": [2, 1, 1], "to": [0.8, 0.2, 0.4] }),
    );
    s
}

/// Each block's worst distance from the part of `old` its corners span, a
/// lattice through it mapped into `old`'s parameters by its corners'; and
/// whether those span a box of them.
fn each_block_from(s: &Session, old: &gecko_geom::nurbs::Volume, a: f64) -> Vec<(bool, f64)> {
    let (_, _, volumes) = s.curved();
    let at = positions(s);
    let mut out = Vec::new();
    for hex in s.blocking().hexes() {
        let v = &volumes[&hex.block];
        let c: Vec<[f64; 3]> = hex
            .corners
            .iter()
            .map(|n| param_of(old, at[&(n.get().unwrap() as u64)], a))
            .collect();
        let boxed = (0..3).all(|d| {
            let mut values: Vec<f64> = c.iter().map(|p| p[d]).collect();
            values.sort_by(f64::total_cmp);
            values.dedup();
            values.len() == 2
        });
        let mut worst = 0.0f64;
        let n = 4;
        for i in 0..=n {
            for j in 0..=n {
                for k in 0..=n {
                    let t = [i, j, k].map(|x| x as f64 / n as f64);
                    let corner = [
                        [0.0, 0.0, 0.0],
                        [1.0, 0.0, 0.0],
                        [1.0, 1.0, 0.0],
                        [0.0, 1.0, 0.0],
                        [0.0, 0.0, 1.0],
                        [1.0, 0.0, 1.0],
                        [1.0, 1.0, 1.0],
                        [0.0, 1.0, 1.0],
                    ];
                    let mut p = [0.0; 3];
                    for (q, b) in c.iter().zip(corner) {
                        let w: f64 = (0..3)
                            .map(|d| if b[d] == 1.0 { t[d] } else { 1.0 - t[d] })
                            .product();
                        for d in 0..3 {
                            p[d] += w * q[d];
                        }
                    }
                    worst = worst.max(apart(v.eval(t[0], t[1], t[2]), old.eval(p[0], p[1], p[2])));
                }
            }
        }
        out.push((boxed, worst));
    }
    out
}

#[test]
fn pillowing_a_face_of_a_bent_block_cuts_it_along_an_iso_surface() {
    let mut s = bent_cube();
    let old = s.curved().2.into_values().next().unwrap();
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    let face = faces(&s)[0]["face"].as_u64().unwrap();
    apply(
        &mut s,
        json!({ "op": "pillow", "faces": [{ "face": face, "block": block }] }),
    );
    let each = each_block_from(&s, &old, 1.0 / 3.0);
    assert_eq!(each.len(), 2);
    for (boxed, worst) in each {
        assert!(boxed);
        assert!(worst < 1e-12, "{worst}");
    }
}

#[test]
fn pillowing_a_bent_block_all_round_keeps_its_skin_and_its_core_exactly() {
    let mut s = bent_cube();
    let old = s.curved().2.into_values().next().unwrap();
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    apply(&mut s, json!({ "op": "pillow_blocks", "blocks": [block] }));
    let each = each_block_from(&s, &old, 1.0 / 3.0);
    assert_eq!(each.len(), 7);
    // The core is the middle of the old block, exactly; the six round it
    // are not boxes of its parameters, and are fitted to it.
    let core: Vec<f64> = each.iter().filter(|(b, _)| *b).map(|(_, w)| *w).collect();
    assert_eq!(core.len(), 1);
    assert!(core[0] < 1e-12, "{}", core[0]);
    let layer = each
        .iter()
        .filter(|(b, _)| !*b)
        .map(|(_, w)| *w)
        .fold(0.0, f64::max);
    // A least-squares fit, at degree 3, to the old block over a wedge of
    // it: close, not exact.
    assert!(layer < 2e-3, "{layer}");
    // The old block's skin is the layer's outer faces, exactly where it was.
    let (_, patches, _) = s.curved();
    let at = positions(&s);
    let mut outer = 0;
    for p in patches.values() {
        let c: Vec<[f64; 3]> = p
            .corners
            .iter()
            .map(|n| param_of(&old, at[&(n.get().unwrap() as u64)], 1.0 / 3.0))
            .collect();
        let Some(d) = (0..3).find(|d| {
            c.iter()
                .all(|q| q[*d] == c[0][*d] && (q[*d] == 0.0 || q[*d] == 1.0))
        }) else {
            continue;
        };
        let _ = d;
        outer += 1;
        for i in 0..=5 {
            for j in 0..=5 {
                let (u, v) = (i as f64 / 5.0, j as f64 / 5.0);
                let w = [(1.0 - u) * (1.0 - v), u * (1.0 - v), u * v, (1.0 - u) * v];
                let q = [0, 1, 2].map(|k| (0..4).map(|m| w[m] * c[m][k]).sum::<f64>());
                assert!(apart(p.surface.eval(u, v), old.eval(q[0], q[1], q[2])) < 1e-12);
            }
        }
    }
    assert_eq!(outer, 6);
}

#[test]
fn an_o_grid_along_a_bent_block_keeps_its_core_exactly() {
    let mut s = bent_cube();
    let old = s.curved().2.into_values().next().unwrap();
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    let face = faces(&s)[0]["face"].as_u64().unwrap();
    apply(
        &mut s,
        json!({ "op": "pillow_chord", "face": face, "block": block }),
    );
    let each = each_block_from(&s, &old, 1.0 / 3.0);
    assert_eq!(each.len(), 5);
    let core: Vec<f64> = each.iter().filter(|(b, _)| *b).map(|(_, w)| *w).collect();
    assert_eq!(core.len(), 1);
    assert!(core[0] < 1e-12, "{}", core[0]);
    let layer = each
        .iter()
        .filter(|(b, _)| !*b)
        .map(|(_, w)| *w)
        .fold(0.0, f64::max);
    assert!(layer < 2e-3, "{layer}");
}

#[test]
fn pillowing_the_boxed_cylinder_keeps_its_core_in_the_old_block() {
    let mut s = rimmed();
    let old = s.curved().2.into_values().next().unwrap();
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    apply(&mut s, json!({ "op": "pillow_blocks", "blocks": [block] }));
    assert_eq!(s.blocking().hexes().len(), 7);
    // The core: the middle third of the old block each way. Its faces are
    // on the old block's iso-surfaces at a third and two thirds — not to
    // the bit, as they are in a block of polynomials: the pieces of a
    // block beside the rims are rational, and each face of the core is
    // laid over its sides at their own parameters, which a rational piece
    // does not keep. So the measure is the distance to the iso-surface,
    // not to the point of it at the same parameter.
    let (_, patches, _) = s.curved();
    let core = s
        .blocking()
        .hexes()
        .into_iter()
        .find(|h| h.block.get() == Some(block as u32))
        .unwrap();
    let mut worst = 0.0f64;
    for f in core.faces {
        let patch = &patches[&f];
        let middle = patch.surface.eval(0.5, 0.5);
        let mut iso = (f64::INFINITY, 0, 0.0);
        for d in 0..3 {
            for t in [1.0 / 3.0, 2.0 / 3.0] {
                let gap = to_iso(&old, d, t, middle);
                if gap < iso.0 {
                    iso = (gap, d, t);
                }
            }
        }
        for i in 0..=6 {
            for j in 0..=6 {
                let x = patch.surface.eval(i as f64 / 6.0, j as f64 / 6.0);
                worst = worst.max(to_iso(&old, iso.1, iso.2, x));
            }
        }
    }
    assert!(worst < 2e-4, "{worst}");
    // And the copies left on the rims are on the circle.
    for p in positions(&s).values() {
        if p[2].abs() < 1e-9 || (p[2] - 2.0).abs() < 1e-9 {
            assert!((p[0].hypot(p[1]) - 1.0).abs() < 1e-9, "{p:?}");
        }
    }
}

/// How far `x` is from `old`'s iso-surface where direction `d` is `t`: the
/// nearest of a grid over it, zoomed in on eight times.
fn to_iso(old: &gecko_geom::nurbs::Volume, d: usize, t: f64, x: [f64; 3]) -> f64 {
    let at = |a: f64, b: f64| {
        let mut q = [0.0; 3];
        let mut free = [a, b].into_iter();
        for (e, slot) in q.iter_mut().enumerate() {
            *slot = if e == d { t } else { free.next().unwrap() };
        }
        old.eval(q[0], q[1], q[2])
    };
    let (mut lo, mut hi) = ([0.0f64, 0.0], [1.0f64, 1.0]);
    let mut best = (f64::INFINITY, [0.5, 0.5]);
    for _ in 0..8 {
        let n = 20;
        for i in 0..=n {
            for j in 0..=n {
                let a = lo[0] + (hi[0] - lo[0]) * i as f64 / n as f64;
                let b = lo[1] + (hi[1] - lo[1]) * j as f64 / n as f64;
                let gap = apart(at(a, b), x);
                if gap < best.0 {
                    best = (gap, [a, b]);
                }
            }
        }
        let w = [(hi[0] - lo[0]) / 5.0, (hi[1] - lo[1]) / 5.0];
        lo = [(best.1[0] - w[0]).max(0.0), (best.1[1] - w[1]).max(0.0)];
        hi = [(best.1[0] + w[0]).min(1.0), (best.1[1] + w[1]).min(1.0)];
    }
    best.0
}

// --- smoothing ------------------------------------------------------------------

/// The worst scaled Jacobian of any cell of any block's control net.
fn worst_net(s: &Session) -> f64 {
    let q: Value = serde_json::from_str(&s.curved_quality_json()).unwrap();
    q["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["net"].as_f64().unwrap())
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn smoothing_a_curved_block_moves_its_control_points_and_keeps_its_skin() {
    let mut s = cube(3);
    let block = blocks(&s)[0]["block"].as_u64().unwrap();
    // An inside control point dragged close to a corner of the net.
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "block", "id": block, "index": [1, 1, 1], "to": [0.05, 0.06, 0.04] }),
    );
    let skin = faces(&s);
    let before = worst_net(&s);
    apply(
        &mut s,
        json!({ "op": "smooth", "rounds": 20, "share": 0.5 }),
    );
    let after = worst_net(&s);
    assert!(after > before + 0.1, "{before} → {after}");
    // A lone block's faces are all on its boundary, which follows nothing:
    // held, as the nodes on it are.
    for f in &skin {
        let name = f["face"].as_u64().unwrap();
        for (p, q) in points(&named(&faces(&s), "face", name)["control"])
            .iter()
            .zip(points(&f["control"]))
        {
            assert!(apart(*p, q) < 1e-12);
        }
    }
}

#[test]
fn smoothing_glued_curved_blocks_moves_the_face_between_them() {
    let mut s = Session::new().unwrap();
    for x in [0.0, 1.0] {
        apply(
            &mut s,
            json!({ "op": "create_cube", "origin": [x, 0.0, 0.0], "size": 1.0 }),
        );
    }
    let all: Vec<Value> = serde_json::from_str(&s.faces_json()).unwrap();
    let pair: Vec<u64> = all
        .iter()
        .filter(|f| (point(&f["center"])[0] - 1.0).abs() < 1e-12)
        .map(|f| f["id"].as_u64().unwrap())
        .collect();
    assert_eq!(pair.len(), 2, "{all:?}");
    apply(
        &mut s,
        json!({ "op": "glue_faces", "first": pair[0], "second": pair[1] }),
    );
    apply(&mut s, json!({ "op": "set_degree", "degree": 3 }));
    // The face between the two bent hard into one of them.
    let middle = faces(&s)
        .into_iter()
        .find(|f| {
            points(&f["control"])
                .iter()
                .all(|p| (p[0] - 1.0).abs() < 1e-12)
        })
        .unwrap();
    let was = control(&middle, 1, 1);
    apply(
        &mut s,
        json!({ "op": "move_control", "cell": "face", "id": middle["face"], "index": [1, 1], "to": [was[0] + 0.6, was[1], was[2]] }),
    );
    let before = worst_net(&s);
    apply(
        &mut s,
        json!({ "op": "smooth", "rounds": 20, "share": 0.5 }),
    );
    let after = worst_net(&s);
    assert!(after > before + 0.1, "{before} → {after}");
    let now = named(&faces(&s), "face", middle["face"].as_u64().unwrap()).clone();
    // Back towards the plane between the two cubes.
    assert!(
        control(&now, 1, 1)[0] < was[0] + 0.3,
        "{:?}",
        control(&now, 1, 1)
    );
}
