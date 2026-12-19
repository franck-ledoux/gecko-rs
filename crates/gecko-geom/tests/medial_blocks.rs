//! Planar surfaces blocked along their medial axis.

use std::collections::{BTreeSet, HashMap};

use gecko_geom::frame::{Patch, PointOn, SideOn};
use gecko_geom::medial::MedialAxis;
use gecko_geom::medial_blocks::{together, BlocksError, MedialBlocks};
use gecko_geom::Geometry;

fn patch(name: &str) -> Patch {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    let g = Geometry::read(&std::fs::read_to_string(path).unwrap()).unwrap();
    Patch::of(&g, 1).unwrap()
}

/// Blocked, and what any blocking must be: every quadrangle the way the
/// surface is wound, meeting side to side, with its boundary on the curves,
/// all of them, and what is inside on the surface.
fn blocked(name: &str, size: Option<f64>) -> MedialBlocks {
    let p = patch(name);
    let axis = MedialAxis::on(&p, None, None).unwrap();
    let b = MedialBlocks::of(&p, &axis, size).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(b.worst > 0.0, "{name}");
    assert!(b.missed.is_empty(), "{name}: {:?}", b.missed);
    let l = &b.layout;
    let mut sides: HashMap<(usize, usize), &SideOn> = HashMap::new();
    for (q, on) in l.quads.iter().zip(&l.sides) {
        for k in 0..4 {
            let side = (q[k], q[(k + 1) % 4]);
            assert!(sides.insert(side, &on[k]).is_none(), "{name}");
        }
    }
    let mut curves = BTreeSet::new();
    for ((a, b), on) in &sides {
        match on {
            SideOn::Surface => assert!(sides.contains_key(&(*b, *a)), "{name}"),
            SideOn::Curves(c) => {
                assert!(!sides.contains_key(&(*b, *a)), "{name}");
                assert_ne!(l.on[*a], PointOn::Surface, "{name}");
                curves.extend(c.iter().copied());
            }
        }
    }
    assert_eq!(curves.into_iter().collect::<Vec<_>>(), p.curves(), "{name}");
    b
}

#[test]
fn simple_shapes_have_as_few_blocks_as_they_can() {
    // A square is one, and a disk a square and four round it.
    let square = blocked("frame_square.msh", None);
    assert_eq!(square.layout.quads.len(), 1);
    assert!(square.good && square.worst > 0.999);
    for name in ["frame_disk.msh", "medial_disk16.msh"] {
        let disk = blocked(name, None);
        assert_eq!(disk.layout.quads.len(), 5, "{name}");
        assert_eq!(disk.layout.singular, (4, 0), "{name}");
    }
    // Round a ring, nothing irregular.
    let ring = blocked("frame_ring.msh", None);
    assert_eq!(ring.layout.singular, (0, 0));
    assert!((4..=6).contains(&ring.layout.quads.len()));
    // An L: three would do, and a few more are allowed.
    let ell = blocked("frame_ell.msh", None);
    assert!(ell.layout.quads.len() <= 6, "{}", ell.layout.quads.len());
}

#[test]
fn every_corner_of_the_boundary_has_a_point() {
    for name in ["frame_square.msh", "frame_ell.msh", "frame_sharp.msh"] {
        let b = blocked(name, None);
        let p = patch(name);
        let corners: Vec<&PointOn> = b
            .layout
            .on
            .iter()
            .filter(|on| matches!(on, PointOn::Corner(_)))
            .collect();
        // The L's corner turning in too.
        assert_eq!(corners.len(), p.curves().len(), "{name}");
    }
}

#[test]
fn rounded_shapes_and_cusps() {
    let b = blocked("frame_hytrv1_fine.msh", None);
    assert!(b.good, "{}", b.worst);
    assert!(b.layout.quads.len() < 40);
    // In the tip between two arcs touching no block is square, but none is
    // turned over: `blocked` looks.
    for name in ["medial_cusp.msh", "medial_two_arcs.msh"] {
        blocked(name, None);
    }
}

#[test]
fn a_size_gives_more_of_them() {
    for name in ["frame_square.msh", "frame_ell.msh", "frame_disk.msh"] {
        let few = blocked(name, None).layout.quads.len();
        let more = blocked(name, Some(0.15)).layout.quads.len();
        assert!(more > 2 * few, "{name}: {few} then {more}");
    }
    let p = patch("frame_square.msh");
    let axis = MedialAxis::on(&p, None, None).unwrap();
    for size in [0.0, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            MedialBlocks::of(&p, &axis, Some(size)),
            Err(BlocksError::Mesh(_))
        ));
    }
}

/// The planar surfaces of a body, done at once: on every curve two of them
/// share, the same points, to the last digit, and none folded.
#[test]
fn surfaces_done_together_have_the_same_points_where_they_meet() {
    // Strips go round the whole of S4, some back to where they began by the
    // side they left from; on B21 one surface cannot be done with the rest.
    for (name, size, left) in [("mambo_S4.msh", Some(30.0), 0), ("mambo_B21.msh", None, 1)] {
        let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
        let g = Geometry::read(&std::fs::read_to_string(path).unwrap()).unwrap();
        let patches: Vec<Patch> = g
            .surfaces()
            .iter()
            .filter_map(|s| Patch::of(&g, s.tag).ok())
            .filter(|p| MedialAxis::is_for(p).is_ok())
            .collect();
        let found = together(&patches, size, None).unwrap();
        assert_eq!(found.left.len(), left, "{name}: {:?}", found.left);
        assert_eq!(found.blocks.len() + left, patches.len(), "{name}");

        // The sides along each curve, as the two places each joins.
        let mut on: HashMap<i32, Vec<BTreeSet<[[u64; 3]; 2]>>> = HashMap::new();
        for (k, b) in &found.blocks {
            assert!(b.worst > 0.0, "{name} {}", patches[*k].surface);
            let l = &b.layout;
            let mut here: HashMap<i32, BTreeSet<[[u64; 3]; 2]>> = HashMap::new();
            for (q, sides) in l.quads.iter().zip(&l.sides) {
                for k in 0..4 {
                    if let SideOn::Curves(c) = &sides[k] {
                        // A node on every corner: no side is on two.
                        assert_eq!(c.len(), 1, "{name}: {c:?}");
                        let mut ends =
                            [q[k], q[(k + 1) % 4]].map(|i| l.points[i].map(f64::to_bits));
                        ends.sort_unstable();
                        here.entry(c[0]).or_default().insert(ends);
                    }
                }
            }
            for (c, sides) in here {
                on.entry(c).or_default().push(sides);
            }
        }
        let shared: Vec<_> = on.iter().filter(|(_, s)| s.len() == 2).collect();
        assert!(shared.len() >= 10, "{name}: {}", shared.len());
        for (c, sides) in shared {
            assert_eq!(sides[0], sides[1], "{name}: curve {c}");
        }
    }
}
