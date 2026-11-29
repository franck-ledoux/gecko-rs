//! The control nets of a curved blocking, as one hexahedral mesh.
//!
//! Every block's volume has a lattice of control points, and two blocks
//! glued along a face have that face's control points in common — so the
//! lattices of all the blocks are one structured mesh, conforming, whose
//! nodes are the corners of the blocking and the control points of its
//! edges, faces and blocks. Smoothing a curved blocking is smoothing that
//! mesh, each control point a node like any other ([`relax`]).
//!
//! A control point is named by the cell it belongs to: a corner by its
//! node, a point inside an edge by the edge and its place along it, inside
//! a face or a block likewise. Which is what makes a point shared by two
//! blocks one point here.
//!
//! [`relax`]: gecko_core::smoothing::relax

use std::collections::{BTreeMap, BTreeSet};

use gecko_core::cells::Hex;
use gecko_core::ids::CellId;
use gecko_core::{Blocking, On};
use gecko_geom::nurbs::{Curve, Spline, Volume};

use crate::curved::Patch;

/// A control point, by the cell it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Node(CellId),
    Edge(CellId, usize),
    Face(CellId, usize, usize),
    Block(CellId, usize, usize, usize),
}

/// Where each corner of a block is in its lattice: `(i, j, k)` each nought
/// or the last.
const CORNER: [[bool; 3]; 8] = [
    [false, false, false],
    [true, false, false],
    [true, true, false],
    [false, true, false],
    [false, false, true],
    [true, false, true],
    [true, true, true],
    [false, true, true],
];

/// The patch's corners at `(0, 0)`, `(1, 0)`, `(1, 1)`, `(0, 1)`.
const AT: [(usize, usize); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];

/// The blocking's curved cells, read for their control points.
pub struct Cells<'a> {
    pub blocking: &'a Blocking,
    pub edges: &'a BTreeMap<CellId, Curve>,
    pub patches: &'a BTreeMap<CellId, Patch>,
    pub volumes: &'a BTreeMap<CellId, Volume>,
    /// Each edge by its two ends, and the end it runs from.
    pairs: BTreeMap<(CellId, CellId), (CellId, CellId)>,
    hexes: Vec<Hex>,
}

impl<'a> Cells<'a> {
    pub fn new(
        blocking: &'a Blocking,
        edges: &'a BTreeMap<CellId, Curve>,
        patches: &'a BTreeMap<CellId, Patch>,
        volumes: &'a BTreeMap<CellId, Volume>,
    ) -> Cells<'a> {
        let mut pairs = BTreeMap::new();
        for (e, [a, b], _, _) in blocking.edges_in_full() {
            let key = if a < b { (a, b) } else { (b, a) };
            pairs.insert(key, (e, a));
        }
        Cells {
            blocking,
            edges,
            patches,
            volumes,
            pairs,
            hexes: blocking.hexes(),
        }
    }

    fn edge_between(&self, a: CellId, b: CellId) -> Option<(CellId, CellId)> {
        self.pairs
            .get(&if a < b { (a, b) } else { (b, a) })
            .copied()
    }

    /// Control point `k` of an edge, counted from its own first end.
    pub fn of_edge(&self, edge: CellId, k: usize) -> Option<Key> {
        let n = self.edges.get(&edge)?.points().len();
        let (from, to) = self.blocking.edge_ends(edge)?;
        Some(if k == 0 {
            Key::Node(from)
        } else if k + 1 == n {
            Key::Node(to)
        } else {
            Key::Edge(edge, k)
        })
    }

    /// Control point `k` of an edge counted from `start`, one of its ends.
    fn along(&self, edge: CellId, start: CellId, k: usize) -> Option<Key> {
        let n = self.edges.get(&edge)?.points().len();
        let (from, _) = self.blocking.edge_ends(edge)?;
        self.of_edge(edge, if from == start { k } else { n - 1 - k })
    }

    /// Control point `(i, j)` of a face's patch.
    pub fn of_face(&self, face: CellId, i: usize, j: usize) -> Option<Key> {
        let patch = self.patches.get(&face)?;
        let (corners, sides) = self.blocking.face_cells(face)?;
        let (nu, nv) = (
            patch.surface.points().len(),
            patch.surface.points()[0].len(),
        );
        let (bu, bv) = (i == 0 || i + 1 == nu, j == 0 || j + 1 == nv);
        if !bu && !bv {
            return Some(Key::Face(face, i, j));
        }
        // On a side: side 0 runs corner 0 to 1 along `u` at `v = 0`, side
        // 1 corner 1 to 2 along `v`, side 2 corner 2 to 3 back along `u`,
        // side 3 corner 3 to 0 back along `v`.
        let key = if j == 0 {
            self.along(sides[0], corners[0], i)
        } else if i + 1 == nu {
            self.along(sides[1], corners[1], j)
        } else if j + 1 == nv {
            self.along(sides[2], corners[2], nu - 1 - i)
        } else {
            self.along(sides[3], corners[3], nv - 1 - j)
        }?;
        // Its count along the side has to be the patch's, or the indices
        // say nothing.
        let along = if j == 0 || j + 1 == nv { nu } else { nv };
        let side = if j == 0 {
            sides[0]
        } else if i + 1 == nu {
            sides[1]
        } else if j + 1 == nv {
            sides[2]
        } else {
            sides[3]
        };
        (self.edges.get(&side)?.points().len() == along).then_some(key)
    }

    /// Control point `(i, j, k)` of a block's volume, in its corners' frame.
    pub fn of_block(&self, hex: &Hex, i: usize, j: usize, k: usize) -> Option<Key> {
        let counts = self.volumes.get(&hex.block)?.counts();
        let at = [i, j, k];
        let end = |d: usize| at[d] == 0 || at[d] + 1 == counts[d];
        let ends = (0..3).filter(|d| end(*d)).count();
        let corner = |hi: [bool; 3]| -> CellId {
            hex.corners[CORNER.iter().position(|c| *c == hi).expect("a corner")]
        };
        let high = |d: usize| at[d] + 1 == counts[d] && counts[d] > 1;
        match ends {
            0 => Some(Key::Block(hex.block, i, j, k)),
            3 => Some(Key::Node(corner([high(0), high(1), high(2)]))),
            2 => {
                let a = (0..3).find(|d| !end(*d))?;
                let mut lo = [high(0), high(1), high(2)];
                let mut hi = lo;
                lo[a] = false;
                hi[a] = true;
                let (from, to) = (corner(lo), corner(hi));
                let (edge, _) = self.edge_between(from, to)?;
                if self.edges.get(&edge)?.points().len() != counts[a] {
                    return None;
                }
                self.along(edge, from, at[a])
            }
            _ => {
                // On one face of the block: which, and its first and second
                // directions as the volume was built from it.
                let d = (0..3).find(|d| end(*d))?;
                let side = high(d);
                let (x, y, xa, ya) = match d {
                    0 => (j, k, 1, 2),
                    1 => (i, k, 0, 2),
                    _ => (i, j, 0, 1),
                };
                let mut origin = [false; 3];
                origin[d] = side;
                let mut first = origin;
                first[xa] = true;
                let mut second = origin;
                second[ya] = true;
                let (a, b, c) = (corner(origin), corner(first), corner(second));
                let face = hex.faces.iter().copied().find(|f| {
                    self.patches
                        .get(f)
                        .is_some_and(|p| [a, b, c].iter().all(|n| p.corners.contains(n)))
                })?;
                let patch = &self.patches[&face];
                let pos = |n: CellId| patch.corners.iter().position(|x| *x == n).map(|k| AT[k]);
                let (pa, pb, pc) = (pos(a)?, pos(b)?, pos(c)?);
                let along_u = pa.1 == pb.1;
                if along_u == (pa.1 == pc.1) {
                    return None;
                }
                let (nu, nv) = (
                    patch.surface.points().len(),
                    patch.surface.points()[0].len(),
                );
                let iu = |t: usize| if pa.0 == 1 { nu - 1 - t } else { t };
                let iv = |t: usize| if pa.1 == 1 { nv - 1 - t } else { t };
                let (pi, pj) = if along_u {
                    (iu(x), iv(y))
                } else {
                    (iu(y), iv(x))
                };
                let fits = if along_u {
                    nu == counts[xa] && nv == counts[ya]
                } else {
                    nu == counts[ya] && nv == counts[xa]
                };
                if !fits {
                    return None;
                }
                self.of_face(face, pi, pj)
            }
        }
    }
}

/// The nets as one mesh: its points, their weights, its hexahedra with the
/// handedness each was found with, and which points may move.
pub struct Net {
    pub keys: Vec<Key>,
    pub index: BTreeMap<Key, usize>,
    pub points: Vec<[f64; 3]>,
    pub hexes: Vec<([usize; 8], f64)>,
    pub movable: Vec<(usize, Option<On>)>,
}

/// The nets of every block, or nothing when one of them cannot be read
/// into the others — a lattice and the patch of one of its faces that
/// disagree in their counts.
///
/// What may move: the nodes `nodes` names, with what they follow; every
/// control point inside a block; and those inside an edge or a face that
/// is on nothing and inside the blocking — the boundary is held, as the
/// nodes on it that follow nothing are.
pub fn build(cells: &Cells, nodes: &[(CellId, Option<On>)]) -> Option<Net> {
    let mut keys: Vec<Key> = Vec::new();
    let mut index: BTreeMap<Key, usize> = BTreeMap::new();
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut hexes: Vec<([usize; 8], f64)> = Vec::new();
    // Which faces bound one block only, and the edges round them.
    let mut count: BTreeMap<CellId, usize> = BTreeMap::new();
    for hex in &cells.hexes {
        for f in hex.faces {
            *count.entry(f).or_default() += 1;
        }
    }
    let mut outside: BTreeSet<CellId> = BTreeSet::new();
    for (f, n) in &count {
        if *n == 1 {
            if let Some((_, sides)) = cells.blocking.face_cells(*f) {
                outside.extend(sides);
            }
        }
    }
    for hex in &cells.hexes {
        let v = cells.volumes.get(&hex.block)?;
        let [n0, n1, n2] = v.counts();
        let mut lattice = vec![0usize; n0 * n1 * n2];
        for i in 0..n0 {
            for j in 0..n1 {
                for k in 0..n2 {
                    let key = cells.of_block(hex, i, j, k)?;
                    let at = *index.entry(key).or_insert_with(|| {
                        keys.push(key);
                        points.push(v.point(i, j, k));
                        keys.len() - 1
                    });
                    lattice[(i * n1 + j) * n2 + k] = at;
                }
            }
        }
        let l = |i: usize, j: usize, k: usize| lattice[(i * n1 + j) * n2 + k];
        for i in 0..n0 - 1 {
            for j in 0..n1 - 1 {
                for k in 0..n2 - 1 {
                    let cell = [
                        l(i, j, k),
                        l(i + 1, j, k),
                        l(i + 1, j + 1, k),
                        l(i, j + 1, k),
                        l(i, j, k + 1),
                        l(i + 1, j, k + 1),
                        l(i + 1, j + 1, k + 1),
                        l(i, j + 1, k + 1),
                    ];
                    let at = cell.map(|n| points[n]);
                    hexes.push((cell, gecko_core::smoothing::handedness(&at)));
                }
            }
        }
    }
    let free: BTreeMap<CellId, Option<On>> = nodes.iter().copied().collect();
    let mut movable = Vec::new();
    for (n, key) in keys.iter().enumerate() {
        let moves = match key {
            Key::Node(node) => free.get(node).map(|on| (n, *on)),
            Key::Edge(e, _) => (cells.blocking.edge_class(*e).is_none() && !outside.contains(e))
                .then_some((n, None)),
            Key::Face(f, _, _) => (cells.blocking.face_class(*f).is_none()
                && count.get(f) == Some(&2))
            .then_some((n, None)),
            Key::Block(..) => Some((n, None)),
        };
        movable.extend(moves);
    }
    Some(Net {
        keys,
        index,
        points,
        hexes,
        movable,
    })
}

/// A cell's control points put where the net now has them, weights kept:
/// the shape it is to be. `key` names each control point of it.
pub fn reshaped(
    shape: &Spline,
    net: &Net,
    key: impl Fn(&[usize]) -> Option<Key>,
) -> Option<Spline> {
    let counts = shape.counts().to_vec();
    let dims = counts.len();
    let mut out = shape.clone();
    let mut at = vec![0usize; dims];
    for n in 0..shape.points().len() {
        let mut rest = n;
        for d in (0..dims).rev() {
            at[d] = rest % counts[d];
            rest /= counts[d];
        }
        let p = net.points[*net.index.get(&key(&at)?)?];
        let w = shape.points()[n][3];
        out = out.with_point(&at, [p[0] * w, p[1] * w, p[2] * w, w]);
    }
    Some(out)
}

/// Every hexahedron of the net, by the eight points it is made of.
pub fn cells_of(net: &Net) -> Vec<[[f64; 3]; 8]> {
    net.hexes
        .iter()
        .map(|(cell, _)| cell.map(|n| net.points[n]))
        .collect()
}
