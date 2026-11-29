//! What the cells an operation makes inherit from the curved cells they
//! were made inside.
//!
//! Before an operation the curved shapes are kept, with the corners of
//! every cell at the corners of its parameter box. The operation then says
//! where each node it makes is — at a parameter along an old edge, for a
//! cut — and every new cell whose corners are all in one old cell takes the
//! part of that cell's shape they span. When the span is a box of the old
//! cell's parameters, which is what a cut makes, that part is **exact**: a
//! piece of the old shape, or of one of its iso-curves or iso-surfaces —
//! cutting a curved block leaves it exactly where it was.

use std::collections::{BTreeMap, BTreeSet};

use gecko_core::ids::CellId;
use gecko_geom::nurbs::{Curve, Spline, Surface, Volume};

/// Where each corner of a cell is in its parameters: an edge's two ends, a
/// face's corners in its cycle's order, a block's in VTK's.
const EDGE: [[f64; 3]; 2] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
const FACE: [[f64; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
];
pub const BLOCK: [[f64; 3]; 8] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 1.0],
    [1.0, 1.0, 1.0],
    [0.0, 1.0, 1.0],
];

/// An old cell: its kind as its number of parameters, and its name.
pub type Old = (usize, CellId);

/// The curved cells as they were, each with its corners.
#[derive(Default)]
pub struct Before {
    cells: BTreeMap<Old, (Spline, Vec<CellId>)>,
}

/// Where the nodes are in the old cells' parameters.
#[derive(Default)]
pub struct Places {
    at: BTreeMap<CellId, BTreeMap<Old, [f64; 3]>>,
    /// Old nodes that are somewhere else now: every cell they are a corner
    /// of has to be worked out again, old or new.
    moved: BTreeSet<CellId>,
}

/// What a new cell is made of an old one.
pub enum Made {
    /// The part of the old shape it spans, exactly: a box of its
    /// parameters.
    Exact(Spline),
    /// Not a box: the old shape, and where the new cell's corners are in
    /// it. The new cell's inside is fitted to the old shape over the
    /// multilinear span of those corners.
    Fit(Spline, Vec<[f64; 3]>),
}

impl Before {
    pub fn new(
        edges: &BTreeMap<CellId, (Curve, [CellId; 2])>,
        faces: &BTreeMap<CellId, (Surface, [CellId; 4])>,
        blocks: &BTreeMap<CellId, (Volume, [CellId; 8])>,
    ) -> Before {
        let mut cells = BTreeMap::new();
        for (e, (c, ends)) in edges {
            cells.insert((1, *e), (c.homogeneous().normalized(), ends.to_vec()));
        }
        for (f, (s, corners)) in faces {
            cells.insert((2, *f), (s.homogeneous().normalized(), corners.to_vec()));
        }
        for (b, (v, corners)) in blocks {
            cells.insert((3, *b), (v.homogeneous().normalized(), corners.to_vec()));
        }
        Before { cells }
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// An old cell's corners.
    pub fn corners(&self, old: Old) -> Option<&[CellId]> {
        self.cells.get(&old).map(|(_, c)| c.as_slice())
    }

    /// Where an old cell is at a parameter.
    pub fn eval(&self, old: Old, param: [f64; 3]) -> Option<[f64; 3]> {
        let (shape, _) = self.cells.get(&old)?;
        let x = shape.eval(&param[..old.0]);
        Some([x[0] / x[3], x[1] / x[3], x[2] / x[3]])
    }

    /// Whether a cell of this kind and name was there before.
    pub fn had(&self, dims: usize, name: CellId) -> bool {
        self.cells.contains_key(&(dims, name))
    }

    /// Every old node where it is: at a corner of every old cell it is a
    /// corner of.
    pub fn places(&self) -> Places {
        let mut at: BTreeMap<CellId, BTreeMap<Old, [f64; 3]>> = BTreeMap::new();
        for (old, (_, corners)) in &self.cells {
            let table: &[[f64; 3]] = match old.0 {
                1 => &EDGE,
                2 => &FACE,
                _ => &BLOCK,
            };
            for (k, node) in corners.iter().enumerate() {
                at.entry(*node).or_default().insert(*old, table[k]);
            }
        }
        Places {
            at,
            moved: BTreeSet::new(),
        }
    }

    /// The shape of an old edge between two of its nodes, `a` to `b`, at
    /// parameter `s` of the way from `a`: where a cut puts its node.
    pub fn along(&self, a: CellId, b: CellId, s: f64) -> Option<[f64; 3]> {
        let (old, (shape, corners)) = self
            .cells
            .iter()
            .find(|((d, _), (_, c))| *d == 1 && c.contains(&a) && c.contains(&b))?;
        let _ = old;
        let t = if corners[0] == a { s } else { 1.0 - s };
        let x = shape.eval(&[t]);
        Some([x[0] / x[3], x[1] / x[3], x[2] / x[3]])
    }
}

impl Places {
    /// A node made at parameter `s` of the way from `a` to `b`, two old
    /// nodes joined by an old edge: in every old cell those two are
    /// neighbouring corners of.
    pub fn on_edge(&mut self, node: CellId, a: CellId, b: CellId, s: f64) {
        let (Some(pa), Some(pb)) = (self.at.get(&a).cloned(), self.at.get(&b).cloned()) else {
            return;
        };
        let mut here = BTreeMap::new();
        for (old, x) in &pa {
            let Some(y) = pb.get(old) else { continue };
            let apart = (0..3).filter(|k| x[*k] != y[*k]).count();
            if apart != 1 {
                continue;
            }
            here.insert(*old, [0, 1, 2].map(|k| x[k] + (y[k] - x[k]) * s));
        }
        self.at.entry(node).or_default().extend(here);
    }

    /// A node made at `param` in one old cell.
    pub fn inside(&mut self, node: CellId, old: Old, param: [f64; 3]) {
        self.at.entry(node).or_default().insert(old, param);
    }

    /// An old node gone from where it was, its place there handed to
    /// `copy`, the node now there: it is somewhere else, to be said with
    /// [`inside`](Self::inside).
    pub fn moved_to_copy(&mut self, node: CellId, copy: CellId) {
        if let Some(was) = self.at.remove(&node) {
            self.at.insert(copy, was);
        }
        self.moved.insert(node);
    }

    /// Whether a cell with these corners has to be worked out again: one
    /// of them is an old node somewhere else now.
    pub fn touched(&self, corners: &[CellId]) -> bool {
        corners.iter().any(|c| self.moved.contains(c))
    }

    /// The old cells every one of these nodes is in, fewest parameters
    /// first, with where each node is.
    fn common(&self, nodes: &[CellId]) -> Vec<(Old, Vec<[f64; 3]>)> {
        let Some(first) = nodes.first().and_then(|n| self.at.get(n)) else {
            return Vec::new();
        };
        let mut out: Vec<(Old, Vec<[f64; 3]>)> = first
            .keys()
            .filter_map(|old| {
                let params: Option<Vec<[f64; 3]>> = nodes
                    .iter()
                    .map(|n| self.at.get(n).and_then(|m| m.get(old)).copied())
                    .collect();
                params.map(|p| (*old, p))
            })
            .collect();
        out.sort_by_key(|(old, _)| old.0);
        out
    }
}

/// The part of an old cell's shape a new cell with these corners spans,
/// in the new cell's own parameters — when they are a box of the old
/// cell's: each direction of the new cell along one of the old cell's,
/// the old cell's other directions fixed. Exact.
fn boxed(shape: &Spline, corners: &[[f64; 3]]) -> Option<Spline> {
    let dims = shape.dims();
    // The new cell's directions, from its first corner to the corner at
    // the end of each: one corner for an edge, the second and fourth for a
    // face, the second, fourth and fifth for a block.
    let ends: &[usize] = match corners.len() {
        2 => &[1],
        4 => &[1, 3],
        8 => &[1, 3, 4],
        _ => return None,
    };
    let origin = corners[0];
    let mut axes: Vec<(usize, f64, f64)> = Vec::new(); // old axis, from, to
    for &e in ends {
        let moved: Vec<usize> = (0..dims).filter(|k| corners[e][*k] != origin[*k]).collect();
        if moved.len() != 1 {
            return None;
        }
        let a = moved[0];
        if axes.iter().any(|(b, _, _)| *b == a) {
            return None;
        }
        axes.push((a, origin[a], corners[e][a]));
    }
    // Every corner where the box says it is: a corner of a box, the other
    // directions held.
    for (k, c) in corners.iter().enumerate() {
        let bits: Vec<bool> = match corners.len() {
            2 => vec![k == 1],
            4 => vec![k == 1 || k == 2, k == 2 || k == 3],
            _ => {
                let b = BLOCK[k];
                vec![b[0] == 1.0, b[1] == 1.0, b[2] == 1.0]
            }
        };
        for d in 0..dims {
            let want = match axes.iter().position(|(a, _, _)| *a == d) {
                Some(j) => {
                    if bits[j] {
                        axes[j].2
                    } else {
                        axes[j].1
                    }
                }
                None => origin[d],
            };
            if c[d] != want {
                return None;
            }
        }
    }
    // The fixed directions, highest first so the others keep their place.
    let mut s = shape.clone();
    let mut left: Vec<usize> = (0..dims).collect();
    for d in (0..dims).rev() {
        if axes.iter().any(|(a, _, _)| *a == d) {
            continue;
        }
        s = s.iso(d, origin[d]).ok()?;
        left.remove(d);
    }
    // Each kept direction cut down to the span, and run the new way.
    for (a, from, to) in &axes {
        let at = left.iter().position(|x| x == a)?;
        let (lo, hi) = if from < to {
            (*from, *to)
        } else {
            (*to, *from)
        };
        s = s.piece(at, lo, hi).ok()?;
        s = s.normalized();
        if from > to {
            s = s.reversed(at);
        }
    }
    let order: Vec<usize> = axes
        .iter()
        .map(|(a, _, _)| left.iter().position(|x| x == a).expect("kept"))
        .collect();
    Some(s.permuted(&order).normalized())
}

/// What a new cell with these corners is made of the old cells: the part
/// of the first old cell, fewest parameters first, that holds all its
/// corners and spans a box of its parameters — exactly; and failing any,
/// a fit to the first that holds them all.
pub fn target(before: &Before, places: &Places, corners: &[CellId]) -> Option<Made> {
    let common = places.common(corners);
    for (old, params) in &common {
        let Some((shape, _)) = before.cells.get(old) else {
            continue;
        };
        if let Some(s) = boxed(shape, params) {
            return Some(Made::Exact(s));
        }
    }
    let (old, params) = common.into_iter().next()?;
    let (shape, _) = before.cells.get(&old)?;
    Some(Made::Fit(shape.clone(), params))
}

/// The multilinear span of a cell's corners at `t`, one number a direction
/// of the cell: a lerp, a bilinear patch or a trilinear block, corners in
/// the cells' usual orders.
pub fn span(corners: &[[f64; 3]], t: &[f64]) -> [f64; 3] {
    let weights: Vec<f64> = match corners.len() {
        2 => vec![1.0 - t[0], t[0]],
        4 => {
            let (u, v) = (t[0], t[1]);
            vec![(1.0 - u) * (1.0 - v), u * (1.0 - v), u * v, (1.0 - u) * v]
        }
        _ => BLOCK
            .iter()
            .map(|c| {
                (0..3)
                    .map(|d| if c[d] == 1.0 { t[d] } else { 1.0 - t[d] })
                    .product()
            })
            .collect(),
    };
    let mut out = [0.0; 3];
    for (c, w) in corners.iter().zip(weights) {
        for d in 0..3 {
            out[d] += w * c[d];
        }
    }
    out
}
