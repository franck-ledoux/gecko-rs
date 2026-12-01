//! Cells graded along an edge: the first one as long as asked, the others
//! growing by one ratio, and the faces and blocks across graded edges
//! following them.

use gecko_core::mesh::geometric;
use gecko_core::{cube_corners, Blocking, CellId, Grading};

#[test]
fn the_shares_start_with_the_first_cell_and_grow_by_one_ratio() {
    let s = geometric(10, 0.01);
    assert_eq!(s.len(), 11);
    assert_eq!((s[0], s[10]), (0.0, 1.0));
    assert!((s[1] - 0.01).abs() < 1e-12, "{}", s[1]);
    let ratio = (s[2] - s[1]) / (s[1] - s[0]);
    assert!(ratio > 1.0);
    for k in 1..10 {
        let r = (s[k + 1] - s[k]) / (s[k] - s[k - 1]);
        assert!(
            (r - ratio).abs() < 1e-9,
            "cell {k} grows by {r}, not {ratio}"
        );
    }
    // A first cell as long as an even one's: even.
    let even = geometric(4, 0.25);
    for (k, x) in even.iter().enumerate() {
        assert!((x - k as f64 / 4.0).abs() < 1e-9);
    }
    // Longer than that: shrinking.
    let s = geometric(4, 0.4);
    assert!((s[1] - 0.4).abs() < 1e-12 && s[2] - s[1] < 0.4);
}

/// A unit cube's four edges up the z axis, graded from the bottom.
fn graded_cube(first: f64, from_top: bool) -> (Blocking, CellId) {
    let mut b = Blocking::new().unwrap();
    let block = b.add_block(cube_corners([0.0; 3], 1.0)).unwrap();
    let ups: Vec<(CellId, CellId, CellId)> = b
        .edges()
        .filter_map(|(e, p, q, _)| {
            let (x, y) = (b.position(p).unwrap(), b.position(q).unwrap());
            (x[0] == y[0] && x[1] == y[1]).then_some((e, p, q))
        })
        .collect();
    assert_eq!(ups.len(), 4);
    for (e, p, q) in ups {
        let low = if b.position(p).unwrap()[2] < b.position(q).unwrap()[2] {
            p
        } else {
            q
        };
        let high = if low == p { q } else { p };
        b.set_edge_grading(
            e,
            Some((if from_top { high } else { low }, Grading::First(first))),
        )
        .unwrap();
    }
    (b, block)
}

fn heights(b: &Blocking) -> Vec<f64> {
    let mesh = b.mesh(10, |_, _| None);
    let mut z: Vec<f64> = mesh.points.iter().map(|p| p[2]).collect();
    z.sort_by(f64::total_cmp);
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    z
}

#[test]
fn a_block_graded_up_its_edges_has_its_first_cells_that_thin() {
    let (b, _) = graded_cube(0.01, false);
    // Every point of the mesh — on the edges, across the faces and through
    // the block — on one of eleven heights, the lowest gap a hundredth.
    let z = heights(&b);
    assert_eq!(z.len(), 11, "{z:?}");
    assert!((z[1] - 0.01).abs() < 1e-9, "{z:?}");
    let s = geometric(10, 0.01);
    for (k, h) in z.iter().enumerate() {
        assert!((h - s[k]).abs() < 1e-9, "height {k}: {h}, not {}", s[k]);
    }
    let mesh = b.mesh(10, |_, _| None);
    for hex in &mesh.hexes {
        let p = hex.map(|n| mesh.points[n as usize]);
        assert!(gecko_core::smoothing::handedness(&p) > 0.0);
    }
}

#[test]
fn graded_from_the_other_end_the_thin_cells_are_there() {
    let (b, _) = graded_cube(0.01, true);
    let z = heights(&b);
    assert_eq!(z.len(), 11);
    assert!((z[10] - z[9] - 0.01).abs() < 1e-9, "{z:?}");
}

#[test]
fn a_grading_is_refused_from_a_node_off_the_edge_and_taken_back() {
    let (mut b, _) = graded_cube(0.01, false);
    let (edge, p, q, _) = b.edges().next().unwrap();
    let other = b
        .nodes()
        .map(|(n, _)| n)
        .find(|n| *n != p && *n != q)
        .unwrap();
    assert!(b
        .set_edge_grading(edge, Some((other, Grading::First(0.1))))
        .is_err());
    assert!(b
        .set_edge_grading(edge, Some((p, Grading::First(0.0))))
        .is_err());
    for (e, ..) in b.edges().collect::<Vec<_>>() {
        b.set_edge_grading(e, None).unwrap();
    }
    let z = heights(&b);
    for (k, h) in z.iter().enumerate() {
        assert!((h - k as f64 / 10.0).abs() < 1e-12);
    }
}

#[test]
fn over_a_curved_bottom_the_first_cells_stay_thin_across_faces_and_blocks() {
    // The bottom's four edges bowed down by a fifth: the faces and the
    // block in between take the bow from them, and the first row of cells
    // over it has to follow it as closely as the edges' own first cells do
    // — not pulled off it by an even share of the way.
    let (b, _) = graded_cube(0.01, false);
    let bottom: Vec<(CellId, [f64; 3], [f64; 3])> = b
        .edges()
        .filter_map(|(e, p, q, _)| {
            let (x, y) = (b.position(p).unwrap(), b.position(q).unwrap());
            (x[2] == 0.0 && y[2] == 0.0).then_some((e, x, y))
        })
        .collect();
    assert_eq!(bottom.len(), 4);
    // And the bottom face bowed in its middle further than its edges say,
    // as a face on a curved surface is: what the block's inside follows.
    let floor = b
        .faces()
        .map(|(f, _)| f)
        .find(|f| {
            let (nodes, _) = b.face_cells(*f).unwrap();
            nodes.iter().all(|n| b.position(*n).unwrap()[2] == 0.0)
        })
        .unwrap();
    let pi = std::f64::consts::PI;
    let mesh = b.mesh_along(
        10,
        |_, _| None,
        |edge, t| {
            let (_, x, y) = bottom.iter().find(|(e, ..)| *e == edge)?;
            let mut p = [0, 1, 2].map(|k| x[k] + (y[k] - x[k]) * t);
            p[2] -= 0.2 * (pi * t).sin();
            Some(p)
        },
        |face, u, v| {
            if face != floor {
                return None;
            }
            // Which side is which does not matter: it is symmetric.
            let (nodes, _) = b.face_cells(face).unwrap();
            let p = nodes.map(|n| b.position(n).unwrap());
            let mut q = [0.0; 3];
            for k in 0..2 {
                q[k] = (1.0 - u) * (1.0 - v) * p[0][k]
                    + u * (1.0 - v) * p[1][k]
                    + u * v * p[2][k]
                    + (1.0 - u) * v * p[3][k];
            }
            q[2] = -0.2 * ((pi * u).sin() + (pi * v).sin()) - 0.3 * (pi * u).sin() * (pi * v).sin();
            Some(q)
        },
        |_, _| None,
    );
    // The block's cells row by row up its third way, which is up: the
    // first hundred are the bottom row's.
    for (row, hex) in mesh.hexes.iter().enumerate() {
        let p = hex.map(|n| mesh.points[n as usize]);
        assert!(gecko_core::smoothing::handedness(&p) > 0.0);
        if row < 100 {
            for c in 0..4 {
                let gap = p[c + 4][2] - p[c][2];
                assert!(
                    (0.009..0.02).contains(&gap),
                    "a first cell {gap} thick over {:?}",
                    p[c]
                );
            }
        }
    }
}

/// A column of three unit blocks, one on another, and its four edges up
/// cut at each level: three edges a line, bottom to top.
fn column() -> (Blocking, Vec<Vec<(CellId, CellId)>>) {
    let mut b = Blocking::new().unwrap();
    let mut corners = cube_corners([0.0; 3], 1.0);
    for c in &mut corners[4..] {
        c[2] = 3.0;
    }
    b.add_block(corners).unwrap();
    for h in [1.0, 2.0] {
        let (edge, p, q) = b
            .edges()
            .find_map(|(e, p, q, _)| {
                let (x, y) = (b.position(p).unwrap(), b.position(q).unwrap());
                (x[0] == y[0] && x[1] == y[1] && x[2].min(y[2]) < h && x[2].max(y[2]) > h)
                    .then_some((e, x, y))
            })
            .unwrap();
        b.split_sheet(edge, (h - p[2]) / (q[2] - p[2])).unwrap();
    }
    assert_eq!(b.nb_blocks(), 3);
    // Each level's edges up, with the node each starts at.
    let mut levels = vec![Vec::new(); 3];
    for (e, p, q, _) in b.edges() {
        let (x, y) = (b.position(p).unwrap(), b.position(q).unwrap());
        if x[0] == y[0] && x[1] == y[1] {
            let (low, z) = if x[2] < y[2] { (p, x[2]) } else { (q, y[2]) };
            levels[z.round() as usize].push((e, low));
        }
    }
    (b, levels)
}

/// The gaps between the heights the mesh's points are on, bottom to top.
fn gaps(b: &Blocking, segments: u32) -> Vec<f64> {
    let mesh = b.mesh(segments, |_, _| None);
    let mut z: Vec<f64> = mesh.points.iter().map(|p| p[2]).collect();
    z.sort_by(f64::total_cmp);
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    z.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn edges_that_continue_the_grading_grow_on_from_the_one_below() {
    let (mut b, levels) = column();
    for (e, low) in &levels[0] {
        b.set_edge_grading(*e, Some((*low, Grading::First(0.05))))
            .unwrap();
    }
    for level in &levels[1..] {
        for (e, low) in level {
            b.set_edge_grading(*e, Some((*low, Grading::Continue)))
                .unwrap();
        }
    }
    // Ten cells, five and two up the column: each block's cells go on
    // growing from the last one under it, whatever their number.
    b.set_sheet_segments(levels[1][0].0, 5).unwrap();
    b.set_sheet_segments(levels[2][0].0, 2).unwrap();
    let g = gaps(&b, 10);
    assert_eq!(g.len(), 17);
    assert!((g[0] - 0.05).abs() < 1e-9);
    // Across each level, a cell as long as the one under it.
    for at in [10, 15] {
        assert!(
            (g[at] - g[at - 1]).abs() < 1e-9,
            "{} after {} at cell {at}",
            g[at],
            g[at - 1]
        );
    }
    // And growing all the way.
    for w in g.windows(2) {
        assert!(w[1] > w[0] - 1e-9, "{g:?}");
    }
}

#[test]
fn an_edge_that_continues_nothing_is_even() {
    // The bottom ones continue what ends where they start — nothing — and
    // so do the others, all the way up: every cell the same.
    let (mut b, levels) = column();
    for level in &levels {
        for (e, low) in level {
            b.set_edge_grading(*e, Some((*low, Grading::Continue)))
                .unwrap();
        }
    }
    for gap in gaps(&b, 10) {
        assert!((gap - 0.1).abs() < 1e-9, "{gap}");
    }
}

#[test]
fn a_loop_of_edges_each_going_on_from_the_last_is_even() {
    // Round the bottom of a cube, each edge from where the one before it
    // ends: none of them starts anywhere, and the mesher does not go round
    // for ever looking.
    let mut b = Blocking::new().unwrap();
    b.add_block(cube_corners([0.0; 3], 1.0)).unwrap();
    let ring = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let node = |b: &Blocking, xy: [f64; 2]| {
        b.nodes()
            .find(|(_, p)| p[0] == xy[0] && p[1] == xy[1] && p[2] == 0.0)
            .unwrap()
            .0
    };
    for k in 0..4 {
        let (from, to) = (node(&b, ring[k]), node(&b, ring[(k + 1) % 4]));
        let edge = b
            .edges()
            .find(|(_, p, q, _)| (*p == from && *q == to) || (*p == to && *q == from))
            .unwrap()
            .0;
        b.set_edge_grading(edge, Some((from, Grading::Continue)))
            .unwrap();
    }
    let mesh = b.mesh(4, |_, _| None);
    for p in &mesh.points {
        for x in &p[..2] {
            assert!(((x * 4.0).round() - x * 4.0).abs() < 1e-9, "{p:?}");
        }
    }
}

#[test]
fn going_on_from_a_cell_longer_than_the_edge_allows_is_even() {
    // Two cells across the bottom block, the first 0.01: the second is
    // 0.99. Going on from it, the middle block's ten cells would be one of
    // 0.99 and nine crushed into the hundredth left; they are even instead.
    let (mut b, levels) = column();
    for (e, low) in &levels[0] {
        b.set_edge_grading(*e, Some((*low, Grading::First(0.01))))
            .unwrap();
    }
    for level in &levels[1..] {
        for (e, low) in level {
            b.set_edge_grading(*e, Some((*low, Grading::Continue)))
                .unwrap();
        }
    }
    b.set_sheet_segments(levels[0][0].0, 2).unwrap();
    let g = gaps(&b, 10);
    assert_eq!(g.len(), 22);
    assert!((g[0] - 0.01).abs() < 1e-9 && (g[1] - 0.99).abs() < 1e-9);
    for gap in &g[2..] {
        assert!((gap - 0.1).abs() < 1e-9, "{gap} in {g:?}");
    }
}
