//! Make 2D: project a model onto a view plane as 2D linework, with edges behind other geometry
//! marked hidden — the geometry half of make-2D. The engine turns the result into edges in the
//! model (then exports DXF for Lili CAD) or into a drawing.

use crate::{add, dot, norm, scale, sub, Frame, P3, P2};

/// One projected edge: its two ends in the view plane's coordinates, and whether it is visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectedEdge {
    pub a: P2,
    pub b: P2,
    pub visible: bool,
}

/// Project the mesh's feature edges onto `frame`: the boundary edges and the creases where two
/// faces meet at an angle, never the triangulation's interior diagonals. Each edge is drawn once
/// and marked hidden when the mesh covers it from the viewer's side. `view_dir` points from the
/// geometry toward the viewer (the camera looks along its negative).
pub fn project(points: &[P3], triangles: &[[usize; 3]], frame: &Frame, view_dir: P3) -> Vec<ProjectedEdge> {
    let view = norm(view_dir);
    let mut edges: Vec<((usize, usize), Vec<usize>)> = Vec::new();
    for (k, t) in triangles.iter().enumerate() {
        for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if i >= points.len() || j >= points.len() || i == j {
                continue;
            }
            let key = if i < j { (i, j) } else { (j, i) };
            match edges.iter_mut().find(|(e, _)| *e == key) {
                Some((_, faces)) => faces.push(k),
                None => edges.push((key, vec![k])),
            }
        }
    }
    // A feature edge: on the boundary (one face), or a crease (two faces meeting at an angle).
    let normal = |k: usize| -> P3 {
        let t = triangles[k];
        let (Some(&a), Some(&b), Some(&c)) = (points.get(t[0]), points.get(t[1]), points.get(t[2])) else {
            return [0.0, 0.0, 0.0];
        };
        norm(crate::cross(sub(b, a), sub(c, a)))
    };
    let feature: Vec<(usize, usize)> = edges
        .into_iter()
        .filter(|(_, faces)| match faces.as_slice() {
            [_] => true,
            [f, g] => dot(normal(*f), normal(*g)) < 0.999,
            _ => true,
        })
        .map(|(e, _)| e)
        .collect();
    // Depth of each vertex toward the viewer.
    let depth = |p: P3| dot(p, view);
    let mut out = Vec::with_capacity(feature.len());
    for (i, j) in feature {
        let (a3, b3) = (points[i], points[j]);
        let mid = scale(add(a3, b3), 0.5);
        let visible = !covered(points, triangles, mid, view, depth);
        out.push(ProjectedEdge { a: frame.to_2d(a3), b: frame.to_2d(b3), visible });
    }
    out
}

/// Is `point` behind the mesh from the viewer's side: does any triangle the ray toward the
/// viewer crosses lie in front of it?
fn covered(points: &[P3], triangles: &[[usize; 3]], point: P3, view: P3, depth: impl Fn(P3) -> f64) -> bool {
    let here = depth(point);
    for t in triangles {
        let (Some(&a), Some(&b), Some(&c)) = (points.get(t[0]), points.get(t[1]), points.get(t[2])) else {
            continue;
        };
        if let Some(hit) = ray_triangle(point, view, a, b, c) {
            // A crossing strictly in front of the point hides it.
            if hit > 1e-9 && depth(add(point, scale(view, hit))) > here + 1e-9 {
                return true;
            }
        }
    }
    false
}

/// Where the ray `from + t·dir` crosses the triangle (Möller–Trumbore), as `t`.
fn ray_triangle(from: P3, dir: P3, a: P3, b: P3, c: P3) -> Option<f64> {
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let h = crate::cross(dir, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(from, a);
    let u = dot(s, h) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = crate::cross(s, e1);
    let v = dot(dir, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some(dot(e2, q) * inv)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground_frame() -> Frame {
        Frame::on_plane(crate::Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]))
    }

    #[test]
    fn a_flat_square_projects_to_its_four_edges_only() {
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]];
        let triangles = vec![[0, 1, 2], [0, 2, 3]];
        let edges = project(&points, &triangles, &ground_frame(), [0.0, 0.0, 1.0]);
        assert_eq!(edges.len(), 4, "the coplanar diagonal is not a feature edge");
        assert!(edges.iter().all(|e| e.visible));
    }

    #[test]
    fn an_edge_behind_a_plate_is_hidden() {
        // A lower square with a plate above it, viewed from +Z: the lower square's edges are hidden.
        let mut points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]];
        let low = vec![[0, 1, 2], [0, 2, 3]];
        let base = points.len();
        points.extend([[0.0, 0.0, 5.0], [10.0, 0.0, 5.0], [10.0, 10.0, 5.0], [0.0, 10.0, 5.0]]);
        let mut triangles = low;
        triangles.extend([[base, base + 1, base + 2], [base, base + 2, base + 3]]);
        let edges = project(&points, &triangles, &ground_frame(), [0.0, 0.0, 1.0]);
        let hidden = edges.iter().filter(|e| !e.visible).count();
        assert_eq!(hidden, 4, "the lower square's four edges are behind the plate, got {hidden}");
        let _ = norm;
    }
}
