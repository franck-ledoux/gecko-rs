//! Fun sheets: a layer of blocks along surfaces of the model, **parallel**
//! to them — every node of its inner side at one distance from each
//! surface it lies along.
//!
//! The pillowing lays the layer and draws the nodes in; what is here puts
//! each node drawn in where the layer is that distance thick. A node along
//! one surface goes straight in along its normal; along two, to where the
//! two offsets of them cross — the mitre, exactly; and a node that slides
//! on a neighbouring surface or curve stays on it, at that distance from
//! the surfaces it left.

/// Where `x` goes: `d` from each surface in `from`, staying on `on` (a
/// curve or a surface) if given. `project` is the geometry's projection,
/// `(dim, tag, point)`, and `inward` the way the node was drawn in — the
/// side of the surfaces the layer is on, read where `x` is still on one.
///
/// Gauss–Newton on the distances, each residual the distance to a surface
/// less `d`, its gradient the unit vector from the surface to the point;
/// the least step that zeroes them all, then back onto `on`. A node with
/// more surfaces than it has freedom (on a curve, along two surfaces) gets
/// the least-squares point. Hands back the point and the worst residual.
pub fn offset(
    x: [f64; 3],
    d: f64,
    from: &[i32],
    on: Option<(u8, i32)>,
    inward: [f64; 3],
    project: impl Fn(u8, i32, [f64; 3]) -> Option<[f64; 3]>,
) -> ([f64; 3], f64) {
    let mut x = x;
    let k = from.len();
    if k == 0 || d.is_nan() || d <= 0.0 {
        return (x, 0.0);
    }
    let unit = |v: [f64; 3]| {
        let n = norm(v);
        if n > 0.0 {
            v.map(|c| c / n)
        } else {
            v
        }
    };
    let inward = unit(inward);
    for _ in 0..60 {
        let mut grads: Vec<[f64; 3]> = Vec::with_capacity(k);
        let mut res: Vec<f64> = Vec::with_capacity(k);
        for tag in from {
            let Some(q) = project(2, *tag, x) else {
                return (x, f64::INFINITY);
            };
            let v = [0, 1, 2].map(|i| x[i] - q[i]);
            let len = norm(v);
            // On the surface, or as near as rounding has it: the normal is
            // the way in.
            let g = if len < 1e-12 * (1.0 + d) {
                inward
            } else {
                v.map(|c| c / len)
            };
            grads.push(g);
            res.push(len - d);
        }
        let worst = res.iter().fold(0.0_f64, |m, r| m.max(r.abs()));
        if worst <= 1e-12 * (1.0 + d) {
            break;
        }
        // dx = -Gᵀ (G Gᵀ)⁻¹ r, the least step that zeroes the residuals to
        // first order; a little regularisation for surfaces that meet at a
        // shallow angle, where G Gᵀ is near singular.
        let mut a = vec![vec![0.0; k]; k];
        for i in 0..k {
            for j in 0..k {
                a[i][j] = dot(grads[i], grads[j]);
            }
            a[i][i] += 1e-12;
        }
        let Some(y) = solve(a, res.clone()) else {
            break;
        };
        let mut step = [0.0; 3];
        for i in 0..k {
            for c in 0..3 {
                step[c] -= grads[i][c] * y[i];
            }
        }
        // Never more than the layer at a time: far from the solution the
        // linearisation is a guess.
        let s = norm(step);
        if s > d {
            step = step.map(|c| c * d / s);
        }
        x = [0, 1, 2].map(|c| x[c] + step[c]);
        if let Some((dim, tag)) = on {
            if let Some(p) = project(dim, tag, x) {
                x = p;
            }
        }
        if s <= 1e-14 * (1.0 + d) {
            break;
        }
    }
    // Measured where it ended, not where the last step started.
    let mut end = 0.0_f64;
    for tag in from {
        if let Some(q) = project(2, *tag, x) {
            end = end.max((norm([0, 1, 2].map(|i| x[i] - q[i])) - d).abs());
        }
    }
    (x, end)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(v: [f64; 3]) -> f64 {
    dot(v, v).sqrt()
}

/// Gaussian elimination with partial pivoting; None when singular.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|i, j| a[*i][col].abs().total_cmp(&a[*j][col].abs()))?;
        if a[pivot][col].abs() < 1e-300 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..n {
            let f = a[row][col] / a[col][col];
            let pivot = a[col].clone();
            for (x, p) in a[row][col..].iter_mut().zip(&pivot[col..]) {
                *x -= f * p;
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let s: f64 = (row + 1..n).map(|c| a[row][c] * x[c]).sum();
        x[row] = (b[row] - s) / a[row][row];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cylinder x² + y² = 1 (surface 1), the plane z = 0 (surface 2),
    /// and the plane x = 0 (surface 3), by their closed forms.
    fn project(dim: u8, tag: i32, p: [f64; 3]) -> Option<[f64; 3]> {
        assert_eq!(dim, 2);
        match tag {
            1 => {
                let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
                Some([p[0] / r, p[1] / r, p[2]])
            }
            2 => Some([p[0], p[1], 0.0]),
            3 => Some([0.0, p[1], p[2]]),
            _ => None,
        }
    }

    #[test]
    fn a_node_along_one_surface_goes_straight_in() {
        // Drawn in crooked, it ends on the cylinder r = 0.9 — and on the
        // normal through where it was, give or take the crook.
        let (x, err) = offset(
            [0.95, 0.05, 0.3],
            0.1,
            &[1],
            None,
            [-1.0, 0.0, 0.0],
            project,
        );
        let r = (x[0] * x[0] + x[1] * x[1]).sqrt();
        assert!((r - 0.9).abs() < 1e-12, "r = {r}");
        assert!(err < 1e-12);
        assert!((x[2] - 0.3).abs() < 1e-12);
    }

    #[test]
    fn a_node_on_the_surface_goes_in_along_the_way_it_was_drawn() {
        let (x, _) = offset([0.0, 1.0, 0.5], 0.2, &[1], None, [0.0, -1.0, 0.0], project);
        assert!((x[1] - 0.8).abs() < 1e-12 && x[0].abs() < 1e-12, "{x:?}");
    }

    #[test]
    fn a_node_along_two_surfaces_goes_to_where_their_offsets_cross() {
        // The rim where the cylinder meets the floor: in by d from both.
        let (x, err) = offset(
            [0.97, 0.0, 0.02],
            0.1,
            &[1, 2],
            None,
            [-1.0, 0.0, 1.0],
            project,
        );
        assert!(err < 1e-12, "err = {err}");
        assert!(
            (x[0] - 0.9).abs() < 1e-12 && (x[2] - 0.1).abs() < 1e-12,
            "{x:?}"
        );
    }

    #[test]
    fn a_node_that_slides_stays_on_its_surface() {
        // Along the cylinder, sliding on the plane x = 0: it ends on that
        // plane, at y = 0.9.
        let (x, err) = offset(
            [0.0, 0.97, 0.4],
            0.1,
            &[1],
            Some((2, 3)),
            [0.0, -1.0, 0.0],
            project,
        );
        assert!(err < 1e-12 && x[0] == 0.0, "{x:?}");
        assert!((x[1] - 0.9).abs() < 1e-12, "{x:?}");
    }
}
