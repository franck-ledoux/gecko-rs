//! Where a sheet can end, and how it goes on through the blocks where it
//! cannot: as straight as it can.

use gecko_core::ids::CellId;
use gecko_core::{cube_corners, Blocking, BlockingError};

/// A box from `low`, `size` along each axis.
fn brick(b: &mut Blocking, low: [f64; 3], size: [f64; 3]) -> CellId {
    let corners = cube_corners([0.0; 3], 1.0).map(|p| [0, 1, 2].map(|k| low[k] + p[k] * size[k]));
    b.add_block(corners).unwrap()
}

/// The face of `block` whose corners all sit at `value` on `axis`.
fn face_of(b: &Blocking, block: CellId, axis: usize, value: f64) -> CellId {
    b.block_faces()
        .into_iter()
        .find(|s| {
            s.block == block
                && s.nodes
                    .iter()
                    .all(|n| (b.position(*n).unwrap()[axis] - value).abs() < 1e-9)
        })
        .expect("a face there")
        .face
}

/// An L: a foot of two bricks side by side, 1 wide and `tall` high, and a
/// unit cube standing on the left one.
fn l_shape(tall: f64) -> (Blocking, [CellId; 3]) {
    let mut b = Blocking::new().unwrap();
    let left = brick(&mut b, [0.0, 0.0, 0.0], [1.0, 1.0, tall]);
    let right = brick(&mut b, [1.0, 0.0, 0.0], [1.0, 1.0, tall]);
    let tower = brick(&mut b, [0.0, 0.0, tall], [1.0, 1.0, 1.0]);
    let (l, r) = (face_of(&b, left, 0, 1.0), face_of(&b, right, 0, 1.0));
    b.glue_onto(l, r).unwrap();
    let (l, t) = (face_of(&b, left, 2, tall), face_of(&b, tower, 2, tall));
    b.glue_onto(l, t).unwrap();
    // Gluing renames nothing that matters here, but the blocks are read
    // again: their faces did change.
    let blocks = b.blocks();
    (b, [blocks[0], blocks[1], blocks[2]])
}

/// The edge of `face` all of whose points satisfy `at`.
fn edge_of(b: &Blocking, face: CellId, at: impl Fn([f64; 3]) -> bool) -> CellId {
    let (_, edges) = b.face_cells(face).unwrap();
    edges
        .into_iter()
        .find(|e| {
            let (p, q) = b.edge_ends(*e).unwrap();
            at(b.position(p).unwrap()) && at(b.position(q).unwrap())
        })
        .expect("such an edge")
}

#[test]
fn along_the_floor_of_the_step_the_sheet_goes_straight_on_under_the_tower() {
    // The floor of the step meets the tower in a concave edge, three
    // blocks round it. Turning down between the foot's bricks and going
    // straight on under the tower are both a face away; straight on keeps
    // a right angle in every block along the edge, and it is taken —
    // whatever the two faces' areas: the foot twice as tall, or half.
    for tall in [1.0, 2.0, 0.5] {
        let (b, [left, right, _]) = l_shape(tall);
        let floor = face_of(&b, right, 2, tall);
        let on = b.straight_on(&[(floor, right)], &[], false).unwrap();
        assert_eq!(
            on,
            vec![(face_of(&b, left, 2, tall), left)],
            "tall = {tall}"
        );
    }
}

#[test]
fn where_only_a_turn_will_do_it_turns_and_then_goes_straight() {
    // The bottom of the right brick goes on flush under the left one: the
    // only face round that edge is the one between the bricks, a quarter
    // turn up. From there straight up, to the floor of the step, where the
    // right brick has the floor: it ends.
    let (b, [_, right, _]) = l_shape(1.0);
    let bottom = face_of(&b, right, 2, 0.0);
    let on = b.straight_on(&[(bottom, right)], &[], false).unwrap();
    assert_eq!(on, vec![(face_of(&b, right, 0, 1.0), right)]);
}

#[test]
fn cut_finer_the_sheet_goes_the_same_way() {
    // The L cut in two along its height: the same sheet, up between the
    // bricks through both halves, not round the nearest block.
    let (mut b, [_, right, _]) = l_shape(1.0);
    let upright = edge_of(&b, face_of(&b, right, 0, 1.0), |p| p[1].abs() < 1e-9);
    b.split_sheet(upright, 0.5).unwrap();
    let bottom = b
        .block_faces()
        .into_iter()
        .find(|s| {
            s.nodes.iter().all(|n| {
                let p = b.position(*n).unwrap();
                p[2].abs() < 1e-9 && p[0] > 1.0 - 1e-9
            })
        })
        .unwrap();
    let on = b
        .straight_on(&[(bottom.face, bottom.block)], &[], false)
        .unwrap();
    assert_eq!(on.len(), 2, "{on:?}");
    for (face, _) in &on {
        let (nodes, _) = b.face_cells(*face).unwrap();
        assert!(
            nodes
                .iter()
                .all(|n| (b.position(*n).unwrap()[0] - 1.0).abs() < 1e-9),
            "a face off the plane x = 1"
        );
    }
}

#[test]
fn a_sheet_that_comes_back_onto_itself_says_where_it_could_not_end() {
    // Two bricks side by side, the sheet along the top of the left one and
    // the bottom of both. The top's edge at x = 1 is flush with the top of
    // the right brick, which is not in the sheet: it cannot end there, and
    // goes straight down between the bricks — onto the bottom, along an
    // edge that already has two faces of the sheet. Refused, and the
    // refusal names the edge it could not end at and the face beyond it,
    // not only the edge where it branched: that face is what to change.
    let mut b = Blocking::new().unwrap();
    let left = brick(&mut b, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    let right = brick(&mut b, [1.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    let (l, r) = (face_of(&b, left, 0, 1.0), face_of(&b, right, 0, 1.0));
    b.glue_onto(l, r).unwrap();
    let blocks = b.blocks();
    let (left, right) = (blocks[0], blocks[1]);
    let top = face_of(&b, left, 2, 1.0);
    let patch = [
        (top, left),
        (face_of(&b, left, 2, 0.0), left),
        (face_of(&b, right, 2, 0.0), right),
    ];
    let err = b.straight_on(&patch, &[], false).unwrap_err();
    let between = face_of(&b, left, 0, 1.0);
    let stuck = edge_of(&b, top, |p| (p[0] - 1.0).abs() < 1e-9);
    let back = edge_of(&b, between, |p| p[2].abs() < 1e-9);
    let BlockingError::SheetComesBack(at, beyond, stands, on, came, through) = &err else {
        panic!("not the refusal expected: {err}");
    };
    assert_eq!((*at, *beyond), (stuck, face_of(&b, right, 2, 1.0)));
    assert_eq!(
        (stands.as_str(), on.as_str()),
        ("flush with it", "on nothing")
    );
    assert_eq!((*came, *through), (back, between));
    let said = err.to_string();
    assert!(said.contains("cannot end at edge"), "{said}");
    assert!(said.contains("flush with it and on nothing"), "{said}");
}

#[test]
fn where_it_can_end_nothing_is_added() {
    // The top of the tower: convex all round.
    let (b, [_, _, tower]) = l_shape(1.0);
    let top = face_of(&b, tower, 2, 2.0);
    assert!(b
        .straight_on(&[(top, tower)], &[], false)
        .unwrap()
        .is_empty());
}

#[test]
fn beyond_a_face_round_an_edge_is_the_next_block_or_the_outside() {
    let (b, [left, right, tower]) = l_shape(1.0);
    // From the left block, along the face it shares with the right one,
    // round the top edge: the face above is the one under the tower.
    let between = face_of(&b, left, 0, 1.0);
    let top = edge_of(&b, between, |p| (p[2] - 1.0).abs() < 1e-9);
    assert_eq!(b.block_beyond(between, left, top).unwrap(), Some(tower));
    // From the right one: the floor of the step, on the outside.
    assert_eq!(b.block_beyond(between, right, top).unwrap(), None);
}

#[test]
fn a_pair_starts_from_the_face_that_splits_the_angle_and_never_at_a_convex_edge() {
    let (b, [left, right, tower]) = l_shape(1.0);
    // Under the foot, where its two bricks meet flush: the face between
    // them, straight up the middle of the half turn.
    let bottom = face_of(&b, left, 2, 0.0);
    let flush = edge_of(&b, bottom, |p| (p[0] - 1.0).abs() < 1e-9);
    assert_eq!(
        b.bisecting_face(flush).unwrap(),
        Some(face_of(&b, right, 0, 1.0))
    );
    // The top of the tower: one block holds both faces of the edge.
    let top = face_of(&b, tower, 2, 2.0);
    let rim = edge_of(&b, top, |p| p[0].abs() < 1e-9);
    assert_eq!(b.bisecting_face(rim).unwrap(), None);
}

#[test]
fn a_pair_goes_on_from_whichever_side_cannot_end() {
    // The face between the foot's bricks, from the right brick, ending at
    // the bottom by request: at its top the right brick has the floor of
    // the step, but the left one has the face under the tower — the left
    // sheet cannot end there, and the pair goes on under the tower.
    let (b, [left, right, _]) = l_shape(1.0);
    let between = face_of(&b, right, 0, 1.0);
    let bottom = edge_of(&b, between, |p| p[2].abs() < 1e-9);
    let alone = b
        .straight_on(&[(between, right)], &[bottom], false)
        .unwrap();
    assert!(alone.is_empty(), "one sheet ends at the floor: {alone:?}");
    let pair = b.straight_on(&[(between, right)], &[bottom], true).unwrap();
    assert_eq!(pair.len(), 1, "{pair:?}");
    assert_eq!(pair[0].0, face_of(&b, left, 2, 1.0));
}
