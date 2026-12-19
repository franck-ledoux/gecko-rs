//! Several planar surfaces blocked at once, with as many sides along a curve
//! on both surfaces it bounds, and the same points.
//!
//! One after the other, a surface is fitted to the blocks next to it by
//! cuts, and a cut does not stop there: it goes on through all the blocks
//! joined to them. Here the whole numbers of all the surfaces are found
//! together, see [`TMesh::linked`], before any is laid; then the points
//! along a curve slide for both its surfaces at once, and a line that serves
//! nothing is taken out through every surface it crosses.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{
    placed, softened, spread, turning_in, MedialBlocks, Placing, Ring, Smoothing, Worst, BENT,
    SOFTEST,
};
use super::{BlocksError, Free};
use crate::delaunay::P;
use crate::frame::{Patch, PointOn};
use crate::medial::{det, dist, sub, MedialAxis, Plane};
use crate::tmesh::{TMesh, TMeshError};

/// A stretch of a ring between two corners next to each other: the curve it
/// is, where it starts and how long it is.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    curve: i32,
    ring: usize,
    from: f64,
    long: f64,
}

/// A surface among them.
struct Part<'a> {
    /// Which of the patches given.
    index: usize,
    patch: &'a Patch,
    plane: Plane,
    rings: Vec<Ring>,
    tmesh: TMesh,
    /// Where each mark of the T-mesh is: every corner of the model with no
    /// corner of the T-mesh on it.
    marks: Vec<(usize, f64)>,
    /// With the edges of the T-mesh along each.
    stretches: Vec<(Stretch, Vec<usize>)>,
}

/// The same curve on two parts, and whether they go along it the same way.
struct Link {
    parts: [usize; 2],
    on: [Stretch; 2],
    same_way: bool,
}

/// For each part, the point of another that each of its is: the part and the
/// point.
type Twins = Vec<HashMap<usize, (usize, usize)>>;

/// What became of the surfaces.
pub struct Together {
    /// By their place among the patches given.
    pub blocks: Vec<(usize, MedialBlocks)>,
    /// Those that could not be done with the others, to be done after them.
    pub left: Vec<usize>,
}

impl<'a> Part<'a> {
    fn of(index: usize, patch: &'a Patch, tolerance: Option<f64>) -> Result<Part<'a>, BlocksError> {
        let axis = MedialAxis::on(patch, tolerance, None)?;
        let plane = Plane::of(patch)?;
        let rings = Ring::all(patch, &plane, true);
        let mut tmesh = TMesh::of(&axis);
        let mut marks = turning_in(&mut tmesh, &rings, &plane);
        let stretches = every_corner(&mut tmesh, &mut marks, &rings, &plane);
        Ok(Part {
            index,
            patch,
            plane,
            rings,
            tmesh,
            marks,
            stretches,
        })
    }

    /// Where a stretch is `share` of the way along it, in the model.
    fn at(&self, on: &Stretch, share: f64) -> [f64; 3] {
        let p = self.rings[on.ring].point(on.from + share * on.long);
        self.plane.lift(p)
    }
}

/// Every corner of the model told apart on the T-mesh, those the boundary
/// goes straight on through too: where a curve ends, its neighbours' points
/// must be. One with no point of the T-mesh near gets its own, on the edge
/// that goes past. The stretches between them then, each at least one side
/// long.
fn every_corner(
    tmesh: &mut TMesh,
    marks: &mut Vec<(usize, f64)>,
    rings: &[Ring],
    plane: &Plane,
) -> Vec<(Stretch, Vec<usize>)> {
    let mut on: HashMap<usize, (usize, f64)> = HashMap::new();
    for (p, m) in tmesh.marks().iter().zip(marks.iter()) {
        on.insert(*p, *m);
    }
    for p in &tmesh.corners {
        let at = plane.flat(tmesh.points[*p]);
        for (r, ring) in rings.iter().enumerate() {
            for c in &ring.corners {
                if dist(ring.point(c.at), at) < 1e-6 * ring.long() {
                    on.entry(*p).or_insert((r, c.at));
                }
            }
        }
    }
    let mut out = Vec::new();
    for mut line in tmesh.boundary() {
        let places: Vec<P> = line
            .iter()
            .map(|(p, _)| plane.flat(tmesh.points[*p]))
            .collect();
        let off = |r: usize| -> f64 { places.iter().map(|p| rings[r].nearest(*p).0).sum() };
        let Some(r) = (0..rings.len()).min_by(|a, b| off(*a).total_cmp(&off(*b))) else {
            continue;
        };
        let ring = &rings[r];
        let long = ring.long();
        let is_on = |p: usize, on: &HashMap<usize, (usize, f64)>| on.get(&p).map(|o| o.1);
        let first = line.iter().position(|(p, _)| on.contains_key(p));
        line.rotate_left(first.unwrap_or(0));
        let near = |p: usize| ring.nearest(plane.flat(tmesh.points[p])).1;
        let origin = is_on(line[0].0, &on).unwrap_or_else(|| near(line[0].0));
        let mut far: Vec<f64> = line
            .iter()
            .map(|(p, _)| (is_on(*p, &on).unwrap_or_else(|| near(*p)) - origin).rem_euclid(long))
            .collect();
        far[0] = 0.0;
        far.push(long);
        let mut stays: Vec<bool> = line.iter().map(|(p, _)| on.contains_key(p)).collect();
        stays[0] = true;
        stays.push(true);
        spread(&mut far, &stays);
        stays[0] = first.is_some();

        for c in &ring.corners {
            let s = (c.at - origin).rem_euclid(long);
            let there = |k: usize| {
                let d = (far[k] - s).abs();
                d.min(long - d) < 1e-9 * long
            };
            if (0..line.len()).any(|k| stays[k] && there(k)) {
                continue;
            }
            let k = (far.partition_point(|x| *x <= s) - 1).min(line.len() - 1);
            // A point near enough, or one of its own.
            let gap = far[k + 1] - far[k];
            let next = (k + 1) % line.len();
            let k = if !stays[k] && s - far[k] < 0.3 * gap {
                k
            } else if !stays[next] && far[k + 1] - s < 0.3 * gap {
                next
            } else {
                let (from, edge) = line[k];
                let at = plane.lift(ring.point(c.at));
                let (p, before, after) = tmesh.split(edge, from, at);
                line[k].1 = before;
                line.insert(k + 1, (p, after));
                far.insert(k + 1, s);
                stays.insert(k + 1, true);
                k + 1
            };
            let p = line[k].0;
            far[k] = if k == 0 && s > 0.5 * long { 0.0 } else { s };
            stays[k] = true;
            tmesh.points[p] = plane.lift(ring.point(c.at));
            tmesh.mark(p);
            marks.push((r, c.at));
            on.insert(p, (r, c.at));
        }

        // From corner to corner.
        let Some(first) = line.iter().position(|(p, _)| on.contains_key(p)) else {
            continue;
        };
        line.rotate_left(first);
        let mut stretches: Vec<(f64, Vec<usize>)> = Vec::new();
        for (p, e) in line {
            if let Some((_, s)) = on.get(&p) {
                stretches.push((*s, Vec::new()));
            }
            if let Some(last) = stretches.last_mut() {
                last.1.push(e);
            }
        }
        let n = stretches.len();
        let starts: Vec<f64> = stretches.iter().map(|s| s.0).collect();
        for (k, (from, edges)) in stretches.into_iter().enumerate() {
            let far = (starts[(k + 1) % n] - from).rem_euclid(long);
            let stretch = Stretch {
                curve: ring.curves[ring.side(from + 1e-9 * long)],
                ring: r,
                from,
                long: if n == 1 { long } else { far },
            };
            tmesh.never_nothing(edges.clone());
            out.push((stretch, edges));
        }
    }
    out
}

/// The curves two of the parts share. A part is left out when a curve of its
/// is already between two others, or is twice on its own boundary: what is
/// linked is two by two.
fn links(parts: &mut Vec<Part>, left: &mut Vec<usize>) -> Vec<Link> {
    let mut used: HashMap<i32, Vec<(usize, Stretch)>> = HashMap::new();
    let mut kept: Vec<Part> = Vec::new();
    for part in parts.drain(..) {
        let curves: BTreeSet<i32> = part.stretches.iter().map(|s| s.0.curve).collect();
        let all = part.patch.curves();
        let shared_whole = all
            .iter()
            .all(|c| curves.contains(c) || !used.contains_key(c));
        let once = curves.len() == part.stretches.len();
        let room = |c: &i32| used.get(c).is_none_or(|u| u.len() < 2);
        if !shared_whole || !once || !curves.iter().all(room) {
            left.push(part.index);
            continue;
        }
        for (s, _) in &part.stretches {
            used.entry(s.curve).or_default().push((kept.len(), *s));
        }
        kept.push(part);
    }
    *parts = kept;
    let used: BTreeMap<i32, Vec<(usize, Stretch)>> = used.into_iter().collect();
    used.into_values()
        .filter_map(|on| {
            let [(a, s), (b, t)] = on[..] else {
                return None;
            };
            let off = |share: f64| -> f64 {
                let (p, q) = (parts[a].at(&s, 0.25), parts[b].at(&t, share));
                (0..3).map(|k| (p[k] - q[k]).powi(2)).sum()
            };
            Some(Link {
                parts: [a, b],
                on: [s, t],
                same_way: off(0.25) < off(0.75),
            })
        })
        .collect()
}

impl Link {
    /// The points strictly along it on one of its parts, in the order the
    /// first goes: how far along each is.
    fn along(&self, side: usize, placings: &[Placing], parts: &[Part]) -> Vec<(f64, usize)> {
        let on = &self.on[side];
        let p = self.parts[side];
        let (placing, long) = (&placings[p], parts[p].rings[on.ring].long());
        let mut out: Vec<(f64, usize)> = (0..placing.points.len())
            .filter(|i| placing.ring(*i) == Some(on.ring))
            .map(|i| ((placing.at[i] - on.from).rem_euclid(long), i))
            .filter(|(s, _)| *s > 1e-9 * long && *s < on.long - 1e-9 * long)
            .map(|(s, i)| (self.turned(side, s), i))
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// How far along the first a place on one of its parts is, or back.
    fn turned(&self, side: usize, s: f64) -> f64 {
        let share = s / self.on[side].long;
        let share = if side == 1 && !self.same_way {
            1.0 - share
        } else {
            share
        };
        share * self.on[0].long
    }

    /// Where on the ring of one of its parts a place along the first is.
    fn back(&self, side: usize, s: f64) -> f64 {
        let share = s / self.on[0].long;
        let share = if side == 1 && !self.same_way {
            1.0 - share
        } else {
            share
        };
        self.on[side].from + share * self.on[side].long
    }
}

/// The points that are one, where the two parts of every link have as many:
/// nothing if one has not.
fn twins(links: &[Link], placings: &[Placing], parts: &[Part]) -> Option<Twins> {
    let mut out: Twins = vec![HashMap::new(); parts.len()];
    for link in links {
        let [a, b] = [0, 1].map(|side| link.along(side, placings, parts));
        if a.len() != b.len() {
            return None;
        }
        for ((_, i), (_, j)) in a.into_iter().zip(b) {
            out[link.parts[0]].insert(i, (link.parts[1], j));
            out[link.parts[1]].insert(j, (link.parts[0], i));
        }
    }
    Some(out)
}

/// The points along every link put half way between where its two parts have
/// them.
fn meet(links: &[Link], placings: &mut [Placing], parts: &[Part]) {
    for link in links {
        let [a, b] = [0, 1].map(|side| link.along(side, placings, parts));
        for ((s, i), (t, j)) in a.into_iter().zip(b) {
            for (side, k) in [(0, i), (1, j)] {
                let p = link.parts[side];
                let ring = &parts[p].rings[link.on[side].ring];
                let at = link.back(side, 0.5 * (s + t)).rem_euclid(ring.long());
                placings[p].at[k] = at;
                placings[p].points[k] = ring.point(at);
            }
        }
    }
}

/// Every point of the parts that move moved, as [`Placing::smooth`] does, a
/// point two of them share for both at once. One shared with a part that
/// does not move stays.
fn smooth(
    placings: &mut [Placing],
    parts: &[Part],
    links: &[Link],
    twins: &Twins,
    moves: &BTreeSet<usize>,
    sweeps: usize,
) {
    let mut by: BTreeMap<usize, Smoothing> = moves
        .iter()
        .map(|p| (*p, placings[*p].smoothing(&parts[*p].rings)))
        .collect();
    // Whether the two go round a curve the same way, by its two parts and
    // the rings it is on.
    let mut ways: HashMap<(usize, usize, usize), bool> = HashMap::new();
    for l in links {
        for (one, other) in [(0, 1), (1, 0)] {
            for (_, i) in l.along(one, placings, parts) {
                ways.insert((l.parts[one], i, l.parts[other]), l.same_way);
            }
        }
    }
    let mut still: BTreeSet<usize> = BTreeSet::new();
    for sweep in 0..sweeps {
        let soft = softened(sweep);
        for &p in moves {
            if still.contains(&p) {
                continue;
            }
            let mut moved = false;
            for i in 0..placings[p].points.len() {
                let Some(s) = by.get_mut(&p) else {
                    continue;
                };
                moved |= match (placings[p].free[i], twins[p].get(&i)) {
                    (Free::Fixed(_), _) => false,
                    (Free::Inside, _) => placings[p].move_inside(i, s, soft),
                    (Free::Along(_), None) => placings[p].slide(i, s, soft),
                    // Once, with the first of the two.
                    (Free::Along(_), Some((q, _))) if *q < p && moves.contains(q) => false,
                    (Free::Along(_), Some((q, j))) => {
                        let same = ways.get(&(p, i, *q)).copied().unwrap_or(false);
                        let moved = slide_both(placings, &mut by, [(p, i), (*q, *j)], same, soft);
                        if moved {
                            still.remove(q);
                        }
                        moved
                    }
                };
            }
            if !moved && soft <= SOFTEST {
                still.insert(p);
            }
        }
        if still.len() == moves.len() {
            break;
        }
    }
}

/// A point of two parts slid a step along their curve, if that is better for
/// the two together.
fn slide_both(
    placings: &mut [Placing],
    by: &mut BTreeMap<usize, Smoothing>,
    [(p, i), (q, j)]: [(usize, usize); 2],
    same_way: bool,
    soft: f64,
) -> bool {
    let way = if same_way { 1.0 } else { -1.0 };
    let (Some(one), Some(other)) = (by.get(&p), by.get(&q)) else {
        return false;
    };
    let Some(r) = placings[p].ring(i) else {
        return false;
    };
    let (s, t) = (placings[p].at[i], placings[q].at[j]);
    let slides = placings[p].slides(i, one, &one.rings[r]);
    let mut at = |slide: f64| {
        placings[p].slid(i, s + slide, one, soft)
            + placings[q].slid(j, t + way * slide, other, soft)
    };
    let first = at(0.0);
    let (mut best, mut to) = (first, 0.0);
    for slide in slides {
        let e = at(slide);
        if e < best {
            (best, to) = (e, slide);
        }
    }
    at(to);
    by.get_mut(&p)
        .is_some_and(|one| one.stepped(i, best < first * (1.0 - 1e-6)))
}

/// Blocks on every part, and how good each is.
#[derive(Clone)]
struct Laid {
    placings: Vec<Placing>,
    worst: Vec<Worst>,
    good: Vec<bool>,
    sizes: Vec<f64>,
}

impl Laid {
    /// None turned over first; then as many good as can be, and as good.
    fn key(&self) -> (usize, usize, f64) {
        let whole = self.worst.iter().filter(|w| !w.folded()).count();
        let good = self.good.iter().filter(|g| **g).count();
        (whole, good, self.worst.iter().map(|w| w.share()).sum())
    }
}

/// Why the parts cannot all be done together: the one to leave out.
struct Without(usize);

/// All the parts given their whole numbers together, each with sides as long
/// as it can have; one that comes out badly is asked for shorter ones, and
/// all done again.
fn laid(parts: &[Part], links: &[Link], size: Option<f64>) -> Result<Laid, Without> {
    let all: BTreeSet<usize> = (0..parts.len()).collect();
    let mut first = vec![0];
    for p in parts {
        first.push(first[first.len() - 1] + p.tmesh.edges.len());
    }
    let sides: Vec<[Vec<usize>; 2]> = links
        .iter()
        .map(|l| {
            [0, 1].map(|k| {
                let part = &parts[l.parts[k]];
                let edges = part.stretches.iter().find(|s| s.0.curve == l.on[k].curve);
                let edges = edges.map_or(&[][..], |s| &s.1);
                edges.iter().map(|e| e + first[l.parts[k]]).collect()
            })
        })
        .collect();
    let meshes: Vec<&TMesh> = parts.iter().map(|p| &p.tmesh).collect();
    let whole = TMesh::linked(&meshes, &sides);
    let part_of = |e: usize| first.partition_point(|f| *f <= e) - 1;

    let mut sizes: Vec<f64> = parts
        .iter()
        .map(|p| size.unwrap_or(p.patch.span).min(2.0 * p.patch.span))
        .collect();
    let least: Vec<f64> = parts
        .iter()
        .zip(&sizes)
        .map(|(p, s)| (0.05 * p.patch.span).min(0.5 * s))
        .collect();
    let mut best: Option<Laid> = None;
    let mut before: Vec<i64> = Vec::new();
    let mut bad: Vec<usize> = Vec::new();
    loop {
        let want = parts.iter().zip(&sizes).flat_map(|(p, size)| {
            let t = &p.tmesh;
            t.edges.iter().map(move |e| {
                let [a, b] = e.ends.map(|i| t.points[i]);
                (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt() / size
            })
        });
        let x = whole
            .nearest_to(want.collect())
            .map_err(|(e, _)| Without(part_of(e)))?;
        if x != before {
            before.clone_from(&x);
            bad.clear();
            let mut placings = Vec::new();
            for (k, p) in parts.iter().enumerate() {
                match p.tmesh.mesh(&x[first[k]..first[k + 1]]) {
                    Ok(mesh) => {
                        let mesh = mesh.without_doublets();
                        placings.push(placed(&mesh, &p.marks, &p.rings, &p.plane));
                    }
                    Err(TMeshError::Broken { .. }) => bad.push(k),
                    Err(_) => return Err(Without(k)),
                }
            }
            if bad.is_empty() {
                let Some(twins) = twins(links, &placings, parts) else {
                    // A point along a curve was lost: only where one part
                    // is closed up there.
                    let lost = links.iter().find(|l| {
                        let n = |side| l.along(side, &placings, parts).len();
                        n(0) != n(1)
                    });
                    return Err(Without(lost.map_or(0, |l| l.parts[1])));
                };
                meet(links, &mut placings, parts);
                smooth(&mut placings, parts, links, &twins, &all, 80);
                let worst: Vec<Worst> = placings
                    .iter()
                    .zip(parts)
                    .map(|(x, p)| x.worst(&p.rings))
                    .collect();
                let good: Vec<bool> = (0..parts.len())
                    .map(|k| worst[k].good() && placings[k].bent(&parts[k].rings) <= BENT)
                    .collect();
                bad.extend((0..parts.len()).filter(|k| !good[*k]));
                let now = Laid {
                    placings,
                    worst,
                    good,
                    sizes: sizes.clone(),
                };
                if best.as_ref().is_none_or(|b| now.key() > b.key()) {
                    best = Some(now);
                }
            }
        }
        let mut shorter = false;
        for k in &bad {
            if 0.85 * sizes[*k] >= least[*k] {
                sizes[*k] *= 0.85;
                shorter = true;
            }
        }
        if !shorter {
            break;
        }
    }
    best.ok_or(Without(bad.first().copied().unwrap_or(0)))
}

/// A side of a block on a part: the part, and its two points.
type Side = (usize, usize, usize);

/// The line of sides on from each end of one, from surface to surface: as
/// [`Placing::line`] has it, but a point of the boundary two of them share
/// is gone through.
fn line(
    start: Side,
    placings: &[Placing],
    round: &[Vec<Vec<usize>>],
    twins: &Twins,
) -> Option<Vec<Side>> {
    let mut line = vec![start];
    for turn in [false, true] {
        let (mut p, a, b) = start;
        let (mut from, mut at) = if turn { (b, a) } else { (a, b) };
        loop {
            match placings[p].free[at] {
                Free::Fixed(_) => return None,
                Free::Along(_) if round[p][at].len() == 2 => {
                    let Some(&(q, j)) = twins[p].get(&at) else {
                        break;
                    };
                    if round[q][j].len() != 2 {
                        return None;
                    }
                    // In from there: the point in both its quadrangles.
                    let [one, other] = [0, 1].map(|k| placings[q].quads[round[q][j][k]]);
                    let beside = |quad: [usize; 4]| {
                        let k = quad.iter().position(|i| *i == j).unwrap_or(0);
                        [quad[(k + 1) % 4], quad[(k + 3) % 4]]
                    };
                    let to = beside(one)
                        .into_iter()
                        .find(|i| beside(other).contains(i))?;
                    (p, from, at) = (q, j, to);
                }
                Free::Inside if round[p][at].len() == 4 => {
                    let to = placings[p].straight_on(from, at, &round[p])?;
                    (from, at) = (at, to);
                }
                _ => return None,
            }
            if (p, from, at) == start {
                return Some(line);
            }
            if line.contains(&(p, from, at)) || line.contains(&(p, at, from)) {
                return None;
            }
            line.push((p, from, at));
        }
    }
    Some(line)
}

impl Laid {
    /// Take out every line that can be, whatever surfaces it goes through,
    /// as long as what is left of each is no worse. One that could not be is
    /// tried again only when all the others have been, not after each that
    /// could: there can be hundreds.
    fn coarsen(mut self, parts: &[Part], links: &[Link]) -> Laid {
        let mut tried: BTreeSet<Vec<(usize, usize)>> = BTreeSet::new();
        let mut fewer = false;
        'again: loop {
            let Some(twins_now) = twins(links, &self.placings, parts) else {
                return self;
            };
            let round: Vec<Vec<Vec<usize>>> = self.placings.iter().map(Placing::round).collect();
            let mut seen: BTreeSet<Side> = BTreeSet::new();
            let mut lines: Vec<(f64, Vec<Side>)> = Vec::new();
            for (p, placing) in self.placings.iter().enumerate() {
                for q in &placing.quads {
                    for k in 0..4 {
                        let (a, b) = (q[k], q[(k + 1) % 4]);
                        if a > b || seen.contains(&(p, a, b)) {
                            continue;
                        }
                        let Some(line) = line((p, a, b), &self.placings, &round, &twins_now) else {
                            continue;
                        };
                        seen.extend(line.iter().map(|(p, a, b)| (*p, *a.min(b), *a.max(b))));
                        // The narrowest first, as a share of its surface's.
                        let wide = line
                            .iter()
                            .flat_map(|(p, a, _)| round[*p][*a].iter().map(move |q| (*p, *q)))
                            .map(|(p, q)| {
                                let quad = self.placings[p].quads[q];
                                let x = quad.map(|i| self.placings[p].points[i]);
                                0.5 * det(sub(x[2], x[0]), sub(x[3], x[1]))
                            })
                            .fold(f64::INFINITY, f64::min);
                        lines.push((wide, line));
                    }
                }
            }
            lines.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, line) in lines {
                let names = line.iter().flat_map(|(p, a, b)| {
                    let name = &self.placings[*p].name;
                    [(*p, name[*a]), (*p, name[*b])]
                });
                let mut name: Vec<(usize, usize)> = names.collect();
                name.sort_unstable();
                name.dedup();
                if !tried.insert(name) {
                    continue;
                }
                if let Some(less) = self.without(&line, parts, links) {
                    self = less;
                    fewer = true;
                    continue 'again;
                }
            }
            if !fewer {
                return self;
            }
            fewer = false;
            tried.clear();
        }
    }

    /// Without a line, if that is no worse on any surface it crosses.
    fn without(&self, line: &[Side], parts: &[Part], links: &[Link]) -> Option<Laid> {
        let mut on: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (p, a, b) in line {
            on.entry(*p).or_default().push((*a, *b));
        }
        let mut less = self.clone();
        for (p, sides) in &on {
            less.placings[*p] = self.placings[*p].without(sides)?;
        }
        let twins = twins(links, &less.placings, parts)?;
        let moves: BTreeSet<usize> = on.keys().copied().collect();
        smooth(&mut less.placings, parts, links, &twins, &moves, 25);
        for p in moves {
            let rings = &parts[p].rings;
            let worst = less.placings[p].worst(rings);
            let bent = less.placings[p].bent(rings);
            if worst.folded()
                || worst.share() < self.worst[p].share()
                || bent > BENT.max(self.placings[p].bent(rings))
            {
                return None;
            }
            less.worst[p] = worst;
        }
        Some(less)
    }
}

/// The blocks of several planar surfaces along their medial axes, meeting
/// along the curves they share; their sides about `size` long, or as long as
/// they can be. Those that cannot be done with the others are left.
pub fn together(
    patches: &[Patch],
    size: Option<f64>,
    tolerance: Option<f64>,
) -> Result<Together, BlocksError> {
    if size.is_some_and(|s| !(s > 0.0 && s.is_finite())) {
        Err(TMeshError::OutOfRange("the size must be more than zero"))?;
    }
    let mut out = Together {
        blocks: Vec::new(),
        left: Vec::new(),
    };
    let mut parts = Vec::new();
    for (index, patch) in patches.iter().enumerate() {
        match Part::of(index, patch, tolerance) {
            Ok(part) => parts.push(part),
            Err(_) => out.left.push(index),
        }
    }
    // Each lot that is joined by curves is its own matter.
    while let Some(first) = parts.pop() {
        let mut lot = vec![first];
        let mut k = 0;
        while k < lot.len() {
            let curves = lot[k].patch.curves();
            let (joined, rest) = parts
                .into_iter()
                .partition(|p: &Part| p.patch.curves().iter().any(|c| curves.contains(c)));
            parts = rest;
            lot.extend::<Vec<Part>>(joined);
            k += 1;
        }
        lot.sort_by_key(|p| p.index);
        done(lot, size, &mut out);
    }
    out.blocks.sort_by_key(|b| b.0);
    out.left.sort_unstable();
    Ok(out)
}

/// The surfaces of one lot, without those that cannot be done with the rest.
fn done(mut parts: Vec<Part>, size: Option<f64>, out: &mut Together) {
    while !parts.is_empty() {
        let links = links(&mut parts, &mut out.left);
        let mut found = match laid(&parts, &links, size) {
            Ok(found) => found,
            Err(Without(k)) => {
                out.left.push(parts.remove(k).index);
                continue;
            }
        };
        if found.worst.iter().any(|w| w.folded()) {
            let folded: Vec<bool> = found.worst.iter().map(|w| w.folded()).collect();
            let mut k = 0;
            parts.retain(|p| {
                k += 1;
                if folded[k - 1] {
                    out.left.push(p.index);
                }
                !folded[k - 1]
            });
            continue;
        }
        // Only when none was asked for: a size is what it is.
        if size.is_none() {
            found = found.coarsen(&parts, &links);
        }
        if let Some(twins) = twins(&links, &found.placings, &parts) {
            let mut smoother = found.placings.clone();
            let all = (0..parts.len()).collect();
            smooth(&mut smoother, &parts, &links, &twins, &all, 60);
            let worst: Vec<Worst> = smoother
                .iter()
                .zip(&parts)
                .map(|(x, p)| x.worst(&p.rings))
                .collect();
            let no_worse = worst.iter().zip(&found.worst);
            if no_worse
                .clone()
                .all(|(now, was)| now.share() >= was.share())
            {
                (found.placings, found.worst) = (smoother, worst);
            }
        }
        out.blocks.extend(blocks(&parts, &links, &found));
        return;
    }
}

/// What was found, as layouts: a point two of them share is in the same
/// place on both, to the last digit.
fn blocks(parts: &[Part], links: &[Link], found: &Laid) -> Vec<(usize, MedialBlocks)> {
    let mut out: Vec<(usize, MedialBlocks)> = parts
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let placing = &found.placings[k];
            let blocks = MedialBlocks {
                layout: placing.layout(p.patch, &p.rings, &p.plane),
                size: found.sizes[k],
                worst: found.worst[k].corner,
                good: found.good[k],
                missed: placing.missed(&p.rings),
            };
            (p.index, blocks)
        })
        .collect();
    let twins = twins(links, &found.placings, parts).unwrap_or_default();
    for (p, of) in twins.iter().enumerate() {
        for (i, (q, j)) in of {
            if p < *q {
                let at = out[p].1.layout.points[*i];
                out[*q].1.layout.points[*j] = at;
            }
        }
    }
    // And one on a corner is where the model has it.
    for ((_, blocks), p) in out.iter_mut().zip(parts) {
        let at: HashMap<i32, [f64; 3]> = p
            .patch
            .corner_of
            .iter()
            .map(|(n, tag)| (*tag, p.patch.nodes[*n]))
            .collect();
        let layout = &mut blocks.layout;
        for (point, on) in layout.points.iter_mut().zip(&layout.on) {
            if let PointOn::Corner(tag) = on {
                *point = at.get(tag).copied().unwrap_or(*point);
            }
        }
    }
    out
}
