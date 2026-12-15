//! The fields an advancing front is steered by: how far each point of the
//! fluid is from the vehicle and from the far field, the share of the way
//! between them, and the direction to go.
//!
//! On a uniform grid over the far field's box rather than on a volume mesh
//! of the fluid, which gecko does not have — see
//! `docs/developer-guide/aero.md`. The distances are **exact** at the
//! grid's nodes, by closest-point queries through a bounding-volume
//! hierarchy over each surface's triangles, and read anywhere else by
//! trilinear interpolation.

use crate::where_on::on_triangle;

/// A bounding-volume hierarchy over a soup of triangles, for the point of
/// them nearest a point.
///
/// The faceted geometry projects by looking at every triangle of a
/// surface, which is fine for a block's corners and hopeless for a million
/// points of a grid.
pub struct Soup {
    triangles: Vec<[[f64; 3]; 3]>,
    nodes: Vec<BoxNode>,
}

/// A box of the hierarchy: its two children, or a run of triangles.
struct BoxNode {
    lo: [f64; 3],
    hi: [f64; 3],
    /// Children's indices, or `[first, count]` of triangles for a leaf.
    kids: [u32; 2],
    leaf: bool,
}

/// How many triangles a leaf holds at most.
const LEAF: usize = 4;

impl Soup {
    pub fn new(mut triangles: Vec<[[f64; 3]; 3]>) -> Self {
        let mut nodes = Vec::new();
        if !triangles.is_empty() {
            let n = triangles.len();
            build(&mut triangles, 0, n, &mut nodes);
        }
        Soup { triangles, nodes }
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// The point of the soup nearest `p`, and how far it is. Nothing for an
    /// empty soup.
    pub fn closest(&self, p: [f64; 3]) -> Option<([f64; 3], f64)> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best = (p, f64::INFINITY);
        let mut stack = vec![0u32];
        while let Some(k) = stack.pop() {
            let node = &self.nodes[k as usize];
            if box_distance2(p, node.lo, node.hi) >= best.1 * best.1 {
                continue;
            }
            if node.leaf {
                let (first, count) = (node.kids[0] as usize, node.kids[1] as usize);
                for t in &self.triangles[first..first + count] {
                    let q = on_triangle(p, *t);
                    let d = apart(p, q);
                    if d < best.1 {
                        best = (q, d);
                    }
                }
            } else {
                // The nearer child last, so that it is looked at first and
                // its answer prunes the other.
                let [a, b] = node.kids;
                let (na, nb) = (&self.nodes[a as usize], &self.nodes[b as usize]);
                let (da, db) = (
                    box_distance2(p, na.lo, na.hi),
                    box_distance2(p, nb.lo, nb.hi),
                );
                if da < db {
                    stack.push(b);
                    stack.push(a);
                } else {
                    stack.push(a);
                    stack.push(b);
                }
            }
        }
        Some(best)
    }
}

fn build(t: &mut [[[f64; 3]; 3]], first: usize, count: usize, nodes: &mut Vec<BoxNode>) -> u32 {
    let (lo, hi) = bounds(&t[first..first + count]);
    let at = nodes.len() as u32;
    nodes.push(BoxNode {
        lo,
        hi,
        kids: [first as u32, count as u32],
        leaf: true,
    });
    if count <= LEAF {
        return at;
    }
    // Split at the median of the centres along the longest side.
    let axis = (0..3)
        .max_by(|a, b| (hi[*a] - lo[*a]).total_cmp(&(hi[*b] - lo[*b])))
        .expect("three axes");
    let centre = |t: &[[f64; 3]; 3]| t[0][axis] + t[1][axis] + t[2][axis];
    let slice = &mut t[first..first + count];
    let half = count / 2;
    slice.select_nth_unstable_by(half, |a, b| centre(a).total_cmp(&centre(b)));
    let a = build(t, first, half, nodes);
    let b = build(t, first + half, count - half, nodes);
    let node = &mut nodes[at as usize];
    node.kids = [a, b];
    node.leaf = false;
    at
}

fn bounds(t: &[[[f64; 3]; 3]]) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for tri in t {
        for p in tri {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    (lo, hi)
}

fn box_distance2(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    (0..3)
        .map(|k| {
            let d = (lo[k] - p[k]).max(p[k] - hi[k]).max(0.0);
            d * d
        })
        .sum()
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// What a node of the grid is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Where {
    /// Between the vehicle and the far field: what the fields are for.
    Fluid,
    /// Within half a cell's diagonal of a surface: a wall the flood below
    /// does not cross, read as fluid when a fluid node is next to it.
    Wall,
    /// Inside the vehicle, or beyond the far field.
    Elsewhere,
}

/// The fields over a uniform grid.
pub struct Fields {
    pub origin: [f64; 3],
    /// The side of a cell.
    pub step: f64,
    /// Nodes along each axis.
    pub size: [usize; 3],
    /// Distance to the vehicle, and to the far field, at every node.
    pub inner: Vec<f64>,
    pub outer: Vec<f64>,
    /// `inner / (inner + outer)`: 0 on the vehicle, 1 on the far field.
    pub phi: Vec<f64>,
    /// The direction to extrude along: the gradient of `phi`, smoothed,
    /// of unit length where it is defined.
    pub flow: Vec<[f64; 3]>,
    pub place: Vec<Where>,
}

/// How the fields are asked for.
pub struct Asked {
    /// Nodes along the longest side of the far field's box.
    pub resolution: usize,
    /// Rounds of diffusion on the direction: none keeps the exact
    /// gradient, with its jumps across the medial axis.
    pub smoothing: u32,
}

impl Default for Asked {
    fn default() -> Self {
        Asked {
            resolution: 64,
            smoothing: 4,
        }
    }
}

/// How many steps of half a cell in a row a way may go without `phi`
/// rising before it is given up: two, a cell, which is how far the wall's
/// grid nodes are felt.
const STALLS: u32 = 2;

impl Fields {
    /// The fields between a vehicle and the far field round it, each a soup
    /// of triangles. Nothing when either is empty.
    pub fn new(vehicle: &Soup, far: &Soup, asked: &Asked) -> Option<Fields> {
        if vehicle.is_empty() || far.is_empty() {
            return None;
        }
        let (lo, hi) = bounds(&far.triangles);
        let longest = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f64, f64::max);
        let resolution = asked.resolution.max(4);
        let step = longest / (resolution - 1) as f64;
        // A cell beyond the box all round, so that the far field never
        // lies on the grid's own boundary.
        let origin = [0, 1, 2].map(|k| lo[k] - step);
        let size = [0, 1, 2].map(|k| ((hi[k] - lo[k]) / step).ceil() as usize + 3);
        let count = size[0] * size[1] * size[2];
        let mut fields = Fields {
            origin,
            step,
            size,
            inner: vec![0.0; count],
            outer: vec![0.0; count],
            phi: vec![0.0; count],
            flow: vec![[0.0; 3]; count],
            place: vec![Where::Elsewhere; count],
        };
        for n in 0..count {
            let p = fields.point(n);
            fields.inner[n] = vehicle.closest(p).map_or(f64::INFINITY, |c| c.1);
            fields.outer[n] = far.closest(p).map_or(f64::INFINITY, |c| c.1);
        }
        fields.flood();
        for n in 0..count {
            let (a, b) = (fields.inner[n], fields.outer[n]);
            fields.phi[n] = if a + b > 0.0 { a / (a + b) } else { 0.0 };
        }
        fields.gradient();
        for _ in 0..asked.smoothing {
            fields.diffuse();
        }
        Some(fields)
    }

    fn index(&self, i: usize, j: usize, k: usize) -> usize {
        (k * self.size[1] + j) * self.size[0] + i
    }

    fn ijk(&self, n: usize) -> [usize; 3] {
        let i = n % self.size[0];
        let j = (n / self.size[0]) % self.size[1];
        let k = n / (self.size[0] * self.size[1]);
        [i, j, k]
    }

    /// Where node `n` is.
    pub fn point(&self, n: usize) -> [f64; 3] {
        let c = self.ijk(n);
        [0, 1, 2].map(|a| self.origin[a] + c[a] as f64 * self.step)
    }

    /// The six nodes next to `n` that the grid has.
    fn neighbours(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        let [i, j, k] = self.ijk(n);
        let s = self.size;
        [
            (i > 0).then(|| self.index(i - 1, j, k)),
            (i + 1 < s[0]).then(|| self.index(i + 1, j, k)),
            (j > 0).then(|| self.index(i, j - 1, k)),
            (j + 1 < s[1]).then(|| self.index(i, j + 1, k)),
            (k > 0).then(|| self.index(i, j, k - 1)),
            (k + 1 < s[2]).then(|| self.index(i, j, k + 1)),
        ]
        .into_iter()
        .flatten()
    }

    /// Which nodes are fluid.
    ///
    /// No surface is asked which way it faces — a file's winding is not to
    /// be trusted that far. The nodes near either surface are walls, and
    /// what lies between walls is told apart by what it touches: the fluid
    /// touches both the vehicle and the far field, the inside of the
    /// vehicle only the vehicle, and what is beyond the far field the far
    /// field and the edge of the grid.
    fn flood(&mut self) {
        let wall = self.step * 3f64.sqrt() / 2.0;
        let count = self.place.len();
        for n in 0..count {
            self.place[n] = if self.inner[n] < wall || self.outer[n] < wall {
                Where::Wall
            } else {
                Where::Elsewhere
            };
        }
        let mut region = vec![usize::MAX; count];
        let mut stack = Vec::new();
        for seed in 0..count {
            if self.place[seed] == Where::Wall || region[seed] != usize::MAX {
                continue;
            }
            // One region, and what it touches.
            let (mut vehicle, mut far, mut edge) = (false, false, false);
            let mut members = Vec::new();
            region[seed] = seed;
            stack.push(seed);
            while let Some(n) = stack.pop() {
                members.push(n);
                let [i, j, k] = self.ijk(n);
                if i == 0
                    || j == 0
                    || k == 0
                    || i + 1 == self.size[0]
                    || j + 1 == self.size[1]
                    || k + 1 == self.size[2]
                {
                    edge = true;
                }
                let next: Vec<usize> = self.neighbours(n).collect();
                for m in next {
                    if self.place[m] == Where::Wall {
                        if self.inner[m] < wall {
                            vehicle = true;
                        }
                        if self.outer[m] < wall {
                            far = true;
                        }
                    } else if region[m] == usize::MAX {
                        region[m] = seed;
                        stack.push(m);
                    }
                }
            }
            if vehicle && far && !edge {
                for n in members {
                    self.place[n] = Where::Fluid;
                }
            }
        }
        // A wall next to the fluid is read as fluid's edge; one that is
        // not stays out of it.
        let walls: Vec<usize> = (0..count)
            .filter(|n| {
                self.place[*n] == Where::Wall
                    && !self.neighbours(*n).any(|m| self.place[m] == Where::Fluid)
            })
            .collect();
        for n in walls {
            self.place[n] = Where::Elsewhere;
        }
    }

    fn usable(&self, n: usize) -> bool {
        self.place[n] != Where::Elsewhere
    }

    /// The gradient of `phi` by central differences, one-sided where a
    /// neighbour is not usable, of unit length.
    fn gradient(&mut self) {
        let count = self.place.len();
        let mut flow = vec![[0.0; 3]; count];
        for (n, out) in flow.iter_mut().enumerate() {
            if !self.usable(n) {
                continue;
            }
            let c = self.ijk(n);
            let mut g = [0.0; 3];
            for a in 0..3 {
                let mut less = c;
                let mut more = c;
                let back = (c[a] > 0).then(|| {
                    less[a] -= 1;
                    self.index(less[0], less[1], less[2])
                });
                let ahead = (c[a] + 1 < self.size[a]).then(|| {
                    more[a] += 1;
                    self.index(more[0], more[1], more[2])
                });
                let back = back.filter(|m| self.usable(*m));
                let ahead = ahead.filter(|m| self.usable(*m));
                g[a] = match (back, ahead) {
                    (Some(b), Some(f)) => (self.phi[f] - self.phi[b]) / (2.0 * self.step),
                    (Some(b), None) => (self.phi[n] - self.phi[b]) / self.step,
                    (None, Some(f)) => (self.phi[f] - self.phi[n]) / self.step,
                    (None, None) => 0.0,
                };
            }
            *out = unit(g).unwrap_or([0.0; 3]);
        }
        self.flow = flow;
    }

    /// One round of diffusion on the direction: each usable node towards
    /// the mean of itself and its usable neighbours, kept of unit length.
    fn diffuse(&mut self) {
        let mut next = self.flow.clone();
        for (n, out) in next.iter_mut().enumerate() {
            if !self.usable(n) {
                continue;
            }
            let mut sum = self.flow[n];
            for m in self.neighbours(n) {
                if self.usable(m) {
                    for (s, f) in sum.iter_mut().zip(self.flow[m]) {
                        *s += f;
                    }
                }
            }
            if let Some(u) = unit(sum) {
                *out = u;
            }
        }
        self.flow = next;
    }

    /// The cell `p` is in and where in it, or nothing outside the grid.
    fn locate(&self, p: [f64; 3]) -> Option<([usize; 3], [f64; 3])> {
        let mut cell = [0usize; 3];
        let mut t = [0.0; 3];
        for a in 0..3 {
            let x = (p[a] - self.origin[a]) / self.step;
            // NaN fails both comparisons, and is outside.
            if x.is_nan() || x < 0.0 || x > (self.size[a] - 1) as f64 {
                return None;
            }
            let c = (x.floor() as usize).min(self.size[a] - 2);
            cell[a] = c;
            t[a] = x - c as f64;
        }
        Some((cell, t))
    }

    /// The usable corners of the cell `p` is in, each with its trilinear
    /// weight, and the sum of those weights: what is not usable is left
    /// out. Nothing outside the grid, or with no corner usable.
    fn corners(&self, p: [f64; 3]) -> Option<(Vec<(usize, f64)>, f64)> {
        let (c, t) = self.locate(p)?;
        let mut out = Vec::with_capacity(8);
        let mut total = 0.0;
        for corner in 0..8 {
            let d = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
            let n = self.index(c[0] + d[0], c[1] + d[1], c[2] + d[2]);
            if !self.usable(n) {
                continue;
            }
            let w: f64 = (0..3)
                .map(|a| if d[a] == 1 { t[a] } else { 1.0 - t[a] })
                .product();
            out.push((n, w));
            total += w;
        }
        (total > 1e-12).then_some((out, total))
    }

    /// The fields as a VTK legacy structured-points file, to look at in
    /// ParaView: the two distances, `phi`, the direction, and what each
    /// node is — 0 fluid, 1 a wall, 2 elsewhere.
    pub fn to_vtk(&self) -> String {
        use std::fmt::Write;
        let n = self.phi.len();
        let mut out = String::new();
        let _ = writeln!(out, "# vtk DataFile Version 3.0");
        let _ = writeln!(out, "gecko fields");
        let _ = writeln!(out, "ASCII");
        let _ = writeln!(out, "DATASET STRUCTURED_POINTS");
        let _ = writeln!(
            out,
            "DIMENSIONS {} {} {}",
            self.size[0], self.size[1], self.size[2]
        );
        let _ = writeln!(
            out,
            "ORIGIN {} {} {}",
            self.origin[0], self.origin[1], self.origin[2]
        );
        let _ = writeln!(out, "SPACING {} {} {}", self.step, self.step, self.step);
        let _ = writeln!(out, "POINT_DATA {n}");
        for (name, values) in [
            ("inner", &self.inner),
            ("outer", &self.outer),
            ("phi", &self.phi),
        ] {
            let _ = writeln!(out, "SCALARS {name} double 1");
            let _ = writeln!(out, "LOOKUP_TABLE default");
            for v in values.iter() {
                let _ = writeln!(out, "{}", if v.is_finite() { *v } else { -1.0 });
            }
        }
        let _ = writeln!(out, "SCALARS place int 1");
        let _ = writeln!(out, "LOOKUP_TABLE default");
        for w in &self.place {
            let _ = writeln!(
                out,
                "{}",
                match w {
                    Where::Fluid => 0,
                    Where::Wall => 1,
                    Where::Elsewhere => 2,
                }
            );
        }
        let _ = writeln!(out, "VECTORS flow double");
        for v in &self.flow {
            let _ = writeln!(out, "{} {} {}", v[0], v[1], v[2]);
        }
        out
    }

    /// Whether `p` is in the fluid: the node of the grid nearest it is.
    pub fn is_fluid(&self, p: [f64; 3]) -> bool {
        let mut c = [0usize; 3];
        for a in 0..3 {
            let x = ((p[a] - self.origin[a]) / self.step).round();
            if x.is_nan() || x < 0.0 || x > (self.size[a] - 1) as f64 {
                return false;
            }
            c[a] = x as usize;
        }
        self.place[self.index(c[0], c[1], c[2])] == Where::Fluid
    }

    /// `phi` at any point of the fluid.
    pub fn phi_at(&self, p: [f64; 3]) -> Option<f64> {
        let (corners, total) = self.corners(p)?;
        Some(corners.iter().map(|(n, w)| self.phi[*n] * w).sum::<f64>() / total)
    }

    /// The direction at any point of the fluid, of unit length.
    pub fn flow_at(&self, p: [f64; 3]) -> Option<[f64; 3]> {
        let (corners, _) = self.corners(p)?;
        let mut sum = [0.0; 3];
        for (n, w) in corners {
            for (s, f) in sum.iter_mut().zip(self.flow[n]) {
                *s += f * w;
            }
        }
        unit(sum)
    }

    /// From `p`, along the direction, to where `phi` is `level`: fourth-order
    /// Runge–Kutta in steps of half a cell, and the last step cut by
    /// bisection to land on the level. Nothing if the way leaves the fluid
    /// or the direction gives out before the level is reached.
    pub fn follow(&self, p: [f64; 3], level: f64) -> Option<[f64; 3]> {
        let h = self.step / 2.0;
        let mut at = p;
        let mut phi = self.phi_at(at)?;
        if phi >= level {
            return Some(at);
        }
        // Enough steps to cross the grid twice: a streamline is never that
        // long, and a loop is not to run for ever.
        let most = 4 * (self.size[0] + self.size[1] + self.size[2]);
        let mut stalled = 0;
        for _ in 0..most {
            let next = self.rk4(at, h)?;
            let there = self.phi_at(next)?;
            if there >= level {
                // Bisection on the straight step: the level crossed between
                // `at` and `next`.
                let (mut a, mut b) = (0.0, 1.0);
                for _ in 0..40 {
                    let m = 0.5 * (a + b);
                    let q = lerp(at, next, m);
                    match self.phi_at(q) {
                        Some(v) if v < level => a = m,
                        _ => b = m,
                    }
                }
                return Some(lerp(at, next, b));
            }
            if there <= phi {
                // Going nowhere: the field is flat or turned back — or, a
                // cell from the wall, `phi` read off fewer of its corners
                // and dipping as the way crosses into the next. A cell's
                // worth of steps more before giving up.
                stalled += 1;
                if stalled > STALLS {
                    return None;
                }
            } else {
                stalled = 0;
                phi = there;
            }
            at = next;
        }
        None
    }

    /// As [`follow`](Self::follow), from a point too near the wall for the
    /// grid to say anything — within a cell of it, every corner of its cell
    /// inside the vehicle — or where the field stalls: straight on along
    /// `way` first, half a cell at a time, for at most two cells, until
    /// the field takes it on.
    pub fn follow_on(&self, p: [f64; 3], way: [f64; 3], level: f64) -> Option<[f64; 3]> {
        let way = unit(way)?;
        let h = self.step / 2.0;
        let mut at = p;
        for _ in 0..4 {
            at = add(at, way, h);
            if self.phi_at(at).is_some_and(|phi| phi >= level) {
                return self.reach(p, way, level);
            }
            if let Some(there) = self.follow(at, level) {
                return Some(there);
            }
        }
        None
    }

    /// From `p`, along the direction, as far as the grid knows it: to where
    /// the way leaves it or stops climbing. For a node going to the far
    /// field, which is put onto it after: within a cell of the wall the
    /// field is read off the wall's own nodes and may give out short of
    /// any level asked for. Nothing if it does not get anywhere.
    pub fn follow_far(&self, p: [f64; 3]) -> Option<[f64; 3]> {
        let h = self.step / 2.0;
        let mut at = p;
        let mut phi = self.phi_at(at)?;
        let mut moved = false;
        let most = 4 * (self.size[0] + self.size[1] + self.size[2]);
        for _ in 0..most {
            let Some(next) = self.rk4(at, h) else { break };
            let Some(there) = self.phi_at(next) else {
                break;
            };
            if there <= phi {
                break;
            }
            at = next;
            phi = there;
            moved = true;
        }
        moved.then_some(at)
    }

    /// From `p`, straight along `way`, to where `phi` is `level` — where a
    /// pattern puts the nodes it adds, each along a direction of its own
    /// rather than the field's. Steps of half a cell, the last cut by
    /// bisection; nothing if the ray leaves the fluid, or stops climbing,
    /// before it gets there.
    pub fn reach(&self, p: [f64; 3], way: [f64; 3], level: f64) -> Option<[f64; 3]> {
        let way = unit(way)?;
        let h = self.step / 2.0;
        let mut at = p;
        let mut phi = self.phi_at(at)?;
        if phi >= level {
            return Some(at);
        }
        let most = 4 * (self.size[0] + self.size[1] + self.size[2]);
        let mut stalled = 0;
        for _ in 0..most {
            let next = add(at, way, h);
            let there = self.phi_at(next)?;
            if there >= level {
                let (mut a, mut b) = (0.0, 1.0);
                for _ in 0..40 {
                    let m = 0.5 * (a + b);
                    match self.phi_at(lerp(at, next, m)) {
                        Some(v) if v < level => a = m,
                        _ => b = m,
                    }
                }
                return Some(lerp(at, next, b));
            }
            if there <= phi {
                // As along the field: a cell's worth of steps more.
                stalled += 1;
                if stalled > STALLS {
                    return None;
                }
            } else {
                stalled = 0;
                phi = there;
            }
            at = next;
        }
        None
    }

    fn rk4(&self, p: [f64; 3], h: f64) -> Option<[f64; 3]> {
        let k1 = self.flow_at(p)?;
        let k2 = self.flow_at(add(p, k1, h / 2.0))?;
        let k3 = self.flow_at(add(p, k2, h / 2.0))?;
        let k4 = self.flow_at(add(p, k3, h))?;
        Some([0, 1, 2].map(|a| p[a] + h / 6.0 * (k1[a] + 2.0 * k2[a] + 2.0 * k3[a] + k4[a])))
    }
}

fn add(p: [f64; 3], v: [f64; 3], s: f64) -> [f64; 3] {
    [p[0] + v[0] * s, p[1] + v[1] * s, p[2] + v[2] * s]
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (n > 1e-300).then(|| v.map(|x| x / n))
}
