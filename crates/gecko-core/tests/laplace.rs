//! A Laplacian smoothing of the blocking: each node towards the middle of
//! its neighbours, every move from the same positions, guarded.

use gecko_core::ids::CellId;
use gecko_core::quality::hex_quality;
use gecko_core::{cube_corners, Blocking, Smoothing, LAPLACE_FLOOR};
use std::collections::HashMap;

/// `n` cubed unit cubes, every touching pair glued.
fn grid(n: usize) -> Blocking {
    let mut b = Blocking::new().unwrap();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                b.add_block(cube_corners([i as f64, j as f64, k as f64], 1.0))
                    .unwrap();
            }
        }
    }
    let sides = b.block_faces();
    let mut seen: HashMap<[i64; 3], CellId> = HashMap::new();
    let mut pairs = Vec::new();
    for side in &sides {
        let mut at = [0.0; 3];
        for node in side.nodes {
            let p = b.position(node).unwrap();
            for k in 0..3 {
                at[k] += p[k] / 4.0;
            }
        }
        let key = at.map(|x| (x * 1e6).round() as i64);
        match seen.get(&key) {
            Some(first) => pairs.push((*first, side.face)),
            None => {
                seen.insert(key, side.face);
            }
        }
    }
    for (first, second) in pairs {
        b.glue_onto(first, second).unwrap();
    }
    b
}

/// The nodes strictly inside the grid's bounding box: the free ones.
fn inside(b: &Blocking, n: usize) -> Vec<(CellId, [f64; 3])> {
    b.nodes()
        .filter(|(_, p)| p.iter().all(|x| *x > 1e-9 && *x < n as f64 - 1e-9))
        .collect()
}

fn smooth(b: &mut Blocking, rounds: u32, share: f64) -> f64 {
    b.smooth_laplace(
        Smoothing {
            rounds,
            share,
            held: &[],
        },
        |_, _| None,
    )
}

fn worst_blocks(b: &Blocking) -> Vec<(CellId, f64)> {
    b.blocks()
        .into_iter()
        .map(|blk| {
            let at = b.hex_corners(blk).unwrap().map(|n| b.position(n).unwrap());
            (blk, hex_quality(&at))
        })
        .collect()
}

#[test]
fn the_inside_of_a_grid_pushed_out_comes_back_and_stays_symmetric() {
    // Three cubed, the eight nodes inside pushed out from the middle by a
    // tenth: a symmetric start. An average brings each back to where it is
    // the middle of its neighbours — a regular grid again — and every
    // round keeps the symmetry, every move being worked out from the same
    // positions.
    let mut b = grid(3);
    let centre = [1.5; 3];
    for (node, p) in inside(&b, 3) {
        let to = [0, 1, 2].map(|k| centre[k] + 1.1 * (p[k] - centre[k]));
        b.set_position(node, to).unwrap();
    }
    let went = smooth(&mut b, 200, 0.5);
    assert!(went > 0.0);
    for (_, p) in inside(&b, 3) {
        for k in 0..3 {
            // Each coordinate is the mirror of another's: on 1 or 2.
            let mirrored = 3.0 - p[k];
            assert!(
                inside(&b, 3)
                    .iter()
                    .any(|(_, q)| (q[k] - mirrored).abs() < 1e-12),
                "{p:?} has no mirror"
            );
            assert!(
                (p[k] - p[k].round()).abs() < 1e-6,
                "{p:?} not back on the grid"
            );
        }
    }
}

#[test]
fn no_block_is_left_below_the_floor_it_was_above() {
    // Every node of a grid shaken by up to a third of a block, none turned
    // inside out: one round of plain averaging leaves four blocks of this
    // one below the floor, from above it. Guarded, no block that was above
    // the floor ends below it, and none below ends worse.
    let mut b = grid(3);
    // Seed 8, mixed once, as the search that found it did.
    let mut x: u64 = 8u64
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let mut shake = || {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        0.7 * ((x >> 33) as f64 / (1u64 << 31) as f64 - 0.5)
    };
    let nodes: Vec<(CellId, [f64; 3])> = b.nodes().collect();
    for (node, p) in nodes {
        let to = [p[0] + shake(), p[1] + shake(), p[2] + shake()];
        b.set_position(node, to).unwrap();
    }
    let before: HashMap<CellId, f64> = worst_blocks(&b).into_iter().collect();
    assert!(before.values().all(|q| *q > 0.0), "a sound start");
    smooth(&mut b, 1, 1.0);
    for (blk, q) in worst_blocks(&b) {
        let was = before[&blk];
        assert!(
            q >= was.min(LAPLACE_FLOOR) - 1e-12,
            "block {blk:?}: {was} before, {q} after"
        );
    }
}

#[test]
fn nothing_free_nothing_moves() {
    // One cube: every node on the boundary, following nothing — held.
    let mut b = grid(1);
    assert_eq!(smooth(&mut b, 10, 1.0), 0.0);
}
