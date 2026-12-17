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

/// On a curve a surface shares with blocks already there, a point of its
/// own layout and one of theirs paired in order along it, no further apart
/// than this share of the gap from either to the next point of its own
/// side: the layout's point slides along the curve onto theirs, rather than
/// a thin row of quadrangles being cut between the two.
const SNAP: f64 = 0.25;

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
    pub singular: (usize, usize),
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
struct Along {
    nodes: Vec<CellId>,
    at: Vec<[f64; 3]>,
    joined: Vec<(usize, usize, Vec<i32>)>,
    /// The edge each of `joined` is.
    edge_of: Vec<CellId>,
    edges: HashSet<CellId>,
}

impl Session {
    fn laid_along(&self, curves: &[i32]) -> Along {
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

    /// The layout of a surface its field cannot fit to the blocks already
    /// along it: its own, as if they were not there, and both cut to
    /// match. Each point of theirs on the boundary its layout has not cuts
    /// the layout across, as a sheet is cut, from there to the far side;
    /// each point of the layout's they have not cuts theirs, through
    /// whatever is joined to them. One close to the other is slid onto it
    /// rather than cut. Cut by cut, until the two have the same points:
    /// the layout, the blocks along it then, and how many cuts each way.
    fn fitted_by_cutting(
        &mut self,
        field: &CrossField,
    ) -> Result<(Layout, Along, usize, usize), String> {
        let curves = field.patch.curves();
        let mut layout = Layout::from_field(field).map_err(|e| e.to_string())?;
        let near = 1e-6 * field.patch.span;
        let (mut own, mut theirs) = (0, 0);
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
            // On each curve they share, the two sides' points paired in
            // order along it: a pair no further apart than SNAP of the gap
            // to either side's next point slides the layout's onto theirs;
            // the rest are cut. Corners are paired only where they are the
            // same point.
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
            let mut on_curve: HashMap<usize, i32> = HashMap::new();
            for (&(i, j, ref members), _) in along.joined.iter().zip(&along.edge_of) {
                if let [c] = members[..] {
                    on_curve.entry(i).or_insert(c);
                    on_curve.entry(j).or_insert(c);
                }
            }
            for &c in &shared {
                let place = |x: [f64; 3]| field.patch.along_curve(c, x);
                let mut a: Vec<(f64, usize)> = mine
                    .iter()
                    .filter(|k| {
                        !matched_mine.contains_key(k) && layout.on[**k] == PointOn::Curve(c)
                    })
                    .filter_map(|&k| place(layout.points[k]).map(|s| (s, k)))
                    .collect();
                let mut b: Vec<(f64, usize)> = (0..along.at.len())
                    .filter(|n| !matched_theirs.contains(n) && on_curve.get(n) == Some(&c))
                    .filter_map(|n| place(along.at[n]).map(|s| (s, n)))
                    .collect();
                a.sort_by(|x, y| x.0.total_cmp(&y.0));
                b.sort_by(|x, y| x.0.total_cmp(&y.0));
                // How far each may slide: SNAP of the gap to the next point
                // of its own side along the curve — paired or not — or to
                // the curve's ends, which are theirs.
                let theirs_along: Vec<f64> = (0..along.at.len())
                    .filter(|n| on_curve.get(n) == Some(&c))
                    .filter_map(|n| place(along.at[n]))
                    .collect();
                let ends = theirs_along
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
                        (lo.min(*s), hi.max(*s))
                    });
                let mut mine_along: Vec<f64> = (0..layout.points.len())
                    .filter(|&k| layout.on[k] == PointOn::Curve(c))
                    .filter_map(|k| place(layout.points[k]))
                    .collect();
                mine_along.extend([ends.0, ends.1]);
                let room = |fence: &[f64], s: f64| -> f64 {
                    fence
                        .iter()
                        .map(|f| (f - s).abs())
                        .filter(|d| *d > 1e-12)
                        .fold(f64::INFINITY, f64::min)
                };
                let gap_a: Vec<f64> = a.iter().map(|x| room(&mine_along, x.0)).collect();
                let gap_b: Vec<f64> = b.iter().map(|x| room(&theirs_along, x.0)).collect();
                // Aligned as two sequences: a pair costs how far apart they
                // are over how far they may be, a point left alone one cut.
                let (m, n) = (a.len(), b.len());
                let mut cost = vec![vec![0.0f64; n + 1]; m + 1];
                for i in 0..=m {
                    for j in 0..=n {
                        if i == 0 || j == 0 {
                            cost[i][j] = (i + j) as f64;
                            continue;
                        }
                        let mut best = (cost[i - 1][j] + 1.0).min(cost[i][j - 1] + 1.0);
                        let d = (a[i - 1].0 - b[j - 1].0).abs();
                        let may = SNAP * gap_a[i - 1].min(gap_b[j - 1]);
                        if d < may {
                            best = best.min(cost[i - 1][j - 1] + d / may);
                        }
                        cost[i][j] = best;
                    }
                }
                let (mut i, mut j) = (m, n);
                while i > 0 && j > 0 {
                    let d = (a[i - 1].0 - b[j - 1].0).abs();
                    let may = SNAP * gap_a[i - 1].min(gap_b[j - 1]);
                    if d < may && (cost[i][j] - (cost[i - 1][j - 1] + d / may)).abs() < 1e-12 {
                        let (k, t) = (a[i - 1].1, b[j - 1].1);
                        matched_mine.insert(k, t);
                        matched_theirs.insert(t);
                        layout.points[k] = along.at[t];
                        i -= 1;
                        j -= 1;
                    } else if (cost[i][j] - (cost[i - 1][j] + 1.0)).abs() < 1e-12 {
                        i -= 1;
                    } else {
                        j -= 1;
                    }
                }
            }
            if own + theirs >= 2 * MOST_CUTS {
                return Err(format!(
                    "fitting it by cutting took more than {} cuts",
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
                    .cut(field, side.0, side.1, x)
                    .map_err(|e| e.to_string())?;
                own += 1;
                continue;
            }
            // A point of the layout's they have not: theirs cut there.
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
                // The node the cut made is the layout's point. It is the one
                // that was not there before: the nearest node of all can be
                // an older one beside it. The cut puts it at a share of the
                // straight side and then on the curve, so along a curved
                // side it can land past the layout's next point. The layout's
                // point taken there would cross that one, and the faces would
                // be laid over a seam. In that case the node goes where the
                // layout's point is.
                let before: HashSet<CellId> = along.nodes.iter().copied().collect();
                let after = self.laid_along(&curves);
                let nearest = |fresh: bool| {
                    after
                        .nodes
                        .iter()
                        .zip(&after.at)
                        .filter(|(n, _)| !fresh || !before.contains(n))
                        .min_by(|p, q| apart(*p.1, x).total_cmp(&apart(*q.1, x)))
                        .map(|(n, y)| (*n, *y))
                };
                let crosses = |y: [f64; 3]| -> bool {
                    let PointOn::Curve(c) = layout.on[k] else {
                        return false;
                    };
                    let place = |p: [f64; 3]| field.patch.along_curve(c, p);
                    let (Some(s), Some(t)) = (place(x), place(y)) else {
                        return false;
                    };
                    let (lo, hi) = (s.min(t), s.max(t));
                    (0..layout.points.len()).any(|j| {
                        j != k
                            && layout.on[j] == PointOn::Curve(c)
                            && place(layout.points[j]).is_some_and(|u| lo < u && u < hi)
                    })
                };
                match nearest(true).or_else(|| nearest(false)) {
                    Some((node, y))
                        if crosses(y) && self.blocking.set_position(node, x).is_ok() => {}
                    Some((_, y)) => layout.points[k] = y,
                    None => {}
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
            Err(why) => match self.fitted_by_cutting(&field) {
                Ok((layout, along, own, theirs)) => (layout, along, Some((own, theirs))),
                Err(also) => {
                    return Err(SessionError::BadCommand(format!(
                        "{why}; fitting it to the blocks next to it by cutting failed too: {also}"
                    )))
                }
            },
        };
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

        let (threes, fives) = layout.singular;
        let n = layout.quads.len();
        Ok(Outcome {
            script: None,
            message: format!(
                "surface {surface} blocked along its cross field: {n} face{}, {} node{}; \
                 {threes} singularit{} of three and {fives} of five, {} line{} of the field, \
                 {along_curves} side{} along the boundary{}",
                plural(n),
                laid.nodes.len(),
                plural(laid.nodes.len()),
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
            singular: (threes, singular.len() - threes),
        };
        let message = format!(
            "the cross field of surface {surface} shown: {threes} singularit{} of three and {} of five{}",
            if threes == 1 { "y" } else { "ies" },
            shown.singular.1,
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

    /// The cross field shown, drawn, if it is still of the geometry loaded.
    pub(crate) fn cross_field_drawn(&self) -> Option<&FieldShown> {
        self.cross_field
            .as_ref()
            .filter(|f| f.generation == self.geometry_generation)
    }
}
