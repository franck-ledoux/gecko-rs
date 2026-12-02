//! Collapsing a chord: the column of blocks through a face flattened along
//! one diagonal of it, and gone.
//!
//! Two opposite corners of a face say it all. The chord through the face
//! is the column of blocks it crosses; in each of them the face it is
//! entered by and the face it leaves by have a diagonal each, the corners
//! joined by the block's edges along the column — the first face's own
//! diagonal carried from face to face. Every such pair of corners becomes
//! one node, so that each block of the column has two of its edges along
//! the column made one: it is flat, and goes. Its four sides close onto
//! each other two by two, each pair sharing the edge not on the diagonal,
//! and the blocks that were either side of them are glued face to face.
//! In two dimensions: every quadrangle of a chord folded along a diagonal.
//!
//! What each merged node is on, where it goes and whether it is frozen is
//! the caller's to say — it has the geometry — and a pair it cannot merge
//! refuses the whole collapse before anything changes.

use super::*;

/// A node, as a collapse sees it: where, on what, frozen.
pub type Corner = ([f64; 3], Option<On>, bool);

/// A collapse worked out: the chord's blocks, and the pairs of nodes to
/// make one.
type Plan = (Vec<BlockId>, Vec<(NodeId, NodeId)>);

/// What a collapse did.
#[derive(Clone, Debug, PartialEq)]
pub struct Collapsed {
    /// The blocks of the chord, gone.
    pub blocks: Vec<CellId>,
    /// Each pair of nodes made one, by the names they had: the first is
    /// the one kept where both were still held once the chord was out —
    /// at the outside of the blocking a corner of the chord's own can be
    /// held by nothing else, and the other takes the place decided.
    pub merged: Vec<(CellId, CellId)>,
}

impl Blocking {
    /// The pairs of nodes a collapse of the chord through `face` along the
    /// diagonal from `a` to `b` would merge, and the chord's blocks.
    fn collapse_plan(&self, face: CellId, a: CellId, b: CellId) -> Result<Plan, BlockingError> {
        let f = self.face_at(face).ok_or(BlockingError::NoSuchFace(face))?;
        let (na, nb) = (
            self.node_at(a).ok_or(BlockingError::NoSuchNode(a))?,
            self.node_at(b).ok_or(BlockingError::NoSuchNode(b))?,
        );
        let corners = self.faces.get(f).expect("live").nodes;
        let (Some(i), Some(j)) = (
            corners.iter().position(|n| *n == na),
            corners.iter().position(|n| *n == nb),
        ) else {
            return Err(BlockingError::NotADiagonal(face, a, b));
        };
        if (i + 4 - j) % 4 != 2 {
            return Err(BlockingError::NotADiagonal(face, a, b));
        }
        let block = self
            .faces
            .get(f)
            .expect("live")
            .sides
            .iter()
            .flatten()
            .next()
            .map(|s| s.block)
            .ok_or(BlockingError::NotABlock(face))?;
        let chord = self.chord_through(face, self.block_name(block))?;

        // The diagonal of every face the chord crosses, carried from the
        // first: in each block, a corner of the face in goes to the corner
        // of the face out at the other end of the block's edge.
        let mut diagonal: HashMap<FaceId, (NodeId, NodeId)> = HashMap::from([(f, (na, nb))]);
        let mut blocks: Vec<BlockId> = Vec::new();
        for step in &chord {
            blocks.push(self.block_at(step.block).expect("live"));
        }
        let mut changed = true;
        while changed {
            changed = false;
            for step in &chord {
                let block = self
                    .blocks
                    .get(self.block_at(step.block).expect("live"))
                    .expect("live");
                let [p, q] = step.through.map(|n| self.face_at(n).expect("live"));
                for (from, to) in [(p, q), (q, p)] {
                    let Some(&(x, y)) = diagonal.get(&from) else {
                        continue;
                    };
                    let far = self.faces.get(to).expect("live").nodes;
                    let across = |n: NodeId| {
                        block.edges.iter().find_map(|e| {
                            let [s, t] = self.edges.get(*e).expect("live").ends;
                            if s == n && far.contains(&t) {
                                Some(t)
                            } else if t == n && far.contains(&s) {
                                Some(s)
                            } else {
                                None
                            }
                        })
                    };
                    let (Some(x2), Some(y2)) = (across(x), across(y)) else {
                        return Err(BlockingError::TangledChord(face));
                    };
                    match diagonal.get(&to) {
                        None => {
                            diagonal.insert(to, (x2, y2));
                            changed = true;
                        }
                        Some(&(u, v)) if (u, v) == (x2, y2) || (u, v) == (y2, x2) => {}
                        // A ring that comes back round with the other
                        // diagonal: no consistent collapse.
                        Some(_) => return Err(BlockingError::TangledChord(face)),
                    }
                }
            }
        }
        let mut pairs: Vec<(NodeId, NodeId)> = Vec::new();
        for (x, y) in diagonal.into_values() {
            if !pairs
                .iter()
                .any(|(u, v)| (*u, *v) == (x, y) || (*u, *v) == (y, x))
            {
                pairs.push((x, y));
            }
        }
        pairs.sort();
        Ok((blocks, pairs))
    }

    /// Collapse the chord through `face` along its diagonal from `a` to
    /// `b`: see the module. `merge` says, for the two nodes of each pair,
    /// what the one they become is — or nothing, to refuse.
    pub fn collapse_chord(
        &mut self,
        face: CellId,
        a: CellId,
        b: CellId,
        merge: impl Fn(Corner, Corner) -> Option<Corner>,
    ) -> Result<Collapsed, BlockingError> {
        let (blocks, pairs) = self.collapse_plan(face, a, b)?;

        // Nothing but the chord may hold both nodes of a pair: a block or a
        // face that did would be flattened with it.
        let chord: HashSet<BlockId> = blocks.iter().copied().collect();
        let inside: HashSet<FaceId> = blocks
            .iter()
            .flat_map(|b| self.blocks.get(*b).expect("live").faces)
            .collect();
        for (x, y) in &pairs {
            if let Some((id, _)) = self.blocks.iter().find(|(id, blk)| {
                !chord.contains(id) && blk.nodes.contains(x) && blk.nodes.contains(y)
            }) {
                return Err(BlockingError::CollapseFlattens(self.block_name(id)));
            }
            if let Some((id, _)) = self
                .faces
                .iter()
                .find(|(id, f)| !inside.contains(id) && f.nodes.contains(x) && f.nodes.contains(y))
            {
                return Err(BlockingError::CollapseFlattens(self.face_name(id)));
            }
        }

        // Where each merged node goes, decided before anything changes.
        let corner = |n: NodeId| {
            let node = self.nodes.get(n).expect("live");
            (node.at, node.on, node.frozen)
        };
        let mut decided: Vec<(NodeId, NodeId, Corner)> = Vec::new();
        let named: Vec<(CellId, CellId)> = pairs
            .iter()
            .map(|(x, y)| (self.node_name(*x), self.node_name(*y)))
            .collect();
        for (x, y) in &pairs {
            let Some(told) = merge(corner(*x), corner(*y)) else {
                return Err(BlockingError::CollapseRefused(
                    self.node_name(*x),
                    self.node_name(*y),
                ));
            };
            decided.push((*x, *y, told));
        }

        // --- the chord out -----------------------------------------------
        let gone: Vec<CellId> = blocks.iter().map(|b| self.block_name(*b)).collect();
        let (mut faces, mut edges, mut nodes) = (Vec::new(), Vec::new(), Vec::new());
        for b in &blocks {
            let was = self.detach_block(*b)?;
            faces.extend(was.faces);
            edges.extend(was.edges);
            nodes.extend(was.nodes);
        }
        self.collect(&faces, &edges, &nodes);

        // --- each pair one node ------------------------------------------
        let mut holders = self.holders();
        let mut kept: Vec<NodeId> = Vec::new();
        for (x, y, (at, on, frozen)) in decided {
            let (live_x, live_y) = (self.nodes.get(x).is_some(), self.nodes.get(y).is_some());
            let keep = match (live_x, live_y) {
                (true, _) => x,
                (false, true) => y,
                (false, false) => continue,
            };
            {
                let node = self.nodes.get_mut(keep).expect("live");
                node.at = at;
                node.on = on;
                node.frozen = frozen;
            }
            if live_x && live_y {
                self.rewrite_node(y, x, &mut holders);
            }
            kept.push(keep);
        }

        // --- the edges that now join the same two nodes, one ---------------
        for n in &kept {
            let held: Vec<EdgeId> = holders.node_edges.get(n).cloned().unwrap_or_default();
            let mut by_ends: HashMap<[NodeId; 2], EdgeId> = HashMap::new();
            for e in held {
                let Some(edge) = self.edges.get(e) else {
                    continue;
                };
                let mut ends = edge.ends;
                ends.sort();
                match by_ends.get(&ends) {
                    None => {
                        by_ends.insert(ends, e);
                    }
                    Some(&keep) if keep != e => {
                        let (on, segments, grading) = {
                            let a = self.edges.get(keep).expect("live");
                            let b = self.edges.get(e).expect("live");
                            (
                                a.on.or(b.on),
                                a.segments.max(b.segments),
                                a.grading.or(b.grading),
                            )
                        };
                        let edge = self.edges.get_mut(keep).expect("live");
                        edge.on = on;
                        edge.segments = segments;
                        edge.grading = grading;
                        self.rewrite_edge(e, keep, &mut holders);
                    }
                    Some(_) => {}
                }
            }
        }

        // --- the faces closed onto each other, one -------------------------
        // Each with the one side it has left, reading it forward: glued,
        // the second's block reads the first backward, which is how two
        // faces that now face each other read.
        for n in &kept {
            let held: Vec<FaceId> = holders.node_faces.get(n).cloned().unwrap_or_default();
            let mut by_nodes: HashMap<[NodeId; 4], FaceId> = HashMap::new();
            for g in held {
                let Some(face) = self.faces.get(g) else {
                    continue;
                };
                let mut key = face.nodes;
                key.sort();
                match by_nodes.get(&key) {
                    None => {
                        by_nodes.insert(key, g);
                    }
                    Some(&keep) if keep != g => {
                        let there = self.faces.get(g).expect("live").clone();
                        let here = self.faces.get(keep).expect("live").clone();
                        let (Some(side), None, Some(_), None) =
                            (there.sides[0], there.sides[1], here.sides[0], here.sides[1])
                        else {
                            return Err(BlockingError::CollapseFlattens(self.face_name(g)));
                        };
                        {
                            let face = self.faces.get_mut(keep).expect("live");
                            face.sides[1] = Some(side);
                            face.on = here.on.or(there.on);
                        }
                        self.blocks.get_mut(side.block).expect("live").faces[side.slot as usize] =
                            keep;
                        self.faces.remove(g);
                    }
                    Some(_) => {}
                }
            }
        }
        self.forget();
        Ok(Collapsed {
            blocks: gone,
            merged: named,
        })
    }
}
