//! Cutting a surface into quadrangles along its cross field.

use std::collections::HashMap;

use gecko_geom::frame::{CrossField, FrameError, Layout, PointOn, SideOn};
use gecko_geom::Geometry;

fn read(name: &str) -> Geometry {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    Geometry::read(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn layout(name: &str) -> Layout {
    let g = read(name);
    Layout::of(&g, g.surfaces()[0].tag).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// How many quadrangles each point is a corner of.
fn valences(l: &Layout) -> HashMap<usize, usize> {
    let mut out = HashMap::new();
    for q in &l.quads {
        for &v in q {
            *out.entry(v).or_insert(0) += 1;
        }
    }
    out
}

/// Every quadrangle turns the way the surface does: its diagonals' cross
/// product points the way the triangles' normals do, nearby.
fn wound_as_the_surface(l: &Layout, normal: impl Fn([f64; 3]) -> [f64; 3]) {
    for q in &l.quads {
        let [a, b, c, d] = q.map(|k| l.points[k]);
        let (u, v) = (
            [0, 1, 2].map(|i| c[i] - a[i]),
            [0, 1, 2].map(|i| d[i] - b[i]),
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let m = [0, 1, 2].map(|i| (a[i] + b[i] + c[i] + d[i]) / 4.0);
        let s = normal(m);
        assert!(
            n[0] * s[0] + n[1] * s[1] + n[2] * s[2] > 0.0,
            "{q:?} turned over"
        );
    }
}

#[test]
fn a_square_is_one_quadrangle_on_its_four_corners() {
    let l = layout("frame_square.msh");
    assert_eq!(l.singular, (0, 0));
    assert_eq!(l.lines, 0);
    assert_eq!(l.quads.len(), 1);
    assert!(
        l.on.iter().all(|o| matches!(o, PointOn::Corner(_))),
        "{:?}",
        l.on
    );
    for side in &l.sides[0] {
        assert!(
            matches!(side, SideOn::Curves(c) if c.len() == 1),
            "{side:?}"
        );
    }
}

#[test]
fn an_ell_is_cut_by_the_two_lines_from_its_inside_corner() {
    let l = layout("frame_ell.msh");
    assert_eq!(l.singular, (0, 0));
    assert_eq!(l.lines, 2);
    assert_eq!(l.quads.len(), 3);
    // The corner turning in is a corner of all three.
    let v = valences(&l);
    let inside = (0..l.points.len())
        .find(|&k| {
            let p = l.points[k];
            (p[0] - 1.0).abs() < 1e-9 && (p[1] - 1.0).abs() < 1e-9
        })
        .expect("the corner at (1, 1)");
    assert_eq!(v[&inside], 3);
    // The lines end square across, at (1, 0) and (0, 1), on curves.
    for (x, y) in [(1.0, 0.0), (0.0, 1.0)] {
        let k = (0..l.points.len())
            .find(|&k| (l.points[k][0] - x).abs() < 0.05 && (l.points[k][1] - y).abs() < 0.05)
            .unwrap_or_else(|| panic!("a line's end near ({x}, {y}): {:?}", l.points));
        assert!(matches!(l.on[k], PointOn::Curve(_)), "{:?}", l.on[k]);
    }
    wound_as_the_surface(&l, |_| [0.0, 0.0, 1.0]);
}

#[test]
fn a_disk_has_four_singularities_and_five_quadrangles() {
    let l = layout("frame_disk.msh");
    assert_eq!(l.singular, (4, 0));
    // Four lines between the singularities, round the middle, and one
    // from each out to the rim.
    assert_eq!(l.lines, 8);
    assert_eq!(l.quads.len(), 5);
    let v = valences(&l);
    let middle: Vec<usize> = (0..l.points.len())
        .filter(|k| l.on[*k] == PointOn::Surface)
        .collect();
    assert_eq!(middle.len(), 4);
    for k in &middle {
        assert_eq!(v[k], 3, "a singularity of valence three");
        // Spread out, not huddled in the middle as a bare Laplace solve
        // leaves them.
        let r = (l.points[*k][0].powi(2) + l.points[*k][1].powi(2)).sqrt();
        assert!(r > 0.3 && r < 0.9, "{r}");
    }
    // The middle quadrangle touches the rim nowhere.
    assert_eq!(
        l.sides
            .iter()
            .filter(|s| s.iter().all(|x| *x == SideOn::Surface))
            .count(),
        1
    );
    wound_as_the_surface(&l, |_| [0.0, 0.0, 1.0]);
}

#[test]
fn an_eighth_of_a_sphere_is_three_quadrangles_round_one_singularity() {
    let l = layout("frame_octant.msh");
    assert_eq!(l.singular, (1, 0));
    assert_eq!(l.lines, 3);
    assert_eq!(l.quads.len(), 3);
    // Every point on the sphere, the singularity near the middle.
    for p in &l.points {
        let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        assert!((r - 1.0).abs() < 0.02, "{p:?} off the sphere");
    }
    let middle = l.on.iter().position(|o| *o == PointOn::Surface).unwrap();
    let m = l.points[middle];
    for k in 0..3 {
        assert!((m[k] - 0.577).abs() < 0.1, "{m:?}");
    }
    wound_as_the_surface(&l, |p| p);
}

#[test]
fn the_field_is_unit_everywhere_and_drawn_a_cross_a_triangle() {
    let g = read("frame_disk.msh");
    let field = CrossField::of(&g, 1).unwrap();
    for c in field.node_crosses() {
        assert!(((c.re * c.re + c.im * c.im).sqrt() - 1.0).abs() < 1e-9);
    }
    // Drawn: two strokes a triangle, bar those it vanishes in.
    let strokes = field.crosses(0.01);
    assert!(strokes.len() >= 2 * (g.surfaces()[0].triangles.len() - 8));
}

#[test]
fn what_cannot_be_done_is_said() {
    let g = read("frame_square.msh");
    assert_eq!(
        Layout::of(&g, 77).unwrap_err(),
        FrameError::NoSuchSurface(77)
    );
}

/// `MODEL=path SURFACE=tag cargo test -p gecko-geom
/// --test frame probe -- --ignored --nocapture`: what the layout of one
/// surface of a model comes to, at length.
#[test]
#[ignore]
fn probe() {
    let path = std::env::var("MODEL").unwrap();
    let tag: i32 = std::env::var("SURFACE").unwrap().parse().unwrap();
    let g = Geometry::read(&std::fs::read_to_string(path).unwrap()).unwrap();
    let field = CrossField::of(&g, tag).unwrap();
    let s = field.singularities();
    eprintln!(
        "{} triangles, size {:.4}, {} singularities {:?}",
        field.patch.triangles.len(),
        field.patch.size,
        s.len(),
        s.iter().map(|s| (s.valence, s.at)).collect::<Vec<_>>()
    );
    match Layout::from_field(&field) {
        Ok(l) => eprintln!("{} quads", l.quads.len()),
        Err(e) => eprintln!("{e}"),
    }
}

#[test]
fn a_ring_no_line_reaches_is_cut_across_by_lines_of_its_own() {
    // A disk with a hole: the field runs round it with no singularity,
    // and no corner turns. Four lines are sent in across it, a quarter of
    // the way round from each other, and cut it into four quadrangles.
    let l = layout("frame_ring.msh");
    assert_eq!(l.singular, (0, 0));
    assert_eq!(l.lines, 4);
    assert_eq!(l.quads.len(), 4);
    for (q, sides) in l.quads.iter().zip(&l.sides) {
        let rims = sides
            .iter()
            .filter(|s| matches!(s, SideOn::Curves(_)))
            .count();
        assert_eq!(rims, 2, "{q:?}: one side on each rim");
    }
    wound_as_the_surface(&l, |_| [0.0, 0.0, 1.0]);
}
