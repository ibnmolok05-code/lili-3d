//! Section: cut a mesh with a plane and give back the closed loops the cut draws — the geometry
//! behind the section tool and section views. The engine shows the loops as edges and can fill
//! them as a section face; this core computes them.

use crate::{add, cross, dot, norm, scale, sub, Plane, P3};

/// A closed loop of a section cut, in 3D (on the cutting plane).
pub type Loop = Vec<P3>;

/// The cut of `triangles` by `plane`: one closed loop per piece of the mesh the plane crosses,
/// points on the plane, loops closed. Triangles only touching the plane at a point or edge
/// contribute nothing; coplanar triangles are left to the caller.
pub fn cut(points: &[P3], triangles: &[[usize; 3]], plane: &Plane) -> Vec<Loop> {
    if !points.iter().all(|&p| crate::finite3(p)) || !crate::finite3(plane.origin) || !crate::finite3(plane.normal) {
        return Vec::new();
    }
    // Weld crossings to shared points first (quantized to 0.1 µm), so a corner two triangles
    // both cut is one point and the walk below can close the loop exactly.
    let mut welded: Vec<P3> = Vec::new();
    let mut index_of = |p: P3| -> usize {
        let key = [0, 1, 2].map(|i| (p[i] * 1e4).round() as i64);
        for (i, q) in welded.iter().enumerate() {
            if [0, 1, 2].map(|k| (q[k] * 1e4).round() as i64) == key {
                return i;
            }
        }
        welded.push(p);
        welded.len() - 1
    };
    let mut segments: Vec<(usize, usize)> = Vec::new();
    for t in triangles {
        let (Some(&a), Some(&b), Some(&c)) = (points.get(t[0]), points.get(t[1]), points.get(t[2])) else {
            continue;
        };
        let mut hits: Vec<P3> = Vec::new();
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let dp = plane.signed_distance(p);
            let dq = plane.signed_distance(q);
            if (dp > 0.0) != (dq > 0.0) {
                if let Some(t) = plane.intersect_segment(p, q) {
                    hits.push(add(p, scale(sub(q, p), t)));
                }
            }
        }
        // Two crossings: a real segment; three or more can only be a degenerate touch.
        if hits.len() == 2 {
            let (i, j) = (index_of(hits[0]), index_of(hits[1]));
            if i != j {
                segments.push((i, j));
            }
        }
    }
    chain(&welded, segments)
        .into_iter()
        .map(|l| simplify(&l))
        .filter(|l| l.len() >= 3)
        .collect()
}

/// A loop without its redundant points: a vertex between two collinear neighbours (a triangle's
/// diagonal crossing on a flat side) is dropped.
fn simplify(path: &[P3]) -> Loop {
    let n = path.len();
    let mut out: Loop = Vec::with_capacity(n);
    for i in 0..n {
        let prev = path[(i + n - 1) % n];
        let here = path[i];
        let next = path[(i + 1) % n];
        let (u, v) = (sub(here, prev), sub(next, here));
        let straight = crate::len(cross(u, v)) < 1e-9 && dot(u, v) > 0.0;
        if !straight {
            out.push(here);
        }
    }
    out
}

/// Walk segments end to end into closed loops over welded point indices.
fn chain(points: &[P3], segments: Vec<(usize, usize)>) -> Vec<Loop> {
    let mut used = vec![false; segments.len()];
    let mut done: Vec<Loop> = Vec::new();
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (a, b) = segments[start];
        let mut walk = vec![a, b];
        loop {
            let current = *walk.last().unwrap();
            if current == walk[0] {
                walk.pop();
                if walk.len() >= 3 {
                    done.push(walk.iter().map(|&i| points[i]).collect());
                }
                break;
            }
            let next = (0..segments.len()).find(|&i| {
                !used[i] && (segments[i].0 == current || segments[i].1 == current)
            });
            match next {
                Some(i) => {
                    used[i] = true;
                    let (p, q) = segments[i];
                    walk.push(if p == current { q } else { p });
                }
                None => {
                    if walk.len() >= 3 {
                        done.push(walk.iter().map(|&i| points[i]).collect());
                    }
                    break;
                }
            }
        }
    }
    done
}

/// A loop's area on the plane (positive regardless of winding).
pub fn loop_area(plane: &Plane, path: &[P3]) -> f64 {
    if path.len() < 3 {
        return 0.0;
    }
    // Fan-triangulate and sum the triangle areas.
    let origin = path[0];
    let mut area = 0.0;
    for i in 1..path.len() - 1 {
        let u = sub(path[i], origin);
        let v = sub(path[i + 1], origin);
        area += crate::len(cross(u, v)) / 2.0;
    }
    let _ = (plane, dot, norm);
    area
}

/// A section drawn as a view: the cut's loops laid on a view plane, in millimetres of the sheet.
///
/// The section tool cuts where it stands; a section view is that cut looked at square on and
/// placed, which is what goes on a sheet or into an export. Loops keep their order and their
/// winding, so a filled section still reads as a filled section.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionView {
    /// The loops in view coordinates, scaled.
    pub loops: Vec<Vec<crate::P2>>,
    /// The view rectangle the loops occupy, `[[min x, min y], [max x, max y]]`.
    pub bounds: [crate::P2; 2],
    /// The scale applied, so the caller can label the view.
    pub scale: f64,
}

/// Project a cut onto `view` and scale it. `view`'s plane must face the cutting plane (its normal
/// parallel to the cutting plane's normal); a view that looks at the cut edge-on has nothing to
/// show and returns `None`.
pub fn section_view(cut_loops: &[Loop], cutting: &Plane, view: &Plane, scale: f64) -> Option<SectionView> {
    if dot(view.normal, cutting.normal).abs() < 0.999 {
        return None;
    }
    let frame = crate::Frame::on_plane(*view);
    let loops: Vec<Vec<crate::P2>> = cut_loops
        .iter()
        .map(|path| {
            path.iter()
                .map(|&p| {
                    let flat = frame.to_2d(p);
                    [flat[0] * scale, flat[1] * scale]
                })
                .collect()
        })
        .collect();
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for point in loops.iter().flatten() {
        for i in 0..2 {
            min[i] = min[i].min(point[i]);
            max[i] = max[i].max(point[i]);
        }
    }
    if !min[0].is_finite() {
        return None;
    }
    Some(SectionView { loops, bounds: [min, max], scale })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dist;

    fn box_mesh() -> (Vec<P3>, Vec<[usize; 3]>) {
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ];
        let triangles = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        (points, triangles)
    }

    #[test]
    fn a_flat_cut_through_a_box_is_one_square_loop() {
        let (points, triangles) = box_mesh();
        let plane = Plane::new([0.0, 0.0, 0.5], [0.0, 0.0, 1.0]);
        let loops = cut(&points, &triangles, &plane);
        assert_eq!(loops.len(), 1, "one closed loop, got {}", loops.len());
        assert_eq!(loops[0].len(), 4, "a square: 4 corners");
        assert!((loop_area(&plane, &loops[0]) - 1.0).abs() < 1e-9, "area 1");
        assert!(loops[0].iter().all(|p| (p[2] - 0.5).abs() < 1e-9), "on the plane");
    }

    #[test]
    fn a_diagonal_cut_gives_a_rectangle() {
        let (points, triangles) = box_mesh();
        // The plane x + y = 1 cuts the box through two opposite vertical edges: a rectangle.
        let plane = Plane::new([0.5, 0.5, 0.0], [1.0, 1.0, 0.0]);
        let loops = cut(&points, &triangles, &plane);
        assert_eq!(loops.len(), 1);
        let area = loop_area(&plane, &loops[0]);
        assert!((area - 2f64.sqrt()).abs() < 1e-6, "1 x sqrt(2), got {area}");
    }

    #[test]
    fn a_section_view_lays_the_cut_on_the_view_plane() {
        let (points, triangles) = box_mesh();
        let cutting = Plane::new([0.0, 0.0, 0.5], [0.0, 0.0, 1.0]);
        let loops = cut(&points, &triangles, &cutting);
        assert_eq!(loops.len(), 1);

        // Looking straight at the cut: the box is 1 x 1, at half scale 0.5 x 0.5.
        let view = Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let drawn = section_view(&loops, &cutting, &view, 0.5).unwrap();
        assert_eq!(drawn.loops.len(), 1);
        assert_eq!(drawn.loops[0].len(), 4);
        let [min, max] = drawn.bounds;
        assert!((max[0] - min[0] - 0.5).abs() < 1e-6, "{min:?} {max:?}");
        assert!((max[1] - min[1] - 0.5).abs() < 1e-6, "{min:?} {max:?}");
        assert_eq!(drawn.scale, 0.5);

        // A view edge-on to the cut has nothing to show.
        let edge_on = Plane::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(section_view(&loops, &cutting, &edge_on, 1.0).is_none());
    }

    #[test]
    fn a_cut_missing_the_mesh_is_empty() {
        let (points, triangles) = box_mesh();
        let plane = Plane::new([0.0, 0.0, 5.0], [0.0, 0.0, 1.0]);
        assert!(cut(&points, &triangles, &plane).is_empty());
    }

    #[test]
    fn a_cut_through_a_corner_touches_nothing() {
        let (points, triangles) = box_mesh();
        // Through the single corner (0,0,0) only: no area, no loop.
        let plane = Plane::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        let loops = cut(&points, &triangles, &plane);
        assert!(loops.iter().all(|l| loop_area(&plane, l) < 1e-9), "degenerate touch only");
        let _ = dist;
    }
}
