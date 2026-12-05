//! Extend: run an edge forward along its own direction until it meets a face — the geometry half
//! of the extend tool. The engine collects the candidate faces; this core finds the nearest hit.

use crate::{add, dot, norm, scale, sub, Plane, Seg3, P3};

/// Where an extension landed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The point the edge reaches.
    pub point: P3,
    /// How far past the edge's end it is.
    pub distance: f64,
    /// Which candidate plane it met (index into the input).
    pub plane: usize,
}

/// Extend `edge` past its end (or past its start with `backwards`) to the nearest of `planes`.
/// Planes behind the direction of travel and hits at a hair's distance (the edge already
/// touches) are passed over; the nearest real hit wins.
pub fn extend(edge: Seg3, planes: &[Plane], backwards: bool) -> Option<Hit> {
    let (from, toward) = if backwards { (edge.1, edge.0) } else { (edge.0, edge.1) };
    let dir = norm(sub(toward, from));
    if crate::len(dir) < 1e-12 {
        return None;
    }
    let start = toward;
    let mut best: Option<Hit> = None;
    for (i, plane) in planes.iter().enumerate() {
        let denom = dot(dir, plane.normal);
        if denom.abs() < 1e-12 {
            continue; // parallel: never meets
        }
        let t = plane.signed_distance(start) / -denom * -1.0;
        // signed_distance is (p - origin)·n; solving (start + t·dir - origin)·n = 0:
        let t = {
            let _ = t;
            -plane.signed_distance(start) / denom
        };
        if t <= 1e-9 {
            continue; // behind the start, or the edge already lies on this plane
        }
        let point = add(start, scale(dir, t));
        if best.as_ref().is_none_or(|h| t < h.distance) {
            best = Some(Hit { point, distance: t, plane: i });
        }
    }
    best
}

/// Extend both ways: the segment that reaches from the nearest face behind to the nearest ahead.
pub fn extend_both(edge: Seg3, planes: &[Plane]) -> Option<(P3, P3)> {
    let forward = extend(edge, planes, false)?;
    let backward = extend(edge, planes, true)?;
    Some((backward.point, forward.point))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall_at(x: f64) -> Plane {
        Plane::new([x, 0.0, 0.0], [1.0, 0.0, 0.0])
    }

    #[test]
    fn an_edge_reaches_the_nearest_face_ahead() {
        let edge = ([0.0, 0.0, 0.0], [5.0, 0.0, 0.0]);
        let hit = extend(edge, &[wall_at(10.0), wall_at(20.0)], false).unwrap();
        assert!((hit.point[0] - 10.0).abs() < 1e-9 && (hit.distance - 5.0).abs() < 1e-9);
        assert_eq!(hit.plane, 0);
    }

    #[test]
    fn backwards_extends_the_other_way() {
        let edge = ([5.0, 0.0, 0.0], [10.0, 0.0, 0.0]);
        let hit = extend(edge, &[wall_at(0.0), wall_at(20.0)], true).unwrap();
        assert!((hit.point[0]).abs() < 1e-9, "reached x=0, got {:?}", hit.point);
    }

    #[test]
    fn a_face_the_edge_already_touches_is_skipped() {
        let edge = ([0.0, 0.0, 0.0], [5.0, 0.0, 0.0]);
        let hit = extend(edge, &[wall_at(5.0), wall_at(9.0)], false).unwrap();
        assert!((hit.point[0] - 9.0).abs() < 1e-9, "the wall at the tip is not a target");
    }

    #[test]
    fn parallel_never_meets() {
        let edge = ([0.0, 0.0, 0.0], [5.0, 0.0, 0.0]);
        let floor = Plane::new([0.0, 0.0, -1.0], [0.0, 0.0, 1.0]);
        assert!(extend(edge, &[floor], false).is_none());
    }
}
