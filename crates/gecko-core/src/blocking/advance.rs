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
//! `PatternNode2Corner1End` does. Where folds of other kinds meet nothing
//! is laid yet.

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
    /// Each set of corners and ends laid together: how many edges, and at
    /// how many nodes two corners meet an end.
    pub mixed: Vec<(usize, usize)>,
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

/// The pattern laid round one node of a loop.
#[derive(Clone, Debug)]
struct Round {
    fold: Fold,
    /// Which side of the folds each face round the node is on.
    side: HashMap<usize, u8>,
    /// Each side's normal: two of them on a path, three where three paths
    /// meet.
    normals: Vec<[f64; 3]>,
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
        let named = |m: Made| *alias.get(&m).unwrap_or(&m);
        // Where a node's block rises to: where it goes, or where the node
        // an end moved it onto does.
        let source = |node: NodeId| *moved.get(&node).unwrap_or(&node);
        let ideal = |node: NodeId| Made::Ideal(source(node));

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
                    let from = source(*node);
                    wanted.insert(Made::Ideal(from), going[&from]);
                }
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
                    let middle = [made[&Made::Middle(a)], made[&Made::Middle(b)]];
                    [(sa, sb), (1 - sa, 1 - sb)]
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
                    vec![[
                        a,
                        off(f, a, b),
                        made[&ideal(a)],
                        off(g, a, b),
                        b,
                        off(f, b, a),
                        made[&ideal(b)],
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
    mixed: Vec<(usize, usize)>,
    meetings: Vec<Meeting>,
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
        // corners and an end — the only mix laid.
        let kind = |n: &NodeId| -> Option<Fold> {
            let kinds: Vec<Fold> = through[n].iter().map(|e| folds[e]).collect();
            if kinds.iter().all(|k| *k == kinds[0]) {
                return Some(kinds[0]);
            }
            let corners = kinds.iter().filter(|k| **k == Fold::Corner).count();
            let ends = kinds.iter().filter(|k| **k == Fold::End).count();
            (corners == 2 && ends == 1).then_some(Fold::Side)
        };
        let mixed = edges.iter().any(|e| folds[e] != fold);
        if nodes.iter().any(|n| kind(n).is_none())
            || (mixed && edges.iter().any(|e| folds[e] == Fold::Reversal))
        {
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
        if nodes.iter().any(|n| !matches!(through[n].len(), 2 | 3))
            || (fold == Fold::Reversal && !meet.is_empty())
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
                },
            ));
        }
        // A corner's node can start one meeting's corner, not two.
        let starts: Vec<NodeId> = meetings.iter().flat_map(|m| m.corners).collect();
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
            // Every face round an end's node is eaten, and nothing is laid
            // on the node: else something would rise from it.
            fits &= nodes
                .iter()
                .filter(|n| kind(n) == Some(Fold::End))
                .all(|n| shape.node_faces[n].iter().all(|f| eaten.contains(f)));
            // A corner's face is never eaten but the wall of a meeting.
            let walls: HashSet<usize> = meetings.iter().flat_map(|m| m.walls).collect();
            fits &= plan.iter().all(|(n, _)| {
                shape.node_faces[n]
                    .iter()
                    .all(|f| !eaten.contains(f) || walls.contains(f))
            });
        }
        let mut uses: HashSet<NodeId> = nodes.iter().copied().collect();
        uses.extend(moves.keys().copied());
        if !fits || uses.iter().any(|n| taken.contains(n)) {
            continue;
        }
        taken.extend(uses);
        if !meetings.is_empty() {
            out.mixed.push((edges.len(), meetings.len()));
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
        out.moved.extend(moves);
    }
    out
}
