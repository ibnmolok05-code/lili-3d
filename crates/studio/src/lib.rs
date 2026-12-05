//! The geometry cores of Lili3D's Studio command set: our own implementations of the workflows
//! Curic Studio made SketchUp users love — chalkline offsets, hierarchy-free stretch, extend to
//! face, section cuts, make-2D projection, the Trowel push/pull and DIO 2's object picking. Written from the public behaviour of those tools,
//! not their code.
//!
//! Everything here is pure geometry over plain arrays, so it checks and tests in seconds and the
//! engine commands stay thin adapters over it.
//!
//! # Where each command comes from
//!
//! Built from behaviour the vendor documents publicly (help pages, tutorials, release notes):
//! `chalkline`, `trowel`, `dio2`, `stretch`.
//!
//! Proposed here, from the same public descriptions of what the tools do but without a documented
//! rule for the geometry underneath: `extend`, `section`, `section::view`, `make2d`. These are our
//! reading of the behaviour and are expected to be corrected against real output before anyone
//! relies on them. Nothing in this crate was derived from the vendor's code or assets.

#![forbid(unsafe_code)]

pub mod chalkline;
pub mod dio2;
pub mod extend;
pub mod make2d;
pub mod section;
pub mod stretch;
#[cfg(test)]
mod robustness;
pub mod trowel;

/// A 3D point or vector.
pub type P3 = [f64; 3];
/// A 2D point or vector (on a working plane).
pub type P2 = [f64; 2];
/// A 3D segment.
pub type Seg3 = (P3, P3);
/// A 2D segment.
pub type Seg2 = (P2, P2);

pub(crate) fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn scale(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub(crate) fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(crate) fn len(a: P3) -> f64 {
    dot(a, a).sqrt()
}
pub(crate) fn norm(a: P3) -> P3 {
    let l = len(a);
    if l < 1e-12 { [0.0, 0.0, 0.0] } else { scale(a, 1.0 / l) }
}
/// Whether a point carries a usable number in every coordinate. A NaN or an infinity is what a
/// broken import or a degenerate operation leaves behind, and it poisons every comparison after it,
/// so the cores refuse it at the door instead of carrying it into the model.
pub(crate) fn finite3(p: P3) -> bool {
    p[0].is_finite() && p[1].is_finite() && p[2].is_finite()
}

pub(crate) fn dist(a: P3, b: P3) -> f64 {
    len(sub(a, b))
}

/// A plane: a point on it and its unit normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub origin: P3,
    pub normal: P3,
}

impl Plane {
    pub fn new(origin: P3, normal: P3) -> Plane {
        Plane { origin, normal: norm(normal) }
    }

    /// Signed distance of `p` from the plane.
    pub fn signed_distance(&self, p: P3) -> f64 {
        dot(sub(p, self.origin), self.normal)
    }

    /// The segment's intersection with the plane, as the parameter along it (0 at `a`, 1 at
    /// `b`); none when the segment runs parallel to the plane.
    pub fn intersect_segment(&self, a: P3, b: P3) -> Option<f64> {
        let da = self.signed_distance(a);
        let db = self.signed_distance(b);
        let span = da - db;
        if span.abs() < 1e-12 {
            return None;
        }
        Some(da / span)
    }
}

/// A 2D frame on a plane: its origin, and the plane's X and Y axes in 3D.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub origin: P3,
    pub x: P3,
    pub y: P3,
    pub normal: P3,
}

impl Frame {
    /// A frame on the plane with `normal`, X picked perpendicular to it.
    pub fn on_plane(plane: Plane) -> Frame {
        let n = plane.normal;
        let guide = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let x = norm(cross(guide, n));
        let y = norm(cross(n, x));
        Frame { origin: plane.origin, x, y, normal: n }
    }

    /// The 2D coordinates of a 3D point in this frame.
    pub fn to_2d(&self, p: P3) -> P2 {
        let d = sub(p, self.origin);
        [dot(d, self.x), dot(d, self.y)]
    }

    /// The 3D point of 2D coordinates in this frame.
    pub fn to_3d(&self, p: P2) -> P3 {
        add(self.origin, add(scale(self.x, p[0]), scale(self.y, p[1])))
    }
}
