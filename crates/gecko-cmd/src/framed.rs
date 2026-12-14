//! A surface blocked along its cross field, and the field shown.
//!
//! See [`gecko_geom::frame`] for how the field is made and the surface cut
//! into quadrangles along it; this lays those quadrangles as faces, tells
//! each cell what it is on, and draws the field.

use std::collections::{HashMap, HashSet};

use gecko_core::CellId;
use gecko_geom::frame::{CrossField, Layout, PointOn, SideOn};
use gecko_geom::{Composites, CORNER, CURVE, SURFACE};

use crate::{overlays, On, Outcome, Session, SessionError};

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
    edges: HashSet<CellId>,
}

impl Session {
    fn laid_along(&self, curves: &[i32]) -> Along {
        let mut along = Along {
            nodes: Vec::new(),
            at: Vec::new(),
            joined: Vec::new(),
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

    /// See [`Command::FrameFieldBlocking`](crate::Command::FrameFieldBlocking).
    pub(crate) fn frame_field_blocking(&mut self, surface: i32) -> Result<Outcome, SessionError> {
        // A surface merged into another is blocked as the whole of it.
        let surface = self.composites.image(SURFACE, surface).1;
        let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
        let field = self.cross_field_of(geometry, surface)?;
        let (layout, along) = self.matched_layout(&field);
        let layout = layout.map_err(SessionError::BadCommand)?;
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
            ),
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
