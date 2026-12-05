//! Chalkline: copy an edge onto the face you're looking at, offset by a distance — the fast way
//! to draw parallel to what is already there. Single line, double line (a pair at a distance),
//! and a line from a point at a set angle. Multiply (`*4`) and divide (`/4`) counts repeat the
//! offset; the engine layer expands those, this core answers one offset at a time.

use crate::{add, cross, norm, scale, sub, Plane, Seg3, P3};

/// Which side of the edge the offset falls on, seen against the face's normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// The line parallel to `edge` at `distance` on `side`, drawn on `plane`. The edge should lie
/// on (or be projected onto) the plane first; the offset direction is perpendicular to the edge
/// within the plane.
pub fn offset_line(plane: Plane, edge: Seg3, distance: f64, side: Side) -> Seg3 {
    let dir = norm(sub(edge.1, edge.0));
    // Perpendicular to the edge inside the plane: normal x direction (left of the direction,
    // seen from the normal's side).
    let perp = norm(cross(plane.normal, dir));
    let off = scale(perp, if side == Side::Left { distance } else { -distance });
    (add(edge.0, off), add(edge.1, off))
}

/// The pair of lines double-line mode draws: the reference edge offset to both sides, the two
/// `gap` apart, centered on the edge or started from it, by `reference`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoubleRef {
    /// The pair straddles the picked edge.
    Centered,
    /// The picked edge is the left line of the pair.
    LeftLine,
    /// The picked edge is the right line of the pair.
    RightLine,
}

/// Double-line mode: the two lines `gap` apart the picked edge refers to, per `reference`.
pub fn double_line(plane: Plane, edge: Seg3, gap: f64, reference: DoubleRef) -> (Seg3, Seg3) {
    let (l, r) = match reference {
        DoubleRef::Centered => (gap / 2.0, gap / 2.0),
        DoubleRef::LeftLine => (0.0, gap),
        DoubleRef::RightLine => (gap, 0.0),
    };
    (offset_line(plane, edge, l, Side::Left), offset_line(plane, edge, r, Side::Right))
}

/// Chalkline's angle mode: the line from `point` at `angle` (radians, counter-clockwise from the
/// reference edge's direction, seen against the plane's normal), `length` long.
pub fn angled_line(plane: Plane, reference: Seg3, point: P3, angle: f64, length: f64) -> Seg3 {
    let dir = norm(sub(reference.1, reference.0));
    let (sin, cos) = angle.sin_cos();
    // Rodrigues' rotation of dir around the plane normal.
    let n = plane.normal;
    let term1 = scale(dir, cos);
    let term2 = scale(cross(n, dir), sin);
    let term3 = scale(n, crate::dot(n, dir) * (1.0 - cos));
    let turned = norm(add(add(term1, term2), term3));
    (point, add(point, scale(turned, length)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dist;

    fn ground() -> Plane {
        Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
    }

    #[test]
    fn an_offset_line_runs_parallel_at_the_distance() {
        let edge = ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]);
        let (a, b) = offset_line(ground(), edge, 2.0, Side::Left);
        assert!((dist(a, [0.0, 2.0, 0.0]) < 1e-9) && (dist(b, [10.0, 2.0, 0.0]) < 1e-9), "left of +X seen from +Z is +Y");
        let (a, _) = offset_line(ground(), edge, 2.0, Side::Right);
        assert!(dist(a, [0.0, -2.0, 0.0]) < 1e-9);
    }

    #[test]
    fn double_line_centers_or_starts_from_the_edge() {
        let edge = ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]);
        let (l, r) = double_line(ground(), edge, 1.0, DoubleRef::Centered);
        assert!(dist(l.0, [0.0, 0.5, 0.0]) < 1e-9 && dist(r.0, [0.0, -0.5, 0.0]) < 1e-9);
        let (l, r) = double_line(ground(), edge, 1.0, DoubleRef::LeftLine);
        assert!(dist(l.0, [0.0, 0.0, 0.0]) < 1e-9 && dist(r.0, [0.0, -1.0, 0.0]) < 1e-9);
    }

    #[test]
    fn an_angled_line_turns_from_the_reference() {
        let edge = ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]);
        let (a, b) = angled_line(ground(), edge, [1.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2, 5.0);
        assert!(dist(a, [1.0, 1.0, 0.0]) < 1e-9);
        assert!(dist(b, [1.0, 6.0, 0.0]) < 1e-9, "90 degrees from +X is +Y, got {b:?}");
    }
}
