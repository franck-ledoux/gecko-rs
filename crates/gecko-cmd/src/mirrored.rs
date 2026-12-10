//! Planes of symmetry: finding them on the model, showing them, mirroring
//! the block structure across one, and making it — and its mesh —
//! symmetric about one.
//!
//! The planes come from the geometry: see [`gecko_geom::symmetry`]. A
//! command names a plane by a point and a normal, never by its number in
//! a list: the list depends on the tolerance it was drawn up with, and a
//! script has to mean the same plane whenever it is run. Lua and the page
//! turn a number into the plane before they send it.
//!
//! What the geometry says about a plane decides what the blocks mirrored
//! across it are classified on. Across a **mirror** of the model, each
//! image cell goes on the image of what its cell is on. Across a **cut**,
//! the images are where there is no model — the other half, to be loaded
//! after — and go on nothing; the cells in the plane that were on the cut
//! surface are inside the model now, and come off it.

use gecko_core::{CellId, Pairing, Reflection};
use gecko_geom::symmetry::{self, Kind};
use gecko_geom::{Model, Plane, Symmetry, SURFACE};

use crate::{overlays, GivenPlane, On, Outcome, Session, SessionError};

/// How near the plane a node has to be to be taken as in it, as a share
/// of the model's size, when nobody says: a node put on the cut surface is
/// in it to rounding, and one placed by hand next to it is meant to be.
pub const IN_PLANE: f64 = 1e-3;

/// The colors the planes shown are drawn in, one each, in turn.
const COLORS: [[u8; 3]; 6] = [
    [235, 130, 40],
    [60, 140, 225],
    [80, 180, 95],
    [205, 85, 170],
    [210, 185, 45],
    [130, 105, 225],
];

/// How see-through a plane shown is: a tint, not a wall.
const ALPHA: f64 = 0.14;

/// How far a plane's sheet reaches past the model, and how round its
/// corners are, as shares of the model's extent in it.
const MARGIN: f64 = 0.08;
const ROUND: f64 = 0.1;

/// How many straight pieces each round corner is drawn with.
const ARC: usize = 8;

/// A color taken `share` of the way to white: the outline and the section
/// are the sheet's own color, lighter, so they read against it.
fn lighter(c: [u8; 3], share: f64) -> [u8; 3] {
    c.map(|x| (f64::from(x) + share * (255.0 - f64::from(x))).round() as u8)
}

/// A rounded rectangle from `lo` to `hi` in a plane's own two coordinates,
/// corners of radius `r`, as the points round it in order.
fn rounded(lo: [f64; 2], hi: [f64; 2], r: f64) -> Vec<[f64; 2]> {
    let centres = [
        ([hi[0] - r, hi[1] - r], 0.0),
        ([lo[0] + r, hi[1] - r], 0.5),
        ([lo[0] + r, lo[1] + r], 1.0),
        ([hi[0] - r, lo[1] + r], 1.5),
    ];
    let mut round = Vec::with_capacity(4 * (ARC + 1));
    for (c, from) in centres {
        for i in 0..=ARC {
            let a = std::f64::consts::PI * (from + 0.5 * i as f64 / ARC as f64);
            round.push([c[0] + r * a.cos(), c[1] + r * a.sin()]);
        }
    }
    round
}

/// Where a triangle crosses the plane `n · x = d`, as a segment: none when
/// it is on one side, touches it at a point, or lies in it.
fn crossing(t: [[f64; 3]; 3], n: [f64; 3], d: f64, eps: f64) -> Option<[[f64; 3]; 2]> {
    let h = t.map(|p| n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - d);
    let mut at: Vec<[f64; 3]> = Vec::with_capacity(3);
    for i in 0..3 {
        if h[i].abs() <= eps {
            at.push(t[i]);
        }
    }
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        if (h[i] > eps && h[j] < -eps) || (h[i] < -eps && h[j] > eps) {
            let s = h[i] / (h[i] - h[j]);
            at.push([0, 1, 2].map(|k| t[i][k] + s * (t[j][k] - t[i][k])));
        }
    }
    (at.len() == 2).then(|| [at[0], at[1]])
}

/// A plane shown, as drawn: its color, its sheet, outline and section, and
/// where its name goes.
pub(crate) struct PlaneDrawn {
    pub color: [u8; 3],
    pub drawn: overlays::Drawn,
    pub label: [f64; 3],
}

fn bad(why: String) -> SessionError {
    SessionError::Unplaceable(why)
}

fn reflection(plane: &GivenPlane) -> Result<Reflection, SessionError> {
    Reflection::new(plane.point, plane.normal).ok_or_else(|| {
        bad(format!(
            "a plane needs a point and a normal of some length, not {:?} and {:?}",
            plane.point, plane.normal
        ))
    })
}

/// A plane in a message: where it passes and which way it faces.
fn said(r: &Reflection) -> String {
    let round = |p: [f64; 3]| {
        p.map(|x| {
            let x = (x * 1e6).round() / 1e6;
            if x == 0.0 {
                "0".to_string()
            } else {
                format!("{x}")
            }
        })
        .join(", ")
    };
    format!(
        "the plane through ({}) square to ({})",
        round(r.point),
        round(r.normal)
    )
}

/// A length in a message: three figures.
fn short(x: f64) -> String {
    if (1e-3..1e4).contains(&x.abs()) {
        format!("{}", (x * 1e3).round() / 1e3)
    } else {
        format!("{x:.2e}")
    }
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

impl Session {
    /// The box the model fills: its geometry's, or its blocks' when there
    /// is no geometry.
    fn the_box(&self) -> Option<([f64; 3], [f64; 3])> {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut any = false;
        let mut take = |p: [f64; 3]| {
            any = true;
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        };
        match self.geometry.as_deref() {
            Some(g) if !g.nodes().is_empty() => g.nodes().iter().for_each(|p| take(*p)),
            _ => self.blocking.nodes().for_each(|(_, p)| take(p)),
        }
        any.then_some((lo, hi))
    }

    /// How big the model is, corner to corner: what a share is a share of.
    fn size(&self) -> f64 {
        self.the_box()
            .map_or(1.0, |(lo, hi)| apart(lo, hi).max(1e-300))
    }

    /// The planes of symmetry of the geometry: its mirrors, then its cuts.
    /// `share` is how far a reflected node may be from the model, as a
    /// share of its size. None without a geometry.
    pub fn symmetry_planes(&self, share: f64) -> Vec<Symmetry> {
        let Some(geometry) = self.geometry.as_ref() else {
            return Vec::new();
        };
        let key = (std::sync::Arc::as_ptr(geometry) as usize, share.to_bits());
        if let Some((at, bits, found)) = self.planes_found.borrow().as_ref() {
            if (*at, *bits) == key {
                return found.clone();
            }
        }
        let found = symmetry::planes(geometry, share);
        *self.planes_found.borrow_mut() = Some((key.0, key.1, found.clone()));
        found
    }

    /// The planes of symmetry, for a client: each numbered from 1, what it
    /// is, where, how far off the model it is as a share of the model's
    /// size, and the surfaces in it. `share` as for
    /// [`symmetry_planes`](Self::symmetry_planes), the default when none.
    pub fn planes_json(&self, share: Option<f64>) -> String {
        let share = share
            .filter(|x| x.is_finite() && *x >= 0.0)
            .unwrap_or(symmetry::TOLERANCE);
        let size = self.size();
        let list: Vec<serde_json::Value> = self
            .symmetry_planes(share)
            .iter()
            .enumerate()
            .map(|(k, s)| {
                serde_json::json!({
                    "number": k + 1,
                    "kind": s.kind,
                    "point": s.plane.point,
                    "normal": s.plane.normal,
                    "off": s.off / size,
                    "surfaces": s.surfaces,
                })
            })
            .collect();
        serde_json::Value::Array(list).to_string()
    }

    /// What the geometry makes of a plane: a mirror of it, a cut of it, or
    /// nothing — and nothing without a geometry.
    fn plane_on_model(&self, r: &Reflection) -> Option<Symmetry> {
        let geometry = self.geometry.as_deref()?;
        let plane = Plane::new(r.point, r.normal)?;
        let found = self.symmetry_planes(symmetry::TOLERANCE);
        let size = self.size();
        found
            .into_iter()
            .find(|s| s.plane.same(&plane, symmetry::TOLERANCE * size, size))
            .or_else(|| symmetry::about(geometry, plane, symmetry::TOLERANCE))
    }

    /// See [`Command::ShowPlanes`](crate::Command::ShowPlanes).
    pub(crate) fn show_planes(&mut self, planes: Vec<GivenPlane>) -> Result<Outcome, SessionError> {
        for p in &planes {
            reflection(p)?;
        }
        let n = planes.len();
        self.planes_shown = planes;
        self.overlay_generation += 1;
        Ok(Outcome {
            script: None,
            message: if n == 0 {
                "no plane shown".to_string()
            } else {
                format!("{n} plane{} shown", plural(n))
            },
            view_changed: true,
        })
    }

    /// The planes shown, drawn: each a see-through sheet a little larger
    /// than the model, with round corners and an outline, and where it cuts
    /// the model drawn bright — the section the two halves meet along. The
    /// section is the drawing's `threads`; its label goes at `label`.
    pub(crate) fn plane_drawings(&self) -> Vec<PlaneDrawn> {
        let Some((lo, hi)) = self.the_box() else {
            return Vec::new();
        };
        let middle = [0, 1, 2].map(|k| 0.5 * (lo[k] + hi[k]));
        let size = apart(lo, hi).max(1e-9);
        let box_corners: Vec<[f64; 3]> = (0..8)
            .map(|i| [0, 1, 2].map(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] }))
            .collect();
        let geometry = self.geometry.as_deref();
        self.planes_shown
            .iter()
            .enumerate()
            .filter_map(|(k, p)| {
                let r = reflection(p).ok()?;
                let n = r.normal;
                // Two directions in the plane, square to each other.
                let least = (0..3)
                    .min_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
                    .unwrap_or(0);
                let mut axis = [0.0; 3];
                axis[least] = 1.0;
                let cross = |a: [f64; 3], b: [f64; 3]| {
                    [
                        a[1] * b[2] - a[2] * b[1],
                        a[2] * b[0] - a[0] * b[2],
                        a[0] * b[1] - a[1] * b[0],
                    ]
                };
                let u = cross(n, axis);
                let length = apart(u, [0.0; 3]);
                let u = u.map(|x| x / length);
                let v = cross(n, u);
                let c = r.onto(middle);
                let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                // The model's extent in the plane: its box's corners, seen
                // square to it.
                let mut low = [f64::INFINITY; 2];
                let mut high = [f64::NEG_INFINITY; 2];
                for q in &box_corners {
                    let w = [0, 1, 2].map(|i| q[i] - c[i]);
                    for (j, e) in [u, v].into_iter().enumerate() {
                        low[j] = low[j].min(dot(w, e));
                        high[j] = high[j].max(dot(w, e));
                    }
                }
                let reach = (high[0] - low[0]).max(high[1] - low[1]).max(1e-3 * size);
                for j in 0..2 {
                    low[j] -= MARGIN * reach;
                    high[j] += MARGIN * reach;
                }
                let radius = ROUND * (high[0] - low[0]).min(high[1] - low[1]);
                let at = |a: [f64; 2]| [0, 1, 2].map(|i| c[i] + a[0] * u[i] + a[1] * v[i]);
                let rim: Vec<[f64; 3]> = rounded(low, high, radius).into_iter().map(at).collect();
                let centre = at([0.5 * (low[0] + high[0]), 0.5 * (low[1] + high[1])]);
                let color = COLORS[k % COLORS.len()];
                let triangles: Vec<[[f64; 3]; 3]> = (0..rim.len())
                    .map(|i| [centre, rim[i], rim[(i + 1) % rim.len()]])
                    .collect();
                let lines: Vec<[[f64; 3]; 2]> = (0..rim.len())
                    .map(|i| [rim[i], rim[(i + 1) % rim.len()]])
                    .collect();
                // The section: every triangle of the model the plane runs
                // through, cut by it.
                let mut section = Vec::new();
                if let Some(g) = geometry {
                    let nodes = g.nodes();
                    let d = dot(n, r.point);
                    let eps = 1e-9 * size;
                    for s in g.surfaces() {
                        for t in &s.triangles {
                            let t = t.map(|i| nodes[i as usize]);
                            if let Some(cut) = crossing(t, n, d, eps) {
                                section.push(cut);
                            }
                        }
                    }
                }
                // The label at the sheet's corner highest up the screen's
                // up, y.
                let label = [
                    at([low[0], low[1]]),
                    at([high[0], low[1]]),
                    at([high[0], high[1]]),
                    at([low[0], high[1]]),
                ]
                .into_iter()
                .max_by(|a, b| (a[1] - 1e-9 * a[0]).total_cmp(&(b[1] - 1e-9 * b[0])))
                .unwrap_or(centre);
                let drawn = overlays::Drawn {
                    colors: vec![color; triangles.len()],
                    triangles,
                    line_colors: vec![lighter(color, 0.35); lines.len()],
                    lines,
                    thread_colors: vec![lighter(color, 0.45); section.len()],
                    threads: section,
                    blocks: Vec::new(),
                    edges: Vec::new(),
                    cells: 0,
                    segments: 0,
                };
                Some(PlaneDrawn {
                    color,
                    drawn,
                    label,
                })
            })
            .collect()
    }

    /// How see-through the planes are drawn.
    pub(crate) fn plane_alpha() -> f64 {
        ALPHA
    }

    /// See [`Command::Mirror`](crate::Command::Mirror).
    pub(crate) fn mirror(
        &mut self,
        plane: GivenPlane,
        tolerance: Option<f64>,
    ) -> Result<Outcome, SessionError> {
        let r = reflection(&plane)?;
        let share = tolerance.unwrap_or(IN_PLANE);
        if share.is_nan() || share < 0.0 || !share.is_finite() {
            return Err(bad(format!(
                "a tolerance is a share of the model's size, not {share}"
            )));
        }
        let on_model = self.plane_on_model(&r);
        let done = self.blocking.mirror(&r, share * self.size())?;

        // What each image is on.
        let image = |on: Option<On>| -> Option<On> {
            let s = on_model.as_ref()?;
            let (dim, tag) = s.image((on?.dim, on?.tag))?;
            Some(On { dim, tag })
        };
        // In the plane, on what only the plane's own surfaces bound — the
        // surfaces, and the seams and corners between them: inside the
        // model now. A curve the plane shares with the rest of the model,
        // where the vehicle stands on it, is still on the model.
        let geometry = self.geometry.clone();
        let in_plane_surface = |on: Option<On>| -> bool {
            let (Some(on), Some(s), Some(g)) = (on, on_model.as_ref(), geometry.as_deref()) else {
                return false;
            };
            if s.kind == Kind::Mirror {
                return on.dim == SURFACE && s.surfaces.contains(&on.tag);
            }
            let mut surfaces = g
                .containing(on.dim, on.tag)
                .iter()
                .filter(|e| e.0 == SURFACE)
                .peekable();
            surfaces.peek().is_some() && surfaces.all(|e| s.surfaces.contains(&e.1))
        };
        let mut placed = 0;
        let mut freed = 0;
        for &(n, m) in &done.pairing.nodes {
            let on = self.blocking.node_class(n);
            if n == m {
                if in_plane_surface(on) {
                    self.blocking.set_node_class(n, None)?;
                    freed += 1;
                }
                continue;
            }
            let to = image(on);
            if to.is_some() {
                placed += 1;
            }
            self.blocking.set_node_class(m, to)?;
        }
        for &(e, f) in &done.pairing.edges {
            if e != f {
                let to = image(self.blocking.edge_class(e));
                self.blocking.set_edge_class(f, to)?;
            } else if in_plane_surface(self.blocking.edge_class(e)) {
                self.blocking.set_edge_class(e, None)?;
            }
        }
        for &(a, b) in &done.pairing.faces {
            if a != b {
                let to = image(self.blocking.face_class(a));
                self.blocking.set_face_class(b, to)?;
            } else if in_plane_surface(self.blocking.face_class(a)) {
                self.blocking.set_face_class(a, None)?;
            }
        }
        // The images are where they belong, classified or not: nothing
        // nearby is to pull them anywhere.
        self.left_free = done.made.clone();

        let blocks = done.pairing.blocks.len();
        let mut message = format!(
            "mirrored across {}: {blocks} block{} made, {} node{} in the plane shared",
            said(&r),
            plural(blocks),
            done.in_plane,
            plural(done.in_plane),
        );
        if done.glued > 0 {
            message.push_str(&format!(
                ", {} face{} glued along it",
                done.glued,
                plural(done.glued)
            ));
        }
        match on_model.as_ref().map(|s| s.kind) {
            Some(Kind::Mirror) => message.push_str(&format!(
                "; the images on the model's mirror image of what their cells are on — {placed} \
                 node{} placed",
                plural(placed)
            )),
            Some(Kind::Cut) => {
                message.push_str("; the images on nothing: the model stops at this plane");
                if freed > 0 {
                    message.push_str(&format!(
                        ", and the {freed} node{} on the plane's own surfaces and seams are inside \
                         now, on nothing",
                        plural(freed)
                    ));
                }
            }
            None if self.geometry.is_some() => message
                .push_str("; the images on nothing: the model is not symmetric about this plane"),
            None => {}
        }
        Ok(Outcome {
            script: None,
            message,
            view_changed: true,
        })
    }

    /// See [`Command::Symmetrize`](crate::Command::Symmetrize).
    pub(crate) fn symmetrize(&mut self, plane: GivenPlane) -> Result<Outcome, SessionError> {
        let r = reflection(&plane)?;
        let pairing = self.blocking.mirror_pairing(&r)?;
        let on_model = self.plane_on_model(&r);
        let size = self.size();

        // What the nodes are on has to be symmetric already: a node on one
        // thing and its image on what is not that thing's image cannot be
        // moved to be each other's mirror and stay on both.
        let image = |on: On| -> Option<On> {
            let (dim, tag) = on_model.as_ref()?.image((on.dim, on.tag))?;
            Some(On { dim, tag })
        };
        let name = |on: Option<On>| match on {
            None => "nothing".to_string(),
            Some(on) => format!(
                "{} {}",
                ["corner", "curve", "surface"][on.dim.min(2) as usize],
                on.tag
            ),
        };
        //
        // Except what the model has no image of: across the plane a half
        // model was cut along there is no model, and a node on it with its
        // image on nothing is as symmetric as that model lets it be.
        let unmatched = |on: On| on_model.is_some() && image(on).is_none();
        for &(n, m) in &pairing.nodes {
            let (a, b) = (self.blocking.node_class(n), self.blocking.node_class(m));
            let fine = match (a, b) {
                (None, None) => true,
                (Some(a), Some(_)) if n == m => image(a) == Some(a) || unmatched(a),
                (Some(a), Some(b)) => image(a) == Some(b),
                (Some(x), None) | (None, Some(x)) => unmatched(x),
            };
            if !fine {
                let why = if on_model.is_none() && (a.is_some() || b.is_some()) {
                    "; the model is not symmetric about this plane, so nothing on it has an image"
                } else {
                    ""
                };
                return Err(bad(if n == m {
                    format!(
                        "node {n} is in the plane and on {}, which is not its own image across \
                         it{why}",
                        name(a)
                    )
                } else {
                    format!(
                        "node {n} is on {} and its image, node {m}, on {}: not each other's \
                         image across the plane{why}",
                        name(a),
                        name(b)
                    )
                }));
            }
        }

        // Where each node goes.
        let within = 1e-9 * size;
        let land = |on: Option<On>, p: [f64; 3]| -> [f64; 3] {
            match (on, self.geometry.as_deref()) {
                (Some(on), Some(g)) => Model::new(g, &self.composites)
                    .project(on.dim, on.tag, p)
                    .unwrap_or(p),
                _ => p,
            }
        };
        let mut moves: Vec<(CellId, [f64; 3])> = Vec::new();
        let mut in_plane = 0;
        for &(n, m) in &pairing.nodes {
            let p = self.blocking.position(n).expect("a live node");
            let q = self.blocking.position(m).expect("a live node");
            let on = self.blocking.node_class(n);
            let (fn_, fm) = (self.blocking.is_frozen(n), self.blocking.is_frozen(m));
            if n == m {
                in_plane += 1;
                let to = r.onto(land(on, r.onto(p)));
                if fn_ {
                    if apart(to, p) > within {
                        return Err(bad(format!(
                            "node {n} is frozen off the plane it would have to be in: thaw it"
                        )));
                    }
                    continue;
                }
                moves.push((n, to));
                continue;
            }
            match (fn_, fm) {
                (true, true) => {
                    if apart(r.reflect(p), q) > within {
                        return Err(bad(format!(
                            "nodes {n} and {m} are each other's image, both frozen, and not \
                             mirror images of each other: thaw one"
                        )));
                    }
                }
                (true, false) => moves.push((m, r.reflect(p))),
                (false, true) => moves.push((n, r.reflect(q))),
                (false, false) => {
                    // Put onto the model from whichever of the two is on it.
                    let (lead, other, at, its) = match (on, self.blocking.node_class(m)) {
                        (None, Some(theirs)) => (m, n, q, Some(theirs)),
                        _ => (n, m, p, on),
                    };
                    let there = if lead == n { q } else { p };
                    let half = [0, 1, 2].map(|k| 0.5 * (at[k] + r.reflect(there)[k]));
                    let half = land(its, half);
                    moves.push((lead, half));
                    moves.push((other, r.reflect(half)));
                }
            }
        }
        let mut largest: f64 = 0.0;
        for (n, to) in &moves {
            let was = self.blocking.position(*n).expect("a live node");
            largest = largest.max(apart(was, *to));
            self.blocking.set_position(*n, *to)?;
        }

        let (alike, graded) = self.symmetric_edges(&pairing)?;

        let pairs = pairing.nodes.len() - in_plane;
        let moved = if largest <= 1e-12 * size {
            "nothing had to move".to_string()
        } else {
            format!(
                "the farthest moved {}, {:.3}% of the model",
                short(largest),
                100.0 * largest / size
            )
        };
        let mut message = format!(
            "made symmetric about {}: {pairs} pair{} of nodes and {in_plane} in the plane; {moved}",
            said(&r),
            plural(pairs),
        );
        if alike > 0 {
            message.push_str(&format!(
                "; {alike} edge{} given the segments of {}",
                plural(alike),
                if alike == 1 {
                    "its image"
                } else {
                    "their images"
                }
            ));
        }
        if graded > 0 {
            message.push_str(&format!(
                "; {graded} edge{} graded as {}",
                plural(graded),
                if graded == 1 {
                    "its image is"
                } else {
                    "their images are"
                }
            ));
        }
        Ok(Outcome {
            script: None,
            message,
            view_changed: true,
        })
    }

    /// Each edge and its image cut alike, and graded alike: the larger of
    /// their segment counts, and the grading one of them has. How many
    /// edges had their count changed, and how many their grading.
    fn symmetric_edges(&mut self, pairing: &Pairing) -> Result<(usize, usize), SessionError> {
        let node_image = |n: CellId| {
            pairing
                .nodes
                .iter()
                .find_map(|&(a, b)| (a == n).then_some(b).or((b == n).then_some(a)))
                .unwrap_or(n)
        };
        let segments: std::collections::HashMap<CellId, u32> = self
            .blocking
            .edges_in_full()
            .map(|(e, _, s, _)| (e, s))
            .collect();
        let mut alike = 0;
        let mut graded = 0;
        for &(e, f) in &pairing.edges {
            let mapped = |g: Option<(CellId, gecko_core::Grading)>| {
                g.map(|(from, how)| (node_image(from), how))
            };
            let (ge, gf) = (self.blocking.edge_grading(e), self.blocking.edge_grading(f));
            if e == f {
                // Across the plane, ends swapped: graded from either end, it
                // is not its own image. In the plane, it is, however graded.
                let crosses = ge.is_some_and(|(from, _)| node_image(from) != from);
                if crosses {
                    return Err(bad(format!(
                        "edge {e} crosses the plane and is graded from one end: it cannot be \
                         its own image — take its grading off"
                    )));
                }
                continue;
            }
            match (ge, gf) {
                (Some(_), Some(_)) if mapped(ge) != gf => {
                    return Err(bad(format!(
                        "edges {e} and {f} are each other's image and graded differently: \
                         grade them alike, or take one's grading off"
                    )))
                }
                (Some(_), None) => {
                    self.blocking.set_edge_grading(f, mapped(ge))?;
                    graded += 1;
                }
                (None, Some(_)) => {
                    self.blocking.set_edge_grading(e, mapped(gf))?;
                    graded += 1;
                }
                _ => {}
            }
            let (se, sf) = (segments[&e], segments[&f]);
            if se != sf {
                let n = se.max(sf);
                let short = if se < sf { e } else { f };
                self.blocking.set_sheet_segments(short, n)?;
                alike += 1;
            }
        }
        Ok((alike, graded))
    }

    /// See [`Command::SymmetrizeMesh`](crate::Command::SymmetrizeMesh).
    pub(crate) fn symmetrize_mesh(&mut self, plane: GivenPlane) -> Result<Outcome, SessionError> {
        let r = reflection(&plane)?;
        if self.mesh.is_none() {
            return Err(bad(
                "there is no mesh to make symmetric: mesh the blocking first".to_string(),
            ));
        }
        let pairing = self.blocking.mirror_pairing(&r)?;
        let mesh = self.mesh.as_mut().expect("just checked");
        let moved = pairing.symmetrize_mesh(mesh, &r).map_err(bad)?;
        self.mesh_generation += 1;
        Ok(Outcome {
            script: None,
            message: format!(
                "the mesh made symmetric about {}: {moved} node{} and their images placed",
                said(&r),
                plural(moved)
            ),
            view_changed: false,
        })
    }
}
