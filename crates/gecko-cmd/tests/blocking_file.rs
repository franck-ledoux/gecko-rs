//! A blocking carried from one geometry to the next: loading a geometry
//! keeps the blocks and drops what they were classified on, and a
//! `.gblock` file saves the blocks alone, to be read back over another
//! model.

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

fn load(s: &mut Session, name: &str) -> Value {
    apply(
        s,
        json!({ "op": "load_cad", "gcad": fixture(&format!("gecko-geom/tests/data/{name}")), "name": name }),
    )
}

/// The cylinder, boxed, cut in two, classified; one group, one sheet in
/// seven segments, one node frozen.
fn worked_on_the_cylinder() -> Session {
    let mut s = Session::new().unwrap();
    load(&mut s, "cylinder.gcad");
    apply(&mut s, json!({ "op": "box_geometry", "margin": 0.1 }));
    let edge = s.blocking().edge_names()[0];
    apply(
        &mut s,
        json!({ "op": "split_sheet", "edge": edge.get(), "at": 0.5 }),
    );
    apply(&mut s, json!({ "op": "classify", "tolerance": 0.2 }));
    let block = s.blocking().blocks()[0];
    apply(
        &mut s,
        json!({ "op": "group", "name": "inner", "blocks": [block.get()] }),
    );
    let edge = s.blocking().edge_names()[0];
    apply(
        &mut s,
        json!({ "op": "set_segments", "edge": edge.get(), "segments": 7 }),
    );
    let node = s.blocking().node_names()[0];
    apply(
        &mut s,
        json!({ "op": "freeze_node", "nodes": [node.get()], "frozen": true }),
    );
    assert!(s.blocking().any_classified(), "the box was classified");
    s
}

#[test]
fn a_new_geometry_keeps_the_blocks_on_nothing() {
    let mut s = worked_on_the_cylinder();
    let before = s.blocking_file();
    let reply = load(&mut s, "sphere.gcad");
    let said = reply["outcome"]["message"].as_str().unwrap();
    assert!(
        said.contains("the 2 blocks kept, on nothing — classify again"),
        "{said}"
    );
    assert_eq!(s.blocking().nb_blocks(), 2);
    assert!(!s.blocking().any_classified());
    assert!(s.composites().is_empty());
    // Nothing else about the blocks has changed: segments, group, frozen
    // node, positions.
    assert_eq!(s.blocking_file(), before);

    // And classified again onto the new one.
    apply(&mut s, json!({ "op": "classify", "tolerance": 0.2 }));
    assert!(s.blocking().any_classified());

    // Undone twice: the cylinder back, and the blocks on it.
    apply(&mut s, json!({ "op": "undo" }));
    apply(&mut s, json!({ "op": "undo" }));
    assert!(s.blocking().any_classified());
    assert_eq!(
        s.geometry().unwrap().surfaces().len(),
        3,
        "the cylinder's wall, top and bottom"
    );
}

#[test]
fn clearing_the_geometry_keeps_the_blocks_on_nothing() {
    let mut s = worked_on_the_cylinder();
    let reply = apply(&mut s, json!({ "op": "clear_geometry" }));
    assert_eq!(
        reply["outcome"]["message"],
        "geometry cleared; the 2 blocks kept, on nothing — classify again"
    );
    assert!(!s.blocking().any_classified());
    assert_eq!(s.blocking().nb_blocks(), 2);
}

#[test]
fn a_geometry_loaded_first_says_nothing_of_blocks() {
    let mut s = Session::new().unwrap();
    let reply = load(&mut s, "sphere.gcad");
    let said = reply["outcome"]["message"].as_str().unwrap();
    assert!(!said.contains("kept"), "{said}");
}

#[test]
fn a_saved_blocking_reads_back_over_another_geometry() {
    let mut s = worked_on_the_cylinder();
    apply(&mut s, json!({ "op": "set_degree", "degree": 2 }));
    let file = s.blocking_file();
    // Nothing of the geometry in it.
    assert!(!file.contains("\"on\""), "{file}");
    assert!(file.contains("\"gecko_blocking\": 1"), "{file}");
    assert!(file.contains("\"segments\":7"), "{file}");

    let mut t = Session::new().unwrap();
    load(&mut t, "sphere.gcad");
    let reply = apply(
        &mut t,
        json!({ "op": "load_blocking", "gblock": file, "name": "cylinder.gblock" }),
    );
    assert_eq!(
        reply["outcome"]["message"],
        format!(
            "cylinder.gblock loaded — 2 blocks, {} nodes, on nothing: classify them onto the \
             geometry",
            s.blocking().nb_nodes()
        )
    );
    assert_eq!(
        reply["outcome"]["script"],
        "gecko.load_blocking(\"cylinder.gblock\")"
    );
    assert!(!t.blocking().any_classified());
    assert_eq!(t.degree(), 2);
    let groups: Value = serde_json::from_str(&t.groups_json()).unwrap();
    assert_eq!(groups[0]["name"], "inner");
    assert_eq!(groups[0]["blocks"], 1);
    // Written again, the same file: nothing lost on the way.
    assert_eq!(t.blocking_file(), file);
    // The geometry stayed, and the blocks go onto it.
    assert_eq!(t.geometry().unwrap().surfaces().len(), 1);
    apply(&mut t, json!({ "op": "classify", "tolerance": 0.2 }));
    assert!(t.blocking().any_classified());

    // Undone, the blocking before it: none.
    apply(&mut t, json!({ "op": "undo" }));
    apply(&mut t, json!({ "op": "undo" }));
    assert_eq!(t.blocking().nb_blocks(), 0);
}

#[test]
fn a_broken_blocking_file_is_refused_and_changes_nothing() {
    let mut s = worked_on_the_cylinder();
    let before = s.blocking_file();
    for (text, says) in [
        ("not json", "is not a block structure"),
        (
            r#"{"gecko_blocking": 9, "nodes": []}"#,
            "it is of version 9 and this gecko reads version 1",
        ),
        (
            r#"{"gecko_blocking": 1, "nodes": [[0,0,0]], "blocks": [[0,1,2,3,4,5,6,7]]}"#,
            "there is no node 1",
        ),
    ] {
        let reply: Value = serde_json::from_str(&s.apply_json(
            &json!({ "op": "load_blocking", "gblock": text, "name": "bad.gblock" }).to_string(),
        ))
        .unwrap();
        assert_eq!(reply["ok"], false, "{text}");
        let error = reply["error"].as_str().unwrap();
        assert!(error.contains(says), "{text}: {error}");
        assert!(
            error.contains("bad.gblock is not a block structure: "),
            "{error}"
        );
    }
    assert_eq!(s.blocking_file(), before);
    assert!(s.blocking().any_classified());
}
