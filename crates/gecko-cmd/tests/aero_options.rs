//! The per-layer options of an aero blocking: what a script reads, and
//! what one says back.

use gecko_cmd::{script, Command, PerLayer};

fn read(json: &str) -> Command {
    serde_json::from_str(json).unwrap()
}

#[test]
fn a_number_is_every_layer_and_a_list_one_each() {
    let one = read(
        r#"{"op":"aero_block","vehicle":[1],"far":[2],"first":0.1,"wall":0.002,"segments":6}"#,
    );
    let each = read(
        r#"{"op":"aero_block","vehicle":[1],"far":[2],"first":0.1,"wall":[0.002,0.05],"segments":[8,2,3]}"#,
    );
    let (
        Command::AeroBlock {
            wall: w1,
            segments: s1,
            ..
        },
        Command::AeroBlock {
            wall: w2,
            segments: s2,
            ..
        },
    ) = (&one, &each)
    else {
        panic!("not an aero blocking")
    };
    assert_eq!(*w1, Some(PerLayer::All(0.002)));
    assert_eq!(*s1, Some(PerLayer::All(6)));
    assert_eq!(*w2, Some(PerLayer::Each(vec![0.002, 0.05])));
    assert_eq!(*s2, Some(PerLayer::Each(vec![8, 2, 3])));
    let (w1, w2, s2) = (
        w1.clone().unwrap(),
        w2.clone().unwrap(),
        s2.clone().unwrap(),
    );
    assert_eq!((w1.of(1), w1.of(3)), (Some(0.002), Some(0.002)));
    assert_eq!((w2.of(2), w2.of(3)), (Some(0.05), None));
    assert_eq!(s2.of(3), Some(3));
    // And written back as they were read.
    assert!(
        script::line(&one).ends_with(", wall = 0.002, segments = 6 }"),
        "{}",
        script::line(&one)
    );
    assert!(
        script::line(&each).ends_with(", wall = {0.002, 0.05}, segments = {8, 2, 3} }"),
        "{}",
        script::line(&each)
    );
}

#[test]
fn a_plane_of_symmetry_is_read_and_written_back() {
    let half =
        read(r#"{"op":"aero_block","vehicle":[4,5],"far":[1],"first":0.05,"symmetry":[2,3]}"#);
    let Command::AeroBlock { symmetry, .. } = &half else {
        panic!("not an aero blocking")
    };
    assert_eq!(symmetry, &vec![2, 3]);
    assert!(
        script::line(&half).ends_with(", symmetry = {2, 3} }"),
        "{}",
        script::line(&half)
    );
    // Left out, there is none, and none is written.
    let whole = read(r#"{"op":"aero_block","vehicle":[1],"far":[2],"first":0.1}"#);
    assert!(
        !script::line(&whole).contains("symmetry"),
        "{}",
        script::line(&whole)
    );
}
