//! Growing a block out of a face.

use gecko_core::{cube_corners, Blocking, BlockingError, CellId};

fn cube() -> Blocking {
    let mut b = Blocking::new().expect("a map");
    b.add_block(cube_corners([0.0, 0.0, 0.0], 1.0))
        .expect("a cube");
    b
}

/// The face of `block` whose center is nearest `at` — how a test says "the
/// top one" without depending on which name the kernel handed it.
fn face_near(blocking: &Blocking, at: [f64; 3]) -> (CellId, CellId) {
    let sides = blocking.block_faces();
    let middle = |s: &gecko_core::BlockFace| {
        let mut c = [0.0; 3];
        for n in s.nodes {
            let p = blocking.position(n).unwrap();
            for k in 0..3 {
                c[k] += p[k] / 4.0;
            }
        }
        c
    };
    let best = sides
        .iter()
        .min_by(|a, b| {
            let d = |s: &gecko_core::BlockFace| {
                let c = middle(s);
                (0..3).map(|k| (c[k] - at[k]).powi(2)).sum::<f64>()
            };
            d(a).partial_cmp(&d(b)).unwrap()
        })
        .expect("a face");
    (best.face, best.block)
}

fn heights(blocking: &Blocking) -> Vec<f64> {
    let mut all: Vec<f64> = blocking
        .nodes()
        .map(|(_, p)| (p[2] * 1e9).round() / 1e9)
        .collect();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    all.dedup();
    all
}

#[test]
fn a_face_grows_a_block_along_its_own_normal() {
    let mut b = cube();
    let (face, block) = face_near(&b, [0.5, 0.5, 1.0]);
    let grown = b.extrude_face(face, block, 2.0).expect("a block");

    // Two blocks sharing a face: the same counts gluing two cubes gives.
    assert_eq!(
        (b.nb_nodes(), b.nb_edges(), b.nb_faces(), b.nb_blocks()),
        (12, 20, 11, 2)
    );
    assert_ne!(grown, block);
    // The new one reaches exactly `height` along the normal, and the face it
    // came from has not moved.
    assert_eq!(heights(&b), vec![0.0, 1.0, 3.0]);
}

#[test]
fn it_grows_outwards_whichever_face_is_picked() {
    // The normal is the face's own, so the bottom grows downwards and a side
    // sideways. A single sign error would send one of them into the block.
    for (at, axis, want) in [
        ([0.5, 0.5, 0.0], 2, -1.0),
        ([0.5, 0.5, 1.0], 2, 2.0),
        ([0.0, 0.5, 0.5], 0, -1.0),
        ([1.0, 0.5, 0.5], 0, 2.0),
        ([0.5, 0.0, 0.5], 1, -1.0),
        ([0.5, 1.0, 0.5], 1, 2.0),
    ] {
        let mut b = cube();
        let (face, block) = face_near(&b, at);
        b.extrude_face(face, block, 1.0).expect("a block");

        let reach = b
            .nodes()
            .map(|(_, p)| p[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        let least = b
            .nodes()
            .map(|(_, p)| p[axis])
            .fold(f64::INFINITY, f64::min);
        let got = if want > 0.0 { reach } else { least };
        assert!((got - want).abs() < 1e-9, "grew to {got}, wanted {want}");
        assert_eq!(b.nb_blocks(), 2);
    }
}

#[test]
fn the_new_block_is_welded_rather_than_merely_resting_against_it() {
    // Eleven faces, not twelve: the shared one is one face, which is the
    // whole difference between a weld and two blocks in the same place.
    let mut b = cube();
    let (face, block) = face_near(&b, [0.5, 0.5, 1.0]);
    b.extrude_face(face, block, 0.5).unwrap();
    assert_eq!(b.nb_faces(), 11);
    assert_eq!(b.nb_nodes(), 12);

    // And the weld moved nothing: the four corners it was built on are
    // exactly where they were, not averaged halfway to anywhere.
    let corners: Vec<_> = b
        .nodes()
        .filter(|(_, p)| (p[2] - 1.0).abs() < 1e-9)
        .collect();
    assert_eq!(corners.len(), 4);
}

#[test]
fn one_extrusion_can_be_grown_on_another() {
    let mut b = cube();
    let (face, block) = face_near(&b, [0.5, 0.5, 1.0]);
    let second = b.extrude_face(face, block, 1.0).expect("a second");
    let (top, _) = face_near(&b, [0.5, 0.5, 2.0]);
    b.extrude_face(top, second, 1.0).expect("a third");

    assert_eq!(b.nb_blocks(), 3);
    assert_eq!(heights(&b), vec![0.0, 1.0, 2.0, 3.0]);
}

#[test]
fn a_face_inside_the_model_has_nothing_to_grow_into() {
    let mut b = cube();
    let (face, block) = face_near(&b, [0.5, 0.5, 1.0]);
    b.extrude_face(face, block, 1.0).unwrap();

    // That face now has a block on each side.
    let (shared, side) = face_near(&b, [0.5, 0.5, 1.0]);
    let refused = b.extrude_face(shared, side, 1.0).expect_err("inside");
    assert!(
        matches!(refused, BlockingError::NotOnTheSurface(f) if f == shared),
        "{refused:?}"
    );
    assert_eq!(b.nb_blocks(), 2, "and nothing was built");
}

#[test]
fn a_distance_that_is_not_a_distance_is_refused() {
    for height in [0.0, f64::NAN, f64::INFINITY] {
        let mut b = cube();
        let (face, block) = face_near(&b, [0.5, 0.5, 1.0]);
        let refused = b
            .extrude_face(face, block, height)
            .expect_err("no distance");
        assert!(
            matches!(refused, BlockingError::BadHeight(_)),
            "{refused:?}"
        );
        assert_eq!(b.nb_blocks(), 1);
    }
}

#[test]
fn a_face_of_a_block_will_not_grow_into_it() {
    // The other side of a face of a block is the block. Growing that way
    // would lay a second block inside the first and weld the two along a
    // face they are both behind — and the refusal says so, rather than
    // calling a direction a bad distance.
    //
    // A face of a **patch** is the other case, and grows either way: see
    // the patches suite.
    let mut b = cube();
    let (face, block) = face_near(&b, [0.5, 0.5, 1.0]);
    let refused = b
        .extrude_face(face, block, -1.0)
        .expect_err("into the block");
    assert!(matches!(refused, BlockingError::Inwards(_)), "{refused:?}");
    assert!(
        refused.to_string().contains("either way"),
        "and it says where the other case is: {refused}"
    );
    assert_eq!(b.nb_blocks(), 1);
}

#[test]
fn a_face_that_is_not_on_that_block_says_so() {
    let mut b = cube();
    b.add_block(cube_corners([5.0, 0.0, 0.0], 1.0)).unwrap();
    let (face, _) = face_near(&b, [0.5, 0.5, 1.0]);
    let (_, other) = face_near(&b, [5.5, 0.5, 1.0]);

    let refused = b.extrude_face(face, other, 1.0).expect_err("not its face");
    assert!(
        matches!(refused, BlockingError::FaceNotOnBlock(f, bl) if f == face && bl == other),
        "{refused:?}"
    );
}

#[test]
fn the_face_it_welds_to_is_known_rather_than_looked_for() {
    // The new block is built here, so which of its six faces sits on the old
    // one is a fact about the construction, not a question to answer by
    // comparing positions. A flat extrusion — one whose far face is barely
    // clear of the near one — would defeat any answer found by looking.
    let mut b = cube();
    let (face, block) = face_near(&b, [0.5, 0.5, 1.0]);
    b.extrude_face(face, block, 1.0e-6)
        .expect("a very thin block");
    assert_eq!(b.nb_blocks(), 2);
    assert_eq!(b.nb_faces(), 11);
    assert_eq!(b.nb_nodes(), 12);
}

/// Growing out of several faces at once.
mod together {
    use super::*;

    #[test]
    fn two_faces_that_meet_raise_two_blocks_welded_along_the_edge_they_share() {
        let mut b = cube();
        // The top and one side: they meet along an edge of the cube.
        let top = face_near(&b, [0.5, 0.5, 1.0]);
        let side = face_near(&b, [1.0, 0.5, 0.5]);
        assert_ne!(top.0, side.0, "two different faces");

        let made = b.extrude_faces(&[top, side], 1.0).expect("two blocks");
        assert_eq!(made.len(), 2);

        let seen = b.census();
        assert_eq!(seen.blocks, 3, "the cube and the two it raised");
        // Raised separately the two would bring four corners each: 8 + 4 + 4
        // = 16 nodes and 6 + 5 + 5 = 16 faces. Here the shared edge goes up
        // to the **same two places** for both blocks — that is what the
        // mitre is for — and the weld between them then makes the two pairs
        // one pair.
        assert_eq!(seen.nodes, 14, "the raised edge is one edge");
        assert_eq!(seen.faces, 15, "and the two blocks have a face in common");

        // Said the other way round, from the blocks themselves.
        let of =
            |block: CellId| -> Vec<CellId> { b.faces_of(block).iter().map(|s| s.face).collect() };
        let (first, second) = (of(made[0]), of(made[1]));
        let common: Vec<CellId> = first
            .iter()
            .copied()
            .filter(|f| second.contains(f))
            .collect();
        assert_eq!(common.len(), 1, "exactly one face between them");
    }

    #[test]
    fn two_faces_that_do_not_meet_raise_two_blocks_that_do_not_either() {
        let mut b = cube();
        let top = face_near(&b, [0.5, 0.5, 1.0]);
        let bottom = face_near(&b, [0.5, 0.5, 0.0]);

        let made = b.extrude_faces(&[top, bottom], 1.0).expect("two blocks");
        assert_eq!(made.len(), 2);
        let seen = b.census();
        assert_eq!(seen.blocks, 3);
        // Nothing is shared but the cube's own corners: four new ones each.
        assert_eq!(seen.nodes, 16);
        assert_eq!(seen.faces, 16);
    }

    #[test]
    fn one_face_is_the_same_as_growing_from_it_alone() {
        let mut one = cube();
        let mut many = cube();
        let picked = face_near(&one, [0.5, 0.5, 1.0]);
        one.extrude_face(picked.0, picked.1, 1.0).expect("a block");
        many.extrude_faces(&[picked], 1.0).expect("a block");
        assert_eq!(one.census(), many.census());
    }

    #[test]
    fn a_face_already_inside_the_model_has_nowhere_to_grow() {
        let mut b = cube();
        let top = face_near(&b, [0.5, 0.5, 1.0]);
        b.extrude_face(top.0, top.1, 1.0).expect("a block");
        // That face has a block on each side now.
        assert!(matches!(
            b.extrude_faces(&[top], 1.0),
            Err(BlockingError::NotOnTheSurface(_))
        ));
    }

    #[test]
    fn nothing_to_grow_from_and_nowhere_to_grow_are_both_refused() {
        let mut b = cube();
        let top = face_near(&b, [0.5, 0.5, 1.0]);
        assert!(matches!(
            b.extrude_faces(&[], 1.0),
            Err(BlockingError::EmptyPatch)
        ));
        assert!(matches!(
            b.extrude_faces(&[top], 0.0),
            Err(BlockingError::BadHeight(_))
        ));
        assert!(matches!(
            b.extrude_faces(&[top], -1.0),
            Err(BlockingError::Inwards(_))
        ));
    }
}

#[test]
fn the_risen_nodes_are_named_the_same_every_time() {
    // A script replayed has to land where it was written: the nodes an
    // extrusion makes are named in the order they are made, and that order
    // was a hash map's — different in every map, so in every session. The
    // same extrusion, done over and over, has to name every node the same.
    let named = || {
        let mut b = cube();
        let (face, block) = face_near(&b, [0.5, 0.5, 1.0]);
        b.extrude_face(face, block, 1.0).expect("a block");
        let mut all: Vec<(CellId, [f64; 3])> = b.nodes().collect();
        all.sort_by_key(|(id, _)| id.get());
        all
    };
    let first = named();
    for _ in 0..32 {
        assert_eq!(
            named(),
            first,
            "the same extrusion named its nodes otherwise"
        );
    }
}

#[test]
fn a_layer_is_laid_on_a_front_where_its_nodes_go() {
    // The six faces of a cube as the front, every node going out to twice
    // its distance from the centre: a shell of six blocks round it, the
    // eight new nodes shared between them, and its six outer faces the
    // next front — laid on again the same way.
    let mut b = cube();
    let out = |_: CellId, p: [f64; 3]| Some(p.map(|x| 0.5 + (x - 0.5) * 2.0));
    let front: Vec<CellId> = b.block_faces().iter().map(|s| s.face).collect();
    assert_eq!(front.len(), 6);
    let next = b.lay_layer(&front, out).expect("a layer");
    assert_eq!((b.nb_nodes(), b.nb_blocks()), (16, 7));
    assert_eq!(next.len(), 6, "the shell's outer faces");
    b.validate().expect("a valid structure");
    // The outer faces are at the doubled cube, nothing of the old one.
    for face in &next {
        let side = b
            .block_faces()
            .into_iter()
            .find(|s| s.face == *face)
            .expect("the face");
        for n in side.nodes {
            let p = b.position(n).unwrap();
            assert!(
                p.iter()
                    .all(|x| (x + 0.5).abs() < 1e-12 || (x - 1.5).abs() < 1e-12),
                "{p:?}"
            );
        }
    }
    let after = b.lay_layer(&next, out).expect("a second layer");
    assert_eq!((b.nb_nodes(), b.nb_blocks(), after.len()), (24, 13, 6));
    b.validate().expect("a valid structure");

    // Every block the right way out: a positive volume.
    for hex in b.hexes() {
        let p = hex.corners.map(|n| b.position(n).unwrap());
        assert!(
            gecko_core::smoothing::handedness(&p) > 0.0,
            "block {} inside out",
            hex.block
        );
    }

    // A node with nowhere to go is refused, and says which.
    let mut c = cube();
    let front: Vec<CellId> = c.block_faces().iter().map(|s| s.face).collect();
    let refused = c.lay_layer(&front, |_, _| None);
    assert!(
        matches!(refused, Err(BlockingError::NoWayOut(_))),
        "{:?}",
        refused.err()
    );
}

#[test]
fn a_patch_is_laid_on_whichever_way_it_is_wound() {
    // Two quadrangles of a patch, one wound up and one down — as the
    // triangles of a surface leave them — and every node going up: both
    // blocks are laid above, the right way out.
    let mut b = Blocking::new().expect("a map");
    let up = b
        .add_face([
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ])
        .unwrap();
    let down = b
        .add_face([
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
            [2.0, 0.0, 0.0],
        ])
        .unwrap();
    let next = b
        .lay_layer(&[up, down], |_, p| Some([p[0], p[1], p[2] + 1.0]))
        .expect("a layer");
    assert_eq!((b.nb_blocks(), next.len()), (2, 2));
    for hex in b.hexes() {
        let p = hex.corners.map(|n| b.position(n).unwrap());
        assert!(
            gecko_core::smoothing::handedness(&p) > 0.0,
            "block {} inside out",
            hex.block
        );
    }
    b.validate().expect("a valid structure");
}
