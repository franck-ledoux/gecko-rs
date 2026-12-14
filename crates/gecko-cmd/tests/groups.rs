//! Groups of blocks: what they carry, and what carries them.

use gecko_cmd::{Command, Session};

fn stats(s: &Session) -> serde_json::Value {
    serde_json::from_str(&s.stats_json()).unwrap()
}

fn groups(s: &Session) -> Vec<serde_json::Value> {
    serde_json::from_str(&s.groups_json()).unwrap()
}

fn blocks(s: &Session) -> Vec<u32> {
    serde_json::from_str::<Vec<serde_json::Value>>(&s.blocks_json())
        .unwrap()
        .into_iter()
        .map(|b| b["id"].as_u64().unwrap() as u32)
        .collect()
}

/// Two cubes side by side, not glued: two blocks to put in groups.
fn pair() -> Session {
    let mut s = Session::new().unwrap();
    for at in [0.0, 2.0] {
        s.apply(Command::CreateCube {
            origin: [at, 0.0, 0.0],
            size: 1.0,
        })
        .expect("a cube");
    }
    s
}

#[test]
fn a_group_is_made_by_naming_it_and_found_by_the_same_name() {
    // Create-or-find: a script that says the same name twice means one
    // group both times, and the interface has nowhere sensible to put the
    // difference.
    let mut s = pair();
    let all = blocks(&s);

    let out = s
        .apply(Command::Group {
            name: "fluid".to_string(),
            blocks: vec![all[0]],
            written: Some(true),
            entities: Default::default(),
        })
        .expect("a group");
    assert!(out.message.contains("fluid"), "{}", out.message);
    assert_eq!(groups(&s).len(), 1);
    assert_eq!(groups(&s)[0]["blocks"], 1);

    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: vec![all[1]],
        written: Some(true),
        entities: Default::default(),
    })
    .unwrap();
    assert_eq!(groups(&s).len(), 1, "the same name is the same group");
    assert_eq!(groups(&s)[0]["blocks"], 2);

    // And a block can be in several at once.
    s.apply(Command::Group {
        name: "inlet".to_string(),
        blocks: vec![all[0]],
        written: Some(false),
        entities: Default::default(),
    })
    .unwrap();
    assert_eq!(groups(&s).len(), 2);
    assert_eq!(groups(&s)[1]["written"], false);
}

#[test]
fn a_name_nobody_gave_is_refused_rather_than_guessed() {
    let mut s = pair();
    let all = blocks(&s);
    for bad in [
        Command::Ungroup {
            name: "fluid".to_string(),
            blocks: vec![all[0]],
            entities: Default::default(),
        },
        Command::RenameGroup {
            name: "fluid".to_string(),
            to: "solid".to_string(),
        },
        Command::DropGroup {
            name: "fluid".to_string(),
        },
    ] {
        let said = s.apply(bad).expect_err("no such group").to_string();
        assert!(said.contains("fluid"), "{said}");
    }

    // Nor a group with no name to ask for it by.
    let said = s
        .apply(Command::Group {
            name: "   ".to_string(),
            blocks: vec![],
            written: Some(true),
            entities: Default::default(),
        })
        .expect_err("unnamed")
        .to_string();
    assert!(said.contains("called something"), "{said}");
}

#[test]
fn cutting_a_block_puts_both_halves_in_what_it_was_in() {
    // The reason membership lives on the block's own attribute: the map
    // carries it through its operations, and nothing has to remember to.
    let mut s = pair();
    let all = blocks(&s);
    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: vec![all[0]],
        written: Some(true),
        entities: Default::default(),
    })
    .unwrap();

    let edge = serde_json::from_str::<Vec<serde_json::Value>>(&s.edges_json()).unwrap()[0]["id"]
        .as_u64()
        .unwrap() as u32;
    s.apply(Command::SplitSheet { edge, at: 0.5 })
        .expect("a cut");

    assert_eq!(stats(&s)["blocks"], 3, "one of the two became two");
    assert_eq!(groups(&s)[0]["blocks"], 2, "and both halves are in it");
}

#[test]
fn taking_a_block_out_leaves_the_group_and_dropping_the_group_leaves_the_blocks() {
    let mut s = pair();
    let all = blocks(&s);
    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: all.clone(),
        written: Some(true),
        entities: Default::default(),
    })
    .unwrap();
    assert_eq!(groups(&s)[0]["blocks"], 2);

    s.apply(Command::Ungroup {
        name: "fluid".to_string(),
        blocks: vec![all[0]],
        entities: Default::default(),
    })
    .expect("out of it");
    assert_eq!(groups(&s)[0]["blocks"], 1, "the group is still there");
    assert_eq!(stats(&s)["blocks"], 2, "and so are the blocks");

    s.apply(Command::DropGroup {
        name: "fluid".to_string(),
    })
    .expect("dropped");
    assert!(groups(&s).is_empty(), "the group is gone");
    assert_eq!(stats(&s)["blocks"], 2, "the blocks are not");
}

#[test]
fn renaming_touches_no_block_and_refuses_a_name_in_use() {
    let mut s = pair();
    let all = blocks(&s);
    for (name, block) in [("fluid", all[0]), ("solid", all[1])] {
        s.apply(Command::Group {
            name: name.to_string(),
            blocks: vec![block],
            written: Some(true),
            entities: Default::default(),
        })
        .unwrap();
    }

    let said = s
        .apply(Command::RenameGroup {
            name: "fluid".to_string(),
            to: "solid".to_string(),
        })
        .expect_err("that name is taken")
        .to_string();
    assert!(said.contains("already called"), "{said}");

    s.apply(Command::RenameGroup {
        name: "fluid".to_string(),
        to: "water".to_string(),
    })
    .expect("renamed");
    let now = groups(&s);
    assert_eq!(now[0]["name"], "water");
    assert_eq!(now[0]["blocks"], 1, "its blocks did not move");
}

#[test]
fn a_group_comes_back_with_an_undo() {
    let mut s = pair();
    let all = blocks(&s);
    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: all,
        written: Some(true),
        entities: Default::default(),
    })
    .unwrap();
    s.apply(Command::DropGroup {
        name: "fluid".to_string(),
    })
    .unwrap();
    assert!(groups(&s).is_empty());

    // The name and the membership go back together: they live in two
    // places and one without the other is a group nobody can ask for.
    s.apply(Command::Undo).expect("an undo");
    assert_eq!(groups(&s).len(), 1);
    assert_eq!(groups(&s)[0]["blocks"], 2);
}

#[test]
fn the_mesh_carries_a_column_per_written_group() {
    let mut s = pair();
    let all = blocks(&s);
    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: vec![all[0]],
        written: Some(true),
        entities: Default::default(),
    })
    .unwrap();
    // A group somebody made to look at part of the model is not part of
    // the model: it stays out of the file.
    s.apply(Command::Group {
        name: "today".to_string(),
        blocks: vec![all[1]],
        written: Some(false),
        entities: Default::default(),
    })
    .unwrap();
    s.apply(Command::Mesh { segments: 2 }).expect("a mesh");

    let file = s.mesh_vtk().expect("a file");
    assert!(file.contains("SCALARS fluid int 1"), "{file}");
    assert!(!file.contains("today"), "a temporary group is not written");

    // Eight cells a block, and the first block's eight are the ones in it.
    let column: Vec<&str> = file
        .split("SCALARS fluid int 1\nLOOKUP_TABLE default\n")
        .nth(1)
        .expect("the column")
        .lines()
        .take(16)
        .collect();
    assert_eq!(column.iter().filter(|x| **x == "1").count(), 8);
    assert_eq!(column.iter().filter(|x| **x == "0").count(), 8);
}

#[test]
fn a_session_writes_its_groups_down_as_lua() {
    let mut s = pair();
    let all = blocks(&s);
    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: vec![all[0]],
        written: Some(true),
        entities: Default::default(),
    })
    .unwrap();
    s.apply(Command::Group {
        name: "today".to_string(),
        blocks: vec![all[1]],
        written: Some(false),
        entities: Default::default(),
    })
    .unwrap();
    s.apply(Command::RenameGroup {
        name: "today".to_string(),
        to: "tomorrow".to_string(),
    })
    .unwrap();

    let script = s.script();
    assert!(script.contains(r#"gecko.group("fluid", {"#), "{script}");
    assert!(script.contains("written = false"), "{script}");
    assert!(
        script.contains(r#"gecko.rename_group("today", "tomorrow")"#),
        "{script}"
    );
}

#[test]
fn saying_written_again_changes_it_and_saying_nothing_leaves_it() {
    // The box in the band, which could be ticked and not unticked: the
    // command is create-or-find, and finding one used to ignore what it
    // was told about the mesh. Naming **no** blocks is how the band says
    // only that, so an empty list is not an error either.
    let mut s = pair();
    let all = blocks(&s);
    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: vec![all[0]],
        written: None,
        entities: Default::default(),
    })
    .unwrap();
    assert_eq!(groups(&s)[0]["written"], true, "written unless it says so");

    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: vec![],
        written: Some(false),
        entities: Default::default(),
    })
    .expect("said, so set");
    assert_eq!(groups(&s)[0]["written"], false);
    assert_eq!(groups(&s)[0]["blocks"], 1, "and no block moved");

    // And a plain `group(name, blocks)` leaves it alone: adding a block to
    // a group somebody made for looking at the model must not quietly
    // write it into the file.
    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: vec![all[1]],
        written: None,
        entities: Default::default(),
    })
    .unwrap();
    assert_eq!(groups(&s)[0]["written"], false, "still not written");
    assert_eq!(groups(&s)[0]["blocks"], 2);
}

#[test]
fn a_block_name_is_checked_as_a_block() {
    // The trap this is here for: a block's name and a node's are both
    // small numbers, so checking a block against the nodes passes for the
    // wrong reason and fails for a worse one. Cut once so there are three
    // blocks and plenty of nodes, then name a block that cannot exist.
    let mut s = pair();
    let edge = serde_json::from_str::<Vec<serde_json::Value>>(&s.edges_json()).unwrap()[0]["id"]
        .as_u64()
        .unwrap() as u32;
    s.apply(Command::SplitSheet { edge, at: 0.5 }).unwrap();
    let highest = blocks(&s).into_iter().max().expect("a block");

    let said = s
        .apply(Command::Group {
            name: "fluid".to_string(),
            blocks: vec![highest + 50],
            written: None,
            entities: Default::default(),
        })
        .expect_err("no such block")
        .to_string();
    assert!(said.contains("block"), "{said}");
    assert!(groups(&s).is_empty(), "and nothing was made");
}

#[test]
fn the_nodes_buffer_carries_the_masks_the_view_carries() {
    // A mask of nought is the same whichever encoder got it wrong, so the
    // agreement is only worth asserting where something is grouped — and
    // where something else is not, which is what `loose` answers.
    let mut s = pair();
    let all = blocks(&s);
    s.apply(Command::Group {
        name: "fluid".to_string(),
        blocks: vec![all[0]],
        written: Some(true),
        entities: Default::default(),
    })
    .unwrap();

    let v = gecko_cmd::ViewBuffer::of(s.blocking(), None);
    let n = gecko_cmd::NodeBuffer::of(s.blocking(), Some(v.center));
    assert_eq!(n.groups_lo, v.node_groups_lo);
    assert_eq!(n.groups_hi, v.node_groups_hi);
    assert_eq!(n.loose, v.node_loose);
    assert_eq!(n.names, v.names);
    assert_eq!(n.positions, v.positions);

    // Eight corners in the group, eight on the cube that is in none.
    assert_eq!(n.groups_lo.iter().filter(|m| **m == 1).count(), 8);
    assert_eq!(n.loose.iter().sum::<u32>(), 8);
}

/// The ell and the square side by side: entities of a geometry to group.
fn model() -> Session {
    let path = format!(
        "{}/../gecko-geom/tests/data/frame_ell_square.msh",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut s = Session::new().unwrap();
    s.apply(Command::LoadGeometry {
        msh: std::fs::read_to_string(path).unwrap(),
        name: "ell_square".to_string(),
    })
    .unwrap();
    s
}

fn entities(g: &serde_json::Value) -> Vec<(i64, i64)> {
    g["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["dim"].as_i64().unwrap(), e["tag"].as_i64().unwrap()))
        .collect()
}

#[test]
fn a_group_holds_entities_of_the_geometry_too() {
    // To hide part of the model while working on the rest: surfaces,
    // curves and corners by tag, in a group with no block at all.
    let mut s = model();
    let out = s
        .apply(Command::Group {
            name: "aside".to_string(),
            blocks: vec![],
            written: Some(false),
            entities: gecko_cmd::Entities {
                surfaces: vec![2],
                curves: vec![1],
                corners: vec![2, 2],
            },
        })
        .unwrap();
    assert!(
        out.message.contains("3 entities of the geometry"),
        "{}",
        out.message
    );
    assert_eq!(entities(&groups(&s)[0]), vec![(0, 2), (1, 1), (2, 2)]);
    let script = s.script();
    assert!(
        script.contains(
            r#"gecko.group("aside", {}, { written = false, surfaces = {2}, curves = {1}, corners = {2, 2} })"#
        ),
        "{script}"
    );

    // Taken out, one at a time; the group stays.
    s.apply(Command::Ungroup {
        name: "aside".to_string(),
        blocks: vec![],
        entities: gecko_cmd::Entities {
            curves: vec![1],
            ..Default::default()
        },
    })
    .unwrap();
    assert_eq!(entities(&groups(&s)[0]), vec![(0, 2), (2, 2)]);

    // Nothing of the model is refused, and nothing changes.
    let e = s
        .apply(Command::Group {
            name: "aside".to_string(),
            blocks: vec![],
            written: None,
            entities: gecko_cmd::Entities {
                surfaces: vec![99],
                ..Default::default()
            },
        })
        .unwrap_err();
    assert!(e.to_string().contains("99"), "{e}");
    assert_eq!(entities(&groups(&s)[0]), vec![(0, 2), (2, 2)]);

    // Merged, a surface is the merge, as the picture draws it.
    s.apply(Command::Merge {
        dim: 2,
        tags: vec![1, 2],
    })
    .unwrap();
    let held = entities(&groups(&s)[0]);
    assert!(held.contains(&(2, -1)), "{held:?}");
}
