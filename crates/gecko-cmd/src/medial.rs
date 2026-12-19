//! The medial axis of a planar surface, shown: see [`gecko_geom::medial`].

use std::collections::BTreeSet;

use gecko_geom::frame::Patch;
use gecko_geom::medial::{Kind, MedialAxis};
use gecko_geom::medial_blocks::{together, MedialBlocks};
use gecko_geom::tmesh::TMesh;
use gecko_geom::{Composites, SURFACE};

use crate::framed::{Along, FieldShown};
use crate::{overlays, On, Outcome, Session, SessionError, State};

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

/// The sizes tried next to blocks, as shares of the mean side of theirs.
const NEXT_TO: [f64; 6] = [2.8, 2.0, 1.4, 1.0, 0.7, 0.5];

/// Blocks fitted to those next to them, and how many cuts it took: across
/// them, and into the others.
struct Fit {
    blocks: MedialBlocks,
    along: Along,
    own: usize,
    into: usize,
    /// How many faces there are then: its own, and the others as cut.
    faces: usize,
}

impl Fit {
    /// The fewest faces in all, a layout that is not well shaped counting
    /// for three times as many, and one with a block turned over for ten: a
    /// poor corner is better than blocks twenty times smaller. A finer one
    /// needs fewer cuts into the others, but makes the next surface finer.
    fn key(&self) -> (usize, usize) {
        let times = match (self.blocks.good, self.blocks.worst > 0.0) {
            (true, _) => 1,
            (false, true) => 3,
            (false, false) => 10,
        };
        (times * self.faces, self.into)
    }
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
        let here = On {
            dim: SURFACE,
            tag: surface,
        };
        let names = self.blocking.face_names();
        if names
            .iter()
            .any(|f| self.blocking.face_class(*f) == Some(here))
        {
            return Err(bad(format!("surface {surface} has blocks on it already")));
        }
        let along = self.laid_along(&patch.curves());
        let axis = MedialAxis::on(&patch, tolerance, None).map_err(|e| bad(e.to_string()))?;
        let blocks = MedialBlocks::of(&patch, &axis, size).map_err(|e| bad(e.to_string()))?;
        let mut fitted = String::new();
        let (blocks, along) = match along.side() {
            None => (blocks, along),
            Some(side) => {
                // With no size asked for, a few more, round the size of
                // the blocks next to it: the nearer they are to having as
                // many points, the less there is to cut.
                let mut tried = vec![blocks];
                if size.is_none() {
                    let more = NEXT_TO.iter().filter_map(|share| {
                        MedialBlocks::of(&patch, &axis, Some(share * side)).ok()
                    });
                    tried.extend(more);
                }
                let fit = self.best_fitted(&patch, tried).map_err(|e| {
                    bad(format!(
                        "surface {surface} could not be fitted to the blocks next to it: {e}"
                    ))
                })?;
                fitted = format!(
                    "; fitted to the blocks next to it: {} across it, {} into them",
                    many(fit.own, "cut", "cuts"),
                    many(fit.into, "cut", "cuts"),
                );
                (fit.blocks, fit.along)
            }
        };
        let (nodes, shared, along_curves) = self.lay(&blocks.layout, &along)?;
        let (threes, fives) = blocks.layout.singular;
        let mut message = format!(
            "surface {surface} blocked along its medial axis: {}, {}; {threes} inside with three \
             round them and {fives} with five, {} along the boundary",
            many(blocks.layout.quads.len(), "face", "faces"),
            many(nodes, "node", "nodes"),
            many(along_curves, "side", "sides"),
        );
        if shared > 0 {
            message += &format!(", {shared} of them shared with the blocks already next to it");
        }
        message += &fitted;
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

    /// See [`Command::MedialAxisBlockings`](crate::Command::MedialAxisBlockings).
    pub(crate) fn medial_axis_blockings(
        &mut self,
        surfaces: &[i32],
        size: Option<f64>,
        tolerance: Option<f64>,
    ) -> Result<Outcome, SessionError> {
        let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
        let bad = |e: String| SessionError::BadCommand(e);
        let blocked: BTreeSet<i32> = self
            .blocking
            .face_names()
            .iter()
            .filter_map(|f| self.blocking.face_class(*f))
            .filter(|on| on.dim == SURFACE)
            .map(|on| on.tag)
            .collect();
        let all = surfaces.is_empty();
        let mut named: Vec<i32> = if all {
            geometry.surfaces().iter().map(|s| s.tag).collect()
        } else {
            surfaces.to_vec()
        };
        // A surface merged into another is blocked as the whole of it.
        for tag in &mut named {
            *tag = self.composites.image(SURFACE, *tag).1;
        }
        let mut seen = BTreeSet::new();
        named.retain(|tag| seen.insert(*tag));

        // Those next to blocks already there are fitted to them, after.
        let (mut patches, mut after) = (Vec::new(), Vec::new());
        for tag in named {
            if blocked.contains(&tag) {
                if all {
                    continue;
                }
                return Err(bad(format!("surface {tag} has blocks on it already")));
            }
            let patch = Patch::of_surfaces(geometry, tag, &self.members_of(tag)?);
            let patch = match patch.map_err(|e| e.to_string()).and_then(|p| {
                let flat = MedialAxis::is_for(&p).map_err(|e| e.to_string());
                flat.map(|()| p)
            }) {
                Ok(patch) => patch,
                Err(_) if all => continue,
                Err(e) => return Err(bad(e)),
            };
            if self.laid_along(&patch.curves()).side().is_some() {
                after.push(tag);
            } else {
                patches.push(patch);
            }
        }
        if patches.is_empty() && after.is_empty() {
            return Err(bad("no planar surface without blocks on it".to_string()));
        }
        let found = together(&patches, size, tolerance).map_err(|e| bad(e.to_string()))?;
        after.extend(found.left.iter().map(|k| patches[*k].surface));

        let (mut faces, mut poor) = (0, Vec::new());
        let at_once = found.blocks.len();
        for (k, mut blocks) in found.blocks {
            let patch = &patches[k];
            // Their shared points are in the same places, and already nodes
            // when the other is laid.
            let along = self.laid_along(&patch.curves());
            blocks.layout.fixed = along.same_as(&blocks.layout, 1e-9 * patch.span);
            self.lay(&blocks.layout, &along)?;
            faces += blocks.layout.quads.len();
            if !blocks.good {
                poor.push(patch.surface);
            }
        }
        let (mut fitted, mut refused, mut why) = (0, Vec::new(), None);
        for tag in after {
            let before = self.capture()?;
            match self.medial_axis_blocking(tag, size, tolerance) {
                Ok(_) => fitted += 1,
                Err(e) => {
                    self.restore(before);
                    refused.push(tag);
                    why = why.or(Some(e));
                }
            }
        }
        if at_once + fitted == 0 {
            return Err(why.unwrap_or_else(|| bad("no surface could be blocked".to_string())));
        }
        let list = |tags: &[i32]| {
            let tags: Vec<String> = tags.iter().map(i32::to_string).collect();
            tags.join(", ")
        };
        let mut message = format!(
            "{} blocked together along their medial axes: {}",
            many(at_once, "surface", "surfaces"),
            many(faces, "face", "faces"),
        );
        if fitted > 0 {
            message += &format!("; {fitted} more fitted to the blocks next to them");
        }
        if !poor.is_empty() {
            message += &format!("; some are badly shaped on {}", list(&poor));
        }
        if let Some(why) = why {
            message += &format!("; not blocked: {} ({why})", list(&refused));
        }
        Ok(Outcome {
            script: None,
            message,
            view_changed: true,
        })
    }

    /// The one of `tried` that fits the blocks along the surface best once it
    /// is fitted to them: the fewest faces in all, for shapes as good. They are left cut as it needs.
    fn best_fitted(&mut self, patch: &Patch, tried: Vec<MedialBlocks>) -> Result<Fit, String> {
        let mut best: Option<(Fit, State)> = None;
        let mut why = None;
        for blocks in tried {
            let before = self.capture().map_err(|e| e.to_string())?;
            let layout = blocks.layout.clone();
            let found =
                self.fitted_by_cutting(patch, layout)
                    .and_then(|(layout, along, own, into)| {
                        let blocks = blocks.fitted(patch, layout).map_err(|e| e.to_string())?;
                        let faces = self.blocking.face_names().len() + blocks.layout.quads.len();
                        Ok(Fit {
                            faces,
                            blocks,
                            along,
                            own,
                            into,
                        })
                    });
            match found {
                Ok(fit) if best.as_ref().is_none_or(|(b, _)| fit.key() < b.key()) => {
                    let after = self.capture().map_err(|e| e.to_string())?;
                    best = Some((fit, after));
                }
                Ok(_) => {}
                Err(e) => why = why.or(Some(e)),
            }
            self.restore(before);
        }
        match best {
            Some((fit, after)) => {
                self.restore(after);
                Ok(fit)
            }
            None => Err(why.unwrap_or_default()),
        }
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
