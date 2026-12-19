//! A surface blocked along its cross field, and the field shown.
//!
//! See [`gecko_geom::frame`] for how the field is made and the surface cut
//! into quadrangles along it; this lays those quadrangles as faces, tells
//! each cell what it is on, and draws the field.

use std::collections::{HashMap, HashSet};

use gecko_core::CellId;
use gecko_geom::frame::{CrossField, Layout, PointOn, SideOn};
use gecko_geom::{Composites, CORNER, CURVE, SURFACE};

use crate::{overlays, Command, On, Outcome, Session, SessionError};

/// The most cuts fitting a surface by cutting may make, each way on
/// average: a cut round a closed body can come back and call for another.
const MOST_CUTS: usize = 32;

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// How much longer the way from `a` to `b` is through `x` than straight:
/// nothing for a point on the segment.
fn detour(x: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    apart(a, x) + apart(x, b) - apart(a, b)
}

/// A singularity of three, drawn in this; of five, in the other.
const THREE: [u8; 3] = [215, 60, 50];
const FIVE: [u8; 3] = [50, 110, 215];
/// The strokes of the crosses.
const STROKE: [u8; 3] = [70, 70, 70];
/// The lines of the layout, when drawn with the field.
const LINE: [u8; 3] = [230, 140, 30];

/// The cross field shown: the surface it is of, what is drawn, and the
/// geometry it was worked out for.
#[derive(Clone, Debug)]
pub(crate) struct FieldShown {
    pub surface: i32,
    pub generation: u32,
    pub drawn: overlays::Drawn,
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// The blocks already laid along a surface's boundary: the nodes at the
/// ends of their edges along its curves, and the pairs of those an edge
/// joins, by their place in the first.
pub(crate) struct Along {
    nodes: Vec<CellId>,
    at: Vec<[f64; 3]>,
    pub(crate) joined: Vec<(usize, usize, Vec<i32>)>,
    /// The edge each of `joined` is.
    edge_of: Vec<CellId>,
    edges: HashSet<CellId>,
}

impl Along {
    /// The mean length of their sides, if there are any.
    pub(crate) fn side(&self) -> Option<f64> {
        let total: f64 = self
            .joined
            .iter()
            .map(|(i, j, _)| apart(self.at[*i], self.at[*j]))
            .sum();
        (!self.joined.is_empty()).then(|| total / self.joined.len() as f64)
    }

    /// The node each point of a layout along the boundary is, if it is
    /// where one is.
    pub(crate) fn same_as(&self, layout: &Layout, near: f64) -> Vec<Option<usize>> {
        let points = layout.points.iter().zip(&layout.on);
        points
            .map(|(x, on)| match on {
                PointOn::Surface => None,
                _ => self.at.iter().position(|y| apart(*x, *y) <= near),
            })
            .collect()
    }
}

impl Session {
    pub(crate) fn laid_along(&self, curves: &[i32]) -> Along {
        let mut along = Along {
            nodes: Vec::new(),
            at: Vec::new(),
            joined: Vec::new(),
            edge_of: Vec::new(),
            edges: HashSet::new(),
        };
        let mut index: HashMap<CellId, usize> = HashMap::new();
        for (edge, a, b, on) in self.blocking.edges() {
            let Some(On { dim: CURVE, tag }) = on else {
                continue;
            };
            let members: Vec<i32> = if Composites::is_composite(tag) {
                match self.composites.members(tag) {
                    Some((_, m)) => m.to_vec(),
                    None => continue,
                }
            } else {
                vec![tag]
            };
            if !members.iter().all(|c| curves.contains(c)) {
                continue;
            }
            let mut place = |n: CellId, along: &mut Along| -> Option<usize> {
                if let Some(&k) = index.get(&n) {
                    return Some(k);
                }
                let at = self.blocking.position(n)?;
                along.nodes.push(n);
                along.at.push(at);
                index.insert(n, along.nodes.len() - 1);
                Some(along.nodes.len() - 1)
            };
            if let (Some(i), Some(j)) = (place(a, &mut along), place(b, &mut along)) {
                along.joined.push((i, j, members));
                along.edge_of.push(edge);
                along.edges.insert(edge);
            }
        }
        along
    }

    /// The cross field of a surface of the model, or of a composite one:
    /// on all its members' triangles, as one.
    fn cross_field_of(
        &self,
        geometry: &gecko_geom::Geometry,
        surface: i32,
    ) -> Result<CrossField, SessionError> {
        let field = if Composites::is_composite(surface) {
            let members = self
                .composites
                .members(surface)
                .map(|(_, m)| m.to_vec())
                .ok_or_else(|| {
                    SessionError::BadCommand(format!("no composite surface is tagged {surface}"))
                })?;
            CrossField::of_surfaces(geometry, surface, &members)
        } else {
            CrossField::of(geometry, surface)
        };
        field.map_err(|e| SessionError::BadCommand(e.to_string()))
    }

    /// The layout of a surface, matching the blocks already along it.
    fn matched_layout(&self, field: &CrossField) -> (Result<Layout, String>, Along) {
        let along = self.laid_along(&field.patch.curves());
        let layout = Layout::matching(field, &along.at, &along.joined).map_err(|e| e.to_string());
        (layout, along)
    }

    /// A layout of a surface made as if the blocks already along it were not
    /// there, bent and cut to match them. Its points along a curve they share slide onto theirs, in
    /// order, however far; each point of theirs left over cuts the layout
    /// across, as a sheet is cut, from there to the far side; each of its
    /// own left over cuts the row of theirs it lies along through the
    /// middle, the cut carried on through whatever is joined to them. Cut
    /// by cut, until the two have the same points: the layout, the blocks
    /// along it then, and how many cuts each way.
    pub(crate) fn fitted_by_cutting(
        &mut self,
        patch: &gecko_geom::frame::Patch,
        mut layout: Layout,
    ) -> Result<(Layout, Along, usize, usize), String> {
        let curves = patch.curves();
        let near = 1e-6 * patch.span;
        let (mut own, mut theirs) = (0, 0);
        let mut came_back = false;
        loop {
            let along = self.laid_along(&curves);
            let shared: HashSet<i32> = along
                .joined
                .iter()
                .flat_map(|(_, _, m)| m.iter().copied())
                .collect();
            // The layout's points on the boundary they share: on a curve of
            // it, or a corner on one of their nodes or sides.
            let mine: Vec<usize> = (0..layout.points.len())
                .filter(|&k| {
                    let x = layout.points[k];
                    match &layout.on[k] {
                        PointOn::Curve(c) => shared.contains(c),
                        PointOn::Corner(_) => {
                            along.at.iter().any(|y| apart(*y, x) < near)
                                || along.joined.iter().any(|&(i, j, _)| {
                                    detour(x, along.at[i], along.at[j])
                                        < 1e-3 * apart(along.at[i], along.at[j])
                                })
                        }
                        PointOn::Surface => false,
                    }
                })
                .collect();
            // Their points and the layout's paired exactly where they are
            // the same: corners, and the ends of the curves.
            let mut matched_mine: HashMap<usize, usize> = HashMap::new();
            let mut matched_theirs: HashSet<usize> = HashSet::new();
            for &k in &mine {
                if let Some(n) = along
                    .at
                    .iter()
                    .position(|y| apart(*y, layout.points[k]) < near)
                {
                    if matched_theirs.insert(n) {
                        matched_mine.insert(k, n);
                    }
                }
            }
            // Their nodes on each curve, and the edges along it.
            let mut nodes_on: HashMap<i32, HashSet<usize>> = HashMap::new();
            let mut edges_on: HashMap<i32, Vec<usize>> = HashMap::new();
            for (e, &(i, j, ref members)) in along.joined.iter().enumerate() {
                if let [c] = members[..] {
                    nodes_on.entry(c).or_default().extend([i, j]);
                    edges_on.entry(c).or_default().push(e);
                }
            }
            // The layout bends to them. Along each curve they share, between
            // two points already paired, the layout's points and theirs are
            // paired in order, the layout's slid onto theirs however far:
            // their blocks are left as they are. Where they have more, the
            // pairing that slides least, and the layout cut across at the
            // rest; where the layout has more, a point of its left over
            // cuts the row of theirs it lies along in two, through the
            // middle, not where the point is, which may be close to one of
            // their sides and leave a sliver.
            let mut spare: Vec<(i32, usize)> = Vec::new();
            let mut shared_sorted: Vec<i32> = shared.iter().copied().collect();
            shared_sorted.sort_unstable();
            for &c in &shared_sorted {
                let place = |x: [f64; 3]| patch.along_curve(c, x);
                let Some(theirs_here) = nodes_on.get(&c) else {
                    continue;
                };
                let mut anchors: Vec<f64> = theirs_here
                    .iter()
                    .filter(|n| matched_theirs.contains(n))
                    .filter_map(|&n| place(along.at[n]))
                    .collect();
                anchors.sort_by(f64::total_cmp);
                let segment = |s: f64| anchors.partition_point(|a| *a < s);
                let mut a: Vec<(f64, usize)> = mine
                    .iter()
                    .filter(|k| {
                        !matched_mine.contains_key(k) && layout.on[**k] == PointOn::Curve(c)
                    })
                    .filter_map(|&k| place(layout.points[k]).map(|s| (s, k)))
                    .collect();
                let mut b: Vec<(f64, usize)> = theirs_here
                    .iter()
                    .filter(|n| !matched_theirs.contains(n))
                    .filter_map(|&n| place(along.at[n]).map(|s| (s, n)))
                    .collect();
                a.sort_by(|x, y| x.0.total_cmp(&y.0));
                b.sort_by(|x, y| x.0.total_cmp(&y.0));
                for seg in 0..=anchors.len() {
                    let a: Vec<(f64, usize)> =
                        a.iter().copied().filter(|x| segment(x.0) == seg).collect();
                    let b: Vec<(f64, usize)> =
                        b.iter().copied().filter(|x| segment(x.0) == seg).collect();
                    // The shorter list paired whole, in order, with as many
                    // of the longer: the pairing that slides least. The
                    // layout's points slide onto theirs.
                    let flip = a.len() > b.len();
                    let (few, many) = if flip { (&b, &a) } else { (&a, &b) };
                    let (m, n) = (few.len(), many.len());
                    let mut cost = vec![vec![f64::INFINITY; n + 1]; m + 1];
                    for row in cost[0].iter_mut() {
                        *row = 0.0;
                    }
                    for i in 1..=m {
                        for j in i..=n {
                            cost[i][j] = cost[i][j - 1]
                                .min(cost[i - 1][j - 1] + (few[i - 1].0 - many[j - 1].0).abs());
                        }
                    }
                    let mut left: HashSet<usize> = (0..n).collect();
                    let (mut i, mut j) = (m, n);
                    while i > 0 {
                        let paired = cost[i - 1][j - 1] + (few[i - 1].0 - many[j - 1].0).abs();
                        if j == i || (cost[i][j] - paired).abs() <= 1e-12 * (1.0 + paired) {
                            let (k, t) = if flip {
                                (many[j - 1].1, few[i - 1].1)
                            } else {
                                (few[i - 1].1, many[j - 1].1)
                            };
                            matched_mine.insert(k, t);
                            matched_theirs.insert(t);
                            layout.points[k] = along.at[t];
                            left.remove(&(j - 1));
                            i -= 1;
                        }
                        j -= 1;
                    }
                    if flip {
                        let mut left: Vec<usize> = left.into_iter().collect();
                        left.sort_unstable();
                        spare.extend(left.into_iter().map(|l| (c, many[l].1)));
                    }
                }
            }
            if own + theirs >= 2 * MOST_CUTS {
                let why = if came_back {
                    ": the cuts into the blocks next to it run round the body and come \
                     back into it, so its sides never match"
                } else {
                    ""
                };
                return Err(format!(
                    "fitting it by cutting took more than {} cuts{why}",
                    2 * MOST_CUTS
                ));
            }
            // A point of theirs the layout has not: the layout cut there.
            if let Some(n) = (0..along.at.len()).find(|n| !matched_theirs.contains(n)) {
                let x = along.at[n];
                let side = layout
                    .boundary_sides()
                    .into_iter()
                    .filter(|(_, _, c)| c.iter().any(|c| shared.contains(c)))
                    .min_by(|p, q| {
                        detour(x, layout.points[p.0], layout.points[p.1]).total_cmp(&detour(
                            x,
                            layout.points[q.0],
                            layout.points[q.1],
                        ))
                    })
                    .ok_or("no side of its layout runs along the blocks next to it")?;
                layout
                    .cut(patch, side.0, side.1, x)
                    .map_err(|e| e.to_string())?;
                own += 1;
                continue;
            }
            // A point of the layout's left over, theirs having fewer there:
            // the side of theirs it lies along cut, and the cut carried on
            // through their blocks: through the middle, or at a third if two
            // are left over along it, and so on, so that the blocks it ends
            // up in are as wide as each other. The point slides onto the
            // new node, or another, next time round.
            if let Some(&(c, k)) = spare.first() {
                let nearest = |k: usize| {
                    let side = |e: usize| {
                        let (i, j, _) = along.joined[e];
                        detour(layout.points[k], along.at[i], along.at[j])
                    };
                    let edges = edges_on.get(&c).into_iter().flatten().copied();
                    edges.min_by(|&p, &q| side(p).total_cmp(&side(q)))
                };
                let e = nearest(k).ok_or("no side of the blocks next to it to cut")?;
                let on_it = |x: &&(i32, usize)| x.0 == c && nearest(x.1) == Some(e);
                let pieces = spare.iter().filter(on_it).count() + 1;
                let raw = along.edge_of[e]
                    .get()
                    .ok_or("the side to cut has no name")?;
                self.run(Command::SplitSheet {
                    edge: raw,
                    at: 1.0 / pieces as f64,
                })
                .map_err(|e| e.to_string())?;
                theirs += 1;
                // More than one new node along it: the cut ran on round
                // the body and came back into it.
                if self.laid_along(&curves).nodes.len() > along.nodes.len() + 1 {
                    came_back = true;
                }
                continue;
            }
            // A corner of the layout's on a side of theirs: theirs cut
            // there, where the corner is.
            if let Some(&k) = mine.iter().find(|k| !matched_mine.contains_key(k)) {
                let x = layout.points[k];
                let j = (0..along.joined.len())
                    .min_by(|&p, &q| {
                        let (a, b) = (along.joined[p].0, along.joined[p].1);
                        let (c, d) = (along.joined[q].0, along.joined[q].1);
                        detour(x, along.at[a], along.at[b]).total_cmp(&detour(
                            x,
                            along.at[c],
                            along.at[d],
                        ))
                    })
                    .ok_or("no side of the blocks next to it to cut")?;
                let edge = along.edge_of[j];
                // The cut's parameter runs the way the sheet says.
                let sheet = self
                    .blocking
                    .sheet_through(edge)
                    .map_err(|e| e.to_string())?;
                let first = sheet
                    .iter()
                    .find(|s| s.edge == edge)
                    .ok_or("the side to cut is not in its own sheet")?;
                let (from, to) = (
                    self.blocking.position(first.from).unwrap_or(x),
                    self.blocking.position(first.to).unwrap_or(x),
                );
                let at = apart(x, from) / (apart(x, from) + apart(x, to)).max(f64::MIN_POSITIVE);
                let raw = edge.get().ok_or("the side to cut has no name")?;
                self.run(Command::SplitSheet {
                    edge: raw,
                    at: at.clamp(1e-3, 1.0 - 1e-3),
                })
                .map_err(|e| e.to_string())?;
                theirs += 1;
                // The node the cut made goes where the corner is.
                let before: HashSet<CellId> = along.nodes.iter().copied().collect();
                let after = self.laid_along(&curves);
                if let Some(node) = after
                    .nodes
                    .iter()
                    .zip(&after.at)
                    .filter(|(n, _)| !before.contains(n))
                    .min_by(|p, q| apart(*p.1, x).total_cmp(&apart(*q.1, x)))
                    .map(|(n, _)| *n)
                {
                    self.blocking
                        .set_position(node, x)
                        .map_err(|e| e.to_string())?;
                }
                continue;
            }
            for (k, n) in matched_mine {
                layout.fixed[k] = Some(n);
            }
            // Every side of the layout along a curve they share, between
            // two of their nodes, is one of their edges: otherwise its
            // faces would be laid beside theirs, not on them, and leave a
            // seam. Refused rather than laid so.
            let joined: HashSet<(usize, usize)> = along
                .joined
                .iter()
                .map(|&(i, j, _)| (i.min(j), i.max(j)))
                .collect();
            for (p, q, on) in layout.boundary_sides() {
                if !on.iter().all(|c| shared.contains(c)) {
                    continue;
                }
                if let (Some(i), Some(j)) = (layout.fixed[p], layout.fixed[q]) {
                    if !joined.contains(&(i.min(j), i.max(j))) {
                        return Err(format!(
                            "fitting it by cutting left a side of its own from {:?} to {:?} \
                             that is no side of the blocks next to it",
                            along.at[i], along.at[j]
                        ));
                    }
                }
            }
            return Ok((layout, along, own, theirs));
        }
    }

    /// Lay a layout as faces, on what its points and sides are on, joined to
    /// the blocks already along it: how many nodes it has, how many of its
    /// sides were there, and how many are along the boundary.
    pub(crate) fn lay(
        &mut self,
        layout: &Layout,
        along: &Along,
    ) -> Result<(usize, usize, usize), SessionError> {
        let surface = layout.surface;
        // The nodes already there: the blocks' along the boundary, and any
        // on a corner the layout has a point on.
        let mut on_corner: HashMap<i32, CellId> = HashMap::new();
        for (node, _, on, _) in self.blocking.nodes_in_full() {
            if let Some(On { dim: CORNER, tag }) = on {
                on_corner.entry(tag).or_insert(node);
            }
        }
        let existing: Vec<Option<CellId>> = layout
            .fixed
            .iter()
            .zip(&layout.on)
            .map(|(f, on)| {
                f.map(|f| along.nodes[f]).or(match on {
                    PointOn::Corner(tag) => on_corner.get(tag).copied(),
                    _ => None,
                })
            })
            .collect();
        let laid = self
            .blocking
            .lay_sheet(&layout.points, &layout.quads, &existing)?;
        let shared = laid
            .edges
            .iter()
            .filter(|(_, e)| along.edges.contains(e))
            .count();

        for ((node, on), old) in laid.nodes.iter().zip(&layout.on).zip(&existing) {
            if old.is_some() {
                continue;
            }
            // On what stands for it, if a merge swallowed it: a corner
            // inside a merged curve, the curve between two merged surfaces.
            let (dim, tag) = match on {
                PointOn::Corner(tag) => self.composites.image(CORNER, *tag),
                PointOn::Curve(tag) => self.composites.image(CURVE, *tag),
                PointOn::Surface => (SURFACE, surface),
            };
            let on = On { dim, tag };
            self.blocking.set_node_class(*node, Some(on))?;
        }
        let edges: HashMap<(usize, usize), CellId> = laid.edges.iter().copied().collect();
        let mut along_curves = 0;
        for (q, sides) in layout.quads.iter().zip(&layout.sides) {
            for k in 0..4 {
                let (a, b) = (q[k], q[(k + 1) % 4]);
                let edge = edges[&(a.min(b), a.max(b))];
                if matches!(sides[k], SideOn::Curves(_)) {
                    along_curves += 1;
                }
                if self.blocking.edge_class(edge).is_some() {
                    continue;
                }
                let on = match &sides[k] {
                    SideOn::Curves(curves) => {
                        let mut images: Vec<(u8, i32)> = curves
                            .iter()
                            .map(|c| self.composites.image(CURVE, *c))
                            .collect();
                        images.dedup();
                        match images[..] {
                            [(dim, tag)] => On { dim, tag },
                            _ => On {
                                dim: CURVE,
                                tag: self.composites.group(CURVE, curves),
                            },
                        }
                    }
                    SideOn::Surface => On {
                        dim: SURFACE,
                        tag: surface,
                    },
                };
                self.blocking.set_edge_class(edge, Some(on))?;
            }
        }
        for face in &laid.faces {
            self.blocking.set_face_class(
                *face,
                Some(On {
                    dim: SURFACE,
                    tag: surface,
                }),
            )?;
        }
        Ok((laid.nodes.len(), shared, along_curves))
    }

    /// See [`Command::FrameFieldBlocking`](crate::Command::FrameFieldBlocking).
    pub(crate) fn frame_field_blocking(&mut self, surface: i32) -> Result<Outcome, SessionError> {
        // A surface merged into another is blocked as the whole of it.
        let surface = self.composites.image(SURFACE, surface).1;
        let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
        let field = self.cross_field_of(geometry, surface)?;
        let (layout, along) = self.matched_layout(&field);
        // Where the field cannot be fitted to the blocks next to it, the
        // surface's own layout and theirs are cut to fit each other.
        let (layout, along, cuts) = match layout {
            Ok(layout) => (layout, along, None),
            Err(why) if along.joined.is_empty() => return Err(SessionError::BadCommand(why)),
            Err(why) => match Layout::from_field(&field)
                .map_err(|e| e.to_string())
                .and_then(|own| self.fitted_by_cutting(&field.patch, own))
            {
                Ok((layout, along, own, theirs)) => (layout, along, Some((own, theirs))),
                Err(also) => {
                    return Err(SessionError::BadCommand(format!(
                        "{why}; fitting it to the blocks next to it by cutting failed too: {also}"
                    )))
                }
            },
        };
        let (nodes, shared, along_curves) = self.lay(&layout, &along)?;

        let (threes, fives) = layout.singular;
        let n = layout.quads.len();
        Ok(Outcome {
            script: None,
            message: format!(
                "surface {surface} blocked along its cross field: {n} face{}, {} node{}; \
                 {threes} singularit{} of three and {fives} of five, {} line{} of the field, \
                 {along_curves} side{} along the boundary{}",
                plural(n),
                nodes,
                plural(nodes),
                if threes == 1 { "y" } else { "ies" },
                layout.lines,
                plural(layout.lines),
                plural(along_curves),
                if shared > 0 {
                    format!(", {shared} of them shared with the blocks already next to it",)
                } else {
                    String::new()
                },
            ) + &match cuts {
                Some((own, theirs)) => format!(
                    "; its field did not fit them, so it was fitted by cutting: {own} cut{} \
                     across it, {theirs} cut{} into the blocks next to it",
                    plural(own),
                    plural(theirs),
                ),
                None => String::new(),
            },
            view_changed: true,
        })
    }

    /// See [`Command::ShowCrossField`](crate::Command::ShowCrossField).
    pub(crate) fn show_cross_field(
        &mut self,
        surface: Option<i32>,
    ) -> Result<Outcome, SessionError> {
        self.overlay_generation += 1;
        let surface = surface.map(|s| self.composites.image(SURFACE, s).1);
        let Some(surface) = surface else {
            self.cross_field = None;
            return Ok(Outcome {
                script: None,
                message: "no cross field shown".to_string(),
                view_changed: true,
            });
        };
        let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
        let field = self.cross_field_of(geometry, surface)?;
        let size = field.patch.size;
        let mut drawn = overlays::Drawn::default();
        for stroke in field.crosses(0.3 * size) {
            drawn.lines.push(stroke);
            drawn.line_colors.push(STROKE);
        }
        // Each singularity, a diamond in the plane of its triangle.
        let singular = field.singularities();
        for s in &singular {
            let color = if s.valence == 3 { THREE } else { FIVE };
            let (u, v) = s.tangents();
            let r = 0.6 * size;
            let at = |a: f64, b: f64| [0, 1, 2].map(|k| s.at[k] + r * (a * u[k] + b * v[k]));
            let rim = [at(1.0, 0.0), at(0.0, 1.0), at(-1.0, 0.0), at(0.0, -1.0)];
            for k in 0..4 {
                drawn.triangles.push([s.at, rim[k], rim[(k + 1) % 4]]);
                drawn.colors.push(color);
                drawn.threads.push([rim[k], rim[(k + 1) % 4]]);
                drawn.thread_colors.push(color);
            }
        }
        // And the lines the surface would be cut along, if it can be.
        let (cut, _) = self.matched_layout(&field);
        if let Ok(layout) = &cut {
            for line in &layout.drawn {
                for w in line.windows(2) {
                    drawn.threads.push([w[0], w[1]]);
                    drawn.thread_colors.push(LINE);
                }
            }
        }
        let threes = singular.iter().filter(|s| s.valence == 3).count();
        let shown = FieldShown {
            surface,
            generation: self.geometry_generation,
            drawn,
        };
        let message = format!(
            "the cross field of surface {surface} shown: {threes} singularit{} of three and {} of five{}",
            if threes == 1 { "y" } else { "ies" },
            singular.len() - threes,
            match &cut {
                Ok(l) => format!(
                    "; its lines cut it into {} quadrangle{}",
                    l.quads.len(),
                    plural(l.quads.len())
                ),
                Err(e) => format!("; {e}"),
            }
        );
        self.cross_field = Some(shown);
        Ok(Outcome {
            script: None,
            message,
            view_changed: true,
        })
    }

    /// The cross field and the medial axis shown, drawn, by name: those
    /// still of the geometry loaded.
    pub(crate) fn drawn_on_surfaces(&self) -> Vec<(&'static str, &FieldShown)> {
        [
            ("cross-field", &self.cross_field),
            ("medial-axis", &self.medial_axis),
        ]
        .into_iter()
        .filter_map(|(what, shown)| Some((what, shown.as_ref()?)))
        .filter(|(_, f)| f.generation == self.geometry_generation)
        .collect()
    }
}
