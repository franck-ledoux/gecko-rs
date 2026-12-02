//! Collapsing a chord: the column of blocks through a face flattened along
//! the diagonal two of its corners name, and gone, the blocks either side
//! of each diagonal glued face to face.

use gecko_core::ids::CellId;
use gecko_core::{cube_corners, Blocking, BlockingError, Corner};
use std::collections::HashMap;

/// Glue every pair of faces that sit on the same four corners.
fn weld_everything(b: &mut Blocking) {
    let sides = b.block_faces();
    let key = |s: &gecko_core::BlockFace| {
        let mut at = [0.0; 3];
        for node in s.nodes {
            let p = b.position(node).unwrap();
            for k in 0..3 {
                at[k] += p[k] / 4.0;
            }
        }
        at.map(|x| (x * 1e6).round() as i64)
    };
    let mut seen: HashMap<[i64; 3], CellId> = HashMap::new();
    let mut pairs = Vec::new();
    for side in &sides {
        match seen.entry(key(side)) {
            std::collections::hash_map::Entry::Occupied(e) => pairs.push((*e.get(), side.face)),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(side.face);
            }
        }
    }
    for (first, second) in pairs {
        b.glue_onto(first, second).unwrap();
    }
}

/// `nx` by `ny` by `nz` unit cubes, every touching pair glued.
fn grid(nx: usize, ny: usize, nz: usize) -> Blocking {
    let mut b = Blocking::new().unwrap();
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                b.add_block(cube_corners([i as f64, j as f64, k as f64], 1.0))
                    .unwrap();
            }
        }
    }
    weld_everything(&mut b);
    b
}

/// The node at a point.
fn node_at(b: &Blocking, p: [f64; 3]) -> CellId {
    b.nodes()
        .find(|(_, at)| (0..3).all(|k| (at[k] - p[k]).abs() < 1e-9))
        .map(|(n, _)| n)
        .expect("a node there")
}

/// The face on x = 0 whose corners are all within `y` and `z`.
fn end_face(b: &Blocking, y: [f64; 2], z: [f64; 2]) -> CellId {
    b.block_faces()
        .into_iter()
        .find(|s| {
            s.nodes.iter().all(|n| {
                let p = b.position(*n).unwrap();
                p[0].abs() < 1e-9
                    && p[1] >= y[0] - 1e-9
                    && p[1] <= y[1] + 1e-9
                    && p[2] >= z[0] - 1e-9
                    && p[2] <= z[1] + 1e-9
            })
        })
        .expect("a face there")
        .face
}

/// Merged halfway, on nothing.
fn halfway(a: Corner, b: Corner) -> Option<Corner> {
    Some((
        [0, 1, 2].map(|k| 0.5 * (a.0[k] + b.0[k])),
        a.1.or(b.1),
        a.2 || b.2,
    ))
}

#[test]
fn the_middle_row_of_a_slab_folds_away_along_its_diagonal() {
    // Three by three by one: the row through the middle along x, its end
    // face's diagonal from (0, 1, 0) to (0, 2, 1). In each of its three
    // blocks the edges along x at (y, z) = (1, 0) and (2, 1) become one.
    let mut b = grid(3, 3, 1);
    let face = end_face(&b, [1.0, 2.0], [0.0, 1.0]);
    let (p, q) = (node_at(&b, [0.0, 1.0, 0.0]), node_at(&b, [0.0, 2.0, 1.0]));
    let done = b.collapse_chord(face, p, q, halfway).unwrap();
    assert_eq!(done.blocks.len(), 3);
    assert_eq!(done.merged.len(), 4, "a pair at each x from 0 to 3");
    assert_eq!(b.nb_blocks(), 6);
    assert_eq!(b.nb_nodes(), 32 - 4);
    b.validate().unwrap();
    // The merged nodes halfway, at (x, 1.5, 0.5).
    for x in 0..4 {
        node_at(&b, [x as f64, 1.5, 0.5]);
    }
    // In a slab one face of each closing pair was on the outside, and goes
    // with the row: the blocks in front and behind keep six faces each,
    // their sides along the row now on the outside, and nothing is loose.
    for block in b.blocks() {
        assert_eq!(b.faces_of(block).len(), 6);
    }
}

#[test]
fn inside_a_grid_the_blocks_either_side_are_glued_face_to_face() {
    // Three cubed: the middle row along x has blocks all round it. The
    // diagonal from (0, 1, 1) to (0, 2, 2): the block below the row and
    // the one in front of it are glued along the face they now share, and
    // so are the one behind and the one above.
    let mut b = grid(3, 3, 3);
    let faces_before = b.nb_faces();
    let face = end_face(&b, [1.0, 2.0], [1.0, 2.0]);
    let (p, q) = (node_at(&b, [0.0, 1.0, 1.0]), node_at(&b, [0.0, 2.0, 2.0]));
    b.collapse_chord(face, p, q, halfway).unwrap();
    b.validate().unwrap();
    assert_eq!(b.nb_blocks(), 24);
    assert_eq!(b.nb_nodes(), 64 - 4);
    // Each block of the row had six faces: two crossed between blocks of
    // the row or at its ends (four in all), four on its sides, which close
    // two by two (two faces of every block left of four).
    assert_eq!(b.nb_faces(), faces_before - 4 - 3 * 4 + 3 * 2);
    // The block below the row's middle and the one in front of it: one
    // face between them now, a block on each side.
    let below = node_at(&b, [1.0, 1.0, 0.0]);
    let front = node_at(&b, [1.0, 0.0, 1.0]);
    let shared = b
        .block_faces()
        .into_iter()
        .filter(|s| {
            let corners = b.face_cells(s.face).unwrap().0;
            corners.contains(&below) || corners.contains(&front)
        })
        .filter(|s| b.face_blocks(s.face).unwrap().iter().all(|x| x.is_some()))
        .count();
    assert!(shared > 0);
}

#[test]
fn two_corners_side_by_side_are_not_a_diagonal() {
    let mut b = grid(3, 3, 1);
    let face = end_face(&b, [1.0, 2.0], [0.0, 1.0]);
    let (p, q) = (node_at(&b, [0.0, 1.0, 0.0]), node_at(&b, [0.0, 2.0, 0.0]));
    assert!(matches!(
        b.collapse_chord(face, p, q, halfway),
        Err(BlockingError::NotADiagonal(..))
    ));
    assert_eq!(b.nb_blocks(), 9);
}

#[test]
fn a_pair_the_caller_will_not_merge_refuses_the_whole_collapse() {
    let mut b = grid(3, 3, 1);
    let face = end_face(&b, [1.0, 2.0], [0.0, 1.0]);
    let (p, q) = (node_at(&b, [0.0, 1.0, 0.0]), node_at(&b, [0.0, 2.0, 1.0]));
    // Refuse the pair at x = 2 only: nothing at all may change.
    let refuse = |a: Corner, c: Corner| {
        if (a.0[0] - 2.0).abs() < 1e-9 {
            None
        } else {
            halfway(a, c)
        }
    };
    assert!(matches!(
        b.collapse_chord(face, p, q, refuse),
        Err(BlockingError::CollapseRefused(..))
    ));
    assert_eq!((b.nb_blocks(), b.nb_nodes()), (9, 32));
    b.validate().unwrap();
}
