//! Quadrangles along the medial axis: the templates, the whole numbers given
//! to their sides, and the mesh these make.

use gecko_geom::medial::{Kind, MedialAxis};
use gecko_geom::tmesh::{TMesh, TMeshError};
use gecko_geom::Geometry;

const ALL: [&str; 9] = [
    "frame_square.msh",
    "frame_ell.msh",
    "frame_ring.msh",
    "frame_disk.msh",
    "frame_sharp.msh",
    "frame_hytrv1_fine.msh",
    "medial_cusp.msh",
    "medial_disk16.msh",
    "medial_two_arcs.msh",
];

fn axis(name: &str, size: Option<f64>) -> MedialAxis {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    let g = Geometry::read(&std::fs::read_to_string(path).unwrap()).unwrap();
    MedialAxis::of(&g, 1, &[1], None, size).unwrap()
}

#[test]
fn each_piece_has_the_template_of_its_colour() {
    for name in ALL {
        let m = axis(name, None);
        let t = TMesh::of(&m);
        if m.pieces.is_empty() {
            // A disk: a square, and four round it.
            assert_eq!(t.faces.len(), 5, "{name}");
            continue;
        }
        let [along, diagonal, corner, round] = m.counts();
        assert_eq!(
            t.faces.len(),
            2 * along + 3 * diagonal + corner + 3 * round,
            "{name}"
        );
        assert_eq!(t.corners.len(), corner, "{name}");
        // Round each face the sides follow on from each other, and no edge
        // is of more than two faces, or of two on the boundary.
        let mut of = vec![0; t.edges.len()];
        for f in &t.faces {
            let mut at: Vec<(usize, usize)> = Vec::new();
            for &(e, along) in f.iter().flatten() {
                let [a, b] = t.edges[e].ends;
                at.push(if along { (a, b) } else { (b, a) });
                of[e] += 1;
            }
            for k in 0..at.len() {
                assert_eq!(at[k].1, at[(k + 1) % at.len()].0, "{name}");
            }
        }
        for (e, n) in t.edges.iter().zip(of) {
            assert_eq!(n, if e.boundary { 1 } else { 2 }, "{name}");
        }
    }
}

#[test]
fn whole_numbers_make_a_mesh_at_any_size() {
    for name in ALL {
        // Pieces of three lengths: one of the axis's own choosing, then
        // shorter and longer ones.
        for pieces in [None, Some(0.04), Some(0.5)] {
            let span = axis(name, None).span;
            let t = TMesh::of(&axis(name, pieces.map(|s| s * span)));
            let mut before = usize::MAX;
            for share in [0.05, 0.1, 0.3, 1.0, 1e6] {
                let size = share * span;
                let x = t.quantized(size).unwrap();
                assert!(t.is_quantized_by(&x), "{name} at {share}");
                let (mesh, used) = t.meshed(size).unwrap();
                assert!(used <= size);
                // Fewer as they are asked for longer: not always by one
                // strip or two, but never many more.
                assert!(mesh.quads.len() < before.saturating_add(8), "{name}");
                before = mesh.quads.len();
                assert_eq!(mesh.corners.len(), t.corners.len(), "{name}");
            }
        }
    }
}

#[test]
fn a_square_is_a_grid_and_a_disk_has_four_points_of_three() {
    let t = TMesh::of(&axis("frame_square.msh", None));
    let (mesh, _) = t.meshed(0.1).unwrap();
    assert_eq!(mesh.irregular(), (0, 0));
    assert!((64..=144).contains(&mesh.quads.len()));
    let t = TMesh::of(&axis("medial_disk16.msh", None));
    assert_eq!(t.kinds, [Kind::Round; 5]);
    let (mesh, _) = t.meshed(1e3).unwrap();
    assert_eq!((mesh.quads.len(), mesh.irregular()), (5, (4, 0)));
}

#[test]
fn round_a_ring_there_is_nothing_irregular() {
    let (mesh, _) = TMesh::of(&axis("frame_ring.msh", None))
        .meshed(0.15)
        .unwrap();
    assert_eq!(mesh.irregular(), (0, 0));
}

#[test]
fn a_size_must_be_one() {
    let t = TMesh::of(&axis("frame_square.msh", None));
    for size in [0.0, -1.0, f64::NAN] {
        assert!(matches!(t.meshed(size), Err(TMeshError::OutOfRange(_))));
    }
}
