//! The fields an advancing front is steered by, on a sphere inside a
//! sphere: radii `A` and `B`, where `phi` is known — `(r - A) / (B - A)`
//! — and every streamline is a ray from the centre.

use gecko_geom::field::{Asked, Fields, Soup, Where};

const A: f64 = 1.0;
const B: f64 = 5.0;

/// An icosphere of radius `r`, its triangles subdivided `levels` times.
fn sphere(r: f64, levels: u32) -> Vec<[[f64; 3]; 3]> {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    let mut v: Vec<[f64; 3]> = vec![
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let mut f: Vec<[usize; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..levels {
        let mut next = Vec::new();
        let mut mid = std::collections::HashMap::new();
        let mut half = |a: usize, b: usize, v: &mut Vec<[f64; 3]>| {
            *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                v.push([0, 1, 2].map(|k| (v[a][k] + v[b][k]) / 2.0));
                v.len() - 1
            })
        };
        for [a, b, c] in f {
            let (ab, bc, ca) = (half(a, b, &mut v), half(b, c, &mut v), half(c, a, &mut v));
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        f = next;
    }
    let on = |p: [f64; 3]| {
        let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        p.map(|x| x * r / n)
    };
    f.iter().map(|t| t.map(|i| on(v[i]))).collect()
}

fn fields(resolution: usize, smoothing: u32) -> Fields {
    Fields::new(
        &Soup::new(sphere(A, 4)),
        &Soup::new(sphere(B, 4)),
        &Asked {
            resolution,
            smoothing,
        },
    )
    .expect("two surfaces")
}

fn radius(p: [f64; 3]) -> f64 {
    (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
}

#[test]
fn the_closest_point_of_a_soup_is_the_nearest_triangle_s() {
    // Against every triangle in turn: the hierarchy finds the same.
    let tris = sphere(A, 3);
    let soup = Soup::new(tris.clone());
    for p in [
        [2.0, 0.3, -0.1],
        [0.1, 0.2, 0.3],
        [-3.0, 4.0, 1.0],
        [0.0, 0.0, 0.0],
    ] {
        let (_, d) = soup.closest(p).unwrap();
        let brute = tris
            .iter()
            .map(|t| {
                // The nearest corner bounds it; good enough to compare.
                let s = Soup::new(vec![*t]);
                s.closest(p).unwrap().1
            })
            .fold(f64::INFINITY, f64::min);
        assert!((d - brute).abs() < 1e-12, "{d} against {brute} at {p:?}");
    }
}

#[test]
fn the_fluid_is_between_the_spheres_and_nowhere_else() {
    let f = fields(32, 0);
    for n in 0..f.phi.len() {
        let r = radius(f.point(n));
        let margin = f.step;
        if r > A + margin && r < B - margin {
            assert_eq!(f.place[n], Where::Fluid, "radius {r}");
        }
        if r < A - margin || r > B + margin {
            assert_eq!(f.place[n], Where::Elsewhere, "radius {r}");
        }
    }
}

#[test]
fn phi_is_the_share_of_the_way_out() {
    // The distances are exact at the nodes, but the spheres are facets:
    // within the facets' sag, and the interpolation's.
    let f = fields(48, 0);
    for r in [1.5, 2.0, 3.0, 4.0, 4.5] {
        for dir in [
            [1.0, 0.0, 0.0],
            [0.6, 0.8, 0.0],
            [0.0, -0.6, 0.8],
            [0.57735, 0.57735, 0.57735],
        ] {
            let p = dir.map(|x| x * r);
            let want = (r - A) / (B - A);
            let got = f.phi_at(p).expect("in the fluid");
            assert!(
                (got - want).abs() < 0.02,
                "r = {r}, {dir:?}: {got} for {want}"
            );
        }
    }
}

#[test]
fn a_streamline_goes_straight_out_to_its_level() {
    let f = fields(48, 4);
    for dir in [
        [1.0, 0.0, 0.0],
        [0.6, 0.8, 0.0],
        [0.0, -0.6, 0.8],
        [-0.57735, 0.57735, -0.57735],
    ] {
        let from = dir.map(|x| x * 1.3);
        for level in [0.25, 0.5, 0.75, 0.95] {
            let to = f.follow(from, level).expect("a way out");
            let want = A + level * (B - A);
            assert!(
                (radius(to) - want).abs() < 0.05 * (B - A),
                "level {level}: radius {} for {want}",
                radius(to)
            );
            // Radial: the end is where the start pointed.
            let out = to.map(|x| x / radius(to));
            let cos = (0..3).map(|k| out[k] * dir[k]).sum::<f64>();
            assert!(
                cos > 0.995,
                "level {level}, {dir:?}: turned by {} degrees",
                cos.acos().to_degrees()
            );
        }
    }
}

#[test]
fn a_ray_goes_its_own_way_to_the_level() {
    // Not along the field: across it, at 45° to the radius, and stopping
    // where phi reaches the level all the same.
    let f = fields(48, 4);
    let from = [1.3, 0.0, 0.0];
    let way = [1.0, 1.0, 0.0];
    let to = f.reach(from, way, 0.5).expect("a way out");
    let want = A + 0.5 * (B - A);
    assert!(
        (radius(to) - want).abs() < 0.05 * (B - A),
        "radius {}",
        radius(to)
    );
    // On the ray, not on the radius through the start.
    assert!(
        (to[1] - (to[0] - 1.3)).abs() < 1e-9,
        "off the ray at {to:?}"
    );
    assert!(to[2].abs() < 1e-9, "off the ray at {to:?}");
    // A way with no length is no way.
    assert!(f.reach(from, [0.0; 3], 0.5).is_none());
}

#[test]
fn as_far_as_the_field_goes_is_by_the_far_field() {
    // Within a cell of the far field the grid reads the wall's own nodes,
    // either side of it: as far as the streamline gets is by the far field
    // — on whichever side — and on the radius. It is put onto the far
    // field after.
    let f = fields(48, 4);
    let dir = [0.0, 0.6, 0.8];
    let to = f.follow_far(dir.map(|x| x * 1.3)).expect("somewhere");
    let cell = 2.0 * B / 47.0;
    assert!(
        (radius(to) - B).abs() < 2.0 * cell,
        "stopped at radius {}",
        radius(to)
    );
    let cos = (0..3).map(|k| to[k] / radius(to) * dir[k]).sum::<f64>();
    assert!(cos > 0.995, "turned by {} degrees", cos.acos().to_degrees());
}
