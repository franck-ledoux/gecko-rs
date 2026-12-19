//! The medial axis of a planar surface, shown: see [`gecko_geom::medial`].

use gecko_geom::medial::{Kind, MedialAxis};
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

fn many(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

impl Session {
    /// See [`Command::ShowMedialAxis`](crate::Command::ShowMedialAxis).
    pub(crate) fn show_medial_axis(
        &mut self,
        surface: Option<i32>,
        tolerance: Option<f64>,
        size: Option<f64>,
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
        let members = if Composites::is_composite(surface) {
            match self.composites.members(surface) {
                Some((_, members)) => members.to_vec(),
                None => {
                    return Err(SessionError::BadCommand(format!(
                        "no composite surface is tagged {surface}"
                    )))
                }
            }
        } else {
            vec![surface]
        };
        let axis = MedialAxis::of(geometry, surface, &members, tolerance, size)
            .map_err(|e| SessionError::BadCommand(e.to_string()))?;

        let mut drawn = overlays::Drawn::default();
        for piece in &axis.pieces {
            let color = color(piece.kind);
            for w in piece.path.windows(2) {
                drawn.threads.push([w[0], w[1]]);
                drawn.thread_colors.push(color);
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
        let [along, diagonal, corner, round] = axis.counts();
        let message = format!(
            "the medial axis of surface {surface} shown: {}, {} and {}; {along} green, \
             {diagonal} red, {corner} blue and {round} purple; the boundary moved by up to \
             {:.3e}, {:.3e} being allowed, which took {}",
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
