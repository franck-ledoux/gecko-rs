//! Planes of symmetry found on real models: a half dome cut along a plane,
//! whole primitives, and a part of the Mambo benchmark.

use gecko_geom::symmetry::{self, Kind, Plane, TOLERANCE};
use gecko_geom::{Geometry, CORNER, CURVE, SURFACE};

fn fixture(path: &str) -> String {
    let at = format!("{}/../{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{at}: {e}"))
}

fn cad(name: &str) -> Geometry {
    let (cad, _) = gecko_geom::gcad::read(&fixture(&format!("gecko-geom/tests/data/{name}")))
        .expect("a .gcad fixture");
    cad.into_geometry().expect("a tessellated model")
}

fn square_to(plane: &Plane, axis: usize) -> bool {
    (plane.normal[axis].abs() - 1.0).abs() < 1e-9
}

#[test]
fn a_half_dome_is_cut_along_its_floor() {
    // The vehicle, a hemisphere of radius 1 on y = 0, inside a far field of
    // radius 5, both cut along y = 0: surfaces 2 and 3 the floor.
    let dome = Geometry::read(&fixture("gecko-lua/tests/fixtures/dome.msh")).unwrap();
    let found = symmetry::planes(&dome, TOLERANCE);
    let cuts: Vec<_> = found.iter().filter(|s| s.kind == Kind::Cut).collect();
    assert_eq!(cuts.len(), 1, "{found:#?}");
    let cut = cuts[0];
    assert!(square_to(&cut.plane, 1), "{:?}", cut.plane);
    assert!(cut.plane.height([0.0, 0.0, 0.0]).abs() < 1e-9);
    assert_eq!(cut.surfaces, vec![2, 3]);
    // What is in the plane is its own image; the dome is not in it.
    assert_eq!(cut.image((SURFACE, 2)), Some((SURFACE, 2)));
    assert_eq!(cut.image((CURVE, 7)), Some((CURVE, 7)));
    assert_eq!(cut.image((CORNER, 3)), Some((CORNER, 3)));
    assert_eq!(cut.image((SURFACE, 4)), None);
    // And it is a mirror in x = 0 and in z = 0, pairing the two halves of
    // the floor across x = 0.
    let mirrors: Vec<_> = found.iter().filter(|s| s.kind == Kind::Mirror).collect();
    assert_eq!(mirrors.len(), 2, "{found:#?}");
    let x = mirrors
        .iter()
        .find(|s| square_to(&s.plane, 0))
        .expect("x = 0");
    assert_eq!(x.image((SURFACE, 2)), Some((SURFACE, 3)));
    assert_eq!(x.image((SURFACE, 4)), Some((SURFACE, 4)));
    assert!(mirrors.iter().any(|s| square_to(&s.plane, 2)));
    // The plane the dome was cut along is not a mirror of it.
    assert!(symmetry::about(&dome, cut.plane, TOLERANCE).is_some_and(|s| s.kind == Kind::Cut));
}

#[test]
fn a_cylinder_is_symmetric_across_its_middle_and_its_axis() {
    let cylinder = cad("cylinder.gcad");
    let found = symmetry::planes(&cylinder, TOLERANCE);
    let mirrors: Vec<_> = found.iter().filter(|s| s.kind == Kind::Mirror).collect();
    // Across the middle, square to the axis, and the two planes of the
    // axes through it.
    assert_eq!(mirrors.len(), 3, "{found:#?}");
    for axis in 0..3 {
        assert!(mirrors.iter().any(|s| square_to(&s.plane, axis)), "{axis}");
    }
    for s in &mirrors {
        // The facets' sag, at most: the circles are in thirty.
        assert!(s.off <= 0.01, "{s:?}");
        // Its images are each other's, where they are of one kind.
        for (e, i) in &s.image {
            if e.0 == i.0 {
                assert_eq!(s.image(*i), Some(*e));
            }
        }
    }
    // Across the middle, the top and the bottom.
    let middle = mirrors.iter().find(|s| square_to(&s.plane, 2)).unwrap();
    assert!(middle
        .image
        .iter()
        .any(|(e, i)| e.0 == SURFACE && i.0 == SURFACE && e != i));
    // Each cap is a cut: a cylinder is half of one twice as long.
    let cuts: Vec<_> = found.iter().filter(|s| s.kind == Kind::Cut).collect();
    assert_eq!(cuts.len(), 2, "{found:#?}");
    assert!(
        found[..3].iter().all(|s| s.kind == Kind::Mirror),
        "mirrors first"
    );
}

#[test]
fn a_plane_off_the_middle_is_nothing() {
    let cylinder = cad("cylinder.gcad");
    let all = symmetry::planes(&cylinder, TOLERANCE);
    let plane = all[0].plane;
    let shifted = Plane::new(plane.point.map(|x| x + 0.1), plane.normal).unwrap();
    assert!(symmetry::about(&cylinder, shifted, TOLERANCE).is_none());
}

#[test]
fn a_flat_face_the_model_meets_aslant_is_no_cut() {
    // A cone's base is flat, with the whole cone on one side of it — and
    // the side meets it aslant: half of nothing. A cylinder's caps, met
    // square, are cuts.
    let cone = cad("cone.gcad");
    let found = symmetry::planes(&cone, TOLERANCE);
    assert!(found.iter().all(|s| s.kind == Kind::Mirror), "{found:#?}");
    assert!(!found.is_empty(), "a cone is its own image across its axis");
}

/// A flat strip from x = -1 to 1, cut into surfaces differently on the two
/// sides of x = 0: one on the left, two on the right, at x = 1/2.
fn strip() -> Geometry {
    use gecko_geom::msh::{Element, Msh, TRIANGLE};
    let mut msh = Msh::default();
    for (tag, a, b) in [(1, -1.0, 0.0), (2, 0.0, 0.5), (3, 0.5, 1.0)] {
        let mut corner = |p: [f64; 3]| match msh.nodes.iter().position(|q| *q == p) {
            Some(k) => k as u32,
            None => {
                msh.nodes.push(p);
                (msh.nodes.len() - 1) as u32
            }
        };
        let c = [[a, 0.0, 0.0], [b, 0.0, 0.0], [b, 1.0, 0.0], [a, 1.0, 0.0]].map(&mut corner);
        for nodes in [[c[0], c[1], c[2]], [c[0], c[2], c[3]]] {
            msh.elements.push(Element {
                kind: TRIANGLE,
                physical: 0,
                entity: tag,
                nodes,
            });
        }
    }
    Geometry::of(&msh).expect("a geometry")
}

#[test]
fn a_mirror_whose_surfaces_do_not_all_pair_is_a_mirror_all_the_same() {
    let found = symmetry::planes(&strip(), TOLERANCE);
    let x = found
        .iter()
        .find(|s| s.kind == Kind::Mirror && square_to(&s.plane, 0))
        .unwrap_or_else(|| panic!("x = 0 is a mirror of the strip: {found:#?}"));
    // The left surface and the first of the right pair; the second has no
    // image, the left one being the first's.
    assert_eq!(x.image((SURFACE, 1)), Some((SURFACE, 2)));
    assert_eq!(x.image((SURFACE, 2)), Some((SURFACE, 1)));
    assert_eq!(x.image((SURFACE, 3)), None);
}
