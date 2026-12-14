//! What a smoothing minimizes: how far each block is from a cube.
//!
//! Two terms per cell, each of them one for a perfect cell and growing
//! from there, and neither of them changed by scaling the cell:
//!
//! - **Orthogonality**, corner by corner: `|Â⁻¹|²/3` for the three unit
//!   edges `Â` leaving the corner. One at a right-angled corner, and
//!   infinite as the corner folds flat — which is what keeps a cell from
//!   being turned inside out on the way to anywhere.
//! - **Spacing**: the mean squared edge over the volume to the power two
//!   thirds.
//!   Right angles alone say nothing about where a straight cut through a
//!   row of blocks sits — every place makes the same rectangles — and this
//!   does: two blocks stacked between fixed ends cost least at the same
//!   height.
//!
//! Nothing here but the four operations and square roots, which every
//! platform rounds the same way: the page and the terminal have to land on
//! the same bytes, and a cube root from two maths libraries need not — so
//! the one cube root is [`cube_root`], worked out here.
//!
//! Scale-free on purpose. A plain spring energy pulls every edge shorter,
//! and a blocking whose boundary may slide over a surface would shrink to
//! a point keeping every angle square; here there is nothing to gain by
//! shrinking.
//!
//! A quadrangle of a patch is measured the same way, one dimension down.

use std::collections::HashMap;

use crate::blocking::{newton, Remembered};
use crate::cells::{apart, On};

/// How much the corners weigh against the spacing. One each: a cube
/// scores one on both.
pub const ORTHOGONALITY: f64 = 1.0;

/// The scaled Jacobian no corner is let fall below by a smoothing, unless
/// it was below it already — in which case it is not let fall further.
pub const FLOOR: f64 = 0.2;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let n = dot(a, a).sqrt();
    (n > 1e-300).then(|| a.map(|x| x / n))
}

/// One corner of a hexahedron: its orthogonality term, and its scaled
/// Jacobian signed by the block's handedness — positive while the corner
/// is the right way out.
pub fn hex_corner(at: [f64; 3], sides: [[f64; 3]; 3], hand: f64) -> (f64, f64) {
    let (Some(u), Some(v), Some(w)) = (
        unit(sub(sides[0], at)),
        unit(sub(sides[1], at)),
        unit(sub(sides[2], at)),
    ) else {
        return (f64::INFINITY, 0.0);
    };
    let (vw, wu, uv) = (cross(v, w), cross(w, u), cross(u, v));
    let det = dot(u, vw) * hand;
    if det.abs() < 1e-300 {
        return (f64::INFINITY, 0.0);
    }
    let phi = (dot(vw, vw) + dot(wu, wu) + dot(uv, uv)) / (3.0 * det * det);
    (phi, det)
}

/// A hexahedron's energy, and its worst signed scaled Jacobian. Corners
/// numbered as [`crate::HEX_CORNER_EDGES`] numbers them.
pub fn hex(at: &[[f64; 3]; 8], hand: f64) -> (f64, f64) {
    let mut corners = 0.0;
    let mut worst = f64::INFINITY;
    let mut volume = 0.0;
    for (c, sides) in crate::HEX_CORNER_EDGES.iter().enumerate() {
        let (phi, det) = hex_corner(at[c], sides.map(|s| at[s]), hand);
        corners += phi;
        worst = worst.min(det);
        let e = sides.map(|s| sub(at[s], at[c]));
        volume += dot(e[0], cross(e[1], e[2])) * hand / 8.0;
    }
    let squares: f64 = crate::HEX_EDGES
        .iter()
        .map(|[a, b]| {
            let e = sub(at[*b], at[*a]);
            dot(e, e)
        })
        .sum();
    let spacing = if volume > 0.0 {
        squares / 12.0 / (cube_root(volume) * cube_root(volume))
    } else {
        f64::INFINITY
    };
    (spacing + ORTHOGONALITY * corners / 8.0, worst)
}

/// A quadrangle of a patch: its energy, and the worst sine of a corner
/// measured against the normal it was laid with — negative once it has
/// folded over.
pub fn quad(at: &[[f64; 3]; 4], normal: [f64; 3]) -> (f64, f64) {
    let mut corners = 0.0;
    let mut worst = f64::INFINITY;
    let mut area = 0.0;
    let mut squares = 0.0;
    for k in 0..4 {
        let (u, v) = (sub(at[(k + 1) % 4], at[k]), sub(at[(k + 3) % 4], at[k]));
        squares += dot(u, u);
        let n = cross(u, v);
        let lengths = (dot(u, u) * dot(v, v)).sqrt();
        let sine = if lengths > 1e-300 {
            dot(n, normal) / lengths
        } else {
            0.0
        };
        worst = worst.min(sine);
        corners += if sine.abs() > 1e-300 {
            1.0 / (sine * sine)
        } else {
            f64::INFINITY
        };
        area += dot(n, normal) / 4.0;
    }
    let spacing = if area > 0.0 {
        squares / 4.0 / area
    } else {
        f64::INFINITY
    };
    (spacing + ORTHOGONALITY * corners / 4.0, worst)
}

/// Where an untangling aims every corner of a cell turned inside out: the
/// volume of the corner, over the cube of the cell's mean edge, at least
/// this high. A unit cube's corners are at one.
pub const UNTANGLE_TARGET: f64 = 0.1;

/// How a corner short of [`UNTANGLE_TARGET`] is charged: the square of how
/// far short it is. Zero for a corner already there, finite however badly
/// folded — which is the point. The energy of a cell turned inside out is
/// infinite, and a smoothing that weighed it that way could never find a
/// step that lowered the whole, so one inverted block anywhere stopped every
/// node everywhere.
///
/// Measured by the corner's volume rather than its scaled Jacobian. The
/// scaled Jacobian stops at minus one, and a corner folded right over sits
/// on that floor with nothing sloping away from it: an untangling measured
/// that way stalled with the node still on the wrong side. The volume keeps
/// growing the further the node goes, so there is always a way back.
fn short_of_target(volume: f64) -> f64 {
    let short = (UNTANGLE_TARGET - volume).max(0.0);
    short * short
}

/// A hexahedron's mean edge: the size its untangling is measured against.
pub fn hex_size(at: &[[f64; 3]; 8]) -> f64 {
    crate::HEX_EDGES
        .iter()
        .map(|[a, b]| {
            let e = sub(at[*b], at[*a]);
            dot(e, e).sqrt()
        })
        .sum::<f64>()
        / 12.0
}

/// A quadrangle's mean side, the same for a patch.
pub fn quad_size(at: &[[f64; 3]; 4]) -> f64 {
    (0..4)
        .map(|k| {
            let e = sub(at[(k + 1) % 4], at[k]);
            dot(e, e).sqrt()
        })
        .sum::<f64>()
        / 4.0
}

/// What untangling a hexahedron costs: the shortfall of each of its eight
/// corners, numbered as [`crate::HEX_CORNER_EDGES`] numbers them, with each
/// corner's volume measured against `size` cubed.
///
/// `size` is how big the cell was when the smoothing began, not how big it
/// is now. Measured against its own present size, a corner's volume says
/// nothing about scale, and a patch free to slide drew itself in by a
/// third to unfold one quadrangle — as readily as it pushed the folded
/// corner back out.
pub fn hex_tangle(at: &[[f64; 3]; 8], hand: f64, size: f64) -> f64 {
    let scale = size * size * size;
    if scale <= 1e-300 {
        return 8.0 * short_of_target(0.0);
    }
    crate::HEX_CORNER_EDGES
        .iter()
        .enumerate()
        .map(|(c, sides)| {
            let e = sides.map(|s| sub(at[s], at[c]));
            short_of_target(dot(e[0], cross(e[1], e[2])) * hand / scale)
        })
        .sum()
}

/// The same for a quadrangle of a patch: each corner's area, measured
/// against the normal it was laid with, over `size` squared.
pub fn quad_tangle(at: &[[f64; 3]; 4], normal: [f64; 3], size: f64) -> f64 {
    let scale = size * size;
    if scale <= 1e-300 {
        return 4.0 * short_of_target(0.0);
    }
    (0..4)
        .map(|k| {
            let (u, v) = (sub(at[(k + 1) % 4], at[k]), sub(at[(k + 3) % 4], at[k]));
            short_of_target(dot(cross(u, v), normal) / scale)
        })
        .sum()
}

/// Which way a hexahedron's corners turn: the sign of its volume as
/// numbered, so that a block numbered left-handed is not taken for one
/// turned inside out.
pub fn handedness(at: &[[f64; 3]; 8]) -> f64 {
    let mut volume = 0.0;
    for (c, sides) in crate::HEX_CORNER_EDGES.iter().enumerate() {
        let e = sides.map(|s| sub(at[s], at[c]));
        volume += dot(e[0], cross(e[1], e[2]));
    }
    if volume < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// A hexahedron's volume as numbered: positive when its corners turn the
/// right-handed way.
pub fn volume(at: &[[f64; 3]; 8]) -> f64 {
    let mut volume = 0.0;
    for (c, sides) in crate::HEX_CORNER_EDGES.iter().enumerate() {
        let e = sides.map(|s| sub(at[s], at[c]));
        volume += dot(e[0], cross(e[1], e[2])) / 8.0;
    }
    volume
}

/// The normal a quadrangle was laid with: the sum of its corners' cross
/// products, made unit.
pub fn normal_of(at: &[[f64; 3]; 4]) -> [f64; 3] {
    let mut n = [0.0; 3];
    for k in 0..4 {
        let c = cross(sub(at[(k + 1) % 4], at[k]), sub(at[(k + 3) % 4], at[k]));
        for i in 0..3 {
            n[i] += c[i];
        }
    }
    unit(n).unwrap_or([0.0, 0.0, 1.0])
}

/// The cube root of a positive number, the same to the last bit on every
/// platform: a first guess read off the exponent, then Newton's iteration,
/// which uses nothing but the four operations.
pub fn cube_root(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    // A third of the exponent, roughly, by integer arithmetic on the bits.
    let bits = x.to_bits();
    let mut y = f64::from_bits(bits / 3 + 0x2A9F_7893_782D_A1CE);
    for _ in 0..8 {
        y = (2.0 * y + x / (y * y)) / 3.0;
    }
    y
}

/// One smoothing, of any points over any cells: what
/// [`crate::Blocking::smooth`] runs on the corners of a blocking, and what
/// the control nets of a curved blocking are smoothed by too — each of
/// their control points a node like any other.
///
/// `points` are moved in place: those in `movable`, each with what it
/// follows, which `project` puts it back onto. `hexes` are weighed with
/// the handedness each was numbered with, `quads` — quadrangles of
/// patches, bounding no hexahedron — as they lie now. Returns how far the
/// furthest point went.
pub fn relax(
    points: &mut [[f64; 3]],
    hexes: &[([usize; 8], f64)],
    quads: &[[usize; 4]],
    movable: &[(usize, Option<On>)],
    rounds: u32,
    share: f64,
    project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>,
) -> f64 {
    // What is weighed, and how big each was when the smoothing began,
    // which is what untangling it is measured against.
    let blocks: Vec<([usize; 8], f64, f64)> = hexes
        .iter()
        .map(|(nodes, hand)| (*nodes, *hand, hex_size(&nodes.map(|n| points[n]))))
        .collect();
    let quads: Vec<([usize; 4], [f64; 3], f64)> = quads
        .iter()
        .map(|nodes| {
            let at = nodes.map(|n| points[n]);
            (*nodes, normal_of(&at), quad_size(&at))
        })
        .collect();
    let follows: HashMap<usize, Option<On>> = movable.iter().copied().collect();
    let movable: Vec<(usize, usize)> = movable.iter().map(|(i, _)| (*i, *i)).collect();

    // Which cells each moving node is a corner of: a node's move is
    // weighed by those and nothing else.
    let mut touching: HashMap<usize, (Vec<usize>, Vec<usize>)> = HashMap::new();
    for &(_, id) in &movable {
        touching.insert(id, (Vec::new(), Vec::new()));
    }
    for (k, (nodes, _, _)) in blocks.iter().enumerate() {
        for n in nodes {
            if let Some(t) = touching.get_mut(n) {
                if !t.0.contains(&k) {
                    t.0.push(k);
                }
            }
        }
    }
    for (k, (nodes, _, _)) in quads.iter().enumerate() {
        for n in nodes {
            if let Some(t) = touching.get_mut(n) {
                if !t.1.contains(&k) {
                    t.1.push(k);
                }
            }
        }
    }

    let place = |s: &[[f64; 3]], n: usize| s[n];
    // A cell's energy and its worst corner, as the nodes now stand.
    //
    // In a round that begins with anything tangled, every cell is
    // weighed by what untangling it costs instead: a tangled cell's own
    // energy is infinite or walled in on the wrong side of zero, and a
    // single inverted block used to stop every node everywhere. Once
    // nothing is tangled, the rounds go back to squaring cells up.
    let block = |s: &[[f64; 3]], k: usize, tangled: &[bool]| {
        let (nodes, hand, size) = blocks[k];
        let at = nodes.map(|n| place(s, n));
        let (energy, worst) = hex(&at, hand);
        if tangled[k] {
            (hex_tangle(&at, hand, size), worst)
        } else {
            (energy, worst)
        }
    };
    let face = |s: &[[f64; 3]], k: usize, tangled: &[bool]| {
        let (nodes, normal, size) = quads[k];
        let at = nodes.map(|n| place(s, n));
        let (energy, worst) = quad(&at, normal);
        if tangled[k] {
            (quad_tangle(&at, normal, size), worst)
        } else {
            (energy, worst)
        }
    };
    // The whole of it: the sum, and the worst corner of the cells that
    // are not tangled. Those are the ones the floor protects; a tangled
    // one is on its way up, and what it is charged already says so.
    let total = |s: &[[f64; 3]], tb: &[bool], tq: &[bool]| {
        let mut energy = 0.0;
        let mut worst = f64::INFINITY;
        for k in 0..blocks.len() {
            let (e, w) = block(s, k, tb);
            energy += e;
            if !tb[k] {
                worst = worst.min(w);
            }
        }
        for k in 0..quads.len() {
            let (e, w) = face(s, k, tq);
            energy += e;
            if !tq[k] {
                worst = worst.min(w);
            }
        }
        (energy, worst)
    };
    // Which cells are tangled, as the nodes now stand: those with a
    // corner turned the wrong way, or with no energy a step could lower.
    //
    // A corner's term grows without bound as it folds flat from either
    // side, so a corner already through zero is walled in on the wrong
    // side — its energy finite, and no step across the wall ever lower.
    let none_b = vec![false; blocks.len()];
    let none_q = vec![false; quads.len()];
    let broken = |(energy, worst): (f64, f64)| !energy.is_finite() || worst <= 0.0;
    let tangles = |s: &[[f64; 3]]| -> (Vec<bool>, Vec<bool>) {
        (
            (0..blocks.len())
                .map(|k| broken(block(s, k, &none_b)))
                .collect(),
            (0..quads.len())
                .map(|k| broken(face(s, k, &none_q)))
                .collect(),
        )
    };
    // How big things are round a node: the step a derivative is taken
    // over, and the furthest one move may go.
    let reach = |s: &[[f64; 3]], id: usize| {
        let here = place(s, id);
        let (bs, qs) = &touching[&id];
        let mut longest = 0.0f64;
        for k in bs {
            for n in blocks[*k].0 {
                longest = longest.max(apart(here, place(s, n)));
            }
        }
        for k in qs {
            for n in quads[*k].0 {
                longest = longest.max(apart(here, place(s, n)));
            }
        }
        longest
    };

    let mut furthest = 0.0f64;
    // The first step goes `share` of the way; after that each starts
    // at twice the last one taken, up to a whole one — the line search
    // halves it again where it has to, and a smoothing that keeps
    // halving from the same place every round crawls.
    let mut start = share;
    // The direction last taken, and the slope and Newton step it was
    // built from: conjugate gradients, so that a correction keeps
    // travelling along a row of nodes instead of being found again,
    // one node further, every round.
    let mut last: HashMap<usize, Remembered> = HashMap::new();
    let mut was: Option<(Vec<bool>, Vec<bool>)> = None;
    for _ in 0..rounds {
        let (mut tb, mut tq) = tangles(points);
        // While anything is tangled, everything is weighed by what
        // untangling costs — sound cells included, which cost nothing
        // until a corner of theirs falls below the target. Weighed by
        // their own energy instead, a sound cell's corner has a wall at
        // zero that no step crosses, and a broken block whose mending
        // needed a neighbour to give a little stayed broken.
        let untangling = tb.iter().chain(&tq).any(|t| *t);
        if untangling {
            tb.iter_mut().for_each(|t| *t = true);
            tq.iter_mut().for_each(|t| *t = true);
        }
        // A cell untangled since the last round is weighed differently
        // from now on, and directions remembered from the old weighing
        // would point the conjugate gradients the wrong way.
        if was.as_ref().is_some_and(|(b, q)| *b != tb || *q != tq) {
            last.clear();
        }
        let (before, worst_before) = total(points, &tb, &tq);
        was = Some((tb.clone(), tq.clone()));
        if !before.is_finite() {
            break;
        }
        // Every move worked out from the same positions, so that the
        // answer cannot depend on which node was looked at first — and
        // a configuration that is symmetric stays symmetric.
        let mut steps: Vec<(usize, [f64; 3])> = Vec::with_capacity(movable.len());
        let mut slopes: Vec<[f64; 3]> = Vec::with_capacity(movable.len());
        for &(_, id) in &movable {
            let (bs, qs) = touching[&id].clone();
            let local = |s: &[[f64; 3]]| -> f64 {
                bs.iter().map(|k| block(s, *k, &tb).0).sum::<f64>()
                    + qs.iter().map(|k| face(s, *k, &tq).0).sum::<f64>()
            };
            let size = reach(points, id);
            if size <= 0.0 {
                continue;
            }
            let h = size * 1e-5;
            let from = place(points, id);
            let here = local(points);
            // Probed where the node may go: a node on a surface is
            // weighed sliding over it, not lifted off and dropped back,
            // or the whole of its step is spent where projection
            // throws it away.
            let on = follows[&id];
            let follow = |p: [f64; 3]| on.and_then(|on| project(on, p)).unwrap_or(p);
            // The slope and the curvature, all nine of it: x, y and z
            // pull on each other, and a step that ignores it is
            // halved over and over by the line search.
            let weigh = |s: &mut [[f64; 3]], d: [f64; 3]| -> f64 {
                let p = [0, 1, 2].map(|k| from[k] + d[k]);
                s[id] = follow(p);
                local(s)
            };
            let mut slope = [0.0; 3];
            let mut bend = [[0.0; 3]; 3];
            let mut finite = here.is_finite();
            for a in 0..3 {
                let mut d = [0.0; 3];
                d[a] = h;
                let up = weigh(points, d);
                d[a] = -h;
                let down = weigh(points, d);
                finite &= up.is_finite() && down.is_finite();
                slope[a] = (up - down) / (2.0 * h);
                bend[a][a] = (up - 2.0 * here + down) / (h * h);
                for b in 0..a {
                    let mut d = [0.0; 3];
                    let mut corner = |sa: f64, sb: f64, s: &mut [[f64; 3]]| {
                        d = [0.0; 3];
                        d[a] = sa * h;
                        d[b] = sb * h;
                        weigh(s, d)
                    };
                    let pp = corner(1.0, 1.0, points);
                    let pm = corner(1.0, -1.0, points);
                    let mp = corner(-1.0, 1.0, points);
                    let mm = corner(-1.0, -1.0, points);
                    finite &= [pp, pm, mp, mm].iter().all(|e| e.is_finite());
                    let mixed = (pp - pm - mp + mm) / (4.0 * h * h);
                    bend[a][b] = mixed;
                    bend[b][a] = mixed;
                }
            }
            points[id] = from;
            if !finite {
                continue;
            }
            let step = newton(slope, bend, 0.25 * size);
            steps.push((id, step));
            slopes.push(slope);
        }
        // Polak–Ribière, preconditioned by each node's own Newton step,
        // and started afresh whenever it would not go downhill.
        let dot3 = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (mut up, mut down) = (0.0, 0.0);
        for ((id, z), g) in steps.iter().zip(&slopes) {
            if let Some((g0, z0, _)) = last.get(id) {
                up += dot3(g.map(|x| -x), [0, 1, 2].map(|k| z[k] - z0[k]));
                down += dot3(g0.map(|x| -x), *z0);
            }
        }
        let beta = if down > 0.0 {
            (up / down).max(0.0)
        } else {
            0.0
        };
        let mut directions: Vec<(usize, [f64; 3])> = steps
            .iter()
            .map(|(id, z)| {
                let d0 = last.get(id).map_or([0.0; 3], |l| l.2);
                (*id, [0, 1, 2].map(|k| z[k] + beta * d0[k]))
            })
            .collect();
        let downhill: f64 = directions
            .iter()
            .zip(&slopes)
            .map(|((_, d), g)| dot3(*d, *g))
            .sum();
        if downhill >= 0.0 {
            directions = steps.clone();
        }
        for (((id, z), g), (_, d)) in steps.iter().zip(&slopes).zip(&directions) {
            last.insert(*id, (*g, *z, *d));
        }
        let steps = directions;

        // One length for every move, halved until the whole is better
        // and nothing got worse.
        let olds: Vec<[f64; 3]> = steps.iter().map(|(id, _)| place(points, *id)).collect();
        let mut taken = false;
        let mut length = start;
        for _ in 0..30 {
            let mut longest = 0.0f64;
            for ((id, step), from) in steps.iter().zip(&olds) {
                let mut to = [0, 1, 2].map(|k| from[k] + step[k] * length);
                // Back onto whatever it follows, before anybody judges
                // it: the point to weigh is the one it would end up at.
                if let Some(on) = follows[id] {
                    if let Some(onto) = project(on, to) {
                        to = onto;
                    }
                }
                longest = longest.max(apart(*from, to));
                points[*id] = to;
            }
            let (after, worst_after) = total(points, &tb, &tq);
            let better = after < before - 1e-12 * before.abs().max(1.0);
            // No corner below the floor that was not already there, and
            // one that was no worse: a smoother is not allowed to trade
            // a broken cell for a better average. Above the floor the
            // energy decides — the worst corner of a pillow round a
            // corner of the model is one no smoothing can mend, and a
            // guard that held it would hold everything else too.
            //
            // While something is still tangled, the untangling decides
            // alone. Mending a block turned inside out takes room from
            // the blocks round it, and holding every one of them to its
            // own worst corner left the broken one broken.
            let safe = if untangling {
                true
            } else {
                worst_after >= worst_before.min(FLOOR) - 1e-12
            };
            if better && safe {
                furthest = furthest.max(longest);
                taken = true;
                start = (2.0 * length).min(1.0);
                break;
            }
            for ((id, _), from) in steps.iter().zip(&olds) {
                points[*id] = *from;
            }
            length *= 0.5;
        }
        if !taken {
            // Nowhere better within reach: settled.
            break;
        }
    }
    furthest
}

/// One smoothing of a mesh: [`relax`]'s energy and its Newton step, taken
/// **node by node** — [`MeshSmoothing`] run to the end in one go.
///
/// Returns how far the furthest node went.
pub fn relax_locally(
    points: &mut [[f64; 3]],
    hexes: &[([usize; 8], f64)],
    movable: &[(usize, Option<On>)],
    rounds: u32,
    share: f64,
    project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>,
) -> f64 {
    let mut smoothing =
        MeshSmoothing::new(points, hexes.to_vec(), Vec::new(), movable, rounds, share);
    while !smoothing.advance(points, usize::MAX, &project) {}
    smoothing.furthest()
}

/// A smoothing of a mesh, taken a slice of nodes at a time.
///
/// `relax` moves every node by one length, and takes it only when no cell
/// anywhere got worse — right for the corners of a blocking, where a few
/// dozen nodes move together, and hopeless over a mesh: among thirty
/// thousand cells one always gets worse, the length is halved to nothing,
/// and the whole mesh stays put. Here each node is weighed against its own
/// cells alone, and takes its step when they improve and none of them
/// falls below the floor that was not already there. One after another, in
/// the order the nodes are numbered, each seeing where the last one went:
/// the answer is the same every time, if not symmetric.
///
/// A node with a tangled cell round it is weighed by what untangling costs,
/// as `relax` weighs everything while anything is tangled.
///
/// Quadrangles too — those of faces that bound no block — each weighed as
/// `relax` weighs a quadrangle of a patch, against the normal it had when
/// the smoothing began: a node of a sheet is drawn towards squares the way
/// a node of a block is drawn towards cubes, and one where a sheet meets
/// the blocks is weighed by both.
///
/// In slices, so that a page can draw between them: [`advance`] takes as
/// many nodes as it is given and stops. The nodes are taken in the same
/// order however the slices fall, so a smoothing taken a slice at a time
/// ends exactly where one taken in one go does.
///
/// [`advance`]: Self::advance
pub struct MeshSmoothing {
    hexes: Vec<([usize; 8], f64)>,
    sizes: Vec<f64>,
    touching: Vec<Vec<usize>>,
    /// The quadrangles, each with the normal it was laid with and its size
    /// when the smoothing began.
    quads: Vec<([usize; 4], [f64; 3], f64)>,
    /// Which quadrangles each node is a corner of.
    touching_quads: Vec<Vec<usize>>,
    /// Each node that may move, what it follows, and the directions it may
    /// take.
    frames: Vec<(usize, Option<On>, Vec<[f64; 3]>)>,
    rounds: u32,
    /// Rounds finished.
    round: u32,
    /// The next node of this round, by its place in `frames`.
    cursor: usize,
    /// How far along its Newton step a node goes first, this round.
    length: f64,
    active: Vec<bool>,
    next: Vec<bool>,
    moved: f64,
    furthest: f64,
    stopping: bool,
    done: bool,
}

impl MeshSmoothing {
    pub fn new(
        points: &[[f64; 3]],
        hexes: Vec<([usize; 8], f64)>,
        quads: Vec<[usize; 4]>,
        movable: &[(usize, Option<On>)],
        rounds: u32,
        share: f64,
    ) -> Self {
        let sizes: Vec<f64> = hexes
            .iter()
            .map(|(nodes, _)| hex_size(&nodes.map(|n| points[n])))
            .collect();
        let mut touching: Vec<Vec<usize>> = vec![Vec::new(); points.len()];
        for (k, (nodes, _)) in hexes.iter().enumerate() {
            for n in nodes {
                if !touching[*n].contains(&k) {
                    touching[*n].push(k);
                }
            }
        }
        let quads: Vec<([usize; 4], [f64; 3], f64)> = quads
            .into_iter()
            .map(|nodes| {
                let at = nodes.map(|n| points[n]);
                (nodes, normal_of(&at), quad_size(&at))
            })
            .collect();
        let mut touching_quads: Vec<Vec<usize>> = vec![Vec::new(); points.len()];
        for (k, (nodes, _, _)) in quads.iter().enumerate() {
            for n in nodes {
                if !touching_quads[*n].contains(&k) {
                    touching_quads[*n].push(k);
                }
            }
        }
        // The directions each node may take, found the first time it is
        // looked at — see `directions` — so that setting a smoothing up
        // costs nothing and a page is never held while it is.
        let frames: Vec<(usize, Option<On>, Vec<[f64; 3]>)> = movable
            .iter()
            .map(|&(id, on)| (id, on, Vec::new()))
            .collect();

        let n = points.len();
        MeshSmoothing {
            hexes,
            sizes,
            touching,
            quads,
            touching_quads,
            frames,
            rounds,
            round: 0,
            cursor: 0,
            // The first round goes `share` of each Newton step, and every
            // round after twice as far as the last, up to the whole of it:
            // as `relax` starts, and then without crawling — at a fifth of
            // the way a round, every node was still creeping after twenty.
            length: share.clamp(1e-3, 1.0),
            // Who is looked at in a round: everybody in the first, and then
            // only the nodes next to one that moved. A node whose cells did
            // not change has nowhere better to go than it had.
            active: vec![true; n],
            next: vec![false; n],
            moved: 0.0,
            furthest: 0.0,
            stopping: false,
            done: rounds == 0,
        }
    }

    /// Smooth up to `budget` more nodes; true once the smoothing is over —
    /// its rounds run, a round in which nothing moved, or a stop asked for
    /// and the round it came in finished.
    pub fn advance(
        &mut self,
        points: &mut [[f64; 3]],
        budget: usize,
        project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>,
    ) -> bool {
        let mut spent = 0usize;
        while !self.done && spent < budget {
            if self.cursor == self.frames.len() {
                self.end_round();
                continue;
            }
            let k = self.cursor;
            self.cursor += 1;
            if !self.active[self.frames[k].0] {
                continue;
            }
            spent += 1;
            if self.frames[k].2.is_empty() {
                let (id, on, _) = self.frames[k];
                self.frames[k].2 = self.directions(points, id, on, &project);
            }
            if let Some((went, size)) = self.node(points, k, &project) {
                self.moved = self.moved.max(went);
                if went > 1e-3 * size {
                    let id = self.frames[k].0;
                    let round: Vec<usize> = self.neighbours(id).collect();
                    for n in round {
                        self.next[n] = true;
                    }
                }
            }
        }
        if !self.done && self.cursor == self.frames.len() {
            self.end_round();
        }
        self.done
    }

    fn end_round(&mut self) {
        self.round += 1;
        self.cursor = 0;
        self.active = std::mem::replace(&mut self.next, vec![false; self.active.len()]);
        self.length = (2.0 * self.length).min(1.0);
        self.furthest = self.furthest.max(self.moved);
        self.done = self.moved == 0.0 || self.round >= self.rounds || self.stopping;
        self.moved = 0.0;
    }

    /// Stop at the end of the round under way: a smoothing stopped half
    /// way through a round is one a script could not say, and replaying
    /// it would end somewhere else.
    pub fn stop(&mut self) {
        self.stopping = true;
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// Rounds finished, and how many there are to run.
    pub fn rounds(&self) -> (u32, u32) {
        (self.round, self.rounds)
    }

    /// How far through the round under way, from 0 to 1.
    pub fn through(&self) -> f64 {
        if self.frames.is_empty() {
            1.0
        } else {
            self.cursor as f64 / self.frames.len() as f64
        }
    }

    /// How far the furthest node has gone, in any round.
    pub fn furthest(&self) -> f64 {
        self.furthest.max(self.moved)
    }

    /// The directions a node may move in: all three inside, and along
    /// what it follows otherwise — the two of a surface, the one of a
    /// curve, none of a point. A probe of the slope then moves along them
    /// and is not projected: projecting is most of what a smoothing over a
    /// geometry costs, a probe is a hundred-thousandth of a cell long, and
    /// how far off the surface it strays is the square of that. The step a
    /// node takes is projected, as everything that moves is.
    fn directions(
        &self,
        points: &[[f64; 3]],
        id: usize,
        on: Option<On>,
        project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>,
    ) -> Vec<[f64; 3]> {
        let free = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let Some(on) = on else {
            return free.to_vec();
        };
        let size = self
            .neighbours(id)
            .map(|n| apart(points[id], points[n]))
            .fold(0.0f64, f64::max);
        let here = points[id];
        let foot = project(on, here).unwrap_or(here);
        let mut seen: Vec<[f64; 3]> = free
            .iter()
            .filter_map(|e| {
                let off = project(on, [0, 1, 2].map(|k| here[k] + e[k] * 1e-3 * size))?;
                Some(sub(off, foot))
            })
            .collect();
        // Orthonormal, longest first: what a surface lets a probe along the
        // normal do is nothing, and that one comes out shortest.
        seen.sort_by(|a, b| dot(*b, *b).partial_cmp(&dot(*a, *a)).expect("finite"));
        let mut basis: Vec<[f64; 3]> = Vec::new();
        for v in seen {
            let mut v = v;
            for b in &basis {
                let along = dot(v, *b);
                v = [0, 1, 2].map(|k| v[k] - along * b[k]);
            }
            if basis.len() < on.dim as usize {
                if let Some(u) = unit(v) {
                    basis.push(u);
                }
            }
        }
        basis
    }

    /// The nodes of the cells a node is a corner of, itself among them.
    fn neighbours(&self, id: usize) -> impl Iterator<Item = usize> + '_ {
        let hexes = self.touching[id].iter().flat_map(|k| self.hexes[*k].0);
        let quads = self.touching_quads[id]
            .iter()
            .flat_map(|k| self.quads[*k].0);
        hexes.chain(quads)
    }

    /// One node's move, if it took one: how far it went, and how big its
    /// cells are.
    fn node(
        &self,
        points: &mut [[f64; 3]],
        k: usize,
        project: impl Fn(On, [f64; 3]) -> Option<[f64; 3]>,
    ) -> Option<(f64, f64)> {
        let (id, on, basis) = &self.frames[k];
        let id = *id;
        let (hexes, sizes, quads) = (&self.hexes, &self.sizes, &self.quads);
        let cells = &self.touching[id];
        let faces = &self.touching_quads[id];
        if cells.is_empty() && faces.is_empty() {
            return None;
        }
        let reach = |s: &[[f64; 3]], id: usize| {
            self.neighbours(id)
                .map(|n| apart(s[id], s[n]))
                .fold(0.0f64, f64::max)
        };
        let first = self.length;
        // Its cells as they stand: tangled if any corner of any of them
        // is through zero, and then weighed by what untangling costs.
        let state = |s: &[[f64; 3]], tangled: bool| -> (f64, f64) {
            let mut energy = 0.0;
            let mut worst = f64::INFINITY;
            for &k in cells {
                let (nodes, hand) = hexes[k];
                let at = nodes.map(|n| s[n]);
                let (e, w) = hex(&at, hand);
                energy += if tangled {
                    hex_tangle(&at, hand, sizes[k])
                } else {
                    e
                };
                worst = worst.min(w);
            }
            for &k in faces {
                let (nodes, normal, size) = quads[k];
                let at = nodes.map(|n| s[n]);
                let (e, w) = quad(&at, normal);
                energy += if tangled {
                    quad_tangle(&at, normal, size)
                } else {
                    e
                };
                worst = worst.min(w);
            }
            (energy, worst)
        };
        let tangled = {
            let (e, w) = state(points, false);
            !e.is_finite() || w <= 0.0
        };
        let (here, worst_before) = state(points, tangled);
        if !here.is_finite() {
            return None;
        }
        let from = points[id];
        let size = reach(points, id);
        if size <= 0.0 {
            return None;
        }
        let h = size * 1e-5;
        let m = basis.len();
        let weigh = |s: &mut [[f64; 3]], x: [f64; 3]| -> f64 {
            s[id] = [0, 1, 2].map(|k| from[k] + (0..m).map(|a| x[a] * basis[a][k]).sum::<f64>());
            state(s, tangled).0
        };
        // The slope and the curvature in the directions it may take; the
        // rest of the three left still, a step of nothing along them.
        let mut slope = [0.0; 3];
        let mut bend = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut finite = true;
        for a in 0..m {
            let mut d = [0.0; 3];
            d[a] = h;
            let up = weigh(points, d);
            d[a] = -h;
            let down = weigh(points, d);
            finite &= up.is_finite() && down.is_finite();
            slope[a] = (up - down) / (2.0 * h);
            bend[a][a] = (up - 2.0 * here + down) / (h * h);
            for b in 0..a {
                let mut corner = |sa: f64, sb: f64| {
                    let mut d = [0.0; 3];
                    d[a] = sa * h;
                    d[b] = sb * h;
                    weigh(points, d)
                };
                let (pp, pm, mp, mm) = (
                    corner(1.0, 1.0),
                    corner(1.0, -1.0),
                    corner(-1.0, 1.0),
                    corner(-1.0, -1.0),
                );
                finite &= [pp, pm, mp, mm].iter().all(|e| e.is_finite());
                let mixed = (pp - pm - mp + mm) / (4.0 * h * h);
                bend[a][b] = mixed;
                bend[b][a] = mixed;
            }
        }
        points[id] = from;
        if !finite {
            return None;
        }
        let x = newton(slope, bend, 0.25 * size);
        let step: [f64; 3] = [0, 1, 2].map(|k| (0..m).map(|a| x[a] * basis[a][k]).sum());
        let follow = |p: [f64; 3]| on.and_then(|on| project(on, p)).unwrap_or(p);
        // Halved until its own cells are better and none of them is
        // below the floor that was not already there.
        let mut length = first;
        for _ in 0..8 {
            let to = follow([0, 1, 2].map(|k| from[k] + step[k] * length));
            points[id] = to;
            let (after, worst_after) = state(points, tangled);
            let better = after < here - 1e-12 * here.abs().max(1.0);
            let safe = tangled || worst_after >= worst_before.min(FLOOR) - 1e-12;
            if better && safe {
                return Some((apart(from, to), size));
            }
            points[id] = from;
            length *= 0.5;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::MeshSmoothing;

    /// A sheet of four unit squares, its middle node pulled aside: smoothing
    /// its quadrangles alone puts it back, and in the plane.
    #[test]
    fn a_sheet_of_quadrangles_is_smoothed_back_to_squares() {
        let mut points: Vec<[f64; 3]> = (0..9)
            .map(|k| [(k % 3) as f64, (k / 3) as f64, 0.0])
            .collect();
        points[4] = [1.3, 0.8, 0.0];
        let quads = vec![[0, 1, 4, 3], [1, 2, 5, 4], [3, 4, 7, 6], [4, 5, 8, 7]];
        let mut smoothing = MeshSmoothing::new(&points, Vec::new(), quads, &[(4, None)], 50, 0.5);
        while !smoothing.advance(&mut points, usize::MAX, |_, p| Some(p)) {}
        let off = super::apart(points[4], [1.0, 1.0, 0.0]);
        assert!(off < 1e-6, "{:?}", points[4]);
        // The rest held: nobody else was let move.
        assert_eq!(points[0], [0.0, 0.0, 0.0]);
    }
    #[test]
    fn the_cube_root_is_a_cube_root() {
        for x in [1e-12, 0.001, 0.5, 1.0, 2.0, 8.0, 27.0, 1000.0, 3.7e9] {
            let y = super::cube_root(x);
            assert!((y * y * y - x).abs() <= 1e-12 * x, "{x}: {y}");
        }
        assert_eq!(super::cube_root(8.0), 2.0);
    }
}
