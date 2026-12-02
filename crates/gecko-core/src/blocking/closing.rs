//! What a fun sheet needs of the block structure beyond pillowing: where a
//! sheet can end, and how it goes on through the blocks where it cannot.
//!
//! A sheet along faces of the outer boundary ends, at each edge of its
//! border, on the face of the outer boundary beyond that edge, and its
//! nodes slide along that face. That works where the block behind the
//! sheet's face has that face too — a convex edge, a box's. Where it does
//! not — the face beyond is flush with the sheet's, or rises from it at a
//! concave edge — the sheet cannot end there, and goes on into the blocks.
//!
//! It goes on **as straight as it can**, as a sheet of hexahedra does:
//! round the edge it is stuck at, of the faces between blocks on the
//! layer's side, the one at the angle nearest 180° to the sheet's face.
//! Round an edge with four blocks that is the face opposite; at a concave
//! edge, the face that carries the surface's own plane on through the
//! material, where turning down would leave a block with an angle other
//! than a right one along the edge. Then on from that face's own edges,
//! until every edge of the sheet's border is one it can end at, or the
//! sheet comes round to itself.

use super::*;

impl Blocking {
    /// The blocks either side of a face: one of them nothing for a face of
    /// the outer boundary, both for a face of a patch on nothing.
    pub fn face_blocks(&self, face: CellId) -> Option<[Option<CellId>; 2]> {
        let f = self.faces.get(self.face_at(face)?)?;
        Some(f.sides.map(|s| s.map(|s| self.block_name(s.block))))
    }

    /// One step round an edge: from `block`, across its face along `edge`
    /// other than `face`, the block beyond — nothing when that face is on
    /// the outer boundary. A sheet whose face `face`, taken from `block`,
    /// ends at `edge` can end there only with nothing beyond: its nodes
    /// slide on that face of the outer boundary, which leaves the sheet's
    /// face at an angle. With a block beyond, the outer boundary is further
    /// round, flush with the sheet or past it, and the nodes cannot leave
    /// the sheet's face.
    pub fn block_beyond(
        &self,
        face: CellId,
        block: CellId,
        edge: CellId,
    ) -> Result<Option<CellId>, BlockingError> {
        let f = self.face_at(face).ok_or(BlockingError::NoSuchFace(face))?;
        let b = self
            .block_at(block)
            .ok_or(BlockingError::FaceNotOnBlock(face, block))?;
        let e = self.edge_at(edge).ok_or(BlockingError::NoSuchEdge(edge))?;
        let (_, beyond) = self.step_round(f, b, e)?;
        Ok(beyond.map(|b| self.block_name(b)))
    }

    /// From `block`'s side of `face`, round `edge`: the block's other face
    /// along the edge, and the block across that one, if any.
    fn step_round(
        &self,
        face: FaceId,
        block: BlockId,
        edge: EdgeId,
    ) -> Result<(FaceId, Option<BlockId>), BlockingError> {
        let other = self
            .blocks
            .get(block)
            .expect("live")
            .faces
            .into_iter()
            .find(|g| *g != face && self.faces.get(*g).expect("live").edges.contains(&edge))
            .ok_or(BlockingError::EdgeNotOnFace(
                self.edge_name(edge),
                self.face_name(face),
            ))?;
        let across = self
            .faces
            .get(other)
            .expect("live")
            .sides
            .iter()
            .flatten()
            .find(|s| s.block != block)
            .map(|s| s.block);
        Ok((other, across))
    }

    /// The faces a sheet along `patch` — faces, each with the block the
    /// layer goes into — goes on through, each with the block on the
    /// layer's side, so that it ends only where it can: see the module.
    /// Nothing when it can end where it is.
    pub fn straight_on(
        &self,
        patch: &[(CellId, CellId)],
    ) -> Result<Vec<(CellId, CellId)>, BlockingError> {
        let mut sheet: BTreeMap<FaceId, BlockId> = BTreeMap::new();
        for (face, block) in patch {
            let (f, b) = self
                .face_at(*face)
                .zip(self.block_at(*block))
                .ok_or(BlockingError::FaceNotOnBlock(*face, *block))?;
            sheet.insert(f, b);
        }
        // How many faces of the sheet each edge has: one on its border.
        let mut count: HashMap<EdgeId, usize> = HashMap::new();
        for f in sheet.keys() {
            for e in self.faces.get(*f).expect("live").edges {
                *count.entry(e).or_default() += 1;
            }
        }
        let mut open: VecDeque<(FaceId, EdgeId)> = sheet
            .keys()
            .flat_map(|f| self.faces.get(*f).expect("live").edges.map(|e| (*f, e)))
            .collect();
        let mut added: Vec<(CellId, CellId)> = Vec::new();
        // A face at most once each: past that, something goes round in
        // circles.
        let mut budget = self.faces.len() + 1;
        while let Some((f, e)) = open.pop_front() {
            if count.get(&e) != Some(&1) {
                continue;
            }
            let b = sheet[&f];
            // Round the edge on the layer's side: every face between blocks
            // until the outer boundary, each with the block before it.
            let mut candidates: Vec<(FaceId, BlockId)> = Vec::new();
            let (mut at, mut block) = (f, b);
            loop {
                let (g, across) = self.step_round(at, block, e)?;
                let Some(next) = across else { break };
                if g == f || candidates.len() > self.blocks.len() {
                    break;
                }
                candidates.push((g, block));
                at = g;
                block = next;
            }
            if candidates.is_empty() {
                // The outer boundary right there: it ends.
                continue;
            }
            // The straightest: the angle round the edge nearest a half turn.
            let from = self.away(f, e);
            let (g, side) = candidates
                .into_iter()
                .min_by(|x, y| {
                    let bend = |g: FaceId| 1.0 + dot(from, self.away(g, e));
                    bend(x.0).total_cmp(&bend(y.0))
                })
                .expect("one at least");
            if let Some(was) = sheet.get(&g) {
                if *was != side {
                    return Err(BlockingError::PillowTwoSides(
                        self.edge_name(e),
                        self.face_name(f),
                        self.block_name(b),
                        self.face_name(g),
                        self.block_name(*was),
                    ));
                }
                continue;
            }
            budget = budget.checked_sub(1).ok_or(BlockingError::LostFace)?;
            sheet.insert(g, side);
            added.push((self.face_name(g), self.block_name(side)));
            for e2 in self.faces.get(g).expect("live").edges {
                *count.entry(e2).or_default() += 1;
                open.push_back((g, e2));
            }
        }
        // An edge on the border that cannot be ended at, with nothing to go
        // on through: the sheet would stop inside.
        for (f, b) in &sheet {
            for e in self.faces.get(*f).expect("live").edges {
                if count.get(&e) == Some(&1) && self.step_round(*f, *b, e)?.1.is_some() {
                    return Err(BlockingError::PillowEndsInside(self.edge_name(e)));
                }
            }
        }
        Ok(added)
    }

    /// The unit direction from the middle of `edge` into `face`, square to
    /// the edge: which way the face leaves the edge.
    fn away(&self, face: FaceId, edge: EdgeId) -> [f64; 3] {
        let at = |n: NodeId| self.nodes.get(n).expect("live").at;
        let [p, q] = self.edges.get(edge).expect("live").ends.map(at);
        let corners: Vec<[f64; 3]> = self
            .faces
            .get(face)
            .expect("live")
            .nodes
            .iter()
            .map(|n| at(*n))
            .collect();
        let middle = self.middle(&corners);
        let mid = [0, 1, 2].map(|k| 0.5 * (p[k] + q[k]));
        let along = [0, 1, 2].map(|k| q[k] - p[k]);
        let to = [0, 1, 2].map(|k| middle[k] - mid[k]);
        let l2 = dot(along, along);
        let t = if l2 > 0.0 { dot(to, along) / l2 } else { 0.0 };
        let v = [0, 1, 2].map(|k| to[k] - t * along[k]);
        let n = dot(v, v).sqrt();
        if n > 0.0 {
            v.map(|x| x / n)
        } else {
            v
        }
    }

    /// The mean depth a pillowing of `patch` would draw its nodes in by:
    /// `share` of each face's block, from its centre to the face and back,
    /// averaged over the faces.
    pub fn pillow_depth(
        &self,
        patch: &[(CellId, CellId)],
        share: f64,
    ) -> Result<f64, BlockingError> {
        if !share.is_finite() || share <= 0.0 || share >= 1.0 {
            return Err(BlockingError::BadShare(share));
        }
        if patch.is_empty() {
            return Err(BlockingError::EmptyPatch);
        }
        let mut sum = 0.0;
        for (face, block) in patch {
            let (id, at) = self
                .face_at(*face)
                .zip(self.block_at(*block))
                .ok_or(BlockingError::FaceNotOnBlock(*face, *block))?;
            sum += 2.0 * self.reach(id, at) * share;
        }
        Ok(sum / patch.len() as f64)
    }

    /// From a block's centre to the middle of one of its faces.
    pub(super) fn reach(&self, face: FaceId, block: BlockId) -> f64 {
        let at = |n: &NodeId| self.nodes.get(*n).expect("live").at;
        let corners: Vec<[f64; 3]> = self
            .blocks
            .get(block)
            .expect("live")
            .nodes
            .iter()
            .map(at)
            .collect();
        let points: Vec<[f64; 3]> = self
            .faces
            .get(face)
            .expect("live")
            .nodes
            .iter()
            .map(at)
            .collect();
        let (centre, middle) = (self.middle(&corners), self.middle(&points));
        (0..3)
            .map(|k| (middle[k] - centre[k]).powi(2))
            .sum::<f64>()
            .sqrt()
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
