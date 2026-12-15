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
    assert_eq!(
        laid.mixed,
        vec![(16 + 16 + 5 + 1, [2, 0, 0, 0, 0, 0])],
        "{laid:?}"
    );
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

#[test]
fn where_a_corner_meets_two_ends_a_block_stands_at_its_foot() {
    // A tower two blocks across and two high on a slab six across: the
    // edges round the tower's foot are ends, and at each of its four
    // corners the tower's upright edge, a corner, meets two of them —
    // GMDS's corner and two ends.
    let mut b = grid(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    for h in b.hexes() {
        let p: Vec<[f64; 3]> = h.corners.iter().map(|n| b.position(*n).unwrap()).collect();
        let high = p.iter().all(|q| q[2] >= 1.0);
        let tower = p
            .iter()
            .all(|q| (2.0..=4.0).contains(&q[0]) && (2.0..=4.0).contains(&q[1]) && q[2] <= 3.0);
        if high && !tower {
            b.remove_block(h.block).unwrap();
        }
    }
    assert_eq!(b.nb_blocks(), 36 + 8);
    let front = outside(&b);
    // Out from the slab and the tower, a little: each way the faces at a
    // node look.
    let way = |p: [f64; 3]| {
        let side = |x: f64, low: f64, high: f64| {
            if x <= low {
                -1.0
            } else if x >= high {
                1.0
            } else {
                0.0
            }
        };
        let up = p[2] > 1.0;
        let across = |x: f64| match (side(x, 0.0, 6.0), up) {
            (0.0, true) => side(x, 2.0, 4.0),
            (s, _) => s,
        };
        let z = if p[2] <= 0.0 {
            -1.0
        } else if (p[2] - 1.0).abs() < 1e-9 || p[2] >= 3.0 {
            1.0
        } else {
            0.0
        };
        [across(p[0]), across(p[1]), z]
    };
    let toward = |p: [f64; 3], w: [f64; 3]| {
        let u = unit(w);
        Some([0, 1, 2].map(|k| p[k] + 0.3 * u[k]))
    };
    let laid = b
        .lay_folding_layer(
            &front,
            |_, p| {
                let w = way(p);
                Some([0, 1, 2].map(|k| p[k] + 0.3 * w[k]))
            },
            Some(&toward),
        )
        .expect("a layer");
    // Round the tower: its top's eight edges, its four uprights of two
    // edges, and the eight edges round its foot — four feet.
    assert!(
        laid.mixed.contains(&(8 + 8 + 8, [0, 4, 0, 0, 0, 0])),
        "{laid:?}"
    );
    sound(&b, &laid.outer);
    // And a layer on that, as the next one round a vehicle is.
    let next = b
        .lay_folding_layer(
            &laid.outer,
            |_, p| {
                let w = way(p);
                Some([0, 1, 2].map(|k| p[k] + 0.3 * w[k]))
            },
            None,
        )
        .expect("a layer on it");
    sound(&b, &next.outer);
}

/// Where each node of a front goes: a little way out along the mean of the
/// outward normals of its faces — out of the blocks they bound.
fn outwards(
    b: &Blocking,
    front: &[CellId],
    by: f64,
) -> impl Fn(CellId, [f64; 3]) -> Option<[f64; 3]> {
    let on: std::collections::HashSet<CellId> = front.iter().copied().collect();
    let mut way: std::collections::HashMap<CellId, [f64; 3]> = Default::default();
    for block in b.blocks() {
        let hex = b.hexes().into_iter().find(|h| h.block == block).unwrap();
        let centre = (0..3)
            .map(|k| {
                hex.corners
                    .iter()
                    .map(|n| b.position(*n).unwrap()[k])
                    .sum::<f64>()
                    / 8.0
            })
            .collect::<Vec<_>>();
        for side in b.faces_of(block) {
            if !on.contains(&side.face) {
                continue;
            }
            let (nodes, _) = b.face_cells(side.face).unwrap();
            let p = nodes.map(|n| b.position(n).unwrap());
            let d = |i: usize, j: usize| [0, 1, 2].map(|k| p[j][k] - p[i][k]);
            let (u, v) = (d(0, 2), d(1, 3));
            let mut n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let mid = [0, 1, 2].map(|k| p.iter().map(|q| q[k]).sum::<f64>() / 4.0);
            if (0..3).map(|k| n[k] * (mid[k] - centre[k])).sum::<f64>() < 0.0 {
                n = n.map(|x| -x);
            }
            let n = unit(n);
            for node in nodes {
                let w = way.entry(node).or_insert([0.0; 3]);
                for k in 0..3 {
                    w[k] += n[k];
                }
            }
        }
    }
    move |node, p| {
        let w = unit(*way.get(&node)?);
        Some([0, 1, 2].map(|k| p[k] + by * w[k]))
    }
}

#[test]
fn where_two_corners_meet_two_ends_two_blocks_fill_the_valley() {
    // Two bars two across and two thick, one laid across the other: round
    // the square they touch on, the edges are ends, and at its corners each
    // meets two corners — the bars' edges — in turn, end, corner, end,
    // corner: GMDS's two corners and two ends.
    let mut b = grid(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    for h in b.hexes() {
        let p: Vec<[f64; 3]> = h.corners.iter().map(|n| b.position(*n).unwrap()).collect();
        let within = |k: usize, low: f64, high: f64| p.iter().all(|q| q[k] >= low && q[k] <= high);
        let below = within(0, 2.0, 4.0) && within(2, 0.0, 2.0);
        let above = within(1, 2.0, 4.0) && within(2, 2.0, 4.0);
        if !below && !above {
            b.remove_block(h.block).unwrap();
        }
    }
    assert_eq!(b.nb_blocks(), 24 + 24);
    let front = outside(&b);
    let toward = |p: [f64; 3], w: [f64; 3]| {
        let u = unit(w);
        Some([0, 1, 2].map(|k| p[k] + 0.3 * u[k]))
    };
    let laid = b
        .lay_folding_layer(&front, outwards(&b, &front, 0.3), Some(&toward))
        .expect("a layer");
    assert!(
        laid.mixed.iter().any(|(_, counts)| counts[2] == 4),
        "{:?}",
        laid.mixed
    );
    sound(&b, &laid.outer);
    let next = b
        .lay_folding_layer(&laid.outer, outwards(&b, &laid.outer, 0.3), None)
        .expect("a layer on it");
    sound(&b, &next.outer);
}

#[test]
fn where_three_corners_meet_three_ends_a_block_fills_the_notch() {
    // An L-shaped slab two thick, and a tower two across and two high
    // standing in the L's inside corner: there the slab's two edges round
    // the notch and the tower's upright are corners, and the tower's foot
    // and the L's inside edge are ends, in turn — GMDS's three corners and
    // three ends. The tower's other three feet are a corner and two ends,
    // and the inside edge's bottom two corners and an end.
    let cuts: Vec<f64> = (0..=8).map(f64::from).collect();
    let mut b = grid(&cuts);
    for h in b.hexes() {
        let p: Vec<[f64; 3]> = h.corners.iter().map(|n| b.position(*n).unwrap()).collect();
        let within = |k: usize, low: f64, high: f64| p.iter().all(|q| q[k] >= low && q[k] <= high);
        let notch = within(0, 4.0, 8.0) && within(1, 4.0, 8.0);
        let slab = within(2, 0.0, 2.0) && !notch;
        let tower = within(0, 2.0, 4.0) && within(1, 2.0, 4.0) && within(2, 2.0, 4.0);
        if !slab && !tower {
            b.remove_block(h.block).unwrap();
        }
    }
    assert_eq!(b.nb_blocks(), 2 * (64 - 16) + 8);
    let front = outside(&b);
    let toward = |p: [f64; 3], w: [f64; 3]| {
        let u = unit(w);
        Some([0, 1, 2].map(|k| p[k] + 0.3 * u[k]))
    };
    let laid = b
        .lay_folding_layer(&front, outwards(&b, &front, 0.3), Some(&toward))
        .expect("a layer");
    assert!(
        laid.mixed
            .iter()
            .any(|(_, counts)| *counts == [1, 3, 0, 1, 0, 0]),
        "{:?}",
        laid.mixed
    );
    sound(&b, &laid.outer);
    let next = b
        .lay_folding_layer(&laid.outer, outwards(&b, &laid.outer, 0.3), None)
        .expect("a layer on it");
    sound(&b, &next.outer);
}

/// A box six across and two high with a thin fin standing on it, two
/// high: the fin's footprint a narrow rhombus from (2, 3) to (4, 3), a
/// quarter wide each way at x = 3, so that its leading and trailing edges
/// are sharp — reversals — and so are its top's ends. Laid as one closed
/// sheet of quadrangles, each wound away from the solid; and where each
/// node goes, out along the mean of its faces' normals by `by`.
type Way = Box<dyn Fn(CellId, [f64; 3]) -> Option<[f64; 3]>>;
fn finned(by: f64) -> (Blocking, Vec<CellId>, Way) {
    let rhombus = |x: f64, y: f64| (x - 3.0).abs() + (y - 3.0).abs() / 0.25 < 1.0 - 1e-9;
    let inside = |p: [f64; 3]| {
        let in_box = p.iter().take(2).all(|x| *x > 0.0 && *x < 6.0) && p[2] > 0.0 && p[2] < 2.0;
        let in_fin = p[2] >= 2.0 - 1e-9 && p[2] < 4.0 && rhombus(p[0], p[1]);
        in_box || in_fin
    };
    let mut points: Vec<[f64; 3]> = Vec::new();
    let index = |p: [f64; 3], points: &mut Vec<[f64; 3]>| -> usize {
        if let Some(k) = points
            .iter()
            .position(|q| (0..3).all(|k| (q[k] - p[k]).abs() < 1e-9))
        {
            return k;
        }
        points.push(p);
        points.len() - 1
    };
    let mut quads: Vec<[[f64; 3]; 4]> = Vec::new();
    let (l, pp, t, q) = ([2.0, 3.0], [3.0, 2.75], [4.0, 3.0], [3.0, 3.25]);
    // The box's top: a grid of unit cells, but for the four round (3, 3),
    // whose middle node is split in two, the fin's footprint between them.
    for i in 0..6 {
        for j in 0..6 {
            if (2..4).contains(&i) && (2..4).contains(&j) {
                continue;
            }
            let (x, y) = (f64::from(i), f64::from(j));
            quads.push([
                [x, y, 2.0],
                [x + 1.0, y, 2.0],
                [x + 1.0, y + 1.0, 2.0],
                [x, y + 1.0, 2.0],
            ]);
        }
    }
    let at = |p: [f64; 2], z: f64| [p[0], p[1], z];
    for cell in [
        [[2.0, 2.0], [3.0, 2.0], pp, l],
        [[3.0, 2.0], [4.0, 2.0], t, pp],
        [l, q, [3.0, 4.0], [2.0, 4.0]],
        [q, t, [4.0, 4.0], [3.0, 4.0]],
    ] {
        quads.push(cell.map(|p| at(p, 2.0)));
    }
    // The fin: four flanks two high, and its top.
    for (a, b) in [(l, pp), (pp, t), (t, q), (q, l)] {
        for z in [2.0, 3.0] {
            quads.push([at(a, z), at(b, z), at(b, z + 1.0), at(a, z + 1.0)]);
        }
    }
    quads.push([at(l, 4.0), at(pp, 4.0), at(t, 4.0), at(q, 4.0)]);
    // The box's sides and bottom.
    for i in 0..6 {
        let x = f64::from(i);
        for z in [0.0, 1.0] {
            quads.push([
                [x, 0.0, z],
                [x + 1.0, 0.0, z],
                [x + 1.0, 0.0, z + 1.0],
                [x, 0.0, z + 1.0],
            ]);
            quads.push([
                [x, 6.0, z],
                [x + 1.0, 6.0, z],
                [x + 1.0, 6.0, z + 1.0],
                [x, 6.0, z + 1.0],
            ]);
            quads.push([
                [0.0, x, z],
                [0.0, x + 1.0, z],
                [0.0, x + 1.0, z + 1.0],
                [0.0, x, z + 1.0],
            ]);
            quads.push([
                [6.0, x, z],
                [6.0, x + 1.0, z],
                [6.0, x + 1.0, z + 1.0],
                [6.0, x, z + 1.0],
            ]);
        }
        for j in 0..6 {
            let y = f64::from(j);
            quads.push([
                [x, y, 0.0],
                [x + 1.0, y, 0.0],
                [x + 1.0, y + 1.0, 0.0],
                [x, y + 1.0, 0.0],
            ]);
        }
    }
    // Each wound away from the solid, its normal kept for its nodes.
    let mut indexed = Vec::new();
    let mut normals: std::collections::HashMap<usize, [f64; 3]> = Default::default();
    for mut quad in quads {
        let d = |i: usize, j: usize| [0, 1, 2].map(|k| quad[j][k] - quad[i][k]);
        let (u, v) = (d(0, 2), d(1, 3));
        let mut n = unit([
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]);
        let mid = [0, 1, 2].map(|k| quad.iter().map(|p| p[k]).sum::<f64>() / 4.0);
        if inside([0, 1, 2].map(|k| mid[k] + 1e-3 * n[k])) {
            quad = [quad[0], quad[3], quad[2], quad[1]];
            n = n.map(|x| -x);
        }
        let k = quad.map(|p| index(p, &mut points));
        for i in k {
            let w = normals.entry(i).or_insert([0.0; 3]);
            for c in 0..3 {
                w[c] += n[c];
            }
        }
        indexed.push(k);
    }
    let mut b = Blocking::new().unwrap();
    let laid = b
        .lay_sheet(&points, &indexed, &vec![None; points.len()])
        .expect("a closed sheet");
    let ways: std::collections::HashMap<CellId, [f64; 3]> = laid
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (*n, unit(normals[&i])))
        .collect();
    let way: Way = Box::new(move |n, p| {
        let w = ways.get(&n)?;
        Some([0, 1, 2].map(|k| p[k] + by * w[k]))
    });
    (b, laid.faces, way)
}

#[test]
fn where_a_reversal_meets_two_corners_or_two_ends_two_blocks_are_laid() {
    // A thin fin on a box: each of its sharp edges, a reversal, meets two
    // ends at its root on the box — GMDS's two ends and a reversal — and
    // two corners at its top — two corners and a reversal.
    let (mut b, front, way) = finned(0.2);
    let toward = |p: [f64; 3], w: [f64; 3]| {
        let u = unit(w);
        Some([0, 1, 2].map(|k| p[k] + 0.2 * u[k]))
    };
    let laid = b
        .lay_folding_layer(&front, way, Some(&toward))
        .expect("a layer");
    assert!(
        laid.mixed.iter().any(|(_, c)| c[4] == 2 && c[5] == 2),
        "{:?}",
        laid.mixed
    );
    sound(&b, &laid.outer);
    let next = b
        .lay_folding_layer(&laid.outer, outwards(&b, &laid.outer, 0.2), None)
        .expect("a layer on it");
    sound(&b, &next.outer);
}
