//! Turning a block structure into a mesh.
//!
//! Each block becomes a structured grid of hexahedra, placed by **transfinite
//! interpolation**: the edges are divided first, the faces are filled from
//! their four edges, and the inside is filled from its six faces. At every
//! step, a cell classified on the geometry has its points **projected onto
//! what it follows** before the step above it reads them — which is what
//! makes the mesh follow the model rather than merely have its shape.
//!
//! Nothing here knows what a triangle is: the projection arrives as a
//! closure, as it does for [`Blocking::classify_nodes`], because the crate
//! that holds both the cells and the triangles is the one above this.
//!
//! # Nodes are owned by the cell they lie in
//!
//! Two blocks glued along a face must share the mesh nodes on that face, or
//! the mesh has a seam down it that nothing would show until a solver choked
//! on it. Rather than build each block independently and weld coincident
//! points — which works, and needs a tolerance, and is a tolerance that is
//! wrong for somebody's model — every mesh node is **named by the cell of
//! the blocking it lies in**:
//!
//! - a corner of a block is a `Node`;
//! - a point along a block edge is an `Edge`, numbered from the end with the
//!   lower node name;
//! - a point inside a block face is a `Face`, on that face's own lattice
//!   rather than on either block's;
//! - a point inside a block is `Inside`, and belongs to nobody else.
//!
//! Those are the variants of `Site`, which is the mesher's own key into its
//! table of nodes and nothing a caller ever holds: what comes out is a
//! [`Mesh`], whose points are already shared. They are named here because
//! the naming *is* the mechanism, not because there is anything to reach
//! for.
//!
//! Cells are shared by construction — that is what the combinatorial map is
//! for — so the sharing of nodes comes out of the naming rather than out of
//! arithmetic. There is no tolerance anywhere in this file.

use std::collections::HashMap;

use crate::cells::On;
// The mesher is written against the public surface and against nothing
// else: it names no cell of the representation, so it compiled unchanged
// over the combinatorial map and over the cells that replaced it. Stage 8
// of docs/developer-guide/cellular.md, and it cost one line.
use crate::blocking::Blocking;
use crate::ids::CellId;

/// How many segments an edge is divided into when nobody has said.
pub const SEGMENTS: u32 = 10;

/// A hexahedral mesh.
#[derive(Clone)]
pub struct Mesh {
    /// Every node, once.
    pub points: Vec<[f64; 3]>,
    /// What each node follows: what the cell of the blocking it lies in is
    /// classified on — the corner, the edge or the face it was placed on —
    /// and nothing inside a block. What a smoothing of the mesh keeps it on.
    pub on: Vec<Option<On>>,
    /// Whether each node is a frozen corner of the blocking, which a
    /// smoothing of the mesh leaves where it is.
    pub frozen: Vec<bool>,
    /// Eight node indices per hexahedron, in the usual VTK order: one face
    /// anticlockwise seen from outside, then the face above it.
    pub hexes: Vec<[u32; 8]>,
    /// Which block each hexahedron came out of, for anything that wants to
    /// color them.
    pub blocks: Vec<CellId>,
    /// Where each hexahedron sits in its block's grid: `[i, j, k]` along the
    /// block's own three axes — corner 0 to 1, 0 to 3 and 0 to 4. What a
    /// layer of a sheet, or a column of a chord, is picked out by.
    pub cells: Vec<[u32; 3]>,
    /// Four node indices per quadrangle of a face that bounds no block — a
    /// surface blocking, or a sheet beside the blocks — wound as the face
    /// is: its own cycle, `a` along its first side and `b` along its last.
    /// A face of a block is meshed by the block's hexahedra, and none of
    /// its quadrangles is here.
    pub quads: Vec<[u32; 4]>,
    /// The face of the blocking each quadrangle came out of.
    pub quad_faces: Vec<CellId>,
    /// Where each quadrangle sits in its face's lattice, `[a, b]`.
    pub quad_cells: Vec<[u32; 2]>,
}

/// Which cell of the blocking a mesh node lies in. See the module's own
/// documentation: this is what makes two blocks share the nodes on the
/// face between them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Site {
    Node(CellId),
    /// An interior point of an edge, counted from the end with the lower
    /// node name so that both blocks count the same way.
    Edge(CellId, u32),
    /// An interior point of a face, on the face's own lattice.
    Face(CellId, u32, u32),
    Inside(CellId, u32, u32, u32),
}

impl Mesh {
    /// The quadrangles on the outside: those belonging to one hexahedron
    /// rather than two.
    ///
    /// What a viewer draws. The inside of a mesh is the overwhelming
    /// majority of it and is never seen, so sending it to a browser would
    /// be sending ten times the bytes for the same picture.
    pub fn skin(&self) -> (Vec<[u32; 4]>, Vec<CellId>) {
        let (quads, hexes) = self.skin_cells();
        let blocks = hexes.iter().map(|h| self.blocks[*h]).collect();
        (quads, blocks)
    }

    /// The same quadrangles, each with the hexahedron it is a face of —
    /// by its place in [`Mesh::hexes`], so that anything measured per
    /// hexahedron can be shown on the skin.
    pub fn skin_cells(&self) -> (Vec<[u32; 4]>, Vec<usize>) {
        self.skin_cells_of(|_| true)
    }

    /// The skin of some of the hexahedra only — those `keep` says, by their
    /// place in [`Mesh::hexes`]: what a cut through the mesh shows.
    pub fn skin_cells_of(&self, keep: impl Fn(usize) -> bool) -> (Vec<[u32; 4]>, Vec<usize>) {
        // Four corners of each face of a hexahedron, wound outward.
        const FACES: [[usize; 4]; 6] = [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
        ];
        // Keyed by the four nodes, sorted: a face is the same face from
        // either side however it is wound.
        let mut seen: HashMap<[u32; 4], (usize, usize)> = HashMap::new();
        for (h, hex) in self.hexes.iter().enumerate() {
            if !keep(h) {
                continue;
            }
            for (f, corners) in FACES.iter().enumerate() {
                let mut key = corners.map(|c| hex[c]);
                key.sort_unstable();
                seen.entry(key).or_insert((h * 6 + f, 0)).1 += 1;
            }
        }
        let mut quads = Vec::new();
        let mut cells = Vec::new();
        // Walked in order rather than over the map, so the answer does not
        // depend on the order a hash map happened to hand things back in.
        for (h, hex) in self.hexes.iter().enumerate() {
            if !keep(h) {
                continue;
            }
            for (f, corners) in FACES.iter().enumerate() {
                let mut key = corners.map(|c| hex[c]);
                key.sort_unstable();
                let Some((first, count)) = seen.get(&key) else {
                    continue;
                };
                if *count == 1 && *first == h * 6 + f {
                    quads.push(corners.map(|c| hex[c]));
                    cells.push(h);
                }
            }
        }
        (quads, cells)
    }
}

impl Blocking {
    /// How many segments every edge is divided into, resolved sheet by
    /// sheet so that the answer is the same all the way along each one.
    ///
    /// One walk of the sheets rather than one per edge: the walk is the
    /// expensive part, and a sheet answers for every edge on it at once.
    pub fn segments_by_sheet(&self, default: u32) -> HashMap<CellId, u32> {
        let mut out: HashMap<CellId, u32> = HashMap::new();
        let asked: HashMap<CellId, u32> = self
            .edges_in_full()
            .map(|(edge, _, segments, _)| (edge, segments))
            .collect();
        for name in self.edge_names() {
            if out.contains_key(&name) {
                continue;
            }
            let Ok(sheet) = self.sheet_through(name) else {
                out.insert(name, default);
                continue;
            };
            let index = sheet.iter().map(|s| s.edge).collect::<Vec<_>>();
            let most = index
                .iter()
                .filter_map(|n| asked.get(n).copied())
                .max()
                .unwrap_or(0);
            let n = if most == 0 { default } else { most };
            for name in index {
                out.insert(name, n);
            }
        }
        out
    }
}

/// Where each corner of a hexahedron sits on the block's own lattice, as
/// multiples of the three extents. The same eight corners [`cube_corners`]
/// lists, which is what makes the two orders one order.
///
/// [`cube_corners`]: crate::cube_corners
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

/// Where each cell of the blocking's run of mesh nodes begins.
///
/// This used to be a `HashMap<Site, u32>`: one entry per **mesh** node, which
/// made it the one table in the mesher that grows with the mesh rather than
/// with the blocking. At a hundred million cells that is gigabytes of hash
/// table, and it is the reason a mesh that size cannot be built in a tab at
/// all.
///
/// A node's number is arithmetic instead. Every cell owns a contiguous run —
/// one number for a corner, `n - 1` along an edge, `(na-1)(nb-1)` across a
/// face, `(ni-1)(nj-1)(nk-1)` through a block — and the runs are laid end to
/// end, in the order the walks of [`Blocking::mesh`] take them, so the
/// numbering is reproducible.
///
/// Two blocks sharing a face reach the same number for a shared point without
/// consulting anything: they reach the same **cell**, and they count inside it
/// the same way, because a face's lattice is the face's own and not either
/// block's. That is the same argument that made the sharing work before, with
/// the lookup taken out of it.
///
/// These tables are sized by the **blocking** — a hundred thousand entries to
/// number a billion nodes exactly.
#[derive(Default)]
struct Numbering {
    corners: HashMap<CellId, u32>,
    along: HashMap<CellId, u32>,
    /// Where a face's run starts, and its **last** extent, which is the
    /// stride: the face pass walks `a` outermost, so a point's number runs
    /// fastest in `b`.
    across: HashMap<CellId, (u32, u32)>,
    /// The same through a block, which needs two strides.
    through: HashMap<CellId, (u32, u32, u32)>,
    total: usize,
}

impl Numbering {
    /// The number of this site's point.
    ///
    /// Total rather than partial: every site of every cell has a number
    /// before a single point is placed, which is what lets the three passes
    /// below write into one array instead of appending to it.
    fn at(&self, site: Site) -> u32 {
        match site {
            Site::Node(n) => self.corners[&n],
            Site::Edge(e, i) => self.along[&e] + i - 1,
            Site::Face(f, a, b) => {
                let (at, nb) = self.across[&f];
                at + (a - 1) * (nb - 1) + (b - 1)
            }
            Site::Inside(c, i, j, k) => {
                let (at, ni, nj) = self.through[&c];
                at + ((k - 1) * (nj - 1) + (j - 1)) * (ni - 1) + (i - 1)
            }
        }
    }
}

/// The points, in the order the numbering gives them.
struct Table {
    points: Vec<[f64; 3]>,
    number: Numbering,
}

impl Table {
    fn new(number: Numbering) -> Self {
        // Not-a-number rather than nought, so that reading a point nothing
        // has placed is a fault that shows itself rather than a point at the
        // origin that quietly drags a cell through it.
        let points = vec![[f64::NAN; 3]; number.total];
        Table { points, number }
    }

    /// Place this site's point, and say where it went.
    fn put(&mut self, site: Site, at: [f64; 3]) -> u32 {
        let i = self.number.at(site);
        // What "first come wins" used to guard: each site is placed by
        // exactly one of the three passes, exactly once. The old table threw
        // a second answer away in silence; this says so.
        debug_assert!(
            self.points[i as usize][0].is_nan(),
            "two points placed for one site"
        );
        self.points[i as usize] = at;
        i
    }

    fn get(&self, site: Site) -> u32 {
        self.number.at(site)
    }

    /// The point itself, which must have been placed by an earlier pass.
    fn point(&self, site: Site) -> [f64; 3] {
        let at = self.points[self.number.at(site) as usize];
        debug_assert!(!at[0].is_nan(), "a point no pass has placed");
        at
    }
}

/// The shares of the way along an edge of `n` cells graded from its start,
/// the first a share `first` of the whole and each next one longer — or
/// shorter — by the one ratio that makes them add up: `n + 1` of them,
/// from nought to one.
pub fn geometric(n: u32, first: f64) -> Vec<f64> {
    let n = n.max(1);
    let first = first.clamp(1e-12, 1.0 - 1e-12);
    // The ratio r with 1 + r + … + r^(n-1) = 1 / first, by bisection: the
    // sum grows with r.
    let total = 1.0 / first;
    let sum = |r: f64| (0..n).fold((0.0, 1.0), |(s, p), _| (s + p, p * r)).0;
    let (mut low, mut high) = (0.0, 1.0);
    while sum(high) < total {
        high *= 2.0;
    }
    for _ in 0..200 {
        let mid = 0.5 * (low + high);
        if sum(mid) < total {
            low = mid;
        } else {
            high = mid;
        }
    }
    let r = 0.5 * (low + high);
    let mut out = Vec::with_capacity(n as usize + 1);
    let (mut at, mut cell) = (0.0, first);
    out.push(0.0);
    for _ in 1..n {
        at += cell;
        cell *= r;
        out.push(at);
    }
    out.push(1.0);
    out
}

/// The graded edges of a blocking, as the mesher reads them.
#[derive(Default)]
struct Lines {
    /// Each one's start, length, cells, and how its first cell is told.
    edges: HashMap<CellId, (CellId, f64, u32, crate::blocking::Grading)>,
    /// The graded edges that end at each node, growing towards it.
    ending_at: HashMap<CellId, Vec<CellId>>,
}

impl Lines {
    /// How long an edge's first cell is: as it says, or as the last cells
    /// of the edges ending where it starts — whose own first cells are
    /// worked out the same way, down the line. None for an edge that
    /// continues nothing, which is then spaced evenly; and for a loop of
    /// edges each continuing the next, which has no start.
    fn first_cell(&self, edge: CellId, memo: &mut HashMap<CellId, Option<f64>>) -> Option<f64> {
        if let Some(known) = memo.get(&edge) {
            return *known;
        }
        let &(start, _, _, grading) = self.edges.get(&edge)?;
        // Nothing yet, so that a loop back to this edge finds nothing.
        memo.insert(edge, None);
        let first = match grading {
            crate::blocking::Grading::First(first) => Some(first),
            crate::blocking::Grading::Continue => {
                let lasts: Vec<f64> = self
                    .ending_at
                    .get(&start)
                    .into_iter()
                    .flatten()
                    .filter(|below| **below != edge)
                    .filter_map(|below| {
                        let first = self.first_cell(*below, memo)?;
                        let (_, length, n, _) = self.edges[below];
                        let s = geometric(n, first / length);
                        Some(length * (1.0 - s[n.max(1) as usize - 1]))
                    })
                    .collect();
                // Never thicker than the cells of the edge all the same:
                // going on from a cell as long as the edge would crush the
                // rest of its cells to nothing; even, they shrink no more.
                let &(_, length, n, _) = &self.edges[&edge];
                (!lasts.is_empty()).then(|| {
                    let mean = lasts.iter().sum::<f64>() / lasts.len() as f64;
                    mean.min(length / f64::from(n.max(1)))
                })
            }
        };
        memo.insert(edge, first);
        first
    }
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// `out += by * at`, the only arithmetic the interpolation does.
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(out: &mut [f64; 3], at: [f64; 3], by: f64) {
    for k in 0..3 {
        out[k] += at[k] * by;
    }
}

impl Blocking {
    /// Discretise every block into a structured grid of hexahedra.
    ///
    /// `default` is how many segments an edge whose sheet nobody has set is
    /// divided into. `project` puts a point onto a geometric entity, and is
    /// a closure for the same reason [`Blocking::classify_nodes`] takes
    /// one: nothing in this crate knows what a triangle is.
    ///
    /// The three steps are the three dimensions, and each is read by the
    /// one above it **after** its projection, so a face is filled from
    /// edges that already lie on their curves and a block from faces that
    /// already lie on their surfaces.
    pub fn mesh(&self, default: u32, project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>) -> Mesh {
        self.mesh_along(default, project, |_, _| None, |_, _, _| None, |_, _| None)
    }

    /// [`mesh`](Self::mesh), with the points along each edge placed by
    /// `along` rather than on its chord: `along(edge, t)` is where the edge
    /// is a share `t` of the way from the first of its two ends, as
    /// [`edges_in_full`](Self::edges_in_full) lists them, to the second —
    /// or nothing, for the chord. What a curved edge is meshed by; each
    /// point is then projected onto what the edge is on, as on the chord.
    ///
    /// `across_face(face, a, b)` does the same for the inside of a face, a
    /// share `a` of the way along its first side and `b` along its last, in
    /// its own cycle — or nothing, for the Coons patch of its sides' points;
    /// and `through_block(block, [i, j, k])` for the inside of a block, in
    /// its own corners' frame — or nothing, for the transfinite volume of
    /// its faces' points. What a curved face and a curved block are meshed
    /// by.
    pub fn mesh_along(
        &self,
        default: u32,
        project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>,
        along_edge: impl Fn(CellId, f64) -> Option<[f64; 3]>,
        across_face: impl Fn(CellId, f64, f64) -> Option<[f64; 3]>,
        through_block: impl Fn(CellId, [f64; 3]) -> Option<[f64; 3]>,
    ) -> Mesh {
        let segments = self.segments_by_sheet(default.max(1));
        let cuts = |edge: CellId| *segments.get(&edge).unwrap_or(&default);
        // Every node's place, in one walk. Asked for one at a time it would
        // be a search of the map per node. Kept as a list as well as a
        // lookup, because the numbering below has to be laid out in an order
        // that does not depend on a hash: two hosts meshing the same blocking
        // must number it the same way.
        let nodes: Vec<(CellId, [f64; 3])> = self.nodes().collect();
        let at: HashMap<CellId, [f64; 3]> = nodes.iter().copied().collect();
        let along: Vec<(CellId, [CellId; 2], u32, Option<On>)> = self.edges_in_full().collect();
        let first_end: HashMap<CellId, CellId> = along
            .iter()
            .map(|(edge, [from, _], ..)| (*edge, *from))
            .collect();
        // The graded edges: where each starts, how long it is along its
        // chord, how many cells, and how its first is told; and which end
        // where each node is.
        let mut lines: Lines = Lines::default();
        for (edge, [from, to], ..) in &along {
            let Some((start, grading)) = self.edge_grading(*edge) else {
                continue;
            };
            let (p, q) = (at[from], at[to]);
            let length = (0..3).map(|k| (q[k] - p[k]).powi(2)).sum::<f64>().sqrt();
            if length <= 0.0 {
                continue;
            }
            let end = if start == *from { *to } else { *from };
            lines.ending_at.entry(end).or_default().push(*edge);
            lines
                .edges
                .insert(*edge, (start, length, cuts(*edge), grading));
        }
        // Their shares, from the first of their two ends.
        let mut memo = HashMap::new();
        let graded: HashMap<CellId, Vec<f64>> = along
            .iter()
            .filter_map(|(edge, [from, _], ..)| {
                let first = lines.first_cell(*edge, &mut memo)?;
                let (start, length, n, _) = lines.edges[edge];
                let g = geometric(n, first / length);
                Some((
                    *edge,
                    if start == *from {
                        g
                    } else {
                        (0..=n).map(|i| 1.0 - g[(n - i) as usize]).collect()
                    },
                ))
            })
            .collect();
        // A share of the way along an edge, `i` cells from its first end.
        let share = |edge: CellId, i: u32| match graded.get(&edge) {
            Some(shares) => shares[i as usize],
            None => f64::from(i) / f64::from(cuts(edge)),
        };

        // Each block and each face's lattice, worked out once. Both the face
        // pass and the block pass need them, and both used to ask for them
        // again: six fresh walks of the map per block for lattices that do
        // not change while a mesh is being built.
        let frames = self.hexes();
        let faces = self.face_names();
        let quads: HashMap<CellId, Quad> = faces
            .iter()
            .map(|f| (*f, self.quad(*f, &segments)))
            .collect();

        // Then every cell's run of node numbers, laid end to end. Walked in
        // the map's own order rather than a hash map's, so that two hosts
        // meshing the same blocking number it the same way.
        let mut number = Numbering::default();
        let mut next: u32 = 0;
        for (node, _) in &nodes {
            number.corners.insert(*node, next);
            next += 1;
        }
        for (edge, ..) in &along {
            number.along.insert(*edge, next);
            next += cuts(*edge) - 1;
        }
        for f in &faces {
            let (na, nb) = quads[f].extents;
            number.across.insert(*f, (next, nb));
            next += (na - 1) * (nb - 1);
        }
        for frame in &frames {
            let n = [
                cuts(frame.edges[0]),
                cuts(frame.edges[3]),
                cuts(frame.edges[8]),
            ];
            number.through.insert(frame.block, (next, n[0], n[1]));
            next += (n[0] - 1) * (n[1] - 1) * (n[2] - 1);
        }
        number.total = next as usize;
        let mut table = Table::new(number);
        // How far each point placed on a curved edge or face was moved off
        // it, onto what it is on: a curve of degree p only comes near the
        // geometry, and its points are put on it. The inside of a curved
        // face or block is moved by as much, blended from its boundary,
        // or a cell between a moved point and one that was not turns
        // inside out wherever the curve misses by more than a cell is
        // thick. Nought for a corner, which is where it is.
        let mut shift = vec![[0.0; 3]; table.points.len()];

        // --- the corners of the blocking ---------------------------------
        for (node, place) in &nodes {
            table.put(Site::Node(*node), *place);
        }

        // --- along each edge ---------------------------------------------
        for (edge, [from, to], _, on) in &along {
            let n = cuts(*edge);
            let (p, q) = (at[from], at[to]);
            for i in 1..n {
                let t = share(*edge, i);
                let curved = along_edge(*edge, t);
                let mut point = curved.unwrap_or_else(|| lerp(p, q, t));
                if let Some(on) = on {
                    if let Some(onto) = project(*on, point) {
                        point = onto;
                    }
                }
                let placed = table.put(Site::Edge(*edge, i), point);
                if let Some(raw) = curved {
                    shift[placed as usize] = sub(point, raw);
                }
            }
        }

        // --- across each face --------------------------------------------
        //
        // A Coons patch: the two pairs of opposite sides interpolated, less
        // the corners they both carry. Read off the edge points placed
        // above, so a side that follows a curve bends the patch with it.
        //
        // One lattice per **face**, in the face's own cycle, rather than
        // one per block: that is what makes two blocks share these points
        // instead of each placing its own on top of the other's.
        for f in &faces {
            let on = self.face_class(*f);
            let quad = &quads[f];
            let (na, nb) = quad.extents;
            // A share of the way along a side, `step` from its own start.
            let side = |slot: usize, step: u32| {
                let (edge, from, n) = quad.edges[slot];
                if quad.corners[slot] == from {
                    share(edge, step)
                } else {
                    1.0 - share(edge, n - step)
                }
            };
            let even = quad.edges.iter().all(|(e, ..)| !graded.contains_key(e));
            for a in 1..na {
                for b in 1..nb {
                    let (ua, vb) = (f64::from(a) / f64::from(na), f64::from(b) / f64::from(nb));
                    // On a graded face, each way's share blended from its
                    // two sides, as far across as the point is.
                    let (u, v) = if even {
                        (ua, vb)
                    } else {
                        (
                            (1.0 - vb) * side(0, a) + vb * (1.0 - side(2, na - a)),
                            (1.0 - ua) * (1.0 - side(3, nb - b)) + ua * side(1, b),
                        )
                    };
                    if let Some(raw) = across_face(*f, u, v) {
                        // Its sides' shifts, blended across it as a Coons
                        // patch: its corners are where they are.
                        let moved = |site: Site| shift[table.get(site) as usize];
                        let mut point = raw;
                        add(&mut point, moved(quad.site(0, b)), 1.0 - u);
                        add(&mut point, moved(quad.site(na, b)), u);
                        add(&mut point, moved(quad.site(a, 0)), 1.0 - v);
                        add(&mut point, moved(quad.site(a, nb)), v);
                        if let Some(on) = on {
                            if let Some(onto) = project(on, point) {
                                point = onto;
                            }
                        }
                        let placed = table.put(Site::Face(*f, a, b), point);
                        shift[placed as usize] = sub(point, raw);
                        continue;
                    }
                    let side = |site: Site| table.point(site);
                    let mut point = [0.0; 3];
                    add(&mut point, side(quad.site(0, b)), 1.0 - u);
                    add(&mut point, side(quad.site(na, b)), u);
                    add(&mut point, side(quad.site(a, 0)), 1.0 - v);
                    add(&mut point, side(quad.site(a, nb)), v);
                    add(&mut point, side(quad.site(0, 0)), -(1.0 - u) * (1.0 - v));
                    add(&mut point, side(quad.site(na, 0)), -u * (1.0 - v));
                    add(&mut point, side(quad.site(0, nb)), -(1.0 - u) * v);
                    add(&mut point, side(quad.site(na, nb)), -u * v);
                    if let Some(on) = on {
                        if let Some(onto) = project(on, point) {
                            point = onto;
                        }
                    }
                    table.put(Site::Face(*f, a, b), point);
                }
            }
        }

        // --- and through each block ---------------------------------------
        let mut hexes = Vec::new();
        let mut blocks = Vec::new();
        let mut cells = Vec::new();
        for hex in &frames {
            // The three directions of the block, each the number its own
            // sheet carries: edge 0 runs along i, edge 3 along j, edge 8
            // up k.
            let n = [cuts(hex.edges[0]), cuts(hex.edges[3]), cuts(hex.edges[8])];
            let span = [n[0] + 1, n[1] + 1, n[2] + 1];
            let index = |i: u32, j: u32, k: u32| ((k * span[1] + j) * span[0] + i) as usize;
            let mut grid = vec![u32::MAX; (span[0] * span[1] * span[2]) as usize];

            // The six faces, each read on its own lattice and written onto
            // the block's. Nothing is placed here: this is where the
            // sharing happens, and all of it has been placed already.
            for (slot, corners) in crate::cells::HEX_FACES.iter().enumerate() {
                let quad = &quads[&hex.faces[slot]];
                let mine = corners.map(|c| hex.corners[c]);
                // Where the face's own four corners sit on the block's
                // lattice, from the corner table rather than from any
                // reasoning about which face this is.
                let whole = |c: usize| {
                    let t = CORNER_AT[c];
                    [t[0] * n[0], t[1] * n[1], t[2] * n[2]]
                };
                let (at0, at1, at3) = (whole(corners[0]), whole(corners[1]), whole(corners[3]));
                let (p1, p3) = (quad.span(mine[0], mine[1]), quad.span(mine[0], mine[3]));
                for p in 0..=p1 {
                    for q in 0..=p3 {
                        // Exact: a side of the face runs along one axis of
                        // the block, so one of the two deltas is zero and
                        // the other divides.
                        let ijk = [0, 1, 2].map(|k| {
                            let d1 = (at1[k] as i64 - at0[k] as i64) * i64::from(p) / i64::from(p1);
                            let d3 = (at3[k] as i64 - at0[k] as i64) * i64::from(q) / i64::from(p3);
                            (at0[k] as i64 + d1 + d3) as u32
                        });
                        let site = quad.of(mine[0], mine[1], mine[3], p, q);
                        grid[index(ijk[0], ijk[1], ijk[2])] = table.get(site);
                    }
                }
            }

            // The inside, from the six faces: the transfinite formula,
            // which is the faces less the edges they share in pairs plus
            // the corners those share in turn.
            let even = hex.edges.iter().all(|e| !graded.contains_key(e));
            // A share of the way along the block's edge in `slot`, `step`
            // from its corner nearer the block's origin.
            let edge_share = |slot: usize, d: usize, step: u32| {
                let [c0, c1] = crate::cells::HEX_EDGES[slot];
                let low = if CORNER_AT[c0][d] == 0 { c0 } else { c1 };
                let edge = hex.edges[slot];
                if first_end[&edge] == hex.corners[low] {
                    share(edge, step)
                } else {
                    1.0 - share(edge, n[d] - step)
                }
            };
            for k in 1..n[2] {
                for j in 1..n[1] {
                    for i in 1..n[0] {
                        let step = [i, j, k];
                        let even_w = [0, 1, 2].map(|d| f64::from(step[d]) / f64::from(n[d]));
                        // On a graded block, each way's share blended from
                        // its four edges that way, as far across as the
                        // point is the other two ways.
                        let w = if even {
                            even_w
                        } else {
                            [0, 1, 2].map(|d| {
                                let mut w = 0.0;
                                for (slot, [c0, c1]) in crate::cells::HEX_EDGES.iter().enumerate() {
                                    if CORNER_AT[*c0][d] == CORNER_AT[*c1][d] {
                                        continue;
                                    }
                                    let mut weight = 1.0;
                                    for o in (0..3).filter(|o| *o != d) {
                                        let t = even_w[o];
                                        weight *= if CORNER_AT[*c0][o] == 1 { t } else { 1.0 - t };
                                    }
                                    w += weight * edge_share(slot, d, step[d]);
                                }
                                w
                            })
                        };
                        // The transfinite formula over the block's boundary,
                        // of its points or of how far they were moved.
                        let blend = |p: &dyn Fn(u32, u32, u32) -> [f64; 3]| -> [f64; 3] {
                            let ends = |t: usize, at: u32| [(0, 1.0 - w[t]), (at, w[t])];
                            let mut point = [0.0; 3];
                            for (a, fa) in ends(0, n[0]) {
                                add(&mut point, p(a, j, k), fa);
                            }
                            for (b, fb) in ends(1, n[1]) {
                                add(&mut point, p(i, b, k), fb);
                            }
                            for (c, fc) in ends(2, n[2]) {
                                add(&mut point, p(i, j, c), fc);
                            }
                            for (a, fa) in ends(0, n[0]) {
                                for (b, fb) in ends(1, n[1]) {
                                    add(&mut point, p(a, b, k), -fa * fb);
                                }
                                for (c, fc) in ends(2, n[2]) {
                                    add(&mut point, p(a, j, c), -fa * fc);
                                }
                            }
                            for (b, fb) in ends(1, n[1]) {
                                for (c, fc) in ends(2, n[2]) {
                                    add(&mut point, p(i, b, c), -fb * fc);
                                }
                            }
                            for (a, fa) in ends(0, n[0]) {
                                for (b, fb) in ends(1, n[1]) {
                                    for (c, fc) in ends(2, n[2]) {
                                        add(&mut point, p(a, b, c), fa * fb * fc);
                                    }
                                }
                            }
                            point
                        };
                        let point = match through_block(hex.block, w) {
                            Some(mut point) => {
                                let moved = blend(&|a, b, c| shift[grid[index(a, b, c)] as usize]);
                                add(&mut point, moved, 1.0);
                                point
                            }
                            None => blend(&|a, b, c| table.points[grid[index(a, b, c)] as usize]),
                        };
                        grid[index(i, j, k)] = table.put(Site::Inside(hex.block, i, j, k), point);
                    }
                }
            }

            for k in 0..n[2] {
                for j in 0..n[1] {
                    for i in 0..n[0] {
                        hexes.push([
                            grid[index(i, j, k)],
                            grid[index(i + 1, j, k)],
                            grid[index(i + 1, j + 1, k)],
                            grid[index(i, j + 1, k)],
                            grid[index(i, j, k + 1)],
                            grid[index(i + 1, j, k + 1)],
                            grid[index(i + 1, j + 1, k + 1)],
                            grid[index(i, j + 1, k + 1)],
                        ]);
                        blocks.push(hex.block);
                        cells.push([i, j, k]);
                    }
                }
            }
        }

        // --- and on each face that bounds no block -----------------------
        //
        // Nothing has its quadrangles but the face itself: its points were
        // all placed above, with every other face's, and are read here off
        // its own lattice.
        let mut loose = Vec::new();
        let mut quad_faces = Vec::new();
        let mut quad_cells = Vec::new();
        for f in self.loose_faces() {
            let quad = &quads[&f];
            let (na, nb) = quad.extents;
            let at = |a: u32, b: u32| table.get(quad.site(a, b));
            for a in 0..na {
                for b in 0..nb {
                    loose.push([at(a, b), at(a + 1, b), at(a + 1, b + 1), at(a, b + 1)]);
                    quad_faces.push(f);
                    quad_cells.push([a, b]);
                }
            }
        }

        // What each node follows, by the same arithmetic that numbered
        // them: a corner's, an edge's or a face's classification for every
        // point of its run, and nothing through a block.
        let mut on: Vec<Option<On>> = vec![None; table.points.len()];
        let mut frozen = vec![false; table.points.len()];
        for (node, _) in &nodes {
            let at = table.number.corners[node] as usize;
            on[at] = self.node_class(*node);
            frozen[at] = self.is_frozen(*node);
        }
        for (edge, _, _, class) in &along {
            let start = table.number.along[edge] as usize;
            for k in 0..(cuts(*edge) - 1) as usize {
                on[start + k] = *class;
            }
        }
        for f in &faces {
            let (start, _) = table.number.across[f];
            let (na, nb) = quads[f].extents;
            let class = self.face_class(*f);
            for k in 0..((na - 1) * (nb - 1)) as usize {
                on[start as usize + k] = class;
            }
        }

        Mesh {
            points: table.points,
            on,
            frozen,
            hexes,
            blocks,
            cells,
            quads: loose,
            quad_faces,
            quad_cells,
        }
    }

    /// Smooth a mesh of this blocking: its nodes moved as the blocking's
    /// corners are by [`smooth`](Self::smooth), each hexahedron towards a
    /// cube, with the same energy, node by node
    /// ([`crate::smoothing::relax_locally`]).
    ///
    /// Every node moves but two kinds. A frozen corner stays: not moving is
    /// what frozen means. And a node on the outside of the mesh that
    /// follows nothing stays too — the outside of a mesh is the shape of
    /// the model, and with nothing to slide along, a node of it could only
    /// move by changing that shape. A node that follows something slides
    /// along it, `project` putting it back; one inside moves freely, block
    /// corners and the lines between blocks included.
    ///
    /// The blocking is not touched. Returns how far the furthest node went.
    pub fn smooth_mesh(
        &self,
        mesh: &mut Mesh,
        rounds: u32,
        share: f64,
        project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>,
    ) -> f64 {
        let mut smoothing = self.mesh_smoothing(mesh, rounds, share);
        while !smoothing.advance(&mut mesh.points, usize::MAX, &project) {}
        smoothing.furthest()
    }

    /// [`smooth_mesh`](Self::smooth_mesh), to be taken a slice at a time:
    /// what moves and how, set up, and nothing moved yet.
    pub fn mesh_smoothing(
        &self,
        mesh: &Mesh,
        rounds: u32,
        share: f64,
    ) -> crate::smoothing::MeshSmoothing {
        // Right-handed, every one: the mesher numbers each hexahedron the
        // way a scaled Jacobian reads it, so that a positive one is a sound
        // cell whatever way round its block's corners were numbered.
        let hexes: Vec<([usize; 8], f64)> = mesh
            .hexes
            .iter()
            .map(|h| (h.map(|n| n as usize), 1.0))
            .collect();
        let (skin, _) = mesh.skin();
        let mut outside = vec![false; mesh.points.len()];
        for quad in &skin {
            for n in quad {
                outside[*n as usize] = true;
            }
        }
        // The quadrangles of faces that bound no block are smoothed with
        // the hexahedra, towards squares. A sheet's rim is its outside, as
        // the skin is a solid's: a side that one quadrangle has and no
        // other — nor any hexahedron, whose skin it would then be on.
        let quads: Vec<[usize; 4]> = mesh.quads.iter().map(|q| q.map(|n| n as usize)).collect();
        let mut sides: HashMap<(usize, usize), u32> = HashMap::new();
        for q in &quads {
            for k in 0..4 {
                let (a, b) = (q[k], q[(k + 1) % 4]);
                *sides.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        for ((a, b), times) in sides {
            if times == 1 {
                outside[a] = true;
                outside[b] = true;
            }
        }
        // A node in no cell at all has nothing to be smoothed towards.
        let mut in_cell = vec![false; mesh.points.len()];
        for n in mesh
            .hexes
            .iter()
            .flatten()
            .chain(mesh.quads.iter().flatten())
        {
            in_cell[*n as usize] = true;
        }
        let movable: Vec<(usize, Option<On>)> = (0..mesh.points.len())
            .filter(|&n| in_cell[n] && !mesh.frozen[n] && (mesh.on[n].is_some() || !outside[n]))
            .map(|n| (n, mesh.on[n]))
            .collect();
        crate::smoothing::MeshSmoothing::new(&mesh.points, hexes, quads, &movable, rounds, share)
    }

    /// One face of the blocking, as a lattice.
    fn quad(&self, face: CellId, segments: &HashMap<CellId, u32>) -> Quad {
        let (corners, sides) = self.face_cells(face).expect("a face of the blocking");
        let edges = sides.map(|edge| {
            let n = *segments.get(&edge).unwrap_or(&1);
            // Which end the chain along it was counted from, by name.
            let (from, _) = self.edge_ends(edge).expect("a side of a face");
            (edge, from, n)
        });
        debug_assert_eq!(edges[0].2, edges[2].2, "a face's opposite sides disagree");
        debug_assert_eq!(edges[1].2, edges[3].2, "a face's opposite sides disagree");
        Quad {
            face,
            corners,
            edges,
            extents: (edges[0].2, edges[1].2),
        }
    }
}

/// One face of the blocking, as a lattice of its own.
///
/// `a` runs along the face's first side and `b` along its last, both read
/// from the face's own β₁ cycle — which is a property of the face rather
/// than of either block that has it, and so the same for both of them.
struct Quad {
    face: CellId,
    /// The four corners, in that cycle.
    corners: [CellId; 4],
    /// `edges[p]` joins corner `p` to corner `p + 1`: its name, the end its
    /// chain was counted from, and how many segments it has.
    edges: [(CellId, CellId, u32); 4],
    extents: (u32, u32),
}

impl Quad {
    /// How many steps there are between two adjacent corners.
    fn span(&self, from: CellId, to: CellId) -> u32 {
        let (a, b) = (self.find(from), self.find(to));
        // Adjacent either way round: the side between them is the one at
        // the lower of the two indices, give or take the wrap.
        if (a + 1) % 4 == b {
            self.edges[a].2
        } else {
            self.edges[b].2
        }
    }

    fn find(&self, corner: CellId) -> usize {
        self.corners
            .iter()
            .position(|c| *c == corner)
            .expect("a corner of this face")
    }

    /// The site of the lattice point `(a, b)`.
    fn site(&self, a: u32, b: u32) -> Site {
        let (na, nb) = self.extents;
        match (a, b) {
            (0, 0) => Site::Node(self.corners[0]),
            (_, 0) if a == na => Site::Node(self.corners[1]),
            _ if a == na && b == nb => Site::Node(self.corners[2]),
            (0, _) if b == nb => Site::Node(self.corners[3]),
            (_, 0) => self.along(0, a),
            _ if a == na => self.along(1, b),
            _ if b == nb => self.along(2, na - a),
            (0, _) => self.along(3, nb - b),
            _ => Site::Face(self.face, a, b),
        }
    }

    /// A point strictly inside a side, `step` along it from the corner the
    /// side starts at.
    fn along(&self, slot: usize, step: u32) -> Site {
        let (edge, from, n) = self.edges[slot];
        // The side runs corner `slot` → corner `slot + 1`; the chain along
        // it was counted from whichever end the map calls its first.
        let i = if self.corners[slot] == from {
            step
        } else {
            n - step
        };
        Site::Edge(edge, i)
    }

    /// The site of a point given in a **block's** frame: `p` steps from
    /// `c0` towards `c1`, and `q` steps towards `c3`.
    ///
    /// The two frames differ by a turn and possibly a reflection — the two
    /// blocks either side of a face see it wound opposite ways — and this
    /// is where that is undone, by the one thing both agree about: which
    /// corner is which.
    fn of(&self, c0: CellId, c1: CellId, c3: CellId, p: u32, q: u32) -> Site {
        let (na, nb) = self.extents;
        let corner = |k: usize| -> (i64, i64) {
            [
                (0, 0),
                (i64::from(na), 0),
                (i64::from(na), i64::from(nb)),
                (0, i64::from(nb)),
            ][k]
        };
        let (k0, k1, k3) = (
            corner(self.find(c0)),
            corner(self.find(c1)),
            corner(self.find(c3)),
        );
        let (p1, p3) = (self.span(c0, c1), self.span(c0, c3));
        // One of the two deltas is zero and the other is the whole side,
        // so both divisions are exact.
        let along =
            |from: i64, to: i64, step: u32, of: u32| (to - from) * i64::from(step) / i64::from(of);
        let a = k0.0 + along(k0.0, k1.0, p, p1) + along(k0.0, k3.0, q, p3);
        let b = k0.1 + along(k0.1, k1.1, p, p1) + along(k0.1, k3.1, q, p3);
        self.site(a as u32, b as u32)
    }
}
