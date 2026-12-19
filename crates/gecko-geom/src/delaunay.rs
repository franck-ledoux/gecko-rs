//! The constrained Delaunay triangulation of a region of the plane between
//! polygons: the triangles inside it, every side of the polygons one of
//! theirs, each with no other corner in sight inside its circle.
//!
//! Which side of a line and inside or outside a circle are answered
//! **exactly**: by the plain formula where its rounding cannot matter, and
//! otherwise in expansions — sums of doubles with nothing lost. A CAD model
//! is full of points on one line and on one circle, which is where the
//! plain formulas contradict themselves and a triangulation falls apart.

use std::collections::{HashSet, VecDeque};

pub(crate) type P = [f64; 2];

const NONE: usize = usize::MAX;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tangled {
    /// Two points in one place.
    Twice(usize, usize),
    /// Sides of the polygons that cross or run through a corner.
    Crossing(usize, usize),
}

// ---------------------------------------------------------------------------
// Exact signs.

/// A sum of doubles, exactly: none overlapping the next, the largest last,
/// so its sign is the last one's.
type Expansion = Vec<f64>;

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let x = a + b;
    let bv = x - a;
    (x, (a - (x - bv)) + (b - bv))
}

/// `a · b` and what rounding lost of it, by Dekker's splitting: no fused
/// multiply-add, which the page would work out in software.
fn two_product(a: f64, b: f64) -> (f64, f64) {
    let split = |a: f64| {
        let c = 134_217_729.0 * a;
        let hi = c - (c - a);
        (hi, a - hi)
    };
    let x = a * b;
    let ((ah, al), (bh, bl)) = (split(a), split(b));
    (x, al * bl - (((x - ah * bh) - al * bh) - ah * bl))
}

fn grow(e: &mut Expansion, b: f64) {
    let mut q = b;
    let mut out = Vec::with_capacity(e.len() + 1);
    for &x in e.iter() {
        let (s, lost) = two_sum(q, x);
        if lost != 0.0 {
            out.push(lost);
        }
        q = s;
    }
    if q != 0.0 {
        out.push(q);
    }
    *e = out;
}

fn plus(mut e: Expansion, f: &[f64]) -> Expansion {
    for &x in f {
        grow(&mut e, x);
    }
    e
}

fn times(e: &[f64], f: &[f64]) -> Expansion {
    let mut out = Vec::new();
    for &a in e {
        for &b in f {
            let (x, lost) = two_product(a, b);
            grow(&mut out, lost);
            grow(&mut out, x);
        }
    }
    out
}

fn negated(e: &[f64]) -> Expansion {
    e.iter().map(|x| -x).collect()
}

fn sign(e: &[f64]) -> i32 {
    e.last().map_or(0, |x| if *x > 0.0 { 1 } else { -1 })
}

fn turn_exactly(a: P, b: P, c: P) -> Expansion {
    [(a, b), (b, c), (c, a)].iter().fold(vec![], |e, (p, q)| {
        let e = plus(e, &times(&[p[0]], &[q[1]]));
        plus(e, &times(&[-p[1]], &[q[0]]))
    })
}

/// Which way `a`, `b`, `c` turn: 1 to the left, -1 to the right, 0 on one
/// line.
pub(crate) fn turn(a: P, b: P, c: P) -> i32 {
    let l = (a[0] - c[0]) * (b[1] - c[1]);
    let r = (a[1] - c[1]) * (b[0] - c[0]);
    let det = l - r;
    if det.abs() > 4.0 * f64::EPSILON * (l.abs() + r.abs()) {
        return if det > 0.0 { 1 } else { -1 };
    }
    sign(&turn_exactly(a, b, c))
}

/// Whether `d` is inside the circle through `a`, `b`, `c`, which turn to
/// the left: 1 inside, -1 outside, 0 on it.
fn in_circle(a: P, b: P, c: P, d: P) -> i32 {
    let [(ax, ay), (bx, by), (cx, cy)] = [a, b, c].map(|p| (p[0] - d[0], p[1] - d[1]));
    let lift = |x: f64, y: f64| x * x + y * y;
    let (la, lb, lc) = (lift(ax, ay), lift(bx, by), lift(cx, cy));
    let det = la * (bx * cy - by * cx) + lb * (cx * ay - cy * ax) + lc * (ax * by - ay * bx);
    let size = la * ((bx * cy).abs() + (by * cx).abs())
        + lb * ((cx * ay).abs() + (cy * ax).abs())
        + lc * ((ax * by).abs() + (ay * bx).abs());
    if det.abs() > 16.0 * f64::EPSILON * size {
        return if det > 0.0 { 1 } else { -1 };
    }
    let term = |p: P, others: [P; 3]| {
        let lift = plus(times(&[p[0]], &[p[0]]), &times(&[p[1]], &[p[1]]));
        times(&lift, &turn_exactly(others[0], others[1], others[2]))
    };
    let e = plus(term(a, [b, c, d]), &negated(&term(b, [a, c, d])));
    let e = plus(e, &term(c, [a, b, d]));
    sign(&plus(e, &negated(&term(d, [a, b, c]))))
}

// ---------------------------------------------------------------------------
// The triangulation.

struct Mesh {
    points: Vec<P>,
    /// Corners, turning to the left.
    tris: Vec<[usize; 3]>,
    /// Across side `k`, from corner `k` to `k + 1`.
    across: Vec<[usize; 3]>,
    /// A triangle at each point.
    at: Vec<usize>,
}

impl Mesh {
    fn set(&mut self, t: usize, tri: [usize; 3], across: [usize; 3]) {
        self.tris[t] = tri;
        self.across[t] = across;
        for v in tri {
            self.at[v] = t;
        }
    }

    /// Tell triangle `u` that `old` across it is `new` now.
    fn rejoin(&mut self, u: usize, old: usize, new: usize) {
        if u != NONE {
            for n in &mut self.across[u] {
                if *n == old {
                    *n = new;
                    return;
                }
            }
        }
    }

    fn side_to(&self, t: usize, u: usize) -> usize {
        (0..3)
            .find(|&k| self.across[t][k] == u)
            .expect("neighbours know each other")
    }

    /// Swap the diagonal of the two triangles either side of side `k` of
    /// `t`. From `(a, b, c)` and `(b, a, d)`: `t` is `(c, a, d)` and the
    /// other, which is returned, `(d, b, c)`.
    fn flip(&mut self, t: usize, k: usize) -> usize {
        let u = self.across[t][k];
        let j = self.side_to(u, t);
        let [a, b, c] = [0, 1, 2].map(|i| self.tris[t][(k + i) % 3]);
        let d = self.tris[u][(j + 2) % 3];
        let (bc, ca) = (self.across[t][(k + 1) % 3], self.across[t][(k + 2) % 3]);
        let (ad, db) = (self.across[u][(j + 1) % 3], self.across[u][(j + 2) % 3]);
        self.set(t, [c, a, d], [ca, ad, u]);
        self.set(u, [d, b, c], [db, bc, t]);
        self.rejoin(ad, u, t);
        self.rejoin(bc, t, u);
        u
    }

    fn insert(&mut self, v: usize, start: usize) -> Result<(), Tangled> {
        let p = self.points[v];
        let mut t = start;
        let on = 'walk: loop {
            let tri = self.tris[t];
            let mut on = [false; 3];
            for (k, on) in on.iter_mut().enumerate() {
                let side = turn(self.points[tri[k]], self.points[tri[(k + 1) % 3]], p);
                if side < 0 {
                    t = self.across[t][k];
                    continue 'walk;
                }
                *on = side == 0;
            }
            break on;
        };
        let tri = self.tris[t];
        if let Some(k) = (0..3).find(|&k| on[k] && on[(k + 2) % 3]) {
            return Err(Tangled::Twice(tri[k], v));
        }
        let mut check;
        if let Some(k) = (0..3).find(|&k| on[k]) {
            // On a side: both triangles of it in two.
            let u = self.across[t][k];
            let j = self.side_to(u, t);
            let [a, b, c] = [0, 1, 2].map(|i| tri[(k + i) % 3]);
            let d = self.tris[u][(j + 2) % 3];
            let (bc, ca) = (self.across[t][(k + 1) % 3], self.across[t][(k + 2) % 3]);
            let (ad, db) = (self.across[u][(j + 1) % 3], self.across[u][(j + 2) % 3]);
            let (t2, u2) = (self.tris.len(), self.tris.len() + 1);
            self.tris.resize(t2 + 2, [0; 3]);
            self.across.resize(t2 + 2, [NONE; 3]);
            self.set(t, [c, a, v], [ca, u, t2]);
            self.set(t2, [b, c, v], [bc, t, u2]);
            self.set(u, [a, d, v], [ad, u2, t]);
            self.set(u2, [d, b, v], [db, t2, u]);
            self.rejoin(bc, t, t2);
            self.rejoin(db, u, u2);
            check = vec![(t, 0), (t2, 0), (u, 0), (u2, 0)];
        } else {
            let [a, b, c] = tri;
            let [ab, bc, ca] = self.across[t];
            let (t2, t3) = (self.tris.len(), self.tris.len() + 1);
            self.tris.resize(t2 + 2, [0; 3]);
            self.across.resize(t2 + 2, [NONE; 3]);
            self.set(t, [a, b, v], [ab, t2, t3]);
            self.set(t2, [b, c, v], [bc, t3, t]);
            self.set(t3, [c, a, v], [ca, t, t2]);
            self.rejoin(bc, t, t2);
            self.rejoin(ca, t, t3);
            check = vec![(t, 0), (t2, 0), (t3, 0)];
        }
        // Each side opposite the new point, flipped while the point across
        // it is inside the circle.
        while let Some((t, k)) = check.pop() {
            let u = self.across[t][k];
            if u == NONE || !self.should_flip(t, k) {
                continue;
            }
            self.flip(t, k);
            check.push((t, 1));
            check.push((u, 0));
        }
        Ok(())
    }

    fn should_flip(&self, t: usize, k: usize) -> bool {
        let u = self.across[t][k];
        let j = self.side_to(u, t);
        let [a, b, c] = self.tris[t].map(|v| self.points[v]);
        in_circle(a, b, c, self.points[self.tris[u][(j + 2) % 3]]) > 0
    }

    /// The triangles round `v`, each with which of its corners `v` is. Every
    /// point but the three far ones has them all the way round.
    fn round(&self, v: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut t = self.at[v];
        loop {
            let k = (0..3)
                .find(|&k| self.tris[t][k] == v)
                .expect("a corner of its triangle");
            out.push((t, k));
            t = self.across[t][(k + 2) % 3];
            if t == NONE || t == out[0].0 {
                return out;
            }
        }
    }

    /// The triangle with side `a → b`, and which side it is.
    fn side(&self, a: usize, b: usize) -> Option<(usize, usize)> {
        self.round(a)
            .into_iter()
            .find(|&(t, k)| self.tris[t][(k + 1) % 3] == b)
    }

    /// Whether `a–b` and `c–d` cross, inside both.
    fn cross(&self, a: usize, b: usize, c: usize, d: usize) -> bool {
        let [a, b, c, d] = [a, b, c, d].map(|v| self.points[v]);
        turn(a, b, c) * turn(a, b, d) < 0 && turn(c, d, a) * turn(c, d, b) < 0
    }

    /// Flip sides until `a–b` is one: Sloan's way.
    fn force(
        &mut self,
        a: usize,
        b: usize,
        forced: &HashSet<(usize, usize)>,
    ) -> Result<(), Tangled> {
        if self.side(a, b).is_some() {
            return Ok(());
        }
        let (pa, pb) = (self.points[a], self.points[b]);
        let mut crossed = VecDeque::new();
        let (mut t, mut k) = (NONE, 0);
        for (s, i) in self.round(a) {
            let (c, d) = (self.tris[s][(i + 1) % 3], self.tris[s][(i + 2) % 3]);
            let (tc, td) = (turn(pa, pb, self.points[c]), turn(pa, pb, self.points[d]));
            if tc < 0 && td > 0 {
                (t, k) = (s, (i + 1) % 3);
                break;
            }
        }
        if t == NONE {
            return Err(Tangled::Crossing(a, b));
        }
        loop {
            let (c, d) = (self.tris[t][k], self.tris[t][(k + 1) % 3]);
            if forced.contains(&(c.min(d), c.max(d))) {
                return Err(Tangled::Crossing(a, b));
            }
            crossed.push_back((c, d));
            let u = self.across[t][k];
            let j = self.side_to(u, t);
            let e = self.tris[u][(j + 2) % 3];
            if e == b {
                break;
            }
            // Side `j` of `u` is d → c; on to the side the line leaves by.
            match turn(pa, pb, self.points[e]) {
                0 => return Err(Tangled::Crossing(a, b)),
                s if s > 0 => k = (j + 1) % 3,
                _ => k = (j + 2) % 3,
            }
            t = u;
        }
        let mut turns = 0;
        let most = 100 + 10 * crossed.len() * crossed.len();
        while let Some((c, d)) = crossed.pop_front() {
            turns += 1;
            if turns > most {
                return Err(Tangled::Crossing(a, b));
            }
            let Some((t, k)) = self.side(c, d) else {
                continue;
            };
            let u = self.across[t][k];
            let e = self.tris[t][(k + 2) % 3];
            let f = self.tris[u][(self.side_to(u, t) + 2) % 3];
            if !self.cross(c, d, e, f) {
                crossed.push_back((c, d));
                continue;
            }
            self.flip(t, k);
            if self.cross(a, b, e, f) {
                crossed.push_back((e, f));
            }
        }
        Ok(())
    }
}

/// The triangles of the region on the left of `loops`, each a ring of
/// places in `points`.
pub(crate) fn triangulate(points: &[P], loops: &[Vec<usize>]) -> Result<Vec<[usize; 3]>, Tangled> {
    let n = points.len();
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in points {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let c = [0, 1].map(|k| 0.5 * (lo[k] + hi[k]));
    let r = 20.0 * (hi[0] - lo[0]).max(hi[1] - lo[1]).max(f64::MIN_POSITIVE);
    // Three points far round it all. The sides are forced in after, and
    // only what is between them kept, so where these are does not matter.
    let mut all = points.to_vec();
    all.extend([
        [c[0] - 2.0 * r, c[1] - r],
        [c[0] + 2.0 * r, c[1] - r],
        [c[0], c[1] + 2.0 * r],
    ]);
    let mut mesh = Mesh {
        points: all,
        tris: vec![[n, n + 1, n + 2]],
        across: vec![[NONE; 3]],
        at: vec![0; n + 3],
    };
    // In a shuffled order, always the same: along the boundary, each point
    // would turn over the triangles of all those before.
    let mut order: Vec<usize> = loops.iter().flatten().copied().collect();
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    for i in (1..order.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        order.swap(i, (seed % (i as u64 + 1)) as usize);
    }
    let mut last = 0;
    for v in order {
        mesh.insert(v, last)?;
        last = mesh.at[v];
    }

    let mut forced = HashSet::new();
    for ring in loops {
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            mesh.force(a, b, &forced)?;
            forced.insert((a.min(b), a.max(b)));
        }
    }
    let is_forced = |mesh: &Mesh, t: usize, k: usize| {
        let (a, b) = (mesh.tris[t][k], mesh.tris[t][(k + 1) % 3]);
        forced.contains(&(a.min(b), a.max(b)))
    };
    // Forcing the sides in left triangles that are not Delaunay.
    let mut check: Vec<(usize, usize)> = (0..mesh.tris.len())
        .flat_map(|t| (0..3).map(move |k| (t, k)))
        .collect();
    while let Some((t, k)) = check.pop() {
        if mesh.across[t][k] == NONE || is_forced(&mesh, t, k) || !mesh.should_flip(t, k) {
            continue;
        }
        let u = mesh.flip(t, k);
        check.extend((0..3).flat_map(|k| [(t, k), (u, k)]));
    }

    let mut inside = vec![false; mesh.tris.len()];
    let mut reach: Vec<usize> = Vec::new();
    for ring in loops {
        for (k, &a) in ring.iter().enumerate() {
            if let Some((t, _)) = mesh.side(a, ring[(k + 1) % ring.len()]) {
                reach.push(t);
            }
        }
    }
    while let Some(t) = reach.pop() {
        if std::mem::replace(&mut inside[t], true) {
            continue;
        }
        for k in 0..3 {
            if mesh.across[t][k] != NONE && !is_forced(&mesh, t, k) {
                reach.push(mesh.across[t][k]);
            }
        }
    }
    Ok(mesh
        .tris
        .iter()
        .zip(&inside)
        .filter(|(_, i)| **i)
        .map(|(t, _)| *t)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(points: &[P], tris: &[[usize; 3]]) -> f64 {
        tris.iter()
            .map(|t| {
                let [a, b, c] = t.map(|v| points[v]);
                0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
            })
            .sum()
    }

    #[test]
    fn signs_are_exact_where_rounding_would_choose() {
        // A line through three points no double formula agrees on: each
        // point a last place off the line is on its own side.
        let (a, b) = ([0.1, 0.1], [0.7, 0.7]);
        assert_eq!(turn(a, b, [0.3, 0.3]), 0);
        assert_eq!(turn(a, b, [0.3, f64::from_bits(0.3_f64.to_bits() + 1)]), 1);
        assert_eq!(turn(a, b, [0.3, f64::from_bits(0.3_f64.to_bits() - 1)]), -1);
        // Four corners of a square, then the last moved by a last place.
        let (a, b, c) = ([0.1, 0.1], [0.7, 0.1], [0.7, 0.7]);
        assert_eq!(in_circle(a, b, c, [0.1, 0.7]), 0);
        let up = f64::from_bits(0.7_f64.to_bits() + 1);
        assert_eq!(in_circle(a, b, c, [0.1, up]), -1);
    }

    #[test]
    fn a_grid_of_points_on_a_square_with_a_square_hole() {
        // Every point on a line with others, and on circles with others.
        let mut points = Vec::new();
        let mut ring = |lo: f64, hi: f64, n: usize, left: bool| {
            let start = points.len();
            let c = [[lo, lo], [hi, lo], [hi, hi], [lo, hi]];
            for k in 0..4 {
                let (a, b): (P, P) = (c[k], c[(k + 1) % 4]);
                for i in 0..n {
                    let s = i as f64 / n as f64;
                    points.push([a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])]);
                }
            }
            let mut ring: Vec<usize> = (start..points.len()).collect();
            if !left {
                ring.reverse();
            }
            ring
        };
        let loops = [ring(0.0, 3.0, 30, true), ring(1.0, 2.0, 10, false)];
        let tris = triangulate(&points, &loops).unwrap();
        // As many as Euler says, one hole, and they cover it.
        assert_eq!(tris.len(), points.len());
        assert!((area(&points, &tris) - 8.0).abs() < 1e-9);
        assert!(tris.iter().all(|t| {
            let [a, b, c] = t.map(|v| points[v]);
            turn(a, b, c) > 0
        }));
    }

    #[test]
    fn sides_the_points_alone_would_not_give_are_forced_in() {
        // A long thin arrow: its sides are not Delaunay's.
        let points = [[0.0, 0.0], [10.0, 0.1], [0.0, 0.2], [9.0, 0.1]];
        let tris = triangulate(&points, &[vec![0, 1, 2, 3]]).unwrap();
        assert_eq!(tris.len(), 2);
        // A bow tie is said to cross itself.
        let bow = [[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]];
        assert!(matches!(
            triangulate(&bow, &[vec![0, 1, 2, 3]]),
            Err(Tangled::Crossing(..))
        ));
    }
}
