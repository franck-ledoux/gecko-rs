//! Sheets and chords shown: a layer or a thread of blocks drawn apart from
//! the rest, in one of three ways.
//!
//! - **primal**: its blocks, solid, the rest of the blocking faded;
//! - **dual**: for a sheet, the surface through the middles of its edges —
//!   in each block the quadrangle through the midpoints of the four edges
//!   the sheet crosses, so that neighbours share sides and it reads as one
//!   surface; for a chord, the curve through the middles of the faces it
//!   crosses and of its blocks;
//! - **mesh**: the cells of the mesh in its blocks — all of them, one layer
//!   of a sheet, or one column of a chord.
//!
//! What is shown is not the model: it is not a step of undo, and it is not
//! written to the script. It is kept by the session so that the page and
//! `gecko.render` draw the same thing, and dropped when the blocking's
//! topology changes, a cut or a pillow making the sheet something else.
//!
//! Above degree 1 the dual follows the blocks as they are built: an edge's
//! middle is its curve's, a face's its patch's.

use std::collections::{BTreeMap, HashMap, HashSet};

use gecko_core::cells::HEX_EDGES;
use gecko_core::{Blocking, CellId, Mesh, HEX_FACES};
use gecko_geom::nurbs::{Curve, Volume};
use serde::{Deserialize, Serialize};

use crate::curved::Patch;

/// How a sheet or a chord is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Primal,
    Dual,
    Mesh,
}

/// What becomes of the rest of the blocking while something is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Others {
    #[default]
    Faded,
    Hidden,
    Shown,
}

/// One, or a list of them.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T: Clone> OneOrMany<T> {
    pub fn to_vec(&self) -> Vec<T> {
        match self {
            OneOrMany::One(x) => vec![x.clone()],
            OneOrMany::Many(v) => v.clone(),
        }
    }
}

/// The options of a `show_*` command, as a script gives them.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Style {
    /// Read as words, and checked by [`mode`], so that one that is not a
    /// mode is refused naming the ones that are.
    #[serde(default)]
    pub mode: Option<OneOrMany<String>>,
    #[serde(default)]
    pub color: Option<OneOrMany<String>>,
    #[serde(default)]
    pub gradient: bool,
    /// Read as a word and checked by [`others`], for the same reason.
    #[serde(default)]
    pub others: Option<String>,
    /// A sheet's layer of cells in mesh mode, from 1.
    #[serde(default)]
    pub layer: Option<u32>,
    /// A chord's column of cells in mesh mode, from 1, in the frame of the
    /// block the chord was named from.
    #[serde(default)]
    pub column: Option<[u32; 2]>,
    #[serde(default)]
    pub alpha: Option<f64>,
    /// Kept beside what is already shown, as Cubit's `add`; otherwise what
    /// is shown is replaced.
    #[serde(default)]
    pub add: bool,
}

/// What is shown: a sheet by one of its edges, or a chord by a face and
/// the block it was named from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Sheet { edge: CellId },
    Chord { face: CellId, block: CellId },
}

/// One thing shown.
#[derive(Clone, Debug)]
pub struct Overlay {
    pub id: u32,
    pub target: Target,
    pub modes: Vec<Mode>,
    pub color: [u8; 3],
    pub gradient: bool,
    pub others: Others,
    pub layer: Option<u32>,
    pub column: Option<[u32; 2]>,
    pub alpha: f64,
}

impl Overlay {
    pub fn wants_mesh(&self) -> bool {
        self.modes.contains(&Mode::Mesh)
    }
}

/// What a shown sheet or chord is drawn with, in the world's coordinates,
/// and what it covers.
#[derive(Clone, Debug, Default)]
pub struct Drawn {
    pub triangles: Vec<[[f64; 3]; 3]>,
    pub colors: Vec<[u8; 3]>,
    pub lines: Vec<[[f64; 3]; 2]>,
    pub line_colors: Vec<[u8; 3]>,
    /// A chord's dual: drawn over everything, since it runs inside the
    /// blocks it threads.
    pub threads: Vec<[[f64; 3]; 2]>,
    pub thread_colors: Vec<[u8; 3]>,
    pub blocks: Vec<CellId>,
    pub edges: Vec<CellId>,
    /// Cells of the mesh drawn, in mesh mode.
    pub cells: usize,
    /// A sheet's segment count; nought for a chord.
    pub segments: u32,
}

/// What drawing reads.
pub struct Context<'a> {
    pub blocking: &'a Blocking,
    pub curves: Option<&'a BTreeMap<CellId, Curve>>,
    pub patches: Option<&'a BTreeMap<CellId, Patch>>,
    pub volumes: Option<&'a BTreeMap<CellId, Volume>>,
    pub mesh: Option<&'a Mesh>,
    /// How many segments a sheet nobody has set is meshed into.
    pub default_segments: u32,
}

/// The colors a name may be, and the ones handed out in turn.
const NAMED: [(&str, [u8; 3]); 14] = [
    ("red", [220, 50, 47]),
    ("orange", [240, 140, 20]),
    ("yellow", [235, 200, 30]),
    ("green", [60, 170, 70]),
    ("teal", [20, 150, 150]),
    ("cyan", [40, 190, 220]),
    ("blue", [45, 110, 220]),
    ("purple", [140, 80, 200]),
    ("magenta", [210, 60, 170]),
    ("pink", [240, 130, 170]),
    ("brown", [140, 90, 50]),
    ("gray", [128, 128, 128]),
    ("black", [20, 20, 20]),
    ("white", [245, 245, 245]),
];
pub const IN_TURN: [[u8; 3]; 12] = [
    [240, 140, 20],
    [20, 150, 150],
    [140, 80, 200],
    [220, 50, 47],
    [45, 110, 220],
    [60, 170, 70],
    [235, 200, 30],
    [210, 60, 170],
    [40, 190, 220],
    [140, 90, 50],
    [240, 130, 170],
    [100, 120, 40],
];
/// Cubit's three, for the sheets or chords through one block.
pub const THREE: [[u8; 3]; 3] = [[60, 170, 70], [235, 200, 30], [220, 50, 47]];

/// A mode by its name, or what the names are.
pub fn mode(word: &str) -> Result<Mode, String> {
    match word.trim() {
        "primal" => Ok(Mode::Primal),
        "dual" => Ok(Mode::Dual),
        "mesh" => Ok(Mode::Mesh),
        other => Err(format!(
            "\"{other}\" is not a mode: the modes are \"primal\", \"dual\" and \"mesh\""
        )),
    }
}

/// What becomes of the rest of the blocking, by its name, or what the
/// names are.
pub fn others(word: &str) -> Result<Others, String> {
    match word.trim() {
        "faded" => Ok(Others::Faded),
        "hidden" => Ok(Others::Hidden),
        "shown" => Ok(Others::Shown),
        other => Err(format!(
            "\"{other}\" is not a choice for others: it is \"faded\", \"hidden\" or \"shown\""
        )),
    }
}

/// The names a color may be given by, in the order the docs list them.
pub fn color_names() -> Vec<&'static str> {
    NAMED.iter().map(|(n, _)| *n).collect()
}

/// A color by name or as `#rrggbb`.
pub fn color(name: &str) -> Option<[u8; 3]> {
    let name = name.trim().to_ascii_lowercase();
    if let Some(hex) = name.strip_prefix('#') {
        if hex.len() == 6 {
            let v = u32::from_str_radix(hex, 16).ok()?;
            return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        return None;
    }
    NAMED.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Where each corner of a hexahedron is in its own frame.
const CORNER_AT: [[u32; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [1, 1, 1],
    [0, 1, 1],
];

/// The axis a hexahedron's edge slot runs along.
fn edge_axis(slot: usize) -> usize {
    let [a, b] = HEX_EDGES[slot];
    (0..3)
        .find(|d| CORNER_AT[a][*d] != CORNER_AT[b][*d])
        .expect("an edge runs along one axis")
}

/// The axis a hexahedron's face slot is across: the one all its corners
/// agree on.
fn face_axis(slot: usize) -> usize {
    let c = HEX_FACES[slot];
    (0..3)
        .find(|d| c.iter().all(|k| CORNER_AT[*k][*d] == CORNER_AT[c[0]][*d]))
        .expect("a face is across one axis")
}

fn mid(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| 0.5 * (a[k] + b[k]))
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// The two axes other than `d`, in order.
fn others_of(d: usize) -> [usize; 2] {
    let mut o = (0..3).filter(|k| *k != d);
    [o.next().expect("three axes"), o.next().expect("three axes")]
}

/// From thin to thick: purple, through teal, to yellow.
fn ramp(t: f64) -> [u8; 3] {
    let stops = [
        [68.0, 1.0, 84.0],
        [33.0, 145.0, 140.0],
        [253.0, 231.0, 37.0],
    ];
    let t = t.clamp(0.0, 1.0) * 2.0;
    let (a, b, f) = if t < 1.0 {
        (stops[0], stops[1], t)
    } else {
        (stops[1], stops[2], t - 1.0)
    };
    [0, 1, 2].map(|k| (a[k] + (b[k] - a[k]) * f).round() as u8)
}

fn darker(c: [u8; 3]) -> [u8; 3] {
    c.map(|x| (f64::from(x) * 0.55) as u8)
}

struct Ctx<'a> {
    ctx: &'a Context<'a>,
}

impl Ctx<'_> {
    fn pos(&self, n: CellId) -> [f64; 3] {
        self.ctx.blocking.position(n).unwrap_or([0.0; 3])
    }

    /// An edge's middle: its curve's, above degree 1.
    fn edge_middle(&self, edge: CellId, a: CellId, b: CellId) -> [f64; 3] {
        if let Some(curve) = self.ctx.curves.and_then(|c| c.get(&edge)) {
            let k = curve.knots();
            if let (Some(lo), Some(hi)) = (k.first(), k.last()) {
                return curve.eval(0.5 * (lo + hi));
            }
        }
        mid(self.pos(a), self.pos(b))
    }

    /// A face's middle: its patch's, above degree 1.
    fn face_middle(&self, face: CellId) -> [f64; 3] {
        if let Some(patch) = self.ctx.patches.and_then(|p| p.get(&face)) {
            return patch.surface.eval(0.5, 0.5);
        }
        let Some((nodes, _)) = self.ctx.blocking.face_cells(face) else {
            return [0.0; 3];
        };
        let mut m = [0.0; 3];
        for n in nodes {
            let p = self.pos(n);
            for k in 0..3 {
                m[k] += p[k] / 4.0;
            }
        }
        m
    }

    /// A face of a block drawn: its patch sampled above degree 1, else its
    /// two triangles.
    fn face(&self, face: CellId, corners: [[f64; 3]; 4], color: [u8; 3], out: &mut Drawn) {
        if let Some(patch) = self.ctx.patches.and_then(|p| p.get(&face)) {
            const N: usize = 6;
            let at =
                |i: usize, j: usize| patch.surface.eval(i as f64 / N as f64, j as f64 / N as f64);
            for i in 0..N {
                for j in 0..N {
                    let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                    quad(q, color, out);
                }
            }
            return;
        }
        quad(corners, color, out);
    }

    /// A block's edge drawn: its curve sampled above degree 1.
    fn edge(&self, edge: CellId, a: [f64; 3], b: [f64; 3], color: [u8; 3], out: &mut Drawn) {
        if let Some(curve) = self.ctx.curves.and_then(|c| c.get(&edge)) {
            let points = curve.sample(13);
            for w in points.windows(2) {
                out.lines.push([w[0], w[1]]);
                out.line_colors.push(color);
            }
            return;
        }
        out.lines.push([a, b]);
        out.line_colors.push(color);
    }
}

fn quad(q: [[f64; 3]; 4], color: [u8; 3], out: &mut Drawn) {
    out.triangles.push([q[0], q[1], q[2]]);
    out.triangles.push([q[0], q[2], q[3]]);
    out.colors.push(color);
    out.colors.push(color);
}

/// Each block's color: the overlay's, or by thickness along the ramp.
fn colors_by(
    values: &HashMap<CellId, f64>,
    base: [u8; 3],
    gradient: bool,
) -> HashMap<CellId, [u8; 3]> {
    if !gradient {
        return values.keys().map(|b| (*b, base)).collect();
    }
    let lo = values.values().cloned().fold(f64::INFINITY, f64::min);
    let hi = values.values().cloned().fold(f64::NEG_INFINITY, f64::max);
    values
        .iter()
        .map(|(b, v)| {
            // Differences of a hundredth are no gradient worth showing:
            // curved caps measured at their patches' middles differ by that
            // much on blocks of one thickness.
            let t = if hi - lo > 1e-2 * hi.abs() {
                (v - lo) / (hi - lo)
            } else {
                0.5
            };
            (*b, ramp(t))
        })
        .collect()
}

/// The blocks drawn solid: their faces on the outside of the set, and
/// every edge.
fn primal(
    c: &Ctx,
    hexes: &[&gecko_core::cells::Hex],
    color: &HashMap<CellId, [u8; 3]>,
    out: &mut Drawn,
) {
    let mut count: HashMap<CellId, usize> = HashMap::new();
    for hex in hexes {
        for f in hex.faces {
            *count.entry(f).or_default() += 1;
        }
    }
    let mut drawn_edges: HashSet<CellId> = HashSet::new();
    for hex in hexes {
        let p = hex.corners.map(|n| c.pos(n));
        let col = color[&hex.block];
        for (slot, corners) in HEX_FACES.iter().enumerate() {
            if count[&hex.faces[slot]] == 1 {
                c.face(hex.faces[slot], corners.map(|k| p[k]), col, out);
            }
        }
        for (slot, [a, b]) in HEX_EDGES.iter().enumerate() {
            if drawn_edges.insert(hex.edges[slot]) {
                c.edge(hex.edges[slot], p[*a], p[*b], darker(col), out);
            }
        }
    }
}

/// The mesh's cells in a set, drawn as the shell of what is picked: the
/// faces no other picked cell has, and their edges.
fn cells(mesh: &Mesh, picked: &[usize], color: impl Fn(usize) -> [u8; 3], out: &mut Drawn) {
    let key = |f: [u32; 4]| {
        let mut k = f;
        k.sort_unstable();
        k
    };
    let mut count: HashMap<[u32; 4], usize> = HashMap::new();
    for h in picked {
        for f in HEX_FACES {
            *count.entry(key(f.map(|k| mesh.hexes[*h][k]))).or_default() += 1;
        }
    }
    for h in picked {
        let col = color(*h);
        for f in HEX_FACES {
            let nodes = f.map(|k| mesh.hexes[*h][k]);
            if count[&key(nodes)] != 1 {
                continue;
            }
            let q = nodes.map(|n| mesh.points[n as usize]);
            quad(q, col, out);
            for k in 0..4 {
                out.lines.push([q[k], q[(k + 1) % 4]]);
                out.line_colors.push(darker(col));
            }
        }
    }
    out.cells = picked.len();
}

/// Draw one overlay. A sheet or chord that is no longer there, or a mesh
/// asked for that is not, is an error, said in words.
pub fn draw(ctx: &Context, overlay: &Overlay) -> Result<Drawn, String> {
    let c = Ctx { ctx };
    let blocking = ctx.blocking;
    let all = blocking.hexes();
    let mut out = Drawn::default();
    match overlay.target {
        Target::Sheet { edge } => {
            let sheet = blocking.sheet_through(edge).map_err(|e| e.to_string())?;
            let way: HashMap<CellId, (CellId, CellId)> =
                sheet.iter().map(|s| (s.edge, (s.from, s.to))).collect();
            let hexes: Vec<&gecko_core::cells::Hex> = all
                .iter()
                .filter(|h| h.edges.iter().any(|e| way.contains_key(e)))
                .collect();
            // Each block's axis across the layer, and whether its frame runs
            // the sheet's way along it.
            let mut axis: HashMap<CellId, (usize, bool)> = HashMap::new();
            let mut thick: HashMap<CellId, f64> = HashMap::new();
            for hex in &hexes {
                let slot = (0..12)
                    .find(|s| way.contains_key(&hex.edges[*s]))
                    .expect("a sheet edge");
                let d = edge_axis(slot);
                let [a, b] = HEX_EDGES[slot];
                let low = if CORNER_AT[a][d] == 0 { a } else { b };
                let (from, _) = way[&hex.edges[slot]];
                axis.insert(hex.block, (d, hex.corners[low] == from));
                let cap = |side: u32| {
                    let slot = (0..6)
                        .find(|f| face_axis(*f) == d && CORNER_AT[HEX_FACES[*f][0]][d] == side)
                        .expect("two caps");
                    c.face_middle(hex.faces[slot])
                };
                thick.insert(hex.block, apart(cap(0), cap(1)));
            }
            let color = colors_by(&thick, overlay.color, overlay.gradient);
            out.blocks = hexes.iter().map(|h| h.block).collect();
            out.edges = sheet.iter().map(|s| s.edge).collect();
            out.segments = blocking
                .segments_by_sheet(ctx.default_segments.max(1))
                .get(&edge)
                .copied()
                .unwrap_or(ctx.default_segments);
            for mode in &overlay.modes {
                match mode {
                    Mode::Primal => primal(&c, &hexes, &color, &mut out),
                    Mode::Dual => {
                        for hex in &hexes {
                            let (d, _) = axis[&hex.block];
                            // The low cap's corners, in its cycle, and the
                            // edge across the layer from each.
                            let cap = (0..6)
                                .find(|f| face_axis(*f) == d && CORNER_AT[HEX_FACES[*f][0]][d] == 0)
                                .expect("a low cap");
                            let q = HEX_FACES[cap].map(|k| {
                                let slot = (0..12)
                                    .find(|s| edge_axis(*s) == d && HEX_EDGES[*s].contains(&k))
                                    .expect("an edge across");
                                let [a, b] = HEX_EDGES[slot];
                                c.edge_middle(hex.edges[slot], hex.corners[a], hex.corners[b])
                            });
                            let col = color[&hex.block];
                            if let Some(v) = ctx.volumes.and_then(|v| v.get(&hex.block)) {
                                // The block's own mid-surface across its
                                // axis, as it is built.
                                const N: usize = 6;
                                let [a, b] = others_of(d);
                                let at = |x: usize, y: usize| {
                                    let mut t = [0.5; 3];
                                    t[a] = x as f64 / N as f64;
                                    t[b] = y as f64 / N as f64;
                                    v.eval(t[0], t[1], t[2])
                                };
                                for x in 0..N {
                                    for y in 0..N {
                                        quad(
                                            [
                                                at(x, y),
                                                at(x + 1, y),
                                                at(x + 1, y + 1),
                                                at(x, y + 1),
                                            ],
                                            col,
                                            &mut out,
                                        );
                                    }
                                }
                                for k in 0..N {
                                    for (p, q) in [
                                        (at(k, 0), at(k + 1, 0)),
                                        (at(k, N), at(k + 1, N)),
                                        (at(0, k), at(0, k + 1)),
                                        (at(N, k), at(N, k + 1)),
                                    ] {
                                        out.lines.push([p, q]);
                                        out.line_colors.push(darker(col));
                                    }
                                }
                                continue;
                            }
                            quad(q, col, &mut out);
                            for k in 0..4 {
                                out.lines.push([q[k], q[(k + 1) % 4]]);
                                out.line_colors.push(darker(col));
                            }
                        }
                    }
                    Mode::Mesh => {
                        let mesh = ctx
                            .mesh
                            .ok_or("there is no mesh to draw a sheet's cells from")?;
                        // How many cells each block has along its axis.
                        let mut along: HashMap<CellId, u32> = HashMap::new();
                        for (h, b) in mesh.blocks.iter().enumerate() {
                            if let Some((d, _)) = axis.get(b) {
                                let e = along.entry(*b).or_default();
                                *e = (*e).max(mesh.cells[h][*d] + 1);
                            }
                        }
                        let picked: Vec<usize> = (0..mesh.hexes.len())
                            .filter(|h| {
                                let Some((d, forward)) = axis.get(&mesh.blocks[*h]) else {
                                    return false;
                                };
                                let Some(want) = overlay.layer else {
                                    return true;
                                };
                                let i = mesh.cells[*h][*d];
                                let n = along[&mesh.blocks[*h]];
                                let layer = if *forward { i } else { n - 1 - i };
                                layer + 1 == want
                            })
                            .collect();
                        if picked.is_empty() {
                            return Err(match overlay.layer {
                                Some(k) => format!("the sheet has no layer {k} of cells"),
                                None => "the sheet has no cells in the mesh".to_string(),
                            });
                        }
                        cells(mesh, &picked, |h| color[&mesh.blocks[h]], &mut out);
                    }
                }
            }
        }
        Target::Chord { face, block } => {
            let chord = blocking
                .chord_through(face, block)
                .map_err(|e| e.to_string())?;
            let by_block: HashMap<CellId, &gecko_core::cells::Hex> =
                all.iter().map(|h| (h.block, h)).collect();
            let hexes: Vec<&gecko_core::cells::Hex> = chord
                .iter()
                .filter_map(|s| by_block.get(&s.block).copied())
                .collect();
            let mut thick: HashMap<CellId, f64> = HashMap::new();
            let mut axis: HashMap<CellId, usize> = HashMap::new();
            for (step, hex) in chord.iter().zip(&hexes) {
                let slot = (0..6)
                    .find(|f| hex.faces[*f] == step.through[0])
                    .expect("a face in");
                axis.insert(hex.block, face_axis(slot));
                let q = HEX_FACES[slot].map(|k| c.pos(hex.corners[k]));
                thick.insert(
                    hex.block,
                    (0..4).map(|k| apart(q[k], q[(k + 1) % 4])).sum::<f64>() / 4.0,
                );
            }
            let color = colors_by(&thick, overlay.color, overlay.gradient);
            out.blocks = hexes.iter().map(|h| h.block).collect();
            out.edges = blocking
                .chord_wire(&chord)
                .iter()
                .map(|(e, _, _)| *e)
                .collect();
            for mode in &overlay.modes {
                match mode {
                    Mode::Primal => primal(&c, &hexes, &color, &mut out),
                    Mode::Dual => {
                        for (step, hex) in chord.iter().zip(&hexes) {
                            let col = color[&step.block];
                            let points: Vec<[f64; 3]> =
                                match ctx.volumes.and_then(|v| v.get(&hex.block)) {
                                    // The block's own centre line along its
                                    // axis, as it is built.
                                    Some(v) => {
                                        let d = axis[&hex.block];
                                        (0..=8)
                                            .map(|k| {
                                                let mut t = [0.5; 3];
                                                t[d] = k as f64 / 8.0;
                                                v.eval(t[0], t[1], t[2])
                                            })
                                            .collect()
                                    }
                                    None => {
                                        let (a, b) = (
                                            c.face_middle(step.through[0]),
                                            c.face_middle(step.through[1]),
                                        );
                                        vec![a, b]
                                    }
                                };
                            for w in points.windows(2) {
                                out.threads.push([w[0], w[1]]);
                                out.thread_colors.push(darker(col));
                            }
                        }
                    }
                    Mode::Mesh => {
                        let mesh = ctx
                            .mesh
                            .ok_or("there is no mesh to draw a chord's cells from")?;
                        let in_chord: HashSet<CellId> = out.blocks.iter().copied().collect();
                        let picked: Vec<usize> = match overlay.column {
                            None => (0..mesh.hexes.len())
                                .filter(|h| in_chord.contains(&mesh.blocks[*h]))
                                .collect(),
                            Some(col) => column(mesh, &chord, &axis, col)?,
                        };
                        if picked.is_empty() {
                            return Err("the chord has no cells in the mesh".to_string());
                        }
                        cells(mesh, &picked, |h| color[&mesh.blocks[h]], &mut out);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// One column of a chord's cells: in the first block, the cells at `col`
/// across its axis — from 1, the two other axes in order — and in every
/// block after it, the column whose cell meets the last one's across the
/// face between them.
fn column(
    mesh: &Mesh,
    chord: &[gecko_core::cells::ChordBlock],
    axis: &HashMap<CellId, usize>,
    col: [u32; 2],
) -> Result<Vec<usize>, String> {
    let mut by_block: HashMap<CellId, Vec<usize>> = HashMap::new();
    for (h, b) in mesh.blocks.iter().enumerate() {
        by_block.entry(*b).or_default().push(h);
    }
    let across = |d: usize| -> [usize; 2] {
        let mut o = (0..3).filter(|k| *k != d);
        [o.next().unwrap(), o.next().unwrap()]
    };
    let key = |f: [u32; 4]| {
        let mut k = f;
        k.sort_unstable();
        k
    };
    let mut picked: Vec<usize> = Vec::new();
    let mut previous: Vec<usize> = Vec::new();
    for (t, step) in chord.iter().enumerate() {
        let d = axis[&step.block];
        let [a, b] = across(d);
        let cells = by_block.get(&step.block).cloned().unwrap_or_default();
        let at: Option<[u32; 2]> = if t == 0 {
            let want = [col[0].checked_sub(1), col[1].checked_sub(1)];
            match want {
                [Some(x), Some(y)] => Some([x, y]),
                _ => None,
            }
        } else {
            let faces: HashSet<[u32; 4]> = previous
                .iter()
                .flat_map(|h| HEX_FACES.map(|f| key(f.map(|k| mesh.hexes[*h][k]))))
                .collect();
            cells
                .iter()
                .find(|h| {
                    HEX_FACES
                        .iter()
                        .any(|f| faces.contains(&key(f.map(|k| mesh.hexes[**h][k]))))
                })
                .map(|h| [mesh.cells[*h][a], mesh.cells[*h][b]])
        };
        let Some([x, y]) = at else {
            return Err(format!(
                "the chord has no column {} × {} of cells",
                col[0], col[1]
            ));
        };
        previous = cells
            .into_iter()
            .filter(|h| mesh.cells[*h][a] == x && mesh.cells[*h][b] == y)
            .collect();
        if previous.is_empty() {
            return Err(format!(
                "the chord has no column {} × {} of cells",
                col[0], col[1]
            ));
        }
        picked.extend(previous.iter().copied());
    }
    Ok(picked)
}
