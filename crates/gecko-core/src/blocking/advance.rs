//! A layer of blocks laid on a front, and the patterns that insert or merge
//! blocks where the front folds.
//!
//! The front is a set of faces on the outside of the blocking; each of its
//! nodes is told where to go, and a block rises from each face to where its
//! nodes went. Where two faces of the front meet at a sharp angle that is
//! not enough: the blocks either side of a convex fold open a gap, those
//! either side of a concave one crush into each other. Claire Roche's
//! thesis names the folds by the angle between the two faces' normals,
//! oriented outwards:
//!
//! | angle        | convex   | concave |
//! | ------------ | -------- | ------- |
//! | < 45°        | side     | side    |
//! | [45°, 135°)  | corner   | end     |
//! | ≥ 135°       | reversal | reversal |
//!
//! and lays a pattern on each: a **corner** gets a block of its own in the
//! gap, standing on the edge; an **end** merges the two faces into one
//! block; a **reversal**, the front turning right back, gets two. An edge
//! of the front is laid that way only on a **path** of edges of its kind
//! whose ends a node pattern can take, or on a closed **loop** — the rim of
//! a cylinder, a groove round a body, the edge of a plate. The node
//! patterns here are where three folds of one kind meet: the corner of a
//! box seen from outside, three corners, which gets a block of its own
//! between the three edges' blocks; and seen from inside, three ends,
//! whose three faces make one block. Where two corners meet an end — the
//! inside edge of an L, at the top and the bottom of it — one block fills
//! the corner between them and the end's block, as GMDS's
//! `PatternNode2Corner1End` does. Where a corner meets two ends — the foot
//! of a box's upright edge standing on a plate — one block stands on the
//! middle of the three faces of the plate between the ends, up to the
//! corner's far node, as `PatternNode1Corner2End` does. Where two corners
//! meet two ends in turn — where two bars cross, one laid on the other —
//! two blocks fill the valley between the corners, as
//! `PatternNode2Corner2End` does. Where three corners meet three ends — a
//! tower in the inside corner of an L — one block fills the corner between
//! the three corners' edges, as `PatternNode3Corner3End` does. Where two
//! corners meet a reversal — the top of a sharp edge — the node is split as
//! along both, and two blocks close the tip, as
//! `PatternNode2Corner1Reversal` does; where two ends meet one — its root,
//! on a body — two blocks stand on the body beside it, up to the
//! reversal's next node, as `PatternNode2End1Reversal` does. Where folds
//! meet in any other mix nothing is laid.

use super::*;

/// How the front folds at one of its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fold {
    /// Not folded enough to matter.
    Side,
    /// Convex, between 45° and 135°: a block inserted in the gap.
    Corner,
    /// Concave, between 45° and 135°: two faces merged into one block.
    End,
    /// Turned right back, 135° or more: two blocks inserted round it.
    Reversal,
}

/// Where a pattern's node goes: from a node of the front, along a way of
/// its own, to the layer's level.
pub type Toward<'a> = &'a dyn Fn([f64; 3], [f64; 3]) -> Option<[f64; 3]>;

/// What a layer did.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    /// The next front: the faces of the new blocks that no block is on the
    /// other side of.
    pub outer: Vec<CellId>,
    /// Each loop a pattern was laid along: how the front folds there, and
    /// how many edges it has.
    pub loops: Vec<(Fold, usize)>,
    /// Each set of paths laid between nodes where three of them meet: how
    /// the front folds there, how many edges, and how many such nodes.
    pub meets: Vec<(Fold, usize, usize)>,
    /// Each set of folds of different kinds laid together: how many edges,
    /// and at how many nodes two corners meet an end, a corner two ends,
    /// two corners two ends, three corners three ends, two corners a
    /// reversal, and two ends a reversal.
    pub mixed: Vec<(usize, [usize; 6])>,
}

/// Where a node of the new layer comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Made {
    /// Where the node of the front was told to go.
    Ideal(NodeId),
    /// A node of a loop, out along the faces on one side of it.
    Side(NodeId, u8),
    /// A corner's node, out between two of its sides, the lower first.
    Diagonal(NodeId, u8, u8),
    /// Where three corners meet, the node out between all three sides.
    Apex(NodeId),
    /// A reversal's node between one side and the middle.
    Between(NodeId, u8),
    /// A reversal's node in the middle, straight out of the fold.
    Middle(NodeId),
    /// Where two corners meet an end, the node out between the corners'
    /// sides and away from the end: the diagonal both corners share.
    Mixed(NodeId),
    /// Where three corners meet three ends, the node over each end, out
    /// between the two corners either side of it.
    Notch(NodeId, u8),
    /// Where two corners meet a reversal, the node out over each of the
    /// reversal's faces, between the corners' face and straight out.
    Cap(NodeId, u8),
}

/// A node where two corners meet an end, and what its block stands on: the
/// far nodes of its two corner edges, each with the face of that edge on
/// the side away from the end, and the one on the end's side.
#[derive(Clone, Debug)]
struct Meeting {
    node: NodeId,
    corners: [NodeId; 2],
    tops: [usize; 2],
    walls: [usize; 2],
}

/// A node where a corner meets two ends — the foot of a fin's edge on a
/// plate, the corner of a box standing on one — and what its block stands
/// on: the middle of the three faces between the two ends, its corners
/// beside and across from the node, and the far node of the corner edge,
/// which the block rises to; the two faces between the corner and the
/// ends, which the ends' blocks eat; and the faces between the ends.
#[derive(Clone, Debug)]
struct Foot {
    node: NodeId,
    /// The middle face's corners: beside the node towards the first end,
    /// across from it, and beside it towards the second.
    beside: [NodeId; 3],
    /// The corner edge's far node.
    up: NodeId,
    /// The faces between the corner and each end.
    walls: [usize; 2],
    /// The three faces between the ends, the middle one second.
    floor: [usize; 3],
}

/// A node where two corners meet two ends, each corner between the two
/// ends — where two bars cross, one laid on the other, at the corners of
/// the square they touch on — and its two blocks, which share the face
/// from the node over to where it goes between the corners' far nodes.
/// Round the node: corner 0, a side of two faces, end 1, a side of one,
/// corner 1, a side of two, end 0, a side of one.
#[derive(Clone, Debug)]
struct Valley {
    node: NodeId,
    /// The corners' far nodes.
    up: [NodeId; 2],
    /// Each corner's face alone on its side, between it and its end.
    single: [usize; 2],
    /// Each corner's face on a side of two, which its block stands on.
    pair: [usize; 2],
    /// That face's corners: beside the node, off the corner, and across.
    beside: [[NodeId; 2]; 2],
}

/// A node where three corners meet three ends, in turn round it — a tower
/// standing in the inside corner of an L — and its block, filling the
/// corner between the three corners' edges: the node, their far nodes,
/// one node over each end between the two corners either side of it, and
/// where the node goes.
#[derive(Clone, Debug)]
struct Notch {
    node: NodeId,
    /// The corners' far nodes.
    up: [NodeId; 3],
    /// Each end: its far node, and the two corners either side of it, by
    /// their place in `up`, each with its face between it and the end.
    ends: [(NodeId, [(usize, usize); 2]); 3],
}

/// The pattern laid round one node of a loop.
#[derive(Clone, Debug)]
struct Round {
    fold: Fold,
    /// Which side of the folds each face round the node is on.
    side: HashMap<usize, u8>,
    /// Each side's normal: two of them on a path, three where three paths
    /// meet.
    normals: Vec<[f64; 3]>,
    /// Where two corners meet a reversal — the tip of a sharp edge — the
    /// sides of the reversal's two faces, and of the face between the
    /// corners.
    tip: Option<[u8; 3]>,
}

/// A node where a reversal meets two ends — the root of a sharp edge
/// standing on a body, where the edge's two faces come down onto it — and
/// its two blocks, which share the face from the reversal's far node down
/// to the node and out to the node beside it on the body, between the
/// ends.
#[derive(Clone, Debug)]
struct Root {
    node: NodeId,
    /// The reversal's far node.
    up: NodeId,
    /// The reversal's two faces, each on an end.
    flanks: [usize; 2],
    /// Each end's face on the body.
    floors: [usize; 2],
    /// The two faces of the body beyond those, each standing a block.
    beyond: [usize; 2],
    /// The node of the body between the two faces beyond, beside the node.
    middle: NodeId,
    /// For each face beyond: its node beside the node on its floor's side,
    /// and the one across.
    sides: [[NodeId; 2]; 2],
}

/// The front as faces, wound outwards, and how they meet.
struct Front {
    windings: Vec<[NodeId; 4]>,
    normals: Vec<[f64; 3]>,
    centres: Vec<[f64; 3]>,
    edge_faces: BTreeMap<[NodeId; 2], Vec<usize>>,
    node_faces: BTreeMap<NodeId, Vec<usize>>,
}

fn pair(a: NodeId, b: NodeId) -> [NodeId; 2] {
    if a < b {
        [a, b]
    } else {
        [b, a]
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let n = dot(v, v).sqrt();
    (n > 1e-12).then(|| v.map(|x| x / n))
}

fn sum(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Six times the volume of a hexahedron, by tetrahedra from its centre to
/// its faces, which [`HEX_FACES`] winds outwards.
fn volume(p: [[f64; 3]; 8]) -> f64 {
    let mut c = [0.0; 3];
    for q in p {
        for k in 0..3 {
            c[k] += q[k] / 8.0;
        }
    }
    let mut v = 0.0;
    for face in HEX_FACES {
        let [a, b, d, e] = face.map(|k| p[k]);
        for (x, y, z) in [(a, b, d), (a, d, e)] {
            let u = [0, 1, 2].map(|k| x[k] - c[k]);
            let w = [0, 1, 2].map(|k| y[k] - c[k]);
            let t = [0, 1, 2].map(|k| z[k] - c[k]);
            v += u[0] * (w[1] * t[2] - w[2] * t[1]) - u[1] * (w[0] * t[2] - w[2] * t[0])
                + u[2] * (w[0] * t[1] - w[1] * t[0]);
        }
    }
    v
}

impl Front {
    fn other_face(&self, edge: [NodeId; 2], face: usize) -> Option<usize> {
        let faces = self.edge_faces.get(&pair(edge[0], edge[1]))?;
        (faces.len() == 2).then(|| if faces[0] == face { faces[1] } else { faces[0] })
    }

    /// The two nodes beside `node` in a face.
    fn beside(&self, face: usize, node: NodeId) -> [NodeId; 2] {
        let w = self.windings[face];
        let k = w.iter().position(|n| *n == node).expect("in the face");
        [w[(k + 3) % 4], w[(k + 1) % 4]]
    }

    /// How the front folds at an edge: by the angle between the normals of
    /// its two faces, and whether each face's centre is behind the other.
    fn fold(&self, edge: [NodeId; 2], at: &impl Fn(NodeId) -> [f64; 3]) -> Fold {
        let Some(faces) = self.edge_faces.get(&edge) else {
            return Fold::Side;
        };
        if faces.len() != 2 {
            return Fold::Side;
        }
        let (f, g) = (faces[0], faces[1]);
        let (n, m) = (self.normals[f], self.normals[g]);
        let angle = dot(n, m).clamp(-1.0, 1.0).acos().to_degrees();
        if angle < 45.0 {
            return Fold::Side;
        }
        if angle >= 135.0 {
            return Fold::Reversal;
        }
        let (p, q) = (at(edge[0]), at(edge[1]));
        let middle = [0, 1, 2].map(|k| 0.5 * (p[k] + q[k]));
        let towards = |face: usize| {
            unit([0, 1, 2].map(|k| self.centres[face][k] - middle[k])).unwrap_or([0.0; 3])
        };
        // Convex: each face lies behind the other's normal.
        if dot(towards(f), m) <= 0.0 && dot(towards(g), n) <= 0.0 {
            Fold::Corner
        } else {
            Fold::End
        }
    }

    /// The faces round `node` on each side of the folded edges through
    /// it, `cut`: neighbours across an edge at the node are on the same
    /// side unless the edge is cut. There are as many sides as cuts, and
    /// each cut has a side either way — or the front is not plain there.
    fn sides(&self, node: NodeId, cut: &[[NodeId; 2]]) -> Option<HashMap<usize, u8>> {
        let round = self.node_faces.get(&node)?;
        let mut side: HashMap<usize, u8> = HashMap::new();
        let mut label = 0u8;
        for start in round {
            if side.contains_key(start) {
                continue;
            }
            let mut stack = vec![*start];
            side.insert(*start, label);
            while let Some(face) = stack.pop() {
                for other in self.beside(face, node) {
                    let edge = pair(node, other);
                    if cut.contains(&edge) {
                        continue;
                    }
                    if let Some(next) = self.other_face(edge, face) {
                        if let std::collections::hash_map::Entry::Vacant(e) = side.entry(next) {
                            e.insert(label);
                            stack.push(next);
                        }
                    }
                }
            }
            label += 1;
        }
        if label as usize != cut.len() {
            return None;
        }
        for edge in cut {
            let faces = self.edge_faces.get(edge)?;
            if faces.len() != 2 || side.get(&faces[0])? == side.get(&faces[1])? {
                return None;
            }
        }
        Some(side)
    }

    /// The corner of a face across from `node`, between two nodes beside
    /// it.
    fn across(&self, node: NodeId, between: [NodeId; 2]) -> Option<NodeId> {
        self.node_faces.get(&node)?.iter().find_map(|face| {
            let [x, y] = self.beside(*face, node);
            ((x == between[0] && y == between[1]) || (x == between[1] && y == between[0])).then(
                || {
                    let w = self.windings[*face];
                    let k = w.iter().position(|n| *n == node).expect("in the face");
                    w[(k + 2) % 4]
                },
            )
        })
    }
}

/// The diagonal node between two sides of a node, named the one way.
fn diagonal(node: NodeId, s: u8, t: u8) -> Made {
    Made::Diagonal(node, s.min(t), s.max(t))
}

impl Blocking {
    /// Lay a layer of blocks on a front: a block on every face, each node
    /// going where `to` says, and — when `toward` is given — the patterns of
    /// the loops where the front folds, their nodes put where `toward` says
    /// from a node of the front along a direction.
    ///
    /// The faces are wound so that each one's normal points where its nodes
    /// go, whichever way they were wound before; a face with a block on
    /// either side is refused, being inside.
    pub fn lay_folding_layer(
        &mut self,
        front: &[CellId],
        to: impl Fn(CellId, [f64; 3]) -> Option<[f64; 3]>,
        toward: Option<Toward<'_>>,
    ) -> Result<Laid, BlockingError> {
        if front.is_empty() {
            return Err(BlockingError::EmptyPatch);
        }
        let mut sides: Vec<(FaceId, [NodeId; 4])> = Vec::new();
        for name in front {
            let id = self
                .face_at(*name)
                .ok_or(BlockingError::NoSuchFace(*name))?;
            if sides.iter().any(|(f, _)| *f == id) {
                continue;
            }
            let face = self.faces.get(id).expect("live");
            let winding = match face.sides {
                [Some(_), Some(_)] => return Err(BlockingError::NotOnTheSurface(*name)),
                // A block's face, wound outward from it: the only way it
                // can go.
                [Some(side), None] | [None, Some(side)] => {
                    let block = self.block_name(side.block);
                    self.free_side(*name, block)?.1
                }
                [None, None] => face.nodes,
            };
            sides.push((id, winding));
        }
        // Where each node goes, asked once.
        let mut going: BTreeMap<NodeId, [f64; 3]> = BTreeMap::new();
        for (_, winding) in &sides {
            for node in winding {
                if going.contains_key(node) {
                    continue;
                }
                let at = self.nodes.get(*node).expect("live").at;
                let name = self.node_name(*node);
                let there = to(name, at).ok_or(BlockingError::NoWayOut(name))?;
                going.insert(*node, there);
            }
        }
        let at = |n: NodeId| self.nodes.get(n).expect("live").at;
        // Each face wound so that its normal points where its nodes go.
        let mut shape = Front {
            windings: Vec::with_capacity(sides.len()),
            normals: Vec::with_capacity(sides.len()),
            centres: Vec::with_capacity(sides.len()),
            edge_faces: BTreeMap::new(),
            node_faces: BTreeMap::new(),
        };
        for (_, winding) in sides.iter_mut() {
            let points = winding.map(at);
            let mut normal = quad_normal(points);
            let mut way = [0.0; 3];
            for (n, p) in winding.iter().zip(points) {
                let q = going[n];
                for k in 0..3 {
                    way[k] += q[k] - p[k];
                }
            }
            if dot(normal, way) < 0.0 {
                *winding = [winding[0], winding[3], winding[2], winding[1]];
                normal = normal.map(|x| -x);
            }
            let i = shape.windings.len();
            shape.windings.push(*winding);
            shape.normals.push(unit(normal).unwrap_or([0.0; 3]));
            shape
                .centres
                .push([0, 1, 2].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / 4.0));
            for k in 0..4 {
                let edge = pair(winding[k], winding[(k + 1) % 4]);
                shape.edge_faces.entry(edge).or_default().push(i);
                shape.node_faces.entry(winding[k]).or_default().push(i);
            }
        }

        let Plan {
            loops,
            meets,
            rounds,
            moved,
            patterns,
            apexes,
            eaten,
            mixed,
            meetings,
            feet,
            valleys,
            notches,
            roots,
        } = if toward.is_some() {
            plan_folds(&shape, &at)
        } else {
            Plan::default()
        };
        let mut laid = Laid {
            outer: Vec::new(),
            loops,
            meets,
            mixed,
        };
        // Where two corners meet an end, the first nodes of the corners
        // take the end's node for their side along it, and share one
        // diagonal: names of the nodes made for them.
        let mut alias: BTreeMap<Made, Made> = BTreeMap::new();
        let met: BTreeMap<NodeId, usize> = meetings
            .iter()
            .enumerate()
            .map(|(i, m)| (m.node, i))
            .collect();
        for m in &meetings {
            for k in 0..2 {
                let round = &rounds[&m.corners[k]];
                let wall = round.side[&m.walls[k]];
                alias.insert(Made::Side(m.corners[k], wall), Made::Ideal(m.node));
                alias.insert(diagonal(m.corners[k], 0, 1), Made::Mixed(m.node));
            }
        }
        // Where a node's block rises to: where it goes, or where the node
        // an end moved it onto does.
        let source = |node: NodeId| *moved.get(&node).unwrap_or(&node);
        let ideal = |node: NodeId| Made::Ideal(source(node));
        // Where a corner meets two ends, the corner's far node starts its
        // path with the foot's block's top: its side along each wall where
        // the middle face's corner beside the node on that wall's end goes,
        // its diagonal where the corner across goes.
        for foot in &feet {
            let round = &rounds[&foot.up];
            let [n1, n2, n3] = foot.beside;
            alias.insert(Made::Side(foot.up, round.side[&foot.walls[0]]), ideal(n1));
            alias.insert(Made::Side(foot.up, round.side[&foot.walls[1]]), ideal(n3));
            alias.insert(diagonal(foot.up, 0, 1), ideal(n2));
        }
        // Where two corners meet two ends, each corner's far node starts
        // its path with the top of the block on the other corner's face:
        // along its own face of two, where the node goes; along its face
        // alone, where the other block's node beside the node goes; its
        // diagonal, where the node across goes.
        for valley in &valleys {
            for k in 0..2 {
                let (up, other) = (valley.up[k], 1 - k);
                let round = &rounds[&up];
                let [beside, across] = valley.beside[other];
                alias.insert(
                    Made::Side(up, round.side[&valley.pair[k]]),
                    ideal(valley.node),
                );
                alias.insert(Made::Side(up, round.side[&valley.single[k]]), ideal(beside));
                alias.insert(diagonal(up, 0, 1), ideal(across));
            }
        }
        // Where three corners meet three ends, each corner's far node starts
        // its path with the top of the notch's block: its side along each
        // of its faces where the node over that face's end goes, its
        // diagonal where the node goes.
        for notch in &notches {
            for (j, (_, sides)) in notch.ends.iter().enumerate() {
                for (k, face) in sides {
                    let up = notch.up[*k];
                    let round = &rounds[&up];
                    alias.insert(
                        Made::Side(up, round.side[face]),
                        Made::Notch(notch.node, j as u8),
                    );
                }
            }
            for up in notch.up {
                alias.insert(diagonal(up, 0, 1), ideal(notch.node));
            }
        }
        // Where two ends meet a reversal, the reversal's far node starts its
        // path with the top of the root's blocks: its side along each face
        // where the node beside the root on that face's floor goes, its
        // node between that side and the middle where the node across goes,
        // and its middle where the node between the two goes.
        for root in &roots {
            let round = &rounds[&root.up];
            for k in 0..2 {
                let label = round.side[&root.flanks[k]];
                let [beside, across] = root.sides[k];
                alias.insert(Made::Side(root.up, label), ideal(beside));
                alias.insert(Made::Between(root.up, label), ideal(across));
            }
            alias.insert(Made::Middle(root.up), ideal(root.middle));
        }
        // Over a notch's node, each end's block has the node over that end.
        let notched: BTreeMap<(NodeId, NodeId), Made> = notches
            .iter()
            .flat_map(|n| {
                n.ends
                    .iter()
                    .enumerate()
                    .map(move |(j, (far, _))| ((n.node, *far), Made::Notch(n.node, j as u8)))
            })
            .collect();
        let named = |m: Made| *alias.get(&m).unwrap_or(&m);
        let footed: BTreeMap<NodeId, &Foot> = feet.iter().map(|f| (f.node, f)).collect();
        // The faces at a mixed node an end's block takes its node over the
        // node from: an end's face with no corner on it, whose node beside
        // the node is where a pattern's block has a corner.
        let floors: BTreeMap<NodeId, Vec<usize>> = feet
            .iter()
            .map(|f| (f.node, vec![f.floor[0], f.floor[2]]))
            .chain(roots.iter().map(|r| (r.node, r.floors.to_vec())))
            .chain(valleys.iter().map(|v| {
                let others = |k: usize| {
                    shape.node_faces[&v.node]
                        .iter()
                        .copied()
                        .find(|g| {
                            *g != v.pair[k] && shape.beside(*g, v.node).contains(&v.beside[k][0])
                        })
                        .expect("planned")
                };
                (v.node, vec![others(0), others(1)])
            }))
            .collect();

        // Where every node of the new layer goes, made in the order of what
        // it is made from, so that two sessions laying the same layer name
        // its nodes the same.
        let mut wanted: BTreeMap<Made, [f64; 3]> = BTreeMap::new();
        let next = |face: usize, node: NodeId| -> Made {
            if met.contains_key(&node) {
                return Made::Side(node, 0);
            }
            if let Some(round) = rounds.get(&node) {
                return named(Made::Side(node, round.side[&face]));
            }
            ideal(node)
        };
        for (i, winding) in shape.windings.iter().enumerate() {
            if eaten.contains(&i) {
                continue;
            }
            for node in winding {
                if let Made::Ideal(from) = next(i, *node) {
                    wanted.insert(Made::Ideal(from), going[&from]);
                }
            }
        }
        for (fold, edge, _) in &patterns {
            if *fold == Fold::End {
                for node in edge {
                    // A foot rises nowhere of its own, nor a root.
                    if footed.contains_key(node) || roots.iter().any(|r| r.node == *node) {
                        continue;
                    }
                    let from = source(*node);
                    wanted.insert(Made::Ideal(from), going[&from]);
                }
            }
        }
        for foot in &feet {
            for n in foot.beside {
                let from = source(n);
                wanted.insert(Made::Ideal(from), going[&from]);
            }
        }
        for root in &roots {
            for n in std::iter::once(root.middle).chain(root.sides.into_iter().flatten()) {
                let from = source(n);
                wanted.insert(Made::Ideal(from), going[&from]);
            }
        }
        for valley in &valleys {
            for n in std::iter::once(valley.node).chain(valley.beside.into_iter().flatten()) {
                let from = source(n);
                wanted.insert(Made::Ideal(from), going[&from]);
            }
        }
        for (fold, node, _) in &apexes {
            if *fold == Fold::End {
                wanted.insert(Made::Ideal(*node), going[node]);
            }
        }
        if let Some(toward) = toward {
            for (node, round) in &rounds {
                let p = at(*node);
                let normals = &round.normals;
                let mut put = |made: Made, way: [f64; 3]| -> Result<(), BlockingError> {
                    if alias.contains_key(&made) {
                        return Ok(());
                    }
                    let there =
                        toward(p, way).ok_or(BlockingError::NoWayOut(self.node_name(*node)))?;
                    wanted.insert(made, there);
                    Ok(())
                };
                for (label, normal) in normals.iter().enumerate() {
                    put(Made::Side(*node, label as u8), *normal)?;
                }
                match round.fold {
                    Fold::Corner => {
                        for s in 0..normals.len() {
                            for t in s + 1..normals.len() {
                                let way = sum(normals[s], normals[t]);
                                put(diagonal(*node, s as u8, t as u8), way)?;
                            }
                        }
                        if normals.len() == 3 {
                            let way = sum(sum(normals[0], normals[1]), normals[2]);
                            put(Made::Apex(*node), way)?;
                        }
                    }
                    Fold::Side => {
                        // Two corners and a reversal: the reversal's middle
                        // and its nodes between, as along it; each corner's
                        // diagonal; and the nodes the tip's two blocks
                        // close on, out over the corners' face.
                        let [ra, rb, c] = round.tip.expect("a tip");
                        let (a, b, n) = (
                            normals[ra as usize],
                            normals[rb as usize],
                            normals[c as usize],
                        );
                        let out = unit(sum(a, b)).unwrap_or_else(|| {
                            unit([0, 1, 2].map(|k| going[node][k] - p[k])).unwrap_or(n)
                        });
                        put(Made::Middle(*node), out)?;
                        put(Made::Between(*node, ra), sum(out, a))?;
                        put(Made::Between(*node, rb), sum(out, b))?;
                        put(diagonal(*node, ra, c), sum(n, a))?;
                        put(diagonal(*node, rb, c), sum(n, b))?;
                        put(Made::Apex(*node), sum(out, n))?;
                        put(Made::Cap(*node, ra), sum(sum(n, out), a))?;
                        put(Made::Cap(*node, rb), sum(sum(n, out), b))?;
                    }
                    Fold::Reversal => {
                        let [a, b] = [normals[0], normals[1]];
                        // Straight out of the fold, which is in its plane:
                        // the two normals all but cancel, and what is left
                        // of them is the way out — or where the node was
                        // going, if nothing is.
                        let out = unit(sum(a, b))
                            .unwrap_or_else(|| [0, 1, 2].map(|k| going[node][k] - p[k]));
                        put(Made::Middle(*node), out)?;
                        let out = unit(out).unwrap_or([0.0; 3]);
                        put(Made::Between(*node, 0), sum(out, a))?;
                        put(Made::Between(*node, 1), sum(out, b))?;
                    }
                    _ => {}
                }
            }
            // Where two corners meet an end: the end's node, out between
            // the corners; the node out over the faces away from the end;
            // and the corners' shared diagonal over the end's node.
            for m in &meetings {
                let v = m.node;
                let p = at(v);
                let mut up = [0.0; 3];
                for face in &shape.node_faces[&v] {
                    if !m.walls.contains(face) {
                        up = sum(up, shape.normals[*face]);
                    }
                }
                let up = unit(up).unwrap_or([0.0; 3]);
                let mut along = [0.0; 3];
                for c in m.corners {
                    let q = at(c);
                    along = sum(
                        along,
                        unit([0, 1, 2].map(|k| q[k] - p[k])).unwrap_or([0.0; 3]),
                    );
                }
                let along = unit(along).unwrap_or([0.0; 3]);
                let no_way = || BlockingError::NoWayOut(self.node_name(v));
                // The end's node out between the two corners, not along the
                // field: at the inside of a fold the field runs up its
                // middle, and the end's block would lean over the corners'.
                let end = toward(p, along).ok_or_else(no_way)?;
                let over = toward(p, up).ok_or_else(no_way)?;
                wanted.insert(Made::Ideal(v), end);
                wanted.insert(Made::Side(v, 0), over);
                // Over the end's node as the node over `v` is over `v`: the
                // block is a prism of its bottom, which a diagonal reaching
                // the level on its own would lean back from.
                wanted.insert(Made::Mixed(v), [0, 1, 2].map(|k| over[k] + end[k] - p[k]));
            }
            // Where three corners meet three ends: over each end, out
            // between the two corners either side of it and where the node
            // goes — the corner of a box seen from inside, cut off.
            for notch in &notches {
                let v = notch.node;
                let p = at(v);
                let to = |q: [f64; 3]| unit([0, 1, 2].map(|k| q[k] - p[k])).unwrap_or([0.0; 3]);
                let goes = to(going[&source(v)]);
                for (j, (_, sides)) in notch.ends.iter().enumerate() {
                    let way = sum(
                        sum(to(at(notch.up[sides[0].0])), to(at(notch.up[sides[1].0]))),
                        goes,
                    );
                    let there = toward(p, way).ok_or(BlockingError::NoWayOut(self.node_name(v)))?;
                    wanted.insert(Made::Notch(v, j as u8), there);
                }
            }
        }

        let mark = self.corner_mark();
        let mut made: HashMap<Made, NodeId> = HashMap::new();
        for (what, there) in &wanted {
            let born = self.nodes.handed_out();
            let id = self.nodes.insert(Node {
                at: *there,
                // A node raised off the model follows nothing: it is not on
                // the boundary any more.
                on: None,
                frozen: false,
                born,
            });
            made.insert(*what, id);
        }

        let mut known = self.known();
        let mut blocks = Vec::new();
        for (i, winding) in shape.windings.iter().enumerate() {
            if eaten.contains(&i) {
                continue;
            }
            // The block's own bottom is this face wound the other way: what
            // is outside the face is inside the block growing out of it.
            let base = [winding[3], winding[0], winding[1], winding[2]];
            let top = base.map(|n| made[&next(i, n)]);
            let corners = [
                base[0], base[1], base[2], base[3], top[0], top[1], top[2], top[3],
            ];
            blocks.push(self.emplace_block(corners, &mut known)?);
        }
        let made: HashMap<Made, NodeId> = {
            let mut all = made;
            for (from, to) in &alias {
                if let Some(id) = all.get(to).copied() {
                    all.insert(*from, id);
                }
            }
            all
        };
        for (fold, [a, b], [f, g]) in &patterns {
            let (a, b, f, g) = (*a, *b, *f, *g);
            let hexes: Vec<[NodeId; 8]> = match fold {
                Fold::Corner => {
                    let (fa, ga) = (rounds[&a].side[&f], rounds[&a].side[&g]);
                    let (fb, gb) = (rounds[&b].side[&f], rounds[&b].side[&g]);
                    vec![[
                        a,
                        made[&Made::Side(a, fa)],
                        made[&diagonal(a, fa, ga)],
                        made[&Made::Side(a, ga)],
                        b,
                        made[&Made::Side(b, fb)],
                        made[&diagonal(b, fb, gb)],
                        made[&Made::Side(b, gb)],
                    ]]
                }
                Fold::Reversal => {
                    let (sa, sb) = (rounds[&a].side[&f], rounds[&b].side[&f]);
                    let (ga, gb) = (rounds[&a].side[&g], rounds[&b].side[&g]);
                    let middle = [made[&Made::Middle(a)], made[&Made::Middle(b)]];
                    [(sa, sb), (ga, gb)]
                        .into_iter()
                        .map(|(sa, sb)| {
                            [
                                a,
                                b,
                                middle[1],
                                middle[0],
                                made[&Made::Side(a, sa)],
                                made[&Made::Side(b, sb)],
                                made[&Made::Between(b, sb)],
                                made[&Made::Between(a, sa)],
                            ]
                        })
                        .collect()
                }
                Fold::End => {
                    let off = |face: usize, node: NodeId, along: NodeId| {
                        let [x, y] = shape.beside(face, node);
                        if x == along {
                            y
                        } else {
                            x
                        }
                    };
                    // Over an end's node, where it goes; over a foot, where
                    // the node beside it on the floor goes — the corner of
                    // the foot's block.
                    let over = |node: NodeId, along: NodeId| {
                        if let Some(m) = notched.get(&(node, along)) {
                            return made[m];
                        }
                        match floors.get(&node) {
                            Some(floor) => {
                                let floor = if floor.contains(&f) { f } else { g };
                                made[&ideal(off(floor, node, along))]
                            }
                            None => made[&ideal(node)],
                        }
                    };
                    vec![[
                        a,
                        off(f, a, b),
                        over(a, b),
                        off(g, a, b),
                        b,
                        off(f, b, a),
                        over(b, a),
                        off(g, b, a),
                    ]]
                }
                Fold::Side => Vec::new(),
            };
            for hex in hexes {
                let hex = self.oriented(hex, &known);
                blocks.push(self.emplace_block(hex, &mut known)?);
            }
        }
        // Where three folds meet: a block between the three edges' blocks
        // of a corner, or the three faces of an end made one block.
        for (fold, v, [e0, e1, e2]) in &apexes {
            let (v, e0, e1, e2) = (*v, *e0, *e1, *e2);
            let c = |x: NodeId, y: NodeId| shape.across(v, [x, y]).expect("planned");
            let hex = match fold {
                Fold::Corner => {
                    let side = |l: u8| made[&Made::Side(v, l)];
                    let diag = |s: u8, t: u8| made[&diagonal(v, s, t)];
                    [
                        v,
                        side(0),
                        diag(0, 1),
                        side(1),
                        side(2),
                        diag(0, 2),
                        made[&Made::Apex(v)],
                        diag(1, 2),
                    ]
                }
                _ => [
                    v,
                    e0,
                    c(e0, e1),
                    e1,
                    e2,
                    c(e0, e2),
                    made[&Made::Ideal(v)],
                    c(e1, e2),
                ],
            };
            let hex = self.oriented(hex, &known);
            blocks.push(self.emplace_block(hex, &mut known)?);
        }
        // Where two corners meet an end: the block on the end's block, in
        // the corner between the two corners' first blocks.
        for m in &meetings {
            let v = m.node;
            let [c0, c1] = m.corners;
            let side = |c: NodeId, k: usize| made[&Made::Side(c, rounds[&c].side[&m.tops[k]])];
            let hex = [
                v,
                c0,
                made[&Made::Ideal(v)],
                c1,
                made[&Made::Side(v, 0)],
                side(c0, 0),
                made[&Made::Mixed(v)],
                side(c1, 1),
            ];
            let hex = self.oriented(hex, &known);
            blocks.push(self.emplace_block(hex, &mut known)?);
        }

        // Where a corner meets two ends: the block on the middle face
        // between the ends, up to the corner's far node and where the
        // face's other corners go.
        for foot in &feet {
            let [n1, n2, n3] = foot.beside;
            let hex = [
                foot.node,
                n1,
                n2,
                n3,
                foot.up,
                made[&ideal(n1)],
                made[&ideal(n2)],
                made[&ideal(n3)],
            ];
            let hex = self.oriented(hex, &known);
            blocks.push(self.emplace_block(hex, &mut known)?);
        }

        // Where two corners meet two ends: a block on each corner's face of
        // two, the two sharing the face from the node to where it goes,
        // between the corners' far nodes.
        for valley in &valleys {
            let v = valley.node;
            let [c0, c1] = valley.up;
            let [[a1, a2], [b1, b2]] = valley.beside;
            let up = made[&ideal(v)];
            for hex in [
                [v, c0, up, c1, a1, a2, made[&ideal(a2)], made[&ideal(a1)]],
                [v, c0, up, c1, b1, made[&ideal(b1)], made[&ideal(b2)], b2],
            ] {
                let hex = self.oriented(hex, &known);
                blocks.push(self.emplace_block(hex, &mut known)?);
            }
        }

        // Where two corners meet a reversal: a block over each of the
        // reversal's faces, the two sharing the face from the node out to
        // the middle and over the corners' face.
        for (v, round) in &rounds {
            let Some([ra, rb, c]) = round.tip else {
                continue;
            };
            let v = *v;
            for r in [ra, rb] {
                let hex = [
                    v,
                    made[&Made::Side(v, c)],
                    made[&Made::Apex(v)],
                    made[&Made::Middle(v)],
                    made[&Made::Side(v, r)],
                    made[&diagonal(v, r, c)],
                    made[&Made::Cap(v, r)],
                    made[&Made::Between(v, r)],
                ];
                let hex = self.oriented(hex, &known);
                blocks.push(self.emplace_block(hex, &mut known)?);
            }
        }
        // Where two ends meet a reversal: a block on each face of the body
        // beyond the ends' own, the two sharing the face from the
        // reversal's far node down to the node and out between them.
        for root in &roots {
            let (v, up, m) = (root.node, root.up, root.middle);
            for [beside, across] in root.sides {
                let hex = [
                    up,
                    v,
                    m,
                    made[&ideal(m)],
                    made[&ideal(beside)],
                    beside,
                    across,
                    made[&ideal(across)],
                ];
                let hex = self.oriented(hex, &known);
                blocks.push(self.emplace_block(hex, &mut known)?);
            }
        }
        // Where three corners meet three ends: the block in the corner
        // between the corners' edges.
        for notch in &notches {
            let v = notch.node;
            let [c0, c1, c2] = notch.up;
            // The node over the end between two corners.
            let between = |a: usize, b: usize| {
                let j = notch
                    .ends
                    .iter()
                    .position(|(_, s)| {
                        let k = [s[0].0, s[1].0];
                        k.contains(&a) && k.contains(&b)
                    })
                    .expect("planned");
                made[&Made::Notch(v, j as u8)]
            };
            let hex = [
                v,
                c0,
                between(0, 1),
                c1,
                c2,
                between(0, 2),
                made[&ideal(v)],
                between(1, 2),
            ];
            let hex = self.oriented(hex, &known);
            blocks.push(self.emplace_block(hex, &mut known)?);
        }

        // The next front: the faces of the new blocks made of new nodes only
        // and with nothing on their other side.
        let risen: HashSet<CellId> = self.nodes_since(mark).into_iter().collect();
        let mut seen: HashSet<CellId> = HashSet::new();
        for block in blocks {
            let name = self.block_name(block);
            for side in self.faces_of(name) {
                if side.nodes.iter().all(|n| risen.contains(n))
                    && self.free_side(side.face, name).is_ok()
                    && seen.insert(side.face)
                {
                    laid.outer.push(side.face);
                }
            }
        }
        if laid.outer.is_empty() {
            return Err(BlockingError::LostFace);
        }
        Ok(laid)
    }

    /// A hexahedron's eight corners in the order that turns its faces
    /// outwards: the way round that leaves every face already bounding a
    /// block wound against it, or, where it touches none, the way round
    /// with a positive volume.
    fn oriented(&self, hex: [NodeId; 8], known: &Known) -> [NodeId; 8] {
        let flipped = [
            hex[4], hex[5], hex[6], hex[7], hex[0], hex[1], hex[2], hex[3],
        ];
        for slot in HEX_FACES {
            let winding = slot.map(|c| hex[c]);
            let mut key = winding;
            key.sort_unstable();
            let Some(id) = known.by_quad.get(&key) else {
                continue;
            };
            let face = self.faces.get(*id).expect("known");
            if face.sides[0].is_some() && face.sides[1].is_none() {
                return if rotation_of(&face.nodes, &reversed(winding)) {
                    hex
                } else {
                    flipped
                };
            }
        }
        let p = hex.map(|n| self.nodes.get(n).expect("live").at);
        if volume(p) >= 0.0 {
            hex
        } else {
            flipped
        }
    }
}

/// What the folds of a front lay: the loops and the sets of paths; the
/// nodes of the corners and reversals, each split in a node per side; the
/// nodes the ends move, each onto where another node goes; an edge's
/// pattern for every edge laid, with its two faces; the nodes where three
/// paths meet, with the far ends of their three edges; and the faces the
/// ends eat.
#[derive(Default)]
struct Plan {
    loops: Vec<(Fold, usize)>,
    meets: Vec<(Fold, usize, usize)>,
    rounds: BTreeMap<NodeId, Round>,
    moved: BTreeMap<NodeId, NodeId>,
    patterns: Vec<(Fold, [NodeId; 2], [usize; 2])>,
    apexes: Vec<(Fold, NodeId, [NodeId; 3])>,
    eaten: HashSet<usize>,
    mixed: Vec<(usize, [usize; 6])>,
    meetings: Vec<Meeting>,
    feet: Vec<Foot>,
    valleys: Vec<Valley>,
    notches: Vec<Notch>,
    roots: Vec<Root>,
}

/// The folded edges of a front, taken a connected set at a time, and what
/// is laid on each set that a pattern can take: every node of it on two
/// of its edges — a path, which then closes on itself — or on three, where
/// a node pattern goes; all its edges folded the same way; and the front
/// plain round every node. A corner or a reversal splits each of its nodes
/// in a node per side; an end eats the faces round it and moves the nodes
/// beside it onto where its own nodes go — those next to where three ends
/// meet, onto where that node goes.
fn plan_folds(shape: &Front, at: &impl Fn(NodeId) -> [f64; 3]) -> Plan {
    let mut out = Plan::default();
    let folds: BTreeMap<[NodeId; 2], Fold> = shape
        .edge_faces
        .keys()
        .map(|e| (*e, shape.fold(*e, at)))
        .filter(|(_, f)| *f != Fold::Side)
        .collect();
    let mut through: BTreeMap<NodeId, Vec<[NodeId; 2]>> = BTreeMap::new();
    for edge in folds.keys() {
        for n in edge {
            through.entry(*n).or_default().push(*edge);
        }
    }
    let far = |edge: [NodeId; 2], node: NodeId| if edge[0] == node { edge[1] } else { edge[0] };
    // Nodes a pattern already uses, which another may not.
    let mut taken: HashSet<NodeId> = HashSet::new();
    let mut walked: HashSet<[NodeId; 2]> = HashSet::new();
    for (start, fold) in &folds {
        if !walked.insert(*start) {
            continue;
        }
        let fold = *fold;
        let mut edges = Vec::new();
        let mut nodes: BTreeSet<NodeId> = BTreeSet::new();
        let mut stack = vec![*start];
        while let Some(edge) = stack.pop() {
            edges.push(edge);
            for n in edge {
                nodes.insert(n);
                for next in &through[&n] {
                    if walked.insert(*next) {
                        stack.push(*next);
                    }
                }
            }
        }
        edges.sort_unstable();
        // How the front folds at a node: all its edges one way, or two
        // corners and an end, or a corner and two ends — the mixes laid,
        // told apart by `corners_at`.
        let corners_at = |n: &NodeId| {
            through[n]
                .iter()
                .filter(|e| folds[*e] == Fold::Corner)
                .count()
        };
        let kind = |n: &NodeId| -> Option<Fold> {
            let kinds: Vec<Fold> = through[n].iter().map(|e| folds[e]).collect();
            if kinds.iter().all(|k| *k == kinds[0]) {
                return Some(kinds[0]);
            }
            let (corners, ends, reversals) = (
                corners_at(n),
                kinds.iter().filter(|k| **k == Fold::End).count(),
                kinds.iter().filter(|k| **k == Fold::Reversal).count(),
            );
            (corners + ends + reversals == kinds.len()
                && matches!(
                    (corners, ends, reversals),
                    (2, 1, 0) | (1, 2, 0) | (2, 2, 0) | (3, 3, 0) | (2, 0, 1) | (0, 2, 1)
                ))
            .then_some(Fold::Side)
        };
        let mixed = edges.iter().any(|e| folds[e] != fold);
        if nodes.iter().any(|n| kind(n).is_none()) {
            continue;
        }
        // Where three of one kind meet; and where two corners meet an end.
        let meet: Vec<NodeId> = nodes
            .iter()
            .copied()
            .filter(|n| through[n].len() == 3 && kind(n) != Some(Fold::Side))
            .collect();
        let crossing: Vec<NodeId> = nodes
            .iter()
            .copied()
            .filter(|n| kind(n) == Some(Fold::Side))
            .collect();
        let three_ends = |n: &NodeId| through[n].len() == 3 && kind(n) == Some(Fold::End);
        if nodes
            .iter()
            .any(|n| !matches!(through[n].len(), 2 | 3) && kind(n) != Some(Fold::Side))
            || (!mixed && fold == Fold::Reversal && !meet.is_empty())
            || (meet.is_empty() && crossing.is_empty() && edges.len() <= 4)
        {
            continue;
        }
        let mut fits = true;
        let mut plan: Vec<(NodeId, Round)> = Vec::new();
        // Where each node the ends move goes: to one place only.
        let mut moves: BTreeMap<NodeId, NodeId> = BTreeMap::new();
        let mut move_to = |from: NodeId, to: NodeId| match moves.insert(from, to) {
            Some(was) => was == to,
            None => true,
        };
        let mut apexes = Vec::new();
        let mut meetings: Vec<Meeting> = Vec::new();
        let mut feet: Vec<Foot> = Vec::new();
        let mut valleys: Vec<Valley> = Vec::new();
        let mut notches: Vec<Notch> = Vec::new();
        let mut roots: Vec<Root> = Vec::new();
        // The corner edges a meeting's block stands on, which get no block
        // of their own.
        let mut covered: HashSet<[NodeId; 2]> = HashSet::new();
        for node in &nodes {
            let cut = &through[node];
            let Some(side) = shape.sides(*node, cut) else {
                fits = false;
                break;
            };
            let ends: Vec<NodeId> = cut.iter().map(|e| far(*e, *node)).collect();
            let here = kind(node).expect("checked");
            let reversal = cut.iter().copied().find(|e| folds[e] == Fold::Reversal);
            if let (Fold::Side, Some(r)) = (here, reversal) {
                let up = far(r, *node);
                let size = |label: u8| side.values().filter(|l| **l == label).count();
                let flanks = &shape.edge_faces[&r];
                if flanks.len() != 2
                    || side.values().collect::<BTreeSet<_>>().len() != 3
                    || through[&up].len() != 2
                    || kind(&up) != Some(Fold::Reversal)
                {
                    fits = false;
                    break;
                }
                if corners_at(node) == 2 {
                    // A tip: the reversal's faces and the face between the
                    // corners each alone on its side.
                    if side.len() != 3 {
                        fits = false;
                        break;
                    }
                    let (ra, rb) = (side[&flanks[0]], side[&flanks[1]]);
                    let c = (0..3u8)
                        .find(|l| *l != ra && *l != rb)
                        .expect("three sides");
                    let mut normals = vec![[0.0; 3]; 3];
                    for (face, label) in &side {
                        normals[*label as usize] = shape.normals[*face];
                    }
                    plan.push((
                        *node,
                        Round {
                            fold: Fold::Side,
                            side,
                            normals,
                            tip: Some([ra, rb, c]),
                        },
                    ));
                    continue;
                }
                // A root: the reversal's faces each alone on its side, the
                // body four faces on the other; each end's face on the
                // body, and the two beyond them, which meet beside the node.
                if flanks.iter().any(|f| size(side[f]) != 1) || side.len() != 6 {
                    fits = false;
                    break;
                }
                let ends: Vec<[NodeId; 2]> = cut
                    .iter()
                    .copied()
                    .filter(|e| folds[e] == Fold::End)
                    .collect();
                let mut floors = [0; 2];
                let mut off = [*node; 2];
                let mut beyond = [0; 2];
                let mut sides = [[*node; 2]; 2];
                let mut ordered = [0; 2];
                for (k, e) in ends.iter().enumerate() {
                    let faces = &shape.edge_faces[e];
                    let Some(&flank) = faces.iter().find(|f| flanks.contains(f)) else {
                        fits = false;
                        break;
                    };
                    let floor = if faces[0] == flank {
                        faces[1]
                    } else {
                        faces[0]
                    };
                    let [x, y] = shape.beside(floor, *node);
                    let w = far(*e, *node);
                    let o = if x == w { y } else { x };
                    let Some(&next) = shape.node_faces[node]
                        .iter()
                        .find(|g| **g != floor && shape.beside(**g, *node).contains(&o))
                    else {
                        fits = false;
                        break;
                    };
                    floors[k] = floor;
                    off[k] = o;
                    beyond[k] = next;
                    ordered[k] = if flanks[0] == flank { 0 } else { 1 };
                }
                if !fits || beyond[0] == beyond[1] || ordered[0] == ordered[1] {
                    fits = false;
                    break;
                }
                // The node the two faces beyond share, beside the node.
                let shared = |f: usize| shape.beside(f, *node);
                let Some(m) = shared(beyond[0])
                    .into_iter()
                    .find(|n| shared(beyond[1]).contains(n) && !off.contains(n))
                else {
                    fits = false;
                    break;
                };
                for k in 0..2 {
                    let Some(a) = shape.across(*node, [off[k], m]) else {
                        fits = false;
                        break;
                    };
                    sides[k] = [off[k], a];
                }
                if !fits {
                    break;
                }
                // In the reversal's own order: its first face's floor first.
                let k0 = if ordered[0] == 0 { 0 } else { 1 };
                let k1 = 1 - k0;
                covered.insert(r);
                roots.push(Root {
                    node: *node,
                    up,
                    flanks: [flanks[0], flanks[1]],
                    floors: [floors[k0], floors[k1]],
                    beyond: [beyond[k0], beyond[k1]],
                    middle: m,
                    sides: [sides[k0], sides[k1]],
                });
                continue;
            }
            if here == Fold::Side && cut.len() == 6 {
                // Three corners and three ends in turn: a face between each
                // two, and each corner's far node on a path of corners.
                let corners: Vec<[NodeId; 2]> = cut
                    .iter()
                    .copied()
                    .filter(|e| folds[e] == Fold::Corner)
                    .collect();
                let up: Vec<NodeId> = corners.iter().map(|e| far(*e, *node)).collect();
                if side.len() != 6
                    || up
                        .iter()
                        .any(|c| through[c].len() != 2 || kind(c) != Some(Fold::Corner))
                {
                    fits = false;
                    break;
                }
                let mut ends = Vec::new();
                for e in cut.iter().filter(|e| folds[*e] == Fold::End) {
                    let w = far(*e, *node);
                    let faces = &shape.edge_faces[e];
                    // Each face of the end: the corner it is between the end
                    // and, by the face's other node beside the node.
                    let mut sides = Vec::new();
                    for face in faces {
                        let [x, y] = shape.beside(*face, *node);
                        let c = if x == w { y } else { x };
                        match up.iter().position(|u| *u == c) {
                            Some(k) => sides.push((k, *face)),
                            None => break,
                        }
                    }
                    if sides.len() != 2 || sides[0].0 == sides[1].0 {
                        fits = false;
                        break;
                    }
                    ends.push((w, [sides[0], sides[1]]));
                }
                if !fits || ends.len() != 3 {
                    fits = false;
                    break;
                }
                covered.extend(corners);
                notches.push(Notch {
                    node: *node,
                    up: [up[0], up[1], up[2]],
                    ends: [ends[0], ends[1], ends[2]],
                });
                continue;
            }
            if here == Fold::Side && cut.len() == 4 {
                // Two corners and two ends, each corner between the ends:
                // four sides, of one face and two in turn, each corner's
                // two faces one on each, and the far node of each corner on
                // a path of corners.
                let size = |label: u8| side.values().filter(|l| **l == label).count();
                let corners: Vec<[NodeId; 2]> = cut
                    .iter()
                    .copied()
                    .filter(|e| folds[e] == Fold::Corner)
                    .collect();
                let mut up = [*node; 2];
                let mut single = [0; 2];
                let mut pair = [0; 2];
                let mut beside = [[*node; 2]; 2];
                for (k, e) in corners.iter().enumerate() {
                    let faces = &shape.edge_faces[e];
                    let c = far(*e, *node);
                    let sizes = [size(side[&faces[0]]), size(side[&faces[1]])];
                    let (one, two) = match sizes {
                        [1, 2] => (faces[0], faces[1]),
                        [2, 1] => (faces[1], faces[0]),
                        _ => {
                            fits = false;
                            break;
                        }
                    };
                    if through[&c].len() != 2 || kind(&c) != Some(Fold::Corner) {
                        fits = false;
                        break;
                    }
                    // The face of two's corners: beside the node off the
                    // corner, and across from it.
                    let [x, y] = shape.beside(two, *node);
                    let b = if x == c { y } else { x };
                    let Some(a) = shape.across(*node, [c, b]) else {
                        fits = false;
                        break;
                    };
                    up[k] = c;
                    single[k] = one;
                    pair[k] = two;
                    beside[k] = [b, a];
                    covered.insert(*e);
                }
                // Each end between the corners: one face alone on its side,
                // the other on a side of two with no corner on it.
                let ends_fit = cut.iter().filter(|e| folds[*e] == Fold::End).all(|e| {
                    let faces = &shape.edge_faces[e];
                    let mut sizes = [size(side[&faces[0]]), size(side[&faces[1]])];
                    sizes.sort_unstable();
                    sizes == [1, 2]
                });
                if !fits || !ends_fit || side.values().collect::<BTreeSet<_>>().len() != 4 {
                    fits = false;
                    break;
                }
                valleys.push(Valley {
                    node: *node,
                    up,
                    single,
                    pair,
                    beside,
                });
                continue;
            }
            if here == Fold::Side && corners_at(node) == 1 {
                // A corner and two ends: the two faces of the corner each
                // alone on its side, between it and an end; three faces
                // between the two ends; and the corner's far node on a
                // path of corners, which the block rises to.
                let corner = *cut
                    .iter()
                    .find(|e| folds[*e] == Fold::Corner)
                    .expect("a corner");
                let ends: Vec<[NodeId; 2]> = cut
                    .iter()
                    .copied()
                    .filter(|e| folds[e] == Fold::End)
                    .collect();
                let walls = &shape.edge_faces[&corner];
                let count = |label: u8| side.values().filter(|l| **l == label).count();
                let up = far(corner, *node);
                if walls.len() != 2
                    || walls.iter().any(|f| count(side[f]) != 1)
                    || through[&up].len() != 2
                    || kind(&up) != Some(Fold::Corner)
                {
                    fits = false;
                    break;
                }
                // Each end's wall, and its face on the floor.
                let mut wall_of = [0; 2];
                let mut floor_of = [0; 2];
                for (k, e) in ends.iter().enumerate() {
                    let faces = &shape.edge_faces[e];
                    let Some(&wall) = faces.iter().find(|f| walls.contains(f)) else {
                        fits = false;
                        break;
                    };
                    wall_of[k] = wall;
                    floor_of[k] = if faces[0] == wall { faces[1] } else { faces[0] };
                }
                if !fits || wall_of[0] == wall_of[1] || side[&floor_of[0]] != side[&floor_of[1]] {
                    fits = false;
                    break;
                }
                let label = side[&floor_of[0]];
                let middle: Vec<usize> = side
                    .iter()
                    .filter(|(f, l)| **l == label && !floor_of.contains(f))
                    .map(|(f, _)| *f)
                    .collect();
                if count(label) != 3 || middle.len() != 1 {
                    fits = false;
                    break;
                }
                let middle = middle[0];
                // The middle face's corners: beside the node, each shared
                // with an end's face on the floor, and across from it.
                let mine = shape.beside(middle, *node);
                let shared = |face: usize| {
                    let other = shape.beside(face, *node);
                    mine.iter().copied().find(|n| other.contains(n))
                };
                let (Some(n1), Some(n3)) = (shared(floor_of[0]), shared(floor_of[1])) else {
                    fits = false;
                    break;
                };
                let Some(n2) = shape.across(*node, [n1, n3]) else {
                    fits = false;
                    break;
                };
                covered.insert(corner);
                feet.push(Foot {
                    node: *node,
                    beside: [n1, n2, n3],
                    up,
                    walls: wall_of,
                    floor: [floor_of[0], middle, floor_of[1]],
                });
                continue;
            }
            if here == Fold::Side {
                // Two corners and an end: the end's two faces each alone
                // on its side, and the corners' far nodes on paths of
                // corners, two corners through each.
                let end = *cut.iter().find(|e| folds[*e] == Fold::End).expect("an end");
                let walls = &shape.edge_faces[&end];
                let alone = |face: usize| side.values().filter(|l| **l == side[&face]).count() == 1;
                if walls.len() != 2 || !walls.iter().all(|f| alone(*f)) {
                    fits = false;
                    break;
                }
                let mut corners = [*node; 2];
                let mut tops = [0; 2];
                let mut wall_of = [0; 2];
                let mut k = 0;
                for e in cut.iter().filter(|e| folds[*e] == Fold::Corner) {
                    let c = far(*e, *node);
                    let faces = &shape.edge_faces[e];
                    let Some(&wall) = faces.iter().find(|f| walls.contains(f)) else {
                        fits = false;
                        break;
                    };
                    let top = if faces[0] == wall { faces[1] } else { faces[0] };
                    if through[&c].len() != 2 || kind(&c) != Some(Fold::Corner) {
                        fits = false;
                        break;
                    }
                    corners[k] = c;
                    tops[k] = top;
                    wall_of[k] = wall;
                    covered.insert(*e);
                    k += 1;
                }
                if !fits || k != 2 || wall_of[0] == wall_of[1] {
                    fits = false;
                    break;
                }
                meetings.push(Meeting {
                    node: *node,
                    corners,
                    tops,
                    walls: wall_of,
                });
                continue;
            }
            if cut.len() == 3 {
                apexes.push((here, *node, [ends[0], ends[1], ends[2]]));
            }
            if here == Fold::End {
                // Merging needs the plainest of fronts: on a path, four
                // faces round each node, and a node off the path on either
                // side to move; where three meet, a face between each two.
                if cut.len() == 3 {
                    if side.len() != 3 {
                        fits = false;
                        break;
                    }
                    continue;
                }
                if side.len() != 4 {
                    fits = false;
                    break;
                }
                // A node next to where three ends meet goes where that one
                // does.
                let mut to = *node;
                for e in &ends {
                    if three_ends(e) {
                        if to != *node || !move_to(*node, *e) {
                            fits = false;
                        }
                        to = *e;
                    }
                }
                let off: BTreeSet<NodeId> = side
                    .keys()
                    .flat_map(|face| shape.beside(*face, *node))
                    .filter(|n| !nodes.contains(n))
                    .collect();
                if off.len() != 2 || !off.iter().all(|n| move_to(*n, to)) {
                    fits = false;
                }
                if !fits {
                    break;
                }
                continue;
            }
            let mut normals = vec![[0.0; 3]; cut.len()];
            for (face, label) in &side {
                normals[*label as usize] = sum(normals[*label as usize], shape.normals[*face]);
            }
            let normals = normals
                .into_iter()
                .map(|n| unit(n).unwrap_or([0.0; 3]))
                .collect();
            plan.push((
                *node,
                Round {
                    fold: here,
                    side,
                    normals,
                    tip: None,
                },
            ));
        }
        // A corner's node can start one meeting's corner, or a foot's, not
        // two.
        let starts: Vec<NodeId> = meetings
            .iter()
            .flat_map(|m| m.corners)
            .chain(feet.iter().map(|f| f.up))
            .chain(valleys.iter().flat_map(|v| v.up))
            .chain(notches.iter().flat_map(|n| n.up))
            .chain(roots.iter().map(|r| r.up))
            .collect();
        if starts.iter().collect::<BTreeSet<_>>().len() != starts.len() {
            fits = false;
        }
        // The faces the ends eat, each once: those of an edge, or, at an
        // edge's node where three ends meet, those round that node.
        let mut eaten: HashSet<usize> = HashSet::new();
        let mut patterns = Vec::new();
        for edge in &edges {
            let faces = &shape.edge_faces[edge];
            let at_meet = edge.iter().any(three_ends);
            if covered.contains(edge) {
                continue;
            }
            if folds[edge] != Fold::End || !at_meet {
                patterns.push((folds[edge], *edge, [faces[0], faces[1]]));
            }
        }
        if edges.iter().any(|e| folds[e] == Fold::End) {
            let mut eat = |face: usize| eaten.insert(face);
            for (f, _, [a, b]) in &patterns {
                if *f == Fold::End {
                    fits &= eat(*a) && eat(*b);
                }
            }
            for (f, v, _) in &apexes {
                if *f == Fold::End {
                    for face in &shape.node_faces[v] {
                        fits &= eat(*face);
                    }
                }
            }
            // A foot's block stands on the middle of its floor; a valley's
            // two, on its corners' faces of two.
            for foot in &feet {
                fits &= eat(foot.floor[1]);
            }
            for valley in &valleys {
                fits &= eat(valley.pair[0]) && eat(valley.pair[1]);
            }
            for root in &roots {
                fits &= eat(root.beyond[0]) && eat(root.beyond[1]);
            }
            // Every face round an end's node is eaten, and nothing is laid
            // on the node: else something would rise from it. So too a
            // foot's.
            fits &= nodes
                .iter()
                .filter(|n| kind(n) == Some(Fold::End))
                .chain(feet.iter().map(|f| &f.node))
                .chain(valleys.iter().map(|v| &v.node))
                .chain(notches.iter().map(|n| &n.node))
                .chain(roots.iter().map(|r| &r.node))
                .all(|n| shape.node_faces[n].iter().all(|f| eaten.contains(f)));
            // A corner's face is never eaten but the wall of a meeting or
            // of a foot.
            let walls: HashSet<usize> = meetings
                .iter()
                .flat_map(|m| m.walls)
                .chain(feet.iter().flat_map(|f| f.walls))
                .chain(
                    valleys
                        .iter()
                        .flat_map(|v| v.single.into_iter().chain(v.pair)),
                )
                .chain(
                    notches
                        .iter()
                        .flat_map(|n| shape.node_faces[&n.node].iter().copied()),
                )
                .chain(roots.iter().flat_map(|r| r.flanks))
                .collect();
            fits &= plan.iter().all(|(n, _)| {
                shape.node_faces[n]
                    .iter()
                    .all(|f| !eaten.contains(f) || walls.contains(f))
            });
        }
        let mut uses: HashSet<NodeId> = nodes.iter().copied().collect();
        uses.extend(moves.keys().copied());
        // A foot's block rises from the corners of its middle face, each
        // to where it goes: none of them on a fold, or moved by an end.
        for foot in &feet {
            for n in foot.beside {
                fits &= !nodes.contains(&n) && !moves.contains_key(&n);
                uses.insert(n);
            }
        }
        for valley in &valleys {
            for n in valley.beside.into_iter().flatten() {
                fits &= !nodes.contains(&n) && !moves.contains_key(&n);
                uses.insert(n);
            }
            fits &= !moves.contains_key(&valley.node);
        }
        for notch in &notches {
            fits &= !moves.contains_key(&notch.node);
        }
        for root in &roots {
            for n in std::iter::once(root.middle).chain(root.sides.into_iter().flatten()) {
                fits &= !nodes.contains(&n) && !moves.contains_key(&n);
                uses.insert(n);
            }
        }
        let tips = plan.iter().filter(|(_, r)| r.tip.is_some()).count();
        if !fits || uses.iter().any(|n| taken.contains(n)) {
            continue;
        }
        taken.extend(uses);
        let counts = [
            meetings.len(),
            feet.len(),
            valleys.len(),
            notches.len(),
            tips,
            roots.len(),
        ];
        if counts.iter().any(|n| *n > 0) {
            out.mixed.push((edges.len(), counts));
        } else if apexes.is_empty() {
            out.loops.push((fold, edges.len()));
        } else {
            out.meets.push((fold, edges.len(), apexes.len()));
        }
        out.patterns.extend(patterns);
        out.apexes.extend(apexes);
        out.eaten.extend(eaten);
        out.rounds.extend(plan);
        out.meetings.extend(meetings);
        out.feet.extend(feet);
        out.valleys.extend(valleys);
        out.notches.extend(notches);
        out.roots.extend(roots);
        out.moved.extend(moves);
    }
    out
}
