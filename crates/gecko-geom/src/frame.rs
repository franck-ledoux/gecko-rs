//! A cross field on a surface, and the quadrangles it cuts the surface
//! into: GMDS's `frame` and `singGraphBuild` modules, on a curved surface.
//!
//! Four steps, as in GMDS:
//!
//! 1. **The cross field** ([`CrossField::of`]). A cross — four directions
//!    at right angles, none of them first — is held at every node of the
//!    surface's triangles as the complex number `u = e^{4iθ}`, θ being the
//!    angle of any one of its directions in a frame of the node's own
//!    tangent plane: the four directions of a cross give the same `u`. On
//!    the boundary it is fixed, along the boundary — but near a corner
//!    sharper than 45°, turning the long way round it, as round a right
//!    angle; inside, it is what makes it change least from node to node —
//!    GMDS's `laplace_solve`. On
//!    a curved surface two nodes' frames are not in the same plane, and a
//!    cross is carried from one to the other turned by the angle between
//!    their frames, measured along the edge between them. A corner rounded
//!    off over a few triangles turns the field as a sharp one does, and
//!    lengths are of the shape, not of its triangles; a field without the
//!    singularities its corners call for is worked out again on its
//!    triangles cut finer.
//! 2. **Singularities** ([`CrossField::singularities`]): the triangles the
//!    field turns a quarter of a turn round. One turning the way round its
//!    triangle does is a point three quadrangles meet at; the other way,
//!    five.
//! 3. **Separatrices** ([`Layout::of`]): from each singularity, a line
//!    along the field in each of its three or five directions, and from
//!    each corner of the boundary that is not a right angle, a line into
//!    the surface in each direction of the cross there that is not along
//!    the boundary. Each is followed across the triangles with Heun's
//!    method until it meets the boundary or comes into another singularity
//!    along one of its directions. Where two lines cross, the crossing is
//!    a point of the layout — GMDS's original builder.
//! 4. **Patches**: the lines and the pieces of the boundary between their
//!    ends cut the surface into regions, each of which should have four
//!    corners. Those are the quadrangles.
//!
//! No angle is ever worked out to place anything: directions are complex
//! numbers multiplied and square-rooted, so the page and the terminal land
//! on the same points. Angles are measured only to choose — which way round
//! a point the lines leaving it go, which corners of a patch are corners.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::PI;

use crate::model::Geometry;

/// How far along each side of a corner sharper than 45° the crosses on the
/// boundary turn the long way round it: this share of the shorter side.
const SHARP_STRETCH: f64 = 0.25;

/// The stretch of boundary on each side of a corner its turn is measured
/// over, as a share of the surface's own length — the square root of its
/// area. A corner rounded off over a few triangles turns as a sharp one
/// does over that stretch, however finely the rounding is cut.
const WINDOW: f64 = 0.05;

/// The length the field is smoothed over while it is pulled to length one,
/// as a share of the surface's own length: a length of the shape, not of
/// its triangles, so that cutting them finer does not change the field.
const SMOOTHING: f64 = 0.07;

/// How many times the triangles may be cut in four, each into four, when
/// the field has not the singularities the corners call for, and the
/// most triangles that is done to.
const REFINEMENTS: usize = 2;
const MOST_TO_REFINE: usize = 100_000;

/// Why a surface could not be given a layout.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FrameError {
    #[error("no surface is tagged {0}")]
    NoSuchSurface(i32),
    #[error("surface {0} has no boundary: the cross field is fixed along it, and a closed surface has none")]
    Closed(i32),
    #[error("the boundary of surface {0} pinches at a node, and cannot be followed round")]
    Pinched(i32),
    #[error("surface {0} has a triangle with no area")]
    Degenerate(i32),
    #[error("a line of the field from {from} runs on without reaching the boundary or a singularity — it winds round, and the field cannot be cut into quadrangles along it")]
    Endless { from: String },
    #[error("a loop of the boundary of surface {0} has no line ending on it and no corner: it cannot be cut into the sides of quadrangles")]
    BareLoop(i32),
    #[error("the field cuts surface {surface} into {patches} regions, {bad} of which are not quadrangles: {detail}")]
    NotQuadrangles {
        surface: i32,
        patches: usize,
        bad: usize,
        detail: String,
    },
    #[error("surface {surface} cannot be cut to match the blocks next to it: {detail}")]
    Unmatched { surface: i32, detail: String },
}

// ---------------------------------------------------------------------------
// Complex numbers, three-vectors.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

impl C {
    pub const ZERO: C = C { re: 0.0, im: 0.0 };
    pub const ONE: C = C { re: 1.0, im: 0.0 };
    pub fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    fn conj(self) -> C {
        C::new(self.re, -self.im)
    }
    fn norm2(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    fn abs(self) -> f64 {
        self.norm2().sqrt()
    }
    fn scale(self, s: f64) -> C {
        C::new(self.re * s, self.im * s)
    }
    fn unit(self) -> Option<C> {
        let n = self.abs();
        (n > 1e-300).then(|| self.scale(1.0 / n))
    }
    fn pow4(self) -> C {
        let s = self * self;
        s * s
    }
    /// The square root with a non-negative real part.
    fn sqrt(self) -> C {
        let r = self.abs();
        if r == 0.0 {
            return C::ZERO;
        }
        let re = ((r + self.re) * 0.5).max(0.0).sqrt();
        let im = ((r - self.re) * 0.5).max(0.0).sqrt();
        C::new(re, if self.im < 0.0 { -im } else { im })
    }
    /// The angle, in (-π, π]: only ever to choose, never to place.
    fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
}

impl std::ops::Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
}
impl std::ops::Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
}
impl std::ops::Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> Option<V> {
    let n = norm(a);
    (n > 1e-300).then(|| mul(a, 1.0 / n))
}
fn dist(a: V, b: V) -> f64 {
    norm(sub(a, b))
}

/// The point of the segment from `a` to `b` nearest `x`.
fn closest_on_segment(x: V, a: V, b: V) -> V {
    let ab = sub(b, a);
    let t = (dot(sub(x, a), ab) / dot(ab, ab).max(1e-300)).clamp(0.0, 1.0);
    add(a, mul(ab, t))
}

/// The point of the triangle `a b c` nearest `x`: inside it, or on the
/// nearest of its sides.
fn closest_on_triangle(x: V, a: V, b: V, c: V) -> V {
    let n = cross(sub(b, a), sub(c, a));
    let nn = dot(n, n);
    if nn > 1e-300 {
        let down = sub(x, mul(n, dot(sub(x, a), n) / nn));
        let inside = [(a, b), (b, c), (c, a)]
            .iter()
            .all(|&(p, q)| dot(cross(sub(q, p), sub(down, p)), n) >= 0.0);
        if inside {
            return down;
        }
    }
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|&(p, q)| closest_on_segment(x, p, q))
        .min_by(|p, q| dist(*p, x).total_cmp(&dist(*q, x)))
        .unwrap_or(a)
}

/// A tangent frame: two directions at right angles in a plane, and the
/// normal to it, `e × f`.
#[derive(Clone, Copy, Debug)]
struct Frame {
    e: V,
    f: V,
    n: V,
}

impl Frame {
    /// The frame of a plane of normal `n`, its first direction `towards`
    /// as seen in it.
    fn new(n: V, towards: V) -> Frame {
        let along = sub(towards, mul(n, dot(towards, n)));
        let e = unit(along).unwrap_or_else(|| any_square_to(n));
        Frame {
            e,
            f: cross(n, e),
            n,
        }
    }
    /// A direction, as a complex number in this frame.
    fn of(&self, d: V) -> C {
        C::new(dot(d, self.e), dot(d, self.f))
    }
    /// A complex number of this frame, as a direction.
    fn at(&self, z: C) -> V {
        add(mul(self.e, z.re), mul(self.f, z.im))
    }
}

fn any_square_to(n: V) -> V {
    let least = (0..3)
        .min_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
        .unwrap_or(0);
    let mut axis = [0.0; 3];
    axis[least] = 1.0;
    unit(cross(n, axis)).unwrap_or([1.0, 0.0, 0.0])
}

// ---------------------------------------------------------------------------
// The surface, as triangles of its own.

/// How many straight sides a boundary side is in where its curve bends.
const BENDS: usize = 4;

/// One surface of a faceted model, with its own numbering of nodes and
/// what the field and the lines need to know of it.
pub struct Patch {
    pub surface: i32,
    /// The nodes, numbered here; `global` names each in the model.
    pub nodes: Vec<V>,
    pub global: Vec<u32>,
    pub triangles: Vec<[usize; 3]>,
    /// The triangle across each side `k` — from corner `k` to `k + 1` —
    /// or none on the boundary.
    neighbours: Vec<[Option<usize>; 3]>,
    /// Each triangle's frame: its first side, and its normal, the way it
    /// is wound.
    frames: Vec<Frame>,
    /// Each node's: the mean of its triangles' normals.
    node_frames: Vec<Frame>,
    /// The boundary, as loops of nodes in the triangles' winding, the
    /// surface on their left.
    pub(crate) loops: Vec<Vec<usize>>,
    /// The curve each boundary side runs along, by its two nodes in order.
    pub(crate) curve_of: HashMap<(usize, usize), i32>,
    /// What is between the two nodes of a boundary side on the smooth curve
    /// the side stands for, in order; nothing for a side that is straight.
    pub(crate) bends: HashMap<(usize, usize), Vec<V>>,
    /// The geometric corners, by node.
    pub(crate) corner_of: HashMap<usize, i32>,
    /// Those of them a curve off the surface meets: where another surface's
    /// boundary comes to this one's, and blocks of its will end.
    junctions: HashSet<usize>,
    /// The curves leaving the surface, each from a node of it.
    leaving: Vec<(i32, usize)>,
    /// The mean side of a triangle: what lengths are measured against.
    pub size: f64,
    /// The surface's own length: the square root of its area.
    pub span: f64,
}

impl Patch {
    /// The curves its boundary runs along.
    pub fn curves(&self) -> Vec<i32> {
        let mut out: Vec<i32> = self.curve_of.values().copied().collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Whether the boundary really turns at node `k` of loop `l`: a corner
    /// of the model, not within 45° of straight on there, or over the
    /// stretch of boundary round it — see [`WINDOW`].
    fn turns(&self, l: usize, k: usize) -> bool {
        self.corner_of.contains_key(&self.loops[l][k])
            && (self.node_turn(l, k).abs() >= PI / 4.0 || (self.angle(l, k) - PI).abs() >= PI / 4.0)
    }

    /// How many quadrangles meet at corner `k` of loop `l`: its angle
    /// over quarter turns, at least one — the angle at the node, or, at a
    /// corner rounded off, over the stretch round it.
    fn quads(&self, l: usize, k: usize) -> f64 {
        let angle = if self.rounded(l, k) {
            self.angle(l, k)
        } else {
            PI - self.node_turn(l, k)
        };
        (angle / (PI / 2.0)).round().max(1.0)
    }

    /// How far the boundary turns at node `k` of loop `l`, between its two
    /// sides there: positive to the left, round the surface.
    fn node_turn(&self, l: usize, k: usize) -> f64 {
        let ring = &self.loops[l];
        let n = ring.len();
        let (a, v, b) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
        let frame = self.node_frames[v];
        let out = frame.of(sub(self.nodes[b], self.nodes[v])).arg();
        let back = frame.of(sub(self.nodes[a], self.nodes[v])).arg();
        // The surface is on the left going round: from the side out,
        // anticlockwise to the side back in, is the angle inside.
        PI - (back - out).rem_euclid(2.0 * PI)
    }

    /// The positions in loop `l` of the nodes round corner `k` its turn is
    /// measured over: those back and those on, nearest first, each run
    /// stopping short of the next corner and of half way to it.
    fn window(&self, l: usize, k: usize) -> (Vec<usize>, Vec<usize>) {
        let ring = &self.loops[l];
        let n = ring.len();
        let reach = WINDOW * self.span;
        let run = |dir: isize| -> Vec<usize> {
            let at = |s: isize| (k as isize + dir * s).rem_euclid(n as isize) as usize;
            // The side's length, to the next corner.
            let mut side = 0.0;
            for s in 1..n as isize {
                side += dist(self.nodes[ring[at(s)]], self.nodes[ring[at(s - 1)]]);
                if self.corner_of.contains_key(&ring[at(s)]) {
                    break;
                }
            }
            let mut out = Vec::new();
            let mut along = 0.0;
            for s in 1..n as isize {
                along += dist(self.nodes[ring[at(s)]], self.nodes[ring[at(s - 1)]]);
                let x = at(s);
                if self.corner_of.contains_key(&ring[x]) || along >= reach || along >= 0.5 * side {
                    break;
                }
                out.push(x);
            }
            out
        };
        (run(-1), run(1))
    }

    /// The angle inside the boundary at node `k` of loop `l`, measured over
    /// the stretch of boundary round it: π less all it turns there.
    fn angle(&self, l: usize, k: usize) -> f64 {
        let (back, on) = self.window(l, k);
        PI - self.node_turn(l, k)
            - back
                .iter()
                .chain(&on)
                .map(|&j| self.node_turn(l, j))
                .sum::<f64>()
    }

    /// Whether corner `k` of loop `l` turns only over the stretch round it:
    /// a corner rounded off, which no one node of it turns at.
    fn rounded(&self, l: usize, k: usize) -> bool {
        self.corner_of.contains_key(&self.loops[l][k])
            && self.node_turn(l, k).abs() < PI / 4.0
            && (self.angle(l, k) - PI).abs() >= PI / 4.0
    }

    /// The crosses along the boundary round corner `k` of loop `l`, rounded
    /// off: from the first node of the stretch round it to the last, they
    /// follow the boundary as it turns, less the quarter turns the
    /// quadrangles there make up for — a whole turn of `u` for each one
    /// fewer than two meeting at the corner. That is shared out as the
    /// boundary turns, so the cross turns at the rounding, as at a sharp
    /// corner it turns at the corner. Each node strictly inside the
    /// stretch, with its cross as `u` in its own frame; the first and last
    /// keep theirs.
    fn rounded_stretch(&self, l: usize, k: usize, fixed: &[Option<C>]) -> Vec<(usize, C)> {
        let ring = &self.loops[l];
        let (back, on) = self.window(l, k);
        let path: Vec<usize> = back.iter().rev().copied().chain([k]).chain(on).collect();
        let m = path.len() - 1;
        let quads = self.quads(l, k);
        let turn: Vec<f64> = path.iter().map(|&j| self.node_turn(l, j)).collect();
        // The crosses following the boundary, carried node to node: half
        // of each node's turn either side of it.
        let mut lifted = vec![fixed[ring[path[0]]].unwrap_or(C::ONE)];
        let mut share = vec![0.0];
        for i in 0..m {
            let (a, b) = (ring[path[i]], ring[path[i + 1]]);
            let phase = 2.0 * (turn[i] + turn[i + 1]);
            let next = self.transport(a, b).pow4() * lifted[i] * C::new(phase.cos(), phase.sin());
            lifted.push(next);
            share.push(share[i] + turn[i].abs() + turn[i + 1].abs());
        }
        let total = share[m].max(1e-300);
        let last = fixed[ring[path[m]]].unwrap_or(lifted[m]);
        let slip = (last * lifted[m].conj()).arg();
        let made_up = slip - 2.0 * PI * (2.0 - quads);
        (1..m)
            .map(|i| {
                let phase = made_up * share[i] / total;
                (ring[path[i]], lifted[i] * C::new(phase.cos(), phase.sin()))
            })
            .collect()
    }

    /// The crosses along the boundary near corner `k` of `ring`, sharper
    /// than 45°, turning the long way round it: from along the side in, a
    /// stretch back, to along the side out, a stretch on — by a quarter
    /// turn more than the two sides differ by, as round a right angle. Each
    /// node of the two stretches and the corner, with its cross as `u` in
    /// its own frame.
    fn sharp_stretch(&self, k: usize, ring: &[usize]) -> Vec<(usize, C)> {
        let m = ring.len();
        let v = ring[k];
        let at = |s: isize| ring[(k as isize + s).rem_euclid(m as isize) as usize];
        // A side's run of nodes from the corner to the next corner, and its
        // length.
        let run = |dir: isize| -> (Vec<usize>, Vec<f64>) {
            let mut nodes = vec![v];
            let mut lengths = vec![0.0];
            for s in 1..m as isize {
                let x = at(dir * s);
                let d = norm(sub(self.nodes[x], self.nodes[*nodes.last().unwrap()]));
                lengths.push(lengths.last().unwrap() + d);
                nodes.push(x);
                if self.corner_of.contains_key(&x) {
                    break;
                }
            }
            (nodes, lengths)
        };
        let (back, back_len) = run(-1);
        let (on, on_len) = run(1);
        let reach = SHARP_STRETCH * back_len.last().unwrap().min(*on_len.last().unwrap());
        // In the corner's frame: along the side in, and the turn to the
        // side out the long way — the boundary turns the cross by four
        // times its exterior angle, less a whole turn rather than two.
        let frame = &self.node_frames[v];
        let into = frame
            .of(sub(self.nodes[v], self.nodes[back[1]]))
            .unit()
            .unwrap_or(C::ONE);
        let onto = frame
            .of(sub(self.nodes[on[1]], self.nodes[v]))
            .unit()
            .unwrap_or(C::ONE);
        let exterior = (onto * into.conj()).arg();
        let turn = 4.0 * exterior - 2.0 * PI;
        let u_in = into.pow4();
        let mut out = vec![(v, u_in * C::new((turn / 2.0).cos(), (turn / 2.0).sin()))];
        // Along each stretch, the share of the turn by how far from the
        // corner, carried from the corner's frame to each node's along the
        // boundary.
        for (nodes, lengths, sign) in [(&back, &back_len, -1.0), (&on, &on_len, 1.0)] {
            let mut carried = C::ONE;
            for s in 1..nodes.len() {
                if lengths[s] >= reach || self.corner_of.contains_key(&nodes[s]) {
                    break;
                }
                carried = self.transport(nodes[s - 1], nodes[s]).pow4() * carried;
                let t = 0.5 + 0.5 * sign * (lengths[s] / reach);
                let phase = turn * t;
                out.push((nodes[s], carried * u_in * C::new(phase.cos(), phase.sin())));
            }
        }
        out
    }

    /// The point of the surface's triangles nearest `x`.
    pub fn closest(&self, x: V) -> V {
        self.triangles
            .iter()
            .map(|t| closest_on_triangle(x, self.nodes[t[0]], self.nodes[t[1]], self.nodes[t[2]]))
            .min_by(|p, q| dist(*p, x).total_cmp(&dist(*q, x)))
            .unwrap_or(x)
    }

    /// The point of the boundary nearest `x`, and the curve it is on.
    pub fn closest_on_boundary(&self, x: V) -> (V, Option<i32>) {
        let mut best: Option<(f64, V, Option<i32>)> = None;
        for ring in &self.loops {
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                let p = closest_on_segment(x, self.nodes[a], self.nodes[b]);
                let d = dist(p, x);
                if best.as_ref().is_none_or(|(bd, _, _)| d < *bd) {
                    best = Some((d, p, self.curve_of.get(&(a, b)).copied()));
                }
            }
        }
        best.map_or((x, None), |(_, p, c)| (p, c))
    }

    /// How far along curve `curve` of the boundary the point of it nearest
    /// `x` is, from one end of the run of the boundary along it; none if
    /// the boundary does not run along it.
    pub fn along_curve(&self, curve: i32, x: V) -> Option<f64> {
        let mut best: Option<(f64, f64)> = None;
        for ring in &self.loops {
            let n = ring.len();
            let on =
                |k: usize| self.curve_of.get(&(ring[k % n], ring[(k + 1) % n])) == Some(&curve);
            // Start where a run along the curve starts, so that it is not
            // cut in two where the ring happens to begin.
            let Some(start) = (0..n)
                .find(|&k| on(k) && !on(k + n - 1))
                .or((0..n).find(|&k| on(k)))
            else {
                continue;
            };
            let mut length = 0.0;
            for k in start..start + n {
                if !on(k) {
                    break;
                }
                let (a, b) = (self.nodes[ring[k % n]], self.nodes[ring[(k + 1) % n]]);
                let p = closest_on_segment(x, a, b);
                let d = dist(p, x);
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, length + dist(a, p)));
                }
                length += dist(a, b);
            }
        }
        best.map(|(_, s)| s)
    }

    /// The triangle whose middle is nearest `x`.
    fn nearest_triangle(&self, x: V) -> usize {
        (0..self.triangles.len())
            .min_by(|&a, &b| dist(self.centre(a), x).total_cmp(&dist(self.centre(b), x)))
            .unwrap_or(0)
    }

    /// File again the pieces of a line from point `moved` on, bent out of
    /// the triangles they were traced in: each under the triangle nearest
    /// its start, and as near those nearest its end and their neighbours.
    fn refile(&self, line: &mut Line, moved: usize) {
        let n = line.points.len();
        for k in moved.saturating_sub(1)..n.saturating_sub(1) {
            let (ta, tb) = (
                self.nearest_triangle(line.points[k]),
                self.nearest_triangle(line.points[k + 1]),
            );
            line.triangles[k] = ta;
            let mut also: Vec<usize> = vec![tb];
            for t in [ta, tb] {
                also.extend(self.neighbours[t].iter().flatten().copied());
            }
            also.sort_unstable();
            also.dedup();
            for t in also {
                if t != ta {
                    line.near.push((k, t));
                }
            }
        }
    }

    /// The triangle with the boundary side from node `a` to `b`.
    fn triangle_on(&self, a: usize, b: usize) -> Option<usize> {
        (0..self.triangles.len()).find(|&t| {
            let tri = self.triangles[t];
            (0..3).any(|k| {
                self.neighbours[t][k].is_none()
                    && ((tri[k], tri[(k + 1) % 3]) == (a, b)
                        || (tri[k], tri[(k + 1) % 3]) == (b, a))
            })
        })
    }

    pub fn of(geometry: &Geometry, surface: i32) -> Result<Patch, FrameError> {
        Patch::of_surfaces(geometry, surface, &[surface])
    }

    /// The patch of several surfaces of the model taken as one — those of
    /// a composite surface, named `surface` — the curves between them
    /// inside it. Each is wound as the first one is, where they meet.
    pub fn of_surfaces(
        geometry: &Geometry,
        surface: i32,
        members: &[i32],
    ) -> Result<Patch, FrameError> {
        let mut found = Vec::with_capacity(members.len());
        for m in members {
            found.push(
                geometry
                    .surfaces()
                    .iter()
                    .find(|s| s.tag == *m)
                    .ok_or(FrameError::NoSuchSurface(surface))?,
            );
        }
        if found.is_empty() {
            return Err(FrameError::NoSuchSurface(surface));
        }
        // Each member turned, if need be, to be wound as those already
        // taken: a side they share is gone along the other way.
        let mut flipped = vec![false; found.len()];
        let mut taken = vec![false; found.len()];
        let mut sides: HashSet<(u32, u32)> = HashSet::new();
        let take = |i: usize, flip: bool, sides: &mut HashSet<(u32, u32)>| {
            for t in &found[i].triangles {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    sides.insert(if flip { (b, a) } else { (a, b) });
                }
            }
        };
        taken[0] = true;
        take(0, false, &mut sides);
        loop {
            let mut progressed = false;
            for i in 0..found.len() {
                if taken[i] {
                    continue;
                }
                let (mut same, mut other) = (false, false);
                for t in &found[i].triangles {
                    for k in 0..3 {
                        let (a, b) = (t[k], t[(k + 1) % 3]);
                        same |= sides.contains(&(a, b));
                        other |= sides.contains(&(b, a));
                    }
                }
                if same || other {
                    flipped[i] = same && !other;
                    taken[i] = true;
                    take(i, flipped[i], &mut sides);
                    progressed = true;
                }
            }
            if !progressed {
                break;
            }
        }
        let mut local: BTreeMap<u32, usize> = BTreeMap::new();
        let mut global = Vec::new();
        let mut nodes = Vec::new();
        let mut triangles = Vec::new();
        for (f, flip) in found.iter().zip(&flipped) {
            for t in &f.triangles {
                let t = if *flip { [t[0], t[2], t[1]] } else { *t };
                triangles.push(t.map(|g| {
                    *local.entry(g).or_insert_with(|| {
                        global.push(g);
                        nodes.push(geometry.nodes()[g as usize]);
                        nodes.len() - 1
                    })
                }));
            }
        }

        let mut curve_of = HashMap::new();
        for curve in geometry.curves() {
            for s in &curve.segments {
                if let (Some(&a), Some(&b)) = (local.get(&s[0]), local.get(&s[1])) {
                    curve_of.insert((a, b), curve.tag);
                    curve_of.insert((b, a), curve.tag);
                }
            }
        }
        let corners: HashMap<usize, i32> = geometry
            .corners()
            .iter()
            .filter_map(|c| local.get(&c.node).map(|&v| (v, c.tag)))
            .collect();
        // Each node a segment of a curve leaves the surface from.
        let mut leaving = Vec::new();
        for curve in geometry.curves() {
            for s in &curve.segments {
                for (g, other) in [(s[0], s[1]), (s[1], s[0])] {
                    if let (Some(&v), None) = (local.get(&g), local.get(&other)) {
                        leaving.push((curve.tag, v));
                    }
                }
            }
        }
        let mut patch = Patch::build(
            surface, nodes, global, triangles, curve_of, corners, leaving,
        )?;
        for ring in &patch.loops {
            for k in 0..ring.len() {
                let side = (ring[k], ring[(k + 1) % ring.len()]);
                let Some(curve) = patch.curve_of.get(&side) else {
                    continue;
                };
                let ends = [patch.global[side.0], patch.global[side.1]];
                let (a, b) = (patch.nodes[side.0], patch.nodes[side.1]);
                let on = |i: usize| i as f64 / BENDS as f64;
                let points: Vec<V> = (1..BENDS)
                    .map(|i| geometry.curve_point(*curve, ends, on(i)))
                    .collect();
                let off = |(i, p): (usize, &V)| {
                    dist(*p, [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * on(i + 1)))
                };
                if points.iter().enumerate().map(off).fold(0.0, f64::max) > 1e-6 * dist(a, b) {
                    patch.bends.insert(side, points);
                }
            }
        }
        Ok(patch)
    }

    /// The patch of `triangles` on `nodes`: `curve_of` the curve each pair
    /// of nodes runs along, `corners` the corners of the model among the
    /// nodes, `leaving` the curves leaving the surface from a node.
    fn build(
        surface: i32,
        nodes: Vec<V>,
        global: Vec<u32>,
        triangles: Vec<[usize; 3]>,
        curve_of: HashMap<(usize, usize), i32>,
        corners: HashMap<usize, i32>,
        leaving: Vec<(i32, usize)>,
    ) -> Result<Patch, FrameError> {
        let mut side_of: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        for (t, tri) in triangles.iter().enumerate() {
            for k in 0..3 {
                side_of.insert((tri[k], tri[(k + 1) % 3]), (t, k));
            }
        }
        let neighbours: Vec<[Option<usize>; 3]> = triangles
            .iter()
            .map(|tri| [0, 1, 2].map(|k| side_of.get(&(tri[(k + 1) % 3], tri[k])).map(|&(t, _)| t)))
            .collect();

        let mut frames = Vec::with_capacity(triangles.len());
        let mut sum = vec![[0.0; 3]; nodes.len()];
        let mut first = vec![None; nodes.len()];
        let mut length = 0.0;
        for tri in &triangles {
            let [a, b, c] = tri.map(|k| nodes[k]);
            let area = cross(sub(b, a), sub(c, a));
            let n = unit(area).ok_or(FrameError::Degenerate(surface))?;
            frames.push(Frame::new(n, sub(b, a)));
            for k in 0..3 {
                sum[tri[k]] = add(sum[tri[k]], area);
                first[tri[k]].get_or_insert(tri[(k + 1) % 3]);
                length += dist(nodes[tri[k]], nodes[tri[(k + 1) % 3]]);
            }
        }
        let size = length / (3 * triangles.len()).max(1) as f64;
        let area: f64 = triangles
            .iter()
            .map(|t| {
                0.5 * norm(cross(
                    sub(nodes[t[1]], nodes[t[0]]),
                    sub(nodes[t[2]], nodes[t[0]]),
                ))
            })
            .sum();
        let span = area.sqrt();
        let node_frames: Vec<Frame> = (0..nodes.len())
            .map(|v| {
                let n = unit(sum[v]).unwrap_or([0.0, 0.0, 1.0]);
                let towards = first[v].map_or([1.0, 0.0, 0.0], |w| sub(nodes[w], nodes[v]));
                Frame::new(n, towards)
            })
            .collect();

        // The boundary: each side no other triangle has the other way.
        let mut next: BTreeMap<usize, usize> = BTreeMap::new();
        for tri in &triangles {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                if !side_of.contains_key(&(b, a)) && next.insert(a, b).is_some() {
                    return Err(FrameError::Pinched(surface));
                }
            }
        }
        if next.is_empty() {
            return Err(FrameError::Closed(surface));
        }
        let mut loops = Vec::new();
        let mut seen: HashSet<usize> = HashSet::new();
        for &start in next.keys() {
            if seen.contains(&start) {
                continue;
            }
            let mut ring = vec![start];
            seen.insert(start);
            let mut at = start;
            while let Some(&on) = next.get(&at) {
                if on == start {
                    break;
                }
                if !seen.insert(on) {
                    return Err(FrameError::Pinched(surface));
                }
                ring.push(on);
                at = on;
            }
            loops.push(ring);
        }
        let mut on_boundary = vec![false; nodes.len()];
        for v in loops.iter().flatten() {
            on_boundary[*v] = true;
        }

        let corner_of: HashMap<usize, i32> = corners
            .into_iter()
            .filter(|(v, _)| on_boundary[*v])
            .collect();
        let own: HashSet<i32> = loops
            .iter()
            .flat_map(|ring| {
                (0..ring.len()).filter_map(|k| curve_of.get(&(ring[k], ring[(k + 1) % ring.len()])))
            })
            .copied()
            .collect();
        // The corners a curve off the surface leaves from: a curve inside
        // it, as a seam is, meets no other surface there.
        let junctions: HashSet<usize> = leaving
            .iter()
            .filter(|(curve, v)| !own.contains(curve) && corner_of.contains_key(v))
            .map(|&(_, v)| v)
            .collect();

        Ok(Patch {
            surface,
            nodes,
            global,
            triangles,
            neighbours,
            frames,
            node_frames,
            loops,
            curve_of,
            bends: HashMap::new(),
            corner_of,
            junctions,
            leaving,
            size,
            span,
        })
    }

    /// The same surface, each triangle cut into four at the middles of its
    /// sides: a field on it is closer to the field of the shape. The new
    /// nodes are on the triangles, not on the shape, and none is a node
    /// of the model.
    fn refined(&self) -> Result<Patch, FrameError> {
        let mut nodes = self.nodes.clone();
        let mut global = self.global.clone();
        let mut middle: HashMap<(usize, usize), usize> = HashMap::new();
        let mut at = |a: usize, b: usize, nodes: &mut Vec<V>, global: &mut Vec<u32>| -> usize {
            *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                nodes.push(mul(add(nodes[a], nodes[b]), 0.5));
                global.push(u32::MAX);
                nodes.len() - 1
            })
        };
        let mut triangles = Vec::with_capacity(4 * self.triangles.len());
        let mut curve_of = HashMap::new();
        for &[a, b, c] in &self.triangles {
            let (ab, bc, ca) = (
                at(a, b, &mut nodes, &mut global),
                at(b, c, &mut nodes, &mut global),
                at(c, a, &mut nodes, &mut global),
            );
            triangles.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            for (x, y, m) in [(a, b, ab), (b, c, bc), (c, a, ca)] {
                if let Some(&curve) = self.curve_of.get(&(x, y)) {
                    for pair in [(x, m), (m, x), (m, y), (y, m)] {
                        curve_of.insert(pair, curve);
                    }
                }
            }
        }
        Patch::build(
            self.surface,
            nodes,
            global,
            triangles,
            curve_of,
            self.corner_of.clone(),
            self.leaving.clone(),
        )
    }

    /// The singularities the corners call for, each of three counting
    /// one and each of five less one: four for each of the surface's Euler
    /// characteristic, less one for each quadrangle fewer than two at a
    /// corner — a right angle holds one — and more for each more.
    fn called_for(&self) -> i32 {
        let mut sides = HashSet::new();
        for t in &self.triangles {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                sides.insert((a.min(b), a.max(b)));
            }
        }
        let euler = self.nodes.len() as i32 - sides.len() as i32 + self.triangles.len() as i32;
        let mut called = 4 * euler;
        for (l, ring) in self.loops.iter().enumerate() {
            for k in 0..ring.len() {
                if self.turns(l, k) {
                    called -= 2 - self.quads(l, k) as i32;
                }
            }
        }
        called
    }

    /// The turn that carries a direction of node `i`'s frame into node
    /// `j`'s: the edge between them, seen from each, as unit complex
    /// numbers, and the one divided by the other.
    fn transport(&self, i: usize, j: usize) -> C {
        let d = sub(self.nodes[j], self.nodes[i]);
        let zi = self.node_frames[i].of(d).unit().unwrap_or(C::ONE);
        let zj = self.node_frames[j].of(d).unit().unwrap_or(C::ONE);
        zj * zi.conj()
    }

    /// The same, from node `v`'s frame into triangle `t`'s, along the side
    /// of `t` leaving `v`.
    fn to_triangle(&self, t: usize, k: usize) -> C {
        let tri = self.triangles[t];
        let d = sub(self.nodes[tri[(k + 1) % 3]], self.nodes[tri[k]]);
        let zv = self.node_frames[tri[k]].of(d).unit().unwrap_or(C::ONE);
        let zt = self.frames[t].of(d).unit().unwrap_or(C::ONE);
        zt * zv.conj()
    }

    /// Where a point of triangle `t`'s plane is, as weights of its three
    /// corners — negative outside it.
    fn weights(&self, t: usize, p: V) -> [f64; 3] {
        let [a, b, c] = self.triangles[t].map(|k| self.nodes[k]);
        let (u, v, w) = (sub(b, a), sub(c, a), sub(p, a));
        let (uu, uv, vv) = (dot(u, u), dot(u, v), dot(v, v));
        let (wu, wv) = (dot(w, u), dot(w, v));
        let det = uu * vv - uv * uv;
        if det.abs() < 1e-300 {
            return [1.0 / 3.0; 3];
        }
        let l1 = (vv * wu - uv * wv) / det;
        let l2 = (uu * wv - uv * wu) / det;
        [1.0 - l1 - l2, l1, l2]
    }

    fn centre(&self, t: usize) -> V {
        let [a, b, c] = self.triangles[t].map(|k| self.nodes[k]);
        mul(add(add(a, b), c), 1.0 / 3.0)
    }
}

// ---------------------------------------------------------------------------
// The field.

/// A cross field on a surface: a cross at every node.
pub struct CrossField {
    pub patch: Patch,
    /// `e^{4iθ}` in each node's frame, of length one.
    u: Vec<C>,
    /// Each triangle's corners' crosses, carried into its own frame.
    corners: Vec<[C; 3]>,
}

/// A point the field is singular at.
#[derive(Clone, Debug)]
pub struct Singularity {
    pub at: V,
    pub triangle: usize,
    /// How many quadrangles meet there: three or five.
    pub valence: u32,
    /// The directions the lines leave it in, in the triangle's frame.
    directions: Vec<V>,
    /// Two directions at right angles in its triangle's plane.
    plane: (V, V),
}

impl Singularity {
    /// Two directions at right angles in the plane it lies in, to draw it
    /// with.
    pub fn tangents(&self) -> (V, V) {
        self.plane
    }
}

impl CrossField {
    /// The smoothest cross field on `surface` that runs along its boundary.
    pub fn of(geometry: &Geometry, surface: i32) -> Result<CrossField, FrameError> {
        Ok(CrossField::on(Patch::of(geometry, surface)?))
    }

    /// The same on several surfaces taken as one: a composite surface's.
    pub fn of_surfaces(
        geometry: &Geometry,
        surface: i32,
        members: &[i32],
    ) -> Result<CrossField, FrameError> {
        Ok(CrossField::on(Patch::of_surfaces(
            geometry, surface, members,
        )?))
    }

    /// The smoothest cross field on `patch` that runs along its boundary.
    /// If it has not the singularities the corners call for — triangles
    /// too coarse for the field to turn as the shape asks — it is worked
    /// out again on the triangles cut finer, if that gives them.
    pub fn on(patch: Patch) -> CrossField {
        let called = patch.called_for();
        let field = CrossField::solve(patch);
        if field.index() == called {
            return field;
        }
        let mut finer = &field;
        let mut tried;
        for _ in 0..REFINEMENTS {
            if 4 * finer.patch.triangles.len() > MOST_TO_REFINE {
                break;
            }
            let Ok(patch) = finer.patch.refined() else {
                break;
            };
            tried = CrossField::solve(patch);
            if tried.index() == called {
                return tried;
            }
            finer = &tried;
        }
        field
    }

    /// The sum of the field's singularities: each of three one, each of
    /// five less one.
    fn index(&self) -> i32 {
        (0..self.patch.triangles.len())
            .map(|t| self.turn_round(t))
            .sum()
    }

    /// How many quarter turns the field makes round triangle `t`.
    fn turn_round(&self, t: usize) -> i32 {
        let c = self.corners[t];
        if c.iter().any(|z| z.abs() < 1e-12) {
            return 0;
        }
        let turn: f64 = (0..3).map(|k| (c[(k + 1) % 3] * c[k].conj()).arg()).sum();
        (turn / (2.0 * PI)).round() as i32
    }

    fn solve(patch: Patch) -> CrossField {
        let n = patch.nodes.len();
        // Fixed on the boundary: along it. Where it turns, the mean of the
        // crosses of its two sides — the same cross at a right angle.
        let mut fixed: Vec<Option<C>> = vec![None; n];
        for ring in &patch.loops {
            for k in 0..ring.len() {
                let (a, v, b) = (
                    ring[(k + ring.len() - 1) % ring.len()],
                    ring[k],
                    ring[(k + 1) % ring.len()],
                );
                let frame = &patch.node_frames[v];
                let into = frame
                    .of(sub(patch.nodes[v], patch.nodes[a]))
                    .unit()
                    .unwrap_or(C::ONE)
                    .pow4();
                let out = frame
                    .of(sub(patch.nodes[b], patch.nodes[v]))
                    .unit()
                    .unwrap_or(C::ONE)
                    .pow4();
                fixed[v] = Some((into + out).unit().unwrap_or(out));
            }
        }

        // A corner sharper than 45° holds one quadrangle, not none. Its
        // two sides' crosses differ by less than an eighth of a turn the
        // short way, and the smoothest field takes it, as if the corner
        // were a flat point of the boundary: no singularity inside makes
        // up for it. So near such a corner the crosses on the boundary
        // turn the long way instead, a little at each node along a stretch
        // of each side: the boundary then turns the field as a right angle
        // does, and a singularity of three inside makes up for it — as
        // Desobry et al. smooth a sharp corner as if it were a right angle.
        let mut rounded = Vec::new();
        for (l, ring) in patch.loops.iter().enumerate() {
            let m = ring.len();
            for k in 0..m {
                let v = ring[k];
                if !patch.corner_of.contains_key(&v) {
                    continue;
                }
                if patch.rounded(l, k) {
                    rounded.push((l, k));
                    continue;
                }
                let (a, b) = (ring[(k + m - 1) % m], ring[(k + 1) % m]);
                let frame = &patch.node_frames[v];
                let out = frame.of(sub(patch.nodes[b], patch.nodes[v])).arg();
                let back = frame.of(sub(patch.nodes[a], patch.nodes[v])).arg();
                // The surface is on the left going round, as for `sources`.
                let span = (back - out).rem_euclid(2.0 * PI);
                if span >= PI / 4.0 {
                    continue;
                }
                for (place, along) in patch.sharp_stretch(k, ring) {
                    fixed[place] = Some(along);
                }
            }
        }
        // A corner rounded off turns the field as a sharp one: see
        // `rounded_stretch`.
        for (l, k) in rounded {
            for (place, along) in patch.rounded_stretch(l, k, &fixed) {
                fixed[place] = Some(along);
            }
        }

        // The rest: the Laplacian, weighted by cotangents kept positive,
        // the crosses carried along each edge.
        let mut weights: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for tri in &patch.triangles {
            for k in 0..3 {
                let (i, j, o) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
                let (a, b) = (
                    sub(patch.nodes[i], patch.nodes[o]),
                    sub(patch.nodes[j], patch.nodes[o]),
                );
                let cot = dot(a, b) / norm(cross(a, b)).max(1e-300);
                *weights.entry((i.min(j), i.max(j))).or_insert(0.0) += 0.5 * cot;
            }
        }
        let unknown: Vec<usize> = (0..n).filter(|v| fixed[*v].is_none()).collect();
        let index: HashMap<usize, usize> =
            unknown.iter().enumerate().map(|(k, &v)| (v, k)).collect();
        let m = unknown.len();
        let mut diagonal = vec![0.0; m];
        let mut rows: Vec<Vec<(usize, C)>> = vec![Vec::new(); m];
        let mut rhs = vec![C::ZERO; m];
        for (&(i, j), &w) in &weights {
            let w = w.max(1e-3);
            // E = w |u_j - R_ij u_i|², R_ij the fourth power of the turn
            // from i's frame to j's.
            let r_ij = patch.transport(i, j).pow4();
            let r_ji = r_ij.conj();
            for (a, b, r_ba) in [(i, j, r_ji), (j, i, r_ij)] {
                // Row of a: w u_a − w R_ba u_b.
                let Some(&ra) = index.get(&a) else { continue };
                diagonal[ra] += w;
                match index.get(&b) {
                    Some(&rb) => rows[ra].push((rb, r_ba.scale(-w))),
                    None => rhs[ra] = rhs[ra] + (r_ba * fixed[b].expect("fixed")).scale(w),
                }
            }
        }
        let mut solved = conjugate_gradients(&diagonal, &rows, &rhs);

        // The linear solution puts singularities where it pleases its
        // average, which is not where they belong: on a disk, all four in
        // the middle at once. Diffused a short time and made unit again,
        // over and over — the MBO scheme — the field is pulled towards
        // one of length one everywhere, and its singularities apart.
        let mut mass = vec![0.0; m];
        for tri in &patch.triangles {
            let [a, b, c] = tri.map(|k| patch.nodes[k]);
            let third = norm(cross(sub(b, a), sub(c, a))) / 6.0;
            for v in tri {
                if let Some(&k) = index.get(v) {
                    mass[k] += third;
                }
            }
        }
        let tau = (SMOOTHING * patch.span).max(2.0 * patch.size).powi(2);
        let stiff: Vec<f64> = (0..m).map(|k| diagonal[k] + mass[k] / tau).collect();
        for _ in 0..MBO_ROUNDS {
            let unit_now: Vec<C> = solved.iter().map(|z| z.unit().unwrap_or(C::ONE)).collect();
            let pulled: Vec<C> = (0..m)
                .map(|k| rhs[k] + unit_now[k].scale(mass[k] / tau))
                .collect();
            let next = conjugate_gradients(&stiff, &rows, &pulled);
            let moved = next
                .iter()
                .zip(&unit_now)
                .map(|(a, b)| (a.unit().unwrap_or(C::ONE) - *b).abs())
                .fold(0.0, f64::max);
            solved = next;
            if moved < 1e-4 {
                break;
            }
        }
        let u: Vec<C> = (0..n)
            .map(|v| match fixed[v] {
                Some(c) => c,
                None => solved[index[&v]].unit().unwrap_or(C::ONE),
            })
            .collect();
        let corners = (0..patch.triangles.len())
            .map(|t| [0, 1, 2].map(|k| patch.to_triangle(t, k).pow4() * u[patch.triangles[t][k]]))
            .collect();
        CrossField { patch, u, corners }
    }

    /// The cross at a point of triangle `t`, as `e^{4iθ}` in its frame and
    /// not made unit: nearly nothing near a singularity.
    fn at(&self, t: usize, p: V) -> C {
        let w = self.patch.weights(t, p);
        let c = self.corners[t];
        c[0].scale(w[0]) + c[1].scale(w[1]) + c[2].scale(w[2])
    }

    /// The direction of the cross at `p` in triangle `t` nearest `towards`,
    /// or none where the field vanishes.
    fn direction(&self, t: usize, p: V, towards: V) -> Option<V> {
        let u = self.at(t, p).unit()?;
        let w = u.sqrt().sqrt();
        let frame = &self.patch.frames[t];
        let mut best: Option<(f64, V)> = None;
        let mut z = w;
        for _ in 0..4 {
            let d = frame.at(z);
            let s = dot(d, towards);
            if best.is_none_or(|(b, _)| s > b) {
                best = Some((s, d));
            }
            z = z * C::new(0.0, 1.0);
        }
        best.map(|(_, d)| d)
    }

    /// The crosses to draw: one per triangle, at its middle, its four arms
    /// each `reach` long.
    pub fn crosses(&self, reach: f64) -> Vec<[V; 2]> {
        let mut out = Vec::with_capacity(2 * self.patch.triangles.len());
        for t in 0..self.patch.triangles.len() {
            let c = self.patch.centre(t);
            let Some(u) = self.at(t, c).unit() else {
                continue;
            };
            let frame = &self.patch.frames[t];
            let mut z = u.sqrt().sqrt();
            for _ in 0..2 {
                let d = mul(frame.at(z), reach);
                out.push([sub(c, d), add(c, d)]);
                z = z * C::new(0.0, 1.0);
            }
        }
        out
    }

    /// Walk `length` in a straight line from `p` in triangle `t`, turning
    /// over each side crossed into the next triangle's plane: where it
    /// ends, and which way it is then going. None if the boundary comes
    /// first.
    fn straight(&self, mut t: usize, mut p: V, mut d: V, length: f64) -> Option<(usize, V, V)> {
        let patch = &self.patch;
        let mut left = length;
        for _ in 0..1000 {
            let n = patch.frames[t].n;
            d = unit(sub(d, mul(n, dot(d, n))))?;
            let w = patch.weights(t, p);
            let w2 = patch.weights(t, add(p, d));
            let mut exit = f64::INFINITY;
            let mut through = 0;
            for k in 0..3 {
                let dw = w2[k] - w[k];
                if dw < -1e-300 {
                    let s = -w[k].max(0.0) / dw;
                    if s < exit {
                        exit = s;
                        through = k;
                    }
                }
            }
            if exit >= left {
                return Some((t, add(p, mul(d, left)), d));
            }
            p = add(p, mul(d, exit.max(0.0)));
            left -= exit.max(0.0);
            let side = (through + 1) % 3;
            let tri = patch.triangles[t];
            let (a, b) = (tri[side], tri[(side + 1) % 3]);
            let u = patch.neighbours[t][side]?;
            let along = unit(sub(patch.nodes[b], patch.nodes[a]))?;
            let out_t = cross(along, patch.frames[t].n);
            let in_u = cross(along, patch.frames[u].n);
            d = add(mul(along, dot(d, along)), mul(in_u, dot(d, out_t)));
            t = u;
        }
        None
    }

    /// The node values, for a test to look at.
    pub fn node_crosses(&self) -> &[C] {
        &self.u
    }

    /// The triangles the field turns a quarter of a turn round, and the
    /// point in each it vanishes at.
    pub fn singularities(&self) -> Vec<Singularity> {
        let mut out = Vec::new();
        for t in 0..self.patch.triangles.len() {
            let c = self.corners[t];
            let index = self.turn_round(t);
            if index == 0 {
                continue;
            }
            // Where the field, linear over the triangle, vanishes.
            let (d1, d2) = (c[1] - c[0], c[2] - c[0]);
            let det = d1.re * d2.im - d2.re * d1.im;
            let (mut l1, mut l2) = if det.abs() > 1e-300 {
                (
                    (-c[0].re * d2.im + d2.re * c[0].im) / det,
                    (-d1.re * c[0].im + c[0].re * d1.im) / det,
                )
            } else {
                (1.0 / 3.0, 1.0 / 3.0)
            };
            l1 = l1.clamp(0.0, 1.0);
            l2 = l2.clamp(0.0, 1.0 - l1);
            let [a, b, cc] = self.patch.triangles[t].map(|k| self.patch.nodes[k]);
            let at = add(a, add(mul(sub(b, a), l1), mul(sub(cc, a), l2)));
            let valence = if index > 0 { 3 } else { 5 };
            let directions = self.leaving(t, at, valence as usize);
            let frame = self.patch.frames[t];
            out.push(Singularity {
                at,
                triangle: t,
                plane: (frame.e, frame.f),
                valence,
                directions,
            });
        }
        out
    }

    /// The directions lines leave a singularity in: those where the cross
    /// out on a circle round it has an arm pointing straight back out —
    /// found round the circle, and refined by halving.
    ///
    /// The circle is a triangle and a half across, walked out to across
    /// the triangles in the way, rather than one triangle's own linear
    /// field: that is the field of three nodes, and leaned the lines
    /// leaving a singularity of three as far as 100°, 100° and 160°.
    fn leaving(&self, t: usize, at: V, valence: usize) -> Vec<V> {
        // The first circle that gives as many directions as there should
        // be; a circle crossing many triangles can see the field jump
        // between their planes and find a direction twice.
        let mut best: Vec<V> = Vec::new();
        for share in [1.5, 1.0, 2.0, 0.6, 0.05] {
            let found = self.leaving_on(t, at, share * self.patch.size);
            if found.len() == valence {
                return found;
            }
            if best.is_empty() || found.len().abs_diff(valence) < best.len().abs_diff(valence) {
                best = found;
            }
        }
        // Otherwise those found, near-repeats merged.
        let mut kept: Vec<V> = Vec::new();
        for d in best {
            if kept.iter().all(|k| dot(*k, d) < (PI / 9.0).cos()) {
                kept.push(d);
            }
        }
        kept
    }

    fn leaving_on(&self, t: usize, at: V, r: f64) -> Vec<V> {
        let frame = self.patch.frames[t];
        let misfit = |phi: f64| -> (f64, f64) {
            let d = C::new(phi.cos(), phi.sin());
            let (u, d) = match self.straight(t, at, frame.at(d), r) {
                Some((t2, p2, d2)) => (self.at(t2, p2), self.patch.frames[t2].of(d2)),
                None => (
                    self.at(t, add(at, mul(frame.at(d), 0.05 * self.patch.size))),
                    d,
                ),
            };
            let rel = u * d.pow4().conj();
            (rel.im, rel.re)
        };
        let steps = 720;
        let mut found = Vec::new();
        let mut last = misfit(0.0);
        for s in 1..=steps {
            let phi = 2.0 * PI * s as f64 / steps as f64;
            let now = misfit(phi);
            if last.0 <= 0.0 && now.0 > 0.0 || last.0 >= 0.0 && now.0 < 0.0 {
                let (mut lo, mut hi) = (2.0 * PI * (s - 1) as f64 / steps as f64, phi);
                let lo_sign = last.0;
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    if (misfit(mid).0 > 0.0) == (lo_sign > 0.0) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let phi = 0.5 * (lo + hi);
                if misfit(phi).1 > 0.0 {
                    found.push(frame.at(C::new(phi.cos(), phi.sin())));
                }
            }
            last = now;
        }
        found
    }
}

/// Conjugate gradients, preconditioned by the diagonal, for a Hermitian
/// system given row by row: `diagonal[i] x_i + Σ rows[i] = rhs[i]`.
fn conjugate_gradients(diagonal: &[f64], rows: &[Vec<(usize, C)>], rhs: &[C]) -> Vec<C> {
    let m = rhs.len();
    let apply = |x: &[C]| -> Vec<C> {
        (0..m)
            .map(|i| {
                rows[i]
                    .iter()
                    .fold(x[i].scale(diagonal[i]), |s, &(j, a)| s + a * x[j])
            })
            .collect()
    };
    let inner =
        |a: &[C], b: &[C]| -> f64 { a.iter().zip(b).map(|(x, y)| (x.conj() * *y).re).sum() };
    let mut x = vec![C::ZERO; m];
    let mut r: Vec<C> = rhs.to_vec();
    let mut z: Vec<C> = r
        .iter()
        .zip(diagonal)
        .map(|(v, d)| v.scale(1.0 / d))
        .collect();
    let mut p = z.clone();
    let mut rz = inner(&r, &z);
    let target = 1e-24 * inner(rhs, rhs).max(1e-300);
    for _ in 0..(10 * m).max(100) {
        if inner(&r, &r) <= target {
            break;
        }
        let ap = apply(&p);
        let pap = inner(&p, &ap);
        if pap <= 0.0 {
            break;
        }
        let alpha = rz / pap;
        for i in 0..m {
            x[i] = x[i] + p[i].scale(alpha);
            r[i] = r[i] - ap[i].scale(alpha);
        }
        z = r
            .iter()
            .zip(diagonal)
            .map(|(v, d)| v.scale(1.0 / d))
            .collect();
        let next = inner(&r, &z);
        let beta = next / rz;
        rz = next;
        for i in 0..m {
            p[i] = z[i] + p[i].scale(beta);
        }
    }
    x
}

// ---------------------------------------------------------------------------
// Lines of the field.

/// Where a line ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// At a singularity, by its number.
    Singular(usize),
    /// At a corner of the boundary that sends lines out, by its number
    /// among those.
    Corner(usize),
    /// On the boundary, on the side from node `a` to `b`, at `s` of the
    /// way.
    Boundary { a: usize, b: usize, s: f64 },
    /// At a point of the blocks already laid next to the surface, by its
    /// number among those.
    Fixed(usize),
    /// At a corner of the model on the boundary, by its node.
    Node(usize),
}

/// A line of the field: its points, and the triangle each piece of it is
/// in — piece `k` from point `k` to `k + 1` in `triangles[k]`.
#[derive(Clone, Debug)]
struct Line {
    from: End,
    to: End,
    points: Vec<V>,
    triangles: Vec<usize>,
    /// Other triangles a piece is near, `(piece, triangle)`: those of a
    /// piece bent out of the one it was traced in.
    near: Vec<(usize, usize)>,
}

/// A corner of the boundary lines leave from: its node, and their
/// directions.
#[derive(Clone, Debug)]
struct Source {
    node: usize,
    directions: Vec<V>,
}

/// How much of the way across a triangle a line goes in a step.
const STEP: f64 = 0.3;

/// How many rounds of diffusing and making unit the field is given at
/// most, after the linear solve.
const MBO_ROUNDS: usize = 60;

/// How near a line has to come to a singularity, in triangles, to end
/// there.
const CAPTURE: f64 = 1.5;

impl CrossField {
    /// The corners of the boundary lines leave from: wherever the cross
    /// there has an arm into the surface that is not along the boundary.
    fn sources(&self) -> Vec<Source> {
        let p = &self.patch;
        let mut out = Vec::new();
        for (l, ring) in p.loops.iter().enumerate() {
            for k in 0..ring.len() {
                let v = ring[k];
                if !p.corner_of.contains_key(&v) {
                    continue;
                }
                // A corner rounded off that holds one quadrangle sends no
                // line in, though its cross is turned part way round.
                if p.rounded(l, k) && p.quads(l, k) == 1.0 {
                    continue;
                }
                let (a, b) = (
                    ring[(k + ring.len() - 1) % ring.len()],
                    ring[(k + 1) % ring.len()],
                );
                let frame = p.node_frames[v];
                let out_side = frame.of(sub(p.nodes[b], p.nodes[v])).arg();
                let back = frame.of(sub(p.nodes[a], p.nodes[v])).arg();
                // The surface is on the left going round: from the side
                // out, anticlockwise to the side back in.
                let span = (back - out_side).rem_euclid(2.0 * PI);
                // Where the boundary barely turns, it is a point along a
                // side, not a corner: nothing leaves it.
                if (span - PI).abs() < PI / 4.0 {
                    continue;
                }
                let w = self.u[v].sqrt().sqrt();
                let mut directions = Vec::new();
                let mut z = w;
                for _ in 0..4 {
                    let into = (z.arg() - out_side).rem_euclid(2.0 * PI);
                    let margin = PI / 6.0;
                    if into > margin && into < span - margin {
                        directions.push(frame.at(z));
                    }
                    z = z * C::new(0.0, 1.0);
                }
                if !directions.is_empty() {
                    out.push(Source {
                        node: v,
                        directions,
                    });
                }
            }
        }
        out
    }

    /// The arm of the cross at node `v` nearest `towards`.
    fn arm_at_node(&self, v: usize, towards: V) -> V {
        let frame = self.patch.node_frames[v];
        let mut z = self_root(self.u[v]);
        let mut best = (f64::NEG_INFINITY, towards);
        for _ in 0..4 {
            let d = frame.at(z);
            if dot(d, towards) > best.0 {
                best = (dot(d, towards), d);
            }
            z = z * C::new(0.0, 1.0);
        }
        best.1
    }

    /// The triangle a line leaving node `v` in direction `d` starts in.
    fn triangle_leaving(&self, v: usize, d: V) -> Option<usize> {
        let p = &self.patch;
        (0..p.triangles.len())
            .filter(|&t| p.triangles[t].contains(&v))
            .max_by(|&a, &b| {
                let score = |t: usize| {
                    let w = p.weights(t, add(p.nodes[v], mul(d, 0.01 * p.size)));
                    w.iter().copied().fold(f64::INFINITY, f64::min)
                };
                score(a).total_cmp(&score(b))
            })
    }

    /// Follow the field from `start` in triangle `t`, leaving in direction
    /// `d`, until the boundary or a singularity with a direction free to
    /// take it.
    #[allow(clippy::too_many_arguments)]
    fn follow(
        &self,
        from: End,
        start: V,
        mut t: usize,
        mut d: V,
        singular: &[Singularity],
        free: &mut [Vec<bool>],
        sources: &[Source],
        free_sources: &mut [Vec<bool>],
        name: &str,
    ) -> Result<Line, FrameError> {
        let p = &self.patch;
        let h = STEP * p.size;
        let capture = CAPTURE * p.size;
        let mut points = vec![start];
        let mut triangles = Vec::new();
        let mut at = start;
        let mut travelled = 0.0;
        // Out of a singularity straight along the direction it leaves in,
        // a triangle's width: close to it the field turns too fast for a
        // step to follow, and the first step bent the line off its way.
        if matches!(from, End::Singular(_)) {
            if let Some((t2, p2, d2)) = self.straight(t, start, d, p.size) {
                points.push(p2);
                triangles.push(t);
                at = p2;
                t = t2;
                d = d2;
                travelled = p.size;
            }
        }
        let limit = 50 * p.triangles.len() + 1000;
        for _ in 0..limit {
            // Heun: the direction here, the direction a step on, and the
            // mean of the two.
            let d1 = self.direction(t, at, d).unwrap_or(d);
            let ahead = add(at, mul(d1, h));
            let d2 = self.direction(t, ahead, d1).unwrap_or(d1);
            let go = unit(add(d1, d2)).unwrap_or(d1);
            // Kept in the triangle's plane.
            let n = p.frames[t].n;
            let go = unit(sub(go, mul(n, dot(go, n)))).unwrap_or(go);

            // How far before it leaves the triangle.
            let w = p.weights(t, at);
            let dw = {
                let w2 = p.weights(t, add(at, go));
                [w2[0] - w[0], w2[1] - w[1], w2[2] - w[2]]
            };
            let mut exit = f64::INFINITY;
            let mut through = 0;
            for k in 0..3 {
                if dw[k] < -1e-300 {
                    let s = -w[k].max(0.0) / dw[k];
                    if s < exit {
                        exit = s;
                        through = k;
                    }
                }
            }
            let next;
            if exit > h {
                next = add(at, mul(go, h));
                points.push(next);
                triangles.push(t);
                travelled += h;
                at = next;
                d = go;
            } else {
                next = add(at, mul(go, exit.max(0.0)));
                points.push(next);
                triangles.push(t);
                travelled += exit.max(0.0);
                at = next;
                d = go;
                // Out across the side opposite corner `through`: side
                // `through + 1`, from corner `through + 1` to `through + 2`.
                let side = (through + 1) % 3;
                let tri = p.triangles[t];
                let (a, b) = (tri[side], tri[(side + 1) % 3]);
                match p.neighbours[t][side] {
                    None => {
                        let s = (dist(at, p.nodes[a]) / dist(p.nodes[b], p.nodes[a]).max(1e-300))
                            .clamp(0.0, 1.0);
                        // Into a corner that sends lines out, along one of
                        // its free directions: ends there.
                        for (k, src) in sources.iter().enumerate() {
                            if dist(at, p.nodes[src.node]) < capture {
                                let back = mul(d, -1.0);
                                if let Some(j) =
                                    closest_free(&src.directions, back, &free_sources[k])
                                {
                                    free_sources[k][j] = false;
                                    *points.last_mut().expect("a point") = p.nodes[src.node];
                                    return Ok(Line {
                                        from,
                                        to: End::Corner(k),
                                        points,
                                        triangles,
                                        near: Vec::new(),
                                    });
                                }
                            }
                        }
                        return Ok(Line {
                            from,
                            to: End::Boundary { a, b, s },
                            points,
                            triangles,
                            near: Vec::new(),
                        });
                    }
                    Some(u) => {
                        // Turned over the shared side into the next
                        // triangle's plane.
                        let along = unit(sub(p.nodes[b], p.nodes[a])).unwrap_or([1.0, 0.0, 0.0]);
                        let out_t = cross(along, p.frames[t].n);
                        let in_u = cross(along, p.frames[u].n);
                        let d_new = add(mul(along, dot(d, along)), mul(in_u, dot(d, out_t)));
                        d = unit(d_new).unwrap_or(d);
                        t = u;
                    }
                }
            }
            // Into a singularity along one of its free directions.
            for (k, s) in singular.iter().enumerate() {
                if from == End::Singular(k) && travelled < 2.0 * capture {
                    continue;
                }
                if dist(at, s.at) < capture {
                    let back = unit(sub(at, s.at)).unwrap_or(mul(d, -1.0));
                    // The arm it joins: the one it is travelling along, back
                    // towards the singularity, if it is on that arm's side.
                    // A triangle or so out, where it is says less than which
                    // way it goes: a line coming in at an angle to an arm
                    // can be nearer another arm's ray, and taken by it, the
                    // arm it was on left free — and followed back out along
                    // it, beside it, to cross it on the way.
                    let along = closest_free(&s.directions, mul(d, -1.0), &free[k])
                        .filter(|&j| dot(s.directions[j], back) > 0.0);
                    if let Some(j) = along.or_else(|| closest_free(&s.directions, back, &free[k])) {
                        free[k][j] = false;
                        // In straight along the direction it is taken in by.
                        let r = dist(at, s.at).min(p.size);
                        points.push(add(s.at, mul(s.directions[j], 0.5 * r)));
                        triangles.push(s.triangle);
                        points.push(s.at);
                        triangles.push(s.triangle);
                        return Ok(Line {
                            from,
                            to: End::Singular(k),
                            points,
                            triangles,
                            near: Vec::new(),
                        });
                    }
                }
            }
        }
        Err(FrameError::Endless {
            from: name.to_string(),
        })
    }
}

/// One arm of a cross: a fourth root of it.
fn self_root(u: C) -> C {
    u.unit().unwrap_or(C::ONE).sqrt().sqrt()
}

/// The free direction of a point nearest `towards`, if one is within 45°.
fn closest_free(directions: &[V], towards: V, free: &[bool]) -> Option<usize> {
    let towards = unit(towards)?;
    directions
        .iter()
        .enumerate()
        .filter(|(j, _)| free[*j])
        .map(|(j, d)| (j, dot(*d, towards)))
        .filter(|(_, c)| *c > std::f64::consts::FRAC_1_SQRT_2)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(j, _)| j)
}

// ---------------------------------------------------------------------------
// The layout.

/// What a point of the layout is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PointOn {
    /// A corner of the model.
    Corner(i32),
    /// A curve of the model.
    Curve(i32),
    /// The surface.
    Surface,
}

/// What a side of a quadrangle of the layout runs along.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideOn {
    /// The curves of the model, in the order it meets them.
    Curves(Vec<i32>),
    /// The surface.
    Surface,
}

/// A surface cut into quadrangles by its cross field.
#[derive(Clone, Debug)]
pub struct Layout {
    pub surface: i32,
    pub points: Vec<V>,
    pub on: Vec<PointOn>,
    /// Four points each, wound as the surface is.
    pub quads: Vec<[usize; 4]>,
    /// Side `k` of each, from its point `k` to `k + 1`.
    pub sides: Vec<[SideOn; 4]>,
    /// Singularities by valence: of three, of five.
    pub singular: (usize, usize),
    pub lines: usize,
    /// The lines, drawn.
    pub drawn: Vec<Vec<V>>,
    /// For each point, the fixed point it is, if it is one: see
    /// [`Layout::matching`].
    pub fixed: Vec<Option<usize>>,
}

/// A point of the graph the lines and the boundary make.
#[derive(Clone, Debug)]
struct Vertex {
    at: V,
    on: PointOn,
    /// The normal there, for which way round is anticlockwise.
    n: V,
}

/// A piece of line or of boundary between two vertices.
#[derive(Clone, Debug)]
struct Arc {
    from: usize,
    to: usize,
    points: Vec<V>,
    /// The curves it runs along, if it is a piece of the boundary.
    curves: Option<Vec<i32>>,
}

impl Layout {
    pub fn of(geometry: &Geometry, surface: i32) -> Result<Layout, FrameError> {
        Layout::from_field(&CrossField::of(geometry, surface)?)
    }

    pub fn from_field(field: &CrossField) -> Result<Layout, FrameError> {
        Layout::matching(field, &[], &[])
    }

    /// The sides of the quadrangles along the boundary: their two points,
    /// as the quadrangle goes round, and the curves they run along.
    pub fn boundary_sides(&self) -> Vec<(usize, usize, Vec<i32>)> {
        let mut out = Vec::new();
        for (q, sides) in self.quads.iter().zip(&self.sides) {
            for k in 0..4 {
                if let SideOn::Curves(curves) = &sides[k] {
                    out.push((q[k], q[(k + 1) % 4], curves.clone()));
                }
            }
        }
        out
    }

    /// Cut the layout across the row of quadrangles that starts at the side
    /// from point `a` to point `b` on the boundary, at `at` on that side: each
    /// quadrangle of the row in two, at the same share of the way along each
    /// side crossed, as a sheet of blocks is cut. The new points inside are
    /// put on the surface, the one at the far end on its boundary. The
    /// point at `at` and the one at the far end, by their numbers.
    pub fn cut(
        &mut self,
        field: &CrossField,
        a: usize,
        b: usize,
        at: V,
    ) -> Result<(usize, usize), FrameError> {
        let p = &field.patch;
        let refused = |why: &str| FrameError::Unmatched {
            surface: p.surface,
            detail: why.to_string(),
        };
        let holders = |quads: &[[usize; 4]], x: usize, y: usize| -> Vec<(usize, usize)> {
            let mut out = Vec::new();
            for (i, q) in quads.iter().enumerate() {
                for k in 0..4 {
                    let (u, v) = (q[k], q[(k + 1) % 4]);
                    if (u, v) == (x, y) || (u, v) == (y, x) {
                        out.push((i, k));
                    }
                }
            }
            out
        };
        let (mut quad, mut side) = match holders(&self.quads, a, b)[..] {
            [only] => only,
            _ => return Err(refused("the side to cut from is not on the boundary")),
        };
        let push = |layout: &mut Layout, at: V, on: PointOn| -> usize {
            layout.points.push(at);
            layout.on.push(on);
            layout.fixed.push(None);
            layout.points.len() - 1
        };
        let on_boundary = |x: V| -> (V, PointOn) {
            let (q, curve) = p.closest_on_boundary(x);
            (q, curve.map_or(PointOn::Surface, PointOn::Curve))
        };
        let start = push(self, at, on_boundary(at).1);
        let mut entry = start;
        let mut done: HashSet<usize> = HashSet::new();
        let mut drawn = vec![at];
        loop {
            if !done.insert(quad) {
                return Err(refused("the row of quadrangles to cut crosses itself"));
            }
            let q = self.quads[quad];
            let sides = self.sides[quad].clone();
            // From here on, the quadrangle as A B C D, entered on A B.
            let r = |k: usize| q[(side + k) % 4];
            let s = |k: usize| sides[(side + k) % 4].clone();
            let (pa, pb, pc, pd) = (r(0), r(1), r(2), r(3));
            let share = {
                let (u, v) = (
                    dist(self.points[entry], self.points[pa]),
                    dist(self.points[entry], self.points[pb]),
                );
                u / (u + v).max(1e-300)
            };
            let across = add(
                self.points[pc],
                mul(sub(self.points[pd], self.points[pc]), 1.0 - share),
            );
            let next = holders(&self.quads, pc, pd)
                .into_iter()
                .find(|&(i, _)| i != quad);
            let exit = match next {
                Some(_) => push(self, p.closest(across), PointOn::Surface),
                None => {
                    let (x, on) = on_boundary(across);
                    push(self, x, on)
                }
            };
            drawn.push(self.points[exit]);
            self.quads[quad] = [pa, entry, exit, pd];
            self.sides[quad] = [s(0), SideOn::Surface, s(2), s(3)];
            self.quads.push([entry, pb, pc, exit]);
            self.sides.push([s(0), s(1), s(2), SideOn::Surface]);
            match next {
                None => {
                    self.drawn.push(drawn);
                    return Ok((start, exit));
                }
                Some((i, k)) => {
                    // Its side from D to C, as it goes round: entered there.
                    if self.quads[i][k] != pd {
                        return Err(refused("the row of quadrangles to cut is not wound alike"));
                    }
                    quad = i;
                    side = k;
                    entry = exit;
                }
            }
        }
    }

    /// As [`Layout::from_field`], to match the blocks already laid next to
    /// the surface: `fixed` are their points on its boundary, `joined` the
    /// pairs of those a side of theirs runs between, with the curves it
    /// runs along — which tell the way round. Each fixed point is a
    /// corner of a quadrangle, and between two joined ones the boundary is
    /// the side of one quadrangle with nothing else on it: a line of the
    /// field coming to the boundary there is bent to the nearer of the
    /// two, and one coming near a fixed point anywhere else, to it. A
    /// fixed point no line comes to sends one in, along the field.
    pub fn matching(
        field: &CrossField,
        fixed: &[V],
        joined: &[(usize, usize, Vec<i32>)],
    ) -> Result<Layout, FrameError> {
        let p = &field.patch;
        let singular = field.singularities();
        let pins = Pins::of(p, fixed, joined);
        // A corner between two joined points sends nothing out: the side
        // there is one already.
        let sources: Vec<Source> = field
            .sources()
            .into_iter()
            .filter(|s| !pins.holds(s.node))
            .collect();
        // Where on the boundary each side is: its loop, and its place
        // along it.
        let mut place_of: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        for (l, ring) in p.loops.iter().enumerate() {
            for k in 0..ring.len() {
                place_of.insert((ring[k], ring[(k + 1) % ring.len()]), (l, k));
            }
        }
        // A line ending on the boundary near a fixed point, or between two
        // joined ones, is taken to it.
        let snapped: std::cell::RefCell<HashSet<usize>> = Default::default();
        let settle = |line: &mut Line| {
            if let End::Boundary { a, b, s } = line.to {
                let Some(&(l, k)) = place_of.get(&(a, b)) else {
                    return;
                };
                let x = *line.points.last().expect("a point");
                if let Some(f) = pins.snap(l, k, s, x, &mut snapped.borrow_mut()) {
                    if line.from == End::Fixed(f) {
                        return;
                    }
                    let moved = bend(&mut line.points, sub(pins.at[f], x), 2.0 * p.size);
                    p.refile(line, moved);
                    line.to = End::Fixed(f);
                    return;
                }
                // Or near a corner another surface's boundary comes to, and
                // this one's runs on straight through: to it, rather than
                // beside it. Where the boundary turns, the corner is one of
                // the region's already.
                let junction = p.loops[l]
                    .iter()
                    .enumerate()
                    .filter(|&(j, v)| {
                        p.junctions.contains(v) && line.from != End::Node(*v) && !p.turns(l, j)
                    })
                    .map(|(_, &v)| (dist(x, p.nodes[v]), v))
                    .filter(|(d, _)| *d < p.size)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, v)) = junction {
                    let moved = bend(&mut line.points, sub(p.nodes[v], x), 2.0 * p.size);
                    p.refile(line, moved);
                    line.to = End::Node(v);
                }
            }
        };
        let mut free: Vec<Vec<bool>> = singular
            .iter()
            .map(|s| vec![true; s.directions.len()])
            .collect();
        let mut free_sources: Vec<Vec<bool>> = sources
            .iter()
            .map(|s| vec![true; s.directions.len()])
            .collect();

        // Every line: from each free direction of each singularity, then
        // of each corner.
        let mut lines: Vec<Line> = Vec::new();
        for k in 0..singular.len() {
            for j in 0..singular[k].directions.len() {
                if !free[k][j] {
                    continue;
                }
                free[k][j] = false;
                let s = &singular[k];
                let mut line = field.follow(
                    End::Singular(k),
                    s.at,
                    s.triangle,
                    s.directions[j],
                    &singular,
                    &mut free,
                    &sources,
                    &mut free_sources,
                    &format!("the singularity in triangle {}", s.triangle),
                )?;
                settle(&mut line);
                lines.push(line);
            }
        }
        for k in 0..sources.len() {
            for j in 0..sources[k].directions.len() {
                if !free_sources[k][j] {
                    continue;
                }
                free_sources[k][j] = false;
                let v = sources[k].node;
                let d = sources[k].directions[j];
                let Some(t) = field.triangle_leaving(v, d) else {
                    continue;
                };
                let mut line = field.follow(
                    End::Corner(k),
                    p.nodes[v],
                    t,
                    d,
                    &singular,
                    &mut free,
                    &sources,
                    &mut free_sources,
                    &format!("corner {}", p.corner_of.get(&v).copied().unwrap_or(0)),
                )?;
                settle(&mut line);
                lines.push(line);
            }
        }

        // A fixed point no line has come to, and a corner of the model
        // another surface's boundary meets this one's at, sends a line in
        // unless the boundary turns there: the side of the blocks next
        // door ends there, and so must one of a quadrangle here.
        let mut targets: Vec<(End, usize, usize, f64, V)> = Vec::new();
        for f in 0..fixed.len() {
            if let Some((l, k, s)) = pins.place[f] {
                targets.push((End::Fixed(f), l, k, s, pins.at[f]));
            }
        }
        for (l, ring) in p.loops.iter().enumerate() {
            for (k, &v) in ring.iter().enumerate() {
                if p.junctions.contains(&v) {
                    targets.push((End::Node(v), l, k, 0.0, p.nodes[v]));
                }
            }
        }
        for (from, l, k, s, start) in targets {
            let ring = &p.loops[l];
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            // The node it is on, if it is on one.
            let node_of = |e: End| -> Option<usize> {
                match e {
                    End::Corner(c) => Some(sources[c].node),
                    End::Node(v) => Some(v),
                    End::Fixed(g) => pins.place[g]
                        .filter(|pl| pl.2 == 0.0)
                        .map(|pl| p.loops[pl.0][pl.1]),
                    _ => None,
                }
            };
            let reached = lines.iter().any(|line| {
                [line.from, line.to]
                    .iter()
                    .any(|&e| e == from || (s == 0.0 && node_of(e) == Some(a)))
            });
            if reached || (s == 0.0 && p.turns(l, k)) || (s == 0.0 && pins.holds(a)) {
                continue;
            }
            let frame = p.node_frames[a];
            let ahead = unit(sub(p.nodes[b], p.nodes[a])).unwrap_or(frame.e);
            let inward = cross(frame.n, ahead);
            let (t, d) = if s == 0.0 {
                let d = field.arm_at_node(a, inward);
                let Some(t) = field.triangle_leaving(a, d) else {
                    continue;
                };
                (t, d)
            } else {
                let Some(t) = p.triangle_on(a, b) else {
                    continue;
                };
                let Some(d) = field.direction(t, start, inward) else {
                    continue;
                };
                (t, d)
            };
            let mut line = field.follow(
                from,
                start,
                t,
                d,
                &singular,
                &mut free,
                &sources,
                &mut free_sources,
                &match from {
                    End::Fixed(_) => format!("a point of the blocks next to surface {}", p.surface),
                    _ => format!("corner {}", p.corner_of.get(&a).copied().unwrap_or(0)),
                },
            )?;
            settle(&mut line);
            lines.push(line);
        }

        // A loop of the boundary no line reaches and no corner of which
        // sends one out — the two rims of a cylinder, a hole no
        // singularity looks at — is cut into nothing, and what it bounds
        // is a ring, not a quadrangle. As GMDS adds points of its own
        // there, lines are sent in from it, square to it, from four nodes
        // a quarter of the way round from each other. One lines reach at
        // only one or two points, and that does not turn, is cut into one
        // side from a point back to itself, or two between the same two
        // points — the halves of a ring, faces on the same four corners:
        // a line is sent in from the middle of its longest stretch
        // between them until three points cut it. Twice over: lines sent
        // in from one loop may come to another.
        for _ in 0..2 {
            for (l, ring) in p.loops.iter().enumerate() {
                if !pins.order[l].is_empty() {
                    continue;
                }
                let n = ring.len();
                let on_ring: HashMap<usize, usize> =
                    ring.iter().enumerate().map(|(k, &v)| (v, k)).collect();
                // A corner the boundary really turns at cuts it already.
                let turns = (0..n).any(|k| p.turns(l, k));
                if turns || sources.iter().any(|s| on_ring.contains_key(&s.node)) {
                    continue;
                }
                let mut along = vec![0.0; n + 1];
                for k in 0..n {
                    along[k + 1] = along[k] + dist(p.nodes[ring[k]], p.nodes[ring[(k + 1) % n]]);
                }
                let round = along[n];
                // Where along it lines end.
                let mut ends: Vec<f64> = Vec::new();
                for line in &lines {
                    for end in [line.from, line.to] {
                        let at = match end {
                            End::Boundary { a, s, .. } => on_ring
                                .get(&a)
                                .map(|&k| along[k] + s * (along[k + 1] - along[k])),
                            End::Corner(c) => on_ring.get(&sources[c].node).map(|&k| along[k]),
                            End::Node(v) => on_ring.get(&v).map(|&k| along[k]),
                            End::Singular(_) | End::Fixed(_) => None,
                        };
                        if let Some(x) = at {
                            if ends.iter().all(|e| (e - x).abs() > 1e-6 * round) {
                                ends.push(x);
                            }
                        }
                    }
                }
                if ends.len() >= 3 {
                    continue;
                }
                let plain: Vec<usize> = (0..n)
                    .filter(|&k| !p.corner_of.contains_key(&ring[k]))
                    .collect();
                if plain.len() < 4 {
                    continue;
                }
                let off = |k: usize, aim: f64| {
                    let d = (along[k] - aim).rem_euclid(round);
                    d.min(round - d)
                };
                let mut starts: Vec<usize> = Vec::new();
                if ends.is_empty() {
                    // A quarter of the way round from each other, by
                    // length: two lines would cut a ring into halves whose
                    // four corners lie on one line, and a face on them is
                    // flat.
                    let first = plain[0];
                    for quarter in 0..4 {
                        let aim = along[first] + 0.25 * quarter as f64 * round;
                        if let Some(k) = plain
                            .iter()
                            .copied()
                            .filter(|k| !starts.contains(k))
                            .min_by(|&a, &b| off(a, aim).total_cmp(&off(b, aim)))
                        {
                            starts.push(k);
                        }
                    }
                } else {
                    let mut cut = ends.clone();
                    while cut.len() < 3 {
                        cut.sort_by(f64::total_cmp);
                        // The longest stretch between two cuts, round.
                        let (mut best, mut aim) = (f64::NEG_INFINITY, 0.0);
                        for i in 0..cut.len() {
                            let (x, y) = (cut[i], cut[(i + 1) % cut.len()]);
                            let gap = (y - x).rem_euclid(round);
                            let gap = if gap == 0.0 { round } else { gap };
                            if gap > best {
                                best = gap;
                                aim = (x + 0.5 * gap).rem_euclid(round);
                            }
                        }
                        let Some(k) = plain
                            .iter()
                            .copied()
                            .filter(|k| !starts.contains(k))
                            .min_by(|&a, &b| off(a, aim).total_cmp(&off(b, aim)))
                        else {
                            break;
                        };
                        starts.push(k);
                        cut.push(along[k]);
                    }
                }
                for k in starts {
                    let w = ring[k];
                    let next = ring[(k + 1) % n];
                    let frame = p.node_frames[w];
                    let ahead = unit(sub(p.nodes[next], p.nodes[w])).unwrap_or(frame.e);
                    let d = field.arm_at_node(w, cross(frame.n, ahead));
                    let Some(t) = field.triangle_leaving(w, d) else {
                        continue;
                    };
                    let mut line = field.follow(
                        End::Boundary {
                            a: w,
                            b: next,
                            s: 0.0,
                        },
                        p.nodes[w],
                        t,
                        d,
                        &singular,
                        &mut free,
                        &sources,
                        &mut free_sources,
                        &format!(
                            "a point of the boundary of surface {} no line reached",
                            p.surface
                        ),
                    )?;
                    settle(&mut line);
                    lines.push(line);
                }
            }
        }

        // The vertices: singularities, corners, ends on the boundary, and
        // crossings.
        let mut vertices: Vec<Vertex> = Vec::new();
        let singular_vertex: Vec<usize> = singular
            .iter()
            .map(|s| {
                vertices.push(Vertex {
                    at: s.at,
                    on: PointOn::Surface,
                    n: p.frames[s.triangle].n,
                });
                vertices.len() - 1
            })
            .collect();
        let mut corner_vertex: HashMap<usize, usize> = HashMap::new();
        // Those the boundary turns at, as the field takes it: the same test
        // that decides whether lines leave a corner.
        let mut turning: HashSet<usize> = HashSet::new();
        for (l, ring) in p.loops.iter().enumerate() {
            for (k, &v) in ring.iter().enumerate() {
                if let Some(&tag) = p.corner_of.get(&v) {
                    vertices.push(Vertex {
                        at: p.nodes[v],
                        on: PointOn::Corner(tag),
                        n: p.node_frames[v].n,
                    });
                    corner_vertex.insert(v, vertices.len() - 1);
                    if p.turns(l, k) {
                        turning.insert(vertices.len() - 1);
                    }
                }
            }
        }
        // Stops on each loop: (side, share, vertex).
        let mut stops: Vec<Vec<(usize, f64, usize)>> = vec![Vec::new(); p.loops.len()];
        for (l, ring) in p.loops.iter().enumerate() {
            for (k, v) in ring.iter().enumerate() {
                if let Some(&x) = corner_vertex.get(v) {
                    stops[l].push((k, 0.0, x));
                }
            }
        }
        // And the fixed points: a corner's vertex, if one is on a corner.
        let mut pin_vertex: Vec<Option<usize>> = vec![None; fixed.len()];
        for (f, vertex) in pin_vertex.iter_mut().enumerate() {
            let Some((l, k, s)) = pins.place[f] else {
                continue;
            };
            let ring = &p.loops[l];
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            if s == 0.0 {
                if let Some(&x) = corner_vertex.get(&a) {
                    *vertex = Some(x);
                    continue;
                }
            }
            vertices.push(Vertex {
                at: pins.at[f],
                on: p
                    .curve_of
                    .get(&(a, b))
                    .copied()
                    .map_or(PointOn::Surface, PointOn::Curve),
                n: p.node_frames[a].n,
            });
            stops[l].push((k, s, vertices.len() - 1));
            *vertex = Some(vertices.len() - 1);
        }
        let end_vertex = |end: End,
                          vertices: &mut Vec<Vertex>,
                          stops: &mut Vec<Vec<(usize, f64, usize)>>,
                          at: V|
         -> usize {
            match end {
                End::Singular(k) => singular_vertex[k],
                End::Corner(k) => corner_vertex[&sources[k].node],
                End::Fixed(f) => pin_vertex[f].expect("a fixed point placed"),
                End::Node(v) => corner_vertex[&v],
                End::Boundary { a, b, s } => {
                    let (l, k) = place_of[&(a, b)];
                    let curve = p.curve_of.get(&(a, b)).copied();
                    vertices.push(Vertex {
                        at,
                        on: curve.map_or(PointOn::Surface, PointOn::Curve),
                        n: p.node_frames[a].n,
                    });
                    stops[l].push((k, s, vertices.len() - 1));
                    vertices.len() - 1
                }
            }
        };
        let mut line_ends: Vec<(usize, usize)> = Vec::with_capacity(lines.len());
        for line in &lines {
            let a = end_vertex(line.from, &mut vertices, &mut stops, line.points[0]);
            let b = end_vertex(
                line.to,
                &mut vertices,
                &mut stops,
                *line.points.last().expect("a point"),
            );
            line_ends.push((a, b));
        }

        // Crossings: two pieces in the same triangle that cross, away from
        // their ends.
        let mut by_triangle: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (l, line) in lines.iter().enumerate() {
            for (k, &t) in line.triangles.iter().enumerate() {
                by_triangle.entry(t).or_default().push((l, k));
            }
            for &(k, t) in &line.near {
                by_triangle.entry(t).or_default().push((l, k));
            }
        }
        let mut crossed: HashSet<(usize, usize, usize, usize)> = HashSet::new();
        // For each line, where along it the crossings are: (piece, share,
        // vertex).
        let mut cuts: Vec<Vec<(usize, f64, usize)>> = vec![Vec::new(); lines.len()];
        let near = 1e-6 * p.size;
        for (&t, pieces) in &by_triangle {
            let frame = p.frames[t];
            for i in 0..pieces.len() {
                for j in i + 1..pieces.len() {
                    let ((l1, k1), (l2, k2)) = (pieces[i], pieces[j]);
                    if l1 == l2 || crossed.contains(&(l1, k1, l2, k2)) {
                        continue;
                    }
                    let (a, b) = (lines[l1].points[k1], lines[l1].points[k1 + 1]);
                    let (c, d) = (lines[l2].points[k2], lines[l2].points[k2 + 1]);
                    let Some((s, r)) = crossing(&frame, a, b, c, d) else {
                        continue;
                    };
                    let x = add(a, mul(sub(b, a), s));
                    // Not where two lines meet at an end they share.
                    let ends = [
                        lines[l1].points[0],
                        *lines[l1].points.last().unwrap(),
                        lines[l2].points[0],
                        *lines[l2].points.last().unwrap(),
                    ];
                    if ends
                        .iter()
                        .any(|e| dist(*e, x) < 10.0 * near.max(1e-3 * p.size))
                    {
                        continue;
                    }
                    vertices.push(Vertex {
                        at: x,
                        on: PointOn::Surface,
                        n: frame.n,
                    });
                    let v = vertices.len() - 1;
                    crossed.insert((l1, k1, l2, k2));
                    crossed.insert((l2, k2, l1, k1));
                    cuts[l1].push((k1, s, v));
                    cuts[l2].push((k2, r, v));
                }
            }
        }

        // The arcs: each line cut at its crossings, and each loop of the
        // boundary cut at its stops.
        let mut arcs: Vec<Arc> = Vec::new();
        for (l, line) in lines.iter().enumerate() {
            let mut c = cuts[l].clone();
            c.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).expect("finite"));
            let (first, last) = line_ends[l];
            let mut from = first;
            let mut points = vec![line.points[0]];
            let mut next_cut = 0;
            for k in 0..line.points.len() - 1 {
                while next_cut < c.len() && c[next_cut].0 == k {
                    let (_, s, v) = c[next_cut];
                    let x = add(
                        line.points[k],
                        mul(sub(line.points[k + 1], line.points[k]), s),
                    );
                    points.push(x);
                    arcs.push(Arc {
                        from,
                        to: v,
                        points: std::mem::take(&mut points),
                        curves: None,
                    });
                    points.push(x);
                    from = v;
                    next_cut += 1;
                }
                points.push(line.points[k + 1]);
            }
            arcs.push(Arc {
                from,
                to: last,
                points,
                curves: None,
            });
        }
        for (l, ring) in p.loops.iter().enumerate() {
            let mut s = stops[l].clone();
            if s.is_empty() {
                return Err(FrameError::BareLoop(p.surface));
            }
            s.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).expect("finite"));
            let n = ring.len();
            for i in 0..s.len() {
                let (k0, s0, v0) = s[i];
                let (k1, s1, v1) = s[(i + 1) % s.len()];
                let mut points = vec![vertices[v0].at];
                let mut curves: Vec<i32> = Vec::new();
                let note = |a: usize, b: usize, curves: &mut Vec<i32>| {
                    if let Some(&c) = p.curve_of.get(&(a, b)) {
                        if !curves.contains(&c) {
                            curves.push(c);
                        }
                    }
                };
                // From side k0 at s0 round to side k1 at s1.
                let same = k0 == k1 && s1 > s0 && s.len() > 1;
                if same {
                    note(ring[k0], ring[(k0 + 1) % n], &mut curves);
                } else {
                    let mut k = k0;
                    loop {
                        note(ring[k], ring[(k + 1) % n], &mut curves);
                        k = (k + 1) % n;
                        if s1 == 0.0 && k == k1 {
                            break;
                        }
                        points.push(p.nodes[ring[k]]);
                        if k == k1 {
                            note(ring[k], ring[(k + 1) % n], &mut curves);
                            break;
                        }
                    }
                }
                points.push(vertices[v1].at);
                arcs.push(Arc {
                    from: v0,
                    to: v1,
                    points,
                    curves: Some(curves),
                });
            }
        }

        let (mut layout, keep) = Layout::walk(p, &vertices, &arcs, &turning)?;

        // Every fixed point a corner, and nothing else between two joined.
        let mut unmatched = 0;
        for (f, v) in pin_vertex.iter().enumerate() {
            if let Some(v) = v {
                match keep.get(v) {
                    Some(&k) => layout.fixed[k] = Some(f),
                    None => unmatched += 1,
                }
            }
        }
        let mut between = 0;
        for (l, list) in stops.iter().enumerate() {
            for &(k, s, v) in list {
                if keep.contains_key(&v)
                    && !pin_vertex.contains(&Some(v))
                    && pins.blocked(l, k, s).is_some()
                {
                    between += 1;
                }
            }
        }
        if unmatched + between > 0 {
            let mut detail = Vec::new();
            if unmatched > 0 {
                detail.push(format!(
                    "{unmatched} of their point{} on its boundary not at the corner of a quadrangle",
                    if unmatched == 1 { "" } else { "s" }
                ));
            }
            if between > 0 {
                detail.push(format!(
                    "{between} corner{} of quadrangles along a side of theirs",
                    if between == 1 { "" } else { "s" }
                ));
            }
            return Err(FrameError::Unmatched {
                surface: p.surface,
                detail: detail.join(", "),
            });
        }
        let threes = singular.iter().filter(|s| s.valence == 3).count();
        Ok(Layout {
            singular: (threes, singular.len() - threes),
            lines: lines.len(),
            drawn: lines.iter().map(|l| l.points.clone()).collect(),
            ..layout
        })
    }

    /// The regions the arcs cut the surface into, each walked keeping it
    /// on the left; those that have four corners are the quadrangles.
    /// With the layout, the point each vertex kept became. `turning`: the
    /// vertices on corners the boundary turns at, to the field.
    fn walk(
        p: &Patch,
        vertices: &[Vertex],
        arcs: &[Arc],
        turning: &HashSet<usize>,
    ) -> Result<(Layout, BTreeMap<usize, usize>), FrameError> {
        // Half-arcs: 2k along arc k, 2k + 1 back.
        let leaving_dir = |h: usize| -> V {
            let a = &arcs[h / 2];
            let (start, pts): (V, Vec<V>) = if h.is_multiple_of(2) {
                (a.points[0], a.points.clone())
            } else {
                (
                    *a.points.last().unwrap(),
                    a.points.iter().rev().copied().collect(),
                )
            };
            // The first point far enough off to give a direction.
            let reach = 0.05 * p.size;
            let far = pts
                .iter()
                .find(|q| dist(**q, start) > reach)
                .or(pts.last())
                .copied()
                .unwrap_or(start);
            sub(far, start)
        };
        let from_of = |h: usize| {
            if h.is_multiple_of(2) {
                arcs[h / 2].from
            } else {
                arcs[h / 2].to
            }
        };
        let angle_at = |v: usize, d: V| -> f64 {
            let frame = Frame::new(vertices[v].n, any_square_to(vertices[v].n));
            frame.of(d).arg()
        };
        let mut around: Vec<Vec<(f64, usize)>> = vec![Vec::new(); vertices.len()];
        for h in 0..2 * arcs.len() {
            let v = from_of(h);
            around[v].push((angle_at(v, leaving_dir(h)), h));
        }
        for list in &mut around {
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }
        let position: HashMap<usize, (usize, usize)> = around
            .iter()
            .enumerate()
            .flat_map(|(v, list)| list.iter().enumerate().map(move |(i, &(_, h))| (h, (v, i))))
            .collect();
        // After arriving along h, leave along the half-arc just before h's
        // twin, going anticlockwise round the vertex.
        let next = |h: usize| -> usize {
            let twin = h ^ 1;
            let (v, i) = position[&twin];
            let list = &around[v];
            list[(i + list.len() - 1) % list.len()].1
        };

        let mut used = vec![false; 2 * arcs.len()];
        let mut quads = Vec::new();
        let mut sides = Vec::new();
        let mut bad = Vec::new();
        let mut regions = 0;
        let mut flat: HashSet<usize> = HashSet::new();
        // The arcs each side between two corners runs along, by its ends.
        let mut between: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        let mut twice = 0;
        for start in 0..2 * arcs.len() {
            if used[start] {
                continue;
            }
            let mut cycle = Vec::new();
            let mut h = start;
            while !used[h] {
                used[h] = true;
                cycle.push(h);
                h = next(h);
                if cycle.len() > 2 * arcs.len() {
                    break;
                }
            }
            // The outside: a piece of the boundary walked backwards.
            if cycle
                .iter()
                .any(|&h| h % 2 == 1 && arcs[h / 2].curves.is_some())
            {
                continue;
            }
            regions += 1;
            // Its corners: where it turns by less than 150°.
            let mut corners = Vec::new();
            for i in 0..cycle.len() {
                let (into, out) = (cycle[(i + cycle.len() - 1) % cycle.len()], cycle[i]);
                let v = from_of(out);
                let a_out = angle_at(v, leaving_dir(out));
                let a_back = angle_at(v, leaving_dir(into ^ 1));
                let inside = (a_back - a_out).rem_euclid(2.0 * PI);
                // Between two pieces of the boundary, a corner if the field
                // turned there, and only then. By angle alone a corner of
                // 141° was one here and flat to the field, which sent no
                // line from it: a region with a corner too many.
                let along_boundary =
                    arcs[into / 2].curves.is_some() && arcs[out / 2].curves.is_some();
                let corner = if along_boundary {
                    turning.contains(&v) && inside < PI
                } else {
                    inside < 5.0 * PI / 6.0
                };
                if corner {
                    corners.push(i);
                }
            }
            if corners.len() != 4 {
                bad.push(format!("{} corners", corners.len()));
                continue;
            }
            let quad = [0, 1, 2, 3].map(|k| from_of(cycle[corners[k]]));
            let side = [0, 1, 2, 3].map(|k| {
                let (i0, i1) = (corners[k], corners[(k + 1) % 4]);
                let mut curves: Vec<i32> = Vec::new();
                let mut boundary = true;
                let mut i = i0;
                while i != i1 {
                    match &arcs[cycle[i] / 2].curves {
                        Some(cs) => {
                            for c in cs {
                                if !curves.contains(c) {
                                    curves.push(*c);
                                }
                            }
                        }
                        None => boundary = false,
                    }
                    i = (i + 1) % cycle.len();
                }
                if boundary && !curves.is_empty() {
                    SideOn::Curves(curves)
                } else {
                    SideOn::Surface
                }
            });
            for k in 0..4 {
                let (i0, i1) = (corners[k], corners[(k + 1) % 4]);
                let mut run: Vec<usize> = Vec::new();
                let mut i = i0;
                while i != i1 {
                    run.push(cycle[i] / 2);
                    i = (i + 1) % cycle.len();
                }
                run.sort_unstable();
                let (a, b) = (quad[k], quad[(k + 1) % 4]);
                match between.get(&(a.min(b), a.max(b))) {
                    Some(other) if *other != run => twice += 1,
                    Some(_) => {}
                    None => {
                        between.insert((a.min(b), a.max(b)), run);
                    }
                }
            }
            quads.push(quad);
            sides.push(side);
            for (i, &h) in cycle.iter().enumerate() {
                if !corners.contains(&i) {
                    flat.insert(from_of(h));
                }
            }
        }
        // A point along the side of one quadrangle and at the corner of
        // another: a T, which faces sharing whole sides cannot make.
        let cornered: HashSet<usize> = quads.iter().flatten().copied().collect();
        let tees = flat.intersection(&cornered).count();
        if tees > 0 {
            bad.push(format!(
                "{tees} point{} at the corner of one and along the side of another",
                if tees == 1 { "" } else { "s" }
            ));
        }
        // Two sides between the same two points, apart: a ring cut across
        // at two places only, whose halves are faces on the same four.
        if twice > 0 {
            bad.push(format!(
                "{twice} pair{} of points two different sides run between",
                if twice == 1 { "" } else { "s" }
            ));
        }
        if !bad.is_empty() {
            bad.sort();
            bad.dedup();
            return Err(FrameError::NotQuadrangles {
                surface: p.surface,
                patches: regions,
                bad: (regions - quads.len()).max(usize::from(tees + twice > 0)),
                detail: bad.join(", "),
            });
        }

        // Only the points that are corners of a quadrangle become nodes.
        let mut keep: BTreeMap<usize, usize> = BTreeMap::new();
        for q in &quads {
            for &v in q {
                let n = keep.len();
                keep.entry(v).or_insert(n);
            }
        }
        let mut points = vec![[0.0; 3]; keep.len()];
        let mut on = vec![PointOn::Surface; keep.len()];
        for (&v, &k) in &keep {
            points[k] = vertices[v].at;
            on[k] = vertices[v].on.clone();
        }
        let quads = quads.into_iter().map(|q| q.map(|v| keep[&v])).collect();
        let n = points.len();
        Ok((
            Layout {
                surface: p.surface,
                points,
                on,
                quads,
                sides,
                singular: (0, 0),
                lines: 0,
                drawn: Vec::new(),
                fixed: vec![None; n],
            },
            keep,
        ))
    }
}

/// The points of blocks already laid next to a surface, placed on its
/// boundary.
struct Pins {
    /// Each one's place: its loop, the side along it, and how far along
    /// that side; none if it is not on the boundary.
    place: Vec<Option<(usize, usize, f64)>>,
    /// On each loop, those on it, in order round it.
    order: Vec<Vec<usize>>,
    /// On each loop, whether a side of the blocks runs from each of those
    /// on it to the next.
    sided: Vec<Vec<bool>>,
    /// Each node of the boundary's place: its loop, and where along it.
    node_place: HashMap<usize, (usize, usize)>,
    at: Vec<V>,
    size: f64,
}

impl Pins {
    fn of(p: &Patch, fixed: &[V], joined: &[(usize, usize, Vec<i32>)]) -> Pins {
        let near = 0.25 * p.size;
        let mut place = Vec::with_capacity(fixed.len());
        for &x in fixed {
            let mut best: Option<(f64, usize, usize, f64)> = None;
            for (l, ring) in p.loops.iter().enumerate() {
                let n = ring.len();
                for k in 0..n {
                    let (a, b) = (p.nodes[ring[k]], p.nodes[ring[(k + 1) % n]]);
                    let ab = sub(b, a);
                    let s = (dot(sub(x, a), ab) / dot(ab, ab).max(1e-300)).clamp(0.0, 1.0);
                    let d = dist(x, add(a, mul(ab, s)));
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, l, k, s));
                    }
                }
            }
            place.push(best.filter(|b| b.0 < near).map(|(_, l, k, s)| {
                // On a node of the boundary: at the start of the side
                // leaving it.
                let ring = &p.loops[l];
                let n = ring.len();
                let side = dist(p.nodes[ring[k]], p.nodes[ring[(k + 1) % n]]);
                if s * side < 1e-3 * p.size {
                    (l, k, 0.0)
                } else if (1.0 - s) * side < 1e-3 * p.size {
                    (l, (k + 1) % n, 0.0)
                } else {
                    (l, k, s)
                }
            }));
        }
        let mut order = vec![Vec::new(); p.loops.len()];
        for (f, at) in place.iter().enumerate() {
            if let Some((l, _, _)) = at {
                order[*l].push(f);
            }
        }
        for o in &mut order {
            o.sort_by(|&a, &b| {
                let (pa, pb) = (place[a].expect("placed"), place[b].expect("placed"));
                (pa.1, pa.2).partial_cmp(&(pb.1, pb.2)).expect("finite")
            });
        }
        // A stretch of a loop between two of them is a side of the blocks
        // if one joins the two and runs along every curve the stretch does.
        let mut sided = Vec::with_capacity(order.len());
        for (l, o) in order.iter().enumerate() {
            let ring = &p.loops[l];
            let n = ring.len();
            let mut flags = Vec::with_capacity(o.len());
            for i in 0..o.len() {
                let (a, b) = (o[i], o[(i + 1) % o.len()]);
                let ((_, ka, sa), (_, kb, sb)) =
                    (place[a].expect("placed"), place[b].expect("placed"));
                let side = |k: usize| p.curve_of.get(&(ring[k], ring[(k + 1) % n])).copied();
                let mut curves: HashSet<Option<i32>> = HashSet::new();
                if ka == kb && sb > sa {
                    curves.insert(side(ka));
                } else {
                    let mut k = ka;
                    loop {
                        curves.insert(side(k));
                        k = (k + 1) % n;
                        if k == kb {
                            if sb > 0.0 {
                                curves.insert(side(kb));
                            }
                            break;
                        }
                    }
                }
                let along =
                    |cs: &Vec<i32>| curves.iter().all(|c| c.is_some_and(|c| cs.contains(&c)));
                // How far the middle of the stretch is from the middle of
                // the side straight across it.
                let mut path = vec![fixed[a]];
                let mut k = (ka + 1) % n;
                if !(ka == kb && sb > sa) {
                    loop {
                        if k == kb && sb == 0.0 {
                            break;
                        }
                        path.push(p.nodes[ring[k]]);
                        if k == kb {
                            break;
                        }
                        k = (k + 1) % n;
                    }
                }
                path.push(fixed[b]);
                let gap = dist(half_way(&path), mul(add(fixed[a], fixed[b]), 0.5));
                flags.push(
                    joined
                        .iter()
                        .enumerate()
                        .filter(|(_, (x, y, cs))| {
                            o.len() > 1 && ((*x, *y) == (a, b) || (*x, *y) == (b, a)) && along(cs)
                        })
                        .map(|(e, _)| (e, gap))
                        .collect::<Vec<_>>(),
                );
            }
            // A side of the blocks runs one way round between its ends:
            // where both ways would do, as between the only two on a loop,
            // the way nearer it.
            let mut best: HashMap<usize, (usize, f64)> = HashMap::new();
            for (i, list) in flags.iter().enumerate() {
                for &(e, gap) in list {
                    let entry = best.entry(e).or_insert((i, gap));
                    if gap < entry.1 {
                        *entry = (i, gap);
                    }
                }
            }
            let mut marks = vec![false; flags.len()];
            for (i, _) in best.values() {
                marks[*i] = true;
            }
            sided.push(marks);
        }
        let node_place = p
            .loops
            .iter()
            .enumerate()
            .flat_map(|(l, ring)| ring.iter().enumerate().map(move |(k, &v)| (v, (l, k))))
            .collect();
        Pins {
            place,
            order,
            sided,
            node_place,
            at: fixed.to_vec(),
            size: p.size,
        }
    }

    /// The two fixed points place `(k, s)` of loop `l` is strictly
    /// between, if a side of the blocks runs between them.
    fn blocked(&self, l: usize, k: usize, s: f64) -> Option<(usize, usize)> {
        let o = &self.order[l];
        if o.len() < 2 {
            return None;
        }
        let key = |f: usize| {
            let at = self.place[f].expect("placed");
            (at.1, at.2)
        };
        let i = o
            .iter()
            .rposition(|&f| key(f) <= (k, s))
            .unwrap_or(o.len() - 1);
        let (a, b) = (o[i], o[(i + 1) % o.len()]);
        if key(a) == (k, s) || key(b) == (k, s) {
            return None;
        }
        self.sided[l][i].then_some((a, b))
    }

    /// Whether node `v` of the boundary is strictly between two joined
    /// fixed points.
    fn holds(&self, v: usize) -> bool {
        self.node_place
            .get(&v)
            .is_some_and(|&(l, k)| self.blocked(l, k, 0.0).is_some())
    }

    /// The fixed point a line ending at `x`, at place `(k, s)` of loop
    /// `l`, is taken to: the nearer end of a side of the blocks it is on,
    /// or one within half a triangle of it.
    /// A second line onto the same side of theirs goes to its other end,
    /// if no line has been there yet: `snapped` are those that have been
    /// so.
    fn snap(
        &self,
        l: usize,
        k: usize,
        s: f64,
        x: V,
        snapped: &mut HashSet<usize>,
    ) -> Option<usize> {
        let to = |f: usize| dist(x, self.at[f]);
        if let Some((a, b)) = self.blocked(l, k, s) {
            let (near, far) = if to(a) <= to(b) { (a, b) } else { (b, a) };
            let f = if snapped.contains(&near) && !snapped.contains(&far) {
                far
            } else {
                near
            };
            snapped.insert(f);
            return Some(f);
        }
        self.order[l]
            .iter()
            .copied()
            .filter(|&f| to(f) < 0.5 * self.size)
            .min_by(|&a, &b| to(a).total_cmp(&to(b)))
    }
}

/// The point half the way along a polyline.
fn half_way(path: &[V]) -> V {
    let total: f64 = path.windows(2).map(|w| dist(w[0], w[1])).sum();
    let mut left = 0.5 * total;
    for w in path.windows(2) {
        let d = dist(w[0], w[1]);
        if d >= left && d > 0.0 {
            return add(w[0], mul(sub(w[1], w[0]), left / d));
        }
        left -= d;
    }
    path.last().copied().unwrap_or([0.0; 3])
}

/// Bend the end of a line by `by`: its last point all of it, those before
/// less the further back along it they are, and none `reach` back or more
/// — nor more than most of the line back, so that it leaves where it starts
/// as it did.
fn bend(points: &mut [V], by: V, reach: f64) -> usize {
    let n = points.len();
    let mut back = vec![0.0; n];
    for i in (0..n.saturating_sub(1)).rev() {
        back[i] = back[i + 1] + dist(points[i], points[i + 1]);
    }
    let reach = reach.max(2.0 * norm(by)).min(0.7 * back[0]).max(1e-300);
    let mut first = n;
    for i in 1..n {
        let w = 1.0 - back[i] / reach;
        if w > 0.0 {
            let w = w * w * (3.0 - 2.0 * w);
            points[i] = add(points[i], mul(by, w));
            first = first.min(i);
        }
    }
    first
}

/// Where two segments of a triangle's plane cross, as shares of each.
fn crossing(frame: &Frame, a: V, b: V, c: V, d: V) -> Option<(f64, f64)> {
    let o = a;
    let to2 = |q: V| frame.of(sub(q, o));
    let (pa, pb, pc, pd) = (C::ZERO, to2(b), to2(c), to2(d));
    let r = pb - pa;
    let s = pd - pc;
    let den = r.re * s.im - r.im * s.re;
    if den.abs() < 1e-300 {
        return None;
    }
    let q = pc - pa;
    let t = (q.re * s.im - q.im * s.re) / den;
    let u = (q.re * r.im - q.im * r.re) / den;
    ((0.0..1.0).contains(&t) && (0.0..1.0).contains(&u)).then_some((t, u))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fourth_root_by_two_square_roots_is_one() {
        for k in 0..16 {
            let a = k as f64 * 0.4 - 3.0;
            let z = C::new(a.cos(), a.sin());
            let w = z.sqrt().sqrt();
            let back = w.pow4();
            assert!((back - z).abs() < 1e-12, "{z:?} {w:?}");
        }
    }

    #[test]
    fn segments_cross_where_they_should() {
        let f = Frame::new([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let x = crossing(
            &f,
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
        );
        assert_eq!(x, Some((0.5, 0.5)));
        assert!(crossing(
            &f,
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [3.0, -1.0, 0.0],
            [3.0, 1.0, 0.0]
        )
        .is_none());
    }
}
