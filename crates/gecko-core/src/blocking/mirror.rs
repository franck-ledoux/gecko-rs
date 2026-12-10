//! A block structure and a plane: the blocks mirrored across it, or how a
//! block structure is its own mirror image in it.
//!
//! **Mirroring** takes blocks on one side of the plane and puts their image
//! on the other: a node in the plane is shared by a block and its image,
//! so the two halves are one structure, glued along the plane by the
//! faces they share there. Nothing is welded: a face in the plane is found
//! by its four nodes when the image of its block is put down, as for any
//! block put on nodes that already exist.
//!
//! **Pairing** asks of a whole structure which block is the image of
//! which. Not from where the nodes are — they are only roughly symmetric,
//! which is why anybody asks — but from how the blocks hold together: a
//! pairing of the nodes that takes every block onto a block, its faces
//! and edges with it, turning it inside out as a mirror does, and that
//! undone is itself. It is grown from one block and an image tried for it,
//! across faces, block by block, and stops at the first thing that does
//! not match. Of those that match all the way, the one nearest the
//! reflection in the plane is kept: a structure as regular as a grid is its
//! own image in several ways, and the plane says which is meant.

use super::*;
use crate::arena::Idx;
use crate::mesh::Mesh;

/// The corners of the unit cube, in the order a block names them.
const UNIT: [[u8; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [1, 1, 1],
    [0, 1, 1],
];

/// A block's image put down the right way out: the reflection turns it
/// inside out, and taking its top for its bottom turns it back. Corner `c`
/// of a block is corner `FLIP[c]` of its image.
const FLIP: [usize; 8] = [4, 5, 6, 7, 0, 1, 2, 3];

/// A plane to reflect in: a point of it and its unit normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reflection {
    pub point: [f64; 3],
    pub normal: [f64; 3],
}

impl Reflection {
    /// The plane through `point` square to `normal`, made a unit; nothing
    /// for a normal of no length.
    pub fn new(point: [f64; 3], normal: [f64; 3]) -> Option<Reflection> {
        let length = (normal.iter().map(|x| x * x).sum::<f64>()).sqrt();
        if length.is_nan()
            || length <= 1e-300
            || !length.is_finite()
            || point.iter().any(|x| !x.is_finite())
        {
            return None;
        }
        Some(Reflection {
            point,
            normal: normal.map(|x| x / length),
        })
    }

    /// How far above the plane `p` is.
    pub fn height(&self, p: [f64; 3]) -> f64 {
        (0..3)
            .map(|k| (p[k] - self.point[k]) * self.normal[k])
            .sum()
    }

    pub fn reflect(&self, p: [f64; 3]) -> [f64; 3] {
        let h = self.height(p);
        [0, 1, 2].map(|k| p[k] - 2.0 * h * self.normal[k])
    }

    pub fn onto(&self, p: [f64; 3]) -> [f64; 3] {
        let h = self.height(p);
        [0, 1, 2].map(|k| p[k] - h * self.normal[k])
    }
}

/// Which cell is the image of which. Each pair once; a cell in the plane
/// — or a block across it that is its own image — paired with itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pairing {
    pub nodes: Vec<(CellId, CellId)>,
    pub edges: Vec<(CellId, CellId)>,
    pub faces: Vec<(CellId, CellId)>,
    /// Each block, its image, and which corner of the image each of its
    /// corners is.
    pub blocks: Vec<(CellId, CellId, [u8; 8])>,
}

/// What a mirroring made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mirrored {
    /// The blocks and their images, the cells in the plane with
    /// themselves.
    pub pairing: Pairing,
    /// The nodes made: the images, every one off the plane.
    pub made: Vec<CellId>,
    /// The nodes in the plane, shared by the two halves — each put onto it
    /// exactly, from within the tolerance it was found at.
    pub in_plane: usize,
    /// The faces in the plane with a block on each side now.
    pub glued: usize,
}

fn refuse(why: String) -> BlockingError {
    BlockingError::Mirror(why)
}

/// A few names, for a message.
fn some_of(names: &[CellId]) -> String {
    let mut said: Vec<String> = names.iter().take(6).map(|n| n.to_string()).collect();
    if names.len() > 6 {
        said.push(format!("and {} more", names.len() - 6));
    }
    said.join(", ")
}

/// The 48 ways a cube's corners can be named again so that it is still the
/// same cube, and whether each turns it inside out: every permutation of
/// its three axes, each axis either way.
fn cube_maps() -> Vec<([usize; 8], bool)> {
    let perms: [[usize; 3]; 6] = [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [0, 2, 1],
        [2, 1, 0],
        [1, 0, 2],
    ];
    let mut out = Vec::new();
    for (p, perm) in perms.iter().enumerate() {
        // The first three are turns, the last three swaps.
        let swapped = p >= 3;
        for flips in 0..8u8 {
            let mut map = [0usize; 8];
            for (c, slot) in map.iter_mut().enumerate() {
                let mut to = [0u8; 3];
                for k in 0..3 {
                    to[perm[k]] = UNIT[c][k] ^ ((flips >> k) & 1);
                }
                *slot = UNIT.iter().position(|u| *u == to).expect("a corner");
            }
            let odd = swapped ^ (flips.count_ones() % 2 == 1);
            out.push((map, odd));
        }
    }
    out
}

/// Which face of a block a renaming of its corners takes face `slot` to.
fn face_image(map: &[usize; 8], slot: usize) -> usize {
    let mut want = HEX_FACES[slot].map(|c| map[c]);
    want.sort_unstable();
    (0..6)
        .find(|&s| {
            let mut have = HEX_FACES[s];
            have.sort_unstable();
            have == want
        })
        .expect("a renaming of a cube takes a face to a face")
}

/// The other way round: corner `map[c]` of the image is corner `c`.
fn inverse(map: &[usize; 8]) -> [usize; 8] {
    let mut out = [0; 8];
    for c in 0..8 {
        out[map[c]] = c;
    }
    out
}

impl Blocking {
    /// Put the image of every block across the plane, glued to it along
    /// the plane. Every node has to be on one side of it, or in it to
    /// within `within`; those in it are put onto it exactly and shared.
    ///
    /// The images are on nothing: what they are classified on is the
    /// caller's business, who has the geometry. They keep everything
    /// else — how many segments each edge is cut into and how it is
    /// graded, which nodes are frozen, the groups each block is in.
    pub fn mirror(&mut self, r: &Reflection, within: f64) -> Result<Mirrored, BlockingError> {
        if self.blocks.iter().next().is_none() && self.faces.iter().next().is_none() {
            return Err(refuse("there are no blocks to mirror".into()));
        }
        let nodes: Vec<(NodeId, [f64; 3])> = self.nodes.iter().map(|(id, n)| (id, n.at)).collect();
        let above: Vec<CellId> = nodes
            .iter()
            .filter(|(_, at)| r.height(*at) > within)
            .map(|(id, _)| self.node_name(*id))
            .collect();
        let below: Vec<CellId> = nodes
            .iter()
            .filter(|(_, at)| r.height(*at) < -within)
            .map(|(id, _)| self.node_name(*id))
            .collect();
        if !above.is_empty() && !below.is_empty() {
            let (few, side) = if above.len() <= below.len() {
                (&above, "above")
            } else {
                (&below, "below")
            };
            return Err(refuse(format!(
                "the blocks are on both sides of the plane — {} nodes above it and {} below; \
                 mirroring takes blocks on one side, and puts their image on the other. \
                 Nodes {} are {side} it",
                above.len(),
                below.len(),
                some_of(few)
            )));
        }
        if above.is_empty() && below.is_empty() {
            return Err(refuse(
                "every node is in the plane: there is nothing to mirror".into(),
            ));
        }

        // The image of every node: itself in the plane, put onto it, and
        // a new node anywhere else.
        let mut image: HashMap<NodeId, NodeId> = HashMap::new();
        let mut made = Vec::new();
        let mut in_plane = 0;
        for &(id, at) in &nodes {
            if r.height(at).abs() <= within {
                self.nodes.get_mut(id).expect("live").at = r.onto(at);
                image.insert(id, id);
                in_plane += 1;
            }
        }
        for &(id, at) in &nodes {
            if image.contains_key(&id) {
                continue;
            }
            let frozen = self.nodes.get(id).expect("live").frozen;
            let born = self.nodes.handed_out();
            let copy = self.nodes.insert(Node {
                at: r.reflect(at),
                on: None,
                frozen,
                born,
            });
            image.insert(id, copy);
            made.push(copy);
        }

        let blocks: Vec<(BlockId, [NodeId; 8], u64)> = self
            .blocks
            .iter()
            .map(|(id, b)| (id, b.nodes, b.groups))
            .collect();
        let patches: Vec<[NodeId; 4]> = self
            .faces
            .iter()
            .filter(|(_, f)| f.sides.iter().all(Option::is_none))
            .map(|(_, f)| f.nodes)
            .collect();
        let edges: Vec<(EdgeId, Edge)> = self.edges.iter().map(|(id, e)| (id, e.clone())).collect();
        let faces: Vec<(FaceId, [NodeId; 4], bool)> = self
            .faces
            .iter()
            .map(|(id, f)| (id, f.nodes, f.free))
            .collect();

        let mut known = self.known();
        let mut pairing = Pairing::default();
        for (block, corners, groups) in blocks {
            let flipped = FLIP.map(|c| image[&corners[c]]);
            let copy = self.emplace_block(flipped, &mut known)?;
            self.blocks.get_mut(copy).expect("just made").groups = groups;
            pairing.blocks.push((
                self.block_name(block),
                self.block_name(copy),
                FLIP.map(|c| c as u8),
            ));
        }
        for nodes in patches {
            if nodes.iter().all(|n| image[n] == *n) {
                continue;
            }
            self.face_on(reversed(nodes.map(|n| image[&n])), &mut known);
        }
        for (edge, was) in edges {
            let [a, b] = was.ends.map(|n| image[&n]);
            if [a, b] == was.ends {
                pairing
                    .edges
                    .push((self.edge_name(edge), self.edge_name(edge)));
                continue;
            }
            let copy = self.edge_on(a, b, &mut known, (None, was.segments));
            let e = self.edges.get_mut(copy).expect("found or made");
            e.segments = was.segments;
            e.free = was.free;
            e.grading = was.grading.map(|(from, how)| (image[&from], how));
            pairing
                .edges
                .push((self.edge_name(edge), self.edge_name(copy)));
        }
        let mut glued = 0;
        for (face, nodes, free) in faces {
            let mut key = nodes.map(|n| image[&n]);
            if key == nodes {
                if self
                    .faces
                    .get(face)
                    .is_some_and(|f| f.sides.iter().all(Option::is_some))
                {
                    glued += 1;
                }
                pairing
                    .faces
                    .push((self.face_name(face), self.face_name(face)));
                continue;
            }
            key.sort_unstable();
            let Some(&copy) = known.by_quad.get(&key) else {
                continue;
            };
            self.faces.get_mut(copy).expect("live").free = free;
            pairing
                .faces
                .push((self.face_name(face), self.face_name(copy)));
        }
        for (id, _) in &nodes {
            pairing
                .nodes
                .push((self.node_name(*id), self.node_name(image[id])));
        }
        self.forget();
        Ok(Mirrored {
            pairing,
            made: made.into_iter().map(|n| self.node_name(n)).collect(),
            in_plane,
            glued,
        })
    }

    /// How the block structure is its own image in the plane: which node,
    /// edge, face and block is the image of which. The one nearest the
    /// reflection, when there are several; refused, saying where, when
    /// there is none.
    pub fn mirror_pairing(&self, r: &Reflection) -> Result<Pairing, BlockingError> {
        let ids: Vec<BlockId> = self.blocks.ids().collect();
        if ids.is_empty() {
            return Err(refuse("there are no blocks to pair".into()));
        }
        let index: HashMap<BlockId, usize> =
            ids.iter().enumerate().map(|(k, id)| (*id, k)).collect();
        let corners: Vec<[NodeId; 8]> = ids
            .iter()
            .map(|id| self.blocks.get(*id).expect("live").nodes)
            .collect();
        // The block across each face of each block, if any.
        let across: Vec<[Option<usize>; 6]> = ids
            .iter()
            .map(|id| {
                let b = self.blocks.get(*id).expect("live");
                b.faces.map(|f| {
                    self.faces.get(f).and_then(|face| {
                        face.sides
                            .iter()
                            .flatten()
                            .find(|s| s.block != *id)
                            .map(|s| index[&s.block])
                    })
                })
            })
            .collect();
        let at = |n: NodeId| self.nodes.get(n).expect("live").at;
        let middle: Vec<[f64; 3]> = corners
            .iter()
            .map(|c| {
                let mut m = [0.0; 3];
                for n in c {
                    let p = at(*n);
                    for k in 0..3 {
                        m[k] += p[k] / 8.0;
                    }
                }
                m
            })
            .collect();
        let maps = cube_maps();
        let reversing: Vec<[usize; 8]> = maps.iter().filter(|m| m.1).map(|m| m.0).collect();

        // The blocks in pieces that share faces.
        let mut piece = vec![usize::MAX; ids.len()];
        let mut pieces: Vec<Vec<usize>> = Vec::new();
        for start in 0..ids.len() {
            if piece[start] != usize::MAX {
                continue;
            }
            let k = pieces.len();
            let mut members = vec![start];
            piece[start] = k;
            let mut next = 0;
            while next < members.len() {
                let b = members[next];
                next += 1;
                for n in across[b].iter().flatten() {
                    if piece[*n] == usize::MAX {
                        piece[*n] = k;
                        members.push(*n);
                    }
                }
            }
            pieces.push(members);
        }

        let ctx = Grow {
            blocking: self,
            corners: &corners,
            across: &across,
            maps: &maps,
            ids: &ids,
        };
        // Every block's image and how its corners go, as settled.
        let mut settled: Vec<Option<(usize, [usize; 8])>> = vec![None; ids.len()];
        for members in &pieces {
            let seed = members[0];
            if settled[seed].is_some() {
                continue;
            }
            // Images to try for the seed: the blocks nearest its
            // reflection that nothing has been paired with yet.
            let reflected = r.reflect(middle[seed]);
            let mut near: Vec<usize> = (0..ids.len()).filter(|&b| settled[b].is_none()).collect();
            near.sort_by(|&a, &b| {
                apart(middle[a], reflected).total_cmp(&apart(middle[b], reflected))
            });
            near.truncate(8);
            let mut best: Option<(f64, Grown)> = None;
            let mut failed: Option<(usize, String)> = None;
            for &image in &near {
                for sigma in &reversing {
                    match ctx.grow(seed, image, *sigma, &settled).and_then(|found| {
                        across_the_plane(found, &ctx, &corners, |n| r.height(at(n)))
                    }) {
                        Ok(found) => {
                            let corners = &corners;
                            let score: f64 = found
                                .iter()
                                .flat_map(|(x, y, s)| {
                                    (0..8).map(move |c| (corners[*x][c], corners[*y][s[c]]))
                                })
                                .map(|(n, m)| apart(r.reflect(at(n)), at(m)).powi(2))
                                .sum();
                            if best.as_ref().is_none_or(|(b, _)| score < *b) {
                                best = Some((score, found));
                            }
                        }
                        Err((reached, why)) => {
                            if failed.as_ref().is_none_or(|(r, _)| reached > *r) {
                                failed = Some((reached, why));
                            }
                        }
                    }
                }
            }
            let Some((_, found)) = best else {
                let why = failed.map(|(_, w)| w).unwrap_or_default();
                return Err(refuse(format!(
                    "the blocks are not the mirror image of each other in this plane: {why}"
                )));
            };
            for (x, y, s) in found {
                settled[x] = Some((y, s));
                settled[y] = Some((x, inverse(&s)));
            }
        }

        // The nodes, by the blocks.
        let mut node_image: HashMap<NodeId, NodeId> = HashMap::new();
        for (x, s) in settled.iter().enumerate() {
            let (y, s) = s.expect("every block settled");
            for c in 0..8 {
                node_image.insert(corners[x][c], corners[y][s[c]]);
            }
        }
        let loose: Vec<CellId> = self
            .nodes
            .ids()
            .filter(|n| !node_image.contains_key(n))
            .map(|n| self.node_name(n))
            .collect();
        if !loose.is_empty() {
            return Err(refuse(format!(
                "nodes {} are in no block: only blocks are paired across the plane",
                some_of(&loose)
            )));
        }

        let known = self.known();
        let mut pairing = Pairing::default();
        let once = |a: u32, b: u32| a <= b;
        for (n, m) in &node_image {
            if once(n.raw(), m.raw()) {
                pairing.nodes.push((self.node_name(*n), self.node_name(*m)));
            }
        }
        pairing.nodes.sort_by_key(|(a, _)| a.get());
        for (id, e) in self.edges.iter() {
            let mut key = e.ends.map(|n| node_image[&n]);
            key.sort_unstable();
            let Some(&other) = known.by_pair.get(&key) else {
                return Err(refuse(format!(
                    "edge {} has no image: its ends' images are not joined",
                    self.edge_name(id)
                )));
            };
            if once(id.raw(), other.raw()) {
                pairing
                    .edges
                    .push((self.edge_name(id), self.edge_name(other)));
            }
        }
        for (id, f) in self.faces.iter() {
            let mut key = f.nodes.map(|n| node_image[&n]);
            key.sort_unstable();
            let Some(&other) = known.by_quad.get(&key) else {
                return Err(refuse(format!(
                    "face {} has no image: no face is on its corners' images",
                    self.face_name(id)
                )));
            };
            if once(id.raw(), other.raw()) {
                pairing
                    .faces
                    .push((self.face_name(id), self.face_name(other)));
            }
        }
        for (x, s) in settled.iter().enumerate() {
            let (y, s) = s.expect("settled");
            if x <= y {
                pairing.blocks.push((
                    self.block_name(ids[x]),
                    self.block_name(ids[y]),
                    s.map(|c| c as u8),
                ));
            }
        }
        Ok(pairing)
    }
}

/// A pairing grown: each block, its image, and where each of its corners
/// goes.
type Grown = Vec<(usize, usize, [usize; 8])>;

/// A block's mesh nodes by where they are in its grid, and the grid's far
/// corner.
type Lattice = (HashMap<[u32; 3], u32>, [u32; 3]);

/// What growing a pairing out from one block reads.
struct Grow<'a> {
    blocking: &'a Blocking,
    corners: &'a [[NodeId; 8]],
    across: &'a [[Option<usize>; 6]],
    maps: &'a [([usize; 8], bool)],
    ids: &'a [BlockId],
}

impl Grow<'_> {
    fn name(&self, b: usize) -> CellId {
        self.blocking.block_name(self.ids[b])
    }

    /// The pairing grown from `seed` as the image of... `image`, corner `c`
    /// of the one being corner `sigma[c]` of the other, out across faces
    /// to every block it reaches — or how many blocks it had paired when
    /// something did not match, and what.
    ///
    /// The piece reached may be paired with itself — a structure across
    /// the plane — or with another piece, its image on the other side; in
    /// the first case, the pairing undone has to be itself.
    fn grow(
        &self,
        seed: usize,
        image: usize,
        sigma: [usize; 8],
        settled: &[Option<(usize, [usize; 8])>],
    ) -> Result<Grown, (usize, String)> {
        let mut to: HashMap<NodeId, NodeId> = HashMap::new();
        let mut from: HashMap<NodeId, NodeId> = HashMap::new();
        let mut paired: HashMap<usize, (usize, [usize; 8])> = HashMap::new();
        let mut taken: HashMap<usize, usize> = HashMap::new();
        let mut order: Vec<usize> = Vec::new();
        let mut queue = VecDeque::from([(seed, image, sigma)]);
        let fail = |paired: &HashMap<usize, _>, why: String| Err((paired.len(), why));
        while let Some((x, y, s)) = queue.pop_front() {
            if let Some(&(y0, s0)) = paired.get(&x) {
                if (y0, s0) != (y, s) {
                    return fail(
                        &paired,
                        format!(
                            "going round, block {} comes out the image of block {} one way and \
                             of block {} another",
                            self.name(x),
                            self.name(y0),
                            self.name(y)
                        ),
                    );
                }
                continue;
            }
            if settled[y].is_some() {
                return fail(
                    &paired,
                    format!(
                        "block {} would be the image of block {}, which is already another's",
                        self.name(y),
                        self.name(x)
                    ),
                );
            }
            if let Some(&other) = taken.get(&y) {
                return fail(
                    &paired,
                    format!(
                        "blocks {} and {} would have the same image, block {}",
                        self.name(other),
                        self.name(x),
                        self.name(y)
                    ),
                );
            }
            for (c, &sc) in s.iter().enumerate() {
                let (n, m) = (self.corners[x][c], self.corners[y][sc]);
                if to.get(&n).is_some_and(|&was| was != m)
                    || from.get(&m).is_some_and(|&was| was != n)
                {
                    return fail(
                        &paired,
                        format!(
                            "node {} of block {} would have two images",
                            self.blocking.node_name(n),
                            self.name(x)
                        ),
                    );
                }
                to.insert(n, m);
                from.insert(m, n);
            }
            paired.insert(x, (y, s));
            taken.insert(y, x);
            order.push(x);

            for slot in 0..6 {
                let other_slot = face_image(&s, slot);
                match (self.across[x][slot], self.across[y][other_slot]) {
                    (None, None) => {}
                    (Some(a), None) => {
                        return fail(
                            &paired,
                            format!(
                                "block {} has block {} beside it across a face, where its image, \
                                 block {}, has nothing",
                                self.name(x),
                                self.name(a),
                                self.name(y)
                            ),
                        )
                    }
                    (None, Some(b)) => {
                        return fail(
                            &paired,
                            format!(
                                "block {} has nothing beside it across a face, where its image, \
                                 block {}, has block {}",
                                self.name(x),
                                self.name(y),
                                self.name(b)
                            ),
                        )
                    }
                    (Some(a), Some(b)) => {
                        if let Some(&(b0, _)) = paired.get(&a) {
                            if b0 != b {
                                return fail(
                                    &paired,
                                    format!(
                                        "block {} comes out the image of block {} one way and \
                                         of block {} another",
                                        self.name(a),
                                        self.name(b0),
                                        self.name(b)
                                    ),
                                );
                            }
                            continue;
                        }
                        // The face they share fixes how the neighbour's
                        // corners go.
                        let shared: Vec<usize> = (0..8)
                            .filter(|&c| to.contains_key(&self.corners[a][c]))
                            .collect();
                        let fit = self.maps.iter().find(|(map, _)| {
                            shared
                                .iter()
                                .all(|&c| to[&self.corners[a][c]] == self.corners[b][map[c]])
                        });
                        match fit {
                            Some((map, true)) => queue.push_back((a, b, *map)),
                            _ => {
                                return fail(
                                    &paired,
                                    format!(
                                        "block {} cannot be the image of block {}: their corners \
                                         do not go round the same way",
                                        self.name(b),
                                        self.name(a)
                                    ),
                                )
                            }
                        }
                    }
                }
            }
        }
        // Paired with itself, a pairing has to be its own undoing.
        for (n, m) in &to {
            if let Some(&back) = to.get(m) {
                if back != *n {
                    return fail(
                        &paired,
                        format!(
                            "node {} goes to node {}, which goes on to node {} rather than back",
                            self.blocking.node_name(*n),
                            self.blocking.node_name(*m),
                            self.blocking.node_name(back)
                        ),
                    );
                }
            }
        }
        Ok(order
            .into_iter()
            .map(|x| {
                let (y, s) = paired[&x];
                (x, y, s)
            })
            .collect())
    }
}

impl Pairing {
    /// Make a mesh of the paired blocks exactly symmetric: each mesh node
    /// and its image put halfway between where they are and where the
    /// other's reflection is, and a node that is its own image put in the
    /// plane. How many nodes moved; refused when two paired blocks are
    /// meshed differently, or a mesh node comes out with two images.
    pub fn symmetrize_mesh(&self, mesh: &mut Mesh, r: &Reflection) -> Result<usize, String> {
        // Each block's grid: its mesh nodes by where they are in it.
        let mut grids: HashMap<CellId, Lattice> = HashMap::new();
        for (h, hex) in mesh.hexes.iter().enumerate() {
            let (grid, size) = grids.entry(mesh.blocks[h]).or_default();
            let [i, j, k] = mesh.cells[h];
            for (c, u) in UNIT.iter().enumerate() {
                let at = [i + u[0] as u32, j + u[1] as u32, k + u[2] as u32];
                for axis in 0..3 {
                    size[axis] = size[axis].max(at[axis]);
                }
                grid.insert(at, hex[c]);
            }
        }
        let mut image: HashMap<u32, u32> = HashMap::new();
        let mut pair = |a: u32, b: u32| -> Result<(), String> {
            for (n, m) in [(a, b), (b, a)] {
                if let Some(&was) = image.get(&n) {
                    if was != m {
                        return Err(format!(
                            "mesh node {n} would have two images, {was} and {m}"
                        ));
                    }
                }
                image.insert(n, m);
            }
            Ok(())
        };
        for (x, y, map) in &self.blocks {
            let (Some((gx, nx)), Some((gy, ny))) = (grids.get(x), grids.get(y)) else {
                continue;
            };
            let map = map.map(|c| c as usize);
            // The renaming of the corners as a renaming of the axes: where
            // corner 0 goes says which axes are turned round, where the
            // corner along each axis goes says which axis it becomes.
            let origin = UNIT[map[0]];
            let mut axis_to = [0usize; 3];
            for (k, along) in [1usize, 3, 4].iter().enumerate() {
                let to = UNIT[map[*along]];
                axis_to[k] = (0..3).find(|&a| to[a] != origin[a]).expect("an edge");
            }
            for k in 0..3 {
                if nx[k] != ny[axis_to[k]] {
                    return Err(format!(
                        "blocks {x} and {y} are each other's image and are not meshed alike: \
                         {} cells against {}",
                        nx[k], ny[axis_to[k]]
                    ));
                }
            }
            for (at, &node) in gx {
                let mut there = [0u32; 3];
                for k in 0..3 {
                    let a = axis_to[k];
                    there[a] = if origin[a] == 1 { ny[a] - at[k] } else { at[k] };
                }
                let other = *gy.get(&there).ok_or_else(|| {
                    format!("block {y} has no mesh node where block {x}'s image is")
                })?;
                pair(node, other)?;
            }
        }
        let mut moved = 0;
        for (&n, &m) in &image {
            if n > m {
                continue;
            }
            let (n, m) = (n as usize, m as usize);
            if n == m {
                mesh.points[n] = r.onto(mesh.points[n]);
            } else {
                let (p, q) = (mesh.points[n], r.reflect(mesh.points[m]));
                let half = [0, 1, 2].map(|k| 0.5 * (p[k] + q[k]));
                mesh.points[n] = half;
                mesh.points[m] = r.reflect(half);
            }
            moved += 1;
        }
        Ok(moved)
    }
}

/// A pairing grown, kept only when it is a pairing **across the plane**:
/// each block and its image on the two sides of it, and a block its own
/// image reaching across it. Any piece of blocks is its own image in some
/// way or other — a cube is, eight ways — and a pairing that takes a block
/// on one side to itself would make it symmetric by folding it onto the
/// plane.
fn across_the_plane(
    found: Grown,
    ctx: &Grow<'_>,
    corners: &[[NodeId; 8]],
    height: impl Fn(NodeId) -> f64,
) -> Result<Grown, (usize, String)> {
    let range = |b: usize| {
        corners[b]
            .iter()
            .map(|n| height(*n))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), h| {
                (lo.min(h), hi.max(h))
            })
    };
    let middle = |b: usize| corners[b].iter().map(|n| height(*n)).sum::<f64>() / 8.0;
    for &(x, y, _) in &found {
        let fine = if x == y {
            let (lo, hi) = range(x);
            lo < 0.0 && hi > 0.0
        } else {
            middle(x) * middle(y) <= 0.0
        };
        if !fine {
            let why = if x == y {
                format!(
                    "block {} would be its own image, and it does not reach across the plane",
                    ctx.name(x)
                )
            } else {
                format!(
                    "blocks {} and {} would be each other's image, on the same side of the plane",
                    ctx.name(x),
                    ctx.name(y)
                )
            };
            return Err((found.len(), why));
        }
    }
    Ok(found)
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_the_ways_of_naming_a_cube_again_turn_it_inside_out() {
        let maps = cube_maps();
        assert_eq!(maps.len(), 48);
        assert_eq!(maps.iter().filter(|m| m.1).count(), 24);
        // All different, and each a renaming of the eight corners.
        for (k, (map, _)) in maps.iter().enumerate() {
            let mut seen = *map;
            seen.sort_unstable();
            assert_eq!(seen, [0, 1, 2, 3, 4, 5, 6, 7]);
            assert!(maps[..k].iter().all(|(m, _)| m != map));
        }
        // Top for bottom is inside out; naming the same is not.
        let find = |m: [usize; 8]| maps.iter().find(|x| x.0 == m).unwrap().1;
        assert!(find(FLIP));
        assert!(!find([0, 1, 2, 3, 4, 5, 6, 7]));
    }
}
