//! A layer laid on a front that folds: the loops of corners, ends and
//! reversals, and the blocks their patterns insert or merge.

use gecko_core::{cube_corners, Blocking, CellId, Fold};
use std::f64::consts::TAU;

/// Around the shapes: twelve sides, a rim of radius one, and an inner ring
/// of radius 0.6 on each cap, so that every node of a rim has four faces
/// round it — two on the cap, two on the side.
const AROUND: usize = 12;
const INNER: f64 = 0.6;

fn ring(radius: f64, z: f64) -> Vec<[f64; 3]> {
    (0..AROUND)
        .map(|k| {
            let t = TAU * k as f64 / AROUND as f64;
            [radius * t.cos(), radius * t.sin(), z]
        })
        .collect()
}

/// A cap on a rim: a ring of twelve quadrangles, then six round the
/// middle, laid in an order where each one shares an edge with what is
/// there at every node it shares — which is how `lay_face` knows them.
fn cap(b: &mut Blocking, faces: &mut Vec<CellId>, rim: &[[f64; 3]], z: f64) {
    let inner = ring(INNER, z);
    for k in 0..AROUND {
        let l = (k + 1) % AROUND;
        faces.push(
            b.lay_face([rim[k], rim[l], inner[l], inner[k]])
                .unwrap()
                .face,
        );
    }
    for m in 0..AROUND / 2 {
        let (a, c, d) = (2 * m, 2 * m + 1, (2 * m + 2) % AROUND);
        faces.push(
            b.lay_face([[0.0, 0.0, z], inner[a], inner[c], inner[d]])
                .unwrap()
                .face,
        );
    }
}

/// A closed prism of twelve sides, `bands` quadrangles high, from
/// `-half` to `half`: its rims fold by a right angle, its sides by 30°.
fn prism(half: f64, bands: usize) -> (Blocking, Vec<CellId>) {
    let mut b = Blocking::new().unwrap();
    let mut faces = Vec::new();
    let level = |j: usize| -half + 2.0 * half * j as f64 / bands as f64;
    for j in 0..bands {
        let (low, high) = (ring(1.0, level(j)), ring(1.0, level(j + 1)));
        for k in 0..AROUND {
            let l = (k + 1) % AROUND;
            faces.push(b.lay_face([low[k], low[l], high[l], high[k]]).unwrap().face);
        }
    }
    cap(&mut b, &mut faces, &ring(1.0, half), half);
    cap(&mut b, &mut faces, &ring(1.0, -half), -half);
    // Twelve a ring, the rings on the side and the caps' inner rings, and
    // the two middles: nothing laid twice.
    assert_eq!(b.nb_nodes(), AROUND * (bands + 1) + 2 * AROUND + 2);
    (b, faces)
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|x| x / n)
}

fn out(p: [f64; 3], by: f64) -> [f64; 3] {
    let u = unit(p);
    [0, 1, 2].map(|k| p[k] + by * u[k])
}

/// Every block the right way out, the structure sound, and the next front
/// closed: each of its edges on two of its faces, as on the front it was
/// laid on — no gap left where a pattern went, and no overlap.
fn sound(b: &Blocking, outer: &[CellId]) {
    let mut count: std::collections::HashMap<CellId, usize> = Default::default();
    for face in outer {
        let (_, edges) = b.face_cells(*face).expect("a face");
        for e in edges {
            *count.entry(e).or_default() += 1;
        }
    }
    for (edge, n) in count {
        assert_eq!(n, 2, "edge {edge} is on {n} faces of the next front");
    }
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

#[test]
fn a_rim_that_turns_a_right_angle_gets_a_block_in_the_gap() {
    let (mut b, front) = prism(0.5, 1);
    let toward = |p: [f64; 3], way: [f64; 3]| {
        let u = unit(way);
        Some([0, 1, 2].map(|k| p[k] + 0.2 * u[k]))
    };
    let laid = b
        .lay_folding_layer(&front, |_, p| Some(out(p, 0.2)), Some(&toward))
        .expect("a layer");
    // Both rims, and nothing along the side, where the faces turn by 30°.
    assert_eq!(
        laid.loops,
        vec![(Fold::Corner, AROUND), (Fold::Corner, AROUND)]
    );
    // A block on every face, and one on every edge of the rims: each of
    // those has two faces outside, so the front grows by two rows.
    assert_eq!(b.nb_blocks(), front.len() + 2 * AROUND);
    assert_eq!(laid.outer.len(), front.len() + 2 * 2 * AROUND);
    sound(&b, &laid.outer);
}

#[test]
fn a_rim_seen_from_inside_merges_its_two_faces_into_one_block() {
    // The fluid inside the prism: every node goes halfway to the middle,
    // and the rims fold the other way — ends.
    let (mut b, front) = prism(1.5, 3);
    let toward = |p: [f64; 3], _: [f64; 3]| Some(p);
    let laid = b
        .lay_folding_layer(&front, |_, p| Some(p.map(|x| 0.5 * x)), Some(&toward))
        .expect("a layer");
    assert_eq!(laid.loops, vec![(Fold::End, AROUND), (Fold::End, AROUND)]);
    // The two faces at each edge of a rim make one block between them: the
    // faces round the rims are eaten, two rows of twelve a rim each.
    let eaten = 2 * 2 * AROUND;
    assert_eq!(b.nb_blocks(), front.len() - eaten + 2 * AROUND);
    // The merged blocks have no face outside: the front is the rest.
    assert_eq!(laid.outer.len(), front.len() - eaten);
    sound(&b, &laid.outer);
}

#[test]
fn an_edge_the_front_turns_right_back_on_gets_two_blocks_round_it() {
    // A lens: two caps a tenth apart in the middle and meeting on the rim,
    // where the front turns back by 166°.
    let mut b = Blocking::new().unwrap();
    let mut front = Vec::new();
    let rim = ring(1.0, 0.0);
    cap(&mut b, &mut front, &rim, 0.05);
    cap(&mut b, &mut front, &rim, -0.05);
    assert_eq!(b.nb_nodes(), AROUND + 2 * (AROUND + 1));
    let toward = |p: [f64; 3], way: [f64; 3]| {
        let u = unit(way);
        Some([0, 1, 2].map(|k| p[k] + 0.3 * u[k]))
    };
    let laid = b
        .lay_folding_layer(&front, |_, p| Some(out(p, 0.3)), Some(&toward))
        .expect("a layer");
    assert_eq!(laid.loops, vec![(Fold::Reversal, AROUND)]);
    // Two blocks on every edge of the rim, each with two faces outside.
    assert_eq!(b.nb_blocks(), front.len() + 2 * AROUND);
    assert_eq!(laid.outer.len(), front.len() + 4 * AROUND);
    sound(&b, &laid.outer);
}

/// A box of blocks from `cuts[0]` to the last cut along each axis, cut
/// into a grid at the others.
fn grid(cuts: &[f64]) -> Blocking {
    let (low, high) = (cuts[0], *cuts.last().unwrap());
    let mut b = Blocking::new().unwrap();
    b.add_block(cube_corners([low; 3], high - low)).unwrap();
    for axis in 0..3 {
        for w in cuts.windows(2).take(cuts.len() - 2) {
            let (from, at) = (w[0], w[1]);
            let edge = b
                .edges()
                .find(|(_, p, q, _)| {
                    let (p, q) = (b.position(*p).unwrap(), b.position(*q).unwrap());
                    let near = |x: f64, y: f64| (x - y).abs() < 1e-9;
                    (0..3).all(|k| k == axis || near(p[k], q[k]))
                        && near(p[axis].min(q[axis]), from)
                        && near(p[axis].max(q[axis]), high)
                })
                .map(|(e, p, q, _)| (e, b.position(p).unwrap(), b.position(q).unwrap()))
                .expect("an edge to cut");
            // The share of the way from the edge's first end.
            let (edge, p, q) = edge;
            b.split_sheet(edge, (at - p[axis]) / (q[axis] - p[axis]))
                .unwrap();
        }
    }
    b
}

/// The faces with a block on one side only.
fn outside(b: &Blocking) -> Vec<CellId> {
    let mut count: std::collections::BTreeMap<CellId, usize> = Default::default();
    for block in b.blocks() {
        for side in b.faces_of(block) {
            *count.entry(side.face).or_default() += 1;
        }
    }
    count
        .into_iter()
        .filter(|(_, n)| *n == 1)
        .map(|(f, _)| f)
        .collect()
}

#[test]
fn where_three_corners_meet_a_block_fills_the_corner() {
    // A cube's edges are all corners, and they meet three at a time at its
    // corners: a block on each face, on each edge and on each corner — the
    // cube grown into three by three by three.
    let mut b = Blocking::new().unwrap();
    let block = b.add_block(cube_corners([0.0; 3], 1.0)).unwrap();
    let front: Vec<CellId> = b.faces_of(block).iter().map(|s| s.face).collect();
    let toward = |p: [f64; 3], way: [f64; 3]| {
        let u = unit(way);
        Some([0, 1, 2].map(|k| p[k] + 0.4 * u[k]))
    };
    let laid = b
        .lay_folding_layer(
            &front,
            |_, p| Some(p.map(|x| x + 0.4 * (x - 0.5))),
            Some(&toward),
        )
        .expect("a layer");
    assert!(laid.loops.is_empty(), "{:?}", laid.loops);
    assert_eq!(laid.meets, vec![(Fold::Corner, 12, 8)]);
    assert_eq!(b.nb_blocks(), 1 + 6 + 12 + 8);
    assert_eq!(laid.outer.len(), 6 * 9);
    sound(&b, &laid.outer);
}

#[test]
fn a_box_cut_in_a_grid_has_paths_of_corners_between_its_corners() {
    let mut b = grid(&[-1.5, -0.5, 0.5, 1.5]);
    let front = outside(&b);
    assert_eq!(front.len(), 6 * 9);
    let toward = |p: [f64; 3], way: [f64; 3]| {
        let u = unit(way);
        Some([0, 1, 2].map(|k| p[k] + 0.5 * u[k]))
    };
    let laid = b
        .lay_folding_layer(&front, |_, p| Some(p.map(|x| 1.4 * x)), Some(&toward))
        .expect("a layer");
    assert_eq!(laid.meets, vec![(Fold::Corner, 12 * 3, 8)]);
    // Three blocks along each edge of the box, one at each corner.
    assert_eq!(b.nb_blocks(), 27 + front.len() + 12 * 3 + 8);
    assert_eq!(laid.outer.len(), 6 * 5 * 5);
    sound(&b, &laid.outer);
}

#[test]
fn where_three_ends_meet_their_three_faces_make_one_block() {
    // The fluid inside a hollow in a box: its edges are ends, meeting
    // three at a time at its corners, and every node goes halfway to the
    // middle.
    let mut b = grid(&[-2.5, -1.5, -0.5, 0.5, 1.5, 2.5]);
    for block in b.blocks() {
        let p = b.hexes().into_iter().find(|h| h.block == block).unwrap();
        let inside = p
            .corners
            .iter()
            .all(|n| b.position(*n).unwrap().iter().all(|x| x.abs() <= 1.5));
        if inside {
            b.remove_block(block).unwrap();
        }
    }
    assert_eq!(b.nb_blocks(), 125 - 27);
    let front: Vec<CellId> = outside(&b)
        .into_iter()
        .filter(|f| {
            let (nodes, _) = b.face_cells(*f).unwrap();
            nodes
                .iter()
                .all(|n| b.position(*n).unwrap().iter().all(|x| x.abs() <= 1.5))
        })
        .collect();
    assert_eq!(front.len(), 6 * 9);
    let toward = |p: [f64; 3], _: [f64; 3]| Some(p);
    let laid = b
        .lay_folding_layer(&front, |_, p| Some(p.map(|x| 0.5 * x)), Some(&toward))
        .expect("a layer");
    assert_eq!(laid.meets, vec![(Fold::End, 12 * 3, 8)]);
    // A block on each face in the middle of a side, one on the middle
    // edge of each edge of the hollow, one at each corner: the six faces
    // left are a box half the size.
    assert_eq!(b.nb_blocks(), 125 - 27 + 6 + 12 + 8);
    assert_eq!(laid.outer.len(), 6);
    sound(&b, &laid.outer);
}

#[test]
fn a_hollow_too_small_for_its_ends_is_laid_a_block_a_face() {
    // A hollow of one block: its six faces would each be eaten at all
    // four of its corners, so nothing is merged.
    let mut b = grid(&[-1.5, -0.5, 0.5, 1.5]);
    let middle = b
        .hexes()
        .into_iter()
        .find(|h| {
            h.corners
                .iter()
                .all(|n| b.position(*n).unwrap().iter().all(|x| x.abs() <= 0.5))
        })
        .unwrap()
        .block;
    b.remove_block(middle).unwrap();
    let front: Vec<CellId> = outside(&b)
        .into_iter()
        .filter(|f| {
            let (nodes, _) = b.face_cells(*f).unwrap();
            nodes
                .iter()
                .all(|n| b.position(*n).unwrap().iter().all(|x| x.abs() <= 0.5))
        })
        .collect();
    assert_eq!(front.len(), 6);
    let toward = |p: [f64; 3], _: [f64; 3]| Some(p);
    let laid = b
        .lay_folding_layer(&front, |_, p| Some(p.map(|x| 0.5 * x)), Some(&toward))
        .expect("a layer");
    assert!(laid.meets.is_empty(), "{:?}", laid.meets);
    assert_eq!(b.nb_blocks(), 26 + 6);
    sound(&b, &laid.outer);
}

#[test]
fn folds_of_different_kinds_that_meet_too_close_are_left_alone() {
    // An L of three blocks: the edge inside the L is an end, and it meets
    // corners at both its nodes — but the corners turn again one edge on,
    // where three corners meet, and the pattern needs them to run on.
    let mut b = grid(&[0.0, 1.0, 2.0]);
    let gone = b
        .hexes()
        .into_iter()
        .find(|h| {
            h.corners.iter().all(|n| {
                let p = b.position(*n).unwrap();
                p[0] >= 1.0 && p[1] >= 1.0
            })
        })
        .unwrap()
        .block;
    b.remove_block(gone).unwrap();
    // Half the grid: the blocks in the upper layer go too.
    for h in b.hexes() {
        if h.corners.iter().all(|n| b.position(*n).unwrap()[2] >= 1.0) {
            b.remove_block(h.block).unwrap();
        }
    }
    assert_eq!(b.nb_blocks(), 3);
    let front = outside(&b);
    let toward = |p: [f64; 3], _: [f64; 3]| Some(p);
    let laid = b
        .lay_folding_layer(
            &front,
            |_, p| {
                Some([
                    p[0] + 0.2 * (p[0] - 0.8),
                    p[1] + 0.2 * (p[1] - 0.8),
                    p[2] + 0.2 * (p[2] - 0.5),
                ])
            },
            Some(&toward),
        )
        .expect("a layer");
    assert!(laid.loops.is_empty() && laid.meets.is_empty(), "{laid:?}");
    assert_eq!(b.nb_blocks(), 3 + front.len());
    sound(&b, &laid.outer);
}

#[test]
fn without_patterns_a_fold_is_laid_like_any_other_edge() {
    let (mut b, front) = prism(0.5, 1);
    let laid = b
        .lay_folding_layer(&front, |_, p| Some(out(p, 0.2)), None)
        .expect("a layer");
    assert!(laid.loops.is_empty());
    assert_eq!(b.nb_blocks(), front.len());
    sound(&b, &laid.outer);
}

#[test]
fn where_two_corners_meet_an_end_a_block_fills_the_corner_between_them() {
    // An L-shaped slab, four blocks across and one thick: the edge inside
    // the L is an end, and at its top and its bottom it meets the two
    // corners round the L's outline — GMDS's two corners and an end.
    let mut b = grid(&[0.0, 1.0, 2.0, 3.0, 4.0]);
    for h in b.hexes() {
        let p: Vec<[f64; 3]> = h.corners.iter().map(|n| b.position(*n).unwrap()).collect();
        let notch = p.iter().all(|q| q[0] >= 2.0 && q[1] >= 2.0);
        let high = p.iter().all(|q| q[2] >= 1.0);
        if notch || high {
            b.remove_block(h.block).unwrap();
        }
    }
    assert_eq!(b.nb_blocks(), 12);
    let front = outside(&b);
    assert_eq!(front.len(), 12 + 12 + 16);
    let toward = |p: [f64; 3], way: [f64; 3]| {
        let u = unit(way);
        Some([0, 1, 2].map(|k| p[k] + 0.3 * u[k]))
    };
    let laid = b
        .lay_folding_layer(
            &front,
            |_, p| {
                // Out from the middle of the L, a little.
                Some([
                    p[0] + 0.3
                        * (p[0] - 1.5).signum()
                        * f64::from(u8::from((p[0] - 1.5).abs() > 0.4)),
                    p[1] + 0.3
                        * (p[1] - 1.5).signum()
                        * f64::from(u8::from((p[1] - 1.5).abs() > 0.4)),
                    p[2] + 0.3 * (p[2] - 0.5).signum(),
                ])
            },
            Some(&toward),
        )
        .expect("a layer");
    assert_eq!(laid.mixed, vec![(16 + 16 + 5 + 1, 2)], "{laid:?}");
    // A block on each face but the end's two; one on each corner edge but
    // the four the two meetings stand on; one on the end; one at each of
    // the ten corners where three corners meet; one at each meeting.
    assert_eq!(b.nb_blocks(), 12 + (40 - 2) + (37 - 4) + 1 + 10 + 2);
    sound(&b, &laid.outer);
    // And a layer on that, as the next one round a vehicle is.
    let next = b
        .lay_folding_layer(
            &laid.outer,
            |_, p| {
                Some([
                    p[0] + 0.3 * (p[0] - 1.5).signum(),
                    p[1] + 0.3 * (p[1] - 1.5).signum(),
                    p[2] + 0.3 * (p[2] - 0.5).signum(),
                ])
            },
            None,
        )
        .expect("a layer on it");
    sound(&b, &next.outer);
}
