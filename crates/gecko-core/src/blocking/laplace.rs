//! A Laplacian smoothing of the blocking's corners: each node towards the
//! middle of the nodes an edge joins it to.
//!
//! What it is for is what the other smoothing is not. That one lowers an
//! energy that is not convex — how far each block is from a cube — and from
//! a start that is a little off, or tangled, it can settle somewhere else
//! than a symmetric part would have it: a blocking of a symmetric part, cut
//! a little off the middle, smoothed into a lopsided one. This one is a
//! plain average, worked out for every node from the same positions: one
//! answer, a symmetric blocking stays symmetric, and a start a little off
//! comes back towards the middle rather than away from it. It knows nothing
//! of right angles, which is what the other one is for, afterwards.
//!
//! What a node follows, it is averaged along: a node on a curve over its
//! neighbours along that curve, one on a surface over those along that
//! surface, each put back onto what it follows. A node inside the blocking
//! takes every neighbour.
//!
//! And it is guarded, which is what a Laplacian on its own is not: at a
//! concave corner the average of a node's neighbours can lie outside the
//! blocks round it. A node whose move would leave one of its blocks worse
//! than [`LAPLACE_FLOOR`] — or worse than it was, if it was already below —
//! stays where it was that round.
//!
//! Best followed by a few rounds of the other: from where this one leaves
//! the blocking, a sound and near-symmetric start, squaring the blocks up
//! does not wander.

use super::*;
use crate::quality::hex_quality;

/// The scaled Jacobian below which a Laplacian move is not taken: the
/// worst corner a block it touches may be left with, unless it was worse
/// already, and then no worse than that.
///
/// Half, and not lower: an average pulls the blocks of an o-grid round a
/// pipe towards the pipe's axis, and with a floor of 0.2 it took them there
/// — the worst block of a pipe with a branch from 0.57 to 0.20. And not
/// higher: with no floor at all, every block held to where it was, which
/// node may move comes down to rounding, and a symmetric blocking came out
/// lopsided by a third of the pipe's radius.
pub const LAPLACE_FLOOR: f64 = 0.5;

impl Blocking {
    /// Smooth the corners by averaging: see the module. The nodes that may
    /// move are the same as for [`smooth`](Self::smooth). `share` is how far
    /// each round goes towards the average, every round. Returns how far
    /// the furthest node went in all.
    pub fn smooth_laplace(
        &mut self,
        how: Smoothing<'_>,
        project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>,
    ) -> f64 {
        let share = how.share.clamp(0.0, 1.0);
        if share == 0.0 || how.rounds == 0 {
            return 0.0;
        }
        let movable = self.movable(how.held);
        if movable.is_empty() {
            return 0.0;
        }
        let ids: Vec<NodeId> = self.nodes.iter().map(|(id, _)| id).collect();
        let index: HashMap<NodeId, usize> =
            ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let mut points: Vec<[f64; 3]> = ids
            .iter()
            .map(|id| self.nodes.get(*id).expect("live").at)
            .collect();

        // Each moving node, what it follows, and the nodes it is averaged
        // over: along an edge on what it follows, or any edge for a node
        // inside. In the order the nodes are named, so the same blocking
        // smooths to the same bytes.
        let moving: HashSet<NodeId> = movable.iter().map(|(_, id)| *id).collect();
        let mut around: HashMap<NodeId, Vec<usize>> = HashMap::new();
        for (_, edge) in self.edges.iter() {
            let [a, b] = edge.ends;
            for (x, y) in [(a, b), (b, a)] {
                if !moving.contains(&x) {
                    continue;
                }
                let on = self.nodes.get(x).expect("live").on;
                if on.is_none() || edge.on == on {
                    let list = around.entry(x).or_default();
                    if !list.contains(&index[&y]) {
                        list.push(index[&y]);
                    }
                }
            }
        }
        let nodes: Vec<(usize, Option<On>, Vec<usize>)> = movable
            .iter()
            .filter_map(|(_, id)| {
                let near = around.remove(id)?;
                Some((index[id], self.nodes.get(*id).expect("live").on, near))
            })
            .collect();
        if nodes.is_empty() {
            return 0.0;
        }

        // The blocks: what a move is judged by.
        let hexes: Vec<[usize; 8]> = self
            .blocks
            .iter()
            .map(|(_, b)| b.nodes.map(|n| index[&n]))
            .collect();
        let quality = |s: &[[f64; 3]], k: usize| hex_quality(&hexes[k].map(|n| s[n]));

        let start = points.clone();
        for _ in 0..how.rounds {
            let old = points.clone();
            // Every move from the same positions.
            let mut moved: Vec<usize> = Vec::new();
            for (i, on, near) in &nodes {
                let mut middle = [0.0; 3];
                for n in near {
                    for k in 0..3 {
                        middle[k] += old[*n][k] / near.len() as f64;
                    }
                }
                let mut to = [0, 1, 2].map(|k| old[*i][k] + share * (middle[k] - old[*i][k]));
                if let Some(on) = on {
                    if let Some(onto) = project(*on, to) {
                        to = onto;
                    }
                }
                if apart(to, old[*i]) > 0.0 {
                    points[*i] = to;
                    moved.push(*i);
                }
            }
            if moved.is_empty() {
                break;
            }
            // The guard: a block left below the floor, and below where it
            // was, sends its moved corners back — again, until none is. The
            // same rule for every block, so a symmetric blocking keeps its
            // symmetry here too.
            let before: Vec<f64> = (0..hexes.len()).map(|k| quality(&old, k)).collect();
            let mut back: HashSet<usize> = HashSet::new();
            loop {
                let mut more = false;
                for (k, hex) in hexes.iter().enumerate() {
                    if quality(&points, k) >= before[k].min(LAPLACE_FLOOR) - 1e-12 {
                        continue;
                    }
                    for n in hex {
                        if points[*n] != old[*n] {
                            points[*n] = old[*n];
                            back.insert(*n);
                            more = true;
                        }
                    }
                }
                if !more {
                    break;
                }
            }
            if moved.iter().all(|i| back.contains(i)) {
                break;
            }
        }
        let mut furthest = 0.0_f64;
        for (i, _, _) in &nodes {
            furthest = furthest.max(apart(points[*i], start[*i]));
            self.nodes.get_mut(ids[*i]).expect("live").at = points[*i];
        }
        furthest
    }
}
