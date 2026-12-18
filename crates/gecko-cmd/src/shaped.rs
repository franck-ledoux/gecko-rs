//! What the free cells of a curved blocking have been made, beyond what
//! they would be anyway.
//!
//! A cell on nothing has a **default** shape: an edge its chord, a face the
//! Coons patch of its edges, a block the transfinite volume of its faces.
//! A cut, a pillow, a smoothing or a hand on a control point makes it
//! something else, and what is kept is the **difference** — the cell's
//! shape less its default, in homogeneous space, where a NURBS can be
//! taken from another ([`Spline`]). The difference is nought on the cell's
//! boundary, which belongs to the cells around it, so the shape always
//! meets its neighbours; and it survives the default changing under it —
//! a corner dragged, an edge reshaped — the cell keeping its bend and
//! following. Kept with it is where the cell's corners were when it was
//! taken, and it is turned and scaled as they have been since: a cell a
//! smoothing turns has its bend turned with it, not left sideways.
//!
//! A cell on the geometry has no difference: its shape is the geometry's,
//! and classifying a cell forgets what it was made. With one exception:
//! an edge on a **surface**, which the surface does not decide — any curve
//! on it between the edge's ends is the edge — keeps a difference an
//! operation hands it, a curve on the surface it inherited.
//!
//! A difference is kept at the degree it was made at. Above it, it is
//! raised exactly; below it, the nearest one of the lower degree is used,
//! by least squares, and the stored one is left as it was — so that going
//! down a degree and back up again gives back what there was.

use std::collections::{BTreeMap, BTreeSet};

use gecko_core::ids::CellId;
use gecko_core::{Blocking, On};
use gecko_geom::nurbs::Spline;

/// Where a cell's corners were when its difference was taken, node by node.
pub type Frame = Vec<(CellId, [f64; 3])>;

/// The differences, by cell, one table for each kind: an edge, a face and
/// a block may have the same name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shapes {
    pub edges: BTreeMap<CellId, Spline>,
    /// What each edge with a difference was on when it was given it: put
    /// on anything else since, it forgets the difference.
    pub edges_on: BTreeMap<CellId, Option<On>>,
    pub faces: BTreeMap<CellId, Spline>,
    pub blocks: BTreeMap<CellId, Spline>,
    /// Where each cell's corners were when its difference was taken: the
    /// difference is turned and scaled as they have been since ([`follow`]).
    pub edges_at: BTreeMap<CellId, Frame>,
    pub faces_at: BTreeMap<CellId, Frame>,
    pub blocks_at: BTreeMap<CellId, Frame>,
}

impl Shapes {
    pub fn is_empty(&self) -> bool {
        self.edges.is_empty() && self.faces.is_empty() && self.blocks.is_empty()
    }

    /// How many cells have been made something other than their default.
    pub fn len(&self) -> usize {
        self.edges.len() + self.faces.len() + self.blocks.len()
    }

    /// Forget the difference of every cell that has gone, or that is on the
    /// geometry now: its shape is the geometry's.
    pub fn retain_live(&mut self, blocking: &Blocking) {
        if self.is_empty() {
            return;
        }
        // An edge on a surface keeps its while it stays on that surface:
        // the surface does not decide which curve on it the edge is. Put on
        // anything else, it is whatever that makes it.
        let was = &self.edges_on;
        self.edges.retain(|e, _| {
            blocking.edge_ends(*e).is_some()
                && blocking
                    .edge_class(*e)
                    .is_none_or(|on| on.dim == gecko_geom::SURFACE)
                && was.get(e).copied().flatten() == blocking.edge_class(*e)
        });
        let edges = &self.edges;
        self.edges_on.retain(|e, _| edges.contains_key(e));
        self.faces
            .retain(|f, _| blocking.face_cells(*f).is_some() && blocking.face_class(*f).is_none());
        if !self.blocks.is_empty() {
            let live: BTreeSet<CellId> = blocking.hexes().into_iter().map(|h| h.block).collect();
            self.blocks.retain(|b, _| live.contains(b));
        }
        let (edges, faces, blocks) = (&self.edges, &self.faces, &self.blocks);
        self.edges_at.retain(|e, _| edges.contains_key(e));
        self.faces_at.retain(|f, _| faces.contains_key(f));
        self.blocks_at.retain(|b, _| blocks.contains_key(b));
    }
    /// Edge `e`'s difference, turned and scaled as its corners have been
    /// since it was taken: see [`follow`].
    pub fn edge(&self, e: CellId, blocking: &Blocking) -> Option<Spline> {
        let d = self.edges.get(&e)?;
        Some(follow(d, self.edges_at.get(&e), blocking))
    }

    /// Face `f`'s difference, following its corners.
    pub fn face(&self, f: CellId, blocking: &Blocking) -> Option<Spline> {
        let d = self.faces.get(&f)?;
        Some(follow(d, self.faces_at.get(&f), blocking))
    }

    /// Block `b`'s difference, following its corners.
    pub fn block(&self, b: CellId, blocking: &Blocking) -> Option<Spline> {
        let d = self.blocks.get(&b)?;
        Some(follow(d, self.blocks_at.get(&b), blocking))
    }
}

/// The corners of a cell where they are now, as a [`Frame`].
pub fn frame_of(blocking: &Blocking, corners: &[CellId]) -> Frame {
    corners
        .iter()
        .filter_map(|n| blocking.position(*n).map(|p| (*n, p)))
        .collect()
}

/// A difference as it is for its cell now: taken when the corners were at
/// `frame`, turned and scaled by the rotation and scale that best carry
/// those corners to where they are. A difference is a bend of the cell;
/// a cell turned, or stretched, has its bend turned and stretched with it,
/// and does not keep a bend sideways from where its corners have gone.
/// One only moved — or with no frame — keeps its difference as it was.
pub fn follow(delta: &Spline, frame: Option<&Frame>, blocking: &Blocking) -> Spline {
    let Some(frame) = frame else {
        return delta.clone();
    };
    let mut was = Vec::with_capacity(frame.len());
    let mut now = Vec::with_capacity(frame.len());
    for (n, p) in frame {
        let Some(q) = blocking.position(*n) else {
            return delta.clone();
        };
        was.push(*p);
        now.push(q);
    }
    let Some(m) = similarity(&was, &now) else {
        return delta.clone();
    };
    let identity =
        (0..3).all(|i| (0..3).all(|j| (m[i][j] - if i == j { 1.0 } else { 0.0 }).abs() < 1e-12));
    if identity {
        return delta.clone();
    }
    let points: Vec<[f64; 4]> = delta
        .points()
        .iter()
        .map(|v| {
            let x = [v[0], v[1], v[2]];
            let y = [0, 1, 2].map(|i| m[i][0] * x[0] + m[i][1] * x[1] + m[i][2] * x[2]);
            [y[0], y[1], y[2], v[3]]
        })
        .collect();
    Spline::new(
        delta.degree().to_vec(),
        delta.knots().to_vec(),
        delta.counts().to_vec(),
        points,
    )
    .unwrap_or_else(|_| delta.clone())
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The rotation times a scale that best carries points `was` onto `now`,
/// each about its own middle: the scale their spreads' ratio, the rotation
/// the one that lines them up best — for two points, the least turn from
/// one chord to the other, which says nothing about a turn round it; for
/// more, Horn's (1987), by quaternions. Nothing when they have no spread.
pub fn similarity(was: &[[f64; 3]], now: &[[f64; 3]]) -> Option<[[f64; 3]; 3]> {
    let n = was.len();
    if n < 2 || now.len() != n {
        return None;
    }
    let middle = |ps: &[[f64; 3]]| {
        let mut c = [0.0; 3];
        for p in ps {
            for k in 0..3 {
                c[k] += p[k] / n as f64;
            }
        }
        c
    };
    let (cw, cn) = (middle(was), middle(now));
    let x: Vec<[f64; 3]> = was.iter().map(|p| sub(*p, cw)).collect();
    let y: Vec<[f64; 3]> = now.iter().map(|p| sub(*p, cn)).collect();
    let (sx, sy): (f64, f64) = (
        x.iter().map(|v| dot(*v, *v)).sum(),
        y.iter().map(|v| dot(*v, *v)).sum(),
    );
    if sx <= 0.0 || sy <= 0.0 {
        return None;
    }
    let s = (sy / sx).sqrt();
    let r = if n == 2 {
        least_turn(x[1], y[1])?
    } else {
        horn(&x, &y)
    };
    Some(r.map(|row| row.map(|v| v * s)))
}

/// The least rotation turning the way of `a` into the way of `b`.
fn least_turn(a: [f64; 3], b: [f64; 3]) -> Option<[[f64; 3]; 3]> {
    let (la, lb) = (dot(a, a).sqrt(), dot(b, b).sqrt());
    if la <= 0.0 || lb <= 0.0 {
        return None;
    }
    let u = a.map(|v| v / la);
    let v = b.map(|w| w / lb);
    let c = dot(u, v);
    let k = cross(u, v);
    if dot(k, k) < 1e-24 {
        if c > 0.0 {
            return Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        }
        // Turned right round: half a turn about any way square to it.
        let other = if u[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let p = cross(u, other);
        let lp = dot(p, p).sqrt();
        let p = p.map(|w| w / lp);
        return Some(
            [0, 1, 2]
                .map(|i| [0, 1, 2].map(|j| 2.0 * p[i] * p[j] - if i == j { 1.0 } else { 0.0 })),
        );
    }
    // Rodrigues: I + [k] + [k]² / (1 + c).
    let kx = [[0.0, -k[2], k[1]], [k[2], 0.0, -k[0]], [-k[1], k[0], 0.0]];
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let kk: f64 = kx[i].iter().zip(&kx).map(|(x, row)| x * row[j]).sum();
            r[i][j] = if i == j { 1.0 } else { 0.0 } + kx[i][j] + kk / (1.0 + c);
        }
    }
    Some(r)
}

/// The rotation lining `x` up best with `y`, both about their middles:
/// the quaternion of the largest eigenvalue of Horn's matrix.
fn horn(x: &[[f64; 3]], y: &[[f64; 3]]) -> [[f64; 3]; 3] {
    let mut s = [[0.0; 3]; 3];
    for (a, b) in x.iter().zip(y) {
        for i in 0..3 {
            for j in 0..3 {
                s[i][j] += a[i] * b[j];
            }
        }
    }
    let (sxx, sxy, sxz) = (s[0][0], s[0][1], s[0][2]);
    let (syx, syy, syz) = (s[1][0], s[1][1], s[1][2]);
    let (szx, szy, szz) = (s[2][0], s[2][1], s[2][2]);
    let n = [
        [sxx + syy + szz, syz - szy, szx - sxz, sxy - syx],
        [syz - szy, sxx - syy - szz, sxy + syx, szx + sxz],
        [szx - sxz, sxy + syx, -sxx + syy - szz, syz + szy],
        [sxy - syx, szx + sxz, syz + szy, -sxx - syy + szz],
    ];
    let q = largest_eigenvector(n);
    let (w, a, b, c) = (q[0], q[1], q[2], q[3]);
    [
        [
            w * w + a * a - b * b - c * c,
            2.0 * (a * b - w * c),
            2.0 * (a * c + w * b),
        ],
        [
            2.0 * (a * b + w * c),
            w * w - a * a + b * b - c * c,
            2.0 * (b * c - w * a),
        ],
        [
            2.0 * (a * c - w * b),
            2.0 * (b * c + w * a),
            w * w - a * a - b * b + c * c,
        ],
    ]
}

/// The unit eigenvector of the largest eigenvalue of a symmetric 4 × 4
/// matrix, by Jacobi's rotations.
fn largest_eigenvector(mut a: [[f64; 4]; 4]) -> [f64; 4] {
    let mut v = [[0.0; 4]; 4];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..64 {
        let off: f64 = (0..4)
            .flat_map(|i| (0..4).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i][j] * a[i][j])
            .sum();
        if off < 1e-30 {
            break;
        }
        for p in 0..3 {
            for q in p + 1..4 {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in a.iter_mut().chain(v.iter_mut()) {
                    let (xp, xq) = (row[p], row[q]);
                    row[p] = c * xp - s * xq;
                    row[q] = s * xp + c * xq;
                }
                let (rp, rq) = (a[p], a[q]);
                a[p] = std::array::from_fn(|k| c * rp[k] - s * rq[k]);
                a[q] = std::array::from_fn(|k| s * rp[k] + c * rq[k]);
            }
        }
    }
    let best = (0..4)
        .max_by(|&i, &j| a[i][i].total_cmp(&a[j][j]))
        .unwrap_or(0);
    let q = [v[0][best], v[1][best], v[2][best], v[3][best]];
    let l = q
        .iter()
        .map(|x| x * x)
        .sum::<f64>()
        .sqrt()
        .max(f64::MIN_POSITIVE);
    q.map(|x| x / l)
}

/// Every interior knot of a clamped vector, as often as a spline of
/// `degree` can have it and stay in one piece.
fn reduced_knots(knots: &[f64], from: usize, to: usize) -> Vec<f64> {
    let inner = &knots[from + 1..knots.len() - from - 1];
    let mut out = vec![knots[0]; to + 1];
    let mut i = 0;
    while i < inner.len() {
        let k = inner[i];
        let mut m = 0;
        while i < inner.len() && inner[i] == k {
            m += 1;
            i += 1;
        }
        out.extend(std::iter::repeat_n(k, m.min(to)));
    }
    out.extend(std::iter::repeat_n(knots[knots.len() - 1], to + 1));
    out
}

/// A difference at no degree above `degree` in any direction: itself when
/// it is already, and otherwise the nearest one that is, by least squares
/// on its interior — the boundary stays nought.
pub fn at_most(delta: &Spline, degree: usize) -> Option<Spline> {
    let delta = delta.normalized();
    if delta.degree().iter().all(|q| *q <= degree) {
        return Some(delta);
    }
    let dims = delta.dims();
    let mut degrees = Vec::with_capacity(dims);
    let mut knots = Vec::with_capacity(dims);
    for d in 0..dims {
        let q = delta.degree()[d];
        if q > degree {
            degrees.push(degree);
            knots.push(reduced_knots(&delta.knots()[d], q, degree));
        } else {
            degrees.push(q);
            knots.push(delta.knots()[d].clone());
        }
    }
    let zero = Spline::zero(degrees, knots).ok()?;
    // Enough samples each way to pin every interior control point down:
    // four to a control point, and never fewer than a dozen.
    let params: Vec<Vec<f64>> = zero
        .counts()
        .iter()
        .map(|n| {
            let m = (4 * n).max(12);
            (0..=m).map(|i| i as f64 / m as f64).collect()
        })
        .collect();
    let mut values = Vec::new();
    let mut at = vec![0.0; dims];
    let total: usize = params.iter().map(Vec::len).product();
    for n in 0..total {
        let mut rest = n;
        for d in (0..dims).rev() {
            at[d] = params[d][rest % params[d].len()];
            rest /= params[d].len();
        }
        values.push(delta.eval(&at));
    }
    zero.fit_interior(&params, &values).ok()
}

/// A default shape with a difference added, both first put on one footing
/// — the higher degree, every knot of either. Nothing if they cannot be.
pub fn shaped(default: &Spline, delta: &Spline) -> Option<Spline> {
    let delta = snapped(delta, default);
    let (a, b) = Spline::compatible(default, &delta).ok()?;
    a.plus(&b).ok()
}

/// How near two knots on [0, 1] are taken to be meant as one.
const SAME_KNOT: f64 = 1e-9;

/// A difference's knots, each that is within [`SAME_KNOT`] of one of the
/// default's put on it: two fits reach the same knot by different sums,
/// and a difference that kept its own would hand its cell a knot its
/// neighbours do not have.
fn snapped(delta: &Spline, onto: &Spline) -> Spline {
    let (d, o) = (delta.normalized(), onto.normalized());
    let knots: Vec<Vec<f64>> = d
        .knots()
        .iter()
        .zip(o.knots())
        .map(|(mine, theirs)| {
            mine.iter()
                .map(|x| {
                    theirs
                        .iter()
                        .copied()
                        .find(|y| (x - y).abs() <= SAME_KNOT)
                        .unwrap_or(*x)
                })
                .collect()
        })
        .collect();
    d.with_knots(knots.clone()).unwrap_or(d)
}

/// The same spline with every control point on the boundary of its
/// parameter box set to nought: a difference that leaves a cell's
/// boundary to the cells around it, wherever it came from.
pub fn interior_only(s: &Spline) -> Spline {
    let counts = s.counts().to_vec();
    let dims = counts.len();
    let mut out = s.clone();
    let mut index = vec![0usize; dims];
    for n in 0..s.points().len() {
        let mut rest = n;
        for d in (0..dims).rev() {
            index[d] = rest % counts[d];
            rest /= counts[d];
        }
        if (0..dims).any(|d| index[d] == 0 || index[d] + 1 == counts[d]) {
            out = out.with_point(&index, [0.0; 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(axis: [f64; 3], angle: f64) -> [[f64; 3]; 3] {
        let l = dot(axis, axis).sqrt();
        let k = axis.map(|v| v / l);
        let (c, s) = (angle.cos(), angle.sin());
        [0, 1, 2].map(|i| {
            [0, 1, 2].map(|j| {
                let cross = [[0.0, -k[2], k[1]], [k[2], 0.0, -k[0]], [-k[1], k[0], 0.0]][i][j];
                (if i == j { c } else { 0.0 }) + s * cross + (1.0 - c) * k[i] * k[j]
            })
        })
    }

    fn apply(m: &[[f64; 3]; 3], p: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|i| dot(m[i], p))
    }

    #[test]
    fn the_fit_finds_the_turn_and_scale_that_carried_the_corners() {
        let was = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.2, 0.9, 0.1],
            [0.1, 1.1, -0.2],
            [0.3, 0.2, 1.0],
        ];
        let r = turn([0.3, -1.0, 0.5], 2.4);
        let scale = 1.7;
        let now: Vec<[f64; 3]> = was
            .iter()
            .map(|p| apply(&r, *p).map(|v| v * scale + 0.5))
            .collect();
        let m = similarity(&was, &now).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                assert!((m[i][j] - scale * r[i][j]).abs() < 1e-10, "{m:?}");
            }
        }
    }

    #[test]
    fn a_chord_turns_the_least_way() {
        let was = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        let now = [[1.0, 1.0, 1.0], [1.0, 4.0, 1.0]];
        let m = similarity(&was, &now).unwrap();
        // x goes to y, stretched by 1.5; z, square to both, stays put.
        let x = apply(&m, [1.0, 0.0, 0.0]);
        let z = apply(&m, [0.0, 0.0, 1.0]);
        assert!((x[0]).abs() < 1e-12 && (x[1] - 1.5).abs() < 1e-12 && x[2].abs() < 1e-12);
        assert!(z[0].abs() < 1e-12 && z[1].abs() < 1e-12 && (z[2] - 1.5).abs() < 1e-12);
        // Turned right round, it is still a turn, not a mirror.
        let m = similarity(&was, &[[2.0, 0.0, 0.0], [0.0, 0.0, 0.0]]).unwrap();
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        assert!((det - 1.0).abs() < 1e-12);
        assert!((apply(&m, [1.0, 0.0, 0.0])[0] + 1.0).abs() < 1e-12);
    }

    #[test]
    fn corners_on_top_of_each_other_give_nothing() {
        assert!(similarity(&[[1.0; 3], [1.0; 3]], &[[0.0; 3], [2.0, 0.0, 0.0]]).is_none());
    }
}
