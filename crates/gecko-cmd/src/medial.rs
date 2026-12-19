//! The medial axis of a planar surface, shown: see [`gecko_geom::medial`].

use gecko_geom::frame::Patch;
use gecko_geom::medial::{Kind, MedialAxis};
use gecko_geom::medial_blocks::MedialBlocks;
use gecko_geom::tmesh::TMesh;
use gecko_geom::{Composites, SURFACE};

use crate::framed::FieldShown;
use crate::{overlays, Outcome, Session, SessionError};

/// The paper's four colours.
fn color(kind: Kind) -> [u8; 3] {
    match kind {
        Kind::Along => [40, 160, 70],
        Kind::Diagonal => [215, 60, 50],
        Kind::Corner => [50, 110, 215],
        Kind::Round => [160, 60, 190],
    }
}

/// The boundary as it was moved, and the sides across the quadrangles.
const BOUNDARY: [u8; 3] = [70, 70, 70];
const ACROSS: [u8; 3] = [150, 150, 150];

/// The sides of the quadrangles.
const QUADS: [u8; 3] = [60, 60, 60];

fn many(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

impl Session {
    /// The surfaces a surface is made of: itself, or a composite's.
    fn members_of(&self, surface: i32) -> Result<Vec<i32>, SessionError> {
        if !Composites::is_composite(surface) {
            return Ok(vec![surface]);
        }
        self.composites
            .members(surface)
            .map(|(_, members)| members.to_vec())
            .ok_or_else(|| {
                SessionError::BadCommand(format!("no composite surface is tagged {surface}"))
            })
    }

    /// See [`Command::MedialAxisBlocking`](crate::Command::MedialAxisBlocking).
    pub(crate) fn medial_axis_blocking(
        &mut self,
        surface: i32,
        size: Option<f64>,
        tolerance: Option<f64>,
    ) -> Result<Outcome, SessionError> {
        let surface = self.composites.image(SURFACE, surface).1;
        let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
        let bad = |e: String| SessionError::BadCommand(e);
        let patch = Patch::of_surfaces(geometry, surface, &self.members_of(surface)?)
            .map_err(|e| bad(e.to_string()))?;
        let along = self.laid_along(&patch.curves());
        if !along.joined.is_empty() {
            return Err(bad(format!(
                "surface {surface} has blocks along its boundary already, and a blocking along \
                 the medial axis is not fitted to them yet"
            )));
        }
        let axis = MedialAxis::on(&patch, tolerance, None).map_err(|e| bad(e.to_string()))?;
        let blocks = MedialBlocks::of(&patch, &axis, size).map_err(|e| bad(e.to_string()))?;
        let (nodes, _, along_curves) = self.lay(&blocks.layout, &along)?;
        let (threes, fives) = blocks.layout.singular;
        let mut message = format!(
            "surface {surface} blocked along its medial axis: {}, {}; {threes} inside with three \
             round them and {fives} with five, {} along the boundary",
            many(blocks.layout.quads.len(), "face", "faces"),
            many(nodes, "node", "nodes"),
            many(along_curves, "side", "sides"),
        );
        if !blocks.missed.is_empty() {
            let tags: Vec<String> = blocks.missed.iter().map(i32::to_string).collect();
            message += &format!("; no node on corner {}", tags.join(", "));
        }
        if !blocks.good {
            message += "; some are badly shaped: try a size of its own";
        }
        Ok(Outcome {
            script: None,
            message,
            view_changed: true,
        })
    }

    /// See [`Command::ShowMedialAxis`](crate::Command::ShowMedialAxis).
    pub(crate) fn show_medial_axis(
        &mut self,
        surface: Option<i32>,
        tolerance: Option<f64>,
        size: Option<f64>,
        quads: Option<f64>,
    ) -> Result<Outcome, SessionError> {
        let Some(surface) = surface.map(|s| self.composites.image(SURFACE, s).1) else {
            self.overlay_generation += 1;
            self.medial_axis = None;
            return Ok(Outcome {
                script: None,
                message: "no medial axis shown".to_string(),
                view_changed: true,
            });
        };
        let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
        let members = self.members_of(surface)?;
        let axis = MedialAxis::of(geometry, surface, &members, tolerance, size)
            .map_err(|e| SessionError::BadCommand(e.to_string()))?;

        let mesh = quads
            .map(|size| TMesh::of(&axis).meshed(size))
            .transpose()
            .map_err(|e| SessionError::BadCommand(e.to_string()))?;

        let mut drawn = overlays::Drawn::default();
        for piece in &axis.pieces {
            let color = color(piece.kind);
            for w in piece.path.windows(2) {
                drawn.threads.push([w[0], w[1]]);
                drawn.thread_colors.push(color);
            }
            if mesh.is_some() {
                continue;
            }
            let (a, b) = (piece.path[0], piece.path[piece.path.len() - 1]);
            for feet in &piece.feet {
                for side in [[a, feet[0]], [b, feet[1]]] {
                    drawn.lines.push(side);
                    drawn.line_colors.push(ACROSS);
                }
            }
        }
        for ring in &axis.boundary {
            for (k, p) in ring.iter().enumerate() {
                drawn.lines.push([*p, ring[(k + 1) % ring.len()]]);
                drawn.line_colors.push(BOUNDARY);
            }
        }
        let mut quadrangles = String::new();
        if let Some((mesh, size)) = &mesh {
            for q in &mesh.quads {
                for k in 0..4 {
                    let (a, b) = (q[k], q[(k + 1) % 4]);
                    // Once, whichever way round: the boundary has one side.
                    if a < b || (mesh.on_boundary[a] && mesh.on_boundary[b]) {
                        drawn.lines.push([mesh.points[a], mesh.points[b]]);
                        drawn.line_colors.push(QUADS);
                    }
                }
            }
            let (inside, boundary) = mesh.irregular();
            quadrangles = format!(
                "; {} with sides about {size:.3e} long, {} inside and {boundary} on the boundary",
                many(mesh.quads.len(), "quadrangle", "quadrangles"),
                many(inside, "irregular point", "irregular points"),
            );
        }
        let [along, diagonal, corner, round] = axis.counts();
        let message = format!(
            "the medial axis of surface {surface} shown: {}, {} and {}; {along} green, \
             {diagonal} red, {corner} blue and {round} purple; the boundary moved by up to \
             {:.3e}, {:.3e} being allowed, which took {}{quadrangles}",
            many(axis.branches, "branch", "branches"),
            many(axis.ends.len(), "end", "ends"),
            many(axis.branchings.len(), "branching", "branchings"),
            axis.moved,
            axis.tolerance,
            many(
                axis.ends_before.saturating_sub(axis.ends.len()),
                "end away",
                "ends away"
            ),
        );
        self.overlay_generation += 1;
        self.medial_axis = Some(FieldShown {
            surface,
            generation: self.geometry_generation,
            drawn,
        });
        Ok(Outcome {
            script: None,
            message,
            view_changed: true,
        })
    }
}
