//! A block structure and a plane: its blocks mirrored across the plane,
//! and how a structure is its own mirror image in one.

use gecko_core::{cube_corners, Blocking, BlockingError, CellId, Grading, Reflection};

/// The unit cube cut in two along y, at a half: two blocks side by side,
/// on x from 0 to 1.
fn two_blocks() -> Blocking {
    let mut b = Blocking::new().unwrap();
    b.add_block(cube_corners([0.0; 3], 1.0)).unwrap();
    let along_y = edge_along(&b, 1);
    b.split_sheet(along_y, 0.5).unwrap();
    b
}

/// An edge of the blocking along axis `k`.
fn edge_along(b: &Blocking, k: usize) -> CellId {
    b.edges()
        .find(|(_, p, q, _)| {
            let (x, y) = (b.position(*p).unwrap(), b.position(*q).unwrap());
            (0..3).all(|j| (j == k) != ((x[j] - y[j]).abs() < 1e-12))
        })
        .map(|(e, ..)| e)
        .expect("an edge along the axis")
}

fn x_plane(at: f64) -> Reflection {
    Reflection::new([at, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap()
}

/// Each block turned the way a block reads its corners: corner 1 along x
/// from 0, 3 along y, 4 along z, a positive volume between them.
fn right_way_out(b: &Blocking) -> bool {
    b.hexes().iter().all(|h| {
        let p = h.corners.map(|n| b.position(n).unwrap());
        let e = [1, 3, 4].map(|c| [0, 1, 2].map(|k| p[c][k] - p[0][k]));
        let det = e[0][0] * (e[1][1] * e[2][2] - e[1][2] * e[2][1])
            - e[0][1] * (e[1][0] * e[2][2] - e[1][2] * e[2][0])
            + e[0][2] * (e[1][0] * e[2][1] - e[1][1] * e[2][0]);
        det > 0.0
    })
}

#[test]
fn two_blocks_mirrored_are_four_glued_along_the_plane() {
    let mut b = two_blocks();
    let edge = edge_along(&b, 0);
    b.set_sheet_segments(edge, 7).unwrap();
    let (from, _) = b.edge_ends(edge).unwrap();
    b.set_edge_grading(edge, Some((from, Grading::First(0.05))))
        .unwrap();
    let corner = b
        .nodes()
        .find(|(_, at)| *at == [1.0, 1.0, 1.0])
        .map(|(n, _)| n)
        .unwrap();
    b.set_frozen(corner, true).unwrap();
    let first = b.blocks()[0];
    b.set_in_group(&[first], 3, true).unwrap();
    let nodes = b.nb_nodes();

    let done = b.mirror(&x_plane(0.0), 1e-9).unwrap();
    b.validate().unwrap();
    assert_eq!(b.nb_blocks(), 4);
    // The six nodes on x = 0 shared, the six others copied.
    assert_eq!(done.in_plane, 6);
    assert_eq!(done.made.len(), nodes - 6);
    assert_eq!(b.nb_nodes(), 2 * nodes - 6);
    // The two faces on the plane are between two blocks now.
    assert_eq!(done.glued, 2);
    assert!(right_way_out(&b));
    // Everything at its image's mirror.
    for (n, m) in &done.pairing.nodes {
        let (p, q) = (b.position(*n).unwrap(), b.position(*m).unwrap());
        assert_eq!([-p[0], p[1], p[2]], q);
    }
    // What was said of the cells, said of their images.
    let image = |n: CellId| done.pairing.nodes.iter().find(|p| p.0 == n).unwrap().1;
    assert!(b.is_frozen(image(corner)));
    let (_, copy_edge) = *done.pairing.edges.iter().find(|p| p.0 == edge).unwrap();
    assert_eq!(b.sheet_segments(copy_edge).unwrap(), 7);
    assert_eq!(
        b.edge_grading(copy_edge),
        Some((image(from), Grading::First(0.05)))
    );
    let (_, copy_block, _) = *done.pairing.blocks.iter().find(|p| p.0 == first).unwrap();
    assert_eq!(b.block_groups(copy_block), 1 << 3);
}

#[test]
fn blocks_on_both_sides_or_none_off_it_are_not_mirrored() {
    let mut b = two_blocks();
    let before = b.nb_blocks();
    let both = b.mirror(&x_plane(0.5), 1e-9).unwrap_err();
    assert!(
        matches!(&both, BlockingError::Mirror(why) if why.contains("on both sides of the plane")),
        "{both}"
    );
    assert_eq!(b.nb_blocks(), before);

    let mut flat = Blocking::new().unwrap();
    flat.add_face([
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 1.0],
        [0.0, 0.0, 1.0],
    ])
    .unwrap();
    let none = flat.mirror(&x_plane(0.0), 1e-9).unwrap_err();
    assert!(none.to_string().contains("nothing to mirror"), "{none}");
}

#[test]
fn nodes_within_the_tolerance_are_put_in_the_plane() {
    let mut b = two_blocks();
    let done = b.mirror(&x_plane(-1e-4), 1e-3).unwrap();
    assert_eq!(done.in_plane, 6);
    for (n, m) in &done.pairing.nodes {
        if n == m {
            assert_eq!(b.position(*n).unwrap()[0], -1e-4);
        }
    }
    b.validate().unwrap();
}

#[test]
fn a_mirrored_structure_pairs_as_it_was_mirrored() {
    let mut b = two_blocks();
    let done = b.mirror(&x_plane(0.0), 1e-9).unwrap();
    // Moved off symmetric, by a little.
    let some = done.pairing.nodes.iter().find(|(n, m)| n != m).unwrap().0;
    let p = b.position(some).unwrap();
    b.set_position(some, [p[0] + 0.03, p[1] - 0.02, p[2]])
        .unwrap();

    let found = b.mirror_pairing(&x_plane(0.0)).unwrap();
    let sorted = |v: &[(CellId, CellId)]| {
        let mut v: Vec<(u32, u32)> = v
            .iter()
            .map(|(a, b)| {
                let (a, b) = (a.get().unwrap(), b.get().unwrap());
                (a.min(b), a.max(b))
            })
            .collect();
        v.sort_unstable();
        v
    };
    assert_eq!(sorted(&found.nodes), sorted(&done.pairing.nodes));
    assert_eq!(sorted(&found.edges), sorted(&done.pairing.edges));
    assert_eq!(sorted(&found.faces), sorted(&done.pairing.faces));
    assert_eq!(found.blocks.len(), 2);
}

#[test]
fn a_grid_pairs_across_the_plane_it_is_asked_about() {
    // Two by two along x and y: its own image across x = 1/2 and across
    // y = 1/2, and in several other ways besides. The plane says which.
    let mut b = Blocking::new().unwrap();
    b.add_block(cube_corners([0.0; 3], 1.0)).unwrap();
    let e = edge_along(&b, 0);
    b.split_sheet(e, 0.5).unwrap();
    let e = edge_along(&b, 1);
    b.split_sheet(e, 0.5).unwrap();
    assert_eq!(b.nb_blocks(), 4);
    for (plane, axis) in [
        (x_plane(0.5), 0),
        (
            Reflection::new([0.0, 0.5, 0.0], [0.0, 1.0, 0.0]).unwrap(),
            1,
        ),
    ] {
        let found = b.mirror_pairing(&plane).unwrap();
        assert_eq!(
            found.nodes.len(),
            18 / 2 + 3,
            "nine pairs, three in the plane"
        );
        for (n, m) in &found.nodes {
            let (p, q) = (b.position(*n).unwrap(), b.position(*m).unwrap());
            let mut want = p;
            want[axis] = 1.0 - p[axis];
            assert!(
                (0..3).all(|k| (want[k] - q[k]).abs() < 1e-12),
                "{p:?} goes to {q:?}"
            );
        }
        // Each block a block across: none its own image.
        assert!(found.blocks.iter().all(|(x, y, _)| x != y));
    }
    // And a block across the plane, its own image: the cube cut along y
    // only, mirrored in x = 1/2.
    let b = two_blocks();
    let found = b.mirror_pairing(&x_plane(0.5)).unwrap();
    assert!(found.blocks.iter().all(|(x, y, _)| x == y));
}

#[test]
fn blocks_that_do_not_match_across_the_plane_are_not_paired() {
    // A cube beside a cube cut in two: one block on one side of x = 3/2,
    // two on the other.
    let mut b = Blocking::new().unwrap();
    b.add_block(cube_corners([0.0; 3], 1.0)).unwrap();
    b.add_block(cube_corners([2.0, 0.0, 0.0], 1.0)).unwrap();
    let far = b
        .edges()
        .find(|(_, p, q, _)| {
            let (x, y) = (b.position(*p).unwrap(), b.position(*q).unwrap());
            x[0] > 2.5 && y[0] > 2.5 && (x[1] - y[1]).abs() > 0.5
        })
        .map(|(e, ..)| e)
        .unwrap();
    b.split_sheet(far, 0.5).unwrap();
    let why = b.mirror_pairing(&x_plane(1.5)).unwrap_err().to_string();
    assert!(why.contains("not the mirror image"), "{why}");
    // Two whole cubes are, wherever the plane is: topology decides, and
    // the plane only which of the ways.
    let mut b = Blocking::new().unwrap();
    b.add_block(cube_corners([0.0; 3], 1.0)).unwrap();
    b.add_block(cube_corners([2.0, 0.0, 0.0], 1.0)).unwrap();
    let found = b.mirror_pairing(&x_plane(1.4)).unwrap();
    assert!(found.blocks.iter().all(|(x, y, _)| x != y));
}

#[test]
fn a_mesh_of_a_mirrored_structure_is_made_exactly_symmetric() {
    let mut b = two_blocks();
    // Off square, so that the mesh has something to be asymmetric about.
    let some = b
        .nodes()
        .find(|(_, at)| at[0] > 0.5)
        .map(|(n, _)| n)
        .unwrap();
    let p = b.position(some).unwrap();
    b.set_position(some, [p[0] + 0.1, p[1] + 0.05, p[2] - 0.07])
        .unwrap();
    let plane = x_plane(0.0);
    b.mirror(&plane, 1e-9).unwrap();
    let pairing = b.mirror_pairing(&plane).unwrap();
    let mut mesh = b.mesh(4, |_, _| None);
    let moved = pairing.symmetrize_mesh(&mut mesh, &plane).unwrap();
    assert!(moved > 0);
    // Every point's reflection is a point of the mesh, to the last bit.
    let points: std::collections::HashSet<[u64; 3]> =
        mesh.points.iter().map(|p| p.map(f64::to_bits)).collect();
    for p in &mesh.points {
        assert!(
            points.contains(&plane.reflect(*p).map(f64::to_bits)),
            "{p:?} has no image"
        );
    }
}
