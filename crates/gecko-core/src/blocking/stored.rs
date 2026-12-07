//! A block structure as plain data, to be written to a file and read back:
//! its nodes, its edges with their segments and grading, its blocks and
//! its patches — and nothing about a geometry.
//!
//! What a cell is classified on is left out on purpose. A blocking saved
//! over one model is read back over another — a simpler one first, then
//! the real one — and a surface number of the first means nothing on the
//! second. The cells come back on nothing, to be classified again.
//!
//! Cells are named by their place in the lists, not by the ids they had:
//! those are slots of arenas with their history in them, and a blocking
//! read back starts its arenas afresh.

use super::*;
use crate::arena::Idx;

/// A block structure, as data. Nodes are named by where they are in
/// `nodes`, from 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stored {
    /// Where each node is, and whether it is frozen.
    pub nodes: Vec<([f64; 3], bool)>,
    /// Every edge, with what was said of it.
    pub edges: Vec<StoredEdge>,
    /// Each block's eight corners, in the order a block reads them, and
    /// the groups it is in.
    pub blocks: Vec<([usize; 8], u64)>,
    /// The faces that bound no block, wound as they are.
    pub patches: Vec<[usize; 4]>,
}

/// One edge: its two ends, how many segments it is cut into (nought for
/// nobody has said), and how its cells are graded from which end.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredEdge {
    pub ends: [usize; 2],
    pub segments: u32,
    pub grading: Option<(usize, Grading)>,
}

/// Two nodes, the same way round whichever way they were asked for.
fn pair(a: NodeId, b: NodeId) -> [NodeId; 2] {
    if a.raw() <= b.raw() {
        [a, b]
    } else {
        [b, a]
    }
}

fn quad(nodes: [NodeId; 4]) -> [NodeId; 4] {
    let mut key = nodes;
    key.sort_by_key(|n| n.raw());
    key
}

fn bad(what: String) -> BlockingError {
    BlockingError::BadStored(what)
}

impl Blocking {
    /// The block structure as data, classification left out.
    pub fn stored(&self) -> Stored {
        let mut at: HashMap<NodeId, usize> = HashMap::new();
        let mut nodes = Vec::new();
        for (id, node) in self.nodes.iter() {
            at.insert(id, nodes.len());
            nodes.push((node.at, node.frozen));
        }
        let edges = self
            .edges
            .iter()
            .map(|(_, e)| StoredEdge {
                ends: e.ends.map(|n| at[&n]),
                segments: e.segments,
                grading: e.grading.map(|(from, how)| (at[&from], how)),
            })
            .collect();
        let blocks = self
            .blocks
            .iter()
            .map(|(_, b)| (b.nodes.map(|n| at[&n]), b.groups))
            .collect();
        let patches = self
            .faces
            .iter()
            .filter(|(_, f)| f.sides.iter().all(Option::is_none))
            .map(|(_, f)| f.nodes.map(|n| at[&n]))
            .collect();
        Stored {
            nodes,
            edges,
            blocks,
            patches,
        }
    }

    /// A block structure made from data, every cell on nothing.
    ///
    /// Checked as it is read — a corner that is not a node, a block with
    /// the same node twice, a face between three blocks — and then against
    /// every invariant, so that a file edited by hand, or written by a
    /// later version that means something else by it, is refused rather
    /// than half believed.
    pub fn from_stored(stored: &Stored) -> Result<Blocking, BlockingError> {
        let mut b = Blocking::default();
        let nodes: Vec<NodeId> = stored
            .nodes
            .iter()
            .map(|&(at, frozen)| {
                let born = b.nodes.handed_out();
                b.nodes.insert(Node {
                    at,
                    on: None,
                    frozen,
                    born,
                })
            })
            .collect();
        if let Some(k) = stored
            .nodes
            .iter()
            .position(|(at, _)| at.iter().any(|x| !x.is_finite()))
        {
            return Err(bad(format!("node {k} is not at a point")));
        }
        let node = |k: usize| {
            nodes
                .get(k)
                .copied()
                .ok_or_else(|| bad(format!("there is no node {k}")))
        };

        let mut by_pair: HashMap<[NodeId; 2], EdgeId> = HashMap::new();
        for (k, e) in stored.edges.iter().enumerate() {
            let ends = [node(e.ends[0])?, node(e.ends[1])?];
            if ends[0] == ends[1] {
                return Err(bad(format!("edge {k} joins a node to itself")));
            }
            let grading = match e.grading {
                None => None,
                Some((from, how)) => {
                    let from = node(from)?;
                    if !ends.contains(&from) {
                        return Err(bad(format!("edge {k} is graded from a node not its own")));
                    }
                    if let Grading::First(first) = how {
                        if !first.is_finite() || first <= 0.0 {
                            return Err(bad(format!("edge {k}'s first cell is {first} long")));
                        }
                    }
                    Some((from, how))
                }
            };
            let id = b.edges.insert(Edge {
                ends,
                segments: e.segments,
                on: None,
                free: false,
                grading,
            });
            if by_pair.insert(pair(ends[0], ends[1]), id).is_some() {
                return Err(bad(format!("edge {k} joins two nodes already joined")));
            }
        }

        let mut by_quad: HashMap<[NodeId; 4], FaceId> = HashMap::new();
        for (k, (corners, groups)) in stored.blocks.iter().enumerate() {
            let mut corner = [NodeId::from_raw(0); 8];
            for (c, &n) in corners.iter().enumerate() {
                corner[c] = node(n)?;
            }
            if (0..8).any(|i| (i + 1..8).any(|j| corner[i] == corner[j])) {
                return Err(bad(format!("block {k} has the same node twice")));
            }
            let edges = HEX_EDGES.map(|[p, q]| b.stored_edge(&mut by_pair, corner[p], corner[q]));
            let mut faces = [FaceId::from_raw(0); 6];
            let mut sides = [0usize; 6];
            for (slot, of) in HEX_FACES.iter().enumerate() {
                let fnodes = of.map(|c| corner[c]);
                match by_quad.get(&quad(fnodes)) {
                    Some(&face) => {
                        let f = b.faces.get(face).expect("just made");
                        if f.sides[0].is_none() || f.sides[1].is_some() {
                            return Err(bad(format!(
                                "block {k} has a face that is already a patch's, or two \
                                 blocks'"
                            )));
                        }
                        faces[slot] = face;
                        sides[slot] = 1;
                    }
                    None => {
                        let face = b.stored_face(&mut by_pair, fnodes);
                        by_quad.insert(quad(fnodes), face);
                        faces[slot] = face;
                    }
                }
            }
            let block = b.blocks.insert(Block {
                nodes: corner,
                edges,
                faces,
                groups: *groups,
            });
            for slot in 0..6 {
                b.faces.get_mut(faces[slot]).expect("live").sides[sides[slot]] = Some(Side {
                    block,
                    slot: slot as u8,
                });
            }
        }

        for (k, corners) in stored.patches.iter().enumerate() {
            let fnodes = [
                node(corners[0])?,
                node(corners[1])?,
                node(corners[2])?,
                node(corners[3])?,
            ];
            if (0..4).any(|i| (i + 1..4).any(|j| fnodes[i] == fnodes[j])) {
                return Err(bad(format!("patch {k} has the same node twice")));
            }
            if by_quad.contains_key(&quad(fnodes)) {
                return Err(bad(format!(
                    "patch {k} is on the same four nodes as another face"
                )));
            }
            let face = b.stored_face(&mut by_pair, fnodes);
            by_quad.insert(quad(fnodes), face);
        }

        b.forget();
        if let Err(breaches) = b.validate() {
            return Err(bad(breaches
                .first()
                .map(|x| x.0.clone())
                .unwrap_or_default()));
        }
        Ok(b)
    }

    /// The edge between two nodes, made if there is none.
    fn stored_edge(
        &mut self,
        by_pair: &mut HashMap<[NodeId; 2], EdgeId>,
        p: NodeId,
        q: NodeId,
    ) -> EdgeId {
        *by_pair.entry(pair(p, q)).or_insert_with(|| {
            self.edges.insert(Edge {
                ends: [p, q],
                segments: 0,
                on: None,
                free: false,
                grading: None,
            })
        })
    }

    /// A face on four nodes, wound as given, with no side yet.
    fn stored_face(
        &mut self,
        by_pair: &mut HashMap<[NodeId; 2], EdgeId>,
        nodes: [NodeId; 4],
    ) -> FaceId {
        let edges = [0, 1, 2, 3].map(|k| self.stored_edge(by_pair, nodes[k], nodes[(k + 1) % 4]));
        self.faces.insert(Face {
            nodes,
            edges,
            sides: [None, None],
            on: None,
            free: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_blocks_and_a_patch() -> Blocking {
        let mut b = Blocking::new().unwrap();
        let cube = |x: f64| {
            [
                [x, 0.0, 0.0],
                [x + 1.0, 0.0, 0.0],
                [x + 1.0, 1.0, 0.0],
                [x, 1.0, 0.0],
                [x, 0.0, 1.0],
                [x + 1.0, 0.0, 1.0],
                [x + 1.0, 1.0, 1.0],
                [x, 1.0, 1.0],
            ]
        };
        let first = b.add_block(cube(0.0)).unwrap();
        let second = b.add_block(cube(1.0)).unwrap();
        // The face of a block all of whose corners are at x = 1.
        let shared = |b: &Blocking, block: CellId| {
            b.faces_of(block)
                .into_iter()
                .find(|f| f.nodes.iter().all(|n| b.position(*n).unwrap()[0] == 1.0))
                .unwrap()
                .face
        };
        let (f, s) = (shared(&b, first), shared(&b, second));
        b.glue_faces(f, s, |_, _, _| None, |_, _| None).unwrap();
        b.add_face([
            [0.0, 0.0, 5.0],
            [1.0, 0.0, 5.0],
            [1.0, 1.0, 5.0],
            [0.0, 1.0, 5.0],
        ])
        .unwrap();
        b
    }

    #[test]
    fn a_blocking_read_back_is_the_one_written() {
        let mut b = two_blocks_and_a_patch();
        let edge = b.edge_names()[0];
        b.set_sheet_segments(edge, 7).unwrap();
        let (from, _) = b.edge_ends(edge).unwrap();
        b.set_edge_grading(edge, Some((from, Grading::First(0.1))))
            .unwrap();
        let node = b.node_names()[3];
        b.set_frozen(node, true).unwrap();
        let block = b.blocks()[1];
        b.set_in_group(&[block], 2, true).unwrap();
        b.set_node_class(node, Some(On { dim: 2, tag: 4 })).unwrap();

        let stored = b.stored();
        let back = Blocking::from_stored(&stored).unwrap();
        assert_eq!(back.nb_blocks(), 2);
        assert_eq!(back.nb_patches(), 1);
        assert_eq!(back.nb_nodes(), b.nb_nodes());
        assert_eq!(back.nb_edges(), b.nb_edges());
        assert_eq!(back.nb_faces(), b.nb_faces());
        // The same data again, written from what was read.
        assert_eq!(back.stored(), stored);
        assert!(stored
            .edges
            .iter()
            .any(|e| e.segments == 7
                && matches!(e.grading, Some((_, Grading::First(x))) if x == 0.1)));
        assert_eq!(stored.nodes.iter().filter(|n| n.1).count(), 1);
        assert_eq!(stored.blocks.iter().filter(|b| b.1 == 1 << 2).count(), 1);
        // And on nothing, whatever it was on when written.
        assert!(!back.any_classified());
    }

    #[test]
    fn a_broken_blocking_is_refused() {
        let good = two_blocks_and_a_patch().stored();

        let mut far = good.clone();
        far.blocks[0].0[0] = 999;
        assert!(matches!(
            Blocking::from_stored(&far),
            Err(BlockingError::BadStored(m)) if m.contains("no node 999")
        ));

        let mut twice = good.clone();
        twice.blocks[0].0[1] = twice.blocks[0].0[0];
        assert!(Blocking::from_stored(&twice).is_err());

        let mut three = good.clone();
        three.blocks.push(three.blocks[0]);
        assert!(Blocking::from_stored(&three).is_err());
    }
}
