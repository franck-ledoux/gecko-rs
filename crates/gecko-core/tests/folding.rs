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

#[test]
fn folds_that_meet_three_at_a_node_are_left_to_the_node_patterns() {
    // A cube's edges are all corners, but they meet three at a time at its
    // corners: paths, not loops, which wait for the node patterns.
    let mut b = Blocking::new().unwrap();
    let block = b.add_block(cube_corners([0.0; 3], 1.0)).unwrap();
    let front: Vec<CellId> = b.faces_of(block).iter().map(|s| s.face).collect();
    let toward = |p: [f64; 3], _: [f64; 3]| Some(p);
    let laid = b
        .lay_folding_layer(
            &front,
            |_, p| Some(p.map(|x| x + 0.4 * (x - 0.5))),
            Some(&toward),
        )
        .expect("a layer");
    assert!(laid.loops.is_empty(), "{:?}", laid.loops);
    assert_eq!(b.nb_blocks(), 1 + 6);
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
