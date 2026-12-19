//! # The session
//!
//! One door into the block structure, and every caller goes through it.
//!
//! The static page and the station are not two programs that happen to share a
//! library: they are two *transports* onto this one type. The wasm façade and
//! the PyO3 façade translate and nothing else. That is what makes "the console
//! and the mouse drive the same live object" true rather than aspirational —
//! and it is what makes the two modes testable against each other, by replaying
//! one script through both and comparing the bytes that come out.

pub mod blockfile;
pub mod curved;
pub mod describe;
pub mod fidelity;
pub mod framed;
pub mod fun;
pub mod groups;
pub mod inherit;
pub mod inspect;
pub mod medial;
pub mod mirrored;
pub mod net;
pub mod overlays;
pub mod png;
pub mod render;
pub mod script;
pub mod shaped;
pub mod view;
pub mod vtk;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use crate::groups::{GroupError, Groups};
use gecko_core::ids::CellId;
/// The two kinds of cell a mesh's quality is read of.
pub use gecko_core::Cells;
/// The measures a mesh's quality is read in, by the names a script uses.
pub use gecko_core::Metric;
use gecko_core::{
    cube_corners, Blocking, BlockingError, Fold, Grading, Mesh, On, Smoothing, Toward, SEGMENTS,
};
use gecko_geom::model::GeometryError;
use gecko_geom::{BoundsError, Composites, Geometry, Model};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use view::{GeometryBuffer, MeshBuffer, NodeBuffer, ViewBuffer};

/// Which smoothing of the blocking: towards cubes, or a guarded average.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Smoother {
    /// Every block towards a cube: square corners, even spacing. The
    /// default, and the better shape — from a sound start.
    #[default]
    Cubes,
    /// Each node towards the middle of its neighbours, guarded against
    /// leaving a block worse than `gecko_core::LAPLACE_FLOOR`: one answer
    /// whatever the start, and a symmetric blocking stays symmetric.
    Laplace,
}

/// Which kind of cell a command is about, where it could be any.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CellKind {
    Edge,
    Face,
    Block,
}

impl CellKind {
    pub fn word(self) -> &'static str {
        match self {
            CellKind::Edge => "edge",
            CellKind::Face => "face",
            CellKind::Block => "block",
        }
    }
}

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("{0}")]
    Blocking(#[from] BlockingError),
    #[error("bad command: {0}")]
    BadCommand(String),
    #[error("a cube's size must be strictly positive, not {0}")]
    BadSize(f64),
    #[error("{0}")]
    Geometry(#[from] GeometryError),
    #[error("{0}")]
    Gcad(#[from] gecko_geom::GcadError),
    #[error("{0} has no triangles to draw it: import it again with scripts/step_to_gcad.py")]
    NoTessellation(String),
    #[error("{0}")]
    Bounds(#[from] BoundsError),
    #[error("{0}")]
    Quad(#[from] gecko_geom::QuadError),
    #[error("no geometry is loaded — open a .msh or a .gcad first")]
    NoGeometry,
    #[error("there is no {0} on the model")]
    NoSuchEntity(String),
    /// A cell told to go somewhere it cannot be, or cannot stay.
    #[error("{0}")]
    Unplaceable(String),
    #[error("{0}")]
    Group(#[from] GroupError),
    #[error("{0}")]
    Merge(#[from] gecko_geom::MergeError),
    /// A pillowing that would have taken a cell off what it is on: a node
    /// pulled in whose neighbours leave it nowhere to go.
    #[error(
        "node {} cannot be pulled in: {why}{}",
        .node.get().unwrap_or(u32::MAX),
        offered(.offer)
    )]
    PillowStuck {
        node: CellId,
        why: String,
        /// A pillow surface that would pass instead — the blocks behind
        /// this one — or nothing. Handed back as faces as well as said, so
        /// that a page can select them.
        offer: Vec<PickedFace>,
    },
}

/// How far a node pulled in by a pillowing may lean away from its step and
/// still count as moving away from its copy: more than 90° less this, and
/// it is refused.
///
/// The continuity tolerance, so that a dihedral angle nearly flat behaves
/// exactly as a continuous surface does: a pillow surface ending on a curve
/// between two surfaces that meet within this of flat is refused as one
/// ending in the middle of a surface is.
pub const PILLOW_ANGLE_DEGREES: f64 = 10.0;

/// The end of a refused pillowing's message: what would pass instead.
fn offered(offer: &[PickedFace]) -> String {
    if offer.is_empty() {
        return String::new();
    }
    let faces: Vec<String> = offer
        .iter()
        .map(|f| format!("face {} of block {}", f.face, f.block))
        .collect();
    format!(
        " — pillowing the blocks behind it would pass, with the pillow surface made of {}",
        faces.join(", ")
    )
}

/// How far off a face's normal the way from its middle to a surface may
/// turn, and the face still be over the surface.
///
/// For a face really on a surface the gap is a sag: the face is a flat
/// quadrangle across a curved surface, and its middle is off it along the
/// face's normal. Over a hole the nearest point is on the rim, sideways;
/// in front of a wall it is straight ahead, sideways too. Sixty degrees
/// keeps the sag of a face across a quarter of a cylinder, which is
/// coarser than anyone blocks, well inside.
pub const OVER_SURFACE_DEGREES: f64 = 60.0;

/// Whether a face, by its middle and its normal, lies over a surface rather
/// than beside it — see [`OVER_SURFACE_DEGREES`]. A gap of under a
/// thousandth of the face is no direction at all, and passes.
fn over_surface(model: &Model, tag: i32, middle: [f64; 3], normal: [f64; 3]) -> bool {
    let Some(foot) = model.project(2, tag, middle) else {
        return true;
    };
    let gap: [f64; 3] = [0, 1, 2].map(|k| foot[k] - middle[k]);
    let norm = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (g, n) = (norm(gap), norm(normal));
    // The shoelace normal is twice the area: the face's size is its root.
    let size = (n / 2.0).sqrt();
    if n < 1e-24 || g <= 1e-3 * size {
        return true;
    }
    let cos = (0..3).map(|k| gap[k] * normal[k]).sum::<f64>().abs() / (g * n);
    cos >= OVER_SURFACE_DEGREES.to_radians().cos()
}

/// The middle of a face as it will lie on the geometry: the middle of the
/// Coons patch on its four sides, each side's middle projected onto what
/// the side is on. From its corners and sides at `t = 1/2` the patch's
/// middle is the sum of the sides' middles halved, less the corners'.
///
/// What [`over_surface`] measures from when the corners' middle fails it.
/// The corners' middle is enough on
/// a face that is small against the curvature, but a coarse face across
/// a bend of a flat surface — a quarter of an annulus in the top of a
/// curved wall — has its corners' middle inside the bend, beside the
/// surface in the surface's own plane, and would read as over nothing.
/// The patch follows the arcs its sides run along and sits on it.
///
/// A side on nothing keeps its straight middle, and a face over a hole
/// keeps its middle in the hole: its sides run round the rim.
fn on_the_geometry(
    model: &Model,
    corners: [f64; 3],
    sides: &[([f64; 3], Option<On>); 4],
) -> [f64; 3] {
    let mut at = corners.map(|c| -c);
    for (middle, on) in sides {
        let foot = on
            .filter(|on| on.dim >= 1)
            .and_then(|on| model.project(on.dim, on.tag, *middle))
            .unwrap_or(*middle);
        for k in 0..3 {
            at[k] += foot[k] / 2.0;
        }
    }
    at
}

/// Where a node a pillowing pulled in goes, and what it is then on — or
/// why it cannot go anywhere. See [`Session::settle_pulled`].
fn place_pulled(
    model: &Model,
    p: &gecko_core::Pulled,
) -> Result<(Option<On>, [f64; 3]), SessionError> {
    if p.neighbours.is_empty() {
        return Ok((None, p.to));
    }
    let stuck = |why: String| SessionError::PillowStuck {
        node: p.node,
        why,
        offer: Vec::new(),
    };
    let held: Vec<(u8, i32)> = p.neighbours.iter().map(|on| (on.dim, on.tag)).collect();
    let named = |e: &(u8, i32)| {
        format!(
            "{}{}",
            ["P", "C", "S"].get(e.0 as usize).unwrap_or(&"?"),
            e.1
        )
    };
    let list = held.iter().map(named).collect::<Vec<_>>().join(", ");
    let Some((dim, tag)) = model.destination(&held, p.to) else {
        return Err(stuck(format!(
            "the cells around it are on {list}, which have nothing in common"
        )));
    };
    if dim == 0 {
        return Err(stuck(format!(
            "the cells around it are on {list}, which leaves it only the point {}",
            named(&(dim, tag))
        )));
    }
    let at = model.project(dim, tag, p.to).unwrap_or(p.to);
    let step: [f64; 3] = [0, 1, 2].map(|k| p.to[k] - p.from[k]);
    let went: [f64; 3] = [0, 1, 2].map(|k| at[k] - p.from[k]);
    let norm = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (s, w) = (norm(step), norm(went));
    let leaning = if s < 1e-12 || w < 1e-9 * s {
        90.0
    } else {
        let cos = (0..3).map(|k| step[k] * went[k]).sum::<f64>() / (s * w);
        cos.clamp(-1.0, 1.0).acos().to_degrees()
    };
    if leaning > 90.0 - PILLOW_ANGLE_DEGREES {
        return Err(stuck(format!(
            "the cells around it are on {list}, so it has to stay on {}, and it \
             cannot move away from its copy along it",
            named(&(dim, tag))
        )));
    }
    Ok((Some(On { dim, tag }), at))
}

/// How much room a bounding box leaves round the geometry, as a share of
/// each half-side.
///
/// Two percent: a box that hugs the model. The C++ left ten, which puts
/// every face of the box well clear of every surface it is going to be
/// pulled onto — and pulling them on is the first thing anybody does with
/// a box.
pub const BOX_MARGIN: f64 = 0.02;

/// How many steps back the session can go, out of the box.
///
/// Five, as in the C++. Every step is a copy of the whole block structure,
/// which is a few hundred kilobytes on a model of any size anyone edits by
/// hand — so the number is a matter of taste rather than of memory, and
/// [`Command::SetHistory`] changes it.
pub const HISTORY_STEPS: usize = 5;

/// The most it can be set to. Not a technical limit: a hundred thousand
/// steps would be a hundred thousand copies, asked for by a typo.
pub const MAX_HISTORY_STEPS: usize = 50;

/// The most segments an edge may be asked for.
///
/// Not a technical limit: ten thousand segments on an edge is a billion
/// hexahedra in the block it bounds, asked for by a typo.
pub const MAX_SEGMENTS: u32 = 200;

/// How near a node has to be to a geometric entity to be classified on it,
/// as a share of the geometry's own size.
///
/// A share rather than a length, because a tolerance in millimeters is
/// right for exactly one model. One figure for all three dimensions, as the
/// C++ defaults them — the geometry can take a different one per dimension
/// and will, the day a model needs it.
pub const SNAP_SHARE: f64 = 0.02;

/// How many rounds a smoothing makes when nobody says.
pub const SMOOTH_ROUNDS: u32 = 5;

/// How far the first round of a smoothing goes, when nobody says: half of
/// its step, which lets somebody watch what is happening to their model.
/// Later rounds start from twice the last one taken.
pub const SMOOTH_SHARE: f64 = 0.5;

fn default_snap() -> f64 {
    SNAP_SHARE
}

fn default_rounds() -> u32 {
    SMOOTH_ROUNDS
}

/// Nodes per slice of a stepwise mesh smoothing: a tenth of a second or so
/// in a page.
fn default_budget() -> usize {
    2000
}

/// Layers of blocks from the vehicle to the far field, when nobody says.
fn default_layers() -> u32 {
    4
}

/// Nodes of the field's grid along the far field's longest side.
fn default_resolution() -> u32 {
    64
}

impl Session {
    /// How many blocks with a node made since `mark` are inside out, or
    /// twisted: turning one way at some of their corners and the other way
    /// at others.
    fn inside_out_since(&self, mark: u32) -> usize {
        let risen: HashSet<CellId> = self.blocking.nodes_since(mark).into_iter().collect();
        self.blocking
            .hexes()
            .into_iter()
            .filter(|h| h.corners.iter().any(|n| risen.contains(n)))
            .filter(|h| {
                let p = h
                    .corners
                    .map(|n| self.blocking.position(n).unwrap_or([0.0; 3]));
                let turns = gecko_core::HEX_CORNER_EDGES
                    .iter()
                    .enumerate()
                    .map(|(c, sides)| {
                        let e = sides.map(|s| [0, 1, 2].map(|k| p[s][k] - p[c][k]));
                        e[0][0] * (e[1][1] * e[2][2] - e[1][2] * e[2][1])
                            - e[0][1] * (e[1][0] * e[2][2] - e[1][2] * e[2][0])
                            + e[0][2] * (e[1][0] * e[2][1] - e[1][1] * e[2][0])
                    });
                let (mut plus, mut minus) = (0, 0);
                for t in turns {
                    if t > 0.0 {
                        plus += 1;
                    } else {
                        minus += 1;
                    }
                }
                plus == 0 || (minus > 0 && plus > 0) || gecko_core::smoothing::handedness(&p) <= 0.0
            })
            .count()
    }
}

/// What the patterns of a blocking round a vehicle did, for its message.
fn looped(
    loops: &[(Fold, usize)],
    meets: &[(Fold, usize, usize)],
    mixed: &[(usize, [usize; 6])],
) -> String {
    let name = |fold: &Fold| match fold {
        Fold::Corner => ("a corner", "corners"),
        Fold::End => ("an end", "ends"),
        Fold::Reversal => ("a reversal", "reversals"),
        Fold::Side => ("a side", "sides"),
    };
    let said: Vec<String> = loops
        .iter()
        .map(|(fold, edges)| format!("{} round a loop of {edges} edges", name(fold).0))
        .chain(meets.iter().map(|(fold, edges, nodes)| {
            format!(
                "{} along {edges} edges, meeting three at a time at {nodes} nodes",
                name(fold).1
            )
        }))
        .chain(mixed.iter().map(|(edges, counts)| {
            let at = |n: usize| format!("{n} node{}", if n == 1 { "" } else { "s" });
            let how: Vec<String> = [
                "two corners meeting an end",
                "a corner meeting two ends",
                "two corners meeting two ends",
                "three corners meeting three ends",
                "two corners meeting a reversal",
                "two ends meeting a reversal",
            ]
            .iter()
            .zip(counts)
            .filter(|(_, n)| **n > 0)
            .map(|(what, n)| format!("{what} at {}", at(*n)))
            .collect();
            let what = if counts[4] + counts[5] > 0 {
                "corners, ends and reversals"
            } else {
                "corners and ends"
            };
            format!("{what} along {edges} edges, {}", how.join(" and "))
        }))
        .collect();
    if said.is_empty() {
        return String::new();
    }
    format!(
        "; blocks inserted or merged where the front folds: {}",
        said.join(", ")
    )
}

/// The plane a set of triangles is in — a point of it and its unit normal —
/// or nothing, when they are none or not in one plane, within a millionth
/// of `span`.
fn symmetry_plane(triangles: &[[[f64; 3]; 3]], span: f64) -> Option<([f64; 3], [f64; 3])> {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    // The largest triangle's normal: the best conditioned.
    let n = triangles
        .iter()
        .map(|t| cross(sub(t[1], t[0]), sub(t[2], t[0])))
        .max_by(|a, b| {
            let l = |v: &[f64; 3]| v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
            l(a).total_cmp(&l(b))
        })?;
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len < 1e-300 {
        return None;
    }
    let n = n.map(|x| x / len);
    let o = triangles[0][0];
    let flat = triangles.iter().flatten().all(|p| {
        let d: f64 = (0..3).map(|k| (p[k] - o[k]) * n[k]).sum();
        d.abs() <= 1e-6 * span.max(1e-300)
    });
    flat.then_some((o, n))
}

/// A plane: a point of it and its unit normal.
type Plane = ([f64; 3], [f64; 3]);

/// The planes of symmetry a model is cut along, from their surfaces: each
/// surface flat, those in one plane taken together, and at most three
/// planes, at right angles to each other — a half, a quarter or an eighth
/// of the model. Said why not, otherwise.
fn symmetry_planes(
    surfaces: &[(i32, Vec<[[f64; 3]; 3]>)],
    span: f64,
) -> Result<Vec<Plane>, String> {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut planes: Vec<Plane> = Vec::new();
    for (tag, triangles) in surfaces {
        let (o, n) = symmetry_plane(triangles, span)
            .ok_or_else(|| format!("surface {tag} is not in one plane"))?;
        let known = planes.iter().any(|(p, m)| {
            dot(n, *m).abs() > 1.0 - 1e-6
                && dot([o[0] - p[0], o[1] - p[1], o[2] - p[2]], *m).abs() <= 1e-6 * span
        });
        if !known {
            planes.push((o, n));
        }
    }
    if planes.len() > 3 {
        return Err(format!(
            "they are in {} planes, and three is the most",
            planes.len()
        ));
    }
    for i in 0..planes.len() {
        for j in i + 1..planes.len() {
            if dot(planes[i].1, planes[j].1).abs() > 1e-6 {
                return Err("two of their planes are not at right angles".to_string());
            }
        }
    }
    Ok(planes)
}

/// Entities of the geometry a group is told of, by tag and dimension.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entities {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curves: Vec<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<i32>,
}

impl Entities {
    pub fn is_empty(&self) -> bool {
        self.surfaces.is_empty() && self.curves.is_empty() && self.corners.is_empty()
    }

    /// Each by dimension and tag.
    pub fn all(&self) -> Vec<(u8, i32)> {
        let mut out = Vec::new();
        for (dim, tags) in [(2, &self.surfaces), (1, &self.curves), (0, &self.corners)] {
            out.extend(tags.iter().map(|t| (dim, *t)));
        }
        out
    }
}

/// The way the field goes from a point to the level of another, on a
/// layer: points along it, densely, or nothing.
type Stream<'a> = dyn Fn([f64; 3], [f64; 3], u32) -> Option<Vec<[f64; 3]>> + 'a;

/// The degree an aero blocking's layers are curved at: cubic, kept as
/// differences, raised or lowered to whatever the blocks are built at.
const LAYER_DEGREE: u32 = 3;

/// One value for every layer of an aero blocking, or one a layer from the
/// vehicle out — those it leaves out as if it were not given.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PerLayer<T> {
    All(T),
    Each(Vec<T>),
}

impl<T: Copy> PerLayer<T> {
    /// What layer `layer`, counted from 1 at the vehicle, is given.
    pub fn of(&self, layer: u32) -> Option<T> {
        match self {
            PerLayer::All(x) => Some(*x),
            PerLayer::Each(each) => each.get(layer as usize - 1).copied(),
        }
    }

    /// Every value given.
    pub fn values(&self) -> Vec<T> {
        match self {
            PerLayer::All(x) => vec![*x],
            PerLayer::Each(each) => each.clone(),
        }
    }
}

/// Patterns where the front folds, unless told otherwise.
fn default_insertions() -> bool {
    true
}

/// Rounds of diffusion on the direction the layers are laid along.
fn default_flow_smoothing() -> u32 {
    4
}

fn default_share() -> f64 {
    SMOOTH_SHARE
}

/// How far from smooth a join may be and still be merged, by default: the
/// continuity tolerance, as for a pillow.
pub const MERGE_ANGLE_DEGREES: f64 = PILLOW_ANGLE_DEGREES;

fn default_merge_angle() -> f64 {
    MERGE_ANGLE_DEGREES
}

fn default_segments() -> u32 {
    SEGMENTS
}

/// A removal closes the gap behind it unless it is told not to.
fn closing() -> bool {
    true
}

fn default_fun_share() -> f64 {
    gecko_core::PILLOW_SHARE
}

/// Where a cell is put by hand: one entity of the model, or several of one
/// dimension taken as one.
///
/// Several is what a cell spanning more than one entity needs — an edge
/// running along two curves, a face lying across two surfaces — and a cell
/// is classified on one entity, so the several are named once as a
/// composite and the cell is put on that.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Place {
    /// 0 a corner, 1 a curve, 2 a surface.
    pub dim: u8,
    /// The gmsh entity tag, or a list of them.
    pub tag: Tags,
}

/// One tag, or several: `3` and `[2, 4]` both read, so a page that has only
/// ever sent one goes on working.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Tags {
    One(i32),
    Many(Vec<i32>),
}

impl From<Spot> for Place {
    fn from(s: Spot) -> Self {
        Place {
            dim: s.dim,
            tag: Tags::One(s.tag),
        }
    }
}

impl Tags {
    pub fn list(&self) -> Vec<i32> {
        match self {
            Tags::One(t) => vec![*t],
            Tags::Many(ts) => ts.clone(),
        }
    }
}

/// A geometric entity, as a command names one.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Spot {
    /// 0 a corner, 1 a curve, 2 a surface.
    pub dim: u8,
    /// The gmsh entity tag.
    pub tag: i32,
}

fn default_margin() -> f64 {
    BOX_MARGIN
}

/// What each corner of a laid slab is lying on, with **nothing** spelled
/// `false`.
///
/// Lua has no `nil` that survives in a list — a `nil` inside a table literal
/// ends the array there — so a corner that follows nothing is written
/// `false`, which keeps the list one entry per corner and the fourth the
/// fourth. This is the side that reads it back: without it a script the page
/// wrote is refused when it is replayed, and a recorded script that cannot
/// be replayed is the one thing it must not be.
fn spots<'de, D>(d: D) -> Result<Vec<Option<Spot>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OrNothing {
        On(Spot),
        Nothing(bool),
    }
    let mut out = Vec::new();
    for said in Vec::<Option<OrNothing>>::deserialize(d)? {
        out.push(match said {
            Some(OrNothing::On(spot)) => Some(spot),
            // Only `false`. `true` is nothing anybody writes, and reading it
            // as "follows nothing" would be reading a mistake as a meaning.
            Some(OrNothing::Nothing(true)) => {
                return Err(serde::de::Error::custom(
                    "a corner is lying on a spot, or on nothing, written false",
                ))
            }
            Some(OrNothing::Nothing(false)) | None => None,
        });
    }
    Ok(out)
}

/// Everything that can change a session.
///
/// This set *is* the API. A convenience written in one façade would have to be
/// written again in the other, so anything worth offering is a command — which
/// also means the journal records the intent (`create_cube`) rather than eight
/// anonymous points.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    AddBlock {
        corners: [[f64; 3]; 8],
    },
    /// One quadrangular face, standing on its own.
    ///
    /// Not a block: the beginning of a **surface** blocking, which is laid
    /// on the geometry, cut into a grid, and then extruded into blocks. The
    /// corners go anticlockwise seen from the side the face faces.
    AddFace {
        corners: [[f64; 3]; 4],
        /// Empty, or one entry a corner. `None` — written `false` by the
        /// script, see [`spots`] — where a corner follows nothing.
        #[serde(default, deserialize_with = "spots")]
        on: Vec<Option<Spot>>,
        /// The geometric surface the quadrangle itself is laid on, when one
        /// was picked before the laying started.
        ///
        /// Said rather than worked out. Four corners on curves that happen
        /// to bound one surface are not a claim about which surface the
        /// quadrangle is on, and inferring it would be the interface
        /// deciding something nobody said — the same rule the sides go by.
        #[serde(default)]
        surface: Option<i32>,
    },
    /// One quadrangular face between two edges already there: their four
    /// nodes its corners, the two edges two of its sides, and the other two
    /// sides joining their ends the short way round, so that the face is
    /// not twisted. Laid face after face, edge after edge, it is a ribbon.
    AddFaceBetween {
        edges: [u32; 2],
        /// The geometric surface the face is on, when one was picked; said
        /// rather than worked out, as for [`Command::AddFace`].
        #[serde(default)]
        surface: Option<i32>,
    },
    /// The next face of a ribbon: beside `face`, from `edge`, which runs on
    /// from one of its corners, to the edge across from it — the one that
    /// runs on the same way from the corner across the face's side.
    AddFaceAlong {
        edge: u32,
        face: u32,
        #[serde(default)]
        surface: Option<i32>,
    },
    /// Lay a block of small thickness on four points.
    ///
    /// What `Q` does from a surface's own corners, done from four points
    /// somebody placed: the points are the block's outer face, and it is
    /// thickened away from them. A block rather than a face because a face
    /// on its own has no inside, and everything that follows — cutting it
    /// into a grid, growing from it — wants one.
    ///
    /// `on` says what each point is lying on, in the same order, so that
    /// the block arrives already following the model rather than being
    /// classified afterwards in a second step somebody could forget.
    AddSlab {
        corners: [[f64; 3]; 4],
        /// Empty, or one entry a corner. `None` — written `false` by the
        /// script, see [`spots`] — where a corner follows nothing.
        #[serde(default, deserialize_with = "spots")]
        on: Vec<Option<Spot>>,
        /// Signed — the sign picks which side the material is on. Absent
        /// means [`SLAB_SHARE`] of the quadrangle's own shortest diagonal,
        /// which is a thickness that means the same thing on any model.
        #[serde(default)]
        thickness: Option<f64>,
    },
    /// Lay a quadrangle on a geometric surface.
    ///
    /// The four corners are the geometric corners of the surface's boundary
    /// whose interior angle is nearest a right angle, taken in boundary
    /// order. The corners of the face are classified on those, the face on
    /// the surface, and each of its four sides on the run of curves between
    /// two chosen corners — one curve when the side is one curve, and a
    /// **side**, which is a curve made of curves, when it is not.
    FaceOnSurface {
        surface: i32,
    },
    /// Block a geometric surface along its cross field: the smoothest
    /// field of crosses that runs along its boundary, its singularities,
    /// the lines of the field from them and from the corners of the
    /// boundary that are not right angles, and the quadrangles those cut
    /// it into, each laid as a face. See [`gecko_geom::frame`].
    FrameFieldBlocking {
        surface: i32,
    },
    /// Block a planar surface of the geometry along its medial axis, each
    /// quadrangle laid as a face: sides about `size` long, or as few
    /// quadrangles as will do. Fitted to the blocks already next to it, which
    /// are cut where they have too few nodes. `tolerance` is how far the boundary may be
    /// moved to simplify the axis. See [`gecko_geom::medial_blocks`].
    MedialAxisBlocking {
        surface: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tolerance: Option<f64>,
    },
    /// Block several planar surfaces along their medial axes at once, with
    /// as many sides along a curve on both surfaces it bounds: nothing is
    /// cut to fit them. Every planar surface with no blocks on it, when none
    /// is given. See [`gecko_geom::medial_blocks::together`].
    MedialAxisBlockings {
        #[serde(default)]
        surfaces: Vec<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tolerance: Option<f64>,
    },
    /// Show the cross field of a geometric surface — its crosses, its
    /// singularities, and the lines it would be blocked along — or, with
    /// none, show none. Not a change to the model: no step of undo,
    /// nothing in the script.
    ShowCrossField {
        #[serde(default)]
        surface: Option<i32>,
    },
    /// Show the medial axis of a planar surface of the geometry, coloured
    /// by its medial angle, and the quadrangles it cuts the surface into —
    /// or, with none, show none. `tolerance` is how far the boundary may be
    /// moved to simplify it, `size` the length of its pieces. Not a change
    /// to the model. See [`gecko_geom::medial`].
    ShowMedialAxis {
        #[serde(default)]
        surface: Option<i32>,
        #[serde(default)]
        tolerance: Option<f64>,
        #[serde(default)]
        size: Option<f64>,
        /// Show the quadrangles it gives instead, with sides about so long.
        #[serde(default)]
        quads: Option<f64>,
    },
    /// An axis-aligned cube, `origin` being its lowest corner.
    CreateCube {
        origin: [f64; 3],
        size: f64,
    },
    /// Move one node, named by its stable id — never by the identifier the map
    /// derives from darts, which every edit rewrites.
    MoveNode {
        node: u32,
        to: [f64; 3],
        /// Nodes that come along, by the same offset.
        ///
        /// What a drag does when several handles are picked: one of them
        /// follows the pointer and the rest keep station with it. The
        /// offset is the one that was **asked for** — `to` less where
        /// `node` was — so what each of them does with it is its own
        /// business: a node on a curve slides along that curve, a node on
        /// nothing goes where it is put, and a frozen one stays.
        #[serde(default)]
        carrying: Vec<u32>,
        /// How near an unclassified node has to come to a geometric entity
        /// to be taken by it, as a share of the geometry's own size.
        ///
        /// On the command rather than on the session because it is a
        /// property of **this** gesture: dropping a node near a curve is a
        /// different act from dragging one past it, and the interface knows
        /// which it was. Left out, the default stands.
        #[serde(default = "default_snap")]
        snap: f64,
    },
    /// Weld two blocks along a face, each pair of corners meeting at the
    /// point between them.
    ///
    /// Classification comes first: a frozen corner does not move and the
    /// other comes to it, and a welded corner is left on the more
    /// constrained of the two classifications and projected onto it. The
    /// order of the two faces decides nothing but which name survives, and
    /// which claim is kept when the two are tied.
    GlueFaces {
        first: u32,
        second: u32,
    },
    /// Take one block away. Whatever it was glued to keeps its own cells —
    /// they are split off on the way out, not deleted with it.
    RemoveBlock {
        block: u32,
    },
    /// Take several blocks away, as one step.
    RemoveBlocks {
        blocks: Vec<u32>,
    },
    /// Take away one face of a patch.
    ///
    /// Whatever it was welded to keeps its own cells, as for a block. A
    /// face of a block is refused: what that means is to take the block.
    RemoveFace {
        face: u32,
    },
    /// Take several faces of patches away, as one step.
    RemoveFaces {
        faces: Vec<u32>,
    },
    /// Take out the whole sheet of blocks through an edge.
    ///
    /// Whatever was glued to either end of the layer ends up glued to the
    /// other, with the seam half way between.
    RemoveSheet {
        edge: u32,
        /// Whether to close the gap behind the layer. Left out, it closes.
        ///
        /// `false` leaves the two walls the layer was between where they
        /// are, unglued: the model keeps its shape and gains a slot.
        #[serde(default = "closing")]
        close: bool,
    },
    /// Take out the whole chord of blocks through a face.
    ///
    /// The face is given as the pair a click gives — the face and the block
    /// it was picked on — though for a chord the side does not matter: the
    /// same thread runs through the face either way.
    RemoveChord {
        face: u32,
        block: u32,
    },
    /// Lay a layer of hexahedra all the way along a chord: an **o-grid**.
    ///
    /// The side faces of every block of the chord are pillowed and the two
    /// ends are left alone, so each block of the chord becomes five and the
    /// tube stays open at both ends.
    PillowChord {
        face: u32,
        block: u32,
        /// No longer read, as for [`Command::Pillow`]; kept so that a
        /// script that passes it still runs.
        #[serde(default = "default_snap")]
        tolerance: f64,
    },
    /// Cut the whole sheet of hexahedra through an edge, `at` along it.
    ///
    /// The parameter runs the way the sheet reports, so it means the same
    /// side of the sheet on every edge of it, and must fall strictly inside.
    SplitSheet {
        edge: u32,
        at: f64,
    },
    /// Lay a layer of hexahedra along a patch of surface faces.
    ///
    /// Each entry is a face and the block it is taken from. The block may
    /// be left out, and is then found: every face takes the same side of
    /// the surface, and a closed one its inside. The blocks are drawn in
    /// and the layer fills the space, so the model's surface does not move.
    Pillow {
        faces: Vec<PillowFace>,
        /// No longer read: a node drawn in is no longer placed by
        /// proximity but goes where the cells still attached to it allow
        /// (see `Session::settle_pulled`). Kept so that a script that
        /// passes it still runs.
        #[serde(default = "default_snap")]
        tolerance: f64,
    },
    /// Lay a layer of hexahedra round a set of blocks, towards them: along
    /// every face between a block of the set and one outside it and, with
    /// `outer` — the default — along their faces on the outer boundary too.
    PillowBlocks {
        blocks: Vec<u32>,
        #[serde(default = "closing")]
        outer: bool,
    },
    /// Collapse the chord through the face two nodes are opposite corners
    /// of, along that diagonal: in every block of the column the two edges
    /// along it from those corners become one, and the blocks are gone.
    CollapseChord {
        a: u32,
        b: u32,
    },
    /// Lay a **fun sheet** along surfaces of the model: a layer of blocks
    /// along every face on them, parallel to them — one distance from them
    /// all the way along, `share` of the blocks behind on average.
    FunSheet {
        #[serde(default)]
        surfaces: Vec<i32>,
        /// Curves instead of surfaces: a **pair** of 3-fun sheets round
        /// them, laid at once, touching all along the faces between them.
        #[serde(default)]
        curves: Vec<i32>,
        #[serde(default = "default_fun_share")]
        share: f64,
    },
    /// Grow a new block out of each of these faces, along the normal at the
    /// center of each.
    ///
    /// A face is given as the pair a click gives — the face and the block it
    /// was picked on — and none of them moves: each new block is laid
    /// against its own and welded on.
    ///
    /// A list rather than one, because two faces that meet have to go up
    /// **together**: raised one after the other they would each bring their
    /// own copy of the edge they share, and the two new blocks would lean on
    /// each other rather than hold together. Sent as one command, the shared
    /// edge rises once and the blocks are welded along the face it becomes.
    ExtrudeFace {
        faces: Vec<PickedFace>,
        height: f64,
    },
    /// Raise a block out of **every** face of a patch.
    ///
    /// The whole connected component at once, because half of one cannot be
    /// raised: a block welded to an open sheet of faces is not a thing a
    /// 3-map can hold. The blocks come out already glued to each other
    /// along the faces the shared edges were raised into, and the sheet is
    /// consumed — its faces are the bottoms of the blocks now, carrying
    /// what they were classified on.
    ExtrudePatch {
        face: u32,
        height: f64,
    },
    /// Move the nodes to where every block is as near a cube as it can be
    /// — square corners, even spacing — as far as what they are classified
    /// on allows. See `gecko_core::smoothing`.
    ///
    /// Every move is worked out from the same positions, so a symmetric
    /// configuration stays symmetric; `share` is how far the first round
    /// goes. Frozen nodes, nodes on a geometric corner, and nodes on the
    /// blocking's boundary that follow nothing all stay where they are.
    ///
    /// With `method = laplace`, each node towards the middle of the nodes an
    /// edge joins it to instead — see [`Smoother::Laplace`]; `share` is
    /// then how far every round goes towards it.
    Smooth {
        #[serde(default = "default_rounds")]
        rounds: u32,
        #[serde(default = "default_share")]
        share: f64,
        #[serde(default)]
        method: Smoother,
    },
    /// Smooth the mesh rather than the blocking: every node of it towards
    /// where each hexahedron is as near a cube as it can be, sliding along
    /// what it follows. See `Blocking::smooth_mesh`.
    ///
    /// The blocking is not touched, and a mesh made again from it starts
    /// over. A step of undo all the same, which puts the mesh back as it
    /// was: smoothing a mesh until it is right is a thing done a few times
    /// over, and one too many should not cost meshing again.
    SmoothMesh {
        #[serde(default = "default_rounds")]
        rounds: u32,
        #[serde(default = "default_share")]
        share: f64,
        /// Set up and not run: [`Command::SmoothMeshStep`] runs it a slice
        /// at a time, so that a page can draw between slices and say how
        /// far it has got. Journaled and made a step of undo once it ends,
        /// as the rounds it ran — which is what the script says.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        stepwise: bool,
    },
    /// Fill the fluid between a vehicle and the far field round it with
    /// blocks, a layer at a time, from the faces on the vehicle outwards:
    /// see `docs/developer-guide/aero.md`.
    ///
    /// `vehicle` and `far` are surfaces of the geometry, by tag; the front
    /// is every face on the outside of the model that is on the vehicle.
    /// The first layer is `first` thick; the others are laid at even steps
    /// of the share of the way to the far field, the last one on it. With
    /// `insertions`, the second layer — when it is not the last — lays the
    /// patterns of the loops where the front folds.
    AeroBlock {
        vehicle: Vec<i32>,
        far: Vec<i32>,
        #[serde(default = "default_layers")]
        layers: u32,
        first: f64,
        #[serde(default = "default_resolution")]
        resolution: u32,
        #[serde(default = "default_flow_smoothing")]
        smoothing: u32,
        #[serde(default = "default_insertions")]
        insertions: bool,
        /// How long the first cell off the vehicle is: the cells across the
        /// first layer graded from it, and each layer after going on from
        /// the last cell under it. None for cells all the same length.
        ///
        /// A list is the first cell of each layer from the vehicle out:
        /// those past its end go on from the layer under them.
        #[serde(default)]
        wall: Option<PerLayer<f64>>,
        /// How many cells across each layer, from the vehicle out — or one
        /// number for all of them. None leaves it to the mesh's own.
        #[serde(default)]
        segments: Option<PerLayer<u32>>,
        /// Surfaces of one plane the model is cut in half along: a mirror,
        /// not a wall. The layers' nodes on it stay on it.
        #[serde(default)]
        symmetry: Vec<i32>,
    },
    /// Smooth the next `budget` nodes of a stepwise mesh smoothing.
    SmoothMeshStep {
        #[serde(default = "default_budget")]
        budget: usize,
    },
    /// End a stepwise mesh smoothing at the end of the round under way.
    SmoothMeshStop,
    /// Read a geometry from a gmsh surface mesh, replacing whatever was
    /// loaded before. The blocks stay, on nothing: what they were
    /// classified on was the old geometry's.
    ///
    /// The **contents** of the file, not a path to it. A browser has no
    /// filesystem to name, and a command that only one of the two façades
    /// could carry out is the one thing this set is not allowed to grow.
    /// `name` is for the message and nothing else.
    LoadGeometry {
        msh: String,
        #[serde(default)]
        name: String,
    },
    /// Read an exact geometry from a `.gcad` file — NURBS edges and faces,
    /// made from a STEP file by `scripts/step_to_gcad.py` — replacing
    /// whatever was loaded before.
    ///
    /// The contents, like [`LoadGeometry`](Command::LoadGeometry)'s. Drawn
    /// and described from the tessellation in the file; projected onto
    /// exactly.
    LoadCad {
        gcad: String,
        #[serde(default)]
        name: String,
    },
    /// Forget the geometry. The blocks stay, on nothing.
    ClearGeometry,
    /// Read a block structure from a `.gblock` file — see [`blockfile`] —
    /// in place of the one there is. The geometry stays; the blocks come
    /// back on nothing, to be classified onto it.
    ///
    /// The contents, like [`LoadGeometry`](Command::LoadGeometry)'s.
    LoadBlocking {
        gblock: String,
        #[serde(default)]
        name: String,
    },
    /// Build every block at this degree: 1, its edges straight, to
    /// [`curved::MAX_DEGREE`], its edges NURBS following what they are
    /// classified on. See [`curved`].
    SetDegree {
        degree: u32,
    },
    /// Move one control point of a curved cell on nothing — an edge, a
    /// face or a block — to `to`, its weight kept. Only one **inside** the
    /// cell: a control point on its boundary is the cells' around it. At a
    /// degree above 1; see [`shaped`].
    MoveControl {
        cell: CellKind,
        id: u32,
        /// Its place in the cell's control net, one number a direction of
        /// the cell, counted from nought.
        index: Vec<usize>,
        to: [f64; 3],
    },
    /// Put blocks into a group, making the group if there is none of that
    /// name.
    ///
    /// Groups are of **blocks**; a face, an edge or a node is in a group
    /// when a block it bounds is. `written` says whether the group
    /// reaches the mesh as a variable of its own — a group that is only a
    /// way of looking at part of the model says no.
    Group {
        name: String,
        #[serde(default)]
        blocks: Vec<u32>,
        /// Whether the group reaches the mesh as a variable of its own.
        ///
        /// **Left out, it is not changed**: a group is created written,
        /// and `gecko.group("fluid", {7})` on a group that is only a way
        /// of looking at the model must not quietly turn it into part of
        /// the file. Said, it is set — which is how the box in the band
        /// is both ticked and unticked.
        #[serde(default)]
        written: Option<bool>,
        /// Entities of the geometry to put in it too, by tag: hidden with
        /// it, and not picked while hidden.
        #[serde(default, flatten)]
        entities: Entities,
    },
    /// Take blocks out of a group, and entities of the geometry, leaving
    /// the group itself alone.
    Ungroup {
        name: String,
        blocks: Vec<u32>,
        #[serde(default, flatten)]
        entities: Entities,
    },
    /// Give a group another name.
    RenameGroup {
        name: String,
        to: String,
    },
    /// Forget a group. Every block in it is let go of; nothing else
    /// changes, and the bit it held is free for the next one.
    DropGroup {
        name: String,
    },
    /// Back to an empty session: no blocks, no geometry, no composites, no
    /// mesh.
    ///
    /// What replaying a script needs in front of it — a script describes a
    /// session from nothing, and run on top of a model it would describe
    /// something else. One command, so **one step of undo**: a replay
    /// started by mistake is taken back like any other change.
    ///
    /// The journal is not cleared. It is the record of what was done, and
    /// this was done too; a script written out afterwards therefore carries
    /// what came before the reset, and replaying *that* arrives at the same
    /// place, because the reset in the middle of it wipes exactly what the
    /// lines above it built.
    Reset,
    /// Put every node of the blocking on the geometric entity nearest it,
    /// and every edge on what its two ends agree about.
    ///
    /// `tolerance` is a share of the geometry's own size.
    Classify {
        #[serde(default = "default_snap")]
        tolerance: f64,
    },
    /// Put nodes on a geometric entity, or take them off one.
    ///
    /// A list rather than one node, because the interface has a list: four
    /// corners of a box onto the circle they are meant to follow is one
    /// act, and it should be one step of undo and one settling of the
    /// edges and faces above them rather than four of each.
    ClassifyNode {
        nodes: Vec<u32>,
        /// Nothing frees the nodes.
        #[serde(default)]
        on: Option<Place>,
    },
    /// Put edges on an entity of the model, or on several taken as one.
    ///
    /// Inference never puts a cell on more than one entity — the diagonal
    /// of a face has the same two ends as the side beside it — so an edge
    /// that runs along two curves has to be told. It then keeps it for as
    /// long as its ends allow, and is refused here if they do not already:
    /// a class the next settling would take away is not one worth giving.
    ///
    /// Nothing takes them off the model **and keeps them off**: the
    /// settling would otherwise hand straight back what their ends imply,
    /// which is how a cell on the wrong thing is put right by hand. They
    /// stay on nothing until given a class again, or until `classify`.
    ClassifyEdge {
        edges: Vec<u32>,
        #[serde(default)]
        on: Option<Place>,
    },
    /// Put faces on a surface, or on several taken as one, or on nothing.
    /// See [`ClassifyEdge`](Command::ClassifyEdge).
    ///
    /// With `down`, the face is said to **cover** what it is put on, and its
    /// boundary goes on that boundary: each corner onto the nearest point
    /// of the rim — a corner of the rim within the snap tolerance, or else
    /// the rim curve — and each side along the curve, or the two adjacent
    /// curves, its ends are on. One gesture instead of one per cell.
    ClassifyFace {
        faces: Vec<u32>,
        #[serde(default)]
        on: Option<Place>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        down: bool,
    },
    /// Merge curves, or surfaces, of the geometry into one.
    ///
    /// Said once of the model rather than of every cell on it: the merged
    /// entity then stands in for its pieces everywhere — proximity finds it,
    /// `classify` puts cells on it, and the joins between the pieces it
    /// swallows stop being anywhere a node can be. What a CAD export cuts a
    /// closed curve or a closed surface into, put back together.
    Merge {
        dim: u8,
        tags: Vec<i32>,
    },
    /// Merge whatever meets smoothly: surfaces across a curve within
    /// `angle` degrees of flat, then curves at a corner within `angle` of
    /// straight, beyond how much they turn anyway.
    MergeSmooth {
        #[serde(default = "default_merge_angle")]
        angle: f64,
    },
    /// Stop nodes moving, or let them move again.
    FreezeNode {
        nodes: Vec<u32>,
        frozen: bool,
    },
    /// Say how many segments the sheet through this edge is divided into
    /// when the blocking is meshed.
    ///
    /// On the whole sheet, which is the only way it can mean anything: an
    /// edge divided into four against its neighbor's five leaves a face
    /// with nothing to match along.
    SetSegments {
        edge: u32,
        segments: u32,
    },
    /// Discretise every block into hexahedra, and keep the result.
    ///
    /// Kept rather than handed back, because two things want it — the
    /// picture and the file — and meshing twice to answer the same
    /// question twice would be a waste of the only expensive thing here.
    ///
    /// It does **not** change the blocking, so it is not a step of undo.
    /// It is dropped the moment the blocking changes, because a mesh of a
    /// model you have since edited is a lie, and a lie that looks right.
    Mesh {
        #[serde(default = "default_segments")]
        segments: u32,
    },
    /// Forget the mesh.
    ClearMesh,
    /// Show the sheet through an edge — or through the edge two nodes are
    /// the ends of — apart from the rest: its blocks (`primal`), the
    /// surface through the middles of its edges (`dual`), or its cells of
    /// the mesh (`mesh`). See [`overlays`]. Not a change to the model: no
    /// step of undo, nothing in the script.
    ShowSheet {
        #[serde(default)]
        edge: Option<u32>,
        #[serde(default)]
        nodes: Option<[u32; 2]>,
        #[serde(flatten)]
        style: overlays::Style,
    },
    /// Show the chord through a face, named from a block of it.
    ShowChord {
        face: u32,
        block: u32,
        #[serde(flatten)]
        style: overlays::Style,
    },
    /// Show the three sheets through a block, one color each.
    ShowSheetsOf {
        block: u32,
        #[serde(flatten)]
        style: overlays::Style,
    },
    /// Show the three chords through a block, one color each.
    ShowChordsOf {
        block: u32,
        #[serde(flatten)]
        style: overlays::Style,
    },
    /// Show every sheet of the blocking, one color each.
    ShowAllSheets {
        #[serde(flatten)]
        style: overlays::Style,
    },
    /// Show every chord of the blocking, one color each.
    ShowAllChords {
        #[serde(flatten)]
        style: overlays::Style,
    },
    /// Show these planes, in place of any shown before — none to show
    /// none: each a square across the model, a color each. See
    /// [`mirrored`]. Not a change to the model: no step of undo, nothing
    /// in the script.
    ShowPlanes {
        #[serde(default)]
        planes: Vec<GivenPlane>,
    },
    /// Put the image of every block across a plane, glued to it along the
    /// plane: blocks on one side, nodes within `tolerance` of the plane —
    /// a share of the model's size — put in it and shared. See
    /// [`mirrored`].
    Mirror {
        plane: GivenPlane,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tolerance: Option<f64>,
    },
    /// Move the nodes so that the block structure is its own mirror image
    /// in a plane, its segments and gradings with them. See [`mirrored`].
    Symmetrize {
        plane: GivenPlane,
    },
    /// Make the mesh exactly symmetric about a plane the block structure
    /// is symmetric about. See [`mirrored`].
    SymmetrizeMesh {
        plane: GivenPlane,
    },
    /// Stop showing some sheets or chords — one, or a list — or all.
    Hide {
        #[serde(default)]
        id: Option<overlays::OneOrMany<u32>>,
    },
    /// Put the block structure back the way it was before the last command
    /// that changed it.
    ///
    /// A command like any other, so that both façades get it for nothing and
    /// neither can implement its own. It is the one command that is not
    /// itself undoable: it takes a state off the stack rather than putting
    /// one on, which is what makes pressing it twice go back two steps.
    Undo,
    /// How many steps back [`Command::Undo`] can go.
    ///
    /// Shortening the history throws away the oldest states at once rather
    /// than waiting for them to fall off the end: a setting that only takes
    /// effect later is a setting nobody can tell the effect of.
    SetHistory {
        steps: usize,
    },
    /// Add one block: a box round the geometry, or round part of it.
    ///
    /// An empty `surfaces` means all of them.
    BoxGeometry {
        #[serde(default)]
        surfaces: Vec<i32>,
        #[serde(default = "default_margin")]
        margin: f64,
    },
}

/// A plane, as a command names it: a point of it and a normal to it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GivenPlane {
    pub point: [f64; 3],
    pub normal: [f64; 3],
}

/// A face, and which of its blocks it was picked on.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PickedFace {
    pub face: u32,
    pub block: u32,
}

impl From<PickedFace> for PillowFace {
    fn from(p: PickedFace) -> Self {
        PillowFace {
            face: p.face,
            block: Some(p.block),
        }
    }
}

/// A face of a pillow surface, and maybe the block it is taken from. Left
/// out, the side is found: see [`Blocking::pillow_sides`].
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PillowFace {
    pub face: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub message: String,
    /// The line of Lua that would have made this command, for a console to
    /// echo. Absent for the commands that leave no line — an undo takes
    /// one off, and a setting is not a step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// The view is stale and must be re-fetched. The kernel says so; a client
    /// never guesses, which is what keeps the two from drifting apart.
    pub view_changed: bool,
}

pub struct Session {
    blocking: Blocking,
    /// Nodes the command being run put there **deliberately unclassified**,
    /// which the settling must therefore leave alone.
    ///
    /// A slab's inner corners are the case: they are inside the material,
    /// they follow nothing, and each of them has its outer opposite — which
    /// *is* classified — as a neighbor. `settle_fresh` keeps fresh nodes
    /// that are beside a classified one, so without this it would project
    /// them onto the surface and flatten the slab to nothing.
    ///
    /// Here rather than on `Outcome` because it is nobody's business
    /// outside this one step: no client ever sees it, and it is emptied at
    /// the top of every command.
    left_free: Vec<CellId>,
    /// The geometry the blocks are meant to follow, once one is loaded.
    ///
    /// Beside the blocking rather than inside it: nothing in a combinatorial
    /// map wants to know about triangles, and the day a cell is classified
    /// onto a surface it will be the cell that holds the name of the
    /// surface, not the surface that holds a list of cells.
    geometry: Option<Arc<Geometry>>,
    /// The composites named over that geometry: a side is a run of curves,
    /// and a cell is classified on one entity, so a side has to be one.
    ///
    /// Beside the geometry rather than in it, because the geometry is
    /// shared — every state the undo stack holds points at the same one —
    /// and because this table is **monotone**: an undo that takes back the
    /// operation which made a composite leaves a name nobody uses, where
    /// removing it would leave a cell classified on nothing at all.
    composites: Composites,
    /// Bumped whenever the geometry is replaced or dropped.
    ///
    /// This is how a client knows to re-fetch a buffer it would otherwise
    /// have to guess about. A number it compares with its own beats a flag
    /// on an outcome, because it is just as right for a change this client
    /// did not make — someone typing `load_geometry` into the console.
    geometry_generation: u32,
    /// Kept between views so the scene does not slide every time something
    /// moves. See [`view::stable_center`].
    origin: Option<[f64; 3]>,
    /// What the free cells of the curved blocking have been made beyond
    /// their default shapes: see [`shaped`]. Part of the state, so that an
    /// undo takes a reshaping back with the rest.
    shapes: shaped::Shapes,
    /// What the session looked like before each of the last few commands,
    /// oldest at the front.
    ///
    /// Whole states rather than a journal of commands to replay. Both would
    /// give the right answer, and the state is the one that gives it in the
    /// same *names*: a replay rebuilds the model, and a rebuilt model hands
    /// out fresh identifiers, so every name a client was holding — the node
    /// it has selected, the face it has lit — would quietly come to mean
    /// something else, or nothing. See [`Blocking::snapshot`].
    past: VecDeque<State>,
    /// How many of those to keep.
    steps: usize,
    /// The last mesh built, and a number that counts the builds.
    ///
    /// Beside the blocking rather than in it, like the geometry and for
    /// the same reason: a combinatorial map of blocks has no business
    /// holding a hundred thousand hexahedra. The number is how a client
    /// knows the picture it is holding is not the current one — the same
    /// bargain as `geometry_generation`.
    mesh: Option<Mesh>,
    mesh_generation: u32,
    /// The sheets and chords shown, and a number that counts every change
    /// to what they look like. Not state: no undo, no script; dropped when
    /// the blocking's topology changes.
    overlays: Vec<overlays::Overlay>,
    overlay_next: u32,
    overlay_generation: u32,
    /// A mesh smoothing under way, taken a slice at a time.
    smoothing_mesh: Option<Stepping>,
    /// The fields the last `aero_block` was steered by, to be looked at.
    fields: Option<gecko_geom::field::Fields>,
    /// The planes shown, drawn with the sheets and chords and counted by
    /// their generation. Not state, like them.
    planes_shown: Vec<GivenPlane>,
    /// The cross field shown, drawn: not state either.
    cross_field: Option<framed::FieldShown>,
    medial_axis: Option<framed::FieldShown>,
    /// The section the page looks through, `{nx, ny, nz, d}` in model
    /// coordinates: the cells whose middle is beyond `n · x = d` on the
    /// side `n` points to are left out of the mesh buffer, as
    /// `gecko.render`'s `cut` leaves them out of a picture. A way of
    /// looking, like the planes shown: not undone, not in the script.
    section: Option<[f64; 4]>,
    /// The planes of symmetry last found, and the geometry and tolerance
    /// they were found for: finding them reads every node of the model,
    /// and the page asks every time it draws the list.
    planes_found: std::cell::RefCell<Option<(usize, u64, Vec<gecko_geom::Symmetry>)>>,
    /// The box round the geometry, and which geometry it was worked out
    /// for — the Arc's address. See [`settle_origin`][Self::settle_origin].
    geometry_box: Option<(usize, [f64; 3], [f64; 3])>,
    /// What the groups of blocks are called, and which reach the mesh.
    /// Beside the block structure rather than in it, like the composites
    /// and for the same reason: the model holds which blocks are in a
    /// group, and the words for them are not the model's business.
    groups: Groups,
    /// How near a node has to be to the geometry to be taken by it, as a
    /// share of the model's size — the last one [`Command::Classify`] was
    /// given, or the kernel's own until somebody says.
    ///
    /// Remembered because the nodes an operation makes are judged by it,
    /// and the right yardstick for that is the one whoever is working said
    /// to use: somebody classifying at five percent means five percent.
    /// A setting rather than state, so an undo does not put an old one
    /// back — like how many steps of history there are.
    tolerance: f64,
    /// The degree every block is built at: 1, its edges straight, to
    /// [`curved::MAX_DEGREE`]. State, unlike the tolerance: it changes what
    /// the blocks **are**, and an undo of setting it puts the old one back.
    degree: u32,
    /// Everything that was done, in order, as the commands that did it.
    ///
    /// This is the session's history, and it is kept here rather than in
    /// any client because both of them — the mouse and the console — go
    /// through this one door. [`script::write`] turns it into Lua.
    journal: Vec<Command>,
}

/// A session as it stood, as far as anything outside can tell.
///
/// The geometry is shared rather than copied: it is the big object, it is
/// read-only once loaded, and loading one is the only thing that can replace
/// it. Five undo steps therefore cost five block structures and no
/// triangles at all.
struct Stepping {
    smoothing: gecko_core::smoothing::MeshSmoothing,
    /// The session before it began, the mesh with it: what undo goes back to.
    before: State,
    share: f64,
}

struct State {
    blocking: Blocking,
    /// The mesh a smoothing of it replaced, and nothing for any other
    /// step: undoing a mesh smoothing puts this back, where undoing an edit
    /// of the blocking drops the mesh, which no longer fits it.
    mesh: Option<Mesh>,
    geometry: Option<Arc<Geometry>>,
    /// Kept beside the geometry rather than inside it, and so saved here
    /// too: `Reset` empties them, and an undo of a reset that gave the
    /// blocking back but not the sides it was classified on would leave a
    /// model classified on entities nothing could resolve.
    composites: Composites,
    /// The same for what the groups are called. Which blocks are in them
    /// travels in the block structure, so the two have to go back
    /// together or a group would come back nameless.
    groups: Groups,
    origin: Option<[f64; 3]>,
    degree: u32,
    shapes: shaped::Shapes,
    /// How long the journal was. An undo cuts it back to here, so the
    /// script always describes the session as it now stands rather than
    /// everything anybody ever tried.
    journal: usize,
}

/// How many times a fun sheet is laid, each thinner than the last, before
/// it is left as it is with the blocks it inverted.
const FUN_SHEET_TRIES: usize = 6;
/// How much thinner each time.
const FUN_SHEET_THINNER: f64 = 0.7;

impl Session {
    pub fn new() -> Result<Self, SessionError> {
        Ok(Session {
            blocking: Blocking::new()?,
            left_free: Vec::new(),
            geometry: None,
            composites: Composites::default(),
            geometry_box: None,
            groups: Groups::new(),
            geometry_generation: 0,
            origin: None,
            past: VecDeque::new(),
            steps: HISTORY_STEPS,
            mesh: None,
            mesh_generation: 0,
            overlays: Vec::new(),
            overlay_next: 1,
            overlay_generation: 0,
            smoothing_mesh: None,
            fields: None,
            planes_shown: Vec::new(),
            cross_field: None,
            medial_axis: None,
            section: None,
            planes_found: std::cell::RefCell::new(None),
            tolerance: SNAP_SHARE,
            degree: 1,
            shapes: shaped::Shapes::default(),
            journal: Vec::new(),
        })
    }

    pub fn blocking(&self) -> &Blocking {
        &self.blocking
    }

    /// The composites named over the geometry: what a [`Model`] over it
    /// is made with.
    pub fn composites(&self) -> &Composites {
        &self.composites
    }

    /// What the free cells of the curved blocking have been made: see
    /// [`shaped`].
    pub fn shapes(&self) -> &shaped::Shapes {
        &self.shapes
    }

    pub fn geometry(&self) -> Option<&Geometry> {
        self.geometry.as_deref()
    }

    /// How many steps back it can go, and how many it has.
    pub fn history(&self) -> (usize, usize) {
        (self.steps, self.past.len())
    }

    /// The one mutation path.
    pub fn apply(&mut self, command: Command) -> Result<Outcome, SessionError> {
        // The two that are about the history rather than about the model.
        // Neither leaves a state behind: an undo that remembered what it
        // undid would be a toggle, and a setting is not a step.
        // A stepwise smoothing of the mesh: its start and its slices are
        // not steps of their own. Anything else ends one under way first,
        // with the round it is in, so that it is journaled and undone as
        // the rounds it ran.
        match command {
            Command::SmoothMesh {
                rounds,
                share,
                stepwise: true,
            } => return self.begin_mesh_smoothing(rounds, share),
            Command::SmoothMeshStep { budget } => return Ok(self.step_mesh_smoothing(budget)),
            Command::SmoothMeshStop => {
                if let Some(running) = &mut self.smoothing_mesh {
                    running.smoothing.stop();
                }
                return Ok(Outcome {
                    script: None,
                    message: "stopping at the end of this round".to_string(),
                    view_changed: false,
                });
            }
            _ => self.finish_mesh_smoothing(),
        }
        match command {
            Command::Undo => {
                let seen = self.topology();
                let done = self.undo();
                self.settle_overlays(seen);
                return done;
            }
            Command::SetHistory { steps } => return Ok(self.set_history(steps)),
            Command::ShowSheet { .. }
            | Command::ShowChord { .. }
            | Command::ShowSheetsOf { .. }
            | Command::ShowChordsOf { .. }
            | Command::ShowAllSheets { .. }
            | Command::ShowAllChords { .. }
            | Command::Hide { .. } => return self.show(command),
            Command::ShowPlanes { planes } => return self.show_planes(planes),
            Command::ShowCrossField { surface } => return self.show_cross_field(surface),
            Command::ShowMedialAxis {
                surface,
                tolerance,
                size,
                quads,
            } => return self.show_medial_axis(surface, tolerance, size, quads),
            _ => {}
        }
        let seen = self.topology();

        // Before the command, because that is the state being left; kept in
        // hand rather than pushed, because a command that fails or changes
        // nothing is not a step back either. Copying the structure costs
        // about what one refresh of the view costs, which is the right price
        // for being able to take a thing back.
        //
        // Taken even with the history switched off, and that is not the
        // same thing: the setting says how many states are **kept**, and
        // this one is held for the length of one command. It is what puts
        // the model back when the command fails. An operation that gives up
        // half way — a layer removed and a seam left unsewn — would
        // otherwise leave the model with a hole in it and the reply saying
        // nothing happened.
        let mut before = self.capture()?;
        // A mesh smoothing changes the mesh and not the blocking, so it is
        // the mesh that has to come back.
        let smoothing_mesh = matches!(
            command,
            Command::SmoothMesh { .. } | Command::SymmetrizeMesh { .. }
        );
        if smoothing_mesh {
            before.mesh = self.mesh.clone();
        }
        // Whatever the last command left here is spent. A command that does
        // not set it leaves nothing free on purpose, which is the usual case.
        self.left_free.clear();
        // Where the nodes end, so that the ones the command is about to
        // make can be told from the ones it renames.
        let mark = self.blocking.corner_mark();
        // Kept before the command is consumed, and trimmed: a geometry
        // command carries the whole file, and the journal wants the name.
        let written = trim(command.clone());
        let mut outcome = match self.run(command) {
            Ok(outcome) => outcome,
            Err(e) => {
                self.restore(before);
                return Err(e);
            }
        };
        outcome.script = Some(script::line(&written));
        self.journal.push(written);
        if outcome.view_changed {
            self.settle_overlays(seen);
        }
        if smoothing_mesh && self.steps > 0 {
            self.push(before);
            return Ok(outcome);
        }
        if outcome.view_changed {
            if self.steps > 0 {
                self.push(before);
            }
            self.settle_origin();
            // The nodes this command made, onto the model if they are on
            // it — bar the ones it left free on purpose. Before the settling
            // below, which reads what they say.
            let free = std::mem::take(&mut self.left_free);
            self.settle_fresh(mark, &free);
            // Every edge, after anything that touched the model. An edge's
            // classification is a statement about its two ends, so it is
            // out of date the moment either of them is — and a cut makes
            // edges nobody has ever classified. Two table lookups apiece,
            // no geometry measured.
            self.settle_classification();
            // A cell gone, or put on the geometry, has no shape of its own.
            self.shapes.retain_live(&self.blocking);
            // A mesh of a blocking that has since changed is a lie, and a
            // lie that looks right. The number goes up so that a client
            // holding the picture learns it has gone.
            self.drop_mesh();
        }
        Ok(outcome)
    }

    /// The curved cells as they are, for an operation to hand on to the
    /// cells it makes: nothing at degree 1. See [`inherit`].
    fn before(&self) -> inherit::Before {
        if self.degree <= 1 {
            return inherit::Before::default();
        }
        let (edges, patches, volumes) = self.curved();
        let ends: BTreeMap<CellId, [CellId; 2]> = self
            .blocking
            .edges_in_full()
            .map(|(e, ends, _, _)| (e, ends))
            .collect();
        let edges = edges
            .into_iter()
            .filter_map(|(e, c)| ends.get(&e).map(|x| (e, (c, *x))))
            .collect();
        let faces = patches
            .into_iter()
            .map(|(f, p)| (f, (p.surface, p.corners)))
            .collect();
        let corners: BTreeMap<CellId, [CellId; 8]> = self
            .blocking
            .hexes()
            .into_iter()
            .map(|h| (h.block, h.corners))
            .collect();
        let blocks = volumes
            .into_iter()
            .filter_map(|(b, v)| corners.get(&b).map(|c| (b, (v, *c))))
            .collect();
        inherit::Before::new(&edges, &faces, &blocks)
    }

    /// Every new free cell made what it is the part of: edges first, then
    /// faces over them, then blocks — each one's difference taken from the
    /// default it has once the cells under it are what they inherited.
    fn inherit_shapes(&mut self, before: &inherit::Before, places: &inherit::Places) {
        if before.is_empty() {
            return;
        }
        let mut edges: Vec<(CellId, inherit::Made)> = Vec::new();
        for (edge, ends, _, on) in self.blocking.edges_in_full() {
            // On a curve, the curve; on a surface or on nothing, what it is
            // the part of — when it is new, or a corner of it has moved.
            if on.is_some_and(|on| on.dim != gecko_geom::SURFACE)
                || (before.had(1, edge) && !places.touched(&ends))
            {
                continue;
            }
            if let Some(t) = inherit::target(before, places, &ends) {
                edges.push((edge, t));
            }
        }
        let mut faces: Vec<(CellId, inherit::Made)> = Vec::new();
        for face in self.blocking.face_names() {
            if self.blocking.face_class(face).is_some() {
                continue;
            }
            let Some((corners, _)) = self.blocking.face_cells(face) else {
                continue;
            };
            if before.had(2, face) && !places.touched(&corners) {
                continue;
            }
            if let Some(t) = inherit::target(before, places, &corners) {
                faces.push((face, t));
            }
        }
        let mut blocks: Vec<(CellId, inherit::Made)> = Vec::new();
        for hex in self.blocking.hexes() {
            if before.had(3, hex.block) && !places.touched(&hex.corners) {
                continue;
            }
            if let Some(t) = inherit::target(before, places, &hex.corners) {
                blocks.push((hex.block, t));
            }
        }
        self.apply_targets(edges, faces, blocks);
    }

    /// Make these cells what they are to be: edges first, then faces over
    /// them, then blocks — each one's difference taken from the default it
    /// has once the cells under it are what they are to be.
    fn apply_targets(
        &mut self,
        mut edges: Vec<(CellId, inherit::Made)>,
        mut faces: Vec<(CellId, inherit::Made)>,
        mut blocks: Vec<(CellId, inherit::Made)>,
    ) {
        // Each cell to be worked out again is first what it is by default:
        // a difference it had was from where it used to be.
        if !edges.is_empty() {
            for (edge, _) in &edges {
                self.shapes.edges.remove(edge);
                self.shapes.edges_on.remove(edge);
            }
            let curves = self.curves_only();
            for (edge, t) in edges.drain(..) {
                if let Some(d) = curves.get(&edge) {
                    self.keep_difference(CellKind::Edge, edge, &t, &d.homogeneous());
                }
            }
        }
        if !faces.is_empty() {
            for (face, _) in &faces {
                self.shapes.faces.remove(face);
            }
            let wanted: BTreeSet<CellId> = faces.iter().map(|(f, _)| *f).collect();
            let patches = self.patches_only(|f| wanted.contains(&f));
            for (face, t) in faces.drain(..) {
                if let Some(p) = patches.get(&face) {
                    self.keep_difference(CellKind::Face, face, &t, &p.surface.homogeneous());
                }
            }
        }
        if !blocks.is_empty() {
            for (block, _) in &blocks {
                self.shapes.blocks.remove(block);
            }
            // Only the faces of these blocks: a volume needs its own six.
            let wanted: BTreeSet<CellId> = blocks.iter().map(|(b, _)| *b).collect();
            let faces: BTreeSet<CellId> = self
                .blocking
                .hexes()
                .into_iter()
                .filter(|h| wanted.contains(&h.block))
                .flat_map(|h| h.faces)
                .collect();
            let patches = self.patches_only(|f| faces.contains(&f));
            let volumes =
                curved::block_volumes(&self.blocking, &patches, &self.shapes, self.degree as usize);
            for (block, t) in blocks.drain(..) {
                if let Some(v) = volumes.get(&block) {
                    self.keep_difference(CellKind::Block, block, &t, &v.homogeneous());
                }
            }
        }
    }

    /// The second stage of a smoothing, at a degree above 1: the control
    /// nets of the blocks smoothed as one hexahedral mesh, the corners of
    /// the blocking and the control points inside its free cells all moving
    /// together — see [`net`]. Each cell is then made what its net says.
    /// How far the furthest point went.
    fn smooth_nets(&mut self, rounds: u32, share: f64) -> Result<f64, SessionError> {
        if self.degree <= 1 || rounds == 0 {
            return Ok(0.0);
        }
        let (curves, patches, volumes) = self.curved();
        let nodes: Vec<(CellId, Option<On>)> = self
            .blocking
            .smoothing_nodes(&[])
            .into_iter()
            .map(|n| (n, self.blocking.node_class(n)))
            .collect();
        let (furthest, net, targets) = {
            let cells = net::Cells::new(&self.blocking, &curves, &patches, &volumes);
            let Some(mut net) = net::build(&cells, &nodes) else {
                return Ok(0.0);
            };
            let model = self
                .geometry
                .as_deref()
                .map(|g| Model::new(g, &self.composites));
            let furthest = gecko_core::smoothing::relax(
                &mut net.points,
                &net.hexes,
                &[],
                &net.movable,
                rounds,
                share.clamp(0.0, 1.0),
                |on, at| model.as_ref().and_then(|m| m.project(on.dim, on.tag, at)),
            );
            if furthest == 0.0 {
                return Ok(0.0);
            }
            // What each free cell is to be, read off the net.
            let mut edges = Vec::new();
            for (e, c) in &curves {
                if self.blocking.edge_class(*e).is_some() {
                    continue;
                }
                if let Some(t) = net::reshaped(&c.homogeneous(), &net, |k| cells.of_edge(*e, k[0]))
                {
                    edges.push((*e, inherit::Made::Exact(t)));
                }
            }
            let mut faces = Vec::new();
            for (f, p) in &patches {
                if self.blocking.face_class(*f).is_some() {
                    continue;
                }
                let shape = p.surface.homogeneous();
                if let Some(t) = net::reshaped(&shape, &net, |k| cells.of_face(*f, k[0], k[1])) {
                    faces.push((*f, inherit::Made::Exact(t)));
                }
            }
            let mut blocks = Vec::new();
            for hex in self.blocking.hexes() {
                let Some(v) = volumes.get(&hex.block) else {
                    continue;
                };
                if let Some(t) = net::reshaped(&v.homogeneous(), &net, |k| {
                    cells.of_block(&hex, k[0], k[1], k[2])
                }) {
                    blocks.push((hex.block, inherit::Made::Exact(t)));
                }
            }
            (furthest, net, (edges, faces, blocks))
        };
        for (name, _) in &nodes {
            if let Some(&n) = net.index.get(&net::Key::Node(*name)) {
                self.blocking.set_position(*name, net.points[n])?;
            }
        }
        let (edges, faces, blocks) = targets;
        self.apply_targets(edges, faces, blocks);
        Ok(furthest)
    }

    /// Keep what a cell is to be as its difference from what it is by
    /// default: none at all when there is none to speak of.
    fn keep_difference(
        &mut self,
        cell: CellKind,
        name: CellId,
        made: &inherit::Made,
        default: &gecko_geom::nurbs::Spline,
    ) {
        let fitted;
        let target = match made {
            // An edge's ends at weight one, as every default's are: the same
            // curve, so that a difference nought at its ends is exactly it.
            // A piece of a rational block is rational, and its ends need
            // not be.
            inherit::Made::Exact(t) if cell == CellKind::Edge => {
                let Some(c) = t
                    .to_curve()
                    .ok()
                    .and_then(|c| c.with_unit_end_weights().ok())
                else {
                    return;
                };
                fitted = c.homogeneous();
                &fitted
            }
            inherit::Made::Exact(t) => t,
            inherit::Made::Fit(old, corners) => {
                // The default's inside fitted, by least squares, to the old
                // shape over the span of the corners; its boundary kept.
                let d = default.normalized();
                let params: Vec<Vec<f64>> = d
                    .counts()
                    .iter()
                    .map(|n| {
                        let m = (4 * n).max(12);
                        (0..=m).map(|i| i as f64 / m as f64).collect()
                    })
                    .collect();
                let dims = params.len();
                let total: usize = params.iter().map(Vec::len).product();
                let mut values = Vec::with_capacity(total);
                let mut t = vec![0.0; dims];
                for n in 0..total {
                    let mut rest = n;
                    for k in (0..dims).rev() {
                        t[k] = params[k][rest % params[k].len()];
                        rest /= params[k].len();
                    }
                    let at = inherit::span(corners, &t);
                    values.push(old.eval(&at[..old.dims()]));
                }
                let Ok(f) = d.fit_interior(&params, &values) else {
                    return;
                };
                fitted = f;
                &fitted
            }
        };
        if cell == CellKind::Edge {
            let on = self.blocking.edge_class(name);
            self.shapes.edges_on.insert(name, on);
        }
        let table = match cell {
            CellKind::Edge => &mut self.shapes.edges,
            CellKind::Face => &mut self.shapes.faces,
            CellKind::Block => &mut self.shapes.blocks,
        };
        let Ok((t, d)) = gecko_geom::nurbs::Spline::compatible(target, default) else {
            return;
        };
        let Ok(delta) = t.minus(&d) else { return };
        let delta = shaped::interior_only(&delta);
        if delta.size() <= 1e-12 * (1.0 + d.size()) {
            table.remove(&name);
        } else {
            table.insert(name, delta);
            let frame = self.frame_of(cell, name);
            self.frames(cell).insert(name, frame);
        }
    }

    /// Where a cell's corners are now: what its difference, taken now,
    /// is turned and scaled from as they move.
    fn frame_of(&self, cell: CellKind, name: CellId) -> shaped::Frame {
        let corners: Vec<CellId> = match cell {
            CellKind::Edge => self
                .blocking
                .edge_ends(name)
                .map(|(p, q)| vec![p, q])
                .unwrap_or_default(),
            CellKind::Face => self
                .blocking
                .face_cells(name)
                .map(|(c, _)| c.to_vec())
                .unwrap_or_default(),
            CellKind::Block => self
                .blocking
                .hexes()
                .into_iter()
                .find(|h| h.block == name)
                .map(|h| h.corners.to_vec())
                .unwrap_or_default(),
        };
        shaped::frame_of(&self.blocking, &corners)
    }

    fn frames(&mut self, cell: CellKind) -> &mut BTreeMap<CellId, shaped::Frame> {
        match cell {
            CellKind::Edge => &mut self.shapes.edges_at,
            CellKind::Face => &mut self.shapes.faces_at,
            CellKind::Block => &mut self.shapes.blocks_at,
        }
    }

    /// See [`Command::MoveControl`].
    fn move_control(
        &mut self,
        cell: CellKind,
        name: CellId,
        index: &[usize],
        to: [f64; 3],
    ) -> Result<Outcome, SessionError> {
        let word = cell.word();
        if self.degree <= 1 {
            return Err(SessionError::BadCommand(
                "a block of degree 1 has no control points of its own — gecko.set_degree(p) first"
                    .to_string(),
            ));
        }
        let classified = match cell {
            CellKind::Edge => self.blocking.edge_class(name).is_some(),
            CellKind::Face => self.blocking.face_class(name).is_some(),
            CellKind::Block => false,
        };
        if classified {
            return Err(SessionError::Unplaceable(format!(
                "{word} {} is on the geometry, and its shape is the geometry's",
                name.get().map_or(-1, i64::from)
            )));
        }
        let (edges, patches, volumes) = self.curved();
        let current = match cell {
            CellKind::Edge => edges.get(&name).map(|c| c.homogeneous()),
            CellKind::Face => patches.get(&name).map(|p| p.surface.homogeneous()),
            CellKind::Block => volumes.get(&name).map(|v| v.homogeneous()),
        }
        .ok_or_else(|| {
            SessionError::BadCommand(format!(
                "there is no curved {word} {}",
                name.get().map_or(-1, i64::from)
            ))
        })?;
        let inside = index.len() == current.dims()
            && index
                .iter()
                .zip(current.counts())
                .all(|(i, n)| *i > 0 && i + 1 < *n);
        if !inside {
            return Err(SessionError::BadCommand(format!(
                "{index:?} is not a control point inside the {word}, whose net is {:?} — \
                 one on its boundary is the cells' around it",
                current.counts()
            )));
        }
        let was = current.point(index);
        let w = was[3];
        let bump = current
            .with_point(index, [to[0] * w, to[1] * w, to[2] * w, w])
            .minus(&current)
            .expect("the same spline, one point moved");
        let degree = self.degree as usize;
        if cell == CellKind::Edge {
            let on = self.blocking.edge_class(name);
            self.shapes.edges_on.insert(name, on);
        }
        // What the cell has now, turned as its corners have been: the move
        // is added to that, and both are kept from where the corners are.
        let had = match cell {
            CellKind::Edge => self.shapes.edge(name, &self.blocking),
            CellKind::Face => self.shapes.face(name, &self.blocking),
            CellKind::Block => self.shapes.block(name, &self.blocking),
        };
        let delta = match had.and_then(|d| shaped::at_most(&d, degree)) {
            Some(d) => shaped::shaped(&d, &bump).ok_or_else(|| {
                SessionError::BadCommand(format!("the {word}'s shape would not take the move"))
            })?,
            None => bump,
        };
        let frame = self.frame_of(cell, name);
        self.frames(cell).insert(name, frame);
        let table = match cell {
            CellKind::Edge => &mut self.shapes.edges,
            CellKind::Face => &mut self.shapes.faces,
            CellKind::Block => &mut self.shapes.blocks,
        };
        table.insert(name, delta);
        Ok(Outcome {
            script: None,
            message: format!(
                "control point {index:?} of {word} {} moved",
                name.get().map_or(-1, i64::from)
            ),
            view_changed: true,
        })
    }

    fn drop_mesh(&mut self) {
        if self.mesh.take().is_some() {
            self.mesh_generation += 1;
        }
    }

    /// Set a stepwise mesh smoothing up. One already under way ends first.
    fn begin_mesh_smoothing(&mut self, rounds: u32, share: f64) -> Result<Outcome, SessionError> {
        self.finish_mesh_smoothing();
        let Some(mesh) = &self.mesh else {
            return Err(SessionError::BadCommand(
                "there is no mesh to smooth: mesh the blocking first".to_string(),
            ));
        };
        let smoothing = self.blocking.mesh_smoothing(mesh, rounds, share);
        let mut before = self.capture()?;
        before.mesh = Some(mesh.clone());
        self.smoothing_mesh = Some(Stepping {
            smoothing,
            before,
            share,
        });
        Ok(Outcome {
            script: None,
            message: format!("smoothing the mesh — round 1 of {rounds}"),
            view_changed: false,
        })
    }

    /// The next slice of the mesh smoothing under way, and how far it has
    /// got; the whole of what it did, once it is over.
    fn step_mesh_smoothing(&mut self, budget: usize) -> Outcome {
        let Session {
            blocking: _,
            geometry,
            composites,
            mesh,
            smoothing_mesh,
            ..
        } = self;
        let (Some(running), Some(mesh)) = (smoothing_mesh.as_mut(), mesh.as_mut()) else {
            // A smoothing of a mesh that is not there any more is over.
            *smoothing_mesh = None;
            return Outcome {
                script: None,
                message: "no smoothing under way".to_string(),
                view_changed: false,
            };
        };
        let model = geometry.as_deref().map(|g| Model::new(g, composites));
        let (round, _) = running.smoothing.rounds();
        let done = running
            .smoothing
            .advance(&mut mesh.points, budget.max(1), |on, at| {
                model.as_ref().and_then(|m| m.project(on.dim, on.tag, at))
            });
        // Drawn again at the end of every round, not of every slice: the
        // skin of a big mesh is a lot to send for a slice's worth of change.
        if running.smoothing.rounds().0 != round {
            self.mesh_generation += 1;
        }
        if done {
            return self.record_mesh_smoothing();
        }
        let running = self.smoothing_mesh.as_ref().expect("under way");
        let (round, rounds) = running.smoothing.rounds();
        Outcome {
            script: None,
            message: format!(
                "smoothing the mesh — round {} of {rounds}, {:.0}%",
                round + 1,
                running.smoothing.through() * 100.0
            ),
            view_changed: false,
        }
    }

    /// End a mesh smoothing under way, with the round it is in.
    fn finish_mesh_smoothing(&mut self) {
        let Some(running) = &mut self.smoothing_mesh else {
            return;
        };
        running.smoothing.stop();
        // Ended by the round it is in, which the stop asked for, and then
        // recorded: the last step is the one that takes it away.
        while self.smoothing_mesh.is_some() {
            self.step_mesh_smoothing(usize::MAX);
        }
    }

    /// See [`Command::AeroBlock`].
    #[allow(clippy::too_many_arguments)]
    fn aero_block(
        &mut self,
        vehicle: &[i32],
        far: &[i32],
        layers: u32,
        first: f64,
        resolution: u32,
        smoothing: u32,
        insertions: bool,
        wall: Option<PerLayer<f64>>,
        segments: Option<PerLayer<u32>>,
        symmetry: &[i32],
    ) -> Result<Outcome, SessionError> {
        use gecko_geom::field::{Asked, Fields, Soup};
        if layers < 2 {
            return Err(SessionError::BadCommand(
                "at least two layers: the first, and the one on the far field".to_string(),
            ));
        }
        if !first.is_finite() || first <= 0.0 {
            return Err(SessionError::BadCommand(format!(
                "the first layer has to be some thickness, not {first}"
            )));
        }
        if let Some(wall) = &wall {
            let given = wall.values();
            if given.is_empty() || given.len() > layers as usize {
                return Err(SessionError::BadCommand(format!(
                    "a first cell for each of the {layers} layers at most, and at least one: \
                     not {}",
                    given.len()
                )));
            }
            if let Some(bad) = given.iter().find(|w| !w.is_finite() || **w <= 0.0) {
                return Err(SessionError::BadCommand(format!(
                    "a first cell has to be some thickness: not {bad}"
                )));
            }
            if given[0] >= first {
                return Err(SessionError::BadCommand(format!(
                    "the first cell off the wall has to be thinner than the first layer's \
                     {first}: not {}",
                    given[0]
                )));
            }
        }
        if let Some(segments) = &segments {
            let given = segments.values();
            if given.is_empty() || given.len() > layers as usize {
                return Err(SessionError::BadCommand(format!(
                    "a number of cells for each of the {layers} layers at most, and at least \
                     one: not {}",
                    given.len()
                )));
            }
            if given.contains(&0) {
                return Err(SessionError::BadCommand(
                    "a layer is at least one cell across, not 0".to_string(),
                ));
            }
        }
        let Some(geometry) = self.geometry.clone() else {
            return Err(SessionError::BadCommand(
                "there is no geometry: the vehicle and the far field are surfaces of it"
                    .to_string(),
            ));
        };
        // A merge named is its members: the triangles are theirs.
        let members = |tags: &[i32]| -> Vec<i32> {
            tags.iter()
                .flat_map(|t| match self.composites.members(*t) {
                    Some((2, m)) => m.to_vec(),
                    _ => vec![*t],
                })
                .collect()
        };
        let (on_vehicle, on_far) = (members(vehicle), members(far));
        let soup = |tags: &[i32]| -> Vec<[[f64; 3]; 3]> {
            let nodes = geometry.nodes();
            geometry
                .surfaces()
                .iter()
                .filter(|s| tags.contains(&s.tag))
                .flat_map(|s| s.triangles.iter().map(|t| t.map(|n| nodes[n as usize])))
                .collect()
        };
        // The planes of symmetry, if any: a point of each and its normal.
        let on_symmetry = members(symmetry);
        let planes = if symmetry.is_empty() {
            Vec::new()
        } else {
            let each: Vec<(i32, Vec<[[f64; 3]; 3]>)> =
                on_symmetry.iter().map(|t| (*t, soup(&[*t]))).collect();
            if each.iter().any(|(_, t)| t.is_empty()) {
                return Err(SessionError::BadCommand(format!(
                    "the surfaces of symmetry {symmetry:?} have to be in the geometry"
                )));
            }
            symmetry_planes(&each, geometry.span()).map_err(|why| {
                SessionError::BadCommand(format!(
                    "the surfaces of symmetry {symmetry:?} have to be in planes at right angles, \
                     each in one plane: {why}"
                ))
            })?
        };
        let mirror = |p: [f64; 3], (o, n): ([f64; 3], [f64; 3])| {
            let d = (0..3).map(|k| (p[k] - o[k]) * n[k]).sum::<f64>();
            [0, 1, 2].map(|k| p[k] - 2.0 * d * n[k])
        };
        // Cut by planes of symmetry, the field is the whole model's: the
        // vehicle and the far field with their images across every plane
        // and every pair of them, the planes mirrors and no walls. Its
        // direction is then along each plane on it.
        let whole = |tags: &[i32]| -> Vec<[[f64; 3]; 3]> {
            let part = soup(tags);
            let mut all = Vec::with_capacity(part.len() << planes.len());
            for across in 0..1usize << planes.len() {
                let image = |p: [f64; 3]| {
                    (0..planes.len())
                        .filter(|k| across >> k & 1 == 1)
                        .fold(p, |p, k| mirror(p, planes[k]))
                };
                // An odd number of mirrors turns a triangle over.
                let over = across.count_ones() % 2 == 1;
                all.extend(part.iter().map(|t| {
                    let t = t.map(image);
                    if over {
                        [t[0], t[2], t[1]]
                    } else {
                        t
                    }
                }));
            }
            all
        };
        let (inner, outer) = (Soup::new(whole(&on_vehicle)), Soup::new(whole(&on_far)));
        for (soup, what, tags) in [(&inner, "vehicle", vehicle), (&outer, "far field", far)] {
            if soup.is_empty() {
                return Err(SessionError::BadCommand(format!(
                    "the {what} has no triangles: surfaces {tags:?} are not in the geometry"
                )));
            }
        }

        // The front: every face on the outside of the model that is on the
        // vehicle — a patch's, or a block's with nothing beyond it.
        // `block_faces` lists a patch's faces too, against the patch: they
        // are drawn the same way. They are not a block's.
        let patches: BTreeSet<CellId> = self.blocking.patches().into_iter().collect();
        let mut sides: BTreeMap<CellId, usize> = BTreeMap::new();
        for side in self.blocking.block_faces() {
            if !patches.contains(&side.face) {
                *sides.entry(side.face).or_default() += 1;
            }
        }
        let outside = sides
            .iter()
            .filter(|(_, n)| **n == 1)
            .map(|(f, _)| *f)
            .chain(patches.iter().copied());
        let model = Model::new(&geometry, &self.composites);
        let on_the_vehicle = |on: On| {
            on.dim == 2
                && (vehicle.contains(&on.tag)
                    || on_vehicle.contains(&on.tag)
                    || self
                        .composites
                        .members(on.tag)
                        .is_some_and(|(_, m)| m.iter().all(|t| on_vehicle.contains(t))))
        };
        let mut front: Vec<CellId> = outside
            .filter(|f| self.blocking.face_class(*f).is_some_and(on_the_vehicle))
            .collect();
        front.sort();
        front.dedup();
        if front.is_empty() {
            return Err(SessionError::BadCommand(format!(
                "no face is on the vehicle (surfaces {vehicle:?}): lay faces on it first, or \
                 put the outside of a blocking on it"
            )));
        }

        let fields = Fields::new(
            &inner,
            &outer,
            &Asked {
                resolution: resolution.clamp(8, 512) as usize,
                smoothing,
            },
        )
        .expect("two surfaces with triangles");

        // --- the first layer: out from the wall to the distance `first` ----
        //
        // Along the faces' normals round each node, turned away from the
        // vehicle, and then onto the distance exactly: that close to the
        // wall the direction to the nearest point of it is the best there
        // is, and the grid is too coarse to say anything.
        let mut out: BTreeMap<CellId, [f64; 3]> = BTreeMap::new();
        let mut normals: BTreeMap<CellId, Vec<[f64; 3]>> = BTreeMap::new();
        // How far the vehicle bulges from the flat faces of the front: the
        // mesh puts a face's inside onto the vehicle, and a first layer
        // thinner than that folds over until the blocks are curved.
        let mut bulge = 0.0f64;
        for face in &front {
            let side = self
                .blocking
                .face_cells(*face)
                .ok_or(BlockingError::NoSuchFace(*face))?;
            let corners = side.0;
            let p = corners.map(|n| self.blocking.position(n).expect("a node of a face"));
            let n = gecko_core::cells::quad_normal(p);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len < 1e-300 {
                continue;
            }
            let mut n = n.map(|x| x / len);
            let c = [0, 1, 2].map(|k| (p[0][k] + p[1][k] + p[2][k] + p[3][k]) / 4.0);
            bulge = bulge.max(inner.closest(c).map_or(0.0, |x| x.1));
            // Towards whichever side the fluid is nearer on, marching out
            // half a cell at a time — a block's face as much as a patch's:
            // a block on the vehicle is not always inside it.
            let mut ahead = None;
            for i in 1..=32 {
                let d = fields.step * f64::from(i) * 0.5;
                let fluid = |s: f64| fields.is_fluid([0, 1, 2].map(|k| c[k] + n[k] * d * s));
                if fluid(1.0) {
                    ahead = Some(true);
                    break;
                }
                if fluid(-1.0) {
                    ahead = Some(false);
                    break;
                }
            }
            let Some(outward) = ahead else {
                return Err(SessionError::BadCommand(format!(
                    "face {face} is on the vehicle and nowhere near the fluid"
                )));
            };
            if !outward {
                n = n.map(|x| -x);
            }
            for node in corners {
                normals.entry(node).or_default().push(n);
            }
        }
        for (node, ns) in &normals {
            let at = self.blocking.position(*node).expect("a node of the front");
            let mut way = [0.0; 3];
            for n in ns {
                for k in 0..3 {
                    way[k] += n[k];
                }
            }
            let len = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
            if len < 1e-300 {
                continue;
            }
            let mut p = [0, 1, 2].map(|k| at[k] + way[k] / len * first);
            for _ in 0..4 {
                let Some((q, d)) = inner.closest(p) else {
                    break;
                };
                if d < 1e-300 {
                    break;
                }
                p = [0, 1, 2].map(|k| q[k] + (p[k] - q[k]) / d * first);
            }
            out.insert(*node, p);
        }
        let before: Vec<CellId> = self.blocking.hexes().iter().map(|h| h.block).collect();
        let mut made: Vec<CellId> = Vec::new();
        let mark = self.blocking.corner_mark();
        let mut front = self
            .blocking
            .lay_layer(&front, |n, _| out.get(&n).copied())?;
        made.extend(self.blocking.nodes_since(mark));
        // Each layer's edges up from the one under it, each with the node
        // it starts from: what its cells are graded and counted along.
        // And how long it is, from end to end.
        let mut ups: Vec<Vec<(CellId, CellId, f64)>> = Vec::new();
        let up_from = |b: &Blocking, below: &dyn Fn(CellId) -> bool, risen: &BTreeSet<CellId>| {
            let chord = |p: CellId, q: CellId| match (b.position(p), b.position(q)) {
                (Some(a), Some(c)) => (0..3).map(|k| (a[k] - c[k]).powi(2)).sum::<f64>().sqrt(),
                _ => f64::INFINITY,
            };
            b.edges()
                .filter_map(|(edge, p, q, _)| {
                    if below(p) && risen.contains(&q) {
                        Some((edge, p, chord(p, q)))
                    } else if below(q) && risen.contains(&p) {
                        Some((edge, q, chord(p, q)))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        {
            let risen: BTreeSet<CellId> = made.iter().copied().collect();
            ups.push(up_from(&self.blocking, &|n| out.contains_key(&n), &risen));
        }
        // The vehicle's edges and faces as the curved blocks have them, the
        // first layer's to be made like them: now, while nothing is on the
        // far field, which would be fitted onto it for nothing.
        let vehicle = self.vehicle_shapes();

        // --- the others: along the field, at even steps of `phi` ------------
        let level_of = |p: [f64; 3]| fields.phi_at(p).unwrap_or(0.0);
        let front_nodes = |b: &Blocking, faces: &[CellId]| -> Vec<CellId> {
            let mut nodes: Vec<CellId> = faces
                .iter()
                .filter_map(|f| b.face_cells(*f))
                .flat_map(|(c, _)| c)
                .collect();
            nodes.sort();
            nodes.dedup();
            nodes
        };
        let reached = front_nodes(&self.blocking, &front)
            .iter()
            .filter_map(|n| self.blocking.position(*n))
            .map(level_of)
            .fold(0.0f64, f64::max);
        // The last level is short of the far field itself, where the grid
        // has only the wall's nodes; the last layer is put onto it after.
        const LAST: f64 = 0.97;
        let step = (LAST - reached) / f64::from(layers - 1);
        // The patterns go on the second layer, as in the thesis: the first
        // is too thin to fold into, and the last has the far field to lie
        // on.
        let mut loops: Vec<(Fold, usize)> = Vec::new();
        // The level of `φ` each layer's top is on, from the second.
        let mut levels = vec![0.0; layers as usize + 1];
        let mut meets: Vec<(Fold, usize, usize)> = Vec::new();
        let mut mixed: Vec<(usize, [usize; 6])> = Vec::new();
        // Whether the patterns were laid and then had to be taken back.
        let mut unfitted = false;
        // The patterns are laid with straight lines out from the front, a
        // layer thick: on a layer thick for the vehicle's folds they cross,
        // and a block comes out inside out, or the layers on it cannot be
        // laid. Then the layers from the second are laid again without
        // them, and that is said.
        let start = (self.blocking.clone(), front.clone(), ups.len(), made.len());
        let mut patterning = insertions;
        'attempt: loop {
            loops.clear();
            meets.clear();
            mixed.clear();
            for layer in 2..=layers {
                let level = reached + step * f64::from(layer - 1);
                levels[layer as usize] = level;
                let below: BTreeSet<CellId> =
                    front_nodes(&self.blocking, &front).into_iter().collect();
                let mark = self.blocking.corner_mark();
                let reach = |p: [f64; 3], way: [f64; 3]| fields.reach(p, way, level);
                let folding = patterning && layer == 2 && layer < layers;
                // Where each node of the front came up from: the other end
                // of its edge up from the layer under it.
                let from_under: HashMap<CellId, [f64; 3]> = {
                    let ends: HashMap<CellId, (CellId, CellId)> = self
                        .blocking
                        .edges()
                        .map(|(e, p, q, _)| (e, (p, q)))
                        .collect();
                    ups.last()
                        .into_iter()
                        .flatten()
                        .filter_map(|(edge, start, _)| {
                            let (p, q) = ends.get(edge)?;
                            let top = if p == start { *q } else { *p };
                            Some((top, self.blocking.position(*start)?))
                        })
                        .collect()
                };
                // The last layer is put onto the far field after: where the
                // field gives out within a cell of it, as far as it goes
                // will do. A node the field cannot take from where it is —
                // the first layer's, a fraction of a grid cell off the
                // vehicle, in a cell of the grid all inside it — goes on as
                // it came up until the field takes it.
                let going = |n: CellId, p: [f64; 3]| {
                    let mut there = fields.follow(p, level);
                    if layer == layers {
                        there = there.or_else(|| fields.follow_far(p));
                    }
                    there.or_else(|| {
                        let below = from_under.get(&n)?;
                        fields.follow_on(p, [0, 1, 2].map(|k| p[k] - below[k]), level)
                    })
                };
                let tried = self.blocking.lay_folding_layer(
                    &front,
                    going,
                    folding.then_some(&reach as Toward<'_>),
                );
                let patterned = !loops.is_empty() || !meets.is_empty() || !mixed.is_empty();
                // Back to before the second layer, to lay them all again
                // without the patterns.
                macro_rules! again {
                    () => {{
                        unfitted = true;
                        patterning = false;
                        self.blocking = start.0.clone();
                        front = start.1.clone();
                        ups.truncate(start.2);
                        made.truncate(start.3);
                        continue 'attempt;
                    }};
                }
                let laid = match tried {
                    Ok(laid) => laid,
                    Err(_) if patterning && (patterned || folding) => again!(),
                    Err(e) => return Err(e.into()),
                };
                if folding && self.inside_out_since(mark) > 0 {
                    again!();
                }
                front = laid.outer;
                {
                    let risen: BTreeSet<CellId> =
                        self.blocking.nodes_since(mark).into_iter().collect();
                    ups.push(up_from(&self.blocking, &|n| below.contains(&n), &risen));
                }
                loops.extend(laid.loops);
                meets.extend(laid.meets);
                mixed.extend(laid.mixed);
                made.extend(self.blocking.nodes_since(mark));
            }
            break;
        }

        // --- how the cells go across each layer -----------------------------
        // Counted first, as the grading is read against the count. Graded
        // from the wall, a layer not told its own first cell goes on from
        // where the cells under it left off: one progression of cells from
        // the wall to the far field.
        let mut thick: Vec<(u32, f64, f64)> = Vec::new();
        for (k, up) in ups.iter().enumerate() {
            let layer = k as u32 + 1;
            if let Some(n) = segments.as_ref().and_then(|s| s.of(layer)) {
                let n = n.clamp(1, MAX_SEGMENTS);
                for (edge, _, _) in up {
                    self.blocking.set_sheet_segments(*edge, n)?;
                }
            }
            let Some(wall) = &wall else { continue };
            let grading = match wall.of(layer) {
                Some(w) if layer == 1 || matches!(wall, PerLayer::Each(_)) => Grading::First(w),
                _ => Grading::Continue,
            };
            if let Grading::First(w) = grading {
                let shortest = up.iter().map(|u| u.2).fold(f64::INFINITY, f64::min);
                if w >= shortest {
                    thick.push((layer, w, shortest));
                }
            }
            for (edge, from, _) in up {
                self.blocking
                    .set_edge_grading(*edge, Some((*from, grading)))?;
            }
        }

        // --- the last layer onto the far field, and on it ------------------
        let last = front_nodes(&self.blocking, &front);
        for node in &last {
            let at = self.blocking.position(*node).expect("a node of the front");
            let best = on_far
                .iter()
                .filter_map(|t| model.project(2, *t, at).map(|q| (*t, q)))
                .min_by(|a, b| {
                    let d = |q: [f64; 3]| (0..3).map(|k| (q[k] - at[k]).powi(2)).sum::<f64>();
                    d(a.1).total_cmp(&d(b.1))
                });
            if let Some((tag, q)) = best {
                self.blocking
                    .set_node_class(*node, Some(On { dim: 2, tag }))?;
                self.blocking.set_position(*node, q)?;
            }
        }
        // The blocks that were there, inside the vehicle — a box put round
        // it to lay its faces on — are not fluid, and while they stay the
        // faces on the vehicle have a block on each side and are taken for
        // the inside of the model.
        let inside: Vec<CellId> = before
            .iter()
            .copied()
            .filter(|b| {
                let corners: Vec<[f64; 3]> = self
                    .blocking
                    .faces_of(*b)
                    .iter()
                    .flat_map(|s| s.nodes)
                    .filter_map(|n| self.blocking.position(n))
                    .collect();
                if corners.is_empty() {
                    return false;
                }
                let k = corners.len() as f64;
                let middle = [0, 1, 2].map(|a| corners.iter().map(|p| p[a]).sum::<f64>() / k);
                !fields.is_fluid(middle)
                    && inner.closest(middle).map(|c| c.1) < outer.closest(middle).map(|c| c.1)
            })
            .collect();
        for block in &inside {
            self.blocking.remove_block(*block)?;
        }
        // Everything else it made follows nothing, however near the vehicle
        // the first layer is: not to be taken for nodes dropped on it.
        self.left_free = made.into_iter().filter(|n| !last.contains(n)).collect();

        // --- each layer's top curved as the one under it --------------------
        let ends: HashMap<CellId, (CellId, CellId)> = self
            .blocking
            .edges()
            .map(|(e, p, q, _)| (e, (p, q)))
            .collect();
        let mut under: HashMap<CellId, CellId> = HashMap::new();
        let mut layer_of: HashMap<CellId, u32> = HashMap::new();
        for (k, up) in ups.iter().enumerate() {
            for (edge, from, _) in up {
                let Some(&(p, q)) = ends.get(edge) else {
                    continue;
                };
                let to = if p == *from { q } else { p };
                under.insert(to, *from);
                layer_of.insert(to, k as u32 + 1);
            }
        }
        let carry = |layer: u32, x: [f64; 3], shift: [f64; 3]| -> [f64; 3] {
            let moved = [0, 1, 2].map(|k| x[k] + shift[k]);
            if layer == 1 {
                // As the first layer's nodes were put: `first` from the
                // vehicle exactly.
                let mut p = moved;
                for _ in 0..4 {
                    let Some((q, d)) = inner.closest(p) else {
                        break;
                    };
                    if d < 1e-300 {
                        break;
                    }
                    p = [0, 1, 2].map(|k| q[k] + (p[k] - q[k]) / d * first);
                }
                p
            } else {
                fields.follow(x, levels[layer as usize]).unwrap_or(moved)
            }
        };
        // On the plane of symmetry, each node is where the one under it
        // leads: off the vehicle's rim onto the plane, off a corner of it
        // along the plane's curve from there, and on the last layer where
        // that meets the far field. The edges and faces between them follow,
        // settled now: the curving keeps a shape for what an edge is on.
        if !planes.is_empty() {
            self.put_on_symmetry(&on_vehicle, &on_symmetry, &under, &layer_of, layers);
            self.settle_classification();
        }
        // The way the field goes from a node to the level another is on:
        // densely, for an edge up between them to follow it.
        let stream = |a: [f64; 3], b: [f64; 3], layer: u32| -> Option<Vec<[f64; 3]>> {
            const DENSE: usize = 24;
            let from = fields.phi_at(a)?;
            let to = fields
                .phi_at(b)
                .unwrap_or(levels[layer as usize])
                .min(levels[layer as usize].max(from));
            if to <= from {
                return None;
            }
            let mut line = vec![a];
            for i in 1..=DENSE {
                let level = from + (to - from) * i as f64 / DENSE as f64;
                line.push(fields.follow(*line.last()?, level)?);
            }
            Some(line)
        };
        self.curve_layers(vehicle, &under, &layer_of, layers, &carry, &stream);

        let size = fields.size;
        self.fields = Some(fields);
        Ok(Outcome {
            script: None,
            message: format!(
                "{layers} layers of blocks from the vehicle to the far field{} — {} nodes, {} \
                 blocks; the field on a grid of {}×{}×{}",
                match inside.len() {
                    0 => String::new(),
                    1 => ", and the block inside the vehicle taken away".to_string(),
                    n => format!(", and the {n} blocks inside the vehicle taken away"),
                },
                self.blocking.nb_nodes(),
                self.blocking.nb_blocks(),
                size[0],
                size[1],
                size[2],
            ) + &looped(&loops, &meets, &mixed)
                + if unfitted {
                    "; the patterns where the front folds did not fit the second layer, \
                     thick for the vehicle's folds, and the layers were laid without them: \
                     more layers make it thinner"
                } else {
                    ""
                }
                + &if bulge > first && self.degree <= 1 {
                    format!(
                    ". The vehicle bulges up to {bulge:.3} from the faces on it, more than the \
                     first layer's {first}: at degree 1, where a block is its corners, its \
                     cells fold — gecko.set_degree(2) or more curves them, or the front is \
                     finer, or the first layer thicker"
                )
                } else {
                    String::new()
                }
                + &thick
                    .iter()
                    .map(|(layer, w, shortest)| {
                        format!(
                            ". The first cell of layer {layer}, {w}, is as thick as the layer \
                             is, {shortest:.3} where it is thinnest: its cells there shrink \
                             outwards"
                        )
                    })
                    .collect::<String>(),
            view_changed: true,
        })
    }

    /// The edges and faces on the geometry, at the degree layers are
    /// curved at, by name: what the first layer's top is made like. Each
    /// one's default — an edge its chord, a face the patch of its edges —
    /// with its inside fitted to points of it projected onto what it is on:
    /// near enough what the curved blocks make of it, for points to be
    /// taken from, at a fraction of the cost.
    fn vehicle_shapes(
        &self,
    ) -> (
        HashMap<CellId, gecko_geom::nurbs::Spline>,
        HashMap<CellId, gecko_geom::nurbs::Spline>,
    ) {
        let (mut edges, mut faces) = (HashMap::new(), HashMap::new());
        let Some(geometry) = self.geometry.as_deref() else {
            return (edges, faces);
        };
        let model = Model::new(geometry, &self.composites);
        let degree = LAYER_DEGREE as usize;
        const SAMPLES: usize = 7;
        let ts: Vec<f64> = (0..SAMPLES)
            .map(|i| i as f64 / (SAMPLES - 1) as f64)
            .collect();
        let onto = |on: On, v: [f64; 4]| -> [f64; 4] {
            let p = [v[0] / v[3], v[1] / v[3], v[2] / v[3]];
            let q = model.project(on.dim, on.tag, p).unwrap_or(p);
            [q[0], q[1], q[2], 1.0]
        };
        let mut curves = curved::edge_curves(&self.blocking, None, degree, &self.shapes);
        for (e, c) in curves.iter_mut() {
            let Some(on) = self.blocking.edge_class(*e) else {
                continue;
            };
            let default = c.homogeneous().normalized();
            let values: Vec<[f64; 4]> = ts.iter().map(|t| onto(on, default.eval(&[*t]))).collect();
            let Ok(made) = default.fit_interior(std::slice::from_ref(&ts), &values) else {
                continue;
            };
            if let Ok(curve) = made.to_curve() {
                *c = curve;
            }
            edges.insert(*e, made);
        }
        let patches = curved::face_patches(&self.blocking, None, degree, &curves, &self.shapes);
        for (f, p) in &patches {
            let Some(on) = self.blocking.face_class(*f) else {
                continue;
            };
            let default = p.surface.homogeneous().normalized();
            let mut values = Vec::with_capacity(SAMPLES * SAMPLES);
            for u in &ts {
                for v in &ts {
                    values.push(onto(on, default.eval(&[*u, *v])));
                }
            }
            if let Ok(made) = default.fit_interior(&[ts.clone(), ts.clone()], &values) {
                faces.insert(*f, made);
            }
        }
        (edges, faces)
    }

    /// The nodes of an aero blocking's layers on the plane of symmetry put
    /// on it, one layer after another: each where the one under it leads.
    /// Under one on the vehicle's rim — a curve or a corner of both the
    /// vehicle and the plane — the lowest entity of the plane containing it
    /// and not on the vehicle: the plane's surface by a curve, the plane's
    /// curve by a corner. Under one on the plane, the same entity. On the
    /// last layer, where that meets the far field it was put on.
    fn put_on_symmetry(
        &mut self,
        on_vehicle: &[i32],
        on_symmetry: &[i32],
        under: &HashMap<CellId, CellId>,
        layer_of: &HashMap<CellId, u32>,
        layers: u32,
    ) {
        let Some(geometry) = self.geometry.clone() else {
            return;
        };
        let model = Model::new(&geometry, &self.composites);
        let up = |e: (u8, i32)| model.containing(e.0, e.1);
        let of_plane = |e: (u8, i32)| up(e).iter().any(|c| c.0 == 2 && on_symmetry.contains(&c.1));
        let of_vehicle = |e: (u8, i32)| up(e).iter().any(|c| c.0 == 2 && on_vehicle.contains(&c.1));
        let mut order: Vec<(u32, CellId)> = layer_of.iter().map(|(n, k)| (*k, *n)).collect();
        order.sort();
        for (layer, node) in order {
            let Some(below) = under.get(&node).and_then(|u| self.blocking.node_class(*u)) else {
                continue;
            };
            let below = (below.dim, below.tag);
            if !of_plane(below) {
                continue;
            }
            let Some(at) = self.blocking.position(node) else {
                continue;
            };
            let far = |e: &(u8, i32)| model.distance(e.0, e.1, at).unwrap_or(f64::MAX);
            let mut on = if of_vehicle(below) {
                let Some(next) = up(below)
                    .into_iter()
                    .filter(|e| *e != below && of_plane(*e) && !of_vehicle(*e))
                    .min_by(|a, b| a.0.cmp(&b.0).then(far(a).total_cmp(&far(b))))
                else {
                    continue;
                };
                next
            } else {
                below
            };
            if layer == layers {
                if let Some(outer) = self.blocking.node_class(node) {
                    if let Some(meet) = model.destination(&[on, (outer.dim, outer.tag)], at) {
                        on = meet;
                    }
                }
            }
            let q = model.project(on.0, on.1, at).unwrap_or(at);
            let _ = self.blocking.set_node_class(
                node,
                Some(On {
                    dim: on.0,
                    tag: on.1,
                }),
            );
            let _ = self.blocking.set_position(node, q);
        }
    }

    /// Every layer's top below the last curved as the layer under it is:
    /// each edge and face whose corners are all on one layer's top, and
    /// all over a cell of the layer under it — the vehicle, for the first —
    /// made the cubic through that cell's points carried up as its corners
    /// were, by `carry(layer, point, shift)`, `shift` how far its corners
    /// went, blended. Where a corner carried so lands far from its node —
    /// a node a fold's pattern put beside the field's way — the cell under
    /// it is moved by `shift` instead: its bend, where its corners went.
    /// Its boundary is what its edges are; its inside is fitted. The edges
    /// up from the second layer follow the field, by `stream(from, to,
    /// layer)`. Cells over nothing — those a fold's patterns made — keep
    /// their default; so do the blocks, made of their faces.
    fn curve_layers(
        &mut self,
        vehicle: (
            HashMap<CellId, gecko_geom::nurbs::Spline>,
            HashMap<CellId, gecko_geom::nurbs::Spline>,
        ),
        under: &HashMap<CellId, CellId>,
        layer_of: &HashMap<CellId, u32>,
        layers: u32,
        carry: &dyn Fn(u32, [f64; 3], [f64; 3]) -> [f64; 3],
        stream: &Stream<'_>,
    ) {
        use gecko_geom::nurbs::Spline;
        const DEGREE: u32 = LAYER_DEGREE;
        const SAMPLES: usize = 7;
        // A corner carried this far from its node, for the cell's size,
        // and the cell is moved rather than carried.
        const FANNED: f64 = 0.1;
        let at = |b: &Blocking, n: CellId| b.position(n).unwrap_or([0.0; 3]);
        let point = |s: &Spline, t: &[f64]| {
            let v = s.eval(t);
            [v[0] / v[3], v[1] / v[3], v[2] / v[3]]
        };
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>();
        // Where each of a cell's corners is in its parameters: a corner of
        // the box [0, 1]ⁿ, found by where the spline is there.
        let corners_of = |b: &Blocking, s: &Spline, nodes: &[CellId]| -> Vec<Vec<f64>> {
            let dims = s.dims();
            let boxes: Vec<Vec<f64>> = (0..1usize << dims)
                .map(|m| (0..dims).map(|d| ((m >> d) & 1) as f64).collect())
                .collect();
            nodes
                .iter()
                .map(|n| {
                    let p = at(b, *n);
                    boxes
                        .iter()
                        .min_by(|x, y| near(point(s, x), p).total_cmp(&near(point(s, y), p)))
                        .expect("a corner")
                        .clone()
                })
                .collect()
        };
        let grid = |dims: usize| -> Vec<Vec<f64>> {
            vec![
                (0..SAMPLES)
                    .map(|i| i as f64 / (SAMPLES - 1) as f64)
                    .collect();
                dims
            ]
        };
        // The bilinear — or linear — weight of each corner at `t`.
        let weights = |corners: &[Vec<f64>], t: &[f64]| -> Vec<f64> {
            corners
                .iter()
                .map(|c| {
                    c.iter()
                        .zip(t)
                        .map(|(c, t)| if *c > 0.5 { *t } else { 1.0 - t })
                        .product()
                })
                .collect()
        };
        let pair = |a: CellId, b: CellId| if a < b { (a, b) } else { (b, a) };
        let edge_by: HashMap<(CellId, CellId), CellId> = self
            .blocking
            .edges()
            .map(|(e, p, q, _)| (pair(p, q), e))
            .collect();
        let face_by: HashMap<Vec<CellId>, CellId> = self
            .blocking
            .faces()
            .map(|(f, n)| {
                let mut key = n.to_vec();
                key.sort();
                (key, f)
            })
            .collect();

        // The edges up, from the second layer on: along the field's way
        // from the node under to the level of the node over, at even steps
        // of their length — what their cells are graded along — and moved,
        // more the further along, by as far as that misses the node over:
        // the last layer's put onto the far field, a node put onto the
        // plane of symmetry. Missed by much — a node a fold's pattern put
        // beside the field's way — the edge is left straight, as it is on
        // the first layer, laid square off the vehicle, and on anything of
        // the geometry, whose shape that decides.
        let defaults = curved::edge_curves(&self.blocking, None, DEGREE as usize, &self.shapes);
        let mut rising = Vec::new();
        for (&to, &from) in under {
            let Some(&layer) = layer_of.get(&to) else {
                continue;
            };
            if layer < 2 {
                continue;
            }
            let Some(&e) = edge_by.get(&pair(from, to)) else {
                continue;
            };
            if self.blocking.edge_class(e).is_some() {
                continue;
            }
            let Some(default) = defaults.get(&e).map(|c| c.homogeneous().normalized()) else {
                continue;
            };
            let (a, b) = (at(&self.blocking, from), at(&self.blocking, to));
            let Some(line) = stream(a, b, layer) else {
                continue;
            };
            let mut length = vec![0.0];
            for w in line.windows(2) {
                length.push(length[length.len() - 1] + near(w[0], w[1]).sqrt());
            }
            let total = length[length.len() - 1];
            let end = line[line.len() - 1];
            let miss = [0, 1, 2].map(|k| b[k] - end[k]);
            if total <= 0.0 || near(miss, [0.0; 3]).sqrt() > FANNED * near(a, b).sqrt() {
                continue;
            }
            let backwards = corners_of(&self.blocking, &default, &[from, to])[0][0] > 0.5;
            let params = grid(1);
            let values: Vec<[f64; 4]> = params[0]
                .iter()
                .map(|t| {
                    let f = if backwards { 1.0 - t } else { *t };
                    let want = f * total;
                    let j = length
                        .windows(2)
                        .position(|w| want <= w[1])
                        .unwrap_or(length.len() - 2);
                    let piece = length[j + 1] - length[j];
                    let u = if piece > 0.0 {
                        ((want - length[j]) / piece).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let x = [0, 1, 2]
                        .map(|k| line[j][k] + u * (line[j + 1][k] - line[j][k]) + f * miss[k]);
                    [x[0], x[1], x[2], 1.0]
                })
                .collect();
            if let Ok(made) = default.fit_interior(&params, &values) {
                rising.push((e, made));
            }
        }
        for (e, made) in rising {
            if let Some(d) = defaults.get(&e) {
                self.keep_difference(
                    CellKind::Edge,
                    e,
                    &inherit::Made::Exact(made),
                    &d.homogeneous(),
                );
            }
        }

        // What each cell is now — the vehicle's, at the degree — and, as
        // the layers are curved, what they are made.
        let (mut edge_shape, mut face_shape) = vehicle;
        for layer in 1..layers {
            let on_top = |n: &CellId| layer_of.get(n) == Some(&layer);
            // The edges first: the faces' boundaries.
            let mut edges = Vec::new();
            let defaults = curved::edge_curves(&self.blocking, None, DEGREE as usize, &self.shapes);
            for (e, (p, q)) in self.blocking.edges().map(|(e, p, q, _)| (e, (p, q))) {
                if !(on_top(&p) && on_top(&q)) {
                    continue;
                }
                let Some(default) = defaults.get(&e).map(|c| c.homogeneous().normalized()) else {
                    continue;
                };
                let default = &default;
                let below = match (under.get(&p), under.get(&q)) {
                    (Some(p0), Some(q0)) => edge_by
                        .get(&pair(*p0, *q0))
                        .and_then(|b| edge_shape.get(b))
                        .map(|b| (*p0, *q0, b)),
                    _ => None,
                };
                let Some((p0, q0, below)) = below else {
                    continue;
                };
                let (top, low) = (
                    corners_of(&self.blocking, default, &[p, q]),
                    corners_of(&self.blocking, below, &[p0, q0]),
                );
                let shift = [p, q].map(|n| {
                    let (a, b) = (at(&self.blocking, n), at(&self.blocking, under[&n]));
                    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
                });
                // How far from its node each corner carried lands: nought
                // for a node carried as the points are, not for one a
                // fold's pattern put beside it, along a line of its own.
                let miss = [0, 1].map(|i| {
                    let x = carry(layer, point(below, &low[i]), shift[i]);
                    let n = at(&self.blocking, [p, q][i]);
                    [n[0] - x[0], n[1] - x[1], n[2] - x[2]]
                });
                // Missed by much — where the field fans out round a fold —
                // the cell under it moved as its corners went, instead.
                let size = near(at(&self.blocking, p), at(&self.blocking, q)).sqrt();
                let fanned = miss
                    .iter()
                    .any(|m| near(*m, [0.0; 3]).sqrt() > FANNED * size);
                let params = grid(1);
                let values: Vec<[f64; 4]> = params[0]
                    .iter()
                    .map(|t| {
                        let w = weights(&top, &[*t]);
                        let s = [w[0] * low[0][0] + w[1] * low[1][0]];
                        let d = [0, 1, 2].map(|k| w[0] * shift[0][k] + w[1] * shift[1][k]);
                        let b = point(below, &s);
                        let x = if fanned {
                            [0, 1, 2].map(|k| b[k] + d[k])
                        } else {
                            carry(layer, b, d)
                        };
                        [x[0], x[1], x[2], 1.0]
                    })
                    .collect();
                if let Ok(made) = default.fit_interior(&params, &values) {
                    edges.push((e, made));
                }
            }
            // Kept as differences from their defaults — chords, which no
            // geometry decides, so worked out without it: quickly.
            let degree = DEGREE as usize;
            for (e, made) in edges {
                edge_shape.insert(e, made.clone());
                if let Some(d) = defaults.get(&e) {
                    self.keep_difference(
                        CellKind::Edge,
                        e,
                        &inherit::Made::Exact(made),
                        &d.homogeneous(),
                    );
                }
            }
            // Then the faces, on the edges as they are now, on nothing.
            let curves = curved::edge_curves(&self.blocking, None, degree, &self.shapes);
            let patches = curved::face_patches(&self.blocking, None, degree, &curves, &self.shapes);
            let mut faces = Vec::new();
            for (f, patch) in &patches {
                let nodes = patch.corners;
                if !nodes.iter().all(on_top) {
                    continue;
                }
                let default = patch.surface.homogeneous().normalized();
                let below = nodes
                    .iter()
                    .map(|n| under.get(n).copied())
                    .collect::<Option<Vec<_>>>()
                    .and_then(|low_nodes| {
                        let mut key = low_nodes.clone();
                        key.sort();
                        face_by
                            .get(&key)
                            .and_then(|b| face_shape.get(b))
                            .map(|b| (low_nodes, b))
                    });
                let Some((low_nodes, below)) = below else {
                    continue;
                };
                let (top, low) = (
                    corners_of(&self.blocking, &default, &nodes),
                    corners_of(&self.blocking, below, &low_nodes),
                );
                let shift = nodes.map(|n| {
                    let (a, b) = (at(&self.blocking, n), at(&self.blocking, under[&n]));
                    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
                });
                let miss: Vec<[f64; 3]> = (0..4)
                    .map(|i| {
                        let x = carry(layer, point(below, &low[i]), shift[i]);
                        let n = at(&self.blocking, nodes[i]);
                        [n[0] - x[0], n[1] - x[1], n[2] - x[2]]
                    })
                    .collect();
                let size = (0..4)
                    .map(|i| {
                        near(
                            at(&self.blocking, nodes[i]),
                            at(&self.blocking, nodes[(i + 2) % 4]),
                        )
                        .sqrt()
                    })
                    .fold(0.0, f64::max);
                let fanned = miss
                    .iter()
                    .any(|m| near(*m, [0.0; 3]).sqrt() > FANNED * size);
                let params = grid(2);
                let mut values = Vec::with_capacity(SAMPLES * SAMPLES);
                for u in &params[0] {
                    for v in &params[1] {
                        let w = weights(&top, &[*u, *v]);
                        let s: Vec<f64> = (0..2)
                            .map(|d| (0..4).map(|i| w[i] * low[i][d]).sum())
                            .collect();
                        let d = [0, 1, 2].map(|k| (0..4).map(|i| w[i] * shift[i][k]).sum());
                        let b = point(below, &s);
                        let x = if fanned {
                            [0, 1, 2].map(|k| b[k] + d[k])
                        } else {
                            carry(layer, b, d)
                        };
                        values.push([x[0], x[1], x[2], 1.0]);
                    }
                }
                if let Ok(made) = default.fit_interior(&params, &values) {
                    faces.push((*f, made));
                }
            }
            // Their defaults are the patches just made: nothing of theirs
            // had a difference.
            for (f, made) in faces {
                face_shape.insert(f, made.clone());
                if let Some(p) = patches.get(&f) {
                    self.keep_difference(
                        CellKind::Face,
                        f,
                        &inherit::Made::Exact(made),
                        &p.surface.homogeneous(),
                    );
                }
            }
        }
    }

    /// A stepwise mesh smoothing that has ended, journaled as the rounds it
    /// ran and made a step of undo.
    fn record_mesh_smoothing(&mut self) -> Outcome {
        let Some(running) = self.smoothing_mesh.take() else {
            return Outcome {
                script: None,
                message: "no smoothing under way".to_string(),
                view_changed: false,
            };
        };
        let (rounds, _) = running.smoothing.rounds();
        let written = Command::SmoothMesh {
            rounds,
            share: running.share,
            stepwise: false,
        };
        let line = script::line(&written);
        self.journal.push(written);
        if self.steps > 0 {
            self.push(running.before);
        }
        self.mesh_generation += 1;
        let furthest = running.smoothing.furthest();
        let quality = self.mesh.as_ref().map(quality_line).unwrap_or_default();
        Outcome {
            script: Some(line),
            message: if furthest == 0.0 {
                format!("mesh already settled; {quality}")
            } else {
                format!(
                    "mesh smoothed {rounds} time{} by {:.0}% — the furthest any node went was \
                     {furthest:.4}; {quality}",
                    if rounds == 1 { "" } else { "s" },
                    running.share * 100.0,
                )
            },
            view_changed: false,
        }
    }

    /// The session as it stands, ready to be put back.
    fn capture(&self) -> Result<State, SessionError> {
        Ok(State {
            blocking: self.blocking.snapshot()?,
            mesh: None,
            geometry: self.geometry.clone(),
            composites: self.composites.clone(),
            groups: self.groups.clone(),
            origin: self.origin,
            degree: self.degree,
            shapes: self.shapes.clone(),
            journal: self.journal.len(),
        })
    }

    /// Put a captured state back, whole.
    ///
    /// Nothing is settled afterwards. The state was settled when it was
    /// taken, and running the classification over it again would be a
    /// chance for it to come out differently.
    /// The merges, as a thing to compare: what changes the picture of the
    /// geometry when it changes.
    fn merges_now(&self) -> Vec<((u8, i32), (u8, i32))> {
        self.composites.taken()
    }

    fn restore(&mut self, state: State) {
        let was = self.geometry.as_ref().map(Arc::as_ptr);
        let merges = self.merges_now();
        self.blocking = state.blocking;
        self.geometry = state.geometry;
        self.composites = state.composites;
        self.groups = state.groups;
        self.origin = state.origin;
        self.degree = state.degree;
        self.shapes = state.shapes;
        self.journal.truncate(state.journal);
        if let Some(mesh) = state.mesh {
            self.mesh = Some(mesh);
            self.mesh_generation += 1;
        }
        // Forwards even when the geometry goes backwards: the number says
        // "not the one you last drew", and a client that saw it fall would
        // have no reason to trust it the next time it rose.
        // A merge taken back changes what is drawn as much as a geometry
        // taken back does.
        if was != self.geometry.as_ref().map(Arc::as_ptr) || merges != self.merges_now() {
            self.geometry_generation += 1;
        }
    }

    fn push(&mut self, state: State) {
        self.past.push_back(state);
        while self.past.len() > self.steps {
            self.past.pop_front();
        }
    }

    /// Put the last state back.
    fn undo(&mut self) -> Result<Outcome, SessionError> {
        let Some(state) = self.past.pop_back() else {
            return Ok(Outcome {
                script: None,
                message: "nothing to undo".to_string(),
                view_changed: false,
            });
        };
        self.drop_mesh();
        self.restore(state);
        Ok(Outcome {
            script: None,
            message: format!(
                "undone — {} nodes, {} edges, {} faces, {} blocks, {} step{} back left",
                self.blocking.nb_nodes(),
                self.blocking.nb_edges(),
                self.blocking.nb_faces(),
                self.blocking.nb_blocks(),
                self.past.len(),
                plural(self.past.len()),
            ),
            view_changed: true,
        })
    }

    fn set_history(&mut self, steps: usize) -> Outcome {
        self.steps = steps.min(MAX_HISTORY_STEPS);
        while self.past.len() > self.steps {
            self.past.pop_front();
        }
        Outcome {
            script: None,
            message: match self.steps {
                0 => "undo is off".to_string(),
                1 => "one step of undo".to_string(),
                n => format!("{n} steps of undo"),
            },
            // Nothing in the scene moved. A client that redrew here would be
            // redrawing because a number in the drawer changed.
            view_changed: false,
        }
    }

    /// The two ends of an edge.
    fn ends_of(&self, edge: CellId) -> Result<(CellId, CellId), SessionError> {
        self.blocking
            .edges()
            .find(|(e, _, _, _)| *e == edge)
            .map(|(_, a, b, _)| (a, b))
            .ok_or_else(|| SessionError::BadCommand(format!("no edge {edge}")))
    }

    fn at(&self, node: CellId) -> Result<[f64; 3], SessionError> {
        self.blocking
            .position(node)
            .ok_or_else(|| SessionError::BadCommand(format!("no node {node}")))
    }

    /// See [`Command::AddFaceBetween`].
    fn face_between(
        &mut self,
        first: CellId,
        second: CellId,
        surface: Option<i32>,
    ) -> Result<Outcome, SessionError> {
        if first == second {
            return Err(SessionError::BadCommand(format!(
                "a face needs two edges, not edge {first} twice"
            )));
        }
        let (a, b) = self.ends_of(first)?;
        let (c, d) = self.ends_of(second)?;
        if [a, b].iter().any(|n| *n == c || *n == d) {
            return Err(SessionError::BadCommand(format!(
                "edges {first} and {second} meet at a node: a face between them would be a triangle"
            )));
        }
        let mut four = [a, b, c, d];
        four.sort();
        if self.blocking.faces().any(|(f, _)| {
            self.blocking.face_cells(f).is_some_and(|(mut n, _)| {
                n.sort();
                n == four
            })
        }) {
            return Err(SessionError::BadCommand(format!(
                "there is a face on edges {first} and {second} already"
            )));
        }
        let (pa, pb, pc, pd) = (self.at(a)?, self.at(b)?, self.at(c)?, self.at(d)?);
        // Round from a to b, then across to the nearer end of the other
        // edge: the two sides across are the short ones, and do not cross.
        let (corners, nodes) = if apart(pb, pc) + apart(pd, pa) <= apart(pb, pd) + apart(pc, pa) {
            ([pa, pb, pc, pd], [a, b, c, d])
        } else {
            ([pa, pb, pd, pc], [a, b, d, c])
        };
        let laid = self.blocking.lay_face(corners)?;
        // Laid by position, it is welded to both edges, so its corners are
        // their nodes; any other answer is a face beside them, which is not
        // what was asked.
        if laid.corners != nodes {
            return Err(SessionError::BadCommand(format!(
                "the face between edges {first} and {second} could not be laid on their nodes"
            )));
        }
        if let Some(tag) = surface {
            self.blocking
                .set_face_class(laid.face, Some(On { dim: 2, tag }))?;
        }
        let on_surface = match surface {
            Some(tag) => format!(" on surface {tag}"),
            None => String::new(),
        };
        Ok(Outcome {
            script: None,
            message: format!(
                "face {} laid{on_surface} between edges {first} and {second}, welded along {} sides — \
                 {} nodes, {} edges, {} faces, {} patches",
                laid.face,
                laid.welded,
                self.blocking.nb_nodes(),
                self.blocking.nb_edges(),
                self.blocking.nb_faces(),
                self.blocking.nb_patches(),
            ),
            view_changed: true,
        })
    }

    /// The edge across from `edge` for the next face of a ribbon beside
    /// `face`. `edge` runs on from a corner of the face, along one side of
    /// the ribbon; the face's side at that corner across the ribbon leads
    /// to the corner on the other side, and the edge from there that runs
    /// on the same way is the one — on the same curve as the face's side
    /// along the ribbon there, or else the straightest on from it.
    fn across_from(&self, edge: CellId, face: CellId) -> Result<CellId, SessionError> {
        let (nodes, sides) = self
            .blocking
            .face_cells(face)
            .ok_or_else(|| SessionError::BadCommand(format!("no face {face}")))?;
        let (n, m) = self.ends_of(edge)?;
        let corner = |x: CellId| nodes.iter().position(|y| *y == x);
        let (k, onward) = match (corner(n), corner(m)) {
            (Some(k), None) => (k, m),
            (None, Some(k)) => (k, n),
            _ => {
                return Err(SessionError::BadCommand(format!(
                    "edge {edge} does not run on from a corner of face {face}: \
                     it should touch it at one corner"
                )))
            }
        };
        let unit = |p: [f64; 3], q: [f64; 3]| {
            let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
                .sqrt()
                .max(f64::MIN_POSITIVE);
            [d[0] / l, d[1] / l, d[2] / l]
        };
        let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
        let pk = self.at(nodes[k])?;
        let out = unit(pk, self.at(onward)?);
        // The face's two sides at the corner: edges[k] to k+1, edges[k-1]
        // from k-1. The one along the ribbon is on the same curve as
        // `edge`, or else the one `edge` runs straightest on from.
        let (next, prev) = ((k + 1) % 4, (k + 3) % 4);
        let straight =
            |r: usize| -> Result<f64, SessionError> { Ok(dot(unit(self.at(nodes[r])?, pk), out)) };
        let class = self.blocking.edge_class(edge);
        let along_is_next = match (
            class.is_some() && self.blocking.edge_class(sides[k]) == class,
            class.is_some() && self.blocking.edge_class(sides[prev]) == class,
        ) {
            (true, false) => true,
            (false, true) => false,
            _ => straight(next)? > straight(prev)?,
        };
        // Across the face from the corner, and the side along the ribbon
        // at that other corner.
        let (other, along_there, before_there) = if along_is_next {
            (prev, sides[(prev + 3) % 4], (prev + 3) % 4)
        } else {
            (next, sides[next], (next + 1) % 4)
        };
        let po = self.at(nodes[other])?;
        let way = unit(self.at(nodes[before_there])?, po);
        let there = self.blocking.edge_class(along_there);
        let mut best: Option<(bool, f64, CellId)> = None;
        for (e, a, b, on) in self.blocking.edges() {
            if sides.contains(&e) || e == edge {
                continue;
            }
            let far = if a == nodes[other] {
                b
            } else if b == nodes[other] {
                a
            } else {
                continue;
            };
            if far == n || far == m {
                continue;
            }
            let same = there.is_some() && on == there;
            let score = (same, dot(way, unit(po, self.at(far)?)));
            if best.is_none_or(|(s, d, _)| (score.0, score.1) > (s, d)) {
                best = Some((score.0, score.1, e));
            }
        }
        match best {
            Some((same, d, e)) if same || d > 0.0 => Ok(e),
            _ => Err(SessionError::BadCommand(format!(
                "no edge runs on across from edge {edge} beside face {face}"
            ))),
        }
    }

    fn run(&mut self, command: Command) -> Result<Outcome, SessionError> {
        match command {
            Command::AddBlock { corners } => self.add(corners),
            Command::FaceOnSurface { surface } => {
                let Session {
                    blocking,
                    geometry,
                    composites,
                    ..
                } = self;
                let geometry = geometry.as_deref().ok_or(SessionError::NoGeometry)?;
                let quad = geometry.quad_on(surface)?;

                // The corners are already *at* the geometric corners, so
                // nothing has to be projected: the face is laid where the
                // model says, and then told what it is lying on.
                let face = blocking.add_face(quad.points)?;
                let (corners, edges) = blocking
                    .face_cells(face)
                    .expect("the face that was just made");
                for (node, corner) in corners.iter().zip(quad.corners) {
                    blocking.set_node_class(
                        *node,
                        Some(On {
                            dim: gecko_geom::CORNER,
                            tag: corner,
                        }),
                    )?;
                }
                // Side `k` runs from corner `k` to corner `k + 1`, which is
                // the order β₁ walks the face in and the order the points
                // were given in. A run of one curve is that curve; a run of
                // several is a side, named once and for all.
                let mut composed = 0;
                for (edge, side) in edges.iter().zip(&quad.sides) {
                    let tag = composites.group(gecko_geom::CURVE, side);
                    composed += usize::from(side.len() > 1);
                    blocking.set_edge_class(
                        *edge,
                        Some(On {
                            dim: gecko_geom::CURVE,
                            tag,
                        }),
                    )?;
                }
                blocking.set_face_class(
                    face,
                    Some(On {
                        dim: gecko_geom::SURFACE,
                        tag: surface,
                    }),
                )?;

                let squareness: Vec<String> = quad
                    .angles
                    .iter()
                    .map(|a| format!("{:.0}°", a.to_degrees()))
                    .collect();
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "face {face} laid on surface {surface} — corners {:?} at {}{}",
                        quad.corners,
                        squareness.join(", "),
                        match composed {
                            0 => String::new(),
                            1 => ", and one side runs along several curves".to_string(),
                            n => format!(", and {n} sides run along several curves"),
                        }
                    ),
                    view_changed: true,
                })
            }
            Command::AddFace {
                corners,
                on,
                surface,
            } => {
                let laid = self.blocking.lay_face(corners)?;

                // What each point was lying on, told to the corner it
                // became — in the same command, so that a quadrangle laid on
                // the model is one step of undo rather than two.
                let mut followed = 0;
                for (node, spot) in laid
                    .corners
                    .iter()
                    .zip(on.iter().chain(std::iter::repeat(&None)))
                {
                    let Some(spot) = spot else { continue };
                    self.blocking.set_node_class(
                        *node,
                        Some(On {
                            dim: spot.dim,
                            tag: spot.tag,
                        }),
                    )?;
                    followed += 1;
                }
                if let Some(tag) = surface {
                    self.blocking
                        .set_face_class(laid.face, Some(On { dim: 2, tag }))?;
                }

                let welded = match laid.welded {
                    0 => String::new(),
                    n => format!(", welded along {n} side{}", if n == 1 { "" } else { "s" }),
                };
                let on_surface = match surface {
                    Some(tag) => format!(" on surface {tag}"),
                    None => String::new(),
                };
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "face {} laid{on_surface} on {followed} point{}{welded} — \
                         {} nodes, {} edges, {} faces, {} patches",
                        laid.face,
                        if followed == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_patches(),
                    ),
                    view_changed: true,
                })
            }
            Command::AddFaceBetween { edges, surface } => {
                let [first, second] = edges.map(CellId::from_raw);
                let laid = self.face_between(first, second, surface)?;
                Ok(laid)
            }
            Command::AddFaceAlong {
                edge,
                face,
                surface,
            } => {
                let (edge, face) = (CellId::from_raw(edge), CellId::from_raw(face));
                let across = self.across_from(edge, face)?;
                let mut laid = self.face_between(edge, across, surface)?;
                laid.message = format!("beside face {face}: {}", laid.message);
                Ok(laid)
            }
            Command::AddSlab {
                corners,
                on,
                thickness,
            } => {
                // A share of the quadrangle's own shortest diagonal when
                // nobody says, so that "thin" means the same thing whatever
                // the model is measured in.
                let diagonal = |a: usize, b: usize| {
                    (0..3)
                        .map(|k| (corners[a][k] - corners[b][k]).powi(2))
                        .sum::<f64>()
                        .sqrt()
                };
                let thickness = thickness
                    .unwrap_or_else(|| diagonal(0, 2).min(diagonal(1, 3)) * gecko_core::SLAB_SHARE);
                let slab = self.blocking.add_slab(corners, thickness)?;

                // What each point was lying on, told to the corner it
                // became — in the same command, so that a slab laid on the
                // model is one step of undo rather than two.
                let mut followed = 0;
                for (node, spot) in slab
                    .outer
                    .iter()
                    .zip(on.iter().chain(std::iter::repeat(&None)))
                {
                    let Some(spot) = spot else { continue };
                    self.blocking.set_node_class(
                        *node,
                        Some(On {
                            dim: spot.dim,
                            tag: spot.tag,
                        }),
                    )?;
                    followed += 1;
                }
                // And the four inside the material follow nothing, which is
                // a decision and not an omission: said out loud, so that the
                // settling below leaves them where they were put.
                self.left_free = slab.inner.to_vec();

                let block = slab.block;
                let welded = match slab.welded {
                    0 => String::new(),
                    n => format!(", welded along {n} side{}", if n == 1 { "" } else { "s" }),
                };
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "block {block} laid on {followed} point{} — {} thick{welded}, \
                         {} nodes, {} edges, {} faces, {} blocks",
                        if followed == 1 { "" } else { "s" },
                        format_args!("{thickness:.3}"),
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::CreateCube { origin, size } => {
                // `size <= 0.0` alone would let NaN through, since every
                // comparison with it is false.
                if size <= 0.0 || !size.is_finite() {
                    return Err(SessionError::BadSize(size));
                }
                self.add(cube_corners(origin, size))
            }
            Command::MoveNode {
                node,
                to,
                carrying,
                snap,
            } => {
                let node = CellId::from_raw(node);
                // The offset is read before anything moves, and from where
                // the node **is** rather than where it ends up: the dragged
                // node may be on a curve and so land short of the point
                // asked for, and the others would then all move by that
                // shortfall rather than by the gesture.
                let was = self
                    .blocking
                    .position(node)
                    .ok_or(BlockingError::NoSuchNode(node))?;
                let by = [to[0] - was[0], to[1] - was[1], to[2] - was[2]];

                let others = if carrying.is_empty() {
                    Vec::new()
                } else {
                    self.named(&carrying)?
                };
                let landed = self.move_node(node, to, snap)?;

                // Frozen ones are left where they are rather than refusing
                // the gesture: not moving is what frozen *means*, and the
                // other nodes have nothing to do with it. The one being
                // dragged is a different matter — it is refused, because
                // you grabbed it and are owed an answer.
                let mut moved = 1;
                let mut held = 0;
                for other in others.iter().filter(|o| **o != node) {
                    if self.blocking.is_frozen(*other) {
                        held += 1;
                        continue;
                    }
                    let Some(at) = self.blocking.position(*other) else {
                        continue;
                    };
                    self.move_node(*other, [at[0] + by[0], at[1] + by[1], at[2] + by[2]], snap)?;
                    moved += 1;
                }

                Ok(Outcome {
                    script: None,
                    message: if moved + held > 1 {
                        format!(
                            "{moved} node{} moved{}",
                            plural(moved),
                            match held {
                                0 => String::new(),
                                n => format!(", {n} frozen and left"),
                            }
                        )
                    } else {
                        match self.blocking.node_class(node) {
                            Some(on) => {
                                format!("node {node} moved along {}", name_in(on, &self.composites))
                            }
                            None => format!("node {node} moved to {landed:?}"),
                        }
                    },
                    view_changed: true,
                })
            }
            Command::RemoveBlock { block } => {
                let block = CellId::from_raw(block);
                self.blocking.remove_block(block)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "block {block} removed — {} nodes, {} edges, {} faces, {} blocks",
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::RemoveFace { face } => {
                let face = CellId::from_raw(face);
                self.blocking.remove_face(face)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "face {face} removed — {} nodes, {} edges, {} faces, {} patches",
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_patches(),
                    ),
                    view_changed: true,
                })
            }
            Command::RemoveSheet { edge, close } => {
                let edge = CellId::from_raw(edge);
                if close {
                    self.blocking.remove_sheet(edge)?;
                } else {
                    self.blocking.remove_sheet_leaving_a_gap(edge)?;
                }
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "sheet through {edge} removed{} — \
                         {} nodes, {} edges, {} faces, {} blocks",
                        if close { "" } else { ", gap left open" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::RemoveChord { face, block } => {
                let (face, block) = (CellId::from_raw(face), CellId::from_raw(block));
                let gone = self.blocking.remove_chord(face, block)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "chord through face {face} removed, {} block{} — \
                         {} nodes, {} edges, {} faces, {} blocks",
                        gone.len(),
                        if gone.len() == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::PillowChord {
                face,
                block,
                tolerance,
            } => {
                let (face, block) = (CellId::from_raw(face), CellId::from_raw(block));
                let chord = self.blocking.chord_through(face, block)?;
                let along = chord.len();
                // The chord's side faces, as the block structure pillows
                // them: what the curved placing needs to know.
                let mut patch: Vec<(CellId, CellId)> = Vec::new();
                for step in &chord {
                    for side in self.blocking.faces_of(step.block) {
                        if !step.through.contains(&side.face) {
                            patch.push((side.face, side.block));
                        }
                    }
                }
                let before = self.before();
                let mark = self.blocking.corner_mark();
                let mut pulled = self.blocking.pillow_chord_traced(face, block)?;
                let places = self.curve_pulled(&before, &patch, &mut pulled, mark)?;
                // As for a pillow: the nodes that went in slide on what
                // their neighbours are on, or the o-grid is refused.
                let _ = tolerance;
                self.settle_pulled(&pulled)?;
                // What the new cells are on is settled first: a cell's shape is
                // the geometry's or what it inherited, and which depends on that.
                self.settle_classification();
                self.inherit_shapes(&before, &places);
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "o-grid along {along} block{} — {} nodes, {} edges, {} faces, {} blocks",
                        if along == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::SplitSheet { edge, at } => {
                let edge = CellId::from_raw(edge);
                // Curved, the cells as they are, for the halves to inherit.
                let before = self.before();
                let sides = if before.is_empty() {
                    Vec::new()
                } else {
                    self.blocking.sheet_through(edge)?
                };
                // Each new node has inherited what the edge it came from
                // was classified on, and is sitting on the straight line
                // between that edge's ends. Putting it where its entity
                // says it is is this crate's business, holding both.
                let made = self.blocking.split_sheet(edge, at)?;
                let mut places = before.places();
                if !before.is_empty() {
                    // Each cut edge's new node is the one joined to both its
                    // ends, and goes where the curve is at the cut: the same
                    // parameter on every edge of the sheet, which is what
                    // makes the cut an iso-surface of every block it crosses.
                    let fresh: BTreeSet<CellId> = made.iter().copied().collect();
                    let mut next: BTreeMap<CellId, Vec<CellId>> = BTreeMap::new();
                    for (_, [a, b], _, _) in self.blocking.edges_in_full() {
                        next.entry(a).or_default().push(b);
                        next.entry(b).or_default().push(a);
                    }
                    for side in &sides {
                        let middle = fresh.iter().find(|n| {
                            next.get(n).is_some_and(|around| {
                                around.contains(&side.from) && around.contains(&side.to)
                            })
                        });
                        let Some(&middle) = middle else { continue };
                        places.on_edge(middle, side.from, side.to, at);
                        if let Some(p) = before.along(side.from, side.to, at) {
                            self.blocking.set_position(middle, p)?;
                        }
                    }
                }
                for node in made {
                    self.pull_onto_class(node)?;
                }
                // What the new cells are on is settled first: a cell's shape is
                // the geometry's or what it inherited, and which depends on that.
                self.settle_classification();
                self.inherit_shapes(&before, &places);
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "sheet through {edge} cut at {at:.3} — {} nodes, {} edges, {} faces, {} blocks",
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::RemoveFaces { faces } => {
                if faces.is_empty() {
                    return Err(BlockingError::EmptyPatch.into());
                }
                for face in &faces {
                    self.blocking.remove_face(CellId::from_raw(*face))?;
                }
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} face{} removed — {} nodes, {} edges, {} faces, {} patches",
                        faces.len(),
                        if faces.len() == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_patches(),
                    ),
                    view_changed: true,
                })
            }
            Command::RemoveBlocks { blocks } => {
                if blocks.is_empty() {
                    return Err(BlockingError::EmptyPatch.into());
                }
                for block in &blocks {
                    self.blocking.remove_block(CellId::from_raw(*block))?;
                }
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} block{} removed — {} nodes, {} edges, {} faces, {} blocks",
                        blocks.len(),
                        if blocks.len() == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::CollapseChord { a, b } => {
                self.collapse_chord(CellId::from_raw(a), CellId::from_raw(b))
            }
            Command::FunSheet {
                surfaces,
                curves,
                share,
            } => match (surfaces.is_empty(), curves.is_empty()) {
                (false, true) => self.fun_sheet(&surfaces, share),
                (true, false) => self.fun_pair(&curves, share),
                _ => Err(SessionError::BadCommand(
                    "a fun sheet goes along surfaces or round curves: one of the two".to_string(),
                )),
            },
            Command::PillowBlocks { blocks, outer } => {
                let ids: Vec<CellId> = blocks.iter().map(|b| CellId::from_raw(*b)).collect();
                let patch = self.blocking.block_set_surface(&ids, outer)?;
                self.pillow_patch(&patch)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "pillowed round {} block{}, along {} face{} — \
                         {} nodes, {} edges, {} faces, {} blocks",
                        ids.len(),
                        if ids.len() == 1 { "" } else { "s" },
                        patch.len(),
                        if patch.len() == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::Pillow { faces, tolerance } => {
                let given: Vec<_> = faces
                    .iter()
                    .map(|f| (CellId::from_raw(f.face), f.block.map(CellId::from_raw)))
                    .collect();
                let patch = self.blocking.pillow_sides(&given)?;
                let _ = tolerance;
                self.pillow_patch(&patch)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "pillowed {} face{} — {} nodes, {} edges, {} faces, {} blocks",
                        faces.len(),
                        if faces.len() == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::ExtrudeFace { faces, height } => {
                let picked: Vec<(CellId, CellId)> = faces
                    .iter()
                    .map(|f| (CellId::from_raw(f.face), CellId::from_raw(f.block)))
                    .collect();
                let grown = self.blocking.extrude_faces(&picked, height)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} block{} grown by {height:.3} — \
                         {} nodes, {} edges, {} faces, {} blocks",
                        grown.len(),
                        if grown.len() == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::ExtrudePatch { face, height } => {
                let face = CellId::from_raw(face);
                let raised = self.blocking.extrude_patch(face, height)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} block{} raised from the patch by {height:.3} — \
                         {} nodes, {} edges, {} faces, {} blocks",
                        raised.len(),
                        if raised.len() == 1 { "" } else { "s" },
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::Smooth {
                rounds,
                share,
                method,
            } => {
                let Session {
                    blocking,
                    geometry,
                    composites,
                    ..
                } = self;
                let model = geometry.as_deref().map(|g| Model::new(g, composites));
                let how = Smoothing {
                    rounds,
                    share,
                    held: &[],
                };
                let project = |on: On, at| model.and_then(|m| m.project(on.dim, on.tag, at));
                let furthest = match method {
                    Smoother::Cubes => {
                        let first = blocking.smooth(how, project);
                        // Curved, the nodes and the control points together,
                        // from where the nodes alone settled.
                        first.max(self.smooth_nets(rounds, share)?)
                    }
                    // The corners only: a curved cell's shape follows its
                    // corners as it does a move, and smoothing the control
                    // nets would be the other smoothing again.
                    Smoother::Laplace => blocking.smooth_laplace(how, project),
                };
                let blocking = &self.blocking;
                Ok(Outcome {
                    script: None,
                    // Two reasons for nothing to move, and they want different
                    // things of the reader: one is a blocking with nothing
                    // free, the other one already as good as it gets.
                    message: if furthest == 0.0 && blocking.smoothable(&[]) == 0 {
                        "nothing moved — every node is held, follows a point, or is on the \
                         boundary following nothing"
                            .to_string()
                    } else if furthest == 0.0 {
                        let free = blocking.smoothable(&[]);
                        format!(
                            "already settled — none of the {free} free node{} has anywhere \
                             better to go",
                            if free == 1 { "" } else { "s" },
                        )
                    } else {
                        format!(
                            "smoothed{} {rounds} time{} by {:.0}% — the furthest any node went was {furthest:.4}",
                            if method == Smoother::Laplace { " by averaging" } else { "" },
                            if rounds == 1 { "" } else { "s" },
                            share * 100.0,
                        )
                    },
                    view_changed: true,
                })
            }
            Command::LoadGeometry { msh, name } => {
                let geometry = Geometry::read(&msh)?;
                let what = if name.is_empty() {
                    "geometry".to_string()
                } else {
                    name
                };
                let message = format!(
                    "{what} loaded — {} corner{}, {} curve{}, {} surface{} ({} triangles){}",
                    geometry.corners().len(),
                    plural(geometry.corners().len()),
                    geometry.curves().len(),
                    plural(geometry.curves().len()),
                    geometry.surfaces().len(),
                    plural(geometry.surfaces().len()),
                    geometry.nb_triangles(),
                    match geometry.skipped() {
                        0 => String::new(),
                        n => format!(", {n} element{} of other kinds ignored", plural(n)),
                    },
                );
                let message = message + &self.forget_the_geometry();
                self.geometry = Some(Arc::new(geometry));
                self.geometry_generation += 1;
                // The view changes too, even though not one block moved: the
                // rebasing origin is settled over the geometry as well, and a
                // geometry far from the blocks moves it.
                Ok(Outcome {
                    script: None,
                    message,
                    view_changed: true,
                })
            }
            Command::SetDegree { degree } => {
                if !(1..=curved::MAX_DEGREE).contains(&degree) {
                    return Err(SessionError::BadCommand(format!(
                        "a degree is a whole number from 1 to {}, not {degree}",
                        curved::MAX_DEGREE
                    )));
                }
                let was = self.degree;
                self.degree = degree;
                // What the blocks are has changed, and the mesh of them with it.
                self.drop_mesh();
                Ok(Outcome {
                    script: None,
                    message: match (was == degree, degree) {
                        (true, _) => format!("the blocks are already of degree {degree}"),
                        (false, 1) => "blocks of degree 1: straight edges".to_string(),
                        (false, _) => format!("blocks of degree {degree}"),
                    },
                    view_changed: true,
                })
            }
            Command::MoveControl {
                cell,
                id,
                index,
                to,
            } => self.move_control(cell, CellId::from_raw(id), &index, to),
            Command::LoadCad { gcad, name } => {
                let (exact, info) = gecko_geom::gcad::read(&gcad)?;
                let what = if name.is_empty() {
                    "geometry".to_string()
                } else {
                    name
                };
                let (vertices, edges, faces) = (
                    exact.vertices().len(),
                    exact.edges().len(),
                    exact.faces().len(),
                );
                let geometry = exact
                    .into_geometry()
                    .ok_or_else(|| SessionError::NoTessellation(what.clone()))?;
                let message = format!(
                    "{what} loaded, exact — {vertices} {}, {edges} edge{}, {faces} face{}, \
                     NURBS{}; drawn with {} triangles",
                    if vertices == 1 { "vertex" } else { "vertices" },
                    plural(edges),
                    plural(faces),
                    if info.source.is_empty() {
                        String::new()
                    } else {
                        format!(", from {}", info.source)
                    },
                    geometry.nb_triangles(),
                );
                let message = message + &self.forget_the_geometry();
                self.geometry = Some(Arc::new(geometry));
                self.geometry_generation += 1;
                Ok(Outcome {
                    script: None,
                    message,
                    view_changed: true,
                })
            }
            Command::Classify { tolerance } => {
                self.tolerance = tolerance;
                let (nodes, edges, faces) = self.classify(tolerance)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "classified {nodes} node{}, {edges} edge{} and {faces} face{} \
                         onto the geometry",
                        plural(nodes),
                        plural(edges),
                        plural(faces),
                    ),
                    view_changed: true,
                })
            }
            Command::ClassifyNode { nodes, on } => {
                let on = match on {
                    Some(place) => Some(self.place(&place, gecko_geom::CORNER)?),
                    None => None,
                };
                // Every name checked before anything moves. Half a gesture
                // carried out is worse than none of it: the undo would put
                // back a state nobody asked for either.
                let names = self.named(&nodes)?;
                for node in &names {
                    self.blocking.set_node_class(*node, on)?;
                    // Put it where it now says it is, unless it is frozen,
                    // in which case nobody moves it — that is what frozen
                    // means.
                    if !self.blocking.is_frozen(*node) {
                        self.pull_onto_class(*node)?;
                    }
                }
                Ok(Outcome {
                    script: None,
                    message: match on {
                        Some(on) => {
                            format!("{} put on {}", these(&names), name_in(on, &self.composites))
                        }
                        None => format!("{} on nothing now", these(&names)),
                    },
                    view_changed: true,
                })
            }
            Command::ClassifyEdge { edges, on: None } => {
                let names = cells(&edges, "edge")?;
                for edge in &names {
                    self.blocking.set_edge_free(*edge)?;
                }
                Ok(Outcome {
                    script: None,
                    message: format!("{} on nothing now", listed(&names, "edge")),
                    view_changed: true,
                })
            }
            Command::ClassifyFace {
                faces, on: None, ..
            } => {
                let names = cells(&faces, "face")?;
                for face in &names {
                    self.blocking.set_face_free(*face)?;
                }
                Ok(Outcome {
                    script: None,
                    message: format!("{} on nothing now", listed(&names, "face")),
                    view_changed: true,
                })
            }
            Command::ClassifyEdge {
                edges,
                on: Some(on),
            } => {
                let on = self.place(&on, gecko_geom::CURVE)?;
                let names = cells(&edges, "edge")?;
                for edge in &names {
                    self.blocking.set_edge_class(*edge, Some(on))?;
                }
                self.settle_classification();
                for edge in &names {
                    if self.blocking.edge_class(*edge) != Some(on) {
                        let ends: Vec<String> = self
                            .blocking
                            .edges()
                            .find(|e| e.0 == *edge)
                            .map(|(_, a, b, _)| [a, b].map(|n| self.class_of_node(n)).to_vec())
                            .unwrap_or_default();
                        return Err(SessionError::Unplaceable(format!(
                            "edge {edge} cannot stay on {}: its ends are on {}",
                            name_in(on, &self.composites),
                            ends.join(" and ")
                        )));
                    }
                }
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} put on {}",
                        listed(&names, "edge"),
                        name_in(on, &self.composites)
                    ),
                    view_changed: true,
                })
            }
            Command::ClassifyFace {
                faces,
                on: Some(on),
                down,
            } => {
                let on = self.place(&on, gecko_geom::SURFACE)?;
                let names = cells(&faces, "face")?;
                for face in &names {
                    if down {
                        self.lay_down(*face, on)?;
                    }
                    self.blocking.set_face_class(*face, Some(on))?;
                }
                self.settle_classification();
                for face in &names {
                    if self.blocking.face_class(*face) != Some(on) {
                        let sides: Vec<String> = self
                            .blocking
                            .faces()
                            .find(|f| f.0 == *face)
                            .map(|(_, edges)| {
                                edges
                                    .iter()
                                    .map(|e| match self.blocking.edge_class(*e) {
                                        Some(c) => name_in(c, &self.composites),
                                        None => "nothing".to_string(),
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        return Err(SessionError::Unplaceable(format!(
                            "face {face} cannot stay on {}: its edges are on {}",
                            name_in(on, &self.composites),
                            sides.join(", ")
                        )));
                    }
                }
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} put on {}",
                        listed(&names, "face"),
                        name_in(on, &self.composites)
                    ),
                    view_changed: true,
                })
            }
            Command::Merge { dim, tags } => {
                let geometry = self.geometry.clone().ok_or(SessionError::NoGeometry)?;
                let tag = self.composites.merge(&geometry, dim, &tags)?;
                self.follow_merges()?;
                // Drawn and picked as one now: the picture is another one.
                self.geometry_generation += 1;
                Ok(Outcome {
                    script: None,
                    message: format!("merged into {}", self.merge_said(tag)),
                    view_changed: true,
                })
            }
            Command::MergeSmooth { angle } => {
                let geometry = self.geometry.clone().ok_or(SessionError::NoGeometry)?;
                let found = self.composites.merge_smooth(&geometry, angle);
                self.follow_merges()?;
                if !found.merges.is_empty() || !found.seams.is_empty() {
                    self.geometry_generation += 1;
                }
                let mut made: Vec<String> =
                    found.merges.iter().map(|m| self.merge_said(*m)).collect();
                // A seam is not a merge of two things but the cut down one,
                // gone: said as what it went into, with any corner that
                // went with it onto what is left through it.
                for (curve, surface) in &found.seams {
                    made.push(format!(
                        "curve {curve} into {}",
                        name_in(
                            On {
                                dim: gecko_geom::SURFACE,
                                tag: self.composites.image(gecko_geom::SURFACE, *surface).1,
                            },
                            &self.composites
                        )
                    ));
                }
                for ((dim, tag), by) in self.composites.taken() {
                    if dim == gecko_geom::CORNER && !self.composites.is_merged(by.1) {
                        made.push(format!(
                            "corner {tag} into {}",
                            name_in(
                                On {
                                    dim: by.0,
                                    tag: by.1
                                },
                                &self.composites
                            )
                        ));
                    }
                }
                // The nearest miss, so that a join that was nearly smooth
                // enough is a number to adjust rather than a mystery.
                let miss = found
                    .joins
                    .iter()
                    .filter(|j| !j.merged)
                    .min_by(|a, b| a.degrees.total_cmp(&b.degrees))
                    .map(|j| {
                        format!(
                            "; the nearest miss is {} at {}, {:.1}° off",
                            match j.dim {
                                gecko_geom::CURVE =>
                                    format!("curves {} and {}", j.pair.0, j.pair.1),
                                _ if j.pair.0 == j.pair.1 =>
                                    format!("surface {} with itself", j.pair.0),
                                _ => format!("surfaces {} and {}", j.pair.0, j.pair.1),
                            },
                            name_of(On {
                                dim: j.across.0,
                                tag: j.across.1
                            }),
                            j.degrees
                        )
                    })
                    .unwrap_or_default();
                Ok(Outcome {
                    script: None,
                    message: if made.is_empty() {
                        format!("nothing meets within {angle}° of smooth{miss}")
                    } else {
                        format!("merged {}{miss}", made.join(", and "))
                    },
                    view_changed: true,
                })
            }
            Command::FreezeNode { nodes, frozen } => {
                let names = self.named(&nodes)?;
                for node in &names {
                    self.blocking.set_frozen(*node, frozen)?;
                }
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} {}",
                        these(&names),
                        if frozen { "frozen" } else { "thawed" }
                    ),
                    view_changed: true,
                })
            }
            Command::BoxGeometry { surfaces, margin } => {
                let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
                let corners = geometry.bounding_box(&surfaces, margin)?;
                let id = self.blocking.add_block(corners)?;
                let round = if surfaces.is_empty() {
                    "the whole geometry".to_string()
                } else {
                    format!("{} surface{}", surfaces.len(), plural(surfaces.len()))
                };
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "block {id} boxes {round} — \
                         {} nodes, {} edges, {} faces, {} blocks",
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
            Command::Group {
                name,
                blocks,
                written,
                entities,
            } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(GroupError::Unnamed.into());
                }
                // Every name checked before anything is written: a group
                // half filled is worse than one not made, since the undo
                // would put back a state nobody asked for.
                let named = self.named_blocks(&blocks)?;
                let held = self.named_entities(&entities)?;
                let bit = self
                    .groups
                    .make(&name, written.unwrap_or(true))
                    .ok_or(GroupError::Full)?
                    .bit;
                if let Some(written) = written {
                    self.groups.write_out(&name, written)?;
                }
                self.blocking.set_in_group(&named, bit, true)?;
                let all = self.groups.hold(&name, &held, true)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} block{} in {name:?} — {} in all{}{}",
                        named.len(),
                        plural(named.len()),
                        self.in_group(bit),
                        if held.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "; {} entit{} of the geometry — {all} in all",
                                held.len(),
                                if held.len() == 1 { "y" } else { "ies" }
                            )
                        },
                        if self.groups.by_name(&name).is_some_and(|g| g.written) {
                            ""
                        } else {
                            ", not written into the mesh"
                        },
                    ),
                    view_changed: true,
                })
            }
            Command::Ungroup {
                name,
                blocks,
                entities,
            } => {
                let bit = self
                    .groups
                    .by_name(&name)
                    .ok_or_else(|| GroupError::NoSuch(name.clone()))?
                    .bit;
                let named = self.named_blocks(&blocks)?;
                let held = self.named_entities(&entities)?;
                self.blocking.set_in_group(&named, bit, false)?;
                let left = self.groups.hold(&name, &held, false)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{} block{} out of {name:?} — {} left{}",
                        named.len(),
                        plural(named.len()),
                        self.in_group(bit),
                        if held.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "; {} entit{} of the geometry out — {left} left",
                                held.len(),
                                if held.len() == 1 { "y" } else { "ies" }
                            )
                        },
                    ),
                    view_changed: true,
                })
            }
            Command::RenameGroup { name, to } => {
                let to = to.trim().to_string();
                if to.is_empty() {
                    return Err(GroupError::Unnamed.into());
                }
                self.groups.rename(&name, &to)?;
                Ok(Outcome {
                    script: None,
                    message: format!("{name:?} is now {to:?}"),
                    // Nothing moved, but what the scene is colored and
                    // filtered by has a different name on it.
                    view_changed: true,
                })
            }
            Command::DropGroup { name } => {
                let bit = self.groups.drop(&name)?;
                self.blocking.drop_group(bit);
                Ok(Outcome {
                    script: None,
                    message: format!("{name:?} is gone — the blocks that were in it are not"),
                    view_changed: true,
                })
            }
            Command::Reset => {
                self.blocking = Blocking::new()?;
                self.shapes = shaped::Shapes::default();
                // The composites go with the geometry they name: their tags
                // are indices into their own list, and a list kept across a
                // new geometry would hand out the old model's entities
                // under the new one's names.
                let had = self.geometry.take().is_some();
                self.composites = Composites::new();
                self.groups = Groups::new();
                self.drop_mesh();
                if had {
                    self.geometry_generation += 1;
                }
                Ok(Outcome {
                    script: None,
                    message: "the session is empty".to_string(),
                    view_changed: true,
                })
            }
            Command::ClearGeometry => {
                let message = format!("geometry cleared{}", self.forget_the_geometry());
                self.geometry = None;
                self.geometry_generation += 1;
                Ok(Outcome {
                    script: None,
                    message,
                    view_changed: true,
                })
            }
            Command::LoadBlocking { gblock, name } => {
                let what = if name.is_empty() {
                    "the blocking".to_string()
                } else {
                    name
                };
                let (blocking, groups, degree) = blockfile::read(&gblock).map_err(|e| {
                    SessionError::BadCommand(format!("{what} is not a block structure: {e}"))
                })?;
                self.blocking = blocking;
                self.groups = groups;
                self.degree = degree;
                self.shapes = shaped::Shapes::default();
                self.drop_mesh();
                let (blocks, patches) = (self.blocking.nb_blocks(), self.blocking.nb_patches());
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "{what} loaded — {blocks} block{}{}, {} node{}, on nothing{}",
                        plural(blocks),
                        match patches {
                            0 => String::new(),
                            n => format!(" and {n} patch{}", if n == 1 { "" } else { "es" }),
                        },
                        self.blocking.nb_nodes(),
                        plural(self.blocking.nb_nodes()),
                        if self.geometry.is_some() {
                            ": classify them onto the geometry"
                        } else {
                            ""
                        },
                    ),
                    view_changed: true,
                })
            }
            Command::SetSegments { edge, segments } => {
                let edge = CellId::from_raw(edge);
                let segments = segments.clamp(1, MAX_SEGMENTS);
                self.blocking.set_sheet_segments(edge, segments)?;
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "the sheet through {edge} is in {segments} segment{}",
                        plural(segments as usize)
                    ),
                    // The blocking has not moved; what changed is a number
                    // the next mesh will read.
                    view_changed: false,
                })
            }
            Command::AeroBlock {
                vehicle,
                far,
                layers,
                first,
                resolution,
                smoothing,
                insertions,
                wall,
                segments,
                symmetry,
            } => self.aero_block(
                &vehicle, &far, layers, first, resolution, smoothing, insertions, wall, segments,
                &symmetry,
            ),
            Command::SmoothMesh { rounds, share, .. } => {
                let Session {
                    blocking,
                    geometry,
                    composites,
                    mesh,
                    ..
                } = self;
                let Some(mesh) = mesh.as_mut() else {
                    return Err(SessionError::BadCommand(
                        "there is no mesh to smooth: mesh the blocking first".to_string(),
                    ));
                };
                let model = geometry.as_deref().map(|g| Model::new(g, composites));
                let furthest = blocking.smooth_mesh(mesh, rounds, share, |on, at| {
                    model.as_ref().and_then(|m| m.project(on.dim, on.tag, at))
                });
                let message = if furthest == 0.0 {
                    format!("mesh already settled; {}", quality_line(mesh))
                } else {
                    format!(
                        "mesh smoothed {rounds} time{} by {:.0}% — the furthest any node went \
                         was {furthest:.4}; {}",
                        if rounds == 1 { "" } else { "s" },
                        share * 100.0,
                        quality_line(mesh),
                    )
                };
                self.mesh_generation += 1;
                Ok(Outcome {
                    script: None,
                    message,
                    // The blocking is as it was: nothing to settle, and the
                    // mesh is what changed, which the generation says.
                    view_changed: false,
                })
            }
            Command::Mesh { segments } => {
                let segments = segments.clamp(1, MAX_SEGMENTS);
                let mesh = {
                    let Session {
                        blocking,
                        geometry,
                        composites,
                        shapes,
                        ..
                    } = self;
                    let model = geometry.as_deref().map(|g| Model::new(g, composites));
                    // Above degree 1 the mesh is laid in the curved blocks:
                    // each edge's points evenly along its curve rather than
                    // its chord, and the faces' and blocks' points where
                    // their patches and volumes are.
                    let degree = self.degree as usize;
                    let edges = curved::edge_curves(blocking, model.as_ref(), degree, shapes);
                    let patches =
                        curved::face_patches(blocking, model.as_ref(), degree, &edges, shapes);
                    let volumes = curved::block_volumes(blocking, &patches, shapes, degree);
                    let curves: BTreeMap<CellId, (gecko_geom::nurbs::Curve, curved::ArcLength)> =
                        edges
                            .into_iter()
                            .map(|(e, c)| {
                                let arc = curved::ArcLength::of(&c, 256);
                                (e, (c, arc))
                            })
                            .collect();
                    let first: BTreeMap<CellId, CellId> = blocking
                        .edges_in_full()
                        .map(|(e, [a, _], _, _)| (e, a))
                        .collect();
                    // The parameter on an edge a share `t` of the way from
                    // `start`, one of its ends: by length, as its points.
                    let from = |edge: CellId, start: CellId, t: f64| -> Option<f64> {
                        let (_, arc) = curves.get(&edge)?;
                        Some(if first.get(&edge) == Some(&start) {
                            arc.param(t)
                        } else {
                            1.0 - arc.param(1.0 - t)
                        })
                    };
                    let cycles: BTreeMap<CellId, ([CellId; 4], [CellId; 4])> = if patches.is_empty()
                    {
                        BTreeMap::new()
                    } else {
                        blocking
                            .face_names()
                            .into_iter()
                            .filter_map(|f| blocking.face_cells(f).map(|c| (f, c)))
                            .collect()
                    };
                    let frames: BTreeMap<CellId, gecko_core::cells::Hex> = if volumes.is_empty() {
                        BTreeMap::new()
                    } else {
                        blocking.hexes().into_iter().map(|h| (h.block, h)).collect()
                    };
                    // A face's parameters at a point of its lattice: each
                    // blended between the two sides it runs along, so that
                    // its points meet its edges' where they are.
                    let across = |face: CellId, a: f64, b: f64| -> Option<[f64; 3]> {
                        let patch = patches.get(&face)?;
                        let (c, sides) = cycles.get(&face)?;
                        let low = from(sides[0], c[0], a)?;
                        let high = 1.0 - from(sides[2], c[2], 1.0 - a)?;
                        let right = from(sides[1], c[1], b)?;
                        let left = 1.0 - from(sides[3], c[3], 1.0 - b)?;
                        let u = (1.0 - b) * low + b * high;
                        let v = (1.0 - a) * left + a * right;
                        Some(patch.surface.eval(u, v))
                    };
                    // A block's likewise, each blended between the four
                    // edges it runs along.
                    let through = |block: CellId, w: [f64; 3]| -> Option<[f64; 3]> {
                        let volume = volumes.get(&block)?;
                        let hex = frames.get(&block)?;
                        let (c, e) = (hex.corners, hex.edges);
                        let [a, b, g] = w;
                        let u = (1.0 - b) * (1.0 - g) * from(e[0], c[0], a)?
                            + b * (1.0 - g) * from(e[2], c[3], a)?
                            + (1.0 - b) * g * from(e[4], c[4], a)?
                            + b * g * from(e[6], c[7], a)?;
                        let v = (1.0 - a) * (1.0 - g) * from(e[3], c[0], b)?
                            + a * (1.0 - g) * from(e[1], c[1], b)?
                            + (1.0 - a) * g * from(e[7], c[4], b)?
                            + a * g * from(e[5], c[5], b)?;
                        let w = (1.0 - a) * (1.0 - b) * from(e[8], c[0], g)?
                            + a * (1.0 - b) * from(e[9], c[1], g)?
                            + a * b * from(e[10], c[2], g)?
                            + (1.0 - a) * b * from(e[11], c[3], g)?;
                        Some(volume.eval(u, v, w))
                    };
                    let planes: BTreeMap<i32, _> = match geometry.as_deref() {
                        Some(g) if g.exact().is_none() => g
                            .surfaces()
                            .iter()
                            .filter_map(|s| Some((s.tag, g.plane_of(s.tag)?)))
                            .collect(),
                        _ => BTreeMap::new(),
                    };
                    let project = |on: On, p: [f64; 3]| match planes
                        .get(&on.tag)
                        .filter(|_| on.dim == gecko_geom::SURFACE)
                    {
                        Some((at, n)) => {
                            let off: f64 = (0..3).map(|k| (p[k] - at[k]) * n[k]).sum();
                            Some([0, 1, 2].map(|k| p[k] - off * n[k]))
                        }
                        None => model.and_then(|m| m.project(on.dim, on.tag, p)),
                    };
                    blocking.mesh_along(
                        segments,
                        project,
                        |edge, t| curves.get(&edge).map(|(c, arc)| c.eval(arc.param(t))),
                        across,
                        through,
                    )
                };
                let mut message =
                    format!("meshed — {}; {}", vtk::count(&mesh), quality_line(&mesh));
                // Straight blocks over a vehicle that bulges past them: the
                // layers' curved shapes are there, and unused.
                if self.degree <= 1
                    && self.fields.is_some()
                    && !self.shapes.is_empty()
                    && inverted(&mesh, Cells::Hexes) > 0
                {
                    message += ". At degree 1 the blocks are straight, and where the vehicle \
                                bulges past the first layer its cells are inside out: \
                                gecko.set_degree(2) or more lays the mesh in the layers' \
                                curved shapes";
                }
                self.mesh = Some(mesh);
                self.mesh_generation += 1;
                Ok(Outcome {
                    script: None,
                    message,
                    view_changed: false,
                })
            }
            Command::ClearMesh => {
                self.drop_mesh();
                Ok(Outcome {
                    script: None,
                    message: "mesh cleared".to_string(),
                    view_changed: false,
                })
            }
            // Caught in `apply`, which has to deal with them before it
            // takes the state that an ordinary command is undone back to.
            // Not a panic: a kernel inside a browser tab has nowhere good
            // to panic to.
            Command::Undo | Command::SetHistory { .. } => Err(SessionError::BadCommand(
                "undo and set_history are handled before this".to_string(),
            )),
            Command::ShowSheet { .. }
            | Command::ShowChord { .. }
            | Command::ShowSheetsOf { .. }
            | Command::ShowChordsOf { .. }
            | Command::ShowAllSheets { .. }
            | Command::ShowAllChords { .. }
            | Command::Hide { .. }
            | Command::ShowPlanes { .. }
            | Command::ShowCrossField { .. }
            | Command::ShowMedialAxis { .. } => Err(SessionError::BadCommand(
                "showing and hiding are handled before this".to_string(),
            )),
            Command::FrameFieldBlocking { surface } => self.frame_field_blocking(surface),
            Command::MedialAxisBlocking {
                surface,
                size,
                tolerance,
            } => self.medial_axis_blocking(surface, size, tolerance),
            Command::MedialAxisBlockings {
                surfaces,
                size,
                tolerance,
            } => self.medial_axis_blockings(&surfaces, size, tolerance),
            Command::Mirror { plane, tolerance } => self.mirror(plane, tolerance),
            Command::Symmetrize { plane } => self.symmetrize(plane),
            Command::SymmetrizeMesh { plane } => self.symmetrize_mesh(plane),
            Command::SmoothMeshStep { .. } | Command::SmoothMeshStop => Err(
                SessionError::BadCommand("a smoothing's steps are handled before this".to_string()),
            ),
            Command::GlueFaces { first, second } => {
                let (first, second) = (CellId::from_raw(first), CellId::from_raw(second));
                // The geometry has to be lent to the glue rather than asked
                // about afterwards: the corners meet in the middle, and a
                // welded corner has to land on whatever the two of them
                // leave it classified on, which only the triangles know.
                let Session {
                    blocking,
                    geometry,
                    composites,
                    ..
                } = self;
                let model = geometry.as_deref().map(|g| Model::new(g, composites));
                let unmet = blocking.glue_faces(
                    first,
                    second,
                    |a, b, near| {
                        model.and_then(|m| {
                            m.meet((a.dim, a.tag), (b.dim, b.tag), near)
                                .map(|(dim, tag)| On { dim, tag })
                        })
                    },
                    |on, at| model.and_then(|m| m.project(on.dim, on.tag, at)),
                )?;
                let dropped = unmet
                    .iter()
                    .map(|u| {
                        format!(
                            "; node {} kept {} and left {}",
                            u.node,
                            name_in(u.kept, &self.composites),
                            name_in(u.dropped, &self.composites)
                        )
                    })
                    .collect::<String>();
                Ok(Outcome {
                    script: None,
                    message: format!(
                        "faces {first} and {second} glued — {} nodes, {} edges, {} faces, {} blocks{dropped}",
                        self.blocking.nb_nodes(),
                        self.blocking.nb_edges(),
                        self.blocking.nb_faces(),
                        self.blocking.nb_blocks(),
                    ),
                    view_changed: true,
                })
            }
        }
    }

    /// The names a command gave, checked against the model before any of
    /// them is acted on.
    ///
    /// An empty list is refused rather than quietly doing nothing: it means
    /// the interface sent a gesture with nothing selected, and a command
    /// that changed nothing would still cost a step of undo.
    /// The same for **blocks**, and an empty list is not an error.
    ///
    /// Its own function rather than [`named`][Self::named]: that one looks
    /// up nodes, and a block's name and a node's are both small numbers —
    /// so passing blocks to it checks that a node of that number exists,
    /// which is no check at all. And naming no blocks is a thing somebody
    /// does on purpose: making a group before filling it, or saying
    /// whether an existing one reaches the mesh.
    fn named_blocks(&self, blocks: &[u32]) -> Result<Vec<CellId>, SessionError> {
        let names: Vec<CellId> = blocks.iter().copied().map(CellId::from_raw).collect();
        for block in &names {
            if !self.blocking.is_block(*block) {
                return Err(BlockingError::NoSuchBlock(*block).into());
            }
        }
        Ok(names)
    }

    /// Entities of the geometry a group is told of, checked against the
    /// model, each as the model has it now: a piece of a merge, the merge.
    fn named_entities(&self, entities: &Entities) -> Result<Vec<(u8, i32)>, SessionError> {
        if entities.is_empty() {
            return Ok(Vec::new());
        }
        let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
        let mut out = Vec::new();
        for (dim, tag) in entities.all() {
            let merged = self.composites.is_merged(tag)
                && self.composites.members(tag).is_some_and(|(d, _)| d == dim);
            if !merged && (tag <= 0 || geometry.containing(dim, tag).is_empty()) {
                return Err(SessionError::NoSuchEntity(name_of(On { dim, tag })));
            }
            out.push(self.composites.image(dim, tag));
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// What a [`Place`] names, checked against the model: every tag an
    /// entity of that dimension, and several made one composite.
    ///
    /// `at_least` is the lowest dimension the cell may go on — an edge is
    /// never pinned to a point, nor a face to a curve.
    fn place(&mut self, place: &Place, at_least: u8) -> Result<On, SessionError> {
        let geometry = self.geometry.as_deref().ok_or(SessionError::NoGeometry)?;
        let dim = place.dim;
        if dim > gecko_geom::SURFACE || dim < at_least {
            return Err(SessionError::Unplaceable(format!(
                "nothing of dimension {dim} can be put there — {}",
                ["a corner", "a curve", "a surface"][at_least as usize].to_string() + " at least"
            )));
        }
        let tags = place.tag.list();
        if tags.is_empty() {
            return Err(SessionError::BadCommand("no entity named".to_string()));
        }
        for &tag in &tags {
            // A merge is an entity of the model and may be named by its
            // tag — it is what a click on it answers. Any other composite
            // is named by its members, never by its number, which is an
            // accident of the order they were made in.
            if self.composites.is_merged(tag)
                && self.composites.members(tag).is_some_and(|(d, _)| d == dim)
            {
                continue;
            }
            if tag <= 0 || geometry.containing(dim, tag).is_empty() {
                return Err(SessionError::NoSuchEntity(name_of(On { dim, tag })));
            }
        }
        if dim == gecko_geom::CORNER && tags.len() > 1 {
            return Err(SessionError::Unplaceable(
                "a node is on one corner or another, not on several".to_string(),
            ));
        }
        // A piece of a merge means the merge: it is what the model has
        // now, and a cell put on one of its pieces would be put on what
        // the merge was made to get rid of.
        let images: BTreeSet<(u8, i32)> = tags
            .iter()
            .map(|&t| self.composites.image(dim, t))
            .collect();
        if images.len() == 1 {
            let (dim, tag) = *images.iter().next().expect("one");
            if dim < at_least {
                return Err(SessionError::Unplaceable(format!(
                    "{} is no lower than {}",
                    name_in(On { dim, tag }, &self.composites),
                    ["a corner", "a curve", "a surface"][at_least as usize]
                )));
            }
            return Ok(On { dim, tag });
        }
        let mut members: Vec<i32> = Vec::new();
        for (d, t) in images {
            if d != dim {
                return Err(SessionError::Unplaceable(format!(
                    "{} is inside {} now",
                    name_of(On { dim, tag: tags[0] }),
                    name_in(On { dim: d, tag: t }, &self.composites)
                )));
            }
            match self.composites.members(t) {
                Some((_, inside)) => members.extend_from_slice(inside),
                None => members.push(t),
            }
        }
        let tag = self.composites.group(dim, &members);
        Ok(On { dim, tag })
    }

    /// Put a face's corners and sides on the rim of what it is to cover.
    ///
    /// The rim is every curve of the model on which exactly one of the
    /// target's surfaces lies — a seam between two of them is inside it,
    /// not on its rim. A corner of the face goes to the nearest point of
    /// the rim, and is on a corner of the rim if one is within the snap
    /// tolerance of that point, or else on the curve. A side is on the
    /// curve its two ends share, or on the two curves meeting at a corner
    /// of the rim that its ends are on, taken as one; on the target itself
    /// when neither. A target with no rim, a closed surface, takes the
    /// corners itself.
    fn lay_down(&mut self, face: CellId, on: On) -> Result<(), SessionError> {
        let geometry = self.geometry.clone().ok_or(SessionError::NoGeometry)?;
        let (nodes, edges) = self
            .blocking
            .face_cells(face)
            .ok_or(BlockingError::NoSuchFace(face))?;
        let pieces = |composites: &Composites, tag: i32| -> Vec<i32> {
            composites
                .members(tag)
                .map(|(_, m)| m.to_vec())
                .unwrap_or_else(|| vec![tag])
        };
        let target = pieces(&self.composites, on.tag);
        let reach = self.tolerance.max(0.0) * geometry.span();

        /// Where a side of the face goes.
        enum Side {
            Curve(i32),
            Pair(Vec<i32>),
            Across,
        }

        let (placed, sides) = {
            let model = Model::new(&geometry, &self.composites);
            let rim: Vec<i32> = model
                .visible(gecko_geom::CURVE)
                .into_iter()
                .filter(|&c| {
                    pieces(&self.composites, c).iter().all(|&p| {
                        geometry
                            .containing(gecko_geom::CURVE, p)
                            .iter()
                            .filter(|e| e.0 == gecko_geom::SURFACE && target.contains(&e.1))
                            .count()
                            == 1
                    })
                })
                .collect();
            let corners: Vec<i32> = model
                .visible(gecko_geom::CORNER)
                .into_iter()
                .filter(|&p| {
                    let up = model.containing(gecko_geom::CORNER, p);
                    rim.iter().any(|r| up.contains(&(gecko_geom::CURVE, *r)))
                })
                .collect();

            let mut placed: Vec<(CellId, On, [f64; 3])> = Vec::new();
            for node in nodes {
                let at = self
                    .blocking
                    .position(node)
                    .ok_or(BlockingError::NoSuchNode(node))?;
                let landed = rim
                    .iter()
                    .filter_map(|&r| {
                        let q = model.project(gecko_geom::CURVE, r, at)?;
                        Some((apart(q, at), r, q))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let (class, to) = match landed {
                    Some((_, curve, q)) => corners
                        .iter()
                        .filter_map(|&p| {
                            let c = model.project(gecko_geom::CORNER, p, q)?;
                            Some((apart(c, q), p, c))
                        })
                        .filter(|(d, _, _)| *d <= reach)
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, p, c)| {
                            (
                                On {
                                    dim: gecko_geom::CORNER,
                                    tag: p,
                                },
                                c,
                            )
                        })
                        .unwrap_or((
                            On {
                                dim: gecko_geom::CURVE,
                                tag: curve,
                            },
                            q,
                        )),
                    None => (on, model.project(on.dim, on.tag, at).unwrap_or(at)),
                };
                placed.push((node, class, to));
            }

            // The curves of the rim a node is on: its own, or those through
            // its corner.
            let along = |class: On| -> Vec<i32> {
                match class.dim {
                    gecko_geom::CURVE => vec![class.tag],
                    gecko_geom::CORNER => {
                        let up = model.containing(gecko_geom::CORNER, class.tag);
                        rim.iter()
                            .copied()
                            .filter(|r| up.contains(&(gecko_geom::CURVE, *r)))
                            .collect()
                    }
                    _ => Vec::new(),
                }
            };
            let class_of = |n: CellId| placed.iter().find(|p| p.0 == n).map(|p| p.1);
            let mut sides: Vec<(CellId, Side)> = Vec::new();
            for edge in edges {
                let (a, b) = self
                    .blocking
                    .edge_ends(edge)
                    .ok_or(BlockingError::NoSuchEdge(edge))?;
                let (Some(ca), Some(cb)) = (class_of(a), class_of(b)) else {
                    continue;
                };
                let (la, lb) = (along(ca), along(cb));
                let side = if let Some(c) = la.iter().find(|c| lb.contains(c)) {
                    Side::Curve(*c)
                } else if let Some((x, y)) = la
                    .iter()
                    .flat_map(|x| lb.iter().map(move |y| (*x, *y)))
                    .find(|(x, y)| {
                        corners.iter().any(|p| {
                            let up = model.containing(gecko_geom::CORNER, *p);
                            up.contains(&(gecko_geom::CURVE, *x))
                                && up.contains(&(gecko_geom::CURVE, *y))
                        })
                    })
                {
                    let mut both = pieces(&self.composites, x);
                    both.extend(pieces(&self.composites, y));
                    Side::Pair(both)
                } else {
                    Side::Across
                };
                sides.push((edge, side));
            }
            (placed, sides)
        };

        for (node, class, to) in placed {
            // A frozen node stays where it is and as it is: that is what
            // frozen means, and the check after this says if the face
            // cannot then be what it was told.
            if !self.blocking.is_frozen(node) {
                self.blocking.set_node_class(node, Some(class))?;
                self.blocking.set_position(node, to)?;
            }
        }
        for (edge, side) in sides {
            let class = match side {
                Side::Curve(tag) => On {
                    dim: gecko_geom::CURVE,
                    tag,
                },
                Side::Pair(both) => On {
                    dim: gecko_geom::CURVE,
                    tag: self.composites.group(gecko_geom::CURVE, &both),
                },
                Side::Across => on,
            };
            self.blocking.set_edge_class(edge, Some(class))?;
        }
        Ok(())
    }

    /// Every cell on something a merge has taken, onto what stands in for
    /// it: a node on the corner between two curves merged is on the merged
    /// curve now, an edge on the seam between two surfaces merged on the
    /// merged surface. Nothing moves — what took them contains them.
    fn follow_merges(&mut self) -> Result<(), SessionError> {
        let image = |on: On, composites: &Composites| {
            composites
                .stand_in(on.dim, on.tag)
                .map(|(dim, tag)| On { dim, tag })
        };
        let nodes: Vec<(CellId, On)> = self
            .blocking
            .nodes_in_full()
            .filter_map(|(n, _, on, _)| Some((n, image(on?, &self.composites)?)))
            .collect();
        for (n, on) in nodes {
            self.blocking.set_node_class(n, Some(on))?;
        }
        let edges: Vec<(CellId, On)> = self
            .blocking
            .edges()
            .filter_map(|(e, _, _, on)| Some((e, image(on?, &self.composites)?)))
            .collect();
        for (e, on) in edges {
            self.blocking.set_edge_class(e, Some(on))?;
        }
        let faces: Vec<(CellId, On)> = self
            .blocking
            .faces()
            .filter_map(|(f, _)| Some((f, image(self.blocking.face_class(f)?, &self.composites)?)))
            .collect();
        for (f, on) in faces {
            self.blocking.set_face_class(f, Some(on))?;
        }
        Ok(())
    }

    /// A merge as a message says it: what it is, what it is made of, and
    /// what it swallowed.
    fn merge_said(&self, tag: i32) -> String {
        let on = match self.composites.members(tag) {
            Some((dim, _)) => On { dim, tag },
            None => return format!("entity {tag}"),
        };
        let swallowed: Vec<String> = self
            .composites
            .swallowed(tag)
            .into_iter()
            .map(|(dim, tag)| name_of(On { dim, tag }))
            .collect();
        format!(
            "{}{}",
            name_in(on, &self.composites),
            if swallowed.is_empty() {
                String::new()
            } else {
                format!(", across {}", swallowed.join(", "))
            }
        )
    }

    /// What a node is on, as a message says it.
    fn class_of_node(&self, node: CellId) -> String {
        match self.blocking.node_class(node) {
            Some(on) => name_in(on, &self.composites),
            None => "nothing".to_string(),
        }
    }

    fn named(&self, nodes: &[u32]) -> Result<Vec<CellId>, SessionError> {
        if nodes.is_empty() {
            return Err(SessionError::BadCommand("no node named".to_string()));
        }
        let names: Vec<CellId> = nodes.iter().copied().map(CellId::from_raw).collect();
        for node in &names {
            if self.blocking.position(*node).is_none() {
                return Err(BlockingError::NoSuchNode(*node).into());
            }
        }
        Ok(names)
    }

    fn add(&mut self, corners: [[f64; 3]; 8]) -> Result<Outcome, SessionError> {
        let id = self.blocking.add_block(corners)?;
        Ok(Outcome {
            script: None,
            message: format!(
                "block {} added — {} nodes, {} edges, {} faces, {} blocks",
                id,
                self.blocking.nb_nodes(),
                self.blocking.nb_edges(),
                self.blocking.nb_faces(),
                self.blocking.nb_blocks(),
            ),
            view_changed: true,
        })
    }

    /// Classify everything, and put it where it now says it is.
    ///
    /// Nodes by **proximity**, dimension by dimension, stopping at the
    /// lowest dimension with anything in range; edges by **inference**,
    /// from what their two ends agree about. Never the other way round:
    /// measuring one point of an edge can land it on a curve neither of
    /// its endpoints touches, and a cell at odds with its own boundary is
    /// worse than one classified on nothing.
    ///
    /// Frozen nodes are left exactly as they are, classification included.
    /// A reclassification would be followed by a projection, and a
    /// projection is a move.
    ///
    /// Returns how many of each ended up on something.
    fn classify(&mut self, tolerance: f64) -> Result<(usize, usize, usize), SessionError> {
        {
            // Borrowed field by field: the block structure is being
            // written to while the geometry answers questions about it,
            // and they are two fields rather than one object.
            let Session {
                blocking,
                geometry,
                composites,
                ..
            } = self;
            let geometry = geometry.as_deref().ok_or(SessionError::NoGeometry)?;
            // Everything the geometry is asked goes through the model, so
            // that a side answers like any other entity.
            let model = Model::new(geometry, composites);
            let reach = [tolerance.max(0.0) * model.span(); 3];
            blocking.classify_nodes(
                // What a node already claims is ignored here on purpose:
                // this is the command that decides the whole blocking
                // again, and a confirmation of what it already said would
                // be no answer at all.
                |_, at| model.nearest(at, reach).map(|(dim, tag)| On { dim, tag }),
                |on, at| model.project(on.dim, on.tag, at),
            );
        }
        // A fresh start, not a confirmation: the settling keeps a
        // classification its boundary still allows, which is right while
        // editing and wrong when the whole point is to decide again.
        self.blocking.unclassify_cells();
        // Here as well as in `apply`, because the count below is of what
        // this pass achieved and the caller's message says so.
        self.settle_classification();

        let seen = self.blocking.census();
        Ok((
            seen.classified_nodes,
            seen.classified_edges,
            seen.classified_faces,
        ))
    }

    /// How many blocks are in the group with this bit.
    fn in_group(&self, bit: u8) -> usize {
        // One walk of the volumes, not one per block: `block_groups` finds
        // its block by name, which is itself a walk.
        self.blocking.counted_in_groups()[bit as usize]
    }

    /// Put the nodes this command **made** onto the geometry, when they
    /// are near enough to it.
    ///
    /// Only the ones it made. A node that was there before keeps whatever
    /// it had, including nothing: somebody who took a node off the model
    /// is not overruled by the next cut. New-ness is read off the corner
    /// key rather than off the name, because an operation that takes a
    /// block out renames nodes it did not create.
    ///
    /// Why this exists: a cut inherits what the edge it cut was
    /// classified on, which is exact and costs nothing — but a node made
    /// where there was nothing to inherit lands on the model classified on
    /// nothing, and every edge through it is then cleared. Over a session
    /// that bleeds: measured on one, twenty of seventy-two nodes sat on
    /// the geometry claiming nothing, and a fifth of the edges had been
    /// cleared because of them.
    ///
    /// The tolerance is the session's — the one the last `classify` was
    /// given, or the kernel's own until there has been one. Somebody
    /// working at five percent means five percent, and a node this pass
    /// leaves behind is one that comes back as an edge with nothing on
    /// it.
    /// The blocks with no geometry under them: what anything was
    /// classified on, the composites named over it, the curved cells'
    /// shapes that followed it, the mesh and the fields — all of the
    /// geometry about to go, and meaningless over the next one. The blocks
    /// themselves stay, where they are. What to add to the message.
    fn forget_the_geometry(&mut self) -> String {
        let classified = self.blocking.any_classified();
        self.blocking.unclassify_everything();
        self.composites = Composites::default();
        self.shapes = shaped::Shapes::default();
        self.fields = None;
        self.drop_mesh();
        let (blocks, patches) = (self.blocking.nb_blocks(), self.blocking.nb_patches());
        let kept = match (blocks, patches) {
            (0, 0) => return String::new(),
            (0, n) => format!("the {n} face{} kept", plural(n)),
            (n, _) => format!("the {n} block{} kept", plural(n)),
        };
        if classified {
            format!("; {kept}, on nothing — classify again")
        } else {
            format!("; {kept}")
        }
    }

    fn settle_fresh(&mut self, mark: u32, left_free: &[CellId]) {
        let Session {
            blocking,
            geometry,
            composites,
            tolerance,
            ..
        } = self;
        let tolerance = *tolerance;
        let Some(geometry) = geometry.as_deref() else {
            return;
        };
        let fresh: Vec<CellId> = blocking
            .nodes_since(mark)
            .into_iter()
            // Left unclassified on purpose, and so not a node waiting to be
            // told what it is on. A slab's inner corners are inside the
            // material: pulled onto the surface their opposites are on, the
            // slab would have no thickness left.
            .filter(|n| !left_free.contains(n))
            .filter(|n| blocking.node_class(*n).is_none() && !blocking.is_frozen(*n))
            // Born among nodes that are on the model. A block somebody
            // has just made — a cube, the box round a geometry — is not a
            // claim that it follows anything, and pinning its corners
            // because they happen to be near would be the interface
            // deciding something nobody said. A node cut into material
            // that *is* on the model is a different matter: everything
            // around it is pinned, and it was only ever unpinned because
            // there was nothing to inherit.
            .filter(|n| blocking.beside_the_classified(*n))
            .collect();
        if fresh.is_empty() {
            return;
        }
        let model = Model::new(geometry, composites);
        let reach = [tolerance.max(0.0) * model.span(); 3];
        blocking.classify_named(
            &fresh,
            // What it claims is nothing — that is why it is here — so
            // proximity is the whole answer.
            |_, at| model.nearest(at, reach).map(|(dim, tag)| On { dim, tag }),
            |on, at| model.project(on.dim, on.tag, at),
        );
    }

    /// Put each node a pillowing pulled in where its neighbours allow, or
    /// refuse the pillowing.
    ///
    /// The rules: the node goes to the point nearest where the step put it
    /// on what **every** classified neighbour of it is on, and takes the
    /// entity it lands on; with no classified neighbour it is free where
    /// the step put it. It is refused when that leaves it a point, or when
    /// it cannot move away from its copy there — the move it is left with
    /// more than 90° less [`PILLOW_ANGLE_DEGREES`] off its step.
    ///
    /// Every node is decided before any is moved, so a refusal leaves
    /// nothing half done (and the session puts the structure back anyway).
    fn settle_pulled(&mut self, pulled: &[gecko_core::Pulled]) -> Result<(), SessionError> {
        let Some(geometry) = self.geometry.as_deref() else {
            return Ok(());
        };
        let model = Model::new(geometry, &self.composites);
        let mut placed: Vec<(CellId, Option<On>, [f64; 3])> = Vec::new();
        for p in pulled {
            let (on, at) = place_pulled(&model, p)?;
            placed.push((p.node, on, at));
        }
        for (node, on, at) in placed {
            self.blocking.set_node_class(node, on)?;
            self.blocking.set_position(node, at)?;
        }
        Ok(())
    }

    /// See [`Command::FunSheet`].
    fn fun_sheet(&mut self, surfaces: &[i32], share: f64) -> Result<Outcome, SessionError> {
        if self.geometry.is_none() {
            return Err(SessionError::NoGeometry);
        }
        let named = |tags: &[i32]| {
            tags.iter()
                .map(|t| format!("S{t}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        // Every face on the surfaces, and for each node of them which of
        // the surfaces it lies along: what it is kept that far from.
        let mut faces: Vec<(CellId, Option<CellId>)> = Vec::new();
        let mut along: BTreeMap<CellId, Vec<i32>> = BTreeMap::new();
        let all: Vec<CellId> = self.blocking.faces().map(|(f, _)| f).collect();
        for face in all {
            let Some(On { dim: 2, tag }) = self.blocking.face_class(face) else {
                continue;
            };
            if !surfaces.contains(&tag) {
                continue;
            }
            faces.push((face, None));
            if let Some((nodes, _)) = self.blocking.face_cells(face) {
                for n in nodes {
                    let tags = along.entry(n).or_default();
                    if !tags.contains(&tag) {
                        tags.push(tag);
                    }
                }
            }
        }
        if faces.is_empty() {
            return Err(SessionError::Unplaceable(format!(
                "no face of the blocking is on {}",
                named(surfaces)
            )));
        }
        let patch = self.blocking.pillow_sides(&faces)?;
        // The depth is the surfaces' own: measured on their faces alone,
        // whatever the sheet goes on through.
        let depth = self.blocking.pillow_depth(&patch, share)?;

        // Where the sheet cannot end — an edge of its border where the face
        // of the outer boundary beyond is flush with it or rises from it,
        // and its nodes cannot slide — it goes on through the blocks, as
        // straight as it can: a 2-fun sheet.
        let through = self.blocking.straight_on(&patch, &[], false)?;
        let mut whole = patch.clone();
        whole.extend(through.iter().copied());

        // The faces gone on through are drawn in no further than their own
        // blocks allow: one depth for the surface, but a block inside can be
        // far thinner than those along it, and drawn in by the surface's
        // depth its nodes would cross.
        let inside: Vec<CellId> = through.iter().map(|(f, _)| *f).collect();

        // And the depth itself no deeper than the blocks along the surface
        // take without turning inside out. Their mean reach says how thick
        // they are face to face, not at their corners: the ring of an
        // o-grid round a small pipe is far thinner at the corners of the
        // square inside it, and a third of its mean draws the layer past
        // them. So it is laid, looked at, and laid again thinner while it
        // leaves more blocks inverted than there were — the structure is
        // what matters here, and a smoothing evens the thickness later.
        let inverted_before = self.inverted_blocks();
        let (kept_blocking, kept_shapes) = (self.blocking.clone(), self.shapes.clone());
        let mut laid = depth;
        let mut worst;
        let mut tries = 0;
        loop {
            worst = self.lay_parallel(&whole, &inside, &along, laid, share)?;
            tries += 1;
            if self.inverted_blocks() <= inverted_before || tries == FUN_SHEET_TRIES {
                break;
            }
            self.blocking = kept_blocking.clone();
            self.shapes = kept_shapes.clone();
            laid *= FUN_SHEET_THINNER;
        }
        let thinner = if laid < depth {
            format!(
                ", thinner than {} so that no block turns inside out",
                number_short(depth)
            )
        } else {
            String::new()
        };
        Ok(Outcome {
            script: None,
            message: format!(
                "a {}-fun sheet along {}: {} face{}{}, {} thick{}{} — \
                 {} nodes, {} edges, {} faces, {} blocks",
                if through.is_empty() { 1 } else { 2 },
                named(surfaces),
                patch.len(),
                if patch.len() == 1 { "" } else { "s" },
                match through.len() {
                    0 => String::new(),
                    1 => " and 1 through the blocks".to_string(),
                    n => format!(" and {n} through the blocks"),
                },
                number_short(laid),
                if worst > 1e-6 * laid {
                    format!(" (to within {})", number_short(worst))
                } else {
                    String::new()
                },
                thinner,
                self.blocking.nb_nodes(),
                self.blocking.nb_edges(),
                self.blocking.nb_faces(),
                self.blocking.nb_blocks(),
            ),
            view_changed: true,
        })
    }

    /// One laying of a fun sheet along `whole`, `depth` deep — the faces in
    /// `inside` no deeper than their own blocks — and each node drawn in
    /// from a surface put `depth` from every surface it lay along. Returns
    /// how far off that the furthest one stayed.
    fn lay_parallel(
        &mut self,
        whole: &[(CellId, CellId)],
        inside: &[CellId],
        along: &BTreeMap<CellId, Vec<i32>>,
        depth: f64,
        share: f64,
    ) -> Result<f64, SessionError> {
        // Nothing of the old curved shapes is read: every cell with a corner
        // drawn in is made parallel below or goes back to its default, and
        // the rest — the copies along the wall — is the wall's. Reading
        // them is most of what a pillowing costs, curved.
        let pulled = self
            .blocking
            .pillow_at_capped(whole, depth, inside, share)?;
        self.settle_pulled(&pulled)?;

        // Parallel: each node drawn in, `depth` from every surface it lay
        // along, on whatever it slides on.
        let mut worst = 0.0_f64;
        {
            let geometry = self.geometry.as_deref().expect("checked by the caller");
            let model = Model::new(geometry, &self.composites);
            let mut moved: Vec<(CellId, [f64; 3])> = Vec::new();
            for p in &pulled {
                let Some(from) = along.get(&p.node) else {
                    continue;
                };
                let Some(x) = self.blocking.position(p.node) else {
                    continue;
                };
                let on = self.blocking.node_class(p.node).map(|o| (o.dim, o.tag));
                let inward = [0, 1, 2].map(|k| p.to[k] - p.from[k]);
                let (at, err) =
                    fun::offset(x, depth, from, on, inward, |d, t, q| model.project(d, t, q));
                worst = worst.max(err);
                moved.push((p.node, at));
            }
            for (node, at) in moved {
                self.blocking.set_position(node, at)?;
            }
        }
        self.settle_classification();
        self.parallel_shapes(along, depth);
        Ok(worst)
    }

    /// How many blocks are turned inside out: a corner with a scaled
    /// Jacobian below zero. Patches are not blocks.
    fn inverted_blocks(&self) -> usize {
        let patches: BTreeSet<CellId> = self.blocking.patches().into_iter().collect();
        self.blocking
            .blocks()
            .into_iter()
            .filter(|b| !patches.contains(b))
            .filter_map(|b| self.blocking.hex_corners(b))
            .filter(|corners| {
                let at = corners.map(|n| self.blocking.position(n).unwrap_or([0.0; 3]));
                gecko_core::quality::hex_quality(&at) < 0.0
            })
            .count()
    }

    /// See [`Command::CollapseChord`].
    ///
    /// Each pair of nodes made one goes where the model lets it: on
    /// nothing, halfway; one of them on something, onto that; both, onto
    /// what the two share — the curve between two surfaces, the corner at
    /// the end of two curves — and with nothing shared the collapse is
    /// refused. A frozen node stays where it is, and two frozen in
    /// different places refuse it too.
    fn collapse_chord(&mut self, a: CellId, b: CellId) -> Result<Outcome, SessionError> {
        let face = self
            .blocking
            .face_names()
            .into_iter()
            .find(|f| {
                self.blocking.face_cells(*f).is_some_and(|(nodes, _)| {
                    let (i, j) = (
                        nodes.iter().position(|n| *n == a),
                        nodes.iter().position(|n| *n == b),
                    );
                    matches!((i, j), (Some(i), Some(j)) if (i + 4 - j) % 4 == 2)
                })
            })
            .ok_or_else(|| {
                SessionError::Unplaceable(format!(
                    "nodes {} and {} are not opposite corners of any face",
                    a.get().unwrap_or(u32::MAX),
                    b.get().unwrap_or(u32::MAX)
                ))
            })?;
        let model = self
            .geometry
            .as_deref()
            .map(|g| Model::new(g, &self.composites));
        let merge = |p: gecko_core::Corner, q: gecko_core::Corner| -> Option<gecko_core::Corner> {
            let middle = [0, 1, 2].map(|k| 0.5 * (p.0[k] + q.0[k]));
            let frozen = p.2 || q.2;
            let held = match (p.2, q.2) {
                (true, true) if (0..3).any(|k| (p.0[k] - q.0[k]).abs() > 1e-12) => return None,
                (true, _) => Some(p.0),
                (_, true) => Some(q.0),
                _ => None,
            };
            let on = match (p.1, q.1) {
                (None, None) => None,
                (Some(o), None) | (None, Some(o)) => Some(o),
                (Some(x), Some(y)) if x == y => Some(x),
                (Some(x), Some(y)) => {
                    let (dim, tag) = model
                        .as_ref()?
                        .destination(&[(x.dim, x.tag), (y.dim, y.tag)], middle)?;
                    Some(On { dim, tag })
                }
            };
            let at = held.unwrap_or_else(|| {
                on.and_then(|o| model.as_ref()?.project(o.dim, o.tag, middle))
                    .unwrap_or(middle)
            });
            Some((at, on, frozen))
        };
        let done = self.blocking.collapse_chord(face, a, b, merge)?;
        self.settle_classification();
        self.shapes.retain_live(&self.blocking);
        Ok(Outcome {
            script: None,
            message: format!(
                "collapsed the chord through face {}: {} block{} gone, {} pair{} of nodes made one — \
                 {} nodes, {} edges, {} faces, {} blocks",
                face.get().unwrap_or(u32::MAX),
                done.blocks.len(),
                if done.blocks.len() == 1 { "" } else { "s" },
                done.merged.len(),
                if done.merged.len() == 1 { "" } else { "s" },
                self.blocking.nb_nodes(),
                self.blocking.nb_edges(),
                self.blocking.nb_faces(),
                self.blocking.nb_blocks(),
            ),
            view_changed: true,
        })
    }

    /// See [`Command::FunSheet`], with curves: a pair of 3-fun sheets.
    ///
    /// The faces between them start, at every edge on the curves, from the
    /// face between blocks nearest the bisector of the two faces of the
    /// outer boundary along it, and go on through the blocks as straight as
    /// they can until both sheets can end. One sheet is laid on one side of
    /// them, and the other on the far side of that one: the two share
    /// those faces, block for block. At the curves each one's nodes slide
    /// onto the faces of the outer boundary on its own side.
    fn fun_pair(&mut self, curves: &[i32], share: f64) -> Result<Outcome, SessionError> {
        if self.geometry.is_none() {
            return Err(SessionError::NoGeometry);
        }
        let named = |tags: &[i32]| {
            tags.iter()
                .map(|t| format!("C{t}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let along: Vec<CellId> = self
            .blocking
            .edges_in_full()
            .filter(|(_, _, _, on)| on.is_some_and(|o| o.dim == 1 && curves.contains(&o.tag)))
            .map(|(e, _, _, _)| e)
            .collect();
        if along.is_empty() {
            return Err(SessionError::Unplaceable(format!(
                "no edge of the blocking is on {}",
                named(curves)
            )));
        }
        let mut start: Vec<(CellId, Option<CellId>)> = Vec::new();
        for e in &along {
            match self.blocking.bisecting_face(*e)? {
                Some(f) => {
                    // Each sheet ends at the curve on the face of the outer
                    // boundary on its own side, its nodes sliding on it: the
                    // block next to the face it starts from must have that
                    // face. Round a concave edge with three blocks, the face
                    // between them is flush with one side's: that sheet
                    // would have to leave its face.
                    for side in self.blocking.face_blocks(f).into_iter().flatten().flatten() {
                        if self.blocking.block_beyond(f, side, *e)?.is_some() {
                            return Err(SessionError::Unplaceable(format!(
                                "round edge {} on {}, no face between the blocks leaves \
                                 both sheets a face of the model to end on: the one \
                                 nearest the middle, {}, is flush with one side — cut \
                                 the blocks round the curve so that one splits the angle",
                                e.get().unwrap_or(u32::MAX),
                                named(curves),
                                f.get().unwrap_or(u32::MAX)
                            )));
                        }
                    }
                    if !start.iter().any(|(g, _)| *g == f) {
                        start.push((f, None));
                    }
                }
                None => {
                    return Err(SessionError::Unplaceable(format!(
                        "edge {} on {} has one block round it, holding the faces either \
                         side: split the blocks along the curve first",
                        e.get().unwrap_or(u32::MAX),
                        named(curves)
                    )))
                }
            }
        }
        let patch = self.blocking.pillow_sides(&start)?;
        let through = self.blocking.straight_on(&patch, &along, true)?;
        let mut faces: Vec<(CellId, Option<CellId>)> =
            patch.iter().map(|(f, _)| (*f, None)).collect();
        faces.extend(through.iter().map(|(f, _)| (*f, None)));
        // The sides again, over the whole: the faces gone on through were
        // each found from one side or the other.
        let first = patch[0];
        faces[0].1 = Some(first.1);
        let whole = self.blocking.pillow_sides(&faces)?;
        let depth = self.blocking.pillow_depth(&patch, share)?;

        // Where each face is, and the block on its far side: the second
        // sheet is laid along the face the first leaves there, from that
        // block.
        let mut far: Vec<([[f64; 3]; 4], CellId)> = Vec::new();
        for (face, block) in &whole {
            let Some(([a, b], (nodes, _))) = self
                .blocking
                .face_blocks(*face)
                .zip(self.blocking.face_cells(*face))
            else {
                continue;
            };
            let other = if a == Some(*block) { b } else { a };
            let Some(other) = other else { continue };
            let at = nodes.map(|n| self.blocking.position(n).unwrap_or([f64::NAN; 3]));
            far.push((at, other));
        }

        // As for a 2-fun sheet: the faces gone on through, no deeper than
        // their own blocks.
        let inside: Vec<CellId> = through.iter().map(|(f, _)| *f).collect();
        let pulled = self
            .blocking
            .pillow_at_capped(&whole, depth, &inside, share)?;
        self.settle_pulled(&pulled)?;

        let same = |p: [f64; 3], q: [f64; 3]| {
            (0..3).all(|k| (p[k] - q[k]).abs() <= 1e-12 * (1.0 + p[k].abs()))
        };
        let mut second: Vec<(CellId, CellId)> = Vec::new();
        for side in self.blocking.block_faces() {
            let at = side
                .nodes
                .map(|n| self.blocking.position(n).unwrap_or([f64::NAN; 3]));
            let found = far.iter().any(|(was, block)| {
                *block == side.block && at.iter().all(|p| was.iter().any(|q| same(*p, *q)))
            });
            if found && !second.contains(&(side.face, side.block)) {
                second.push((side.face, side.block));
            }
        }
        if second.len() != whole.len() {
            return Err(SessionError::Unplaceable(format!(
                "the second sheet found {} faces of the {} it was to go along",
                second.len(),
                whole.len()
            )));
        }
        // The second sheet lies wholly inside, along the first: every face
        // of it no deeper than its own block.
        let all: Vec<CellId> = second.iter().map(|(f, _)| *f).collect();
        let pulled = self
            .blocking
            .pillow_at_capped(&second, depth, &all, share)?;
        self.settle_pulled(&pulled)?;
        self.settle_classification();
        Ok(Outcome {
            script: None,
            message: format!(
                "a pair of 3-fun sheets round {}: {} face{} between them{}, {} thick — \
                 {} nodes, {} edges, {} faces, {} blocks",
                named(curves),
                whole.len(),
                if whole.len() == 1 { "" } else { "s" },
                match through.len() {
                    0 => String::new(),
                    n => format!(", {n} of them on through the blocks"),
                },
                number_short(depth),
                self.blocking.nb_nodes(),
                self.blocking.nb_edges(),
                self.blocking.nb_faces(),
                self.blocking.nb_blocks(),
            ),
            view_changed: true,
        })
    }

    /// Curved, a fun sheet's inner side parallel to the surfaces it runs
    /// along, not only at its corners: every edge of it made the offset of
    /// those surfaces by `depth`, fitted through points of it pulled there,
    /// and every face of it the Coons patch of its edges. Near enough for
    /// the structure, and quick: fitting the faces too costs ten times as
    /// much and gains a few hundredths of the depth, which a smoothing
    /// takes up. `along` is, for each node drawn in, the surfaces it
    /// lay along. What joins the wall to the inner side — the edges across
    /// the layer, the faces between its blocks, every block with a corner
    /// drawn in — goes back to its default, built on what it joins: the
    /// shapes it inherited were from where the inner side used to be.
    fn parallel_shapes(&mut self, along: &BTreeMap<CellId, Vec<i32>>, depth: f64) {
        if self.degree <= 1 || self.geometry.is_none() {
            return;
        }
        // The surfaces every one of these nodes lay along.
        let common = |cells: &[CellId]| -> Vec<i32> {
            let mut out: Option<Vec<i32>> = None;
            for c in cells {
                let Some(tags) = along.get(c) else {
                    return Vec::new();
                };
                out = Some(match out {
                    None => tags.clone(),
                    Some(o) => o.into_iter().filter(|t| tags.contains(t)).collect(),
                });
            }
            out.unwrap_or_default()
        };
        let inside = |cells: &[CellId]| cells.iter().filter(|c| along.contains_key(c)).count();

        // --- what joins the wall to the inner side: its default ---------
        let edges: Vec<(CellId, [CellId; 2], Option<On>)> = self
            .blocking
            .edges_in_full()
            .map(|(e, ends, _, on)| (e, ends, on))
            .collect();
        // And the inner side's own edges, made below from their defaults:
        // cleared here, so that the one pass over the curves that follows
        // gives the defaults, and no second one is needed.
        for (e, ends, on) in &edges {
            if on.is_none_or(|o| o.dim == gecko_geom::SURFACE) && inside(ends) > 0 {
                self.shapes.edges.remove(e);
                self.shapes.edges_on.remove(e);
            }
        }
        for face in self.blocking.face_names() {
            let Some((corners, _)) = self.blocking.face_cells(face) else {
                continue;
            };
            let n = inside(&corners);
            if self.blocking.face_class(face).is_none() && n > 0 && n < 4 {
                self.shapes.faces.remove(&face);
            }
        }
        for hex in self.blocking.hexes() {
            if inside(&hex.corners) > 0 {
                self.shapes.blocks.remove(&hex.block);
            }
        }

        let geometry = self.geometry.clone().expect("checked above");
        let composites = self.composites.clone();
        let model = Model::new(&geometry, &composites);
        let project = |d: u8, t: i32, q: [f64; 3]| model.project(d, t, q);

        // --- the inner edges, onto the offset ----------------------------
        // Each from its own default: no other edge's curve is needed.
        let degree = self.degree as usize;
        let mut targets: Vec<(CellId, inherit::Made, gecko_geom::nurbs::Spline)> = Vec::new();
        for (e, ends, on) in &edges {
            if on.is_some_and(|o| o.dim != gecko_geom::SURFACE) {
                continue;
            }
            let from = common(ends);
            if from.is_empty() {
                continue;
            }
            let (Some(p), Some(q)) = (
                self.blocking.position(ends[0]),
                self.blocking.position(ends[1]),
            ) else {
                continue;
            };
            let c = &curved::default_edge_curve(Some(&model), *on, p, q, degree);
            let slide = on.map(|o| (o.dim, o.tag));
            // Fitted on knots of its own, four even spans, at chord-length
            // parameters: the sheet's knots have spans too short to hold a
            // sample, and the old curve's parameters run unevenly along the
            // offset, being the old block's. The sheet takes the new knots
            // on, exactly, as it does any difference's.
            const SPANS: usize = 4;
            let mut knots = vec![0.0; c.degree() + 1];
            knots.extend((1..SPANS).map(|k| k as f64 / SPANS as f64));
            knots.extend(vec![1.0; c.degree() + 1]);
            let n = 2 * (c.degree() + 1) * SPANS;
            let points: Vec<[f64; 3]> = (0..=n)
                .map(|i| {
                    let x = c.eval(i as f64 / n as f64);
                    if i == 0 || i == n {
                        x
                    } else {
                        fun::offset(x, depth, &from, slide, [0.0; 3], project).0
                    }
                })
                .collect();
            let params = curved::chord_lengths(&points);
            let r = gecko_geom::nurbs::Curve::fit(c.degree(), knots, &params, &points, None);
            if let Ok(fitted) = r {
                targets.push((
                    *e,
                    inherit::Made::Exact(fitted.homogeneous()),
                    c.homogeneous(),
                ));
            }
        }
        for (e, made, default) in targets {
            self.keep_difference(CellKind::Edge, e, &made, &default);
        }
    }

    /// Lay the layer along a pillow surface whose sides are known.
    fn pillow_patch(&mut self, patch: &[(CellId, CellId)]) -> Result<(), SessionError> {
        // Kept to try the blocks behind instead, should this one be
        // refused: the attempt below changes the structure.
        let untouched = self.blocking.snapshot()?;
        let before = self.before();
        let mark = self.blocking.corner_mark();
        let mut pulled = self.blocking.pillow_traced(patch)?;
        let places = self.curve_pulled(&before, patch, &mut pulled, mark)?;
        // The layer leaves a copy of each node where it was, and that copy
        // keeps what the node was pinned to. The one that went in may only
        // slide on what its neighbours are on — a neighbour never loses its
        // classification to a pillowing — and when it cannot, nothing is
        // done.
        if let Err(SessionError::PillowStuck { node, why, .. }) = self.settle_pulled(&pulled) {
            let offer = self.offer_behind(untouched, patch);
            return Err(SessionError::PillowStuck { node, why, offer });
        }
        // What the new cells are on is settled first: a cell's shape is
        // the geometry's or what it inherited, and which depends on that.
        self.settle_classification();
        self.inherit_shapes(&before, &places);
        Ok(())
    }

    /// Curved, where the nodes a pillowing pulled in go: into each block
    /// behind the pillow surface, a share [`gecko_core::PILLOW_SHARE`] of its
    /// parameters in from every pillowed face of it the node is on — so
    /// that the layer's inner side is an iso-surface of the blocks it was
    /// taken from, and each of them keeps exactly the part of itself it
    /// still spans. The copies left where the nodes were take their places.
    fn curve_pulled(
        &mut self,
        before: &inherit::Before,
        patch: &[(CellId, CellId)],
        pulled: &mut [gecko_core::Pulled],
        mark: u32,
    ) -> Result<inherit::Places, SessionError> {
        let mut places = before.places();
        if before.is_empty() {
            return Ok(places);
        }
        let fresh: Vec<(CellId, [f64; 3])> = self
            .blocking
            .nodes_since(mark)
            .into_iter()
            .filter_map(|n| self.blocking.position(n).map(|p| (n, p)))
            .collect();
        for p in pulled.iter_mut() {
            let mut inside: BTreeMap<CellId, [f64; 3]> = BTreeMap::new();
            for (face, block) in patch {
                let (Some(fc), Some(bc)) =
                    (before.corners((2, *face)), before.corners((3, *block)))
                else {
                    continue;
                };
                if !fc.contains(&p.node) {
                    continue;
                }
                let Some(k) = bc.iter().position(|c| *c == p.node) else {
                    continue;
                };
                let params: Vec<[f64; 3]> = fc
                    .iter()
                    .filter_map(|c| bc.iter().position(|x| x == c).map(|i| inherit::BLOCK[i]))
                    .collect();
                if params.len() != 4 {
                    continue;
                }
                // The direction the face holds still, and in from it.
                let Some(a) = (0..3).find(|d| params.iter().all(|q| q[*d] == params[0][*d])) else {
                    continue;
                };
                let here = inside.entry(*block).or_insert(inherit::BLOCK[k]);
                here[a] += if params[0][a] == 0.0 {
                    gecko_core::PILLOW_SHARE
                } else {
                    -gecko_core::PILLOW_SHARE
                };
            }
            let Some((&first, &param)) = inside.iter().next() else {
                continue;
            };
            let copy = fresh.iter().find(|(_, x)| {
                (0..3).all(|k| (x[k] - p.from[k]).abs() <= 1e-12 * (1.0 + p.from[k].abs()))
            });
            let Some(&(copy, _)) = copy else { continue };
            places.moved_to_copy(p.node, copy);
            for (block, param) in &inside {
                places.inside(p.node, (3, *block), *param);
            }
            if let Some(x) = before.eval((3, first), param) {
                p.to = x;
                self.blocking.set_position(p.node, x)?;
            }
        }
        Ok(places)
    }

    /// The blocks behind a refused pillow surface, as a pillow surface of
    /// their own, if that one would pass.
    fn offer_behind(&self, mut trial: Blocking, patch: &[(CellId, CellId)]) -> Vec<PickedFace> {
        let Some(geometry) = self.geometry.as_deref() else {
            return Vec::new();
        };
        let Ok(bigger) = trial.enlarged_pillow_surface(patch) else {
            return Vec::new();
        };
        if bigger.len() == patch.len() {
            return Vec::new();
        }
        let Ok(pulled) = trial.pillow_traced(&bigger) else {
            return Vec::new();
        };
        let model = Model::new(geometry, &self.composites);
        if pulled.iter().any(|p| place_pulled(&model, p).is_err()) {
            return Vec::new();
        }
        let n = |id: CellId| id.get().unwrap_or(u32::MAX);
        bigger
            .into_iter()
            .map(|(face, block)| PickedFace {
                face: n(face),
                block: n(block),
            })
            .collect()
    }

    /// Put a node where its classification says it is.
    ///
    /// A no-op for an unclassified node, and for one already on its
    /// entity. The projection is here rather than in the block structure
    /// because this is the only place that holds both the cells and the
    /// triangles.
    fn pull_onto_class(&mut self, node: CellId) -> Result<(), SessionError> {
        let Some(on) = self.blocking.node_class(node) else {
            return Ok(());
        };
        let Some(geometry) = self.geometry.as_deref() else {
            return Ok(());
        };
        let model = Model::new(geometry, &self.composites);
        let Some(at) = self.blocking.position(node) else {
            return Ok(());
        };
        if let Some(onto) = model.project(on.dim, on.tag, at) {
            self.blocking.set_position(node, onto)?;
        }
        Ok(())
    }

    /// Move a node, under whatever constraint it is under.
    ///
    /// Classified, it **slides on its own entity**: the asked-for point is
    /// projected first, so a node on a curve stays on that curve however
    /// the pointer wanders. It does not come off by being dragged away —
    /// coming off is [`Command::ClassifyNode`] with nothing, which is a
    /// thing you say rather than a thing that happens to you.
    ///
    /// Unclassified, it goes where it was asked and then looks around: an
    /// entity within reach takes it. That is the other half of the C++'s
    /// pair, `snap_node`, and it is what makes dragging a corner onto the
    /// model the way to classify it.
    fn move_node(
        &mut self,
        node: CellId,
        to: [f64; 3],
        snap: f64,
    ) -> Result<[f64; 3], SessionError> {
        if let Some(on) = self.blocking.node_class(node) {
            let onto = self
                .geometry
                .as_deref()
                .and_then(|g| Model::new(g, &self.composites).project(on.dim, on.tag, to))
                .unwrap_or(to);
            self.blocking.set_position(node, onto)?;
            return Ok(onto);
        }

        self.blocking.set_position(node, to)?;
        let Some(geometry) = self.geometry.as_deref() else {
            return Ok(to);
        };
        let model = Model::new(geometry, &self.composites);
        let reach = [snap.max(0.0) * model.span(); 3];
        if let Some((dim, tag)) = model.nearest(to, reach) {
            self.blocking.set_node_class(node, Some(On { dim, tag }))?;
            self.pull_onto_class(node)?;
        }
        Ok(to)
    }

    /// Put every edge on what its two ends agree about, then every face on
    /// what its four edges agree about.
    ///
    /// In that order, because each level consumes the one below it. Cheap
    /// enough to run after anything that touches the model: a couple of
    /// table lookups and an intersection per cell, and no geometry is
    /// measured. A boundary cell that is on nothing leaves the cell above
    /// it on nothing — there is nothing to infer from.
    /// Settle every edge's and then every face's classification.
    ///
    /// The boundary says which entities a cell **could** be on, never
    /// which one it is: the rim of a disc is on the disc and on the tube
    /// it bounds, so an edge with both ends on that rim could be the rim,
    /// a chord across the disc, or a line up the tube. Two things settle
    /// it, in this order:
    ///
    /// 1. **What the cell already claims**, if the boundary still allows
    ///    it. A cut hands the pieces what was cut, and that is the only
    ///    thing that knows a new edge runs across the inside of a disc
    ///    rather than round its edge.
    /// 2. **Where the cell is**, among the candidates at the lowest
    ///    dimension the boundary leaves open. That is what puts the end
    ///    face of a box on the disc rather than on the tube, both of
    ///    which its four edges bound.
    fn settle_classification(&mut self) {
        let Session {
            blocking,
            geometry,
            composites,
            ..
        } = self;
        let Some(geometry) = geometry.as_deref() else {
            return;
        };
        let model = Model::new(geometry, composites);
        blocking.reclassify(|cell| {
            let pairs: Vec<(u8, i32)> = cell.boundary.iter().map(|on| (on.dim, on.tag)).collect();
            // One intersection, read two ways, and the difference is the
            // whole rule about composites. It has to be the **model's**:
            // the bare geometry cannot so much as look up a side, so a
            // cell with one on its boundary would come back with no
            // candidates at all rather than with the surface it is on.
            //
            // What a cell may **keep** includes sides, so one deliberately
            // put on a side stays there. What it may be **given** does
            // not: the diagonal of a face has the same two ends as the
            // side beside it, and nothing should hand it one.
            //
            // Except a composite the boundary is itself **on**: ends on
            // the patch of two surfaces are not ends that merely touch it,
            // and when nothing but the patch holds them both — a pillow
            // opening onto a face put on it leaves exactly that — the cell
            // between them is on it. The same rule as `destination`.
            //
            // And a face is on a surface only when it is **over** it: a
            // face cut from one that was, or across a hole the surface
            // has, keeps every boundary that allows the surface and lies
            // where the surface is not (see [`over_surface`]).
            //
            // Measured from the corners' middle, and failing that from
            // where the face will lie (see [`on_the_geometry`]): a face
            // across a bend of a flat surface is over it by the second
            // only, and one on a cylinder by the first — its projected
            // middle is on the surface within the faceting, and that gap
            // points nowhere in particular. Over a hole both fail.
            let rough = model.faceted();
            let lies = std::cell::OnceCell::new();
            let over = |e: &(u8, i32)| {
                e.0 != 2
                    || cell.normal.is_none_or(|n| {
                        over_surface(&rough, e.1, cell.middle, n)
                            || cell.sides.as_ref().is_some_and(|sides| {
                                let middle = *lies
                                    .get_or_init(|| on_the_geometry(&rough, cell.middle, sides));
                                over_surface(&rough, e.1, middle, n)
                            })
                    })
            };
            let allowed: Vec<(u8, i32)> = model.shared(&pairs).into_iter().filter(over).collect();
            let shared: Vec<(u8, i32)> = allowed
                .iter()
                .copied()
                .filter(|e| {
                    (!gecko_geom::Composites::is_composite(e.1)
                        || composites.is_merged(e.1)
                        || pairs.contains(e))
                        && composites.stand_in(e.0, e.1).is_none()
                })
                .collect();
            let open = |on: On| on.dim >= cell.at_least && allowed.contains(&(on.dim, on.tag));
            if let Some(on) = cell.already.filter(|on| open(*on)) {
                return Some(on);
            }
            let lowest = shared.iter().map(|e| e.0).find(|d| *d >= cell.at_least)?;
            // Ranked on the faceting: which of a few entities the cell is
            // nearest is a question its triangles answer — for an exact
            // geometry, within a deflection of the shapes and for a
            // thousandth of the cost of projecting onto them, which this
            // does for every cell after every command. Each measured once.
            //
            // A lone candidate is not measured at all: most cells have one,
            // and measuring it for nothing, for every cell after every
            // command, is most of what a faceted session spends.
            let candidates: Vec<(u8, i32)> =
                shared.iter().copied().filter(|e| e.0 == lowest).collect();
            if let [(dim, tag)] = candidates[..] {
                return Some(On { dim, tag });
            }
            candidates
                .into_iter()
                .map(|e| (rough.distance(e.0, e.1, cell.middle).unwrap_or(f64::MAX), e))
                .min_by(|a, b| a.0.partial_cmp(&b.0).expect("a finite distance"))
                .map(|(_, (dim, tag))| On { dim, tag })
        });
    }

    /// Settle the rebasing origin against the model as it now stands.
    ///
    /// Done when the model changes, never when someone looks at it. An origin
    /// adopted on read would make `view_buffer` depend on how many times it
    /// had been called — and the two façades, which ask at different moments,
    /// would quietly stop agreeing.
    fn settle_origin(&mut self) {
        // Blocks and geometry together. They share one origin because they
        // share one scene, and an origin settled on the blocks alone would
        // put a geometry a kilometer away past the end of f32's precision.
        //
        // The blocking is walked every time — it is what just changed. The
        // geometry is walked **once per geometry**: its triangles do not
        // move, so the box round them cannot change, and a model of ten
        // thousand points was being walked after every edit to find a
        // number that was already known. The Arc's address says which
        // geometry the box was worked out for, so an undo that puts an
        // older one back is noticed without anything having to say so.
        let mut box_of = view::bounds(self.blocking.nodes().map(|(_, p)| p));
        if let Some(geometry) = &self.geometry {
            let which = Arc::as_ptr(geometry) as usize;
            if self.geometry_box.map(|(at, _, _)| at) != Some(which) {
                self.geometry_box =
                    view::bounds(geometry.nodes().iter().copied()).map(|(lo, hi)| (which, lo, hi));
            }
            if let Some((_, lo, hi)) = self.geometry_box {
                box_of = Some(match box_of {
                    Some((a, b)) => (
                        [0, 1, 2].map(|k| a[k].min(lo[k])),
                        [0, 1, 2].map(|k| b[k].max(hi[k])),
                    ),
                    None => (lo, hi),
                });
            }
        }
        self.origin = Some(match box_of {
            Some((lo, hi)) => view::center_of(lo, hi, self.origin),
            None => self.origin.unwrap_or([0.0; 3]),
        });
    }

    /// Transport-agnostic entry point: a JSON command in, a JSON outcome out.
    /// Both façades bottom out here, so neither can grow behavior of its own.
    pub fn apply_json(&mut self, json: &str) -> String {
        let result = serde_json::from_str::<Command>(json)
            .map_err(|e| SessionError::BadCommand(e.to_string()))
            .and_then(|c| self.apply(c));
        match result {
            Ok(outcome) => serde_json::json!({ "ok": true, "outcome": outcome }).to_string(),
            Err(e) => {
                let mut reply = serde_json::json!({ "ok": false, "error": e.to_string() });
                if let SessionError::PillowStuck { offer, .. } = &e {
                    if !offer.is_empty() {
                        reply["offer"] = serde_json::json!(offer);
                    }
                }
                reply.to_string()
            }
        }
    }

    pub fn view_buffer(&self) -> Vec<u8> {
        ViewBuffer::of(&self.blocking, self.origin).to_bytes()
    }

    /// The nodes alone, for a command that moved one and made nothing.
    ///
    /// See [`NodeBuffer`]: a tenth of the bytes and a twentieth of the time,
    /// at the price of being wrong about anything but nodes — so a caller
    /// asks for this only after a move, and for the whole view otherwise.
    pub fn nodes_buffer(&self) -> Vec<u8> {
        NodeBuffer::of(&self.blocking, self.origin).bytes()
    }

    /// The geometry, in the same shape both transports deliver it.
    ///
    /// Rebased on the origin the view buffer last settled on, so the two land
    /// on top of each other in the scene.
    pub fn geometry_buffer(&self) -> Vec<u8> {
        let center = self.origin.unwrap_or([0.0; 3]);
        match &self.geometry {
            Some(geometry) => GeometryBuffer::of(geometry, &self.composites, center).to_bytes(),
            None => GeometryBuffer::empty(center),
        }
    }

    /// Every node, by stable name and position — what a script needs in order
    /// to have something to move.
    pub fn nodes_json(&self) -> String {
        let nodes: Vec<_> = self
            .blocking
            .nodes_in_full()
            .map(|(id, pos, on, frozen)| {
                serde_json::json!({
                    "id": id.get(),
                    "pos": pos,
                    "on": on.map(spot_json),
                    "frozen": frozen,
                })
            })
            .collect();
        serde_json::Value::Array(nodes).to_string()
    }

    /// Every edge, by stable name, with the names of its two ends and what
    /// it is classified on.
    pub fn edges_json(&self) -> String {
        let edges: Vec<_> = self
            .blocking
            .edges()
            .map(|(edge, a, b, on)| {
                serde_json::json!({
                    "id": edge.get(),
                    "nodes": [a.get(), b.get()],
                    "on": on.map(spot_json),
                })
            })
            .collect();
        serde_json::Value::Array(edges).to_string()
    }

    /// Every face, by stable name, with the block it bounds and its center —
    /// enough for a script to name one to [`Command::GlueFaces`] without
    /// having to see it.
    ///
    /// A face already glued is listed once per block, as the surface is.
    pub fn faces_json(&self) -> String {
        // Both of these are read once for the model rather than once per
        // entry. The list has six entries a block, so asking per entry is a
        // walk of the model squared — which is what it used to be, by a
        // field the block faces carried to avoid exactly that.
        let patches: HashSet<CellId> = self.blocking.patches().into_iter().collect();
        let at: HashMap<CellId, [f64; 3]> = self.blocking.nodes().collect();
        let faces: Vec<_> = self
            .blocking
            .block_faces()
            .iter()
            .map(|side| {
                let mut center = [0.0; 3];
                for node in side.nodes {
                    let p = at.get(&node).copied().unwrap_or([0.0; 3]);
                    for k in 0..3 {
                        center[k] += p[k] / 4.0;
                    }
                }
                serde_json::json!({
                    "id": side.face.get(),
                    "block": side.block.get(),
                    // Whether that "block" is one: a face of a patch is a
                    // face on its own, and what can be done with it is not
                    // the same. The caller should not have to work it out
                    // from the shape of the answer.
                    "patch": patches.contains(&side.block),
                    "center": center,
                    "on": side.on.map(spot_json),
                })
            })
            .collect();
        serde_json::Value::Array(faces).to_string()
    }

    /// The sheet through an edge: every edge of it, with the direction the
    /// cut parameter would run in.
    ///
    /// A question, not a change — the same door's read side, like
    /// [`nodes_json`][Self::nodes_json]. The viewer asks it to light up what
    /// a cut would touch.
    pub fn sheet_json(&self, edge: u32) -> String {
        match self.blocking.sheet_through(CellId::from_raw(edge)) {
            Ok(sheet) => {
                let edges: Vec<_> = sheet
                    .iter()
                    .map(|s| {
                        serde_json::json!({
                            "id": s.edge.get(),
                            "from": self.blocking.position(s.from).unwrap_or([0.0; 3]),
                            "to": self.blocking.position(s.to).unwrap_or([0.0; 3]),
                        })
                    })
                    .collect();
                // How many blocks it runs through, which is what a removal
                // would take away. The edges alone do not say that, and
                // taking out more than you meant to looks like a hole.
                let blocks = self.blocking.sheet_blocks(&sheet);
                // And how many segments it is divided into when meshed,
                // which is a property of the sheet rather than of any one
                // of its edges — so this is where it is answered.
                let segments = self
                    .blocking
                    .sheet_segments(CellId::from_raw(edge))
                    .unwrap_or(0);
                serde_json::json!({
                    "ok": true,
                    "edges": edges,
                    "blocks": blocks,
                    "segments": if segments == 0 { SEGMENTS } else { segments },
                })
                .to_string()
            }
            Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }).to_string(),
        }
    }

    /// What one layer of blocks is made of, and the layers beside it.
    ///
    /// A different question from [`sheet_json`][Self::sheet_json], which
    /// answers what a **cut** would touch. This one answers what is there,
    /// so a client can show the layer on its own, and which layers it could
    /// step to from it.
    ///
    /// `beside` has two entries, in no particular order, either of which
    /// may be null where that side of the layer is the model's surface.
    /// The one to step to is whichever is not where you came from.
    pub fn sheet_cells_json(&self, edge: u32) -> String {
        let edge = CellId::from_raw(edge);
        match self.blocking.sheet_cells(edge) {
            Ok(cells) => {
                let names =
                    |ids: &[CellId]| -> Vec<u32> { ids.iter().filter_map(|c| c.get()).collect() };
                // A layer whose caps cannot be read is still a layer worth
                // showing, so this is reported as "nowhere to step" rather
                // than as a failure to answer.
                let beside = self.blocking.sheets_beside(edge).unwrap_or([None, None]);
                serde_json::json!({
                    "ok": true,
                    "sheet": cells.sheet.get(),
                    "nodes": names(&cells.nodes),
                    "edges": names(&cells.edges),
                    "faces": names(&cells.faces),
                    "blocks": names(&cells.blocks),
                    "beside": beside.map(|c| c.and_then(|c| c.get())),
                })
                .to_string()
            }
            Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }).to_string(),
        }
    }

    /// The chord through a face, for the view to light up.
    ///
    /// The same shape as [`sheet_json`][Self::sheet_json], so the same
    /// drawing code shows both: a list of segments, and how many blocks are
    /// at stake. A question, not a change — nothing is removed or pillowed
    /// by asking.
    pub fn chord_json(&self, face: u32, block: u32) -> String {
        let (face, block) = (CellId::from_raw(face), CellId::from_raw(block));
        match self.blocking.chord_through(face, block) {
            Ok(chord) => {
                let edges: Vec<_> = self
                    .blocking
                    .chord_wire(&chord)
                    .iter()
                    .map(|(id, from, to)| {
                        serde_json::json!({
                            "id": id.get(),
                            "from": self.blocking.position(*from).unwrap_or([0.0; 3]),
                            "to": self.blocking.position(*to).unwrap_or([0.0; 3]),
                        })
                    })
                    .collect();
                serde_json::json!({
                    "ok": true,
                    "edges": edges,
                    "blocks": chord.len(),
                })
                .to_string()
            }
            Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }).to_string(),
        }
    }

    /// Every entity of the geometry, by dimension and tag.
    ///
    /// What a script needs in order to name one to
    /// [`Command::ClassifyNode`] — there being no other way to find out
    /// what a `.msh` called things.
    pub fn entities_json(&self) -> String {
        let Some(geometry) = &self.geometry else {
            return "[]".to_string();
        };
        // With what stands in for it, when a merge took it: a page picking
        // a piece of a merge means the merge, and has to light all of it.
        let composites = &self.composites;
        let of = |dim: u8, tags: Vec<i32>| {
            tags.into_iter()
                .map(move |tag| match composites.stand_in(dim, tag) {
                    Some((d, t)) => serde_json::json!({
                        "dim": dim, "tag": tag, "in": { "dim": d, "tag": t },
                    }),
                    None => serde_json::json!({ "dim": dim, "tag": tag }),
                })
        };
        let all: Vec<_> = of(
            gecko_geom::CORNER,
            geometry.corners().iter().map(|c| c.tag).collect(),
        )
        .chain(of(
            gecko_geom::CURVE,
            geometry.curves().iter().map(|c| c.tag).collect(),
        ))
        .chain(of(
            gecko_geom::SURFACE,
            geometry.surfaces().iter().map(|s| s.tag).collect(),
        ))
        // And every composite, merged or not, with what it is made of: a
        // tag below zero is otherwise a number nobody can read.
        .chain((0..self.composites.len()).filter_map(|k| {
            let tag = -(k as i32 + 1);
            let (dim, members) = self.composites.members(tag)?;
            Some(serde_json::json!({
                "dim": dim,
                "tag": tag,
                "members": members,
                "merged": self.composites.is_merged(tag),
                "name": name_in(On { dim, tag }, &self.composites),
            }))
        }))
        .collect();
        serde_json::Value::Array(all).to_string()
    }

    /// Every block, by stable name and center — enough for a script to name
    /// one to [`Command::RemoveBlock`] without having to see it.
    pub fn blocks_json(&self) -> String {
        let sides = self.blocking.block_faces();
        let mut names: Vec<CellId> = sides.iter().map(|s| s.block).collect();
        names.dedup();
        let blocks: Vec<_> = names
            .iter()
            .map(|block| {
                let mut center = [0.0; 3];
                let mut corners = 0.0_f64;
                for side in sides.iter().filter(|s| s.block == *block) {
                    for node in side.nodes {
                        let p = self.blocking.position(node).unwrap_or([0.0; 3]);
                        for k in 0..3 {
                            center[k] += p[k];
                        }
                        corners += 1.0;
                    }
                }
                for axis in &mut center {
                    *axis /= corners.max(1.0);
                }
                serde_json::json!({ "id": block.get(), "center": center })
            })
            .collect();
        serde_json::Value::Array(blocks).to_string()
    }

    /// The patches: the blocks that are not blocks.
    ///
    /// A list rather than a flag per face, because the page asks once per
    /// redraw and a patch is named by its component. What it is for:
    /// knowing whether `Del` on a picked face takes the face or the block,
    /// without the page having to work it out from the shape of something
    /// else.
    pub fn patches_json(&self) -> String {
        let names: Vec<u32> = self
            .blocking
            .patches()
            .iter()
            .filter_map(|p| p.get())
            .collect();
        serde_json::to_string(&names).unwrap_or_else(|_| "[]".into())
    }

    /// The groups: what each is called, whether it is written into the
    /// mesh, and how many blocks are in it.
    pub fn groups_json(&self) -> String {
        let all: Vec<_> = self
            .groups
            .all()
            .iter()
            .map(|g| {
                // Each entity as the model has it now: a merge since may
                // have taken it into another.
                let mut entities: Vec<(u8, i32)> = g
                    .entities
                    .iter()
                    .map(|(d, t)| self.composites.image(*d, *t))
                    .collect();
                entities.sort();
                entities.dedup();
                serde_json::json!({
                    "name": g.name,
                    "bit": g.bit,
                    "written": g.written,
                    "blocks": self.in_group(g.bit),
                    "entities": entities
                        .iter()
                        .map(|(dim, tag)| serde_json::json!({ "dim": dim, "tag": tag }))
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        serde_json::Value::Array(all).to_string()
    }

    /// The degree every block is built at.
    pub fn degree(&self) -> u32 {
        self.degree
    }

    /// Every edge's curve at the blocking's degree, for drawing it: `null`
    /// at degree 1, where every edge is its chord. Per edge, its name,
    /// `samples` points along it from its first end to its second, and its
    /// NURBS — degree, knots, control points, weights.
    pub fn edge_curves_json(&self) -> String {
        if self.degree <= 1 {
            return "null".to_string();
        }
        let model = self
            .geometry
            .as_deref()
            .map(|g| Model::new(g, &self.composites));
        let curves = curved::edge_curves(
            &self.blocking,
            model.as_ref(),
            self.degree as usize,
            &self.shapes,
        );
        let samples = curved::SAMPLES;
        let edges: Vec<serde_json::Value> = curves
            .iter()
            .map(|(name, c)| {
                serde_json::json!({
                    "edge": name.get(),
                    "points": c.sample(samples),
                    "degree": c.degree(),
                    "knots": c.knots(),
                    "control": c.points(),
                    "weights": c.weights(),
                    "shaped": self.shapes.edges.contains_key(name),
                    // On nothing: its control points may be moved by hand.
                    "free": self.blocking.edge_class(*name).is_none(),
                })
            })
            .collect();
        serde_json::json!({ "degree": self.degree, "samples": samples, "edges": edges }).to_string()
    }

    /// The curved blocking at its degree: every edge's curve, every face's
    /// patch, every block's volume. Empty at degree 1.
    /// Every edge's curve, and nothing else of [`curved`](Self::curved):
    /// the faces and the blocks cost far more, and are not always wanted.
    fn curves_only(&self) -> BTreeMap<CellId, gecko_geom::nurbs::Curve> {
        let model = self
            .geometry
            .as_deref()
            .map(|g| Model::new(g, &self.composites));
        curved::edge_curves(
            &self.blocking,
            model.as_ref(),
            self.degree as usize,
            &self.shapes,
        )
    }

    /// The patches of the faces `wanted` says, without the blocks' volumes
    /// or any other face's patch.
    fn patches_only(&self, wanted: impl Fn(CellId) -> bool) -> BTreeMap<CellId, curved::Patch> {
        let model = self
            .geometry
            .as_deref()
            .map(|g| Model::new(g, &self.composites));
        let degree = self.degree as usize;
        let edges = curved::edge_curves(&self.blocking, model.as_ref(), degree, &self.shapes);
        curved::face_patches_of(
            &self.blocking,
            model.as_ref(),
            degree,
            &edges,
            &self.shapes,
            wanted,
        )
    }

    pub fn curved(
        &self,
    ) -> (
        BTreeMap<CellId, gecko_geom::nurbs::Curve>,
        BTreeMap<CellId, curved::Patch>,
        BTreeMap<CellId, gecko_geom::nurbs::Volume>,
    ) {
        let model = self
            .geometry
            .as_deref()
            .map(|g| Model::new(g, &self.composites));
        let degree = self.degree as usize;
        let edges = curved::edge_curves(&self.blocking, model.as_ref(), degree, &self.shapes);
        let patches =
            curved::face_patches(&self.blocking, model.as_ref(), degree, &edges, &self.shapes);
        let volumes = curved::block_volumes(&self.blocking, &patches, &self.shapes, degree);
        (edges, patches, volumes)
    }

    /// Every face's patch, for drawing it: `null` at degree 1. Per face,
    /// its name, its four corners in the order the patch runs from, and
    /// `samples` × `samples` points of it, row by row along its first
    /// direction.
    pub fn face_patches_json(&self) -> String {
        if self.degree <= 1 {
            return "null".to_string();
        }
        let (_, patches, _) = self.curved();
        let n = curved::FACE_SAMPLES;
        let faces: Vec<serde_json::Value> = patches
            .iter()
            .map(|(name, p)| {
                serde_json::json!({
                    "face": name.get(),
                    "corners": p.corners.map(|c| c.get()),
                    "points": p.surface.sample([n, n]).into_iter().flatten().collect::<Vec<_>>(),
                    "degree": p.surface.degree(),
                    "knots": p.surface.knots(),
                    "counts": [p.surface.points().len(), p.surface.points()[0].len()],
                    "control": p.surface.points().iter().flatten().collect::<Vec<_>>(),
                    "weights": p.surface.weights().iter().flatten().collect::<Vec<_>>(),
                    "shaped": self.shapes.faces.contains_key(name),
                    "free": self.blocking.face_class(*name).is_none(),
                })
            })
            .collect();
        serde_json::json!({ "degree": self.degree, "samples": n, "faces": faces }).to_string()
    }

    /// Every block's volume, for its control net: `null` at degree 1. Per
    /// block, its name, its eight corners — the volume runs `u` from the
    /// first to the second, `v` from the first to the fourth, `w` from the
    /// first to the fifth — and its control points, row-major, `w`'s index
    /// fastest.
    pub fn block_volumes_json(&self) -> String {
        if self.degree <= 1 {
            return "null".to_string();
        }
        let (_, _, volumes) = self.curved();
        let corners: BTreeMap<CellId, [CellId; 8]> = self
            .blocking
            .hexes()
            .into_iter()
            .map(|h| (h.block, h.corners))
            .collect();
        let blocks: Vec<serde_json::Value> = volumes
            .iter()
            .map(|(name, v)| {
                serde_json::json!({
                    "block": name.get(),
                    "corners": corners.get(name).map(|c| c.map(|n| n.get())),
                    "degree": v.degree(),
                    "knots": v.knots(),
                    "counts": v.counts(),
                    "control": v.points(),
                    "weights": v.weights(),
                    "shaped": self.shapes.blocks.contains_key(name),
                })
            })
            .collect();
        serde_json::json!({ "degree": self.degree, "blocks": blocks }).to_string()
    }

    /// How sound every curved block is: `null` at degree 1, where a block
    /// is its corners' trilinear volume and the mesh's quality says it all.
    pub fn curved_quality_json(&self) -> String {
        if self.degree <= 1 {
            return "null".to_string();
        }
        let (_, _, volumes) = self.curved();
        let blocks: Vec<(CellId, curved::Validity)> = volumes
            .iter()
            .map(|(b, v)| (*b, curved::validity(v)))
            .collect();
        let worst = blocks
            .iter()
            .min_by(|a, b| a.1.scaled.total_cmp(&b.1.scaled))
            .map(|(b, v)| serde_json::json!({ "block": b.get(), "scaled": v.scaled }));
        serde_json::json!({
            "degree": self.degree,
            "blocks": blocks.iter().map(|(b, v)| serde_json::json!({
                "block": b.get(),
                "jacobian": v.jacobian,
                "scaled": v.scaled,
                "net": v.net,
            })).collect::<Vec<_>>(),
            // Below nought by more than rounding: a block flat somewhere —
            // its corners on a smooth curve — is not one folded through.
            "inverted": blocks.iter().filter(|(_, v)| v.scaled < -1e-9).count(),
            "min_scaled": blocks.iter().map(|(_, v)| v.scaled).fold(f64::INFINITY, f64::min),
            "worst": worst,
        })
        .to_string()
    }

    /// The blocks as VTK Lagrange hexahedra of the blocking's degree, or
    /// nothing at degree 1. See [`curved::lagrange_vtk`].
    /// The fields the last `aero_block` was steered by, as VTK; nothing
    /// before one has run.
    pub fn fields_vtk(&self) -> Option<String> {
        self.fields.as_ref().map(|f| f.to_vtk())
    }

    pub fn curved_vtk(&self) -> Option<String> {
        if self.degree <= 1 {
            return None;
        }
        let (_, _, volumes) = self.curved();
        Some(curved::lagrange_vtk(&volumes, self.degree as usize))
    }

    pub fn stats_json(&self) -> String {
        // One census rather than eight counts: walking the map is what
        // this costs, and it is walked once per dimension here.
        let seen = self.blocking.census();
        serde_json::json!({
            "nodes": seen.nodes,
            "edges": seen.edges,
            "faces": seen.faces,
            "blocks": seen.blocks,
            "patches": seen.patches,
            "geometry": self.geometry_json(),
            "history": { "steps": self.steps, "back": self.past.len() },
            "degree": self.degree,
            "mesh": self.mesh_json(),
            "overlays": { "generation": self.overlay_generation, "count": self.overlays.len() },
            "classified": {
                "nodes": seen.classified_nodes,
                "edges": seen.classified_edges,
                "faces": seen.classified_faces,
                "frozen": seen.frozen,
            },
        })
        .to_string()
    }

    /// What there is of a mesh, and **which** mesh.
    ///
    /// `generation` counts builds and drops alike: a client holds the
    /// number it last drew and re-fetches when it differs, which is right
    /// for a mesh that has just been thrown away by an edit as well as for
    /// one just built.
    fn mesh_json(&self) -> serde_json::Value {
        match &self.mesh {
            Some(mesh) => {
                let mut json = serde_json::json!({
                    "generation": self.mesh_generation,
                    "nodes": mesh.points.len(),
                    "hexes": mesh.hexes.len(),
                    "quads": mesh.quads.len(),
                });
                // How far a stepwise smoothing of it has got.
                if let Some(running) = &self.smoothing_mesh {
                    let (round, rounds) = running.smoothing.rounds();
                    json["smoothing"] = serde_json::json!({
                        "round": round,
                        "rounds": rounds,
                        "through": running.smoothing.through(),
                    });
                }
                json
            }
            None => serde_json::json!({ "generation": self.mesh_generation }),
        }
    }

    /// The mesh's skin, in the bytes both transports deliver it in.
    ///
    /// Rebased on the same origin as everything else in the scene, which
    /// it has to be: they are drawn on top of each other.
    pub fn mesh_buffer(&self) -> Vec<u8> {
        let center = self.origin.unwrap_or([0.0; 3]);
        match &self.mesh {
            Some(mesh) => MeshBuffer::of_kept(
                mesh,
                center,
                self.section_keeps(mesh),
                self.section_keeps_quads(mesh),
            )
            .to_bytes(),
            None => MeshBuffer::empty(center),
        }
    }

    /// Look at the mesh through a section, `[nx, ny, nz, d]`: the cells
    /// whose middle is beyond the plane, on the side the normal points to,
    /// are left out of [`Session::mesh_buffer`] and the skin is what is
    /// left's. `None` shows it whole. A normal of no length is refused.
    pub fn set_section(&mut self, section: Option<[f64; 4]>) -> Result<(), String> {
        if let Some([a, b, c, d]) = section {
            let length = a * a + b * b + c * c;
            if length.is_nan() || length <= 0.0 || !d.is_finite() {
                return Err(format!("({a}, {b}, {c}) and {d} are not a plane"));
            }
        }
        self.section = section;
        Ok(())
    }

    /// The section the mesh is looked at through, if any.
    pub fn section(&self) -> Option<[f64; 4]> {
        self.section
    }

    /// Which hexahedra of `mesh` the section keeps, by their place.
    fn section_keeps<'a>(&self, mesh: &'a Mesh) -> impl Fn(usize) -> bool + 'a {
        let section = self.section;
        move |h| match section {
            None => true,
            Some([a, b, c, d]) => {
                let mut m = [0.0; 3];
                for n in mesh.hexes[h] {
                    let p = mesh.points[n as usize];
                    for k in 0..3 {
                        m[k] += p[k] / 8.0;
                    }
                }
                a * m[0] + b * m[1] + c * m[2] <= d
            }
        }
    }

    /// Which quadrangles of the faces that bound no block the section
    /// keeps, by their place: by their middle, as a hexahedron is.
    fn section_keeps_quads<'a>(&self, mesh: &'a Mesh) -> impl Fn(usize) -> bool + 'a {
        let section = self.section;
        move |q| match section {
            None => true,
            Some([a, b, c, d]) => {
                let m = mesh.cell_center(Cells::Quads, q);
                a * m[0] + b * m[1] + c * m[2] <= d
            }
        }
    }

    /// The kind of cell a mesh's quality is read of when nobody says: its
    /// hexahedra, or its quadrangles when it has nothing else — a surface
    /// blocking's mesh.
    fn default_cells(&self) -> Cells {
        match &self.mesh {
            Some(mesh) if mesh.hexes.is_empty() && !mesh.quads.is_empty() => Cells::Quads,
            _ => Cells::Hexes,
        }
    }

    /// [`Session::cells_buffer`] of either kind of cell: a quadrangle is
    /// sent as itself, a hexahedron as its six faces.
    pub fn cells_buffer_of(&self, cells: Cells, metric: Metric, from: f64, to: f64) -> Vec<u8> {
        let center = self.origin.unwrap_or([0.0; 3]);
        match &self.mesh {
            Some(mesh) => {
                MeshBuffer::cells_of(mesh, center, cells, metric, (from, to), MOST_CELLS_SHOWN)
                    .to_bytes()
            }
            None => MeshBuffer::empty(center),
        }
    }

    /// Every face of every hexahedron whose figure under `metric` is in
    /// `[from, to)`, the worst first and no more than [`MOST_CELLS_SHOWN`]
    /// of them, in the mesh buffer's encoding — the cells to look at,
    /// inside the mesh as well as on it. One bar of the histogram, or every
    /// cell past a threshold.
    pub fn cells_buffer(&self, metric: Metric, from: f64, to: f64) -> Vec<u8> {
        let center = self.origin.unwrap_or([0.0; 3]);
        match &self.mesh {
            Some(mesh) => {
                MeshBuffer::cells_in(mesh, center, metric, (from, to), MOST_CELLS_SHOWN).to_bytes()
            }
            None => MeshBuffer::empty(center),
        }
    }

    /// The score under `metric` of each quadrangle of the skin, in the
    /// order [`Session::mesh_buffer`] lists them, as little-endian f32:
    /// what the skin is colored by. Empty with no mesh.
    pub fn skin_scores(&self, metric: Metric) -> Vec<u8> {
        match &self.mesh {
            Some(mesh) => MeshBuffer::skin_scores_kept(
                mesh,
                metric,
                self.section_keeps(mesh),
                self.section_keeps_quads(mesh),
            )
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect(),
            None => Vec::new(),
        }
    }

    /// [`Session::quality_json`] for a metric given by name, the scaled
    /// Jacobian when the name is empty: what a script and the page ask
    /// with. A name that is no metric is answered with `{"error": …}`
    /// listing the ones there are, for the asker to raise.
    ///
    /// The name may be followed by a comma and the kind of cell —
    /// `skewness,quads` — the hexahedra unless the mesh has only
    /// quadrangles.
    pub fn quality_json_named(&self, name: &str) -> String {
        let (metric, cells) = match name.split_once(',') {
            Some((m, c)) => (m.trim(), Some(c.trim())),
            None => (name.trim(), None),
        };
        let cells = match cells.filter(|c| !c.is_empty()) {
            None => self.default_cells(),
            Some(c) => match Cells::parse(c) {
                Some(c) => c,
                None => {
                    return serde_json::json!({
                        "error": format!("no cells called {c:?}: there are hexes, quads")
                    })
                    .to_string()
                }
            },
        };
        if metric.is_empty() {
            return self.quality_json_of(cells, Metric::ScaledJacobian);
        }
        match Metric::parse(metric) {
            Some(m) => self.quality_json_of(cells, m),
            None => serde_json::json!({ "error": unknown_metric(metric) }).to_string(),
        }
    }

    /// How good the mesh is under one metric: its cells summed up, the
    /// worst of them, and the blocks the worst are in. `null` with no mesh.
    ///
    /// `inverted` counts the cells turned inside out whatever the metric:
    /// a cell can have a fine aspect ratio and be inside out, and that is
    /// the one thing nobody should have to go looking for.
    pub fn quality_json(&self, metric: Metric) -> String {
        self.quality_json_of(Cells::Hexes, metric)
    }

    /// [`Session::quality_json`] of either kind of cell. Of the
    /// quadrangles, `blocks` lists the faces of the blocking they came out
    /// of, under `face`, and the worst cell's `face` likewise.
    pub fn quality_json_of(&self, cells: Cells, metric: Metric) -> String {
        let Some(mesh) = &self.mesh else {
            return "null".to_string();
        };
        let values = mesh.measure(cells, metric);
        let jacobian = if metric == Metric::ScaledJacobian {
            values.clone()
        } else {
            mesh.measure(cells, Metric::ScaledJacobian)
        };
        let summary = gecko_core::summarize(metric, &values);
        // What each cell came out of: its block, or its face.
        let owner = |h: usize| match cells {
            Cells::Hexes => mesh.blocks[h],
            Cells::Quads => mesh.quad_faces[h],
        };
        // The worst cell of each block, and how many of its cells are
        // turned inside out.
        let mut by_block: HashMap<CellId, (f64, usize, usize)> = HashMap::new();
        for (h, v) in values.iter().enumerate() {
            let entry = by_block.entry(owner(h)).or_insert((*v, 0, 0));
            if metric.worse(*v, entry.0) {
                entry.0 = *v;
            }
            entry.1 += usize::from(jacobian[h] < 0.0);
            entry.2 += 1;
        }
        let mut blocks: Vec<(CellId, (f64, usize, usize))> = by_block.into_iter().collect();
        blocks.sort_by(|a, b| {
            let order = if metric.higher_is_better() {
                a.1 .0.total_cmp(&b.1 .0)
            } else {
                b.1 .0.total_cmp(&a.1 .0)
            };
            order.then(a.0.cmp(&b.0))
        });
        blocks.truncate(WORST_BLOCKS_LISTED);
        let owned = match cells {
            Cells::Hexes => "block",
            Cells::Quads => "face",
        };
        let worst = summary.worst.map(|h| {
            let mut w = serde_json::json!({
                "cell": h,
                "value": values[h],
                "center": mesh.cell_center(cells, h),
                // Corner to opposite corner: how far back to stand to see it.
                "size": mesh.cell_size(cells, h),
            });
            w[owned] = serde_json::json!(owner(h).get());
            w
        });
        serde_json::json!({
            "generation": self.mesh_generation,
            "of": cells.key(),
            "hexes": mesh.hexes.len(),
            "quads": mesh.quads.len(),
            "metric": metric.key(),
            "label": metric.label(),
            "higher_is_better": metric.higher_is_better(),
            "cells": summary.cells,
            "min": summary.min,
            "max": summary.max,
            "mean": summary.mean,
            "inverted": jacobian.iter().filter(|q| **q < 0.0).count(),
            "worst": worst,
            "thresholds": metric.thresholds(),
            "beyond": summary.beyond,
            "bins": metric.bins(),
            "histogram": summary.histogram,
            "blocks": blocks
                .iter()
                .map(|(b, (v, inverted, count))| {
                    let mut row = serde_json::json!({
                        "worst": v,
                        "inverted": inverted,
                        "cells": count,
                    });
                    row[owned] = serde_json::json!(b.get());
                    row
                })
                .collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// How faithfully the mesh follows the geometry, with the tolerance a
    /// share of the local element size. `null` without both a mesh and a
    /// geometry: there is nothing to hold one against.
    ///
    /// Asked for, not worked out with every mesh: it is a nearest-point
    /// search from every node of the skin and every vertex of the geometry.
    pub fn fidelity_json(&self, share: f64) -> String {
        let (Some(mesh), Some(geometry)) = (&self.mesh, &self.geometry) else {
            return "null".to_string();
        };
        let mut out = fidelity::measure(geometry, &self.composites, mesh, share);
        out["generation"] = serde_json::json!(self.mesh_generation);
        out.to_string()
    }

    /// Every entity of the geometry, described: where, how big, what it
    /// touches and what shape it is. `null` with no geometry. See
    /// [`describe`].
    pub fn geometry_describe_json(&self) -> String {
        match &self.geometry {
            Some(geometry) => describe::geometry(geometry, &self.composites).to_string(),
            None => "null".to_string(),
        }
    }

    /// The whole block structure — blocks with their corners and quality,
    /// nodes, edges, faces, sheets — and what looks wrong with it, held
    /// against the geometry when there is one. See [`inspect`].
    pub fn blocking_json(&self) -> String {
        let geometry = self.geometry.as_deref().map(|g| (g, &self.composites));
        inspect::blocking(&self.blocking, geometry).to_string()
    }

    /// A curve's nodes in order, or `null`.
    pub fn polyline_json(&self, tag: i32) -> String {
        match &self.geometry {
            Some(geometry) => describe::polyline(geometry, &self.composites, tag).to_string(),
            None => "null".to_string(),
        }
    }

    /// The nearest point of the model to the one `arg` names, as JSON:
    /// `{"point": [x, y, z]}`, with `"dim"` and `"tag"` to ask of one entity.
    /// `null` with no geometry or no point.
    pub fn closest_json(&self, arg: &str) -> String {
        let Some(geometry) = &self.geometry else {
            return "null".to_string();
        };
        let asked: serde_json::Value = serde_json::from_str(arg).unwrap_or_default();
        let Some(point) = asked["point"]
            .as_array()
            .filter(|p| p.len() == 3)
            .and_then(|p| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?]))
        else {
            return "null".to_string();
        };
        let on = match (asked["dim"].as_u64(), asked["tag"].as_i64()) {
            (Some(dim), Some(tag)) => Some((dim as u8, tag as i32)),
            _ => None,
        };
        describe::closest(geometry, &self.composites, point, on).to_string()
    }

    /// A picture of the session, as PNG bytes in base64 with what was drawn:
    /// `{"width", "height", "shown", "flagged", "png"}`, or `{"error": …}`
    /// for options that make no sense. `arg` is the options as JSON — see
    /// [`render::Options::parse`].
    pub fn render_json(&self, arg: &str) -> String {
        let asked: serde_json::Value = if arg.trim().is_empty() {
            serde_json::Value::Null
        } else {
            match serde_json::from_str(arg) {
                Ok(v) => v,
                Err(e) => {
                    return serde_json::json!({ "error": format!("render options: {e}") })
                        .to_string()
                }
            }
        };
        let has = render::Show {
            geometry: self.geometry.is_some(),
            blocks: self.blocking.census().blocks > 0,
            mesh: self.mesh.is_some(),
            ..render::Show::default()
        };
        let options = match render::Options::parse(&asked, has) {
            Ok(options) => options,
            Err(e) => return serde_json::json!({ "error": e }).to_string(),
        };
        // Above degree 1, the blocks as they are built: their edges and
        // faces, all a picture draws — not their volumes.
        let (edges, faces) = if self.degree > 1 {
            let model = self
                .geometry
                .as_deref()
                .map(|g| Model::new(g, &self.composites));
            let degree = self.degree as usize;
            let edges = curved::edge_curves(&self.blocking, model.as_ref(), degree, &self.shapes);
            let faces =
                curved::face_patches(&self.blocking, model.as_ref(), degree, &edges, &self.shapes);
            (edges, faces)
        } else {
            Default::default()
        };
        // What is shown, drawn; and the rest of the blocking left out if
        // any of it asks, faded if any asks that, as it is otherwise.
        let shown: Vec<(overlays::Others, overlays::Drawn)> = self
            .draw_overlays()
            .into_iter()
            .filter_map(|(o, d)| d.ok().map(|d| (o.others, d)))
            .collect();
        let others = shown
            .iter()
            .map(|(o, _)| *o)
            .max_by_key(|o| match o {
                overlays::Others::Shown => 0,
                overlays::Others::Faded => 1,
                overlays::Others::Hidden => 2,
            })
            .unwrap_or_default();
        let drawn: Vec<overlays::Drawn> = shown.into_iter().map(|(_, d)| d).collect();
        let mut planes: Vec<overlays::Drawn> =
            self.plane_drawings().into_iter().map(|p| p.drawn).collect();
        for (_, shown) in self.drawn_on_surfaces() {
            planes.push(shown.drawn.clone());
        }
        let scene = render::Scene {
            blocking: &self.blocking,
            geometry: self.geometry.as_deref(),
            composites: &self.composites,
            mesh: self.mesh.as_ref(),
            curved: (self.degree > 1).then_some(render::Curved {
                edges: &edges,
                faces: &faces,
            }),
            overlays: &drawn,
            planes: &planes,
            others,
        };
        let picture = render::render(&scene, &options);
        serde_json::json!({
            "width": picture.width,
            "height": picture.height,
            "shown": picture.shown,
            "flagged": picture.flagged,
            "png": png::base64(&png::encode(picture.width, picture.height, &picture.rgb)),
        })
        .to_string()
    }

    // --- sheets and chords shown ----------------------------------------------

    /// The blocking's counts, when anything is shown: what tells whether a
    /// command changed its topology.
    fn topology(&self) -> Option<[usize; 4]> {
        if self.overlays.is_empty() {
            return None;
        }
        let c = self.blocking.census();
        Some([c.nodes, c.edges, c.faces, c.blocks])
    }

    /// After a command: what is shown is dropped if the topology changed —
    /// a cut or a pillow makes a sheet something else — and drawn again
    /// otherwise, its nodes having perhaps moved.
    fn settle_overlays(&mut self, seen: Option<[usize; 4]>) {
        if self.overlays.is_empty() {
            return;
        }
        let now = self.topology();
        if seen != now {
            self.overlays.clear();
        }
        self.overlay_generation += 1;
    }

    /// The blocks' curves, patches and volumes above degree 1, nothing
    /// below.
    fn shapes_now(
        &self,
    ) -> (
        BTreeMap<CellId, gecko_geom::nurbs::Curve>,
        BTreeMap<CellId, curved::Patch>,
        BTreeMap<CellId, gecko_geom::nurbs::Volume>,
    ) {
        if self.degree <= 1 {
            return Default::default();
        }
        self.curved()
    }

    /// Every overlay drawn, in the order shown.
    fn draw_overlays(&self) -> Vec<(&overlays::Overlay, Result<overlays::Drawn, String>)> {
        let (curves, patches, volumes) = self.shapes_now();
        let ctx = overlays::Context {
            blocking: &self.blocking,
            curves: (self.degree > 1).then_some(&curves),
            patches: (self.degree > 1).then_some(&patches),
            volumes: (self.degree > 1).then_some(&volumes),
            mesh: self.mesh.as_ref(),
            default_segments: default_segments(),
        };
        self.overlays
            .iter()
            .map(|o| (o, overlays::draw(&ctx, o)))
            .collect()
    }

    /// What is shown, for a client to draw: triangles and lines in the
    /// world's coordinates, each with its color, and what the rest of the
    /// blocking should look like meanwhile.
    pub fn overlays_json(&self) -> String {
        let flat = |v: &[[f64; 3]]| {
            v.iter()
                .flat_map(|p| p.iter().copied())
                .collect::<Vec<f64>>()
        };
        let list: Vec<serde_json::Value> = self
            .draw_overlays()
            .into_iter()
            .filter_map(|(o, d)| d.ok().map(|d| (o, d)))
            .map(|(o, d)| {
                let tris: Vec<[f64; 3]> = d.triangles.iter().flat_map(|t| t.iter().copied()).collect();
                let lines: Vec<[f64; 3]> = d.lines.iter().flat_map(|l| l.iter().copied()).collect();
                serde_json::json!({
                    "id": o.id,
                    "alpha": o.alpha,
                    "others": o.others,
                    "triangles": flat(&tris),
                    "colors": d.colors.iter().flat_map(|c| c.iter().copied()).collect::<Vec<u8>>(),
                    "lines": flat(&lines),
                    "line_colors": d.line_colors.iter().flat_map(|c| c.iter().copied()).collect::<Vec<u8>>(),
                    "threads": flat(&d.threads.iter().flat_map(|l| l.iter().copied()).collect::<Vec<_>>()),
                    "thread_colors": d.thread_colors.iter().flat_map(|c| c.iter().copied()).collect::<Vec<u8>>(),
                })
            })
            .collect();
        // The planes shown, after: see-through sheets, the rest of the
        // blocking left as it is. The section, where a plane cuts the
        // model, is drawn on it, hidden where the model hides it, so it
        // goes as `sections` and not as a chord's `threads`.
        let mut list = list;
        for (k, p) in self.plane_drawings().into_iter().enumerate() {
            let d = &p.drawn;
            let tris: Vec<[f64; 3]> = d.triangles.iter().flat_map(|t| t.iter().copied()).collect();
            let lines: Vec<[f64; 3]> = d.lines.iter().flat_map(|l| l.iter().copied()).collect();
            let sections: Vec<[f64; 3]> =
                d.threads.iter().flat_map(|l| l.iter().copied()).collect();
            list.push(serde_json::json!({
                "id": format!("plane-{}", k + 1),
                "alpha": Session::plane_alpha(),
                "others": overlays::Others::Shown,
                "triangles": flat(&tris),
                "colors": d.colors.iter().flat_map(|c| c.iter().copied()).collect::<Vec<u8>>(),
                "lines": flat(&lines),
                "line_colors": d.line_colors.iter().flat_map(|c| c.iter().copied()).collect::<Vec<u8>>(),
                "threads": [],
                "thread_colors": [],
                "sections": flat(&sections),
                "section_color": d.thread_colors.first().copied().unwrap_or(p.color),
                "color": p.color,
                "label": flat(&[p.label]),
            }));
        }
        // The cross field shown: its strokes as lines, its singularities
        // as sheets with their rims drawn over, and the lines of the
        // layout over everything. The medial axis likewise.
        for (what, field) in self.drawn_on_surfaces() {
            let d = &field.drawn;
            let tris: Vec<[f64; 3]> = d.triangles.iter().flat_map(|t| t.iter().copied()).collect();
            let lines: Vec<[f64; 3]> = d.lines.iter().flat_map(|l| l.iter().copied()).collect();
            let threads: Vec<[f64; 3]> = d.threads.iter().flat_map(|l| l.iter().copied()).collect();
            list.push(serde_json::json!({
                "id": format!("{what}-{}", field.surface),
                "alpha": 1.0,
                "others": overlays::Others::Shown,
                "triangles": flat(&tris),
                "colors": d.colors.iter().flat_map(|c| c.iter().copied()).collect::<Vec<u8>>(),
                "lines": flat(&lines),
                "line_colors": d.line_colors.iter().flat_map(|c| c.iter().copied()).collect::<Vec<u8>>(),
                "threads": flat(&threads),
                "thread_colors": d.thread_colors.iter().flat_map(|c| c.iter().copied()).collect::<Vec<u8>>(),
            }));
        }
        serde_json::json!({ "generation": self.overlay_generation, "overlays": list }).to_string()
    }

    /// What is shown, for a script: each sheet or chord, how it is drawn,
    /// and what it covers.
    pub fn shown_json(&self) -> String {
        let names = |v: &[CellId]| v.iter().filter_map(|c| c.get()).collect::<Vec<u32>>();
        let list: Vec<serde_json::Value> = self
            .draw_overlays()
            .into_iter()
            .map(|(o, d)| {
                let (kind, of) = match o.target {
                    overlays::Target::Sheet { edge } => {
                        ("sheet", serde_json::json!({ "edge": edge.get() }))
                    }
                    overlays::Target::Chord { face, block } => (
                        "chord",
                        serde_json::json!({ "face": face.get(), "block": block.get() }),
                    ),
                };
                let d = d.unwrap_or_default();
                serde_json::json!({
                    "id": o.id,
                    "kind": kind,
                    "of": of,
                    "mode": o.modes,
                    "color": overlays::hex(o.color),
                    "blocks": names(&d.blocks),
                    "edges": names(&d.edges),
                    "segments": d.segments,
                    "cells": d.cells,
                })
            })
            .collect();
        serde_json::Value::Array(list).to_string()
    }

    /// See [`Command::ShowSheet`] and its siblings.
    fn show(&mut self, command: Command) -> Result<Outcome, SessionError> {
        use overlays::{Mode, Target};
        let refuse = |m: String| SessionError::Unplaceable(m);
        let hex_of = |b: &Blocking, block: u32| {
            b.hexes()
                .into_iter()
                .find(|h| h.block == CellId::from_raw(block))
                .ok_or_else(|| refuse(format!("no block is named {block}")))
        };
        let (targets, style, three) = match command {
            Command::ShowSheet { edge, nodes, style } => {
                let edge = match (edge, nodes) {
                    (Some(e), _) => CellId::from_raw(e),
                    (None, Some([a, b])) => {
                        let (a, b) = (CellId::from_raw(a), CellId::from_raw(b));
                        self.blocking
                            .edge_names()
                            .into_iter()
                            .find(|e| {
                                self.blocking
                                    .edge_ends(*e)
                                    .is_some_and(|(p, q)| (p, q) == (a, b) || (p, q) == (b, a))
                            })
                            .ok_or_else(|| {
                                refuse(format!(
                                    "no edge joins nodes {} and {}",
                                    a.get().unwrap_or(u32::MAX),
                                    b.get().unwrap_or(u32::MAX)
                                ))
                            })?
                    }
                    (None, None) => {
                        return Err(refuse(
                            "show_sheet needs an edge, or the two nodes of one".to_string(),
                        ))
                    }
                };
                (vec![Target::Sheet { edge }], style, false)
            }
            Command::ShowChord { face, block, style } => (
                vec![Target::Chord {
                    face: CellId::from_raw(face),
                    block: CellId::from_raw(block),
                }],
                style,
                false,
            ),
            Command::ShowSheetsOf { block, style } => {
                let hex = hex_of(&self.blocking, block)?;
                // One edge along each of the block's three axes.
                let targets = [0, 3, 8]
                    .map(|s| Target::Sheet { edge: hex.edges[s] })
                    .to_vec();
                (targets, style, true)
            }
            Command::ShowChordsOf { block, style } => {
                let hex = hex_of(&self.blocking, block)?;
                // One face across each of the block's three axes.
                let targets = [0, 2, 5]
                    .map(|s| Target::Chord {
                        face: hex.faces[s],
                        block: hex.block,
                    })
                    .to_vec();
                (targets, style, true)
            }
            Command::ShowAllSheets { style } => {
                // Every sheet once, by the first of its edges met; a sheet of
                // faces on their own has no blocks to show and is passed by.
                let mut seen: HashSet<CellId> = HashSet::new();
                let mut targets = Vec::new();
                for edge in self.blocking.edge_names() {
                    if seen.contains(&edge) {
                        continue;
                    }
                    let Ok(sheet) = self.blocking.sheet_through(edge) else {
                        continue;
                    };
                    seen.extend(sheet.iter().map(|s| s.edge));
                    if self.blocking.sheet_blocks(&sheet) > 0 {
                        targets.push(Target::Sheet { edge });
                    }
                }
                if targets.is_empty() {
                    return Err(refuse(
                        "there are no blocks, so no sheets to show".to_string(),
                    ));
                }
                (targets, style, false)
            }
            Command::ShowAllChords { style } => {
                // Every chord once: each block's three ways through, by a
                // face across each, skipping a face a chord already crossed.
                let mut seen: HashSet<CellId> = HashSet::new();
                let mut targets = Vec::new();
                for hex in self.blocking.hexes() {
                    for slot in [0, 2, 5] {
                        let face = hex.faces[slot];
                        if seen.contains(&face) {
                            continue;
                        }
                        let Ok(chord) = self.blocking.chord_through(face, hex.block) else {
                            continue;
                        };
                        seen.extend(chord.iter().flat_map(|c| c.through));
                        targets.push(Target::Chord {
                            face,
                            block: hex.block,
                        });
                    }
                }
                if targets.is_empty() {
                    return Err(refuse(
                        "there are no blocks, so no chords to show".to_string(),
                    ));
                }
                (targets, style, false)
            }
            Command::Hide { id } => {
                let before = self.overlays.len();
                match id {
                    None => self.overlays.clear(),
                    Some(ids) => {
                        let ids = ids.to_vec();
                        if let Some(missing) = ids
                            .iter()
                            .find(|i| !self.overlays.iter().any(|o| o.id == **i))
                        {
                            return Err(refuse(format!("nothing shown is numbered {missing}")));
                        }
                        self.overlays.retain(|o| !ids.contains(&o.id));
                    }
                }
                self.overlay_generation += 1;
                let gone = before - self.overlays.len();
                return Ok(Outcome {
                    script: None,
                    message: format!("{gone} no longer shown"),
                    view_changed: true,
                });
            }
            _ => return Err(SessionError::BadCommand("not a show command".to_string())),
        };
        let mut modes: Vec<Mode> = Vec::new();
        for word in style.mode.as_ref().map(|m| m.to_vec()).unwrap_or_default() {
            modes.push(overlays::mode(&word).map_err(refuse)?);
        }
        let others = match &style.others {
            Some(word) => overlays::others(word).map_err(refuse)?,
            None => overlays::Others::default(),
        };
        modes.dedup();
        if modes.is_empty() {
            modes.push(Mode::Primal);
        }
        let mut colors: Vec<[u8; 3]> = Vec::new();
        for name in style.color.as_ref().map(|c| c.to_vec()).unwrap_or_default() {
            colors.push(overlays::color(&name).ok_or_else(|| {
                refuse(format!(
                    "\"{name}\" is not a color: the colors are {}, or \"#rrggbb\"",
                    overlays::color_names().join(", ")
                ))
            })?);
        }
        if let Some(a) = style.alpha {
            if !(0.0..=1.0).contains(&a) {
                return Err(refuse(format!("alpha {a} is not between 0 and 1")));
            }
        }
        // A mesh, if one is wanted and there is none: at the segments the
        // sheets already have, or the default.
        if modes.contains(&Mode::Mesh) && self.mesh.is_none() {
            self.run(Command::Mesh {
                segments: default_segments(),
            })?;
        }
        let mut made: Vec<overlays::Overlay> = Vec::new();
        for (i, target) in targets.into_iter().enumerate() {
            let color = colors
                .get(i)
                .or(if colors.len() == 1 {
                    colors.first()
                } else {
                    None
                })
                .copied()
                .unwrap_or(if three {
                    overlays::THREE[i % 3]
                } else {
                    overlays::IN_TURN[(self.overlay_next as usize - 1) % overlays::IN_TURN.len()]
                });
            let overlay = overlays::Overlay {
                id: self.overlay_next,
                target,
                modes: modes.clone(),
                color,
                gradient: style.gradient,
                others,
                layer: style.layer,
                column: style.column,
                alpha: style.alpha.unwrap_or(1.0),
            };
            self.overlay_next += 1;
            made.push(overlay);
        }
        // Drawn once now, so that one that cannot be is refused rather than
        // kept and silently missing from the picture.
        let mut said: Vec<String> = Vec::new();
        {
            let (curves, patches, volumes) = self.shapes_now();
            let ctx = overlays::Context {
                blocking: &self.blocking,
                curves: (self.degree > 1).then_some(&curves),
                patches: (self.degree > 1).then_some(&patches),
                volumes: (self.degree > 1).then_some(&volumes),
                mesh: self.mesh.as_ref(),
                default_segments: default_segments(),
            };
            for o in &made {
                let d = overlays::draw(&ctx, o).map_err(refuse)?;
                let what = match o.target {
                    Target::Sheet { edge } => {
                        format!("the sheet through edge {}", edge.get().unwrap_or(u32::MAX))
                    }
                    Target::Chord { face, .. } => {
                        format!("the chord through face {}", face.get().unwrap_or(u32::MAX))
                    }
                };
                let modes: Vec<&str> = o
                    .modes
                    .iter()
                    .map(|m| match m {
                        Mode::Primal => "primal",
                        Mode::Dual => "dual",
                        Mode::Mesh => "mesh",
                    })
                    .collect();
                said.push(format!(
                    "{} {what}, {}: {} block{}{}",
                    o.id,
                    modes.join(" and "),
                    d.blocks.len(),
                    if d.blocks.len() == 1 { "" } else { "s" },
                    if d.cells > 0 {
                        format!(", {} cells", d.cells)
                    } else {
                        String::new()
                    },
                ));
            }
        }
        // As Cubit does: what is shown is replaced, unless asked to add.
        if !style.add {
            self.overlays.clear();
        }
        self.overlays.extend(made);
        self.overlay_generation += 1;
        Ok(Outcome {
            script: None,
            message: format!("showing {}", said.join("; ")),
            view_changed: true,
        })
    }

    /// The session as a Lua script: what a reader would have typed to
    /// arrive where it now is.
    /// The block structure as a `.gblock` file: see [`blockfile`].
    pub fn blocking_file(&self) -> String {
        blockfile::write(&self.blocking, &self.groups, self.degree)
    }

    pub fn script(&self) -> String {
        script::write(&self.journal)
    }

    /// The mesh as a VTK legacy file, or nothing if none has been built.
    pub fn mesh_vtk(&self) -> Option<String> {
        let mesh = self.mesh.as_ref()?;
        let written = self.groups.written();
        // Which groups each hexahedron is in: its block's, since a cell of
        // a block is part of whatever the block is part of.
        let masks: Vec<u64> = mesh
            .blocks
            .iter()
            .map(|b| self.blocking.block_groups(*b))
            .collect();
        Some(vtk::write(mesh, "gecko blocking", &written, &masks))
    }

    /// What there is of a geometry, and **which** geometry.
    ///
    /// `generation` counts loads rather than describing one: a client holds
    /// the number it last drew, and re-fetches the buffer when it differs.
    /// Two geometries with the same counts are still two geometries.
    fn geometry_json(&self) -> serde_json::Value {
        let Some(geometry) = &self.geometry else {
            return serde_json::json!({ "generation": self.geometry_generation });
        };
        serde_json::json!({
            "generation": self.geometry_generation,
            "corners": geometry.corners().len(),
            "curves": geometry.curves().len(),
            "surfaces": geometry.surfaces().len(),
            "segments": geometry.nb_segments(),
            "triangles": geometry.nb_triangles(),
        })
    }
}

/// How many cells below a threshold are sent to be drawn, the worst first:
/// enough to see where the trouble is, not so many that showing them is
/// the trouble.
pub const MOST_CELLS_SHOWN: usize = 20_000;

/// What is said of a metric's name that names none.
pub fn unknown_metric(name: &str) -> String {
    let known: Vec<&str> = Metric::ALL.iter().map(|m| m.key()).collect();
    format!("no metric called {name:?}: there are {}", known.join(", "))
}

/// How many of the worst blocks the quality read lists.
pub const WORST_BLOCKS_LISTED: usize = 20;

/// What a mesh's quality comes to in one line: its worst scaled Jacobian,
/// and how many cells are turned inside out if any are.
/// How many of the mesh's cells of a kind are inside out.
fn inverted(mesh: &Mesh, cells: Cells) -> usize {
    gecko_core::summarize(
        Metric::ScaledJacobian,
        &mesh.measure(cells, Metric::ScaledJacobian),
    )
    .beyond[0]
}

fn quality_line(mesh: &Mesh) -> String {
    let line = |cells: Cells| {
        let summary = gecko_core::summarize(
            Metric::ScaledJacobian,
            &mesh.measure(cells, Metric::ScaledJacobian),
        );
        let inverted = summary.beyond[0];
        if inverted == 0 {
            format!("min scaled Jacobian {:.2}", summary.min)
        } else {
            format!(
                "min scaled Jacobian {:.2}, {} inverted",
                summary.min, inverted
            )
        }
    };
    match (mesh.hexes.is_empty(), mesh.quads.is_empty()) {
        (false, true) | (true, true) => line(Cells::Hexes),
        (true, false) => line(Cells::Quads),
        (false, false) => format!(
            "{} of the hexahedra, {} of the quadrangles",
            line(Cells::Hexes),
            line(Cells::Quads)
        ),
    }
}

/// How a handful of nodes reads in a message: by name while you could
/// still look them up, by number once you could not.
fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// Raw names as cells, refusing an empty list.
fn cells(raw: &[u32], what: &str) -> Result<Vec<CellId>, SessionError> {
    if raw.is_empty() {
        return Err(SessionError::BadCommand(format!("no {what} named")));
    }
    Ok(raw.iter().copied().map(CellId::from_raw).collect())
}

/// `edge 514`, `edges 514, 5889`, or `7 edges`.
fn listed(cells: &[CellId], what: &str) -> String {
    match cells {
        [one] => format!("{what} {one}"),
        _ if cells.len() <= 4 => format!(
            "{what}s {}",
            cells
                .iter()
                .map(|n| format!("{n}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => format!("{} {what}s", cells.len()),
    }
}

fn these(nodes: &[CellId]) -> String {
    match nodes {
        [one] => format!("node {one}"),
        _ if nodes.len() <= 4 => format!(
            "nodes {}",
            nodes
                .iter()
                .map(|n| format!("{n}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => format!("{} nodes", nodes.len()),
    }
}

/// A command as the journal keeps it.
///
/// A geometry arrives with the whole file in its hand, because a browser
/// has no path to send — and a journal holding a copy of every mesh ever
/// loaded would be the session's memory spent on nothing anybody reads.
/// The name is what the script needs.
fn trim(command: Command) -> Command {
    match command {
        Command::LoadGeometry { name, .. } => Command::LoadGeometry {
            msh: String::new(),
            name,
        },
        Command::LoadCad { name, .. } => Command::LoadCad {
            gcad: String::new(),
            name,
        },
        Command::LoadBlocking { name, .. } => Command::LoadBlocking {
            gblock: String::new(),
            name,
        },
        other => other,
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

fn spot_json(on: On) -> serde_json::Value {
    serde_json::json!({ "dim": on.dim, "tag": on.tag })
}

/// How a classification reads in a message.
///
/// A composite is printed by what it is made of: `side -1` tells a reader
/// nothing, and the tag of a side is an implementation detail of the table
/// it lives in.
pub(crate) fn name_in(on: On, composites: &Composites) -> String {
    match composites.members(on.tag) {
        None => name_of(on),
        // A merge is one entity of the model, and named as one: by its
        // pieces, run together.
        Some((dim, members)) if composites.is_merged(on.tag) => {
            let list: Vec<String> = members.iter().map(|m| m.to_string()).collect();
            format!(
                "{} {}",
                if dim == gecko_geom::CURVE {
                    "curve"
                } else {
                    "surface"
                },
                list.join("+")
            )
        }
        Some((dim, members)) => {
            let what = if dim == gecko_geom::CURVE {
                "curves"
            } else {
                "surfaces"
            };
            let list: Vec<String> = members.iter().map(|m| m.to_string()).collect();
            format!(
                "{} {} ({what} {})",
                if dim == gecko_geom::CURVE {
                    "side"
                } else {
                    "patch"
                },
                -on.tag,
                list.join(", ")
            )
        }
    }
}

/// How a classification reads in a message.
fn name_of(on: On) -> String {
    let what = match on.dim {
        gecko_geom::CORNER => "corner",
        gecko_geom::CURVE => "curve",
        _ => "surface",
    };
    format!("{what} {}", on.tag)
}

/// A length for a message: four significant figures.
fn number_short(x: f64) -> String {
    format!("{:.4}", x)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}
