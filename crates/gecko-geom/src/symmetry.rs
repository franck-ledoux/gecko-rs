//! Planes of symmetry of a model, found from its triangles.
//!
//! Two kinds of plane are worth proposing to somebody about to block a
//! model:
//!
//! - **a mirror**: the model is its own image in it, like the middle plane
//!   of a whole capsule. Found by trying planes and keeping those the
//!   model's nodes reflect onto the model across, within a tolerance;
//! - **a cut**: the plane a half model was cut along. It is a flat face of
//!   the model, one surface or several in one plane, with the whole model
//!   on one side of it.
//!
//! The planes tried as mirrors go through the middle of the model — its
//! surface's centroid, and the middle of its box — square to the three
//! axes and to the model's three principal directions. A plane of symmetry
//! goes through the centroid of what it is a symmetry of, and is square to
//! one of its principal directions when they are distinct, so those are
//! where to look; the axes are there because the planes people model
//! along are the axes' planes, and the principal directions of a sphere or
//! a cube are any directions at all.
//!
//! A mirror carries more than its plane: **which entity is the image of
//! which** — each surface, curve and corner, and the one across the plane
//! from it. That is what a block structure mirrored across it is
//! classified with, and what says a block structure made symmetric is
//! still on the model. A plane where the triangles reflect onto triangles,
//! but the entities do not pair, is not a mirror of the model: two halves
//! cut into surfaces differently are not the same model twice.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::Geometry;
use crate::where_on::{barycentric, on_segment, on_triangle, CORNER, CURVE, SURFACE};

/// How far a reflected node may be from the model and still count as on
/// it, as a share of the model's size, when nobody says. A faceted model's
/// nodes are on the true surface and its facets are chords under it, so
/// this has to be more than rounding: what a coarse faceting sags by. A
/// circle in thirty facets sags by a fifth of a percent of a cylinder as
/// long as it is wide.
pub const TOLERANCE: f64 = 5e-3;

/// A plane: a point of it, and its unit normal.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Plane {
    pub point: [f64; 3],
    pub normal: [f64; 3],
}

impl Plane {
    /// The plane through `point` square to `normal`, the normal made a
    /// unit; nothing for a normal of no length, or a point not a point.
    pub fn new(point: [f64; 3], normal: [f64; 3]) -> Option<Plane> {
        let length = dot(normal, normal).sqrt();
        if length.is_nan()
            || length <= 1e-300
            || !length.is_finite()
            || point.iter().any(|x| !x.is_finite())
        {
            return None;
        }
        Some(Plane {
            point,
            normal: normal.map(|x| x / length),
        })
    }

    /// How far `p` is above the plane, along its normal; below is less
    /// than nought.
    pub fn height(&self, p: [f64; 3]) -> f64 {
        dot(minus(p, self.point), self.normal)
    }

    /// `p` seen in the plane as in a mirror.
    pub fn reflect(&self, p: [f64; 3]) -> [f64; 3] {
        let h = self.height(p);
        [0, 1, 2].map(|k| p[k] - 2.0 * h * self.normal[k])
    }

    /// The point of the plane nearest `p`.
    pub fn onto(&self, p: [f64; 3]) -> [f64; 3] {
        let h = self.height(p);
        [0, 1, 2].map(|k| p[k] - h * self.normal[k])
    }

    /// Whether two planes are one, to within `within` of each other across
    /// a region `span` wide — the way round they face not counting.
    pub fn same(&self, other: &Plane, within: f64, span: f64) -> bool {
        let cos = dot(self.normal, other.normal).abs();
        // Tilted by an angle whose sine is s, two planes through one point
        // part by s times the span at the edge of the region.
        let sine = (1.0 - cos * cos).max(0.0).sqrt();
        sine * span <= within && self.height(other.point).abs() <= within
    }
}

/// Which of the two a plane is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The model is its own image in it.
    Mirror,
    /// A flat face of the model, with the model on one side: where a half
    /// model was cut.
    Cut,
}

/// A plane of symmetry of a model, and what it pairs.
#[derive(Clone, Debug, PartialEq)]
pub struct Symmetry {
    pub plane: Plane,
    pub kind: Kind,
    /// How far from the model the farthest node of it reflects to, for a
    /// mirror; nought for a cut.
    pub off: f64,
    /// The surfaces in the plane: a cut's own, or the ones a mirror goes
    /// through, which are their own images.
    pub surfaces: Vec<i32>,
    /// Each entity, `(dimension, tag)`, and its image across the plane. A
    /// mirror gives every entity one: of its own kind, the two paired, or —
    /// a seam or a corner the other half has not got — the curve or the
    /// surface it lands on. A cut gives one only to those in the plane,
    /// each its own; the rest have no image in this model.
    pub image: BTreeMap<(u8, i32), (u8, i32)>,
}

impl Symmetry {
    /// The entity across the plane from `entity`, when the model has one.
    pub fn image(&self, entity: (u8, i32)) -> Option<(u8, i32)> {
        self.image.get(&entity).copied()
    }
}

/// The planes of symmetry of a model: its mirrors first, then its cuts,
/// each once. `share` is how far a reflected node may be from the model,
/// as a share of its size.
pub fn planes(geometry: &Geometry, share: f64) -> Vec<Symmetry> {
    let Some(model) = Faceted::of(geometry, share) else {
        return Vec::new();
    };
    let mut found: Vec<Symmetry> = Vec::new();
    for plane in model.candidates() {
        let Some(mirror) = model.mirror(plane) else {
            continue;
        };
        // Two planes a few degrees apart, through nearly the same place,
        // are one symmetry found twice — a principal direction a hair off
        // an axis, on a faceting a hair off symmetric: the one the model
        // fits better is the one kept, where the first was found.
        match found.iter_mut().find(|s| model.alike(&s.plane, &plane)) {
            Some(s) if mirror.off < s.off => *s = mirror,
            Some(_) => {}
            None => found.push(mirror),
        }
    }
    for cut in model.cuts() {
        if !found
            .iter()
            .any(|s| s.plane.same(&cut.plane, model.within, model.span))
        {
            found.push(cut);
        }
    }
    for s in &mut found {
        s.plane = model.tidy(s.plane);
    }
    found
}

/// What a plane is to a model: a mirror of it, a cut of it, or nothing.
pub fn about(geometry: &Geometry, plane: Plane, share: f64) -> Option<Symmetry> {
    let model = Faceted::of(geometry, share)?;
    let mut found = model.mirror(plane).or_else(|| {
        model
            .cuts()
            .into_iter()
            .find(|c| c.plane.same(&plane, model.within, model.span))
    })?;
    found.plane = model.tidy(found.plane);
    Some(found)
}

/// A model's facets, gathered for asking what is near a point.
struct Faceted<'a> {
    geometry: &'a Geometry,
    /// Every triangle, by its corners, and its surface's tag; and by its
    /// nodes.
    triangles: Vec<([[f64; 3]; 3], i32)>,
    triangle_nodes: Vec<[u32; 3]>,
    /// Every segment, and its curve's tag.
    segments: Vec<([[f64; 3]; 2], i32)>,
    /// The nodes the triangles are made of, each once.
    points: Vec<[f64; 3]>,
    on_triangles: Grid,
    on_segments: Grid,
    span: f64,
    /// The tolerance, as a distance.
    within: f64,
    /// How far to look for the facets a point may be on: more than the
    /// tolerance, by what a facet may sag under the surface it stands for.
    reach: f64,
    lo: [f64; 3],
    hi: [f64; 3],
}

impl<'a> Faceted<'a> {
    fn of(geometry: &'a Geometry, share: f64) -> Option<Faceted<'a>> {
        let nodes = geometry.nodes();
        let triangles: Vec<([[f64; 3]; 3], i32)> = geometry
            .surfaces()
            .iter()
            .flat_map(|s| {
                s.triangles
                    .iter()
                    .map(move |t| (t.map(|n| nodes[n as usize]), s.tag))
            })
            .collect();
        if triangles.is_empty() {
            return None;
        }
        let triangle_nodes: Vec<[u32; 3]> = geometry
            .surfaces()
            .iter()
            .flat_map(|s| s.triangles.iter().copied())
            .collect();
        let segments: Vec<([[f64; 3]; 2], i32)> = geometry
            .curves()
            .iter()
            .flat_map(|c| {
                c.segments
                    .iter()
                    .map(move |s| (s.map(|n| nodes[n as usize]), c.tag))
            })
            .collect();
        let mut used = vec![false; nodes.len()];
        for s in geometry.surfaces() {
            for t in &s.triangles {
                for &n in t {
                    used[n as usize] = true;
                }
            }
        }
        let points: Vec<[f64; 3]> = (0..nodes.len())
            .filter(|&k| used[k])
            .map(|k| nodes[k])
            .collect();
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &points {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let span = apart(lo, hi);
        if span.is_nan() || span <= 0.0 {
            return None;
        }
        let within = share.max(0.0) * span;
        let on_triangles = Grid::of(lo, hi, triangles.iter().map(|(t, _)| bounds(t)).collect());
        let on_segments = Grid::of(lo, hi, segments.iter().map(|(s, _)| bounds(s)).collect());
        // A facet farther than the tolerance and the sag together cannot
        // be what a point is on; twice the tolerance covers both.
        let reach = 2.0 * within;
        Some(Faceted {
            geometry,
            triangles,
            triangle_nodes,
            reach,
            segments,
            points,
            on_triangles,
            on_segments,
            span,
            within,
            lo,
            hi,
        })
    }

    /// Whether two planes are within a few degrees of each other and pass
    /// within a twentieth of the model of each other's points.
    fn alike(&self, a: &Plane, b: &Plane) -> bool {
        dot(a.normal, b.normal).abs() >= 5f64.to_radians().cos()
            && a.height(b.point).abs() <= 0.05 * self.span
            && b.height(a.point).abs() <= 0.05 * self.span
    }

    /// A plane as it is best said: through the point of it nearest the
    /// middle of the model, rather than whichever point it was found by,
    /// and with what is rounding in its numbers made nought.
    fn tidy(&self, plane: Plane) -> Plane {
        let middle = [0, 1, 2].map(|k| 0.5 * (self.lo[k] + self.hi[k]));
        let point = plane
            .onto(middle)
            .map(|x| if x.abs() <= 1e-12 * self.span { 0.0 } else { x });
        let normal = plane.normal.map(|x| if x.abs() <= 1e-12 { 0.0 } else { x });
        Plane::new(point, normal).unwrap_or(plane)
    }

    /// The nearest facet to `p` within reach: how far, its surface, and
    /// which it is.
    fn nearest_triangle(&self, p: [f64; 3]) -> Option<(f64, i32)> {
        self.nearest_facet(p).map(|(d, tag, _, _)| (d, tag))
    }

    fn nearest_facet(&self, p: [f64; 3]) -> Option<(f64, i32, usize, [f64; 3])> {
        self.on_triangles
            .near(p, self.reach)
            .map(|k| {
                let (t, tag) = &self.triangles[k];
                let q = on_triangle(p, *t);
                (apart(p, q), *tag, k, q)
            })
            .filter(|(d, ..)| *d <= self.reach)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)))
    }

    /// How far `p` is from the model: from the nearest facet, or from the
    /// smooth surface reconstructed under it, whichever is nearer — a
    /// node of the far side reflected onto a coarse facet of this side
    /// lands on the true surface, which the facet is a chord under.
    fn off_the_model(&self, p: [f64; 3]) -> Option<f64> {
        let (d, tag, k, q) = self.nearest_facet(p)?;
        if d <= self.within {
            return Some(d);
        }
        let t = self.triangle_nodes[k];
        let lifted = barycentric(q, self.triangles[k].0).map(|w| {
            self.geometry
                .fits()
                .lift_surface(self.geometry.nodes(), tag, t, w, q)
        });
        Some(lifted.map_or(d, |l| d.min(apart(p, l))))
    }

    fn nearest_segment(&self, p: [f64; 3]) -> Option<(f64, i32)> {
        self.on_segments
            .near(p, self.reach)
            .map(|k| {
                let (s, tag) = &self.segments[k];
                (apart(p, on_segment(p, s[0], s[1]).0), *tag)
            })
            .filter(|(d, _)| *d <= self.reach)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
    }

    /// The planes to try as mirrors, the axes' first.
    fn candidates(&self) -> Vec<Plane> {
        // The centroid of the surface, by area, and its spread about it.
        let mut area = 0.0;
        let mut c = [0.0; 3];
        for (t, _) in &self.triangles {
            let a = triangle_area(t);
            let g = centroid(t);
            area += a;
            for k in 0..3 {
                c[k] += a * g[k];
            }
        }
        let middle = [0, 1, 2].map(|k| 0.5 * (self.lo[k] + self.hi[k]));
        let c = if area > 0.0 {
            c.map(|x| x / area)
        } else {
            middle
        };
        // The second moment of each triangle about the centroid, exactly:
        // the area over twelve, times the sum of its corners' products and
        // the product of their sum. Its corners alone would weigh a long
        // thin triangle's three points as much as its whole area.
        let mut m = [[0.0; 3]; 3];
        for (t, _) in &self.triangles {
            let a = triangle_area(t);
            let d = t.map(|p| minus(p, c));
            let sum = [0, 1, 2].map(|k| d[0][k] + d[1][k] + d[2][k]);
            for i in 0..3 {
                for j in 0..3 {
                    let corners: f64 = d.iter().map(|v| v[i] * v[j]).sum();
                    m[i][j] += a / 12.0 * (corners + sum[i] * sum[j]);
                }
            }
        }
        let (values, vectors) = eigen(m);

        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut out = Vec::new();
        for axis in axes {
            out.extend(Plane::new(c, axis));
            out.extend(Plane::new(middle, axis));
        }
        // A principal direction is a candidate only when its value is its
        // own: two equal values make any direction between them principal,
        // and the one the iteration happened to land on means nothing.
        // Equal to within a percent, because a faceting is a polygon: a
        // cylinder in thirty facets is a symmetry of itself, to within its
        // sag, across any plane through its axis, and the two values across
        // the axis differ by a hair.
        // Equal to within a percent, because a faceting is a polygon: a
        // cylinder in thirty facets has thirty planes of symmetry through
        // its axis, and the two values across it differ by a hair.
        let largest = values.iter().fold(0.0f64, |a, &v| a.max(v.abs()));
        for k in 0..3 {
            let alone = (0..3)
                .filter(|&j| j != k)
                .all(|j| (values[j] - values[k]).abs() > 1e-2 * largest.max(1e-300));
            if alone {
                out.extend(Plane::new(c, vectors[k]));
            }
        }
        out
    }

    /// The plane as a mirror of the model, if it is one.
    fn mirror(&self, plane: Plane) -> Option<Symmetry> {
        // Every node of the model reflects onto it: a few hundred spread
        // over the model first, which is where nearly every plane that is
        // not a mirror is found out, then all of them.
        let step = (self.points.len() / 256).max(1);
        let sample = self.points.iter().step_by(step);
        let mut off: f64 = 0.0;
        for p in sample.chain(self.points.iter()) {
            let d = self.off_the_model(plane.reflect(*p))?;
            if d > self.within {
                return None;
            }
            off = off.max(d);
        }

        // Which entity is the image of which: as far as the model's
        // entities pair at all. A model can be its own mirror image in its
        // shape and not in how it was cut into surfaces — a hull split
        // along a seam on one side only — and the plane is a mirror all
        // the same: what pairs, pairs, and the rest has no image.
        let mut image: BTreeMap<(u8, i32), (u8, i32)> = BTreeMap::new();
        let nodes = self.geometry.nodes();
        // A surface's image is the surface most of its triangles' middles
        // reflect onto: near a seam a middle can land a hair onto the
        // surface beside, and a vote is not fooled by a few. Fifty a
        // surface are as good a vote as all of them.
        for s in self.geometry.surfaces() {
            let step = (s.triangles.len() / 50).max(1);
            let middles: Vec<[f64; 3]> = s
                .triangles
                .iter()
                .step_by(step)
                .map(|t| plane.reflect(centroid(&t.map(|n| nodes[n as usize]))))
                .collect();
            if let Some(tag) = self.elected(&middles, |p| self.nearest_triangle(p)) {
                image.insert((SURFACE, s.tag), (SURFACE, tag));
            }
        }
        // A curve's image is a curve, or — a seam of one half that the
        // other half has not got — the surface it reflects onto.
        for c in self.geometry.curves() {
            let step = (c.segments.len() / 50).max(1);
            let middles: Vec<[f64; 3]> = c
                .segments
                .iter()
                .step_by(step)
                .map(|s| {
                    let (a, b) = (nodes[s[0] as usize], nodes[s[1] as usize]);
                    plane.reflect([0, 1, 2].map(|k| 0.5 * (a[k] + b[k])))
                })
                .collect();
            let to = self
                .elected(&middles, |p| self.nearest_segment(p))
                .map(|tag| (CURVE, tag))
                .or_else(|| {
                    self.elected(&middles, |p| self.nearest_triangle(p))
                        .map(|tag| (SURFACE, tag))
                });
            if let Some(to) = to {
                image.insert((CURVE, c.tag), to);
            }
        }
        // A corner's, a corner, or the curve or the surface it lands on.
        for corner in self.geometry.corners() {
            let q = plane.reflect(nodes[corner.node as usize]);
            let to = self
                .geometry
                .corners()
                .iter()
                .map(|o| (apart(q, nodes[o.node as usize]), o.tag))
                .filter(|(d, _)| *d <= self.within)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
                .map(|(_, tag)| (CORNER, tag))
                .or_else(|| self.nearest_segment(q).map(|(_, tag)| (CURVE, tag)))
                .or_else(|| self.nearest_triangle(q).map(|(_, tag)| (SURFACE, tag)));
            if let Some(to) = to {
                image.insert((CORNER, corner.tag), to);
            }
        }
        // A pairing, where an entity's image is one of its kind: the
        // image's image is the entity itself. Two surfaces that both take
        // a third for their image are not paired with it, nor it with
        // either.
        let unpaired: Vec<(u8, i32)> = image
            .iter()
            .filter(|(e, i)| e.0 == i.0 && image.get(*i) != Some(*e))
            .map(|(e, _)| *e)
            .collect();
        for e in unpaired {
            image.remove(&e);
        }
        let surfaces = image
            .iter()
            .filter(|(e, i)| e.0 == SURFACE && e == i && self.in_plane(&plane, e.1))
            .map(|(e, _)| e.1)
            .collect();
        Some(Symmetry {
            plane,
            kind: Kind::Mirror,
            off,
            surfaces,
            image,
        })
    }

    /// Whether the rest of the model meets a flat face square: every
    /// triangle of another surface with a side in the plane stands up
    /// from it. What a half model does along the plane it was cut along —
    /// its other half is its mirror image, and the two meet smoothly only
    /// if each comes in square — and what a flat facet of a curved hull,
    /// with the whole model on one side of it too, does not.
    ///
    /// Square to within the facets' own turn: a curved surface faceted
    /// coarsely meets the plane tilted by half a facet's angle.
    fn meets_square(&self, plane: &Plane, tags: &[i32]) -> bool {
        let nodes = self.geometry.nodes();
        let in_plane = |n: u32| plane.height(nodes[n as usize]).abs() <= self.within;
        let mut met = false;
        for (k, (t, tag)) in self.triangles.iter().enumerate() {
            if tags.contains(tag) {
                continue;
            }
            let corners = self.triangle_nodes[k];
            if corners.iter().filter(|&&n| in_plane(n)).count() < 2 {
                continue;
            }
            met = true;
            let n = normal(t);
            let length = dot(n, n).sqrt();
            if length > 0.0 && (dot(n, plane.normal) / length).abs() > 0.3 {
                return false;
            }
        }
        // A face nothing meets along a side is a face of its own: square
        // to nothing, and no cut.
        met
    }

    /// The tag most of `points` are nearest, by `nearest`, when it is at
    /// least half of them.
    fn elected(
        &self,
        points: &[[f64; 3]],
        nearest: impl Fn([f64; 3]) -> Option<(f64, i32)>,
    ) -> Option<i32> {
        let mut votes: BTreeMap<i32, usize> = BTreeMap::new();
        for p in points {
            if let Some((_, tag)) = nearest(*p) {
                *votes.entry(tag).or_default() += 1;
            }
        }
        let (tag, n) = winner(&votes)?;
        (2 * n >= points.len()).then_some(tag)
    }

    /// Whether every node of surface `tag` is in the plane.
    fn in_plane(&self, plane: &Plane, tag: i32) -> bool {
        let nodes = self.geometry.nodes();
        self.geometry
            .surfaces()
            .iter()
            .filter(|s| s.tag == tag)
            .flat_map(|s| s.triangles.iter().flatten())
            .all(|&n| plane.height(nodes[n as usize]).abs() <= self.within)
    }

    /// The flat faces of the model with all of it on one side: the planes
    /// a half model could have been cut along.
    fn cuts(&self) -> Vec<Symmetry> {
        let nodes = self.geometry.nodes();
        // Each flat surface's plane, surfaces in one plane together.
        let mut groups: Vec<(Plane, Vec<i32>)> = Vec::new();
        for s in self.geometry.surfaces() {
            let corners: Vec<[[f64; 3]; 3]> = s
                .triangles
                .iter()
                .map(|t| t.map(|n| nodes[n as usize]))
                .collect();
            let Some(largest) = corners
                .iter()
                .max_by(|a, b| triangle_area(a).total_cmp(&triangle_area(b)))
            else {
                continue;
            };
            let Some(plane) = Plane::new(largest[0], normal(largest)) else {
                continue;
            };
            if !corners
                .iter()
                .flatten()
                .all(|p| plane.height(*p).abs() <= self.within)
            {
                continue;
            }
            match groups
                .iter_mut()
                .find(|(p, _)| p.same(&plane, self.within, self.span))
            {
                Some((_, tags)) => tags.push(s.tag),
                None => groups.push((plane, vec![s.tag])),
            }
        }
        groups
            .into_iter()
            .filter(|(plane, _)| {
                let above = self.points.iter().any(|p| plane.height(*p) > self.within);
                let below = self.points.iter().any(|p| plane.height(*p) < -self.within);
                above != below
            })
            .filter(|(plane, tags)| self.meets_square(plane, tags))
            .map(|(plane, surfaces)| {
                // In the plane, and so its own image; nothing else has one.
                let mut image = BTreeMap::new();
                let flat = |points: Vec<u32>| {
                    points
                        .iter()
                        .all(|&n| plane.height(nodes[n as usize]).abs() <= self.within)
                };
                for s in self.geometry.surfaces() {
                    if flat(s.triangles.iter().flatten().copied().collect()) {
                        image.insert((SURFACE, s.tag), (SURFACE, s.tag));
                    }
                }
                for c in self.geometry.curves() {
                    if flat(c.segments.iter().flatten().copied().collect()) {
                        image.insert((CURVE, c.tag), (CURVE, c.tag));
                    }
                }
                for c in self.geometry.corners() {
                    if flat(vec![c.node]) {
                        image.insert((CORNER, c.tag), (CORNER, c.tag));
                    }
                }
                Symmetry {
                    plane,
                    kind: Kind::Cut,
                    off: 0.0,
                    surfaces,
                    image,
                }
            })
            .collect()
    }
}

/// The tag with the most votes, the lowest first among equals, and how
/// many.
fn winner(votes: &BTreeMap<i32, usize>) -> Option<(i32, usize)> {
    votes
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map(|(t, n)| (*t, *n))
}

/// A uniform grid of boxes, for asking which things may be near a point.
struct Grid {
    lo: [f64; 3],
    size: f64,
    n: [usize; 3],
    cells: Vec<Vec<u32>>,
}

impl Grid {
    fn of(lo: [f64; 3], hi: [f64; 3], boxes: Vec<([f64; 3], [f64; 3])>) -> Grid {
        let longest = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f64, f64::max);
        // About as many cells along the longest side as the cube root of
        // the count, times two: a few things a cell.
        let along = ((boxes.len() as f64).cbrt() * 2.0).clamp(1.0, 128.0);
        let size = (longest / along).max(1e-300);
        let n = [0, 1, 2].map(|k| (((hi[k] - lo[k]) / size).floor() as usize + 1).min(256));
        let mut cells = vec![Vec::new(); n[0] * n[1] * n[2]];
        let mut grid = Grid {
            lo,
            size,
            n,
            cells: Vec::new(),
        };
        for (k, (a, b)) in boxes.iter().enumerate() {
            let (from, to) = (grid.cell(*a), grid.cell(*b));
            for i in from[0]..=to[0] {
                for j in from[1]..=to[1] {
                    for l in from[2]..=to[2] {
                        cells[grid.index([i, j, l])].push(k as u32);
                    }
                }
            }
        }
        grid.cells = cells;
        grid
    }

    fn cell(&self, p: [f64; 3]) -> [usize; 3] {
        [0, 1, 2].map(|k| {
            let x = ((p[k] - self.lo[k]) / self.size).floor();
            if x.is_nan() || x < 0.0 {
                0
            } else {
                (x as usize).min(self.n[k] - 1)
            }
        })
    }

    fn index(&self, c: [usize; 3]) -> usize {
        (c[2] * self.n[1] + c[1]) * self.n[0] + c[0]
    }

    /// Everything whose box may be within `r` of `p`, perhaps more than
    /// once.
    fn near(&self, p: [f64; 3], r: f64) -> impl Iterator<Item = usize> + '_ {
        let from = self.cell(p.map(|x| x - r));
        let to = self.cell(p.map(|x| x + r));
        // A point beyond the grid by more than `r` is near nothing in it.
        let outside = (0..3)
            .any(|k| p[k] + r < self.lo[k] || p[k] - r > self.lo[k] + self.size * self.n[k] as f64);
        let (from, to) = if outside {
            ([1; 3], [0; 3])
        } else {
            (from, to)
        };
        (from[2]..=to[2]).flat_map(move |l| {
            (from[1]..=to[1]).flat_map(move |j| {
                (from[0]..=to[0]).flat_map(move |i| {
                    self.cells[self.index([i, j, l])]
                        .iter()
                        .map(|&k| k as usize)
                })
            })
        })
    }
}

fn bounds<const N: usize>(points: &[[f64; 3]; N]) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in points {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

/// The eigenvalues of a symmetric 3×3 matrix and their unit vectors, by
/// Jacobi's rotations.
fn eigen(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..64 {
        let off = a[0][1].abs() + a[0][2].abs() + a[1][2].abs();
        let scale = a[0][0].abs() + a[1][1].abs() + a[2][2].abs();
        if off <= 1e-15 * scale.max(1e-300) {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q].abs() < 1e-300 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let t = if theta == 0.0 { 1.0 } else { t };
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            // A ← Jᵀ A J, with J the rotation in the (p, q) plane.
            for row in a.iter_mut() {
                let (akp, akq) = (row[p], row[q]);
                row[p] = c * akp - s * akq;
                row[q] = s * akp + c * akq;
            }
            let (rp, rq) = (a[p], a[q]);
            for k in 0..3 {
                a[p][k] = c * rp[k] - s * rq[k];
                a[q][k] = s * rp[k] + c * rq[k];
            }
            for row in v.iter_mut() {
                let (vp, vq) = (row[p], row[q]);
                row[p] = c * vp - s * vq;
                row[q] = s * vp + c * vq;
            }
        }
    }
    let values = [a[0][0], a[1][1], a[2][2]];
    let vectors = [0, 1, 2].map(|k| [v[0][k], v[1][k], v[2][k]]);
    (values, vectors)
}

fn triangle_area(t: &[[f64; 3]; 3]) -> f64 {
    let n = normal(t);
    0.5 * dot(n, n).sqrt()
}

/// A triangle's normal, as long as twice its area.
fn normal(t: &[[f64; 3]; 3]) -> [f64; 3] {
    let (a, b) = (minus(t[1], t[0]), minus(t[2], t[0]));
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn centroid(t: &[[f64; 3]; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0)
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reflection_twice_is_where_it_started() {
        let plane = Plane::new([1.0, 2.0, 3.0], [1.0, 1.0, 0.0]).unwrap();
        let p = [0.3, -4.0, 7.0];
        let q = plane.reflect(p);
        assert!((plane.height(q) + plane.height(p)).abs() < 1e-12);
        let back = plane.reflect(q);
        assert!(apart(back, p) < 1e-12);
        assert!(plane.height(plane.onto(p)).abs() < 1e-12);
    }

    #[test]
    fn the_eigenvectors_of_a_tilted_spread() {
        // Spread four times along (1, 1, 0), once along the others.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let u = [s, s, 0.0];
        let mut m = [[0.0; 3]; 3];
        for i in 0..3 {
            m[i][i] = 1.0;
            for j in 0..3 {
                m[i][j] += 3.0 * u[i] * u[j];
            }
        }
        let (values, vectors) = eigen(m);
        let k = (0..3)
            .max_by(|&a, &b| values[a].total_cmp(&values[b]))
            .unwrap();
        assert!((values[k] - 4.0).abs() < 1e-12, "{values:?}");
        assert!(
            (dot(vectors[k], u).abs() - 1.0).abs() < 1e-12,
            "{vectors:?}"
        );
    }
}
