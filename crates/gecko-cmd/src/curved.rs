//! Curved blocks: every edge a NURBS curve of the blocking's degree, every
//! face a NURBS surface and every block a NURBS volume.
//!
//! The degree is one figure for the whole blocking, 1 to [`MAX_DEGREE`]:
//! at 1 an edge is its chord, as it always was, and above it the edge
//! follows what it is classified on.
//!
//! # Derived, never stored
//!
//! An edge's curve follows from its two nodes, what it is classified on and
//! the degree — and from the knots its sheet shares — so it is worked out
//! when it is needed and kept nowhere. Every operation on the blocking, and
//! undoing it, keeps working as it did: there is no curve to keep in step.
//!
//! # What an edge is, by what it is on
//!
//! - **Nothing**: its chord, at the degree.
//! - **A curve of an exact geometry**, at a degree no lower than the
//!   curve's own: the very piece of that curve between its two ends — cut
//!   out, raised to the degree, exact. A circle stays a circle.
//! - **Any other curve** — faceted, merged from several, or of a degree
//!   above the blocking's: the least-squares curve through points pulled
//!   onto it, its ends exact and its end tangents the curve's.
//! - **A surface**: the same, through the surface's section by the plane
//!   through the edge's two ends that holds the surface's normal — one
//!   definite curve of the surface between them, where projecting point
//!   by point would trace whichever one the projection happened to.
//!
//! # One knot vector per sheet
//!
//! Opposite sides of a face have to share their knots for a Coons patch to
//! be built on them, and so, from face to face, do all the edges of a
//! sheet: its knot vector is every knot any of its edges needs, and the
//! same knots mirrored, so that which way an edge runs along it does not
//! matter. Every edge of the sheet is refined onto it — exactly, by knot
//! insertion. The counterpart, for knots, of the segments a sheet shares.

use std::collections::{BTreeMap, BTreeSet};

use gecko_core::ids::CellId;
use gecko_core::{Blocking, On};
use gecko_geom::nurbs::shapes::line;
use gecko_geom::nurbs::{merged_knots, Curve, Spline, Surface, Volume};

use crate::shaped::{self, Shapes};
use gecko_geom::{Model, CURVE, SURFACE};

/// The highest degree the blocking takes. Not a limit of the construction:
/// past it, evaluation goes on in vectors rather than on the stack, which
/// is slower and no less exact.
pub const MAX_DEGREE: u32 = 8;

/// How many points along each edge a curved edge is drawn with.
pub const SAMPLES: usize = 24;

/// How many points each way a curved face is drawn with.
pub const FACE_SAMPLES: usize = 9;

/// Two knots nearer each other than this, on [0, 1], are one knot.
const KNOT_TOLERANCE: f64 = 1e-10;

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

fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = length(a);
    (l > 1e-300).then(|| a.map(|x| x / l))
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// The knot vector of a single span at `degree`: a Bézier curve's.
fn bezier_knots(degree: usize) -> Vec<f64> {
    let mut k = vec![0.0; degree + 1];
    k.extend(vec![1.0; degree + 1]);
    k
}

/// The chord from `p` to `q` as a curve of `degree`.
fn straight(p: [f64; 3], q: [f64; 3], degree: usize) -> Curve {
    line(p, q)
        .elevate(degree - 1)
        .expect("a line can be raised to any degree")
}

/// Every edge's curve at `degree`, on the sheet's knots, running from the
/// first of its two ends as [`Blocking::edges_in_full`] lists them to the
/// second, on [0, 1]. Nothing for degree 1, where an edge is its chord.
pub fn edge_curves(
    blocking: &Blocking,
    model: Option<&Model>,
    degree: usize,
    shapes: &Shapes,
) -> BTreeMap<CellId, Curve> {
    if degree <= 1 {
        return BTreeMap::new();
    }
    let at: BTreeMap<CellId, [f64; 3]> = blocking.nodes().collect();
    let mut native: BTreeMap<CellId, Curve> = BTreeMap::new();
    for (edge, [from, to], _, on) in blocking.edges_in_full() {
        let (Some(&p), Some(&q)) = (at.get(&from), at.get(&to)) else {
            continue;
        };
        let mut curve = edge_curve(model, on, p, q, degree);
        // An edge on nothing made something other than its chord, or one on
        // a surface made some other curve on it than its section — which
        // the surface does not decide. An edge on a curve is the curve.
        if on.is_none_or(|on| on.dim == SURFACE) {
            let made = shapes
                .edges
                .get(&edge)
                .and_then(|d| shaped::at_most(d, degree))
                .and_then(|d| shaped::shaped(&curve.homogeneous(), &d))
                .and_then(|s| s.to_curve().ok());
            if let Some(c) = made {
                curve = c;
            }
        }
        native.insert(edge, curve);
    }
    // The knots the faces' and the blocks' differences are on, by the edge
    // whose sheet each direction of theirs runs along: every edge of that
    // sheet takes them, so that the patches and the volumes built over
    // them are on them too, and a difference adds to a default on its own
    // knots.
    let extras = difference_knots(blocking, shapes, degree);

    // Sheet by sheet, every edge on knots every edge of it can share.
    let mut out = BTreeMap::new();
    let mut done: BTreeSet<CellId> = BTreeSet::new();
    for name in blocking.edge_names() {
        if done.contains(&name) || !native.contains_key(&name) {
            continue;
        }
        let members: Vec<CellId> = match blocking.sheet_through(name) {
            Ok(sheet) => sheet.into_iter().map(|s| s.edge).collect(),
            Err(_) => vec![name],
        };
        // Each edge on knots that are their own mirror image, to the bit,
        // and its knots and their mirrors merged: which way an edge runs
        // along its sheet then makes no difference to what it is given,
        // and an edge or a face read the other way round has the very same
        // knots — which is what lets a block's faces be put together.
        let canonical: Vec<(CellId, Curve)> = members
            .iter()
            .filter_map(|e| native.get(e).map(|c| (*e, symmetric(c))))
            .collect();
        let mut lists: Vec<Vec<f64>> = Vec::new();
        let more = members
            .iter()
            .filter_map(|e| extras.get(e))
            .flatten()
            .cloned();
        for k in canonical
            .iter()
            .map(|(_, c)| c.knots().to_vec())
            .chain(more)
        {
            let mirrored: Vec<f64> = k.iter().rev().map(|x| 1.0 - x).collect();
            lists.push(k);
            lists.push(mirrored);
        }
        let refs: Vec<&[f64]> = lists.iter().map(Vec::as_slice).collect();
        let shared = merged_knots(degree, &refs, KNOT_TOLERANCE);
        for e in members {
            done.insert(e);
        }
        for (e, c) in canonical {
            // Exact, by knot insertion; a curve whose knots will not go
            // onto the merged ones keeps its own.
            let refined = c.refined_to(&shared).unwrap_or(c);
            out.insert(e, refined);
        }
    }
    out
}

/// A difference's knots along direction `d`, at `degree` and made
/// mirror-safe, as an edge's would be.
fn knots_along(delta: &Spline, d: usize, degree: usize) -> Option<Vec<f64>> {
    let delta = shaped::at_most(delta, degree)?;
    let up = delta.elevate(d, degree - delta.degree()[d]).ok()?;
    let k = &up.knots()[d];
    let n = k.len();
    Some(
        k.iter()
            .enumerate()
            .map(|(i, x)| {
                if i <= degree || i + degree + 1 >= n {
                    *x
                } else {
                    mirror_safe(*x)
                }
            })
            .collect(),
    )
}

/// The knots of every face's and every block's difference, listed against
/// an edge of the sheet each of their directions runs along.
fn difference_knots(
    blocking: &Blocking,
    shapes: &Shapes,
    degree: usize,
) -> BTreeMap<CellId, Vec<Vec<f64>>> {
    let mut out: BTreeMap<CellId, Vec<Vec<f64>>> = BTreeMap::new();
    let mut add = |edge: CellId, delta: &Spline, d: usize| {
        if let Some(k) = knots_along(delta, d, degree) {
            out.entry(edge).or_default().push(k);
        }
    };
    for (face, delta) in &shapes.faces {
        // `u` runs along side 0, `v` along side 1: see `face_patches`.
        if let Some((_, sides)) = blocking.face_cells(*face) {
            add(sides[0], delta, 0);
            add(sides[1], delta, 1);
        }
    }
    if !shapes.blocks.is_empty() {
        for hex in blocking.hexes() {
            if let Some(delta) = shapes.blocks.get(&hex.block) {
                // `u` from corner 0 to 1, `v` 0 to 3, `w` 0 to 4: edges 0,
                // 3 and 8 of the hexahedron.
                add(hex.edges[0], delta, 0);
                add(hex.edges[3], delta, 1);
                add(hex.edges[8], delta, 2);
            }
        }
    }
    out
}

/// A knot as one of a pair `(1 − b, b)` with `b` at least a half: then
/// `1 − b` is worked out exactly, and so is `1 − (1 − b)`, which is `b`
/// again — what `1 − (1 − x)` is not, for every `x`. A knot below a half
/// moves by at most the last bit of its value.
fn mirror_safe(x: f64) -> f64 {
    if x >= 0.5 {
        x
    } else {
        1.0 - (1.0 - x)
    }
}

/// The same curve on knots that are each their own mirror's mirror: see
/// [`mirror_safe`]. Its shape moves by the rounding of a knot, if at all.
fn symmetric(c: &Curve) -> Curve {
    let p = c.degree();
    let k = c.knots();
    let snapped: Vec<f64> = k
        .iter()
        .enumerate()
        .map(|(i, x)| {
            if i <= p || i >= k.len() - p - 1 {
                *x
            } else {
                mirror_safe(*x)
            }
        })
        .collect();
    if snapped == k {
        return c.clone();
    }
    c.with_knots(snapped).unwrap_or_else(|_| c.clone())
}

/// One edge's curve at `degree`, on its own knots — see the module.
/// An edge's default curve on its own knots, before its sheet's are merged
/// in: its chord, or the piece of what it is on between its ends. A
/// difference taken from it is the same difference on the sheet's knots,
/// which refine it exactly — so one edge can be worked on without every
/// edge's curve.
pub fn default_edge_curve(
    model: Option<&Model>,
    on: Option<On>,
    p: [f64; 3],
    q: [f64; 3],
    degree: usize,
) -> Curve {
    edge_curve(model, on, p, q, degree)
}

fn edge_curve(
    model: Option<&Model>,
    on: Option<On>,
    p: [f64; 3],
    q: [f64; 3],
    degree: usize,
) -> Curve {
    let Some(model) = model else {
        return straight(p, q, degree);
    };
    let Some(on) = on else {
        return straight(p, q, degree);
    };
    let built = match on.dim {
        CURVE => exact_piece(model, on.tag, p, q, degree)
            .or_else(|| fit_on_curve(model, on, p, q, degree)),
        SURFACE => fit_on_section(model, on, p, q, degree),
        _ => None,
    };
    built.unwrap_or_else(|| straight(p, q, degree))
}

/// The piece of an exact geometry's curve between `p` and `q`, raised to
/// `degree`, with unit end weights: when the curve is one of the model's
/// own (not a merge of several), of a degree no higher, and the piece does
/// not run across the curve's seam.
fn exact_piece(model: &Model, tag: i32, p: [f64; 3], q: [f64; 3], degree: usize) -> Option<Curve> {
    let cad = model.exact?;
    let edge = cad.edge(tag)?;
    if edge.degenerate || edge.curve.degree() > degree {
        return None;
    }
    let curve = &edge.curve;
    let (a, b) = curve.domain();
    let (t0, _, d0) = curve.project(p);
    let (t1, _, d1) = curve.project(q);
    let off = 1e-6 * (1.0 + length(sub(p, q)));
    if d0 > off || d1 > off || t0 == t1 {
        return None;
    }
    let (lo, hi) = if t0 < t1 { (t0, t1) } else { (t1, t0) };
    // A closed curve has two pieces between two points: the one the
    // chord's middle is nearest. When that one runs across the seam it is
    // the curve from `hi` to its end and on from its start to `lo`, the two
    // joined where the seam is.
    let closed = length(sub(curve.eval(a), curve.eval(b))) <= off;
    let across = closed && {
        let (tm, _, _) = curve.project(lerp(p, q, 0.5));
        tm < lo || tm > hi
    };
    let mut piece = if across {
        let tail = if hi < b {
            curve.split(hi).ok()?.1
        } else {
            return None;
        };
        let head = if lo > a {
            curve.split(lo).ok()?.0
        } else {
            return None;
        };
        // From `hi` round to `lo`: so it starts where `p` is when `p` is at
        // `hi`, which is the case `t0 > t1`.
        let joined = joined(&tail, &head)?;
        if t0 > t1 {
            joined
        } else {
            joined.reversed()
        }
    } else {
        let mut piece = curve.clone();
        if hi < b {
            piece = piece.split(hi).ok()?.0;
        }
        if lo > a {
            piece = piece.split(lo).ok()?.1;
        }
        if t0 > t1 {
            piece = piece.reversed();
        }
        piece
    };
    piece = piece.elevate(degree - piece.degree()).ok()?;
    piece.with_unit_end_weights().ok()
}

/// Two curves of one degree end to end — the first's end the second's
/// start — as one: the second's domain carried on after the first's, the
/// meeting a knot as many times as the degree, and the second's weights
/// scaled so that the two meet with one weight, which changes nothing of
/// the second's shape.
fn joined(first: &Curve, second: &Curve) -> Option<Curve> {
    let p = first.degree();
    if second.degree() != p || !first.is_clamped() || !second.is_clamped() {
        return None;
    }
    let (_, b1) = first.domain();
    let (a2, _) = second.domain();
    let shift = b1 - a2;
    let k1 = first.knots();
    let k2 = second.knots();
    let mut knots: Vec<f64> = k1[..k1.len() - 1].to_vec();
    knots.extend(k2[p + 1..].iter().map(|k| k + shift));
    let w1 = first.weights();
    let w2 = second.weights();
    let scale = w1[w1.len() - 1] / w2[0];
    let mut points = first.points().to_vec();
    points.extend_from_slice(&second.points()[1..]);
    let mut weights = w1.to_vec();
    weights.extend(w2[1..].iter().map(|w| w * scale));
    Curve::new(p, knots, points, weights).ok()
}

/// How many points a fit is made through, at `degree`: well over the
/// unknowns, so the least squares has something to choose between.
fn samples(degree: usize) -> usize {
    8 * (degree + 1) + 1
}

/// Chord-length parameters of points in order, on [0, 1].
pub(crate) fn chord_lengths(points: &[[f64; 3]]) -> Vec<f64> {
    let mut out = vec![0.0];
    for w in points.windows(2) {
        let last = out[out.len() - 1];
        out.push(last + length(sub(w[1], w[0])));
    }
    let total = out[out.len() - 1];
    if total > 0.0 {
        for t in out.iter_mut() {
            *t /= total;
        }
    }
    out
}

/// The least-squares curve through points pulled onto a curve, its end
/// tangents the curve's — estimated from a point pulled on a hair along.
fn fit_on_curve(model: &Model, on: On, p: [f64; 3], q: [f64; 3], degree: usize) -> Option<Curve> {
    let n = samples(degree);
    let mut dense: Vec<[f64; 3]> = (0..n)
        .map(|i| {
            let s = lerp(p, q, i as f64 / (n - 1) as f64);
            model.project(on.dim, on.tag, s).unwrap_or(s)
        })
        .collect();
    dense[0] = p;
    dense[n - 1] = q;
    let hair = 1e-4;
    let near_p = model.project(on.dim, on.tag, lerp(p, q, hair))?;
    let near_q = model.project(on.dim, on.tag, lerp(q, p, hair))?;
    let t0 = unit(sub(near_p, p))?;
    let t1 = unit(sub(q, near_q))?;
    Curve::fit(
        degree,
        bezier_knots(degree),
        &chord_lengths(&dense),
        &dense,
        Some([t0, t1]),
    )
    .ok()
}

/// The least-squares curve through the section of a surface by the plane
/// through `p` and `q` holding the surface's normal there.
fn fit_on_section(model: &Model, on: On, p: [f64; 3], q: [f64; 3], degree: usize) -> Option<Curve> {
    let chord = sub(q, p);
    let size = length(chord);
    if size <= 0.0 {
        return None;
    }
    let mid = lerp(p, q, 0.5);
    let foot = model.project(on.dim, on.tag, mid)?;
    let n = samples(degree);
    let along = |s: [f64; 3]| model.project(on.dim, on.tag, s).unwrap_or(s);
    let normal = sub(mid, foot);
    let dense: Vec<[f64; 3]> = if length(normal) <= 1e-12 * size {
        // The chord's middle on the surface already: a plane, or a line of
        // the surface — projected point by point, the section itself.
        (0..n)
            .map(|i| along(lerp(p, q, i as f64 / (n - 1) as f64)))
            .collect()
    } else {
        {
            let plane = unit(cross(chord, normal))?;
            (0..n)
                .map(|i| {
                    let mut x = lerp(p, q, i as f64 / (n - 1) as f64);
                    // Onto the surface and back into the plane, and so on:
                    // where the two meet, for a surface crossing the plane.
                    for _ in 0..8 {
                        x = along(x);
                        let off = dot(sub(x, p), plane);
                        x = sub(x, plane.map(|c| c * off));
                    }
                    along(x)
                })
                .collect()
        }
    };
    let mut dense = dense;
    dense[0] = p;
    dense[n - 1] = q;
    Curve::fit(
        degree,
        bezier_knots(degree),
        &chord_lengths(&dense),
        &dense,
        None,
    )
    .ok()
}

/// Where a curve is a share `t` of its length along, by a table of its
/// length worked out once: what puts the mesh's points evenly along a
/// curved edge, whatever the pace of its parameter.
pub struct ArcLength {
    params: Vec<f64>,
    lengths: Vec<f64>,
}

impl ArcLength {
    /// The table, on `steps` pieces of the curve's parameter.
    pub fn of(curve: &Curve, steps: usize) -> ArcLength {
        let (a, b) = curve.domain();
        let steps = steps.max(2);
        let params: Vec<f64> = (0..=steps)
            .map(|i| a + (b - a) * i as f64 / steps as f64)
            .collect();
        let points: Vec<[f64; 3]> = params.iter().map(|t| curve.eval(*t)).collect();
        let mut lengths = vec![0.0];
        for w in points.windows(2) {
            let last = lengths[lengths.len() - 1];
            lengths.push(last + length(sub(w[1], w[0])));
        }
        ArcLength { params, lengths }
    }

    /// The parameter a share `t` of the length along.
    pub fn param(&self, t: f64) -> f64 {
        let total = self.lengths[self.lengths.len() - 1];
        if total <= 0.0 {
            return self.params[0] + (self.params[self.params.len() - 1] - self.params[0]) * t;
        }
        let want = t.clamp(0.0, 1.0) * total;
        let i = self
            .lengths
            .partition_point(|l| *l < want)
            .clamp(1, self.lengths.len() - 1);
        let (l0, l1) = (self.lengths[i - 1], self.lengths[i]);
        let s = if l1 > l0 {
            (want - l0) / (l1 - l0)
        } else {
            0.0
        };
        self.params[i - 1] + (self.params[i] - self.params[i - 1]) * s
    }
}

// --- faces -----------------------------------------------------------------

/// A face's patch, and the four corners it is parametrized against: its
/// own cycle's, at `(0, 0)`, `(1, 0)`, `(1, 1)` and `(0, 1)`.
#[derive(Clone, Debug)]
pub struct Patch {
    pub corners: [CellId; 4],
    pub surface: Surface,
}

/// Every face's patch at the blocking's degree: the Coons patch of its
/// four edges' curves — exact, in homogeneous coordinates — and, for a face
/// on a surface, its interior then fitted onto the surface, the boundary
/// kept, so that it stays welded to its edges and to the faces across them.
/// Nothing at degree 1.
pub fn face_patches(
    blocking: &Blocking,
    model: Option<&Model>,
    degree: usize,
    edges: &BTreeMap<CellId, Curve>,
    shapes: &Shapes,
) -> BTreeMap<CellId, Patch> {
    face_patches_of(blocking, model, degree, edges, shapes, |_| true)
}

/// [`face_patches`] for the faces `wanted` says, and no others: a face on
/// a surface is fitted onto it, which is most of the cost, and an
/// operation that reshapes a few faces need not pay it for every one.
pub fn face_patches_of(
    blocking: &Blocking,
    model: Option<&Model>,
    degree: usize,
    edges: &BTreeMap<CellId, Curve>,
    shapes: &Shapes,
    wanted: impl Fn(CellId) -> bool,
) -> BTreeMap<CellId, Patch> {
    let mut out = BTreeMap::new();
    if degree <= 1 {
        return out;
    }
    for face in blocking.face_names() {
        if !wanted(face) {
            continue;
        }
        let Some((corners, sides)) = blocking.face_cells(face) else {
            continue;
        };
        // Side `k` joins corner `k` to corner `k + 1`; each taken from the
        // corner it is wanted from.
        let side = |k: usize, from: CellId| -> Option<Curve> {
            let c = edges.get(&sides[k])?;
            let (start, _) = blocking.edge_ends(sides[k])?;
            Some(if start == from {
                c.clone()
            } else {
                c.reversed()
            })
        };
        let (Some(c0), Some(d1), Some(c1), Some(d0)) = (
            side(0, corners[0]),
            side(1, corners[1]),
            side(2, corners[3]),
            side(3, corners[0]),
        ) else {
            continue;
        };
        let Ok(mut surface) = Surface::coons(&c0, &c1, &d0, &d1) else {
            continue;
        };
        match (model, blocking.face_class(face)) {
            (Some(model), Some(on)) if on.dim == SURFACE => {
                surface = onto_surface(model, on, &surface, degree).unwrap_or(surface);
            }
            (_, None) => {
                // A face on nothing, made something other than its Coons
                // patch.
                let made = shapes
                    .faces
                    .get(&face)
                    .and_then(|d| shaped::at_most(d, degree))
                    .and_then(|d| shaped::shaped(&surface.homogeneous(), &d))
                    .and_then(|s| s.to_surface().ok());
                if let Some(made) = made {
                    surface = made;
                }
            }
            _ => {}
        }
        out.insert(face, Patch { corners, surface });
    }
    out
}

/// A patch's interior fitted onto the surface it is on, from points of it
/// pulled onto the surface: none on the boundary, which the fit leaves
/// where it is and so must not be pulled against.
fn onto_surface(model: &Model, on: On, patch: &Surface, degree: usize) -> Option<Surface> {
    // Points in every span of the knots, more than a span has control
    // points: a patch whose sides are pieces of a curve across its knots
    // has more spans, some short, and with points only at even steps a
    // short one had too few, the fit was singular, and the patch was left
    // where it was — off the surface.
    let along = |knots: &[f64]| -> Vec<f64> {
        let mut spans: Vec<f64> = knots.to_vec();
        spans.dedup();
        let m = 2 * degree + 2;
        spans
            .windows(2)
            .flat_map(|w| (1..m).map(move |k| w[0] + (w[1] - w[0]) * k as f64 / m as f64))
            .collect()
    };
    let [ku, kv] = patch.knots();
    let (us, vs) = (along(ku), along(kv));
    let mut params = Vec::with_capacity(us.len() * vs.len());
    let mut points = Vec::with_capacity(us.len() * vs.len());
    for &u in &us {
        for &v in &vs {
            let p = patch.eval(u, v);
            params.push([u, v]);
            points.push(model.project(on.dim, on.tag, p)?);
        }
    }
    patch.refit_interior(&params, &points).ok()
}

/// A patch turned so that corner `a` is at `(0, 0)`, `b` at `(1, 0)` and
/// `d` at `(0, 1)`: its control points permuted, exactly, and its knots
/// mirrored where a direction is reversed. Nothing when the three are not
/// three of its corners in that arrangement.
fn turned(patch: &Patch, a: CellId, b: CellId, d: CellId) -> Option<Surface> {
    const AT: [(usize, usize); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
    let at = |c: CellId| patch.corners.iter().position(|x| *x == c).map(|k| AT[k]);
    let (pa, pb, pd) = (at(a)?, at(b)?, at(d)?);
    let along_u = pa.1 == pb.1; // a to b runs along the patch's u
    if along_u == (pa.1 == pd.1) {
        return None;
    }
    let s = &patch.surface;
    let (pts, wts) = (s.points(), s.weights());
    let (nu, nv) = (pts.len(), pts[0].len());
    let [ku, kv] = s.knots();
    let [p, q] = s.degree();
    let mirrored = |k: &[f64]| -> Vec<f64> {
        let (lo, hi) = (k[0], k[k.len() - 1]);
        k.iter().rev().map(|x| lo + hi - x).collect()
    };
    let flip = |k: &[f64], f: bool| if f { mirrored(k) } else { k.to_vec() };
    let (fu, fv) = (pa.0 == 1, pa.1 == 1);
    let iu = |x: usize| if fu { nu - 1 - x } else { x };
    let iv = |y: usize| if fv { nv - 1 - y } else { y };
    let (grid, weights, degree, knots) = if along_u {
        (
            (0..nu)
                .map(|x| (0..nv).map(|y| pts[iu(x)][iv(y)]).collect())
                .collect(),
            (0..nu)
                .map(|x| (0..nv).map(|y| wts[iu(x)][iv(y)]).collect())
                .collect(),
            [p, q],
            [flip(ku, fu), flip(kv, fv)],
        )
    } else {
        (
            (0..nv)
                .map(|x| (0..nu).map(|y| pts[iu(y)][iv(x)]).collect())
                .collect(),
            (0..nv)
                .map(|x| (0..nu).map(|y| wts[iu(y)][iv(x)]).collect())
                .collect(),
            [q, p],
            [flip(kv, fv), flip(ku, fu)],
        )
    };
    Surface::new(degree, knots, grid, weights).ok()
}

// --- blocks ----------------------------------------------------------------

/// Every block's volume at the blocking's degree: the transfinite volume of
/// its six faces' patches, each turned into the block's frame — `u` along
/// its corner 0 to 1, `v` 0 to 3, `w` 0 to 4, as the mesher's lattice runs.
/// The patches are shared, so two blocks share the control points of the
/// face between them, to the bit.
pub fn block_volumes(
    blocking: &Blocking,
    patches: &BTreeMap<CellId, Patch>,
    shapes: &Shapes,
    degree: usize,
) -> BTreeMap<CellId, Volume> {
    let mut out = BTreeMap::new();
    for hex in blocking.hexes() {
        let c = hex.corners;
        // Each face of the volume by three of its corners: its origin, and
        // the ends of its first and second directions.
        let wanted = [
            (c[0], c[3], c[4]),
            (c[1], c[2], c[5]),
            (c[0], c[1], c[4]),
            (c[3], c[2], c[7]),
            (c[0], c[1], c[3]),
            (c[4], c[5], c[7]),
        ];
        let faces: Option<Vec<Surface>> = wanted
            .iter()
            .map(|&(a, b, d)| {
                hex.faces
                    .iter()
                    .filter_map(|f| patches.get(f))
                    .find_map(|patch| turned(patch, a, b, d))
            })
            .collect();
        let Some(f) = faces else { continue };
        let tfi = |f: &[Surface]| Volume::tfi([&f[0], &f[1], &f[2], &f[3], &f[4], &f[5]]);
        // Faces that came to disagree on a knot — a difference's knot the
        // sheet did not take — refined, exactly, to every knot any of them
        // has along each direction.
        let built = tfi(&f).or_else(|_| {
            tfi(&unified(&f).ok_or(()).map_err(|_| {
                gecko_geom::nurbs::NurbsError::Incompatible("the six faces of a volume")
            })?)
        });
        if let Ok(mut v) = built {
            // A block made something other than the volume of its faces.
            let made = shapes
                .blocks
                .get(&hex.block)
                .and_then(|d| shaped::at_most(d, degree))
                .and_then(|d| shaped::shaped(&v.homogeneous(), &d))
                .and_then(|s| s.to_volume().ok());
            if let Some(made) = made {
                v = made;
            }
            out.insert(hex.block, v);
        }
    }
    out
}

/// A block's six faces on common knots: along each of the block's three
/// directions, every knot of every face that runs along it.
fn unified(f: &[Surface]) -> Option<Vec<Surface>> {
    // Which face runs along which direction, and in which of its own: the
    // faces at u = 0 and 1 run along v then w, at v = 0 and 1 along u then
    // w, at w = 0 and 1 along u then v.
    const ALONG: [[(usize, usize); 4]; 3] = [
        [(2, 0), (3, 0), (4, 0), (5, 0)],
        [(0, 0), (1, 0), (4, 1), (5, 1)],
        [(0, 1), (1, 1), (2, 1), (3, 1)],
    ];
    let mut out: Vec<Spline> = f.iter().map(|s| s.homogeneous().normalized()).collect();
    for along in ALONG {
        let mut knots: Vec<f64> = out[along[0].0].knots()[along[0].1].clone();
        for &(face, d) in &along[1..] {
            knots = gecko_geom::nurbs::knot_union(&knots, &out[face].knots()[d]);
        }
        for &(face, d) in &along {
            out[face] = out[face].refined_to(d, &knots).ok()?;
        }
    }
    out.iter().map(|s| s.to_surface().ok()).collect()
}

/// Where point `(i, j, k)` of a Lagrange hexahedron of `order` sits in
/// VTK's list of its points: corners, then edges, then faces, then the
/// inside — `vtkHigherOrderHexahedron::PointIndexFromIJK`.
pub fn lagrange_index(i: usize, j: usize, k: usize, order: usize) -> usize {
    let o = [order; 3];
    let (ib, jb, kb) = (
        i == 0 || i == o[0],
        j == 0 || j == o[1],
        k == 0 || k == o[2],
    );
    let boundary = ib as usize + jb as usize + kb as usize;
    if boundary == 3 {
        let base = if i > 0 {
            if j > 0 {
                2
            } else {
                1
            }
        } else if j > 0 {
            3
        } else {
            0
        };
        return base + if k > 0 { 4 } else { 0 };
    }
    let mut offset = 8;
    if boundary == 2 {
        if !ib {
            return (i - 1)
                + if j > 0 { o[0] + o[1] - 2 } else { 0 }
                + if k > 0 { 2 * (o[0] + o[1] - 2) } else { 0 }
                + offset;
        }
        if !jb {
            return (j - 1)
                + if i > 0 {
                    o[0] - 1
                } else {
                    2 * (o[0] - 1) + o[1] - 1
                }
                + if k > 0 { 2 * (o[0] + o[1] - 2) } else { 0 }
                + offset;
        }
        offset += 4 * (o[0] - 1) + 4 * (o[1] - 1);
        // Round the bottom face, as the corners are: (0, 0), (1, 0),
        // (1, 1), (0, 1).
        let which = match (i > 0, j > 0) {
            (false, false) => 0,
            (true, false) => 1,
            (true, true) => 2,
            (false, true) => 3,
        };
        return (k - 1) + (o[2] - 1) * which + offset;
    }
    offset += 4 * (o[0] - 1 + o[1] - 1 + o[2] - 1);
    if boundary == 1 {
        if ib {
            return (j - 1)
                + (o[1] - 1) * (k - 1)
                + if i > 0 { (o[1] - 1) * (o[2] - 1) } else { 0 }
                + offset;
        }
        offset += 2 * (o[1] - 1) * (o[2] - 1);
        if jb {
            return (i - 1)
                + (o[0] - 1) * (k - 1)
                + if j > 0 { (o[2] - 1) * (o[0] - 1) } else { 0 }
                + offset;
        }
        offset += 2 * (o[2] - 1) * (o[0] - 1);
        return (i - 1)
            + (o[0] - 1) * (j - 1)
            + if k > 0 { (o[0] - 1) * (o[1] - 1) } else { 0 }
            + offset;
    }
    offset += 2 * ((o[1] - 1) * (o[2] - 1) + (o[2] - 1) * (o[0] - 1) + (o[0] - 1) * (o[1] - 1));
    offset + (i - 1) + (o[0] - 1) * ((j - 1) + (o[1] - 1) * (k - 1))
}

/// The blocks as VTK Lagrange hexahedra of the blocking's degree, a legacy
/// ASCII file: one cell per block, its points the block's volume at evenly
/// spaced parameters — which is where VTK puts a Lagrange cell's nodes —
/// and the block's name beside each cell. What ParaView draws curved.
pub fn lagrange_vtk(volumes: &BTreeMap<CellId, Volume>, degree: usize) -> String {
    use std::fmt::Write;
    let per = (degree + 1).pow(3);
    let mut out = String::new();
    let _ = writeln!(out, "# vtk DataFile Version 5.1\ngecko-rs curved blocks, degree {degree}\nASCII\nDATASET UNSTRUCTURED_GRID");
    let _ = writeln!(out, "POINTS {} double", per * volumes.len());
    for v in volumes.values() {
        let mut points = vec![[0.0; 3]; per];
        let t = |n: usize| n as f64 / degree as f64;
        for i in 0..=degree {
            for j in 0..=degree {
                for k in 0..=degree {
                    points[lagrange_index(i, j, k, degree)] = v.eval(t(i), t(j), t(k));
                }
            }
        }
        for p in points {
            let _ = writeln!(out, "{} {} {}", p[0], p[1], p[2]);
        }
    }
    // The 5.1 layout of cells, offsets then connectivity: a file of an
    // older version has VTK reorder the nodes of two edges of a Lagrange
    // hexahedron, to the numbering it used before 9.0.
    let _ = writeln!(out, "CELLS {} {}", volumes.len() + 1, volumes.len() * per);
    let _ = writeln!(out, "OFFSETS vtktypeint64");
    let offsets: Vec<String> = (0..=volumes.len()).map(|c| (c * per).to_string()).collect();
    let _ = writeln!(out, "{}", offsets.join(" "));
    let _ = writeln!(out, "CONNECTIVITY vtktypeint64");
    for c in 0..volumes.len() {
        let ids: Vec<String> = (0..per).map(|n| (c * per + n).to_string()).collect();
        let _ = writeln!(out, "{}", ids.join(" "));
    }
    let _ = writeln!(out, "CELL_TYPES {}", volumes.len());
    for _ in 0..volumes.len() {
        let _ = writeln!(out, "72");
    }
    let _ = writeln!(
        out,
        "CELL_DATA {}\nSCALARS block int 1\nLOOKUP_TABLE default",
        volumes.len()
    );
    for name in volumes.keys() {
        let _ = writeln!(out, "{}", name.get().map_or(-1, i64::from));
    }
    out
}

// --- validity ----------------------------------------------------------------

/// How sound a curved block is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Validity {
    /// The smallest determinant of the Jacobian found, sampled: below
    /// nought, the block folds through itself somewhere.
    pub jacobian: f64,
    /// The smallest scaled Jacobian found, sampled — the determinant over
    /// the product of the three derivatives' lengths: 1 at a right angle,
    /// nought flat, below nought inverted.
    pub scaled: f64,
    /// The smallest scaled Jacobian of the cells of the control net: a
    /// sharper alarm than the samples, since a net with no cell turned
    /// over is the usual sign of a volume with none either — not a proof.
    pub net: f64,
}

/// A curved block's soundness: its Jacobian sampled on a lattice of
/// `4 · degree + 1` parameters each way, ends included, and the cells of its
/// control net.
pub fn validity(v: &Volume) -> Validity {
    let degree = v.degree().into_iter().max().unwrap_or(1);
    let n = 4 * degree;
    let dom = v.domain();
    let at = |d: usize, s: usize| dom[d].0 + (dom[d].1 - dom[d].0) * s as f64 / n as f64;
    let (mut jacobian, mut scaled) = (f64::INFINITY, f64::INFINITY);
    for i in 0..=n {
        for j in 0..=n {
            for k in 0..=n {
                let (_, [du, dv, dw]) = v.derivatives(at(0, i), at(1, j), at(2, k));
                let det = dot(du, cross(dv, dw));
                let lengths = length(du) * length(dv) * length(dw);
                jacobian = jacobian.min(det);
                scaled = scaled.min(if lengths > 0.0 { det / lengths } else { 0.0 });
            }
        }
    }
    let [nu, nv, nw] = v.counts();
    let mut net = f64::INFINITY;
    for i in 0..nu - 1 {
        for j in 0..nv - 1 {
            for k in 0..nw - 1 {
                let cell = [
                    v.point(i, j, k),
                    v.point(i + 1, j, k),
                    v.point(i + 1, j + 1, k),
                    v.point(i, j + 1, k),
                    v.point(i, j, k + 1),
                    v.point(i + 1, j, k + 1),
                    v.point(i + 1, j + 1, k + 1),
                    v.point(i, j + 1, k + 1),
                ];
                net = net.min(gecko_core::hex_quality(&cell));
            }
        }
    }
    Validity {
        jacobian,
        scaled,
        net,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A diagonal edge on a cylinder follows the cylinder's section by the
    /// plane through its ends holding the normal — an ellipse — and not the
    /// curve that projecting the chord point by point traces, which leaves
    /// that plane.
    #[test]
    fn an_edge_on_a_surface_is_its_section_by_one_plane() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../gecko-geom/tests/data/cylinder.gcad"
        );
        let (cad, _) = gecko_geom::gcad::read(&std::fs::read_to_string(path).unwrap()).unwrap();
        let side = cad
            .faces()
            .iter()
            .find(|f| f.periods().iter().any(|p| p.is_some()))
            .unwrap()
            .tag;
        let geometry = cad.into_geometry().unwrap();
        let none = gecko_geom::Composites::new();
        let model = Model::new(&geometry, &none);
        let a = 0.3f64;
        let (p, q) = ([1.0, 0.0, 0.2], [(2.0 * a).cos(), (2.0 * a).sin(), 1.7]);
        let on = On {
            dim: SURFACE,
            tag: side,
        };
        let curve = fit_on_section(&model, on, p, q, 4).unwrap();
        // The plane: through the ends, holding the normal at the chord's
        // middle — horizontal, out from the axis.
        let mid = lerp(p, q, 0.5);
        let out = [mid[0], mid[1], 0.0];
        let plane = unit(cross(sub(q, p), out)).unwrap();
        let (mut off, mut out_of) = (0.0f64, 0.0f64);
        for x in curve.sample(41) {
            off = off.max(((x[0] * x[0] + x[1] * x[1]).sqrt() - 1.0).abs());
            out_of = out_of.max(dot(sub(x, p), plane).abs());
        }
        assert!(off < 1e-5, "{off:e} off the cylinder");
        assert!(out_of < 1e-9, "{out_of:e} out of the plane");
        // Whereas the chord projected leaves the plane: a quarter of the
        // way along, where out from the axis is no longer the plane's way.
        let projected = model.project(SURFACE, side, lerp(p, q, 0.25)).unwrap();
        let away = dot(sub(projected, p), plane).abs();
        assert!(away > 2e-3, "the projected chord {away:e} out of the plane");
    }

    /// A patch with a short span — a side a piece of a curve just across
    /// one of its knots — is fitted onto its surface as well as any: with
    /// points only at even steps, none fell in the span, the fit was
    /// singular, and the patch stayed a tenth off the cylinder.
    #[test]
    fn a_patch_with_a_short_span_is_fitted_onto_its_surface() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../gecko-geom/tests/data/cylinder.gcad"
        );
        let (cad, _) = gecko_geom::gcad::read(&std::fs::read_to_string(path).unwrap()).unwrap();
        let side = cad
            .faces()
            .iter()
            .find(|f| f.periods().iter().any(|p| p.is_some()))
            .unwrap()
            .tag;
        let geometry = cad.into_geometry().unwrap();
        let none = gecko_geom::Composites::new();
        let model = Model::new(&geometry, &none);
        // Round the cylinder from 0.2 to 0.8 radians, up from 0.5 to 1.5;
        // a knot of multiplicity three at 0.03 round. Its boundary on the
        // cylinder, its inside a tenth out.
        let ku = vec![0.0, 0.0, 0.0, 0.0, 0.03, 0.03, 0.03, 1.0, 1.0, 1.0, 1.0];
        let kv = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let grid: Vec<Vec<[f64; 3]>> = (0..7)
            .map(|i| {
                let a = 0.2 + 0.6 * i as f64 / 6.0;
                (0..4)
                    .map(|j| {
                        let r = if i == 0 || i == 6 || j == 0 || j == 3 {
                            1.0
                        } else {
                            1.1
                        };
                        [r * a.cos(), r * a.sin(), 0.5 + j as f64 / 3.0]
                    })
                    .collect()
            })
            .collect();
        let patch = Surface::new([3, 3], [ku, kv], grid, vec![vec![1.0; 4]; 7]).unwrap();
        let on = On {
            dim: SURFACE,
            tag: side,
        };
        let fitted = onto_surface(&model, on, &patch, 3).expect("fitted");
        let off = |s: &Surface| {
            let p = s.eval(0.5, 0.5);
            ((p[0] * p[0] + p[1] * p[1]).sqrt() - 1.0).abs()
        };
        assert!(off(&patch) > 0.05);
        assert!(off(&fitted) < 1e-3, "{:e} off the cylinder", off(&fitted));
    }
}
