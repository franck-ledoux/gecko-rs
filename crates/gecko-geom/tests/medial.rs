//! The medial axis of planar surfaces, where it can be told by hand.

use gecko_geom::medial::{Kind, MedialAxis, MedialError};
use gecko_geom::Geometry;

type V = [f64; 3];

fn read(name: &str) -> Geometry {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    Geometry::read(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn axis(name: &str) -> MedialAxis {
    MedialAxis::of(&read(name), 1, &[1], None, None).unwrap()
}

fn dist(a: V, b: V) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// Twice the area of a polygon in the plane z = 0, positive turning left.
fn area(p: &[V]) -> f64 {
    (0..p.len())
        .map(|k| {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            0.5 * (a[0] * b[1] - a[1] * b[0])
        })
        .sum()
}

/// No quadrangle turned over, and all together the surface.
fn covers(m: &MedialAxis) {
    let surface: f64 = m.boundary.iter().map(|r| area(r)).sum();
    // Seen from the side it faces.
    let side = surface.signum();
    let surface = surface.abs();
    let mut all = 0.0;
    for piece in &m.pieces {
        for (k, feet) in piece.feet.iter().enumerate() {
            let last = piece.path[piece.path.len() - 1];
            let mut p = [feet[1], feet[0], piece.path[0], last];
            if k == 1 {
                p.reverse();
            }
            let a = side * area(&p);
            assert!(a > 0.0, "{:?} turned over: {a:e}", piece.kind);
            all += a;
        }
    }
    // The feet go straight where the boundary bends between two.
    assert!((surface - all).abs() < 0.02 * surface, "{all} of {surface}");
}

#[test]
fn a_square_has_its_two_diagonals() {
    let m = axis("frame_square.msh");
    assert_eq!((m.branches, m.ends.len(), m.branchings.len()), (4, 4, 1));
    let [along, diagonal, corner, round] = m.counts();
    assert_eq!((along, corner, round), (0, 4, 0));
    assert!(diagonal > 0);
    assert!(m.pieces.iter().all(|p| p.cosine.abs() < 1e-2));
    assert_eq!(m.moved, 0.0);
    covers(&m);
}

#[test]
fn round_a_corner_turning_in_the_feet_stay_near_it() {
    // An L: the two arms, the five corners turning out, and the axis bent
    // round the one turning in, which many pieces have a foot near.
    let m = axis("frame_ell.msh");
    assert_eq!((m.branches, m.ends.len(), m.branchings.len()), (7, 5, 3));
    assert!(m.ends.iter().all(|(_, k)| *k == Kind::Corner));
    covers(&m);
    // None of them jumps: no foot goes further than a few pieces.
    for piece in &m.pieces {
        for f in &piece.feet {
            assert!(dist(f[0], f[1]) < 2.0 * m.size);
        }
    }
}

#[test]
fn a_ring_is_gone_round_and_a_disk_is_one_point() {
    let m = axis("frame_ring.msh");
    assert_eq!((m.branches, m.ends.len(), m.branchings.len()), (1, 0, 0));
    assert_eq!(m.boundary.len(), 2);
    assert_eq!(m.counts()[0], m.pieces.len());
    covers(&m);
    // A circle in sixteen sides is no shape with sixteen corners.
    for name in ["frame_disk.msh", "medial_disk16.msh"] {
        let m = axis(name);
        assert_eq!((m.branches, m.ends.len()), (0, 1), "{name}");
        assert!(dist(m.ends[0].0, [0.0; 3]) < 0.02 * m.span, "{name}");
        assert!(m.ends_before > 10 && m.moved <= m.tolerance, "{name}");
    }
}

#[test]
fn down_to_a_cusp() {
    // A line and the circle touching it, then two circles touching from
    // the inside, finer: the circles between the two sides go on to
    // nothing, every quadrangle the right way round and the axis inside.
    for (name, branchings) in [("medial_cusp.msh", 1), ("medial_two_arcs.msh", 1)] {
        let m = axis(name);
        assert_eq!(
            (m.ends.len(), m.branchings.len()),
            (3, branchings),
            "{name}"
        );
        assert!(m.ends.iter().any(|(p, _)| dist(*p, [0.0; 3]) < 0.1));
        covers(&m);
        // No zigzag: each line hardly longer than the way between its ends.
        for piece in &m.pieces {
            let p = &piece.path;
            let long: f64 = p.windows(2).map(|w| dist(w[0], w[1])).sum();
            let straight = dist(p[0], p[p.len() - 1]);
            assert!(long < 1.1 * straight, "{name}: {long} for {straight}");
        }
    }
}

#[test]
fn every_point_of_it_is_as_far_from_both_sides() {
    let g = read("frame_hytrv1_fine.msh");
    let m = MedialAxis::of(&g, 1, &[1], None, None).unwrap();
    // Three rounded ends and one branching, of thirty before.
    assert_eq!((m.branches, m.ends.len(), m.branchings.len()), (3, 3, 1));
    assert_eq!(m.counts()[3], 3);
    assert!(m.ends_before > 20);
    assert!(m.moved <= m.tolerance);
    for piece in &m.pieces {
        for end in [0, 1] {
            let p = [piece.path[0], piece.path[piece.path.len() - 1]][end];
            let [l, r] = [0, 1].map(|s| dist(p, piece.feet[s][end]));
            assert!((l - r).abs() < 0.02 * m.span, "{l} and {r}");
        }
    }
    // With no tolerance nothing is moved, and every one of them stays.
    let all = MedialAxis::of(&g, 1, &[1], Some(0.0), None).unwrap();
    assert_eq!(all.moved, 0.0);
    assert!(all.ends.len() > 20);
}

#[test]
fn what_it_cannot_do_is_said() {
    let bent = read("frame_octant.msh");
    assert!(matches!(
        MedialAxis::of(&bent, 1, &[1], None, None),
        Err(MedialError::NotPlanar { surface: 1, .. })
    ));
    let flat = read("frame_square.msh");
    for (tolerance, size) in [
        (Some(-1.0), None),
        (None, Some(0.0)),
        (Some(f64::NAN), None),
    ] {
        let e = MedialAxis::of(&flat, 1, &[1], tolerance, size).unwrap_err();
        assert!(matches!(e, MedialError::OutOfRange(_)), "{e}");
    }
}
