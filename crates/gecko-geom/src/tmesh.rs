//! A planar surface cut into quadrangles along its medial axis: a template
//! laid on each piece of it, and a whole number given to every side so that
//! the quadrangles meet side to side.
//!
//! The four templates are those of "Robust quad meshing of 2D planar domains
//! using the medial axis", by the colour of the piece: two quadrangles along
//! a green one, three round the diagonal of a red one, one in a corner,
//! three round a rounded end. A side of one can run along several of its
//! neighbour's: a **T-mesh**.
//!
//! [`TMesh::quantized`] then says how many quadrangles of the mesh go along
//! each side, none being allowed. Opposite sides of a quadrangle must have
//! as many, so numbers change by **strips**: rows of quadrangles from
//! boundary to boundary, or closing on themselves, with one more or one less
//! on each side they cross. From nothing at all, strips are added until the
//! surface keeps its shape —
//!
//! - every half of it, between the axis and the boundary, at least one
//!   wide, so that no two rings of the boundary come together;
//! - every stretch of boundary between two corners at least one long;
//! - every ring of it at least three
//!
//! — which the paper proves can always be done on these templates, and then
//! added and taken as long as that brings the lengths nearer to those asked
//! for.

use std::cmp::Ordering;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

use crate::medial::{Joint, Kind, MedialAxis};

type V = [f64; 3];

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TMeshError {
    #[error("surface {surface} could not be given whole numbers: no row of quadrangles passes where {what} needs one")]
    NoStrip { surface: i32, what: &'static str },
    #[error("surface {surface}: the quadrangles do not make a mesh of it: {why}")]
    Broken { surface: i32, why: String },
    #[error("{0}")]
    OutOfRange(&'static str),
}

fn dist(a: V, b: V) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}
fn between(a: V, b: V, s: f64) -> V {
    [0, 1, 2].map(|k| a[k] + s * (b[k] - a[k]))
}

/// A side of a quadrangle of the T-mesh, or a piece of one.
#[derive(Clone, Debug)]
pub struct Edge {
    pub ends: [usize; 2],
    pub boundary: bool,
}

/// What is at least so long, whatever the lengths asked for.
#[derive(Clone, Debug)]
struct Least {
    edges: Vec<usize>,
    by: i64,
    what: &'static str,
}

#[derive(Clone, Debug)]
pub struct TMesh {
    pub surface: i32,
    pub points: Vec<V>,
    /// The points in a corner of the boundary: one quadrangle there.
    pub corners: Vec<usize>,
    pub edges: Vec<Edge>,
    /// Four sides each, going round as the surface does: the edges along
    /// each in order, and whether each is gone along from its first end.
    pub faces: Vec<[Vec<(usize, bool)>; 4]>,
    pub kinds: Vec<Kind>,
    /// How many rings the boundary has.
    pub rings: usize,
    least: Vec<Least>,
    /// What had better be so long too, if a strip can make it: see
    /// [`TMesh::keep`].
    better: Vec<Least>,
    /// The points of the boundary told apart, in the order they were given.
    marks: Vec<usize>,
}

/// The mesh the whole numbers give.
#[derive(Clone, Debug)]
pub struct QuadMesh {
    pub points: Vec<V>,
    pub on_boundary: Vec<bool>,
    pub quads: Vec<[usize; 4]>,
    /// The points in a corner of the boundary.
    pub corners: Vec<usize>,
    /// The point each mark of the T-mesh came to: none if another has it.
    pub marks: Vec<Option<usize>>,
}

/// The T-mesh being laid.
struct Laying {
    mesh: TMesh,
    /// The edges of the piece being laid, and those along the radii, which
    /// the pieces on both sides share.
    by_ends: HashMap<(usize, usize), usize>,
    radial: HashMap<(usize, usize), usize>,
    vertex: Vec<usize>,
    foot: Vec<usize>,
    /// Along each radius, from its vertex, at what share of it: the points
    /// of the templates on its two sides.
    on_radius: Vec<Vec<(f64, usize)>>,
}

impl Laying {
    fn point(&mut self, at: V) -> usize {
        self.mesh.points.push(at);
        self.mesh.points.len() - 1
    }

    fn edge(&mut self, a: usize, b: usize, boundary: bool) -> Vec<(usize, bool)> {
        if let Some(&e) = self.by_ends.get(&(b, a)) {
            return vec![(e, false)];
        }
        let e = self.mesh.edges.len();
        self.mesh.edges.push(Edge {
            ends: [a, b],
            boundary,
        });
        self.by_ends.insert((a, b), e);
        vec![(e, true)]
    }

    /// The edges along a radius between two of its points.
    fn along(&mut self, r: usize, vertex: usize, from: usize, to: usize) -> Vec<(usize, bool)> {
        let mut line = vec![self.vertex[vertex]];
        line.extend(self.on_radius[r].iter().map(|(_, p)| *p));
        line.push(self.foot[r]);
        let place = |p: usize| line.iter().position(|q| *q == p).expect("on its radius");
        let (i, j) = (place(from), place(to));
        let mut out = Vec::new();
        if i < j {
            for w in line[i..=j].windows(2) {
                out.push((self.radius_edge(w[0], w[1]), true));
            }
        } else {
            for w in line[j..=i].windows(2).rev() {
                out.push((self.radius_edge(w[0], w[1]), false));
            }
        }
        out
    }

    /// Always from the vertex outwards, so asked for the same way by both
    /// sides.
    fn radius_edge(&mut self, a: usize, b: usize) -> usize {
        if let Some(&e) = self.radial.get(&(a, b)) {
            return e;
        }
        self.mesh.edges.push(Edge {
            ends: [a, b],
            boundary: false,
        });
        self.radial.insert((a, b), self.mesh.edges.len() - 1);
        self.mesh.edges.len() - 1
    }

    fn face(&mut self, kind: Kind, sides: [Vec<(usize, bool)>; 4]) {
        self.mesh.faces.push(sides);
        self.mesh.kinds.push(kind);
    }
}

impl TMesh {
    /// A template on each piece of the axis.
    pub fn of(axis: &MedialAxis) -> TMesh {
        let mut to = Laying {
            mesh: TMesh {
                surface: axis.surface,
                points: Vec::new(),
                corners: Vec::new(),
                edges: Vec::new(),
                faces: Vec::new(),
                kinds: Vec::new(),
                rings: axis.boundary.len(),
                least: Vec::new(),
                better: Vec::new(),
                marks: Vec::new(),
            },
            by_ends: HashMap::new(),
            radial: HashMap::new(),
            vertex: Vec::new(),
            foot: Vec::new(),
            on_radius: vec![Vec::new(); axis.radii.len()],
        };
        if axis.pieces.is_empty() {
            return TMesh::disk(axis, to);
        }
        to.vertex = axis.vertices.iter().map(|p| to.point(*p)).collect();
        to.foot = axis.radii.iter().map(|r| to.point(r.foot)).collect();

        // Each piece from its end or from its smaller circle to the larger.
        struct Laid {
            kind: Kind,
            from: Joint,
            vertex: usize,
            left: usize,
            right: usize,
            /// The template's points on the two radii of `vertex`.
            tees: [usize; 2],
        }
        let length = |r: usize| dist(axis.vertices[axis.radii[r].vertex], axis.radii[r].foot);
        let turned = |j: &Joint| match *j {
            Joint::At {
                vertex,
                left,
                right,
            } => Joint::At {
                vertex,
                left: right,
                right: left,
            },
            Joint::End(p) => Joint::End(p),
        };
        let mut laid = Vec::new();
        for piece in &axis.pieces {
            let [a, b] = &piece.joints;
            let back = match (a, b) {
                (_, Joint::End(_)) => true,
                (Joint::End(_), _) => false,
                (Joint::At { left: a, .. }, Joint::At { left: b, .. }) => {
                    piece.kind == Kind::Diagonal && length(*a) > length(*b)
                }
            };
            let (a, b) = if back {
                (turned(b), turned(a))
            } else {
                (a.clone(), b.clone())
            };
            let Joint::At {
                vertex,
                left,
                right,
            } = b
            else {
                unreachable!("a piece has one end at most");
            };
            let mut tees = [usize::MAX; 2];
            // A diagonal's are as far from the boundary as its smaller
            // circle, a rounded end's half way.
            let share = match (piece.kind, &a) {
                (Kind::Diagonal, Joint::At { left: l, .. }) => {
                    Some((1.0 - length(*l) / length(left)).clamp(0.05, 0.95))
                }
                (Kind::Round, _) => Some(0.5),
                _ => None,
            };
            if let Some(s) = share {
                for (tee, r) in tees.iter_mut().zip([left, right]) {
                    *tee = to.point(between(axis.vertices[vertex], axis.radii[r].foot, s));
                    to.on_radius[r].push((s, *tee));
                }
            }
            laid.push(Laid {
                kind: piece.kind,
                from: a,
                vertex,
                left,
                right,
                tees,
            });
        }
        for on in &mut to.on_radius {
            on.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }

        for l in laid {
            // Two pieces between the same two vertices have an edge each.
            to.by_ends.clear();
            let (v, m) = (l.vertex, to.vertex[l.vertex]);
            let (fl, fr) = (to.foot[l.left], to.foot[l.right]);
            let [tl, tr] = l.tees;
            match (l.kind, l.from) {
                (
                    Kind::Along | Kind::Diagonal,
                    Joint::At {
                        vertex: u,
                        left,
                        right,
                    },
                ) => {
                    let n = to.vertex[u];
                    let (gl, gr) = (to.foot[left], to.foot[right]);
                    // Feet and vertex of the smaller end, and where the two
                    // outer quadrangles end at the larger.
                    let (el, er) = if l.kind == Kind::Along {
                        (m, m)
                    } else {
                        (tl, tr)
                    };
                    let sides = [
                        to.edge(n, el, false),
                        to.along(l.left, v, el, fl),
                        to.edge(fl, gl, true),
                        to.along(left, u, gl, n),
                    ];
                    to.face(l.kind, sides);
                    let sides = [
                        to.edge(er, n, false),
                        to.along(right, u, n, gr),
                        to.edge(gr, fr, true),
                        to.along(l.right, v, fr, er),
                    ];
                    to.face(l.kind, sides);
                    if l.kind == Kind::Diagonal {
                        let sides = [
                            to.edge(n, tr, false),
                            to.along(l.right, v, tr, m),
                            to.along(l.left, v, m, tl),
                            to.edge(tl, n, false),
                        ];
                        to.face(l.kind, sides);
                    }
                }
                (Kind::Round, Joint::End(p)) => {
                    let arc = to.point(p);
                    let c = to.point(between(p, axis.vertices[v], 0.5));
                    let sides = [
                        to.edge(c, tr, false),
                        to.along(l.right, v, tr, m),
                        to.along(l.left, v, m, tl),
                        to.edge(tl, c, false),
                    ];
                    to.face(l.kind, sides);
                    let sides = [
                        to.edge(arc, fr, true),
                        to.along(l.right, v, fr, tr),
                        to.edge(tr, c, false),
                        to.edge(c, arc, false),
                    ];
                    to.face(l.kind, sides);
                    let sides = [
                        to.edge(arc, c, false),
                        to.edge(c, tl, false),
                        to.along(l.left, v, tl, fl),
                        to.edge(fl, arc, true),
                    ];
                    to.face(l.kind, sides);
                    // Or the middle of the arc would be a corner.
                    let spoke = to.by_ends[&(c, arc)];
                    to.mesh.least.push(Least {
                        edges: vec![spoke],
                        by: 1,
                        what: "a rounded end",
                    });
                }
                (_, Joint::End(p)) => {
                    let k = to.point(p);
                    to.mesh.corners.push(k);
                    let sides = [
                        to.edge(k, fr, true),
                        to.along(l.right, v, fr, m),
                        to.along(l.left, v, m, fl),
                        to.edge(fl, k, true),
                    ];
                    to.face(l.kind, sides);
                }
                (_, Joint::At { .. }) => unreachable!("only the end of a branch is of those"),
            }
        }
        for (r, radius) in axis.radii.iter().enumerate() {
            let (m, f) = (to.vertex[radius.vertex], to.foot[r]);
            let edges = to.along(r, radius.vertex, m, f);
            to.mesh.least.push(Least {
                edges: edges.into_iter().map(|e| e.0).collect(),
                by: 1,
                what: "half of the surface",
            });
        }
        to.mesh.keep_the_boundary();
        to.mesh
    }

    /// With one circle for an axis: a square in the middle, and four
    /// quadrangles round it.
    fn disk(axis: &MedialAxis, mut to: Laying) -> TMesh {
        let ring = &axis.boundary[0];
        let mut at = vec![0.0];
        for k in 0..ring.len() {
            at.push(at[k] + dist(ring[k], ring[(k + 1) % ring.len()]));
        }
        let centre = axis.ends[0].0;
        let total = at[ring.len()];
        let (mut out, mut inn) = (Vec::new(), Vec::new());
        for q in 0..4 {
            let want = total * q as f64 / 4.0;
            let k = at.partition_point(|x| *x <= want) - 1;
            let p = between(
                ring[k],
                ring[(k + 1) % ring.len()],
                (want - at[k]) / (at[k + 1] - at[k]),
            );
            out.push(to.point(p));
            inn.push(to.point(between(centre, p, 0.5)));
        }
        let middle = [0, 1, 2, 3].map(|k| to.edge(inn[k], inn[(k + 1) % 4], false));
        to.face(Kind::Round, middle);
        for k in 0..4 {
            let j = (k + 1) % 4;
            let sides = [
                to.edge(out[k], out[j], true),
                to.edge(out[j], inn[j], false),
                to.edge(inn[j], inn[k], false),
                to.edge(inn[k], out[k], false),
            ];
            to.face(Kind::Round, sides);
        }
        for k in 0..4 {
            let edge = |a, b| to.by_ends.get(&(a, b)).or_else(|| to.by_ends.get(&(b, a)));
            let j = (k + 1) % 4;
            for e in [edge(out[k], inn[k]), edge(inn[k], inn[j])] {
                to.mesh.least.extend(e.map(|e| Least {
                    edges: vec![*e],
                    by: 1,
                    what: "a disk",
                }));
            }
        }
        to.mesh
    }

    /// Tell these points of the boundary apart, each moved to a place: the
    /// corners turning in, which the templates know nothing of. Each stretch
    /// of boundary between two of them, or one and a corner turning out, is
    /// made one long where it can be, and a ring with none of either four.
    pub fn keep(&mut self, marks: &[(usize, V)]) {
        for (p, at) in marks {
            self.points[*p] = *at;
            self.marks.push(*p);
        }
        let apart: BTreeSet<usize> = self.corners.iter().chain(&self.marks).copied().collect();
        for mut ring in self.boundary() {
            let Some(first) = ring.iter().position(|(p, _)| apart.contains(p)) else {
                self.better.push(Least {
                    edges: ring.into_iter().map(|(_, e)| e).collect(),
                    by: 4,
                    what: "a ring of the boundary",
                });
                continue;
            };
            ring.rotate_left(first);
            let mut stretches: Vec<Vec<usize>> = Vec::new();
            for (p, e) in ring {
                if apart.contains(&p) {
                    stretches.push(Vec::new());
                }
                stretches.last_mut().expect("starts at one").push(e);
            }
            self.better.extend(stretches.into_iter().map(|edges| Least {
                edges,
                by: 1,
                what: "the boundary between two corners",
            }));
        }
    }

    /// A point put on an edge of the boundary that `from` is an end of: the
    /// point, the edge from there to it, and the one after.
    pub(crate) fn split(&mut self, edge: usize, from: usize, at: V) -> (usize, usize, usize) {
        let p = self.points.len();
        self.points.push(at);
        let [a, b] = self.edges[edge].ends;
        let boundary = self.edges[edge].boundary;
        let new = self.edges.len();
        self.edges[edge].ends = [a, p];
        self.edges.push(Edge {
            ends: [p, b],
            boundary,
        });
        for side in self.faces.iter_mut().flatten() {
            if let Some(k) = side.iter().position(|(e, _)| *e == edge) {
                let along = side[k].1;
                side.insert(if along { k + 1 } else { k }, (new, along));
            }
        }
        for least in self.least.iter_mut().chain(&mut self.better) {
            if least.edges.contains(&edge) {
                least.edges.push(new);
            }
        }
        if from == a {
            (p, edge, new)
        } else {
            (p, new, edge)
        }
    }

    /// The points told apart, in the order they were given.
    pub(crate) fn marks(&self) -> &[usize] {
        &self.marks
    }

    /// Tell one more apart, where it is.
    pub(crate) fn mark(&mut self, point: usize) {
        self.marks.push(point);
    }

    /// At least one side of the mesh along these edges, whatever the rest.
    pub(crate) fn never_nothing(&mut self, edges: Vec<usize>) {
        self.least.push(Least {
            edges,
            by: 1,
            what: "the boundary between two corners",
        });
    }

    /// The edges of several as one, numbered on from each to the next, to
    /// be given whole numbers together: each link is the same stretch of
    /// boundary seen from two of them, with as many along it on both sides.
    /// That is what a quadrangle is, its two other sides being nothing long.
    pub(crate) fn linked(parts: &[&TMesh], links: &[[Vec<usize>; 2]]) -> TMesh {
        let mut out = TMesh {
            surface: 0,
            points: Vec::new(),
            corners: Vec::new(),
            edges: Vec::new(),
            faces: Vec::new(),
            kinds: Vec::new(),
            rings: 0,
            least: Vec::new(),
            better: Vec::new(),
            marks: Vec::new(),
        };
        for part in parts {
            let (first, point) = (out.edges.len(), out.points.len());
            let moved = |l: &Least| Least {
                edges: l.edges.iter().map(|e| e + first).collect(),
                ..l.clone()
            };
            out.points.extend(&part.points);
            out.edges.extend(part.edges.iter().map(|e| Edge {
                ends: e.ends.map(|p| p + point),
                boundary: e.boundary,
            }));
            let sides = part.faces.iter();
            out.faces.extend(sides.map(|f| {
                let on = |k: usize| f[k].iter().map(|(e, along)| (e + first, *along)).collect();
                [on(0), on(1), on(2), on(3)]
            }));
            out.least.extend(part.least.iter().map(moved));
            out.better.extend(part.better.iter().map(moved));
        }
        for [a, b] in links {
            let side = |edges: &[usize]| edges.iter().map(|e| (*e, true)).collect();
            out.faces.push([side(a), Vec::new(), side(b), Vec::new()]);
        }
        out
    }

    /// The boundary, ring by ring, the surface on its left: each point of it
    /// and the edge from there to the next.
    pub fn boundary(&self) -> Vec<Vec<(usize, usize)>> {
        let mut next = std::collections::BTreeMap::new();
        for f in &self.faces {
            for &(e, along) in f.iter().flatten() {
                if self.edges[e].boundary {
                    let [a, b] = self.edges[e].ends;
                    let (a, b) = if along { (a, b) } else { (b, a) };
                    next.insert(a, (b, e));
                }
            }
        }
        let mut out = Vec::new();
        while let Some((&start, _)) = next.first_key_value() {
            let (mut ring, mut at) = (Vec::new(), start);
            while let Some((to, e)) = next.remove(&at) {
                ring.push((at, e));
                at = to;
            }
            out.push(ring);
        }
        out
    }

    /// Each ring of the boundary at least three long, and each stretch of
    /// it between two corners one.
    fn keep_the_boundary(&mut self) {
        let corners: BTreeSet<usize> = self.corners.iter().copied().collect();
        for mut ring in self.boundary() {
            let first = ring.iter().position(|(p, _)| corners.contains(p));
            ring.rotate_left(first.unwrap_or(0));
            self.least.push(Least {
                edges: ring.iter().map(|(_, e)| *e).collect(),
                by: 3,
                what: "a ring of the boundary",
            });
            let mut stretches: Vec<Vec<usize>> = Vec::new();
            for (p, e) in ring {
                if corners.contains(&p) {
                    stretches.push(Vec::new());
                }
                if let Some(s) = stretches.last_mut() {
                    s.push(e);
                }
            }
            self.least.extend(stretches.into_iter().map(|edges| Least {
                edges,
                by: 1,
                what: "the boundary between two corners",
            }));
        }
    }

    /// How many sides of the mesh go along each edge, each about `size`
    /// long.
    pub fn quantized(&self, size: f64) -> Result<Vec<i64>, TMeshError> {
        if !(size > 0.0 && size.is_finite()) {
            return Err(TMeshError::OutOfRange("the size must be more than zero"));
        }
        let want: Vec<f64> = self
            .edges
            .iter()
            .map(|e| dist(self.points[e.ends[0]], self.points[e.ends[1]]) / size)
            .collect();
        self.nearest_to(want)
            .map_err(|(_, what)| TMeshError::NoStrip {
                surface: self.surface,
                what,
            })
    }

    /// How many go along each edge, as near to `want` as can be; or an edge
    /// of what no strip makes long enough, and what that is.
    pub(crate) fn nearest_to(&self, want: Vec<f64>) -> Result<Vec<i64>, (usize, &'static str)> {
        let mut q = Quantizing::of(self, want);
        // Over several surfaces that close up, a strip can run into another
        // that goes round for ever: what is left then is made long enough by
        // taking from what has more, once there is some.
        let mut left: Vec<usize> = (0..self.least.len()).collect();
        while !left.is_empty() {
            let before = left.len();
            left.retain(|&c| {
                let by = self.least[c].by;
                while q.long(c) < by && q.lengthen(c, true) {}
                q.long(c) < by
            });
            if left.len() == before {
                left.retain(|&c| {
                    let by = self.least[c].by;
                    while q.long(c) < by && q.lengthen(c, false) {}
                    q.long(c) < by
                });
            }
            if left.len() == before {
                let least = &self.least[left[0]];
                return Err((least.edges[0], least.what));
            }
        }
        for c in self.least.len()..self.least.len() + self.better.len() {
            while q.long(c) < q.least[c].by && q.lengthen(c, true) {}
        }
        q.improve();
        Ok(q.x)
    }

    /// The mesh with sides about `size` long, or the nearest under it there
    /// is, and the size it has.
    ///
    /// Asked for long sides, the shape of the surface is kept and no more:
    /// two quadrangles can end up on the same points. Shorter ones are then
    /// asked for, a little at a time.
    pub fn meshed(&self, size: f64) -> Result<(QuadMesh, f64), TMeshError> {
        if size.is_nan() {
            return Err(TMeshError::OutOfRange("the size must be more than zero"));
        }
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in &self.points {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        // Longer than the surface is the same as that long.
        let mut size = size.min(dist(lo, hi));
        let mut tries = 0;
        loop {
            match self.mesh(&self.quantized(size)?) {
                Err(TMeshError::Broken { .. }) if tries < 40 => {
                    tries += 1;
                    size *= 0.85;
                }
                done => return done.map(|m| (m.without_doublets(), size)),
            }
        }
    }

    /// Whether opposite sides have as many, and the shape is kept.
    pub fn is_quantized_by(&self, x: &[i64]) -> bool {
        let long = |s: &[(usize, bool)]| s.iter().map(|e| x[e.0]).sum::<i64>();
        x.iter().all(|x| *x >= 0)
            && self
                .faces
                .iter()
                .all(|f| long(&f[0]) == long(&f[2]) && long(&f[1]) == long(&f[3]))
            && self
                .least
                .iter()
                .all(|l| l.edges.iter().map(|e| x[*e]).sum::<i64>() >= l.by)
    }

    /// The mesh: a grid in each quadrangle, and what is no length long made
    /// one point.
    pub fn mesh(&self, x: &[i64]) -> Result<QuadMesh, TMeshError> {
        // Points of the edges, then of the insides; then those that are one.
        let mut points = self.points.clone();
        let mut boundary: Vec<bool> = vec![false; points.len()];
        let mut on_edge: Vec<Vec<usize>> = Vec::with_capacity(self.edges.len());
        let mut same: Vec<(usize, usize)> = Vec::new();
        for (e, n) in self.edges.iter().zip(x) {
            let [a, b] = e.ends;
            let mut line = vec![a];
            for i in 1..*n {
                points.push(between(points[a], points[b], i as f64 / *n as f64));
                line.push(points.len() - 1);
            }
            if *n == 0 {
                same.push((a, b));
            }
            line.push(b);
            boundary.resize(points.len(), e.boundary);
            if e.boundary {
                boundary[a] = true;
                boundary[b] = true;
            }
            on_edge.push(line);
        }
        let side = |s: &[(usize, bool)]| {
            let mut out: Vec<usize> = Vec::new();
            for &(e, along) in s {
                let mut line = on_edge[e].clone();
                if !along {
                    line.reverse();
                }
                if x[e] == 0 {
                    // Both its ends are one point: any will do.
                    line.truncate(1);
                }
                if !out.is_empty() {
                    out.pop();
                }
                out.extend(line);
            }
            out
        };
        let mut quads = Vec::new();
        for f in &self.faces {
            let [s, e, n, w] = [0, 1, 2, 3].map(|k| side(&f[k]));
            let (n, w): (Vec<usize>, Vec<usize>) =
                (n.into_iter().rev().collect(), w.into_iter().rev().collect());
            let (nu, nv) = (s.len() - 1, e.len() - 1);
            if nu == 0 {
                same.extend(w.iter().copied().zip(e.iter().copied()));
            }
            if nv == 0 {
                same.extend(s.iter().copied().zip(n.iter().copied()));
            }
            if nu == 0 || nv == 0 {
                continue;
            }
            let mut grid = vec![vec![0; nv + 1]; nu + 1];
            for (i, column) in grid.iter_mut().enumerate() {
                for (j, at) in column.iter_mut().enumerate() {
                    *at = if j == 0 {
                        s[i]
                    } else if j == nv {
                        n[i]
                    } else if i == 0 {
                        w[j]
                    } else if i == nu {
                        e[j]
                    } else {
                        let (u, v) = (i as f64 / nu as f64, j as f64 / nv as f64);
                        let p = |i: usize| points[i];
                        let along = between(p(s[i]), p(n[i]), v);
                        let across = between(p(w[j]), p(e[j]), u);
                        let corner = between(
                            between(p(s[0]), p(s[nu]), u),
                            between(p(n[0]), p(n[nu]), u),
                            v,
                        );
                        let at = [0, 1, 2].map(|k| along[k] + across[k] - corner[k]);
                        points.push(at);
                        points.len() - 1
                    };
                }
            }
            // The four corners of the face can have been named by either end
            // of an edge no length long.
            same.extend([(s[0], w[0]), (s[nu], e[0]), (n[0], w[nv]), (n[nu], e[nv])]);
            for i in 0..nu {
                for j in 0..nv {
                    quads.push([
                        grid[i][j],
                        grid[i + 1][j],
                        grid[i + 1][j + 1],
                        grid[i][j + 1],
                    ]);
                }
            }
        }
        boundary.resize(points.len(), false);

        let mut one: Vec<usize> = (0..points.len()).collect();
        fn root(one: &mut [usize], mut i: usize) -> usize {
            while one[i] != i {
                one[i] = one[one[i]];
                i = one[i];
            }
            i
        }
        for (a, b) in same {
            let (a, b) = (root(&mut one, a), root(&mut one, b));
            one[a.max(b)] = a.min(b);
        }
        // Where several are one: in the corner, if one is, or at the one on
        // the boundary nearest the middle of those there, or in the middle.
        let corners: BTreeSet<usize> = self.corners.iter().copied().collect();
        let marks: BTreeSet<usize> = self.marks.iter().copied().collect();
        let rank = |i: usize| {
            if corners.contains(&i) {
                3
            } else if marks.contains(&i) {
                2
            } else {
                usize::from(boundary[i])
            }
        };
        let mut groups: HashMap<usize, (usize, usize, V)> = HashMap::new();
        for (i, p) in points.iter().enumerate() {
            let g = groups.entry(root(&mut one, i)).or_insert((0, 0, [0.0; 3]));
            if rank(i) > g.0 {
                *g = (rank(i), 0, [0.0; 3]);
            }
            if rank(i) == g.0 {
                g.1 += 1;
                for (sum, x) in g.2.iter_mut().zip(p) {
                    *sum += x;
                }
            }
        }
        let mut nearest: HashMap<usize, (f64, V)> = HashMap::new();
        for (i, p) in points.iter().enumerate() {
            let r = root(&mut one, i);
            let (best, n, sum) = groups[&r];
            if best == 0 || rank(i) < best {
                continue;
            }
            let off = dist(*p, sum.map(|x| x / n as f64));
            if nearest.get(&r).is_none_or(|b| off < b.0) {
                nearest.insert(r, (off, *p));
            }
        }
        let mut out = QuadMesh {
            points: Vec::new(),
            on_boundary: Vec::new(),
            quads: Vec::new(),
            corners: Vec::new(),
            marks: Vec::new(),
        };
        let mut number: HashMap<usize, usize> = HashMap::new();
        for q in quads {
            out.quads.push(q.map(|i| {
                let r = root(&mut one, i);
                *number.entry(r).or_insert_with(|| {
                    let (rank, n, sum) = groups[&r];
                    let middle = sum.map(|x| x / n as f64);
                    out.points.push(nearest.get(&r).map_or(middle, |b| b.1));
                    out.on_boundary.push(rank > 0);
                    if rank == 3 {
                        out.corners.push(out.points.len() - 1);
                    }
                    out.points.len() - 1
                })
            }));
        }
        let mut taken: BTreeSet<usize> = out.corners.iter().copied().collect();
        out.marks = self
            .marks
            .iter()
            .map(|m| {
                let at = number.get(&root(&mut one, *m)).copied();
                at.filter(|at| taken.insert(*at))
            })
            .collect();
        match out.flaw(self.rings, self.corners.len()) {
            None => Ok(out),
            Some(why) => Err(TMeshError::Broken {
                surface: self.surface,
                why,
            }),
        }
    }
}

impl QuadMesh {
    /// With no point inside between two quadrangles only. They share two
    /// sides in a row there, so one of them is flat or turned in wherever
    /// the point is: they are made one. Two red pieces whose larger circles
    /// are the same give one.
    pub(crate) fn without_doublets(mut self) -> QuadMesh {
        loop {
            let mut round = vec![Vec::new(); self.points.len()];
            for (q, quad) in self.quads.iter().enumerate() {
                for p in quad {
                    round[*p].push(q);
                }
            }
            let found = (0..self.points.len()).find_map(|m| {
                let [p, q] = round[m][..] else {
                    return None;
                };
                if self.on_boundary[m] {
                    return None;
                }
                let from = |q: usize| {
                    let quad = self.quads[q];
                    let k = quad.iter().position(|i| *i == m).expect("round it");
                    [1, 2, 3].map(|d| quad[(k + d) % 4])
                };
                let ([a, far, b], [_, other, _]) = (from(p), from(q));
                (far != other).then_some((m, p, q, [a, far, b, other]))
            });
            let Some((m, p, q, one)) = found else {
                return self;
            };
            self.quads[p] = one;
            self.quads.remove(q);
            // The points after it are numbered one less.
            self.points.remove(m);
            self.on_boundary.remove(m);
            let less = |i: &mut usize| *i -= usize::from(*i > m);
            self.quads.iter_mut().flatten().for_each(less);
            self.corners.iter_mut().for_each(less);
            self.marks.iter_mut().flatten().for_each(less);
        }
    }

    /// What keeps it from being a mesh of a surface in one piece with so
    /// many rings and corners.
    fn flaw(&self, rings: usize, corners: usize) -> Option<String> {
        let mut sides: HashMap<(usize, usize), usize> = HashMap::new();
        for q in &self.quads {
            for k in 0..4 {
                if (k + 1..4).any(|j| q[j] == q[k]) {
                    return Some("a quadrangle has one point twice".into());
                }
                *sides.entry((q[k], q[(k + 1) % 4])).or_default() += 1;
            }
        }
        if sides.values().any(|n| *n > 1) {
            return Some("a side has two quadrangles on one hand".into());
        }
        let inside = sides.keys().filter(|(a, b)| sides.contains_key(&(*b, *a)));
        let inside = inside.count() / 2;
        let edges = sides.len() - inside;
        // Round the boundary, which goes through each point once.
        let mut next: HashMap<usize, usize> = HashMap::new();
        for &(a, b) in sides.keys() {
            if !sides.contains_key(&(b, a)) {
                if !self.on_boundary[a] {
                    return Some("a side is open inside the surface".into());
                }
                if next.insert(a, b).is_some() {
                    return Some("its boundary touches itself".into());
                }
            }
        }
        let mut found = 0;
        while let Some(&start) = next.keys().next() {
            let mut at = start;
            while let Some(to) = next.remove(&at) {
                at = to;
            }
            found += 1;
        }
        if found != rings {
            return Some(format!("it has {found} rings for {rings}"));
        }
        let euler = self.points.len() as i64 - edges as i64 + self.quads.len() as i64;
        if euler != 2 - rings as i64 {
            return Some(format!("its Euler number is {euler}"));
        }
        if self.corners.len() != corners {
            return Some("two corners came together".into());
        }
        None
    }

    /// How many points inside have so many quadrangles round them, other
    /// than four; and on the boundary, other than two or, in a corner, one.
    pub fn irregular(&self) -> (usize, usize) {
        let mut round = vec![0; self.points.len()];
        for q in &self.quads {
            for i in q {
                round[*i] += 1;
            }
        }
        let corner: BTreeSet<usize> = self.corners.iter().copied().collect();
        let (mut inside, mut boundary) = (0, 0);
        for (i, n) in round.iter().enumerate() {
            if !self.on_boundary[i] {
                inside += usize::from(*n != 4);
            } else {
                boundary += usize::from(*n != if corner.contains(&i) { 1 } else { 2 });
            }
        }
        (inside, boundary)
    }
}

/// Whole numbers on their way to the lengths wanted.
struct Quantizing<'a> {
    mesh: &'a TMesh,
    want: Vec<f64>,
    x: Vec<i64>,
    /// The faces each edge is a side of, and which.
    on: Vec<Vec<(usize, usize)>>,
    /// What each edge must help to keep long.
    keeps: Vec<Vec<usize>>,
    /// What must be kept long, then what had better be.
    least: Vec<&'a Least>,
}

/// One more, or one less, across `edge` on the way into a face of it: the
/// first or the second it is a side of.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    edge: usize,
    more: bool,
    into: usize,
}

struct Reached(f64, usize);
impl PartialEq for Reached {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Reached {}
impl PartialOrd for Reached {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Reached {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

impl<'a> Quantizing<'a> {
    fn of(mesh: &'a TMesh, want: Vec<f64>) -> Quantizing<'a> {
        let mut on = vec![Vec::new(); mesh.edges.len()];
        for (f, sides) in mesh.faces.iter().enumerate() {
            for (k, side) in sides.iter().enumerate() {
                for (e, _) in side {
                    on[*e].push((f, k));
                }
            }
        }
        let mut keeps = vec![Vec::new(); mesh.edges.len()];
        let least: Vec<&Least> = mesh.least.iter().chain(&mesh.better).collect();
        for (c, l) in least.iter().enumerate() {
            for e in &l.edges {
                keeps[*e].push(c);
            }
        }
        Quantizing {
            x: vec![0; mesh.edges.len()],
            mesh,
            want,
            on,
            keeps,
            least,
        }
    }

    fn long(&self, c: usize) -> i64 {
        self.least[c].edges.iter().map(|e| self.x[*e]).sum()
    }

    /// What one more or one less on an edge adds to the sum of the squares
    /// of what each is off by.
    fn cost(&self, e: usize, more: bool) -> f64 {
        let off = self.x[e] as f64 - self.want[e];
        if more {
            1.0 + 2.0 * off
        } else {
            1.0 - 2.0 * off
        }
    }

    /// Whether an edge can have one less, as far as it alone can tell.
    fn can_shrink(&self, e: usize) -> bool {
        self.x[e] > 0
            && self.keeps[e]
                .iter()
                .all(|c| self.long(*c) > self.least[*c].by)
    }

    /// The cheapest way on from `start` to the boundary, or round to the
    /// same edge again: the edges crossed after it.
    fn way(&self, start: State, only_more: bool) -> Option<(Vec<(usize, bool)>, bool)> {
        let number = |s: State| s.edge * 4 + usize::from(s.more) * 2 + s.into;
        let state = |n: usize| State {
            edge: n / 4,
            more: n & 2 != 0,
            into: n & 1,
        };
        let n = self.x.len() * 4;
        let (mut best, mut from) = (vec![f64::INFINITY; n], vec![usize::MAX; n]);
        let mut heap = BinaryHeap::new();
        let first = number(start);
        best[first] = 0.0;
        heap.push(Reached(0.0, first));
        let mut done: Option<(f64, usize, Option<usize>)> = None;
        while let Some(Reached(d, at)) = heap.pop() {
            if done.as_ref().is_some_and(|b| b.0 <= d) {
                break;
            }
            if d > best[at] {
                continue;
            }
            let s = state(at);
            let Some(&(f, k)) = self.on[s.edge].get(s.into) else {
                continue;
            };
            let sides = &self.mesh.faces[f];
            let far = (k + 2) % 4;
            let over = sides[far].iter().map(|(e, _)| (*e, s.more, far));
            let beside = sides[k].iter().map(|(e, _)| (*e, !s.more, k));
            let beside = beside.filter(|(e, _, _)| *e != s.edge);
            for (e, more, side) in over.chain(beside) {
                // Back where it began by the side it left from is not once
                // round: it goes through, and crosses it twice.
                let back = self.on[e].get(start.into) == Some(&(f, side));
                if e == start.edge && !(back && more == start.more) {
                    // Round to where it began, from its other side.
                    if more == start.more && done.as_ref().is_none_or(|b| d < b.0) {
                        done = Some((d, at, None));
                    }
                    continue;
                }
                if !more && (only_more || !self.can_shrink(e)) {
                    continue;
                }
                // Into the face on its other side.
                let into = self.on[e].iter().position(|o| *o != (f, side));
                let d = d + self.cost(e, more).max(1e-3);
                match into {
                    None => {
                        if done.as_ref().is_none_or(|b| d < b.0) {
                            done = Some((d, at, Some(e * 2 + usize::from(more))));
                        }
                    }
                    Some(into) => {
                        let to = number(State {
                            edge: e,
                            more,
                            into,
                        });
                        if d < best[to] {
                            best[to] = d;
                            from[to] = at;
                            heap.push(Reached(d, to));
                        }
                    }
                }
            }
        }
        let (_, mut at, last) = done?;
        let mut out: Vec<(usize, bool)> = last.map(|l| (l / 2, l % 2 == 1)).into_iter().collect();
        while at != first {
            let s = state(at);
            out.push((s.edge, s.more));
            at = from[at];
        }
        Some((out, last.is_none()))
    }

    /// A strip with one more, or one less, on `edge`: every edge it crosses.
    fn strip(&self, edge: usize, more: bool, only_more: bool) -> Option<Vec<(usize, bool)>> {
        let into = |into| State { edge, more, into };
        let (mut out, round) = self.way(into(0), only_more)?;
        out.push((edge, more));
        if !round && self.on[edge].len() > 1 {
            let (rest, round) = self.way(into(1), only_more)?;
            if round {
                // Once round is the whole strip.
                out = rest;
                out.push((edge, more));
            } else {
                out.extend(rest);
            }
        }
        Some(out)
    }

    /// Follow a strip if every number stays allowed; `better`, if that also
    /// brings the lengths nearer.
    fn follow(&mut self, strip: &[(usize, bool)], better: bool) -> bool {
        let mut by: HashMap<usize, i64> = HashMap::new();
        for (e, more) in strip {
            *by.entry(*e).or_default() += if *more { 1 } else { -1 };
        }
        let gain: f64 = by
            .iter()
            .map(|(e, d)| {
                let off = self.x[*e] as f64 - self.want[*e];
                let d = *d as f64;
                d * d + 2.0 * d * off
            })
            .sum();
        if better && gain > -1e-9 {
            return false;
        }
        let met = |q: &Self, c: usize| q.long(c) >= q.least[c].by;
        let touched: BTreeSet<usize> = by
            .keys()
            .flat_map(|e| self.keeps[*e].iter().copied())
            .filter(|c| met(self, *c))
            .collect();
        for (e, d) in &by {
            self.x[*e] += d;
        }
        let good = by.keys().all(|e| self.x[*e] >= 0) && touched.iter().all(|c| met(self, *c));
        if !good {
            for (e, d) in &by {
                self.x[*e] -= d;
            }
        }
        good
    }

    /// One more along what is too short, by the strip that costs least.
    fn lengthen(&mut self, c: usize, only_more: bool) -> bool {
        let before = self.long(c);
        let mut strips: Vec<(f64, Vec<(usize, bool)>)> = self.least[c]
            .edges
            .iter()
            .filter_map(|e| self.strip(*e, true, only_more))
            .map(|s| (s.iter().map(|(e, m)| self.cost(*e, *m)).sum(), s))
            .collect();
        strips.sort_by(|a, b| a.0.total_cmp(&b.0));
        strips
            .iter()
            .any(|(_, s)| self.follow(s, false) && self.long(c) > before)
    }

    /// Strips added and taken while that brings the lengths nearer.
    fn improve(&mut self) {
        for _ in 0..200 {
            let mut order: Vec<usize> = (0..self.x.len()).collect();
            let off = |q: &Self, e: usize| (q.want[e] - q.x[e] as f64).abs();
            order.sort_by(|a, b| off(self, *b).total_cmp(&off(self, *a)).then(a.cmp(b)));
            let mut better = false;
            for e in order {
                while off(self, e) > 0.5 {
                    let more = self.want[e] > self.x[e] as f64;
                    if !more && !self.can_shrink(e) {
                        break;
                    }
                    match self.strip(e, more, false) {
                        Some(s) if self.follow(&s, true) => better = true,
                        _ => break,
                    }
                }
            }
            if !better {
                return;
            }
        }
    }
}
