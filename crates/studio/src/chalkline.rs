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

/// A whole boundary offset by `distance`: positive moves it into the face's interior, negative
/// away from it. Corners are mitred — each new corner is where the two offset edges would meet —
/// so a square comes back a square with sharp corners, which is what the offset tool and the
/// trowel's Enable Offset both need.
///
/// `None` when the boundary is not a closed loop of three or more points, or when the offset would
/// turn the loop inside out (a distance past the loop's own size).
pub fn offset_loop(plane: Plane, boundary: &[P3], distance: f64) -> Option<Vec<P3>> {
    if !boundary.iter().all(|&p| crate::finite3(p)) {
        return None;
    }
    // Repeated points are not corners. A boundary out of an imported model often carries them, and
    // a zero-length edge has no direction to offset along, so the mitre would collapse the loop.
    // Dropping them changes nothing about the shape the user drew.
    let mut cleaned: Vec<P3> = Vec::with_capacity(boundary.len());
    for &point in boundary {
        if cleaned.last().map_or(true, |&last| crate::dist(point, last) > 1e-9) {
            cleaned.push(point);
        }
    }
    if cleaned.len() > 2 && crate::dist(cleaned[0], *cleaned.last()?) <= 1e-9 {
        cleaned.pop();
    }
    let boundary = &cleaned[..];
    if boundary.len() < 3 {
        return None;
    }
    let frame = crate::Frame::on_plane(plane);
    let mut flat: Vec<crate::P2> = boundary.iter().map(|&p| frame.to_2d(p)).collect();
    // Work counter-clockwise, so the interior is always to the left of each edge, then put the
    // loop back the way it came in.
    let reversed = signed_area(&flat) < 0.0;
    if reversed {
        flat.reverse();
    }
    let n = flat.len();
    let mut corners = Vec::with_capacity(n);
    for i in 0..n {
        let prev = flat[(i + n - 1) % n];
        let here = flat[i];
        let next = flat[(i + 1) % n];
        let into = unit(sub2(here, prev));
        let out = unit(sub2(next, here));
        let inward_into = [-into[1], into[0]];
        let inward_out = [-out[1], out[0]];
        let a = [here[0] + inward_into[0] * distance, here[1] + inward_into[1] * distance];
        let b = [here[0] + inward_out[0] * distance, here[1] + inward_out[1] * distance];
        match meet(a, into, b, out) {
            Some(point) => corners.push(point),
            // A straight run has no corner to mitre: the offset point is the same on both edges.
            None => corners.push(a),
        }
    }
    // An offset past the loop's own size collapses it: an edge turns away from the direction it
    // started in, or the boundary crosses itself. The tool refuses rather than draw that, and so
    // do we.
    for i in 0..n {
        let was = unit(sub2(flat[(i + 1) % n], flat[i]));
        let now = unit(sub2(corners[(i + 1) % n], corners[i]));
        if was[0] * now[0] + was[1] * now[1] <= 1e-9 {
            return None;
        }
    }
    if self_intersects(&corners) {
        return None;
    }
    if reversed {
        corners.reverse();
    }
    Some(corners.iter().map(|&p| frame.to_3d(p)).collect())
}

fn sub2(a: crate::P2, b: crate::P2) -> crate::P2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn unit(v: crate::P2) -> crate::P2 {
    let length = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if length < 1e-12 { [0.0, 0.0] } else { [v[0] / length, v[1] / length] }
}

fn signed_area(points: &[crate::P2]) -> f64 {
    let mut sum = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

/// Does the closed loop cross itself? Edges that only share an endpoint are not a crossing.
fn self_intersects(points: &[crate::P2]) -> bool {
    let n = points.len();
    if n < 4 {
        return false;
    }
    for i in 0..n {
        let (a1, a2) = (points[i], points[(i + 1) % n]);
        for j in (i + 1)..n {
            if j == i || (j + 1) % n == i || j == (i + 1) % n {
                continue; // neighbours share a corner by construction
            }
            let (b1, b2) = (points[j], points[(j + 1) % n]);
            if segments_cross(a1, a2, b1, b2) {
                return true;
            }
        }
    }
    false
}

fn segments_cross(a1: crate::P2, a2: crate::P2, b1: crate::P2, b2: crate::P2) -> bool {
    let side = |p: crate::P2, q: crate::P2, r: crate::P2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let d1 = side(b1, b2, a1);
    let d2 = side(b1, b2, a2);
    let d3 = side(a1, a2, b1);
    let d4 = side(a1, a2, b2);
    ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0))
}

/// Where two lines meet: one through `a` along `da`, one through `b` along `db`.
fn meet(a: crate::P2, da: crate::P2, b: crate::P2, db: crate::P2) -> Option<crate::P2> {
    let denominator = da[0] * db[1] - da[1] * db[0];
    if denominator.abs() < 1e-9 {
        return None;
    }
    let t = ((b[0] - a[0]) * db[1] - (b[1] - a[1]) * db[0]) / denominator;
    Some([a[0] + da[0] * t, a[1] + da[1] * t])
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
    fn an_offset_loop_keeps_its_corners_sharp() {
        let square = vec![[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0], [0.0, 100.0, 0.0]];
        let inset = offset_loop(ground(), &square, 10.0).unwrap();
        assert_eq!(inset.len(), 4);
        assert!(dist(inset[0], [10.0, 10.0, 0.0]) < 1e-9, "{inset:?}");
        assert!(dist(inset[2], [90.0, 90.0, 0.0]) < 1e-9, "{inset:?}");
        // Outward: corners still sharp, just further out.
        let outset = offset_loop(ground(), &square, -10.0).unwrap();
        assert!(dist(outset[0], [-10.0, -10.0, 0.0]) < 1e-9, "{outset:?}");
        // Clockwise input comes back clockwise.
        let mut cw = square.clone();
        cw.reverse();
        let cw_inset = offset_loop(ground(), &cw, 10.0).unwrap();
        // The first corner of the clockwise loop is (0,100), so its inset corner is (10,90).
        assert!(dist(cw_inset[0], [10.0, 90.0, 0.0]) < 1e-9, "{cw_inset:?}");
        assert!(dist(cw_inset[2], [90.0, 10.0, 0.0]) < 1e-9, "{cw_inset:?}");
        // Too far in: the loop would turn inside out, so there is no answer.
        assert!(offset_loop(ground(), &square, 60.0).is_none());
        assert!(offset_loop(ground(), &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], 1.0).is_none());
    }

    #[test]
    fn an_angled_line_turns_from_the_reference() {
        let edge = ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]);
        let (a, b) = angled_line(ground(), edge, [1.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2, 5.0);
        assert!(dist(a, [1.0, 1.0, 0.0]) < 1e-9);
        assert!(dist(b, [1.0, 6.0, 0.0]) < 1e-9, "90 degrees from +X is +Y, got {b:?}");
    }
}
