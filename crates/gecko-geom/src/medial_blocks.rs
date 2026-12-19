//! A planar surface blocked along its medial axis: the quadrangles of
//! [`TMesh`], as few as will do, put where they belong.
//!
//! 1. **As long as the surface allows.** Whole numbers for long sides give
//!    few quadrangles, with the right neighbours and no more: their points
//!    are anywhere.
//! 2. **The boundary first.** Every point of it goes on the boundary of the
//!    model, in its order: on the corner it stands for, if it does, and
//!    otherwise free to slide between its neighbours.
//! 3. **Smoothed**, one point at a time, to lower an energy that asks each
//!    corner of each quadrangle to be square and grows without end as one
//!    closes; at first softened, so that quadrangles turned over can turn
//!    back.
//! 4. **Shorter sides** are asked for, and all done again, while a
//!    quadrangle is flat or turned over, a side goes outside, or one stands
//!    for too much of a curve.
//! 5. **Lines that serve nothing** are taken out: those that go from
//!    boundary to boundary, or round, through regular points only, as long
//!    as what is left is still good.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::delaunay::P;
use crate::frame::{Layout, Patch, PointOn, SideOn};
use crate::medial::{between, det, dist, dot, sub, through, MedialAxis, MedialError, Plane};
use crate::tmesh::{QuadMesh, TMesh, TMeshError};

mod together;
pub use together::{together, Together};

/// How square the worst corner must be, as the sine of its angle over that
/// of the best it could have, to stop asking for shorter sides.
const GOOD: f64 = 0.3;

/// The same of the cells of a block as it will be meshed, along the curves
/// its sides stand for.
const GOOD_INSIDE: f64 = 0.1;

/// The same of the shorter of two opposite sides, as a share of the longer:
/// under it, a block is closed up at one end, whatever its angles.
const GOOD_TAPER: f64 = 0.15;

/// The sine of the angle at a corner under which it is taken for a cusp.
const CUSP: f64 = 0.1;

/// How many cells a block is looked at in, each way, when a side of it is
/// on a curve that bends.
const CELLS: usize = 4;

/// The same when it is judged: finer, as a mesh may be.
const JUDGED: usize = 20;

/// The most a side can be of the curve it stands for: the curve's length
/// over its own. A third of a circle is 1.21.
const BENT: f64 = 1.25;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum BlocksError {
    #[error(transparent)]
    Axis(#[from] MedialError),
    #[error(transparent)]
    Mesh(#[from] TMeshError),
    #[error("surface {surface} could not be blocked along its medial axis: whatever the size of the quadrangles, one is turned over or goes outside")]
    Folded { surface: i32 },
}

/// The blocks, and how well they came out.
pub struct MedialBlocks {
    pub layout: Layout,
    /// The length their sides were asked for.
    pub size: f64,
    /// Their worst corner: the sine of its angle over that of the best it
    /// could have where it is.
    pub worst: f64,
    /// Whether that is as good as was asked for, and no side stands for too
    /// much of a curve.
    pub good: bool,
    /// The corners of the model with no point on them, that the boundary
    /// turns at.
    pub missed: Vec<i32>,
}

/// A ring of the boundary of the model.
struct Ring {
    nodes: Vec<P>,
    /// How far along it each node is, and its whole length last.
    at: Vec<f64>,
    curves: Vec<i32>,
    corners: Vec<Corner>,
    /// Whether along the smooth curves, not the sides that stand for them.
    smooth: bool,
}

struct Corner {
    /// How far along the ring.
    at: f64,
    tag: i32,
    /// Whether the boundary turns there, by 45° or more; which way; and the
    /// angle of the surface there, by its cosine and whether it is more than
    /// half a turn.
    turns: bool,
}

impl Ring {
    /// Along the smooth curves, or the straight sides that stand for them.
    fn all(patch: &Patch, plane: &Plane, smooth: bool) -> Vec<Ring> {
        patch
            .loops
            .iter()
            .map(|l| {
                let nodes: Vec<P> = l.iter().map(|v| plane.flat(patch.nodes[*v])).collect();
                let n = nodes.len();
                // The blocks will be meshed on the smooth curves.
                let (mut fine, mut curves, mut of) = (Vec::new(), Vec::new(), Vec::new());
                for k in 0..n {
                    of.push(fine.len());
                    fine.push(nodes[k]);
                    let side = (l[k], l[(k + 1) % n]);
                    let between = patch.bends.get(&side).filter(|_| smooth);
                    let between = between.map_or(&[][..], |b| b);
                    fine.extend(between.iter().map(|p| plane.flat(*p)));
                    curves.resize(fine.len(), patch.curve_of[&side]);
                }
                let mut at = vec![0.0];
                for k in 0..fine.len() {
                    at.push(at[k] + dist(fine[k], fine[(k + 1) % fine.len()]));
                }
                let corners = (0..n)
                    .filter_map(|k| {
                        let tag = *patch.corner_of.get(&l[k])?;
                        let is = |k: usize| patch.corner_of.contains_key(&l[k]);
                        let (i, o) = through(&nodes, &is, k);
                        Some(Corner {
                            at: at[of[k]],
                            tag,
                            turns: dot(i, o) <= std::f64::consts::FRAC_1_SQRT_2,
                        })
                    })
                    .collect();
                Ring {
                    curves,
                    smooth,
                    nodes: fine,
                    at,
                    corners,
                }
            })
            .collect()
    }

    fn long(&self) -> f64 {
        self.at[self.nodes.len()]
    }

    /// The side of the ring `s` along is on, `s` taken round.
    fn side(&self, s: f64) -> usize {
        let s = s.rem_euclid(self.long());
        (self.at.partition_point(|x| *x <= s) - 1).min(self.nodes.len() - 1)
    }

    fn point(&self, s: f64) -> P {
        let k = self.side(s);
        let s = s.rem_euclid(self.long());
        let share = (s - self.at[k]) / (self.at[k + 1] - self.at[k]);
        between(
            self.nodes[k],
            self.nodes[(k + 1) % self.nodes.len()],
            share.clamp(0.0, 1.0),
        )
    }

    /// How far a place is from it, and how far along the nearest of it is.
    fn nearest(&self, p: P) -> (f64, f64) {
        let n = self.nodes.len();
        (0..n)
            .map(|k| {
                let (a, b) = (self.nodes[k], self.nodes[(k + 1) % n]);
                let d = sub(b, a);
                let s = (dot(sub(p, a), d) / dot(d, d)).clamp(0.0, 1.0);
                (dist(p, between(a, b, s)), self.at[k] + s * dot(d, d).sqrt())
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f64::INFINITY, 0.0))
    }

    /// The nearest place to `p` of what is from `s` on, over `far`.
    fn nearest_on(&self, p: P, s: f64, far: f64) -> P {
        let n = self.nodes.len();
        let (first, long) = (self.side(s), self.long());
        let s = s.rem_euclid(long);
        let mut best = (f64::INFINITY, p);
        for step in 0..=n {
            let k = (first + step) % n;
            let round = if first + step >= n { long } else { 0.0 };
            let low = (self.at[k] + round).max(s);
            let high = (self.at[k + 1] + round).min(s + far);
            if low >= s + far {
                break;
            }
            let length = self.at[k + 1] - self.at[k];
            let (a, b) = (self.nodes[k], self.nodes[(k + 1) % n]);
            let d = sub(b, a);
            let share = dot(sub(p, a), d) / dot(d, d);
            let within = |x: f64| (x - round - self.at[k]) / length;
            let x = between(
                a,
                b,
                share.clamp(within(low), within(high).max(within(low))),
            );
            if dist(p, x) < best.0 {
                best = (dist(p, x), x);
            }
        }
        best.1
    }

    /// The curves from `s` on to `t`, in order.
    fn curves(&self, s: f64, t: f64) -> Vec<i32> {
        let long = self.long();
        let eps = 1e-9 * long;
        let far = (t - s).rem_euclid(long);
        let mut k = self.side(s + eps);
        let mut out = vec![self.curves[k]];
        let mut gone = self.at[k + 1] - (s + eps).rem_euclid(long);
        while gone < far - 2.0 * eps {
            k = (k + 1) % self.nodes.len();
            gone += self.at[k + 1] - self.at[k];
            if out.last() != Some(&self.curves[k]) {
                out.push(self.curves[k]);
            }
        }
        out
    }
}

/// What a point of the mesh can do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Free {
    /// Anywhere.
    Inside,
    /// Along a ring.
    Along(usize),
    /// Nowhere: in a corner of the model.
    Fixed(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
struct Worst {
    corner: f64,
    inside: f64,
    taper: f64,
}

impl Worst {
    fn folded(self) -> bool {
        self.corner <= 0.0 || self.inside <= 0.0
    }

    fn good(self) -> bool {
        self.corner >= GOOD && self.inside >= GOOD_INSIDE && self.taper >= GOOD_TAPER
    }

    /// How far from good, at most one.
    fn share(self) -> f64 {
        (self.corner / GOOD)
            .min(self.inside / GOOD_INSIDE)
            .min(self.taper / GOOD_TAPER)
            .min(1.0)
    }
}

/// The quadrangles being put in place.
#[derive(Clone)]
struct Placing {
    points: Vec<P>,
    free: Vec<Free>,
    /// How far along its ring each point of the boundary is.
    at: Vec<f64>,
    quads: Vec<[usize; 4]>,
    /// What each point was first numbered, kept as lines are taken out.
    name: Vec<usize>,
}

/// The points of a quadrangle in `n` cells each way, `n + 1` to a line.
struct Cells {
    n: usize,
    points: Vec<P>,
}

/// The corners of the cells: which of the quadrangle's each is, if it is
/// one, with the next point of its cell and the one before.
fn corners_of(cells: &Cells) -> impl Iterator<Item = (Option<usize>, [P; 3])> + '_ {
    let m = cells.n;
    (0..m * m * 4).map(move |n| {
        let (i, j, k) = (n / 4 / m, n / 4 % m, n % 4);
        let at = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
        let ends = [(0, 0), (m, 0), (m, m), (0, m)];
        let one = ends.iter().position(|e| *e == at[k]);
        let p = |k: usize| cells.points[at[k % 4].0 * (m + 1) + at[k % 4].1];
        (one, [p(k), p(k + 1), p(k + 3)])
    })
}

/// What is round each point while they are moved, which does not change,
/// and how far each is tried next, which does.
struct Smoothing<'a> {
    rings: &'a [Ring],
    on: Vec<[Option<usize>; 4]>,
    area: f64,
    round: Vec<Vec<usize>>,
    /// Along the boundary: the next point after each, and the one before.
    next: BTreeMap<usize, usize>,
    before: HashMap<usize, usize>,
    step: Vec<f64>,
}

impl Smoothing<'_> {
    /// Longer steps where one served, and shorter where none did.
    fn stepped(&mut self, i: usize, moved: bool) -> bool {
        self.step[i] *= if moved { 1.3 } else { 0.5 };
        moved
    }
}

/// How much is taken off the end of the energy, sweep by sweep.
const SOFTEST: f64 = 1e-4;
fn softened(sweep: usize) -> f64 {
    (0.5 * 0.7_f64.powi(sweep as i32)).max(SOFTEST)
}

/// The least share one side of a quadrangle is of the one across from it.
fn taper(p: [P; 4]) -> f64 {
    let side = |k: usize| dist(p[k], p[(k + 1) % 4]);
    let share = |a: f64, b: f64| a.min(b) / a.max(b).max(f64::MIN_POSITIVE);
    share(side(0), side(2)).min(share(side(1), side(3)))
}

/// What a quadrangle closing up at one end weighs beside its angles.
const CLOSING: f64 = 0.2;

/// The sine of the angle at a corner.
fn sine([a, b, c]: [P; 3]) -> f64 {
    let (u, v) = (sub(b, a), sub(c, a));
    det(u, v) / (dot(u, u) * dot(v, v)).sqrt().max(f64::MIN_POSITIVE)
}

/// A corner of a quadrangle, softly: how far from square, and without end as
/// it closes. `soft` is how much of that end is taken off.
fn bad(a: P, b: P, c: P, area: f64, soft: f64) -> f64 {
    let (u, v) = (sub(b, a), sub(c, a));
    let d = det(u, v) / area;
    let d = 0.5 * (d + (d * d + soft * soft).sqrt()).max(1e-12);
    (dot(u, u) + dot(v, v)) / (2.0 * area * d) + 0.1 * (d + 1.0 / d)
}

impl Placing {
    /// The quadrangles round each point.
    fn round(&self) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); self.points.len()];
        for (q, quad) in self.quads.iter().enumerate() {
            for p in quad {
                out[*p].push(q);
            }
        }
        out
    }

    /// The boundary as the quadrangles have it: the next point after each.
    fn next(&self) -> BTreeMap<usize, usize> {
        let sides: BTreeSet<(usize, usize)> = self
            .quads
            .iter()
            .flat_map(|q| (0..4).map(move |k| (q[k], q[(k + 1) % 4])))
            .collect();
        sides
            .iter()
            .filter(|(a, b)| !sides.contains(&(*b, *a)))
            .copied()
            .collect()
    }

    fn area(&self) -> f64 {
        let total: f64 = self
            .next()
            .iter()
            .map(|(a, b)| 0.5 * det(self.points[*a], self.points[*b]))
            .sum();
        (total / self.quads.len() as f64)
            .abs()
            .max(f64::MIN_POSITIVE)
    }

    /// The rings the sides of each quadrangle are on, or none.
    fn sides_on(&self) -> Vec<[Option<usize>; 4]> {
        let next = self.next();
        self.quads
            .iter()
            .map(|q| {
                [0, 1, 2, 3].map(|k| {
                    let on = next.get(&q[k]) == Some(&q[(k + 1) % 4]);
                    self.ring(q[k]).filter(|_| on)
                })
            })
            .collect()
    }

    /// A quadrangle in `n` cells each way, as it will be meshed: the points
    /// of a side along the boundary are evenly along it, then each on the
    /// nearest of its curve, and those inside between its sides. Nothing if
    /// all its sides are straight, or the rings are to be taken as if.
    fn cells(&self, q: usize, on: &[Option<usize>; 4], rings: &[Ring], n: usize) -> Option<Cells> {
        if !rings.iter().all(|r| r.smooth) {
            return None;
        }
        let quad = self.quads[q];
        // The sides that bend, and how far each goes along its ring.
        let along = [0, 1, 2, 3].map(|k| {
            let (a, b) = (quad[k], quad[(k + 1) % 4]);
            let ring = &rings[on[k]?];
            let far = (self.at[b] - self.at[a]).rem_euclid(ring.long());
            let straight = dist(self.points[a], self.points[b]);
            (far > straight * (1.0 + 1e-4)).then_some((ring, far))
        });
        if along.iter().all(Option::is_none) {
            return None;
        }
        let share = |i: usize| i as f64 / n as f64;
        // Side after side, `n + 1` points to each.
        let mut sides: Vec<P> = Vec::with_capacity(4 * (n + 1));
        for (k, along) in along.iter().enumerate() {
            let (a, b) = (quad[k], quad[(k + 1) % 4]);
            let (p, q) = (self.points[a], self.points[b]);
            sides.extend((0..=n).map(|i| {
                let x = between(p, q, share(i));
                match along {
                    // Its ends are the points themselves.
                    Some((ring, far)) if i > 0 && i < n => ring.nearest_on(x, self.at[a], *far),
                    _ => x,
                }
            }));
        }
        let side = |k: usize, i: usize| sides[k * (n + 1) + i];
        let p = quad.map(|i| self.points[i]);
        let mut points = Vec::with_capacity((n + 1) * (n + 1));
        for i in 0..=n {
            for j in 0..=n {
                let (u, v) = (share(i), share(j));
                let along = between(side(0, i), side(2, n - i), v);
                let across = between(side(3, n - j), side(1, j), u);
                let corner = between(between(p[0], p[1], u), between(p[3], p[2], u), v);
                points.push([0, 1].map(|k| along[k] + across[k] - corner[k]));
            }
        }
        Some(Cells { n, points })
    }

    fn energy(&self, quads: &[usize], by: &Smoothing, soft: f64) -> f64 {
        let area = by.area;
        quads
            .iter()
            .map(|q| {
                let p = self.quads[*q].map(|i| self.points[i]);
                let corners = (0..4)
                    .map(|k| bad(p[k], p[(k + 1) % 4], p[(k + 3) % 4], area, soft))
                    .sum::<f64>();
                let t = taper(p).max(1e-6);
                let corners = corners + CLOSING * (t + 1.0 / t - 2.0);
                let on = &by.on[*q];
                if on.iter().all(Option::is_none) {
                    return corners;
                }
                let Some(cells) = self.cells(*q, on, by.rings, CELLS) else {
                    return corners;
                };
                let one = area / (CELLS * CELLS) as f64;
                let inside: f64 = corners_of(&cells)
                    .map(|(_, [a, b, c])| bad(a, b, c, one, soft))
                    .sum();
                corners + inside / (CELLS * CELLS) as f64
            })
            .sum()
    }

    /// Every point that can move moved, one at a time, to where the corners
    /// of the quadrangles round it are the squarest.
    fn smooth(&mut self, rings: &[Ring], sweeps: usize) {
        let mut by = self.smoothing(rings);
        for sweep in 0..sweeps {
            let soft = softened(sweep);
            let mut moved = false;
            for i in 0..self.points.len() {
                moved |= match self.free[i] {
                    Free::Fixed(_) => false,
                    Free::Inside => self.move_inside(i, &mut by, soft),
                    Free::Along(_) => self.slide(i, &mut by, soft),
                };
            }
            if !moved && soft <= SOFTEST {
                break;
            }
        }
    }

    fn smoothing<'a>(&self, rings: &'a [Ring]) -> Smoothing<'a> {
        let next = self.next();
        let area = self.area();
        Smoothing {
            rings,
            on: self.sides_on(),
            area,
            round: self.round(),
            before: next.iter().map(|(a, b)| (*b, *a)).collect(),
            next,
            step: vec![0.3 * area.sqrt(); self.points.len()],
        }
    }

    /// A point inside moved a step, if one of the ways there is better.
    fn move_inside(&mut self, i: usize, by: &mut Smoothing, soft: f64) -> bool {
        let was = self.points[i];
        let first = self.energy(&by.round[i], by, soft);
        let (mut best, mut to) = (first, was);
        for (x, y) in [
            (1.0, 0.0),
            (0.7, 0.7),
            (0.0, 1.0),
            (-0.7, 0.7),
            (-1.0, 0.0),
            (-0.7, -0.7),
            (0.0, -1.0),
            (0.7, -0.7),
        ] {
            let p = [was[0] + by.step[i] * x, was[1] + by.step[i] * y];
            self.points[i] = p;
            let e = self.energy(&by.round[i], by, soft);
            if e < best {
                (best, to) = (e, p);
            }
        }
        self.points[i] = to;
        by.stepped(i, best < first * (1.0 - 1e-6))
    }

    /// How far a point can slide on, and back: never past its neighbours,
    /// nor quite to them.
    fn slides(&self, i: usize, by: &Smoothing, ring: &Ring) -> [f64; 2] {
        let long = ring.long();
        let ahead = (self.at[by.next[&i]] - self.at[i]).rem_euclid(long);
        let behind = (self.at[i] - self.at[by.before[&i]]).rem_euclid(long);
        [by.step[i].min(0.5 * ahead), -by.step[i].min(0.5 * behind)]
    }

    /// A point of the boundary put `s` along its ring, and the energy of
    /// what is round it there: with neither side next to it standing for
    /// much more of the curve than it is long.
    fn slid(&mut self, i: usize, s: f64, by: &Smoothing, soft: f64) -> f64 {
        let Some(r) = self.ring(i) else {
            return f64::INFINITY;
        };
        let ring = &by.rings[r];
        let long = ring.long();
        (self.at[i], self.points[i]) = (s.rem_euclid(long), ring.point(s));
        let (b, a, p) = (by.before[&i], by.next[&i], self.points[i]);
        let over = |curve: f64, side: f64| {
            let more = curve.rem_euclid(long) / side.max(1e-12) - 1.0;
            60.0 * more * more
        };
        self.energy(&by.round[i], by, soft)
            + over(s - self.at[b], dist(p, self.points[b]))
            + over(self.at[a] - s, dist(p, self.points[a]))
    }

    /// A point of the boundary slid a step along it, if that is better.
    fn slide(&mut self, i: usize, by: &mut Smoothing, soft: f64) -> bool {
        let Some(r) = self.ring(i) else {
            return false;
        };
        let along = self.at[i];
        let slides = self.slides(i, by, &by.rings[r]);
        let first = self.slid(i, along, by, soft);
        let (mut best, mut to) = (first, along);
        for slide in slides {
            let e = self.slid(i, along + slide, by, soft);
            if e < best {
                (best, to) = (e, along + slide);
            }
        }
        self.at[i] = to.rem_euclid(by.rings[r].long());
        self.points[i] = by.rings[r].point(to);
        by.stepped(i, best < first * (1.0 - 1e-6))
    }

    /// The worst corner of all, as [`MedialBlocks::worst`] has it, and the
    /// worst of the cells of the blocks along a curve that bends; negative
    /// if one is turned over or a side goes outside.
    fn worst(&self, rings: &[Ring]) -> Worst {
        let round = self.round();
        let on = self.sides_on();
        // In a corner of the model, the best is its share of the angle.
        let best = |a: usize| match self.free[a] {
            Free::Fixed(r) => {
                let angle = rings[r].angle(self.at[a]) / round[a].len() as f64;
                angle.sin().clamp(0.02, 1.0)
            }
            _ => 1.0,
        };
        let mut worst = Worst {
            corner: 1.0,
            inside: 1.0,
            taper: 1.0,
        };
        for (q, quad) in self.quads.iter().enumerate() {
            for k in 0..4 {
                let at = [quad[k], quad[(k + 1) % 4], quad[(k + 3) % 4]].map(|i| self.points[i]);
                worst.corner = worst.corner.min(sine(at) / best(quad[k]));
            }
            // In the tip of a cusp there is always one flat, or turned over.
            if quad.iter().any(|a| best(*a) < CUSP) {
                continue;
            }
            worst.taper = worst.taper.min(taper(quad.map(|i| self.points[i])));
            if let Some(cells) = self.cells(q, &on[q], rings, JUDGED) {
                for (one, at) in corners_of(&cells) {
                    let best = one.map_or(1.0, |k| best(quad[k]));
                    worst.inside = worst.inside.min(sine(at) / best);
                }
            }
        }
        if worst.folded() || self.goes_outside(rings) {
            return Worst {
                corner: -1.0,
                inside: -1.0,
                taper: 0.0,
            };
        }
        worst
    }

    /// Whether a side inside, or a point of it, is outside the surface.
    fn goes_outside(&self, rings: &[Ring]) -> bool {
        let inside = |p: P| {
            let mut odd = false;
            for r in rings {
                let n = r.nodes.len();
                for k in 0..n {
                    let (a, b) = (r.nodes[k], r.nodes[(k + 1) % n]);
                    if (a[1] > p[1]) != (b[1] > p[1])
                        && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
                    {
                        odd = !odd;
                    }
                }
            }
            odd
        };
        let next = self.next();
        self.quads.iter().any(|q| {
            (0..4).any(|k| {
                let (a, b) = (q[k], q[(k + 1) % 4]);
                next.get(&a) != Some(&b)
                    && a < b
                    && [0.1, 0.3, 0.5, 0.7, 0.9]
                        .iter()
                        .any(|s| !inside(between(self.points[a], self.points[b], *s)))
            })
        })
    }

    /// The most any side along the boundary is of its curve.
    fn bent(&self, rings: &[Ring]) -> f64 {
        self.next()
            .iter()
            .map(|(a, b)| {
                let Some(r) = self.ring(*a) else {
                    return 1.0;
                };
                let curve = (self.at[*b] - self.at[*a]).rem_euclid(rings[r].long());
                curve / dist(self.points[*a], self.points[*b]).max(f64::MIN_POSITIVE)
            })
            .fold(1.0, f64::max)
    }

    fn ring(&self, i: usize) -> Option<usize> {
        match self.free[i] {
            Free::Inside => None,
            Free::Along(r) | Free::Fixed(r) => Some(r),
        }
    }

    /// The one point joined to `at` in no quadrangle with `from`, if there
    /// is just one.
    fn straight_on(&self, from: usize, at: usize, round: &[Vec<usize>]) -> Option<usize> {
        let mut joined = BTreeSet::new();
        let mut beside = BTreeSet::new();
        for q in &round[at] {
            let q = &self.quads[*q];
            let k = q.iter().position(|p| *p == at)?;
            let (x, y) = (q[(k + 1) % 4], q[(k + 3) % 4]);
            joined.extend([x, y]);
            if x == from || y == from {
                beside.extend([x, y]);
            }
        }
        let mut left = joined.difference(&beside);
        let one = left.next().copied();
        one.filter(|_| left.next().is_none())
    }

    /// The line of sides on from each end of one, straight through regular
    /// points, to the boundary or round: none if it meets anything else.
    fn line(&self, a: usize, b: usize, round: &[Vec<usize>]) -> Option<Vec<(usize, usize)>> {
        let mut line = vec![(a, b)];
        for turn in [false, true] {
            let (mut from, mut at) = if turn { (b, a) } else { (a, b) };
            loop {
                match self.free[at] {
                    Free::Fixed(_) => return None,
                    Free::Along(_) if round[at].len() == 2 => break,
                    Free::Inside if round[at].len() == 4 => {}
                    _ => return None,
                }
                let to = self.straight_on(from, at, round)?;
                if (at, to) == (a, b) {
                    return Some(line);
                }
                if line.contains(&(at, to)) || line.contains(&(to, at)) {
                    return None;
                }
                line.push((at, to));
                (from, at) = (at, to);
            }
        }
        Some(line)
    }

    /// Without a line: the quadrangles on its two sides made one, two by
    /// two.
    fn without(&self, line: &[(usize, usize)]) -> Option<Placing> {
        let mut side_of: HashMap<(usize, usize), usize> = HashMap::new();
        for (q, quad) in self.quads.iter().enumerate() {
            for k in 0..4 {
                side_of.insert((quad[k], quad[(k + 1) % 4]), q);
            }
        }
        let mut gone = BTreeSet::new();
        let mut made = Vec::new();
        for &(a, b) in line {
            let (p, q) = (*side_of.get(&(a, b))?, *side_of.get(&(b, a))?);
            if !gone.insert(p) || !gone.insert(q) {
                return None;
            }
            let far = |q: usize, a: usize| {
                let quad = &self.quads[q];
                let k = (0..4).find(|k| quad[*k] == a).expect("its side");
                [quad[(k + 2) % 4], quad[(k + 3) % 4]]
            };
            let ([c, d], [e, f]) = (far(p, a), far(q, b));
            made.push([c, d, e, f]);
        }
        let mut quads: Vec<[usize; 4]> = (0..self.quads.len())
            .filter(|q| !gone.contains(q))
            .map(|q| self.quads[q])
            .collect();
        quads.extend(made);
        // The points left, numbered again.
        let mut number = BTreeMap::new();
        for p in quads.iter().flatten() {
            number.insert(*p, 0);
        }
        for (k, n) in number.values_mut().enumerate() {
            *n = k;
        }
        if quads
            .iter()
            .any(|q| (0..4).any(|k| (k + 1..4).any(|j| q[j] == q[k])))
        {
            return None;
        }
        let kept: Vec<usize> = number.keys().copied().collect();
        let less = Placing {
            points: kept.iter().map(|p| self.points[*p]).collect(),
            free: kept.iter().map(|p| self.free[*p]).collect(),
            at: kept.iter().map(|p| self.at[*p]).collect(),
            name: kept.iter().map(|p| self.name[*p]).collect(),
            quads: quads.into_iter().map(|q| q.map(|p| number[&p])).collect(),
        };
        // Two sides between the same two points, one over the other, are no
        // mesh: every point of the boundary still has one to go on by.
        let mut sides = BTreeSet::new();
        let twice = less
            .quads
            .iter()
            .any(|q| (0..4).any(|k| !sides.insert((q[k], q[(k + 1) % 4]))));
        let next = less.next();
        let whole =
            (0..less.points.len()).all(|i| (less.free[i] == Free::Inside) != next.contains_key(&i));
        (!twice && whole).then_some(less)
    }

    /// Take out every line that can be, as long as what is left is no worse
    /// than good.
    fn coarsen(mut self, rings: &[Ring]) -> Placing {
        let mut floor = self.worst(rings).share();
        if floor <= 0.0 {
            return self;
        }
        let mut tried: BTreeSet<Vec<[u64; 2]>> = BTreeSet::new();
        'again: loop {
            let round = self.round();
            let mut lines: Vec<Vec<(usize, usize)>> = Vec::new();
            let mut seen = BTreeSet::new();
            for q in &self.quads {
                for k in 0..4 {
                    let (a, b) = (q[k], q[(k + 1) % 4]);
                    if a < b && !seen.contains(&(a, b)) {
                        if let Some(line) = self.line(a, b, &round) {
                            seen.extend(line.iter().map(|(a, b)| (*a.min(b), *a.max(b))));
                            lines.push(line);
                        }
                    }
                }
            }
            // The shortest sides first: the lines closest to others.
            let across = |line: &Vec<(usize, usize)>| {
                line.iter()
                    .flat_map(|(a, _)| round[*a].iter())
                    .map(|q| {
                        let p = self.quads[*q].map(|i| self.points[i]);
                        0.5 * det(sub(p[2], p[0]), sub(p[3], p[1]))
                    })
                    .fold(f64::INFINITY, f64::min)
            };
            let mut lines: Vec<(f64, Vec<(usize, usize)>)> =
                lines.into_iter().map(|l| (across(&l), l)).collect();
            lines.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, line) in lines {
                let name: Vec<[u64; 2]> = line
                    .iter()
                    .map(|(a, _)| self.points[*a].map(f64::to_bits))
                    .collect();
                if !tried.insert(name) {
                    continue;
                }
                let Some(mut less) = self.without(&line) else {
                    continue;
                };
                less.smooth(rings, 25);
                if less.worst(rings).share() >= floor
                    && less.bent(rings) <= BENT.max(self.bent(rings))
                {
                    floor = less.worst(rings).share();
                    self = less;
                    continue 'again;
                }
            }
            return self;
        }
    }
}

impl Ring {
    /// The angle of the surface at a node `s` along.
    fn angle(&self, s: f64) -> f64 {
        let n = self.nodes.len();
        let k = self.side(s + 1e-9 * self.long());
        let (p, a, b) = (
            self.nodes[k],
            self.nodes[(k + n - 1) % n],
            self.nodes[(k + 1) % n],
        );
        let (u, v) = (sub(b, p), sub(a, p));
        det(u, v).atan2(dot(u, v)).rem_euclid(std::f64::consts::TAU)
    }
}

/// The mesh with its boundary on the model's: every point of it in order
/// along its ring, on the corners it stands for.
fn placed(mesh: &QuadMesh, turning: &[(usize, f64)], rings: &[Ring], plane: &Plane) -> Placing {
    let points: Vec<P> = mesh.points.iter().map(|p| plane.flat(*p)).collect();
    let mut out = Placing {
        free: vec![Free::Inside; points.len()],
        at: vec![0.0; points.len()],
        quads: mesh.quads.clone(),
        name: (0..points.len()).collect(),
        points,
    };
    let mut fixed: HashMap<usize, (usize, f64)> = HashMap::new();
    for (m, on) in mesh.marks.iter().zip(turning) {
        if let Some(m) = m {
            fixed.insert(*m, *on);
        }
    }
    for c in &mesh.corners {
        // The corner of the model it is on: it was never moved from it.
        let p = out.points[*c];
        let on = rings.iter().enumerate().flat_map(|(r, ring)| {
            ring.corners
                .iter()
                .map(move |c| (dist(ring.point(c.at), p), (r, c.at)))
        });
        if let Some((off, on)) = on.min_by(|a, b| a.0.total_cmp(&b.0)) {
            if off < 1e-6 * rings[on.0].long() {
                fixed.insert(*c, on);
            }
        }
    }
    let next = out.next();
    let mut left: BTreeSet<usize> = next.keys().copied().collect();
    while let Some(start) = left.first().copied() {
        let mut line = Vec::new();
        let mut at = start;
        while left.remove(&at) {
            line.push(at);
            at = next[&at];
        }
        // The ring it goes round: the one all of it is nearest to.
        let r = (0..rings.len())
            .min_by(|a, b| {
                let off = |r: usize| -> f64 {
                    let near = line.iter().map(|p| rings[r].nearest(out.points[*p]).0);
                    near.sum()
                };
                off(*a).total_cmp(&off(*b))
            })
            .expect("a surface has a boundary");
        let ring = &rings[r];
        let long = ring.long();
        let n = line.len();
        let mut first = line.iter().position(|p| fixed.contains_key(p));
        if let (None, Some(c)) = (first, ring.corners.first()) {
            // Only corners it does not turn at, where a circle starts, say:
            // the nearest point goes on one.
            let off = |p: usize| dist(out.points[p], ring.point(c.at));
            first = (0..n).min_by(|a, b| off(line[*a]).total_cmp(&off(line[*b])));
            fixed.extend(first.map(|k| (line[k], (r, c.at))));
        }
        line.rotate_left(first.unwrap_or(0));
        // How far on from the first, each, and which stay there.
        let origin = match fixed.get(&line[0]) {
            Some(f) => f.1,
            None => ring.nearest(out.points[line[0]]).1,
        };
        let mut far: Vec<f64> = line
            .iter()
            .map(|p| {
                let s = fixed
                    .get(p)
                    .map_or_else(|| ring.nearest(out.points[*p]).1, |f| f.1);
                (s - origin).rem_euclid(long)
            })
            .collect();
        let mut stays: Vec<bool> = line.iter().map(|p| fixed.contains_key(p)).collect();
        far[0] = 0.0;
        far.push(long);
        let anchored = first.is_some();
        stays.push(true);
        // The first is where the rest is measured from, if it slides or not.
        stays[0] = true;
        spread(&mut far, &stays);
        // The other corners of the model, each on a point free between the
        // two that stay either side of it: one near, that leaves the sides
        // on its two hands as even as can be.
        for c in &ring.corners {
            let s = (c.at - origin).rem_euclid(long);
            if (0..=n).any(|k| stays[k] && (far[k] - s).abs() < 1e-9 * long) {
                continue;
            }
            let low = (0..n).rev().find(|k| stays[*k] && far[*k] < s);
            let high = (0..=n).find(|k| stays[*k] && far[*k] > s);
            let (Some(low), Some(high)) = (low, high) else {
                continue;
            };
            let cost = |k: usize| {
                let before = (s - far[low]) / (k - low) as f64;
                let after = (far[high] - s) / (high - k) as f64;
                (far[k] - s).abs() + before.max(after)
            };
            let Some(k) = (low + 1..high).min_by(|a, b| cost(*a).total_cmp(&cost(*b))) else {
                continue;
            };
            far[k] = s;
            stays[k] = true;
            spread(&mut far, &stays);
        }
        stays[0] = anchored;
        for (k, p) in line.iter().enumerate() {
            let s = (origin + far[k]).rem_euclid(long);
            out.at[*p] = s;
            out.points[*p] = ring.point(s);
            out.free[*p] = if stays[k] {
                Free::Fixed(r)
            } else {
                Free::Along(r)
            };
        }
    }
    out
}

/// In order, between those that stay, none closer to the next than a share
/// of an even spacing.
fn spread(far: &mut [f64], stays: &[bool]) {
    let mut a = 0;
    for b in 1..far.len() {
        if !stays[b] {
            continue;
        }
        let (from, to) = (far[a], far[b]);
        let even = (to - from) / (b - a) as f64;
        for k in a + 1..b {
            // Gone round to the wrong end: back where it is due.
            if far[k] < from || far[k] > to {
                far[k] = from + even * (k - a) as f64;
            }
            far[k] = far[k].max(far[k - 1] + 0.4 * even);
        }
        for k in (a + 1..b).rev() {
            far[k] = far[k].min(far[k + 1] - 0.4 * even);
        }
        a = b;
    }
}

impl MedialBlocks {
    /// The blocks of a planar surface along its medial axis, their sides
    /// about `size` long or as long as they can be.
    pub fn of(
        patch: &Patch,
        axis: &MedialAxis,
        size: Option<f64>,
    ) -> Result<MedialBlocks, BlocksError> {
        if size.is_some_and(|s| !(s > 0.0 && s.is_finite())) {
            Err(TMeshError::OutOfRange("the size must be more than zero"))?;
        }
        let plane = Plane::of(patch)?;
        let found = MedialBlocks::within(patch, axis, size, &Ring::all(patch, &plane, true));
        if !matches!(found, Err(BlocksError::Folded { .. })) || patch.bends.is_empty() {
            return found;
        }
        // Near a cusp with few sides to it, the smooth curves can cross:
        // between the sides themselves then, which is not what is meshed, so
        // only the corners of the blocks are looked at.
        let straight = Ring::all(patch, &plane, false);
        let found = MedialBlocks::within(patch, axis, size, &straight)?;
        Ok(MedialBlocks {
            good: false,
            ..found
        })
    }

    fn within(
        patch: &Patch,
        axis: &MedialAxis,
        size: Option<f64>,
        rings: &[Ring],
    ) -> Result<MedialBlocks, BlocksError> {
        let plane = Plane::of(patch)?;
        let mut tmesh = TMesh::of(axis);
        let turning = turning_in(&mut tmesh, rings, &plane);

        let span = patch.span;
        let mut asked = size.unwrap_or(span).min(2.0 * span);
        let least = (0.05 * span).min(0.5 * asked);
        let mut best: Option<(bool, Worst, f64, Placing)> = None;
        let mut before = 0;
        while asked >= least {
            let (mesh, used) = tmesh.meshed(asked)?;
            asked = 0.85 * used;
            if mesh.quads.len() == before {
                continue;
            }
            before = mesh.quads.len();
            let mut placing = placed(&mesh, &turning, rings, &plane);
            placing.smooth(rings, 80);
            let worst = placing.worst(rings);
            let good = worst.good() && placing.bent(rings) <= BENT;
            if best
                .as_ref()
                .is_none_or(|b| (good, worst.share()) > (b.0, b.1.share()))
            {
                best = Some((good, worst, used, placing));
            }
            if good {
                break;
            }
        }
        let Some((good, _, used, placing)) = best.filter(|b| !b.1.folded()) else {
            return Err(BlocksError::Folded {
                surface: patch.surface,
            });
        };
        // Only when none was asked for: a size is what it is.
        let mut placing = if size.is_none() {
            placing.coarsen(rings)
        } else {
            placing
        };
        let mut worst = placing.worst(rings);
        let mut smoother = placing.clone();
        smoother.smooth(rings, 60);
        if smoother.worst(rings).share() >= worst.share() {
            worst = smoother.worst(rings);
            placing = smoother;
        }
        Ok(MedialBlocks {
            missed: placing.missed(rings),
            layout: placing.layout(patch, rings, &plane),
            size: used,
            worst: worst.corner,
            good,
        })
    }

    /// The same blocks once `layout` is theirs, fitted to the blocks next to
    /// the surface: its points on those and on corners stay, and the others
    /// are smoothed again round them.
    pub fn fitted(self, patch: &Patch, layout: Layout) -> Result<MedialBlocks, BlocksError> {
        let plane = Plane::of(patch)?;
        let rings = Ring::all(patch, &plane, true);
        let points: Vec<P> = layout.points.iter().map(|p| plane.flat(*p)).collect();
        let (mut free, mut at) = (Vec::new(), Vec::new());
        for (i, p) in points.iter().enumerate() {
            let near = rings.iter().enumerate().map(|(r, ring)| {
                let (off, s) = ring.nearest(*p);
                (off, r, s)
            });
            let near = near.min_by(|a, b| a.0.total_cmp(&b.0));
            match near.filter(|_| layout.on[i] != PointOn::Surface) {
                None => {
                    free.push(Free::Inside);
                    at.push(0.0);
                }
                Some((_, r, s)) => {
                    let stays =
                        layout.fixed[i].is_some() || matches!(layout.on[i], PointOn::Corner(_));
                    free.push(if stays {
                        Free::Fixed(r)
                    } else {
                        Free::Along(r)
                    });
                    at.push(s);
                }
            }
        }
        let placing = Placing {
            name: (0..points.len()).collect(),
            points,
            at,
            free,
            quads: layout.quads.clone(),
        };
        let mut smoother = placing.clone();
        smoother.smooth(&rings, 120);
        let (was, now) = (placing.worst(&rings), smoother.worst(&rings));
        let (placing, worst) = if now.share() >= was.share() {
            (smoother, now)
        } else {
            (placing, was)
        };
        let mut laid = placing.layout(patch, &rings, &plane);
        // Where a point is shared it is theirs, to the last place, and on
        // what it was.
        for i in 0..laid.points.len() {
            if layout.fixed[i].is_some() || matches!(layout.on[i], PointOn::Corner(_)) {
                laid.points[i] = layout.points[i];
                laid.on[i] = layout.on[i].clone();
            }
        }
        laid.sides = layout.sides;
        laid.fixed = layout.fixed;
        Ok(MedialBlocks {
            layout: laid,
            worst: worst.corner,
            good: worst.good(),
            ..self
        })
    }
}

/// The corners of the model turning in, each marked on the nearest point the
/// T-mesh has along the boundary: where each is.
fn turning_in(tmesh: &mut TMesh, rings: &[Ring], plane: &Plane) -> Vec<(usize, f64)> {
    let corners: BTreeSet<usize> = tmesh.corners.iter().copied().collect();
    // Each point of its boundary along the model's.
    let mut free: Vec<(usize, usize, f64)> = Vec::new();
    let mut turned_out: Vec<(usize, f64)> = Vec::new();
    for line in tmesh.boundary() {
        for (p, _) in line {
            let at = plane.flat(tmesh.points[p]);
            let near = rings.iter().enumerate().map(|(r, ring)| {
                let (off, s) = ring.nearest(at);
                (off, r, s)
            });
            let Some((_, r, s)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else {
                continue;
            };
            if corners.contains(&p) {
                turned_out.push((r, s));
            } else {
                free.push((p, r, s));
            }
        }
    }
    let (mut marks, mut out) = (Vec::new(), Vec::new());
    for (r, ring) in rings.iter().enumerate() {
        let long = ring.long();
        let apart = |a: f64, b: f64| {
            let d = (a - b).rem_euclid(long);
            d.min(long - d)
        };
        for c in ring.corners.iter().filter(|c| c.turns) {
            let is_out = turned_out
                .iter()
                .any(|(q, s)| *q == r && apart(*s, c.at) < 1e-6 * long);
            if is_out {
                continue;
            }
            let near = free
                .iter()
                .enumerate()
                .filter(|(_, f)| f.1 == r)
                .min_by(|a, b| apart(a.1 .2, c.at).total_cmp(&apart(b.1 .2, c.at)));
            if let Some((k, _)) = near {
                let (p, _, _) = free.swap_remove(k);
                marks.push((p, plane.lift(ring.point(c.at))));
                out.push((r, c.at));
            }
        }
    }
    tmesh.keep(&marks);
    out
}

impl Placing {
    /// The corners the boundary turns at with no point on them.
    fn missed(&self, rings: &[Ring]) -> Vec<i32> {
        let mut missed = Vec::new();
        for (r, ring) in rings.iter().enumerate() {
            let on = |c: &Corner| {
                (0..self.points.len()).any(|i| {
                    let d = (self.at[i] - c.at).rem_euclid(ring.long());
                    self.ring(i) == Some(r) && d.min(ring.long() - d) < 1e-9 * ring.long()
                })
            };
            let turning = ring.corners.iter().filter(|c| c.turns);
            missed.extend(turning.filter(|c| !on(c)).map(|c| c.tag));
        }
        missed
    }

    fn layout(&self, patch: &Patch, rings: &[Ring], plane: &Plane) -> Layout {
        let next = self.next();
        let on = |i: usize| match self.free[i] {
            Free::Inside => PointOn::Surface,
            Free::Along(r) | Free::Fixed(r) => {
                let ring = &rings[r];
                let at_corner = ring.corners.iter().find(|c| {
                    let d = (c.at - self.at[i]).rem_euclid(ring.long());
                    d.min(ring.long() - d) < 1e-9 * ring.long()
                });
                match at_corner {
                    Some(c) => PointOn::Corner(c.tag),
                    None => PointOn::Curve(ring.curves[ring.side(self.at[i])]),
                }
            }
        };
        let side = |a: usize, b: usize| match self.ring(a) {
            Some(r) if next.get(&a) == Some(&b) => {
                SideOn::Curves(rings[r].curves(self.at[a], self.at[b]))
            }
            _ => SideOn::Surface,
        };
        let round = self.round();
        let of = |n: usize| {
            (0..self.points.len())
                .filter(|i| self.free[*i] == Free::Inside && round[*i].len() == n)
                .count()
        };
        Layout {
            surface: patch.surface,
            points: self.points.iter().map(|p| plane.lift(*p)).collect(),
            on: (0..self.points.len()).map(on).collect(),
            sides: self
                .quads
                .iter()
                .map(|q| [0, 1, 2, 3].map(|k| side(q[k], q[(k + 1) % 4])))
                .collect(),
            quads: self.quads.clone(),
            singular: (of(3), of(5)),
            lines: 0,
            drawn: Vec::new(),
            fixed: vec![None; self.points.len()],
        }
    }
}
