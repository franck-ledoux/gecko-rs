//! A section through the mesh: the cells whose middle is beyond the plane
//! left out of what the page is sent, the inside where it opened it.

use gecko_cmd::{Metric, Session};
use serde_json::{json, Value};

fn apply(s: &mut Session, command: Value) -> Value {
    let reply: Value = serde_json::from_str(&s.apply_json(&command.to_string())).unwrap();
    assert_eq!(reply["ok"], true, "{command}: {reply}");
    reply
}

/// How many quadrangles the mesh buffer carries: the second count of its
/// header, after the magic, the version and the center.
fn quads(s: &Session) -> u32 {
    let b = s.mesh_buffer();
    u32::from_le_bytes(b[36..40].try_into().unwrap())
}

#[test]
fn a_section_sends_the_skin_of_the_cells_short_of_the_plane() {
    // A unit cube cut into four by four by four cells: 96 quadrangles of
    // skin, sixteen a face.
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "create_cube", "origin": [0, 0, 0], "size": 1 }),
    );
    apply(&mut s, json!({ "op": "mesh", "segments": 4 }));
    assert_eq!(quads(&s), 96);

    // Square to x at the middle: two layers of cells kept, a box of four
    // by four by two, whose skin is 2·16 + 4·8.
    s.set_section(Some([1.0, 0.0, 0.0, 0.5])).unwrap();
    assert_eq!(quads(&s), 64);
    // The scores are of the same quadrangles, in the same order.
    assert_eq!(s.skin_scores(Metric::ScaledJacobian).len(), 64 * 4);
    // Short of the first layer's middles: nothing left.
    s.set_section(Some([1.0, 0.0, 0.0, 0.1])).unwrap();
    assert_eq!(quads(&s), 0);
    // The other way round, three layers: 2·16 + 4·12.
    s.set_section(Some([-1.0, 0.0, 0.0, -0.3])).unwrap();
    assert_eq!(quads(&s), 80);
    // A mesh made while it is on comes cut.
    apply(&mut s, json!({ "op": "mesh", "segments": 4 }));
    assert_eq!(quads(&s), 80);
    // Off: the whole of it.
    s.set_section(None).unwrap();
    assert_eq!(quads(&s), 96);

    // A normal of no length is no plane.
    assert!(s.set_section(Some([0.0, 0.0, 0.0, 1.0])).is_err());
    assert!(s.set_section(Some([f64::NAN, 0.0, 0.0, 1.0])).is_err());
    assert_eq!(s.section(), None);
}

/// The skin as the page gets it: each quadrangle's four corners.
fn skin(s: &Session) -> Vec<[[f64; 3]; 4]> {
    let b = s.mesh_buffer();
    let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let float = |at: usize| f32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as f64;
    let center: Vec<f64> = (0..3)
        .map(|k| f64::from_le_bytes(b[8 + k * 8..16 + k * 8].try_into().unwrap()))
        .collect();
    let (nodes, quads) = (word(32) as usize, word(36) as usize);
    let point = |n: usize| [0, 1, 2].map(|k| float(40 + (n * 3 + k) * 4) + center[k]);
    let start = 40 + nodes * 12;
    (0..quads)
        .map(|q| [0, 1, 2, 3].map(|k| point(word(start + (q * 4 + k) * 4) as usize)))
        .collect()
}

#[test]
fn every_quadrangle_of_the_skin_is_wound_away_from_its_cell() {
    // The page shades a quadrangle by its winding — corners 0, 1, 3 turn
    // about the normal — so the winding has to face out of the cell it is
    // a face of: on the outside of the mesh, and on the inside a section
    // opens. Worked out per cell, not trusted to the order of its corners:
    // a cube reflected in place, x to -x, keeps its corners' order and so
    // has every cell left-handed, going round the other way.
    let mut s = Session::new().unwrap();
    apply(
        &mut s,
        json!({ "op": "create_cube", "origin": [0, 0, 0], "size": 1 }),
    );
    let nodes: Vec<(u32, [f64; 3])> = s
        .blocking()
        .nodes_in_full()
        .map(|(name, at, _, _)| (name.get().unwrap(), at))
        .collect();
    for (node, at) in nodes {
        apply(
            &mut s,
            json!({ "op": "move_node", "node": node, "to": [-at[0], at[1], at[2]] }),
        );
    }
    apply(&mut s, json!({ "op": "mesh", "segments": 4 }));
    // The cube is a box, and so is what a section square to x keeps of
    // it: a face of the skin looks away from the middle of that box.
    let check = |s: &Session, middle_x: f64| {
        let quads = skin(s);
        assert!(!quads.is_empty());
        let boxed = [middle_x, 0.5, 0.5];
        for q in quads {
            let middle: Vec<f64> = (0..3)
                .map(|k| q.iter().map(|p| p[k]).sum::<f64>() / 4.0)
                .collect();
            let u: Vec<f64> = (0..3).map(|k| q[1][k] - q[0][k]).collect();
            let v: Vec<f64> = (0..3).map(|k| q[3][k] - q[0][k]).collect();
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let away: f64 = (0..3).map(|k| n[k] * (middle[k] - boxed[k])).sum();
            assert!(away > 0.0, "{q:?} faces into its box round {boxed:?}");
        }
    };
    check(&s, -0.5);
    // Cut at x = -0.25: the cells up to there kept, a box round -0.625,
    // its new face looking on towards +x.
    s.set_section(Some([1.0, 0.0, 0.0, -0.25])).unwrap();
    check(&s, -0.625);
    // The other way: from -0.75 on, a box round -0.375, its new face
    // looking on towards -x.
    s.set_section(Some([-1.0, 0.0, 0.0, 0.75])).unwrap();
    check(&s, -0.375);
}
