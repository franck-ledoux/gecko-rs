//! Finding the nearest facet of an entity without looking at all of them.
//!
//! A point is put on a surface by finding the triangle of it nearest the
//! point. Looking at every triangle costs as many as the surface has, and a
//! far field meshed finely has hundreds of thousands: smoothing a few
//! hundred nodes onto one took minutes. A tree of boxes round the triangles
//! — each box round the ones below it — answers the same question looking
//! at a handful, since a box farther than the nearest triangle found so far
//! cannot hold a nearer one.
//!
//! The answer is the one the plain search gives, ties included: of the
//! facets at the least distance, the first in the entity's own order.

/// Facets in one leaf of the tree, at most.
const LEAF: usize = 8;

/// One box of the tree: a leaf holding `count` facets from `start` in
/// [`Tree::order`], or, with no facets, the parent of the two boxes at
/// `first` and `first + 1`.
#[derive(Clone, Debug)]
struct Node {
    lo: [f64; 3],
    hi: [f64; 3],
    start: u32,
    count: u32,
    first: u32,
}

/// A tree of boxes round the facets of one entity — triangles or segments,
/// it does not matter which: it is given each one's box.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
    /// The facets, by their index in the entity, in the order the leaves
    /// hold them.
    order: Vec<u32>,
}

impl Tree {
    /// The tree round facets whose boxes are `boxes`, in the entity's order.
    pub(crate) fn of(boxes: &[([f64; 3], [f64; 3])]) -> Tree {
        let mut tree = Tree {
            nodes: Vec::with_capacity(2 * boxes.len() / LEAF + 1),
            order: (0..boxes.len() as u32).collect(),
        };
        if boxes.is_empty() {
            return tree;
        }
        let middles: Vec<[f64; 3]> = boxes
            .iter()
            .map(|(lo, hi)| [0, 1, 2].map(|k| 0.5 * (lo[k] + hi[k])))
            .collect();
        tree.nodes.push(Node {
            lo: [0.0; 3],
            hi: [0.0; 3],
            start: 0,
            count: 0,
            first: 0,
        });
        // Built without recursion, so a long thin entity cannot run the
        // stack out.
        let mut todo = vec![(0usize, 0usize, boxes.len())];
        while let Some((at, start, end)) = todo.pop() {
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            let (mut mlo, mut mhi) = (lo, hi);
            for &i in &tree.order[start..end] {
                let (blo, bhi) = boxes[i as usize];
                let m = middles[i as usize];
                for k in 0..3 {
                    lo[k] = lo[k].min(blo[k]);
                    hi[k] = hi[k].max(bhi[k]);
                    mlo[k] = mlo[k].min(m[k]);
                    mhi[k] = mhi[k].max(m[k]);
                }
            }
            tree.nodes[at].lo = lo;
            tree.nodes[at].hi = hi;
            if end - start <= LEAF {
                tree.nodes[at].start = start as u32;
                tree.nodes[at].count = (end - start) as u32;
                continue;
            }
            // Halved across the longest spread of the middles.
            let axis = (0..3)
                .max_by(|&a, &b| (mhi[a] - mlo[a]).total_cmp(&(mhi[b] - mlo[b])))
                .unwrap_or(0);
            let half = start + (end - start) / 2;
            tree.order[start..end].select_nth_unstable_by(half - start, |&a, &b| {
                middles[a as usize][axis].total_cmp(&middles[b as usize][axis])
            });
            let first = tree.nodes.len();
            for _ in 0..2 {
                tree.nodes.push(Node {
                    lo: [0.0; 3],
                    hi: [0.0; 3],
                    start: 0,
                    count: 0,
                    first: 0,
                });
            }
            tree.nodes[at].first = first as u32;
            todo.push((first, start, half));
            todo.push((first + 1, half, end));
        }
        tree
    }

    /// The facet nearest `p`, how far it is and what `measure` said of it:
    /// `measure` gives a facet's distance from `p` and anything else worth
    /// keeping. Of facets equally near, the first in the entity's order.
    pub(crate) fn nearest<T>(
        &self,
        p: [f64; 3],
        measure: impl Fn(usize) -> (f64, T),
    ) -> Option<(usize, f64, T)> {
        let mut best: Option<(usize, f64, T)> = None;
        if self.nodes.is_empty() {
            return None;
        }
        let mut todo = vec![0u32];
        while let Some(at) = todo.pop() {
            let node = &self.nodes[at as usize];
            // A box farther than the best so far cannot hold a nearer facet;
            // one exactly as far can hold an equally near one that comes
            // first, so it is still looked in.
            if best.as_ref().is_some_and(|b| out_of(p, node) > b.1) {
                continue;
            }
            if node.count > 0 {
                let start = node.start as usize;
                for &i in &self.order[start..start + node.count as usize] {
                    let i = i as usize;
                    let (d, kept) = measure(i);
                    let better = match &best {
                        None => true,
                        Some((j, e, _)) => d < *e || (d == *e && i < *j),
                    };
                    if better {
                        best = Some((i, d, kept));
                    }
                }
                continue;
            }
            // The nearer child last, so it is looked in first.
            let (a, b) = (node.first, node.first + 1);
            let (da, db) = (
                out_of(p, &self.nodes[a as usize]),
                out_of(p, &self.nodes[b as usize]),
            );
            if da <= db {
                todo.push(b);
                todo.push(a);
            } else {
                todo.push(a);
                todo.push(b);
            }
        }
        best
    }
}

/// How far `p` is outside a box: nothing inside it.
fn out_of(p: [f64; 3], node: &Node) -> f64 {
    (0..3)
        .map(|k| (node.lo[k] - p[k]).max(p[k] - node.hi[k]).max(0.0).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// The box round some points.
pub(crate) fn bounds<const N: usize>(points: [[f64; 3]; N]) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in points {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
    }

    /// Points scattered without a random generator: the same every run.
    fn scatter(n: usize, seed: u64) -> Vec<[f64; 3]> {
        let mut x = seed;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f64 / (1u64 << 53) as f64
        };
        (0..n).map(|_| [next(), next(), next()]).collect()
    }

    #[test]
    fn the_tree_finds_what_looking_at_every_one_finds() {
        // Points as the facets, some repeated so that ties come up.
        let mut points = scatter(5000, 7);
        points.extend_from_within(0..200);
        let boxes: Vec<_> = points.iter().map(|&p| bounds([p])).collect();
        let tree = Tree::of(&boxes);
        for q in scatter(300, 11) {
            let all = points
                .iter()
                .enumerate()
                .map(|(i, &p)| (i, apart(p, q)))
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
                .unwrap();
            let found = tree.nearest(q, |i| (apart(points[i], q), ())).unwrap();
            assert_eq!((found.0, found.1), all);
        }
    }

    #[test]
    fn a_tree_of_nothing_finds_nothing() {
        assert!(Tree::of(&[]).nearest([0.0; 3], |_| (0.0, ())).is_none());
    }
}
