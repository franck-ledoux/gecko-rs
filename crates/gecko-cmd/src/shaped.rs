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
//! following.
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
    }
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
