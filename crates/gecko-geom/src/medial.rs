//! The medial axis of a planar surface, and the part of the boundary each
//! piece of it answers for: what the surface is to be blocked along, after
//! "Robust quad meshing of 2D planar domains using the medial axis".
//!
//! 1. **Points along the boundary**, close together, and closer where the
//!    boundary comes near itself.
//! 2. **Their constrained Delaunay triangulation**, whose dual is the
//!    medial axis: a point of it, the centre of each triangle's circle; a
//!    piece of it, between two triangles, across the side they share.
//! 3. **Simplified by moving the boundary**, not by cutting the axis, so
//!    that the two go on answering to each other. The triangles become
//!    polygons, each with its corners on a circle. A polygon at the end of
//!    the axis is merged into its neighbour by putting its corners on the
//!    neighbour's circle, and an arc of small sides is made one, as long
//!    as no point is moved further than a tolerance.
//! 4. **The map from the boundary to the axis.** The stretch of boundary a
//!    point answers for, between the middles of its two sides, goes to the
//!    chain of centres of the polygons round it, seen from where the
//!    perpendiculars at those two middles meet. It has no jump at a corner
//!    turning in, where the nearest point of the axis has.
//! 5. **Pieces of about one length** along each branch, each coloured by
//!    its medial angle: the angle its two touching points are seen at.
//!
//! As in [`frame`](crate::frame), no angle is worked out: cosines only.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::delaunay::{self, turn, Tangled, P};
use crate::frame::{FrameError, Patch};
use crate::model::Geometry;

/// How far off a plane a surface may be and still be taken as planar, as a
/// share of its own length, the square root of its area.
const FLAT: f64 = 1e-4;

/// The distance between points along the boundary, as a share of the same.
const SPACING: f64 = 0.01;

/// Two centres this near, as a share of the same, are of one circle.
const SAME: f64 = 1e-7;

/// The tolerance when none is given, if the mesh is fine enough for it, and
/// the length of a piece: shares of the same.
const TOLERANCE: f64 = 0.01;
const SIZE: f64 = 0.1;

/// How many times the boundary may be cut finer, and the most points.
const PASSES: usize = 16;
const MOST_POINTS: usize = 200_000;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum MedialError {
    #[error(transparent)]
    Surface(#[from] FrameError),
    #[error("surface {surface} is not planar: it is up to {off:.3e} off its mean plane, and a medial axis is only worked out in one")]
    NotPlanar { surface: i32, off: f64 },
    #[error("the boundary of surface {surface} {how} near ({x:.4}, {y:.4}, {z:.4})")]
    Tangled {
        surface: i32,
        how: &'static str,
        x: f64,
        y: f64,
        z: f64,
    },
    #[error("{0}")]
    OutOfRange(&'static str),
}

/// What a piece of the axis is, by the paper's four colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Green: a medial angle of 135° or more. Quadrangles run along it.
    Along,
    /// Red: less. It runs along their diagonals.
    Diagonal,
    /// Blue: at the end of the axis in a corner of the boundary.
    Corner,
    /// Purple: at the end of the axis in a rounded end.
    Round,
}

/// Where a piece of the axis starts or stops.
#[derive(Clone, Debug)]
pub enum Joint {
    /// At a vertex of [`MedialAxis::vertices`], with the radius on the left
    /// of the piece and the one on its right, of [`MedialAxis::radii`].
    At {
        vertex: usize,
        left: usize,
        right: usize,
    },
    /// At an end of the axis: the corner of the boundary there, or the
    /// middle of the rounded end.
    End([f64; 3]),
}

/// From a vertex of the axis to the boundary: shared by the two pieces
/// either side of it.
#[derive(Clone, Debug)]
pub struct Radius {
    pub vertex: usize,
    pub foot: [f64; 3],
}

/// A piece of the axis and its two quadrangles.
#[derive(Clone, Debug)]
pub struct Piece {
    pub kind: Kind,
    /// Its line, through the medial points between its two ends.
    pub path: Vec<[f64; 3]>,
    /// What is at its two ends.
    pub joints: [Joint; 2],
    /// Where its two ends go on the boundary, on its left and on its
    /// right: the sides of its quadrangles.
    pub feet: [[[f64; 3]; 2]; 2],
    /// The cosine of its medial angle, the mean over its length.
    pub cosine: f64,
}

/// The simplified medial axis of a planar surface.
#[derive(Clone, Debug)]
pub struct MedialAxis {
    pub surface: i32,
    /// The surface's own length: the square root of its area.
    pub span: f64,
    pub tolerance: f64,
    pub size: f64,
    pub pieces: Vec<Piece>,
    /// Where its pieces meet, and the radii there.
    pub vertices: Vec<[f64; 3]>,
    pub radii: Vec<Radius>,
    /// Where it ends, and whether in a corner or in a rounded end.
    pub ends: Vec<([f64; 3], Kind)>,
    /// Where three branches or more meet.
    pub branchings: Vec<[f64; 3]>,
    pub branches: usize,
    /// The boundary it is the axis of, ring by ring, once simplified.
    pub boundary: Vec<Vec<[f64; 3]>>,
    /// The furthest a point of the boundary was moved.
    pub moved: f64,
    /// How many ends the axis had before it was simplified.
    pub ends_before: usize,
}

pub(crate) fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
pub(crate) fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub(crate) fn det(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
pub(crate) fn dist(a: P, b: P) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt()
}
pub(crate) fn between(a: P, b: P, s: f64) -> P {
    [a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])]
}
fn off_segment(x: P, a: P, b: P) -> f64 {
    let d = sub(b, a);
    let l = dot(d, d);
    let s = if l > 0.0 {
        (dot(sub(x, a), d) / l).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist(x, between(a, b, s))
}

/// Which way a ring of straight sides comes to its node `k` and leaves it,
/// had they been the curves they stand for: on a circle in six sides, each
/// node turns by 60° and the circle by nothing. Each side is turned back by
/// half of what it turns by at its other end, unless that is a corner.
pub(crate) fn through(at: &[P], corner: &dyn Fn(usize) -> bool, k: usize) -> (P, P) {
    let n = at.len();
    let along = |k: usize| {
        let d = sub(at[(k + 1) % n], at[k % n]);
        let l = dot(d, d).sqrt();
        [d[0] / l, d[1] / l]
    };
    // `d` turned as far from `next` as half way between the two is.
    let back = |d: P, next: P| {
        let half = [d[0] + next[0], d[1] + next[1]];
        let l = dot(half, half).sqrt();
        if l < 1e-9 {
            return d;
        }
        let half = [half[0] / l, half[1] / l];
        let c = 2.0 * dot(d, half);
        [c * d[0] - half[0], c * d[1] - half[1]]
    };
    let (mut i, mut o) = (along(k + n - 1), along(k));
    if !corner((k + n - 1) % n) {
        i = back(i, along(k + n - 2));
    }
    if !corner((k + 1) % n) {
        o = back(o, along(k + 1));
    }
    (i, o)
}

/// The plane a surface is in: a point, and two directions, the surface's
/// normal a quarter turn left of the first from the second.
pub(crate) struct Plane {
    at: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
}

impl Plane {
    pub(crate) fn of(patch: &Patch) -> Result<Plane, MedialError> {
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let less = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (mut n, mut at) = ([0.0; 3], [0.0; 3]);
        for t in &patch.triangles {
            let [a, b, c] = t.map(|k| patch.nodes[k]);
            let area = cross(less(b, a), less(c, a));
            for k in 0..3 {
                n[k] += area[k];
            }
        }
        for p in &patch.nodes {
            for k in 0..3 {
                at[k] += p[k] / patch.nodes.len() as f64;
            }
        }
        let l = dot(n, n).sqrt();
        let n = n.map(|x| if l > 0.0 { x / l } else { 0.0 });
        let off = patch
            .nodes
            .iter()
            .map(|p| dot(less(*p, at), n).abs())
            .fold(0.0, f64::max);
        if l <= 0.0 || off > FLAT * patch.span {
            return Err(MedialError::NotPlanar {
                surface: patch.surface,
                off,
            });
        }
        // Along an axis of the model where it can be: points on a line of
        // the model stay on one, to the last place.
        let least = (0..3)
            .min_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
            .unwrap_or(0);
        let mut axis = [0.0; 3];
        axis[least] = 1.0;
        let along = dot(axis, n);
        let u = [0, 1, 2].map(|k| axis[k] - along * n[k]);
        let l = dot(u, u).sqrt();
        let u = u.map(|x| x / l);
        Ok(Plane {
            at,
            u,
            v: cross(n, u),
        })
    }

    pub(crate) fn flat(&self, p: [f64; 3]) -> P {
        let d = [0, 1, 2].map(|k| p[k] - self.at[k]);
        [self.u, self.v].map(|e| d[0] * e[0] + d[1] * e[1] + d[2] * e[2])
    }

    pub(crate) fn lift(&self, p: P) -> [f64; 3] {
        [0, 1, 2].map(|k| self.at[k] + p[0] * self.u[k] + p[1] * self.v[k])
    }
}

/// A polygon of the dual: its corners turning left, on a circle.
#[derive(Clone, Debug)]
struct Cell {
    corners: Vec<usize>,
    /// Across side `i`, from corner `i` to the next: none on the boundary.
    across: Vec<Option<usize>>,
    centre: P,
    radius: f64,
    alive: bool,
}

impl Cell {
    fn degree(&self) -> usize {
        self.across.iter().flatten().count()
    }
}

/// A leaf to merge, the one moving the boundary least first.
struct Due(f64, usize);

impl PartialEq for Due {
    fn eq(&self, o: &Due) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Due {}
impl PartialOrd for Due {
    fn partial_cmp(&self, o: &Due) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Due {
    fn cmp(&self, o: &Due) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

/// What merging a leaf would do.
struct Merging {
    into: usize,
    /// The corners put on its neighbour's circle, and where.
    moved: Vec<(usize, P)>,
    /// The furthest one is then from where it was.
    furthest: f64,
}

/// The dual of the axis, and the boundary it is worked out from.
struct Dual {
    points: Vec<P>,
    /// Where each point was before any was moved.
    from: Vec<P>,
    /// The sharp corners of the model: never moved.
    sharp: Vec<bool>,
    cells: Vec<Cell>,
}

fn circle(a: P, b: P, c: P) -> (P, f64) {
    let (b, c) = (sub(b, a), sub(c, a));
    let d = 2.0 * det(b, c);
    let (lb, lc) = (dot(b, b), dot(c, c));
    let o = [(c[1] * lb - b[1] * lc) / d, (b[0] * lc - c[0] * lb) / d];
    ([a[0] + o[0], a[1] + o[1]], dot(o, o).sqrt())
}

impl Dual {
    fn of(points: Vec<P>, sharp: Vec<bool>, tris: &[[usize; 3]]) -> Dual {
        let mut side_of = HashMap::new();
        for (t, tri) in tris.iter().enumerate() {
            for k in 0..3 {
                side_of.insert((tri[k], tri[(k + 1) % 3]), t);
            }
        }
        let cells = tris
            .iter()
            .map(|tri| {
                let [a, b, c] = tri.map(|v| points[v]);
                let (centre, radius) = circle(a, b, c);
                Cell {
                    corners: tri.to_vec(),
                    across: (0..3)
                        .map(|k| side_of.get(&(tri[(k + 1) % 3], tri[k])).copied())
                        .collect(),
                    centre,
                    radius,
                    alive: true,
                }
            })
            .collect();
        Dual {
            from: points.clone(),
            points,
            sharp,
            cells,
        }
    }

    /// Neighbours on one circle made one polygon: how a triangulation cuts
    /// it up means nothing, and the axis has one point there. Two centres
    /// are one when nearer than `same`.
    fn merge_on_one_circle(&mut self, same: f64) {
        for c in 0..self.cells.len() {
            let mut i = 0;
            while self.cells[c].alive && i < self.cells[c].corners.len() {
                let cell = &self.cells[c];
                let on = cell.across[i].filter(|o| {
                    let other = &self.cells[*o];
                    *o != c
                        && dist(cell.centre, other.centre) <= same
                        && (cell.radius - other.radius).abs() <= same
                });
                let Some(o) = on else {
                    i += 1;
                    continue;
                };
                let other = self.cells[o].clone();
                let n = other.corners.len();
                let j = (0..n)
                    .find(|&j| other.across[j] == Some(c))
                    .expect("neighbours know each other");
                // Its corners and its sides, from the far end of the side
                // they share, in place of that side.
                let corners = (2..n).map(|d| other.corners[(j + d) % n]);
                let across = (1..n).map(|d| other.across[(j + d) % n]);
                let cell = &mut self.cells[c];
                cell.corners.splice(i + 1..i + 1, corners);
                cell.across.splice(i..=i, across);
                self.cells[o].alive = false;
                for a in other.across.into_iter().flatten().filter(|a| *a != c) {
                    for back in &mut self.cells[a].across {
                        if *back == Some(o) {
                            *back = Some(c);
                        }
                    }
                }
            }
        }
    }

    /// What merging leaf `l` into its neighbour would do: nothing if it
    /// is not a leaf or a sharp corner is in it.
    fn merging(&self, l: usize) -> Option<Merging> {
        let cell = &self.cells[l];
        if !cell.alive || cell.degree() != 1 {
            return None;
        }
        let j = cell.across.iter().position(Option::is_some)?;
        let into = cell.across[j]?;
        let other = &self.cells[into];
        let n = cell.corners.len();
        let mut furthest = 0.0_f64;
        let mut moved = Vec::with_capacity(n - 2);
        for i in 2..n {
            let v = cell.corners[(j + i) % n];
            let d = sub(self.points[v], other.centre);
            let l = dot(d, d).sqrt();
            if self.sharp[v] || l <= 0.0 {
                return None;
            }
            let to = between(other.centre, self.points[v], other.radius / l);
            furthest = furthest.max(dist(to, self.from[v]));
            moved.push((v, to));
        }
        Some(Merging {
            into,
            moved,
            furthest,
        })
    }

    /// Merge every leaf that can be without moving a point further than
    /// `tolerance`, the least moved first.
    fn remove_ends(&mut self, tolerance: f64) {
        let mut due: BinaryHeap<Due> = (0..self.cells.len())
            .filter_map(|l| self.merging(l).map(|m| Due(m.furthest, l)))
            .collect();
        while let Some(Due(cost, l)) = due.pop() {
            if cost > tolerance {
                break;
            }
            let Some(Merging {
                into,
                moved,
                furthest: now,
            }) = self.merging(l)
            else {
                continue;
            };
            if now > cost {
                due.push(Due(now, l));
                continue;
            }
            let leaf = &self.cells[l];
            let other = &self.cells[into];
            let i = other
                .across
                .iter()
                .position(|a| *a == Some(l))
                .expect("neighbours know each other");
            let mut corners = other.corners[..=i].to_vec();
            corners.extend(moved.iter().map(|(v, _)| *v));
            corners.extend(&other.corners[i + 1..]);
            let mut across = other.across[..i].to_vec();
            across.extend(std::iter::repeat_n(None, leaf.corners.len() - 1));
            across.extend(&other.across[i + 1..]);
            // Round the circle the way they were, or not at all.
            let was: Vec<P> = moved.iter().map(|(v, _)| self.points[*v]).collect();
            for (v, to) in &moved {
                self.points[*v] = *to;
            }
            let n = corners.len();
            let round = (0..n).all(|k| {
                let [a, b, c] = [0, 1, 2].map(|d| self.points[corners[(k + d) % n]]);
                turn(a, b, c) > 0
            });
            if !round {
                for ((v, _), was) in moved.iter().zip(was) {
                    self.points[*v] = was;
                }
                continue;
            }
            self.cells[l].alive = false;
            self.cells[into].corners = corners;
            self.cells[into].across = across;
            if let Some(m) = self.merging(into) {
                due.push(Due(m.furthest, into));
            }
        }
    }

    /// Each run of sides of a polygon along the boundary made one side,
    /// where that moves the boundary no further than `tolerance`.
    fn flatten(&mut self, tolerance: f64) {
        for c in 0..self.cells.len() {
            let cell = &self.cells[c];
            let n = cell.corners.len();
            if !cell.alive || n < 4 || cell.degree() == 0 {
                continue;
            }
            let mut drop = vec![false; n];
            for start in 0..n {
                // A run starts after a side that is not on the boundary.
                if cell.across[start].is_some() || cell.across[(start + n - 1) % n].is_none() {
                    continue;
                }
                let run = (0..n)
                    .take_while(|d| cell.across[(start + d) % n].is_none())
                    .count();
                let (a, b) = (cell.corners[start], cell.corners[(start + run) % n]);
                let (a, b) = (self.points[a], self.points[b]);
                let inner: Vec<usize> = (1..run).map(|d| (start + d) % n).collect();
                let flat = inner.iter().all(|&i| {
                    let v = cell.corners[i];
                    !self.sharp[v] && off_segment(self.from[v], a, b) <= tolerance
                });
                if flat {
                    for i in inner {
                        drop[i] = true;
                    }
                }
            }
            let kept: Vec<usize> = (0..n).filter(|&i| !drop[i]).collect();
            if kept.len() < 3 || kept.len() == n {
                continue;
            }
            let (corners, across) = kept
                .iter()
                .map(|&i| (cell.corners[i], cell.across[i]))
                .unzip();
            self.cells[c].corners = corners;
            self.cells[c].across = across;
        }
    }

    fn ends(&self) -> usize {
        self.cells
            .iter()
            .filter(|c| c.alive && c.degree() == 1)
            .count()
    }

    /// The boundary as it is now: the next point after each.
    fn next(&self) -> HashMap<usize, (usize, usize)> {
        let mut out = HashMap::new();
        for (c, cell) in self.cells.iter().enumerate().filter(|(_, c)| c.alive) {
            let n = cell.corners.len();
            for i in (0..n).filter(|&i| cell.across[i].is_none()) {
                out.insert(cell.corners[i], (cell.corners[(i + 1) % n], c));
            }
        }
        out
    }

    /// Where the centre of each polygon goes on the boundary, on the
    /// stretch each of its corners answers for: the inverse of the map.
    fn feet(&self, next: &HashMap<usize, (usize, usize)>) -> HashMap<(usize, usize), P> {
        let mut before = HashMap::new();
        for (&a, &(b, _)) in next {
            before.insert(b, a);
        }
        let mut feet = HashMap::new();
        for (&v, &(after, first)) in next {
            let p = self.points[v];
            // In the middle of each side at `v`, and the polygons round it
            // from the one to the other.
            let m0 = between(p, self.points[after], 0.5);
            let m1 = between(p, self.points[before[&v]], 0.5);
            let mut fan = vec![first];
            let mut c = first;
            loop {
                let cell = &self.cells[c];
                let n = cell.corners.len();
                let i = cell
                    .corners
                    .iter()
                    .position(|w| *w == v)
                    .expect("a corner of its polygons");
                match cell.across[(i + n - 1) % n] {
                    Some(on) => {
                        fan.push(on);
                        c = on;
                    }
                    None => break,
                }
            }
            let last = fan.len() - 1;
            // Lines as (a, b, c), ax + by + c = 0, and points as (x, y, w),
            // seen from `v`: the perpendiculars at the two middles meet at
            // infinity where the boundary is straight, and that is a point
            // like another.
            let (d0, d1) = (sub(m0, p), sub(m1, p));
            let across = |d: P| [d[0], d[1], -dot(d, d)];
            let (l0, l1) = (across(d0), across(d1));
            let cross = |a: [f64; 3], b: [f64; 3]| {
                [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ]
            };
            let from = cross(l0, l1);
            // Along the stretch from the first middle, at 0, by the point,
            // at 1, to the other, at 2: never back.
            let mut reached = 0.0_f64;
            for (i, &c) in fan.iter().enumerate() {
                let s = if i == 0 {
                    0.0
                } else if i == last {
                    2.0
                } else {
                    let m = sub(self.cells[c].centre, p);
                    let line = cross(from, [m[0], m[1], 1.0]);
                    let on = |d: P| line[0] * d[0] + line[1] * d[1] + line[2];
                    let (a, b, c) = (on(d0), on([0.0, 0.0]), on(d1));
                    let share = |a: f64, b: f64| if a == b { 0.0 } else { a / (a - b) };
                    if a * b <= 0.0 {
                        share(a, b)
                    } else if b * c <= 0.0 {
                        1.0 + share(b, c)
                    } else {
                        reached
                    }
                };
                reached = reached.max(s.clamp(0.0, 2.0));
                let at = if reached <= 1.0 {
                    between(m0, p, reached)
                } else {
                    between(p, m1, reached - 1.0)
                };
                feet.insert((c, v), at);
            }
        }
        feet
    }
}

/// One step along the axis, from a polygon across a side to the next: the
/// corner on its left and on its right, and the cosine of its angle.
struct Step {
    to: usize,
    /// The side it leaves by, and the same of the polygon it comes to.
    side: usize,
    back: usize,
    left: usize,
    right: usize,
    length: f64,
    cosine: f64,
}

/// What a polygon has of the boundary between two of its sides along the
/// axis.
struct Gap {
    /// Where its centre goes first and last.
    from: P,
    to: P,
    /// The one place for both: its sharp corner, if it has one, or the
    /// middle of it.
    middle: P,
}

impl Dual {
    /// `run` starts each side on the boundary, from `first` to `last`.
    fn gap(
        &self,
        cell: usize,
        first: usize,
        run: &[usize],
        last: usize,
        feet: &HashMap<(usize, usize), P>,
    ) -> Gap {
        let (from, to) = (feet[&(cell, first)], feet[&(cell, last)]);
        let mut line: Vec<usize> = run.to_vec();
        line.push(last);
        let inner = &line[1.min(line.len() - 1)..line.len() - 1];
        let sharp = inner.iter().find(|v| self.sharp[**v]);
        let middle = match (sharp, inner) {
            (Some(v), _) | (None, [v]) => self.points[*v],
            _ if run.is_empty() => from,
            _ => {
                let at = |k: usize| self.points[line[k]];
                let long = |k: usize| dist(at(k), at(k + 1));
                let mut left = 0.5 * (0..run.len()).map(long).sum::<f64>();
                let mut k = 0;
                while k + 1 < run.len() && left > long(k) {
                    left -= long(k);
                    k += 1;
                }
                between(at(k), at(k + 1), (left / long(k)).min(1.0))
            }
        };
        Gap { from, to, middle }
    }
}

impl MedialAxis {
    /// Whether a surface is one it can be made of: in a plane.
    pub fn is_for(patch: &Patch) -> Result<(), MedialError> {
        Plane::of(patch).map(|_| ())
    }

    /// The medial axis of a surface of the model, or of `members` taken as
    /// one. `tolerance` is how far the boundary may be moved to simplify
    /// it, and `size` the length of its pieces: a share of the surface's
    /// own length each when not given.
    pub fn of(
        geometry: &Geometry,
        surface: i32,
        members: &[i32],
        tolerance: Option<f64>,
        size: Option<f64>,
    ) -> Result<MedialAxis, MedialError> {
        MedialAxis::on(
            &Patch::of_surfaces(geometry, surface, members)?,
            tolerance,
            size,
        )
    }

    pub fn on(
        patch: &Patch,
        tolerance: Option<f64>,
        size: Option<f64>,
    ) -> Result<MedialAxis, MedialError> {
        let tolerance =
            tolerance.unwrap_or_else(|| (TOLERANCE * patch.span).max(1.2 * facets(patch)));
        let size = size.unwrap_or(SIZE * patch.span);
        if !(tolerance >= 0.0 && tolerance.is_finite()) {
            return Err(MedialError::OutOfRange(
                "the tolerance must be zero or more",
            ));
        }
        if !(size > 0.0 && size.is_finite()) {
            return Err(MedialError::OutOfRange("the size must be more than zero"));
        }
        let plane = Plane::of(patch)?;
        let mut dual = sampled(patch, &plane)?;
        let ends_before = dual.ends();
        dual.merge_on_one_circle(SAME * patch.span);
        dual.remove_ends(tolerance);
        dual.flatten(tolerance);
        Ok(traced(patch, &plane, &dual, tolerance, size, ends_before))
    }

    /// How many pieces there are of each kind: along, diagonal, corner,
    /// round.
    pub fn counts(&self) -> [usize; 4] {
        [Kind::Along, Kind::Diagonal, Kind::Corner, Kind::Round]
            .map(|k| self.pieces.iter().filter(|p| p.kind == k).count())
    }
}

/// How far the straight sides of the mesh are off the curves they stand
/// for, where those turn round the surface: a circle in sixteen sides is
/// not to be taken for a shape with sixteen corners. A side `l` long on a
/// circle, with a turn `t` at its ends, is about `l · sin(t) / 8` off it.
fn facets(patch: &Patch) -> f64 {
    let mut most = 0.0_f64;
    let Ok(plane) = Plane::of(patch) else {
        return most;
    };
    for ring in &patch.loops {
        let at: Vec<P> = ring.iter().map(|v| plane.flat(patch.nodes[*v])).collect();
        let n = at.len();
        for k in (0..n).filter(|&k| !patch.corner_of.contains_key(&ring[k])) {
            let i = sub(at[k], at[(k + n - 1) % n]);
            let o = sub(at[(k + 1) % n], at[k]);
            let (li, lo) = (dot(i, i).sqrt(), dot(o, o).sqrt());
            most = most.max(li.max(lo) * det(i, o) / (li * lo) / 8.0);
        }
    }
    most
}

/// The boundary in points close enough together, and its triangulation.
fn sampled(patch: &Patch, plane: &Plane) -> Result<Dual, MedialError> {
    let spacing = SPACING * patch.span;
    let mut points: Vec<P> = Vec::new();
    let mut sharp: Vec<bool> = Vec::new();
    let mut loops: Vec<Vec<usize>> = Vec::new();
    for ring in &patch.loops {
        let at: Vec<P> = ring.iter().map(|v| plane.flat(patch.nodes[*v])).collect();
        let n = at.len();
        let start = points.len();
        let corner: Vec<bool> = (0..n)
            .map(|k| {
                // A corner of the model turning 45° or more round the
                // surface.
                let is = |k: usize| patch.corner_of.contains_key(&ring[k]);
                if !is(k) {
                    return false;
                }
                let (i, o) = through(&at, &is, k);
                let turned = sub(at[k], at[(k + n - 1) % n]);
                det(turned, sub(at[(k + 1) % n], at[k])) > 0.0
                    && dot(i, o) <= std::f64::consts::FRAC_1_SQRT_2
            })
            .collect();
        for k in 0..n {
            let (b, c) = (at[k], at[(k + 1) % n]);
            points.push(b);
            sharp.push(corner[k]);
            let least = if corner[k] && corner[(k + 1) % n] {
                2.0
            } else {
                1.0
            };
            let cuts = (dist(b, c) / spacing).ceil().clamp(least, 1e5) as usize;
            for i in 1..cuts {
                points.push(between(b, c, i as f64 / cuts as f64));
                sharp.push(false);
            }
        }
        // As far from a sharp corner on one side as on the other: the
        // triangle there has its circle's centre between the two, and in a
        // cusp with one side longer it would be off the surface.
        let ring: Vec<usize> = (start..points.len()).collect();
        let n = ring.len();
        let legs: Vec<f64> = (0..n)
            .map(|k| dist(points[ring[k]], points[ring[(k + 1) % n]]))
            .collect();
        let mut to = Vec::with_capacity(n);
        for k in 0..n {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            to.push(a);
            // At most one end of a side is sharp: see the cuts above.
            let (from, towards, other) = if sharp[a] {
                (a, b, legs[(k + n - 1) % n])
            } else if sharp[b] {
                (b, a, legs[(k + 1) % n])
            } else {
                continue;
            };
            if other < legs[k] * (1.0 - 1e-9) {
                points.push(between(points[from], points[towards], other / legs[k]));
                sharp.push(false);
                to.push(points.len() - 1);
            }
        }
        loops.push(to);
    }
    for pass in 0.. {
        let tris = delaunay::triangulate(&points, &loops).map_err(|e| {
            let (v, how) = match e {
                Tangled::Twice(_, v) => (v, "touches itself"),
                Tangled::Crossing(v, _) => (v, "crosses itself"),
            };
            let [x, y, z] = plane.lift(points[v]);
            MedialError::Tangled {
                surface: patch.surface,
                how,
                x,
                y,
                z,
            }
        })?;
        // A side longer than the radius of the circle it is in is too long
        // for the boundary facing it, and so is one with that circle's
        // centre beyond it, as where the surface is far thinner than its
        // sides are long: the axis would leave the surface there. In a
        // sharp corner the circles shrink to nothing, so a side at one is
        // left.
        let mut cut = HashMap::new();
        for t in &tris {
            let (_, r) = circle(points[t[0]], points[t[1]], points[t[2]]);
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let (pa, pb, c) = (points[a], points[b], points[t[(k + 2) % 3]]);
                let beyond = dot(sub(pa, c), sub(pb, c)) < 0.0;
                cut.insert(
                    (a, b),
                    !sharp[a] && !sharp[b] && (beyond || dist(pa, pb) > r),
                );
            }
        }
        let mut finer = false;
        if pass < PASSES && points.len() < MOST_POINTS {
            for ring in &mut loops {
                let mut to = Vec::with_capacity(ring.len());
                for k in 0..ring.len() {
                    let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                    to.push(a);
                    if cut.get(&(a, b)) == Some(&true) {
                        points.push(between(points[a], points[b], 0.5));
                        sharp.push(false);
                        to.push(points.len() - 1);
                        finer = true;
                    }
                }
                *ring = to;
            }
        }
        if !finer {
            return Ok(Dual::of(points, sharp, &tris));
        }
    }
    unreachable!("the passes end")
}

/// The simplified axis followed, branch by branch, and cut into pieces.
fn traced(
    patch: &Patch,
    plane: &Plane,
    dual: &Dual,
    tolerance: f64,
    size: f64,
    ends_before: usize,
) -> MedialAxis {
    let next = dual.next();
    let feet = dual.feet(&next);
    let steps: Vec<Vec<Step>> = dual
        .cells
        .iter()
        .map(|cell| {
            if !cell.alive {
                return Vec::new();
            }
            let n = cell.corners.len();
            (0..n)
                .filter_map(|i| {
                    let to = cell.across[i]?;
                    let (right, left) = (cell.corners[i], cell.corners[(i + 1) % n]);
                    let m = between(cell.centre, dual.cells[to].centre, 0.5);
                    let (a, b) = (sub(dual.points[left], m), sub(dual.points[right], m));
                    let other = &dual.cells[to];
                    let m = other.corners.len();
                    let back = (0..m).find(|&j| {
                        other.corners[j] == left && other.corners[(j + 1) % m] == right
                    })?;
                    Some(Step {
                        to,
                        side: i,
                        back,
                        left,
                        right,
                        length: dist(cell.centre, dual.cells[to].centre),
                        cosine: dot(a, b) / (dot(a, a) * dot(b, b)).sqrt(),
                    })
                })
                .collect()
        })
        .collect();
    let end_kind = |c: usize| {
        let cell = &dual.cells[c];
        let n = cell.corners.len();
        // Between two sides on the boundary, and sharp.
        let sharp = (0..n).any(|i| {
            let free = cell.across[i].is_none() && cell.across[(i + n - 1) % n].is_none();
            free && dual.sharp[cell.corners[i]]
        });
        if n == 3 || sharp {
            Kind::Corner
        } else {
            Kind::Round
        }
    };

    // Round each polygon, after each of its sides along the axis: where on
    // the boundary its centre goes before the next.
    let gaps: Vec<Vec<Gap>> = dual
        .cells
        .iter()
        .enumerate()
        .map(|(c, cell)| {
            let n = cell.corners.len();
            steps[c]
                .iter()
                .map(|s| {
                    let run: Vec<usize> = (1..=n)
                        .map(|d| (s.side + d) % n)
                        .take_while(|i| cell.across[*i].is_none())
                        .map(|i| cell.corners[i])
                        .collect();
                    let first = cell.corners[(s.side + 1) % n];
                    let last = cell.corners[(s.side + 1 + run.len()) % n];
                    dual.gap(c, first, &run, last, &feet)
                })
                .collect()
        })
        .collect();

    let mut axis = MedialAxis {
        surface: patch.surface,
        span: patch.span,
        tolerance,
        size,
        pieces: Vec::new(),
        vertices: Vec::new(),
        radii: Vec::new(),
        ends: Vec::new(),
        branchings: Vec::new(),
        branches: 0,
        boundary: Vec::new(),
        moved: 0.0,
        ends_before,
    };
    let mut vertex_of: HashMap<usize, usize> = HashMap::new();
    let mut first_radius: HashMap<usize, usize> = HashMap::new();
    let mut branches = 0;
    let mut seen = vec![false; dual.cells.len()];
    let mut walk = |start: usize, first: usize, seen: &mut Vec<bool>| {
        // The branch: its polygons, and the step from each to the next.
        let mut cells = vec![start];
        let mut taken: Vec<&Step> = Vec::new();
        let (mut c, mut by) = (start, first);
        loop {
            let step = &steps[c][by];
            taken.push(step);
            cells.push(step.to);
            if step.to == start || steps[step.to].len() != 2 {
                break;
            }
            seen[step.to] = true;
            // On by the side it did not come in by.
            by = usize::from(steps[step.to][0].to == c && steps[step.to][0].left == step.right);
            c = step.to;
        }
        let last = taken.len();
        // Counted once, from whichever of its ends comes first.
        let back = (cells[last], taken[last - 1].right);
        if steps[start].len() != 2 && back < (start, taken[0].left) {
            return;
        }
        branches += 1;
        let mut along = vec![0.0];
        for s in &taken {
            along.push(along[along.len() - 1] + s.length);
        }
        let total = along[last];
        let (at_start, at_last) = (steps[start].len() == 1, steps[cells[last]].len() == 1);
        // At least one piece for each end it has, and three round a ring.
        let least = if cells[0] == cells[last] {
            3
        } else {
            (usize::from(at_start) + usize::from(at_last)).max(1)
        };
        // Places along it, in half steps: an even one is a polygon, an odd
        // one half way to the next, cut at only for want of polygons.
        let every = if last < least { 1 } else { 2 };
        let n = ((total / size).round().clamp(0.0, 1e5) as usize)
            .max(least)
            .min(2 * last / every);
        let length_to = |half: usize| 0.5 * (along[half / 2] + along[half.div_ceil(2)]);
        let mut cuts = vec![0];
        for i in 1..n {
            let want = total * i as f64 / n as f64;
            // One after the last, and one left for each piece to come.
            let (low, high) = (cuts[i - 1] + every, 2 * last - every * (n - i));
            let near = (low..=high).step_by(every).min_by(|a, b| {
                let off = |h: usize| (length_to(h) - want).abs();
                off(*a).total_cmp(&off(*b))
            });
            cuts.push(near.expect("places enough"));
        }
        cuts.push(2 * last);
        let place = |half: usize| {
            let (a, b) = (cells[half / 2], cells[half.div_ceil(2)]);
            plane.lift(between(dual.cells[a].centre, dual.cells[b].centre, 0.5))
        };
        // The vertex at each cut, and its radii on the left and the right of
        // the piece that comes to it, and of the one that goes on.
        let mut joints: Vec<[Joint; 2]> = Vec::new();
        for &half in &cuts {
            let k = half / 2;
            if half % 2 == 1 {
                // Between two polygons: straight to the two points the step
                // runs between.
                let vertex = axis.vertices.len();
                axis.vertices.push(place(half));
                for v in [taken[k].left, taken[k].right] {
                    axis.radii.push(Radius {
                        vertex,
                        foot: plane.lift(dual.points[v]),
                    });
                }
                let right = axis.radii.len() - 1;
                let j = Joint::At {
                    vertex,
                    left: right - 1,
                    right,
                };
                joints.push([j.clone(), j]);
                continue;
            }
            let c = cells[k];
            if steps[c].len() == 1 {
                let end = Joint::End(plane.lift(gaps[c][0].middle));
                joints.push([end.clone(), end]);
                continue;
            }
            let vertex = *vertex_of.entry(c).or_insert_with(|| {
                let vertex = axis.vertices.len();
                axis.vertices.push(plane.lift(dual.cells[c].centre));
                axis.radii.extend(gaps[c].iter().map(|g| Radius {
                    vertex,
                    foot: plane.lift(g.middle),
                }));
                first_radius.insert(c, axis.radii.len() - gaps[c].len());
                vertex
            });
            let first = first_radius[&c];
            let m = gaps[c].len();
            // The radius after each side of the polygon along the axis, in
            // the order of its steps.
            let by_side = |side: usize| {
                steps[c]
                    .iter()
                    .position(|s| s.side == side)
                    .expect("a side along the axis")
            };
            let coming = (k > 0).then(|| {
                let from = by_side(taken[k - 1].back);
                Joint::At {
                    vertex,
                    left: first + (from + m - 1) % m,
                    right: first + from,
                }
            });
            let going = (k < last).then(|| {
                let to = by_side(taken[k].side);
                Joint::At {
                    vertex,
                    left: first + to,
                    right: first + (to + m - 1) % m,
                }
            });
            let one = coming.clone().or(going.clone()).expect("a step there");
            joints.push([coming.unwrap_or(one.clone()), going.unwrap_or(one)]);
        }
        for (i, w) in cuts.windows(2).enumerate() {
            // The steps it is made of, whole or in part.
            let part = &taken[w[0] / 2..w[1].div_ceil(2)];
            let length: f64 = part.iter().map(|s| s.length).sum();
            let cosine = if length > 0.0 {
                part.iter().map(|s| s.cosine * s.length).sum::<f64>() / length
            } else {
                part.iter().map(|s| s.cosine).sum::<f64>() / part.len() as f64
            };
            let kind = if i == 0 && at_start {
                end_kind(start)
            } else if i + 1 == n && at_last {
                end_kind(cells[last])
            } else if cosine <= -std::f64::consts::FRAC_1_SQRT_2 {
                Kind::Along
            } else {
                Kind::Diagonal
            };
            let mut path = vec![place(w[0])];
            path.extend((w[0] / 2 + 1..w[1].div_ceil(2)).map(|k| place(2 * k)));
            path.push(place(w[1]));
            let joints = [joints[i][1].clone(), joints[i + 1][0].clone()];
            let foot = |end: usize, left: bool| match &joints[end] {
                Joint::At {
                    left: l, right: r, ..
                } => axis.radii[if left { *l } else { *r }].foot,
                Joint::End(_) => {
                    let gap = &gaps[cells[if end == 0 { 0 } else { last }]][0];
                    // Along the boundary, an end goes from the left of the
                    // piece leaving it to its right.
                    plane.lift(if left == (end == 0) { gap.from } else { gap.to })
                }
            };
            let feet = [true, false].map(|left| [foot(0, left), foot(1, left)]);
            axis.pieces.push(Piece {
                kind,
                path,
                joints,
                feet,
                cosine,
            });
        }
    };
    for (c, s) in steps.iter().enumerate() {
        if s.len() != 2 {
            for by in 0..s.len() {
                walk(c, by, &mut seen);
            }
        }
    }
    // What is left is rings with no branching on them.
    for (c, s) in steps.iter().enumerate() {
        if s.len() == 2 && !seen[c] {
            walk(c, 0, &mut seen);
        }
    }

    let centres = |degree: fn(usize) -> bool| {
        dual.cells
            .iter()
            .enumerate()
            .filter(move |(_, c)| c.alive && degree(c.degree()))
    };
    let mut boundary = Vec::new();
    let mut starts: Vec<usize> = next.keys().copied().collect();
    starts.sort_unstable();
    let mut gone: HashMap<usize, ()> = HashMap::new();
    for v in starts {
        let mut ring = Vec::new();
        let mut at = v;
        while gone.insert(at, ()).is_none() {
            ring.push(plane.lift(dual.points[at]));
            at = next[&at].0;
        }
        if !ring.is_empty() {
            boundary.push(ring);
        }
    }
    axis.ends = centres(|d| d <= 1)
        .map(|(i, c)| (plane.lift(c.centre), end_kind(i)))
        .collect();
    axis.branchings = centres(|d| d > 2)
        .map(|(_, c)| plane.lift(c.centre))
        .collect();
    axis.branches = branches;
    axis.boundary = boundary;
    axis.moved = dual
        .points
        .iter()
        .zip(&dual.from)
        .map(|(p, q)| dist(*p, *q))
        .fold(0.0, f64::max);
    axis
}
