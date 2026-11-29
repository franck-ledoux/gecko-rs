//! Curved blocks: every edge a NURBS curve of the blocking's degree, and every
//! face a NURBS surface.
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
use gecko_geom::nurbs::{merged_knots, Curve, Surface};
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
        native.insert(edge, edge_curve(model, on, p, q, degree));
    }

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
        let curves: Vec<&Curve> = members.iter().filter_map(|e| native.get(e)).collect();
        // Each edge's knots and the same mirrored: which way an edge runs
        // along its sheet then makes no difference to what it is given.
        let mut lists: Vec<Vec<f64>> = Vec::new();
        for c in &curves {
            let k = c.knots().to_vec();
            let mirrored: Vec<f64> = k.iter().rev().map(|x| 1.0 - x).collect();
            lists.push(k);
            lists.push(mirrored);
        }
        let refs: Vec<&[f64]> = lists.iter().map(Vec::as_slice).collect();
        let shared = merged_knots(degree, &refs, KNOT_TOLERANCE);
        for e in members {
            done.insert(e);
            if let Some(c) = native.get(&e) {
                // Exact, by knot insertion; a curve whose knots came out a
                // hair off the merged ones keeps its own.
                let refined = c.refined_to(&shared).unwrap_or_else(|_| c.clone());
                out.insert(e, refined);
            }
        }
    }
    out
}

/// One edge's curve at `degree`, on its own knots — see the module.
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
fn chord_lengths(points: &[[f64; 3]]) -> Vec<f64> {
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
) -> BTreeMap<CellId, Patch> {
    let mut out = BTreeMap::new();
    if degree <= 1 {
        return out;
    }
    for face in blocking.face_names() {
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
        if let (Some(model), Some(on)) = (model, blocking.face_class(face)) {
            if on.dim == SURFACE {
                surface = onto_surface(model, on, &surface, degree).unwrap_or(surface);
            }
        }
        out.insert(face, Patch { corners, surface });
    }
    out
}

/// A patch's interior fitted onto the surface it is on, from points of it
/// pulled onto the surface: none on the boundary, which the fit leaves
/// where it is and so must not be pulled against.
fn onto_surface(model: &Model, on: On, patch: &Surface, degree: usize) -> Option<Surface> {
    let n = 4 * degree;
    let mut params = Vec::with_capacity((n - 1) * (n - 1));
    let mut points = Vec::with_capacity((n - 1) * (n - 1));
    for i in 1..n {
        for j in 1..n {
            let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
            let p = patch.eval(u, v);
            params.push([u, v]);
            points.push(model.project(on.dim, on.tag, p)?);
        }
    }
    patch.refit_interior(&params, &points).ok()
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
}
