//! Stretch: move the vertices inside a stretch volume by a vector and leave the rest — the
//! geometry half of the hierarchy-free stretch tool. The engine picks the volume (a window on
//! the screen plane with a depth, a face's bounds with a bound height, or a precise box) and the
//! delta; this core answers which points move and where they land.

use crate::{add, dot, sub, Frame, Plane, P2, P3};

/// An axis-aligned stretch volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: P3,
    pub max: P3,
}

impl Bounds {
    /// Does the volume contain `p` (edges included)?
    pub fn contains(&self, p: P3) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] && p[i] <= self.max[i])
    }

    /// The volume of the Face Bounds tool: the face's screen rectangle grown by `height` around
    /// and `height` deep each way off its plane. A 4x4 face at height 4 selects 12x12x8 — the
    /// face's own size plus the height each way.
    pub fn around_face(plane: Plane, corners: &[P2], height: f64) -> Bounds {
        let frame = Frame::on_plane(plane);
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for c in corners {
            for i in 0..2 {
                lo[i] = lo[i].min(c[i]);
                hi[i] = hi[i].max(c[i]);
            }
        }
        let min3 = frame.to_3d([lo[0] - height, lo[1] - height]);
        let max3 = frame.to_3d([hi[0] + height, hi[1] + height]);
        let n = plane.normal;
        let down = add(min3, crate::scale(n, -height));
        let up = add(max3, crate::scale(n, height));
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for p in [min3, max3, down, up] {
            for i in 0..3 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
        Bounds { min, max }
    }
}

/// Where each vertex lands after the stretch: the ones in the volume move by `delta`.
pub fn stretch(vertices: &[P3], volume: &Bounds, delta: P3) -> Vec<P3> {
    if !crate::finite3(delta) {
        // A delta that is not a number would put NaN into every vertex it moves. Nothing moves
        // instead, which reads to the user as the drag doing nothing rather than as a broken model.
        return vertices.to_vec();
    }
    vertices.iter().map(|&p| if volume.contains(p) { add(p, delta) } else { p }).collect()
}

/// Which vertices move, so the caller can report the count or warn about shared components.
pub fn moving(vertices: &[P3], volume: &Bounds) -> Vec<bool> {
    vertices.iter().map(|&p| volume.contains(p)).collect()
}

/// The stretch delta from the two clicks: `from` to `to`, projected on the axis the user locked,
/// where one is locked.
pub fn delta(from: P3, to: P3, axis_lock: Option<P3>) -> P3 {
    let d = sub(to, from);
    match axis_lock {
        None => d,
        Some(axis) => {
            let axis = crate::norm(axis);
            crate::scale(axis, dot(d, axis))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_vertices_inside_move() {
        let volume = Bounds { min: [0.0, 0.0, 0.0], max: [1.0, 1.0, 1.0] };
        let vertices = vec![[0.5, 0.5, 0.5], [2.0, 0.5, 0.5], [1.0, 1.0, 1.0]];
        let out = stretch(&vertices, &volume, [10.0, 0.0, 0.0]);
        assert_eq!(out[0], [10.5, 0.5, 0.5]);
        assert_eq!(out[1], [2.0, 0.5, 0.5]);
        assert_eq!(out[2], [11.0, 1.0, 1.0], "the boundary counts as inside");
        assert_eq!(moving(&vertices, &volume), [true, false, true]);
    }

    #[test]
    fn face_bounds_grow_by_the_height() {
        let plane = Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let face = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
        let b = Bounds::around_face(plane, &face, 4.0);
        assert!((b.min[0] + 4.0).abs() < 1e-9 && (b.max[0] - 8.0).abs() < 1e-9, "4-inch face + 4 each way");
        assert!((b.min[2] + 4.0).abs() < 1e-9 && (b.max[2] - 4.0).abs() < 1e-9, "height deep each way");
    }

    #[test]
    fn an_axis_lock_keeps_the_delta_on_the_axis() {
        let d = delta([0.0, 0.0, 0.0], [3.0, 4.0, 0.0], Some([0.0, 1.0, 0.0]));
        assert_eq!(d, [0.0, 4.0, 0.0]);
        let d = delta([0.0, 0.0, 0.0], [3.0, 4.0, 0.0], None);
        assert_eq!(d, [3.0, 4.0, 0.0]);
    }
}
