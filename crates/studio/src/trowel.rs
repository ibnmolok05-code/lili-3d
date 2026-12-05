//! Trowel: push or pull a boundary and say what that does to the object it came from.
//!
//! In Curic DIO 2 the Trowel is a push/pull with solid operations folded in: the same drag can cut
//! a hole, join a volume to the object, cut the hole and leave the new volume standing in it, or
//! make the volume as an object of its own. This module is the geometry and the decision; the
//! engine supplies the boundary, the plane and the distance the user dragged.
//!
//! The behaviour here is written from the tool's public description, not from its code. Where the
//! description leaves a case open, the choice is ours and says so.

use crate::section::loop_area;
use crate::{add, scale, Plane, P3};

/// What a trowel operation does to the object the boundary belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Push a hole through the face. The default for a push.
    Cut,
    /// Join the new volume to the object. The default for a pull.
    Union,
    /// Cut the hole and leave the new volume standing in it as its own object.
    CutAndInsert,
    /// Make the volume as a separate object and leave the face alone.
    Separate,
}

/// The toggles the Trowel tool puts in front of the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Create New Object: the volume becomes its own object, and no hole is cut.
    pub create_new_object: bool,
    /// Create Thickness: a cutting push also leaves the volume standing in the hole.
    pub create_thickness: bool,
    /// TAB during the operation: swap which direction cuts and which joins.
    pub reverse: bool,
    /// The boundary came from Select Hole rather than Select Border. The tool inverts the
    /// push/pull meaning here: pushing joins and pulling cuts, because the boundary already
    /// describes the opening rather than the material around it.
    pub hole: bool,
}

/// The volume a trowel sweeps: the boundary, and the same boundary moved along the normal.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub bottom: Vec<P3>,
    pub top: Vec<P3>,
}

impl Solid {
    /// How far the volume was swept, signed the way the boundary's own normal points: negative
    /// for a push into the face, positive for a pull out of it.
    pub fn height(&self) -> f64 {
        let (Some(a), Some(b)) = (self.bottom.first(), self.top.first()) else { return 0.0 };
        let swept = crate::sub(*b, *a);
        match newell(&self.bottom) {
            Some(normal) => crate::dot(swept, normal),
            None => 0.0,
        }
    }

    /// The volume as polygons: the bottom, the top, and one side per boundary edge, so a kernel
    /// can turn it into a mesh without knowing how it was made.
    pub fn faces(&self) -> Vec<Vec<P3>> {
        let n = self.bottom.len();
        let mut faces = Vec::with_capacity(n + 2);
        if n >= 3 {
            faces.push(self.bottom.clone());
            faces.push(self.top.iter().rev().copied().collect());
            for i in 0..n {
                let j = (i + 1) % n;
                faces.push(vec![self.bottom[i], self.bottom[j], self.top[j], self.top[i]]);
            }
        }
        faces
    }
}

/// The normal of a loop by Newell's rule, which copes with non-planar input the way a face does.
fn newell(loop_: &[P3]) -> Option<P3> {
    if loop_.len() < 3 {
        return None;
    }
    let mut n = [0.0; 3];
    for i in 0..loop_.len() {
        let a = loop_[i];
        let b = loop_[(i + 1) % loop_.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let length = crate::dot(n, n).sqrt();
    if length < 1e-12 {
        None
    } else {
        Some(crate::scale(n, 1.0 / length))
    }
}

/// A finished trowel decision.
#[derive(Clone, Debug, PartialEq)]
pub struct Trowel {
    pub action: Action,
    /// The boundary that was swept, on the face's plane.
    pub boundary: Vec<P3>,
    pub solid: Solid,
}

/// Sweep `boundary` along the plane's normal by `distance`.
///
/// A positive distance pulls the volume out of the face, a negative one pushes it in. `None` when
/// the boundary is not a face or the distance is zero: the tool does not make a zero-thickness
/// trowel, which is why DIO draws flat shapes in its 2D mode instead.
pub fn trowel(plane: Plane, boundary: &[P3], distance: f64, settings: Settings) -> Option<Trowel> {
    if boundary.len() < 3 || distance.abs() < 1e-9 || !distance.is_finite() {
        return None;
    }
    if !boundary.iter().all(|&p| crate::finite3(p)) {
        return None;
    }
    let offset = scale(plane.normal, distance);
    let solid = Solid {
        bottom: boundary.to_vec(),
        top: boundary.iter().map(|&p| add(p, offset)).collect(),
    };
    let pushing = distance < 0.0;
    // Select Hole turns the mechanics round: a push there fills the opening, a pull takes it away.
    let cutting = (pushing != settings.reverse) != settings.hole;
    let action = if settings.create_thickness {
        // Create Thickness wins over Create New Object: the tool toggles one off when the other
        // goes on, and the volume stays in the hole it cut.
        Action::CutAndInsert
    } else if settings.create_new_object {
        Action::Separate
    } else if cutting {
        Action::Cut
    } else {
        Action::Union
    };
    Some(Trowel { action, boundary: boundary.to_vec(), solid })
}

/// Enable Offset: the trowel carried on from a boundary the user offset mid-operation.
///
/// The documented behaviour is an affordance rather than a mode: with Enable Offset on, hovering the
/// boundary during the push/pull and clicking it hands the boundary to the offset tool, and the
/// trowel continues from wherever the offset left it. So the geometry is the offset boundary, swept
/// by the same distance, with the same toggles.
///
/// `distance` is the offset in the boundary's own plane, positive into the face, negative away from
/// it, as the offset tool takes it. `None` when the offset collapses the boundary or the sweep is
/// zero thickness.
pub fn offset_trowel(plane: Plane, boundary: &[P3], distance: f64, sweep: f64, settings: Settings) -> Option<Trowel> {
    let offset = crate::chalkline::offset_loop(plane, boundary, distance)?;
    trowel(plane, &offset, sweep, settings)
}

/// Select Border: the outside boundary of a face, ignoring the holes in it.
///
/// `loops` are the face's loops in any order; the one enclosing the most area is the border. A
/// loop of fewer than three points is not a boundary, so a face carrying one has no border to
/// select rather than an empty one the trowel would then refuse.
pub fn border(plane: Plane, loops: &[Vec<P3>]) -> Option<Vec<P3>> {
    loops
        .iter()
        .filter(|path| path.len() >= 3)
        .max_by(|a, b| loop_area(&plane, a).abs().total_cmp(&loop_area(&plane, b).abs()))
        .cloned()
}

/// Select Hole: the boundary of a hole in the face, the one with the `index`-th largest area when
/// the face has several. The smallest loop is the first hole, since the border is the largest.
pub fn hole(plane: Plane, loops: &[Vec<P3>], index: usize) -> Option<Vec<P3>> {
    if loops.len() < 2 {
        return None;
    }
    let mut areas: Vec<(f64, &Vec<P3>)> =
        loops.iter().filter(|l| l.len() >= 3).map(|l| (loop_area(&plane, l).abs(), l)).collect();
    if areas.len() < 2 {
        return None;
    }
    areas.sort_by(|a, b| a.0.total_cmp(&b.0));
    // The largest loop is the border, so the holes are everything before it.
    areas.pop();
    areas.get(index).map(|(_, loop_)| (*loop_).clone())
}

/// A boundary and its holes as 2D segments on the face's own frame: what a kernel's
/// extrude takes. `outer` runs the way the face's border runs, each hole the other way, which is
/// the winding a region needs to be read as a face with holes rather than as overlapping loops.
#[derive(Clone, Debug, PartialEq)]
pub struct Region2D {
    pub outer: Vec<crate::Seg2>,
    pub holes: Vec<Vec<crate::Seg2>>,
}

/// Project a boundary and its holes onto `plane`'s frame, closing each loop.
pub fn region(plane: Plane, outer: &[P3], holes: &[Vec<P3>]) -> Option<Region2D> {
    let frame = crate::Frame::on_plane(plane);
    let closed = |points: &[P3], clockwise: bool| -> Option<Vec<crate::Seg2>> {
        if points.len() < 3 {
            return None;
        }
        let mut flat: Vec<crate::P2> = points.iter().map(|&p| frame.to_2d(p)).collect();
        if clockwise {
            flat.reverse();
        }
        let mut segs = Vec::with_capacity(flat.len());
        for i in 0..flat.len() {
            segs.push((flat[i], flat[(i + 1) % flat.len()]));
        }
        Some(segs)
    };
    Some(Region2D {
        outer: closed(outer, false)?,
        holes: holes.iter().map(|h| closed(h, true)).collect::<Option<Vec<_>>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<P3> {
        vec![[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0], [0.0, 100.0, 0.0]]
    }

    fn face() -> Plane {
        Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
    }

    #[test]
    fn a_pull_joins_and_a_push_cuts() {
        let out = trowel(face(), &square(), 50.0, Settings::default()).unwrap();
        assert_eq!(out.action, Action::Union);
        assert_eq!(out.solid.top[0], [0.0, 0.0, 50.0]);

        let inwards = trowel(face(), &square(), -50.0, Settings::default()).unwrap();
        assert_eq!(inwards.action, Action::Cut);
        assert_eq!(inwards.solid.top[0], [0.0, 0.0, -50.0]);
    }

    #[test]
    fn enable_offset_sweeps_the_offset_boundary() {
        let plane = Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let square = square();
        // Negative offset grows the boundary outward, so the opening the push cuts is the bigger
        // one, not the one the user first drew on.
        let grown = offset_trowel(plane, &square, -2.0, -30.0, Settings::default()).unwrap();
        assert_eq!(grown.action, Action::Cut);
        let xs: Vec<f64> = grown.solid.bottom.iter().map(|p| p[0]).collect();
        assert!((xs.iter().cloned().fold(f64::INFINITY, f64::min) + 2.0).abs() < 1e-9, "{xs:?}");
        assert!((xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - 102.0).abs() < 1e-9, "{xs:?}");
        assert_eq!(grown.solid.height().abs(), 30.0);
        // A positive offset shrinks it, and the toggles still decide what the sweep does.
        let shrunk = offset_trowel(plane, &square, 2.0, 30.0, Settings { reverse: true, ..Settings::default() }).unwrap();
        assert_eq!(shrunk.action, Action::Cut);
        // An offset past the square's own size collapses it, and the tool refuses.
        assert_eq!(offset_trowel(plane, &square, 60.0, -30.0, Settings::default()), None);
    }

    #[test]
    fn a_hole_boundary_inverts_push_and_pull() {
        let hole = Settings { hole: true, ..Settings::default() };
        // Pushing into a hole joins the material; pulling away from it cuts.
        assert_eq!(trowel(face(), &square(), -50.0, hole).unwrap().action, Action::Union);
        assert_eq!(trowel(face(), &square(), 50.0, hole).unwrap().action, Action::Cut);
        // TAB still reverses on top of that.
        let hole_reversed = Settings { reverse: true, ..hole };
        assert_eq!(trowel(face(), &square(), -50.0, hole_reversed).unwrap().action, Action::Cut);
    }

    #[test]
    fn tab_reverses_which_direction_cuts() {
        let settings = Settings { reverse: true, ..Settings::default() };
        assert_eq!(trowel(face(), &square(), -50.0, settings).unwrap().action, Action::Union);
        assert_eq!(trowel(face(), &square(), 50.0, settings).unwrap().action, Action::Cut);
    }

    #[test]
    fn create_thickness_cuts_and_leaves_the_volume_in_the_hole() {
        let settings = Settings { create_thickness: true, create_new_object: true, ..Settings::default() };
        let out = trowel(face(), &square(), -30.0, settings).unwrap();
        assert_eq!(out.action, Action::CutAndInsert);
        assert_eq!(out.solid.height(), -30.0);
    }

    #[test]
    fn create_new_object_leaves_the_face_alone() {
        let settings = Settings { create_new_object: true, ..Settings::default() };
        let out = trowel(face(), &square(), -30.0, settings).unwrap();
        assert_eq!(out.action, Action::Separate);
    }

    #[test]
    fn a_zero_distance_makes_nothing() {
        assert!(trowel(face(), &square(), 0.0, Settings::default()).is_none());
        assert!(trowel(face(), &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], 10.0, Settings::default()).is_none());
    }

    #[test]
    fn the_solid_has_a_face_per_edge_plus_the_two_caps() {
        let out = trowel(face(), &square(), 25.0, Settings::default()).unwrap();
        let faces = out.solid.faces();
        assert_eq!(faces.len(), 6);
        assert_eq!(faces[0], square());
        // The top cap runs the other way round, so the volume's normals face out.
        assert_eq!(faces[1][0], [0.0, 100.0, 25.0]);
        assert_eq!(faces[2], vec![[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 0.0, 25.0], [0.0, 0.0, 25.0]]);
    }

    #[test]
    fn a_region_projects_onto_the_face_frame_and_closes() {
        let small = vec![[40.0, 40.0, 0.0], [60.0, 40.0, 0.0], [60.0, 60.0, 0.0], [40.0, 60.0, 0.0]];
        let flat = region(face(), &square(), &[small.clone()]).unwrap();
        assert_eq!(flat.outer.len(), 4);
        assert_eq!(flat.holes.len(), 1);
        // Each loop closes: the last segment ends where the first begins.
        assert_eq!(flat.outer[3].1, flat.outer[0].0);
        assert_eq!(flat.holes[0][3].1, flat.holes[0][0].0);
        // The hole winds the other way, so the region reads it as a hole.
        let frame = crate::Frame::on_plane(face());
        assert_eq!(flat.outer[0].0, frame.to_2d([0.0, 0.0, 0.0]));
        assert_eq!(flat.holes[0][0].0, frame.to_2d([40.0, 60.0, 0.0]));
        assert!(region(face(), &[[0.0, 0.0, 0.0]], &[]).is_none());
    }

    #[test]
    fn select_border_ignores_the_holes_and_select_hole_finds_them() {
        let border_loop = square();
        let small = vec![[40.0, 40.0, 0.0], [60.0, 40.0, 0.0], [60.0, 60.0, 0.0], [40.0, 60.0, 0.0]];
        let loops = vec![small.clone(), border_loop.clone()];
        assert_eq!(border(face(), &loops).unwrap(), border_loop);
        assert_eq!(hole(face(), &loops, 0).unwrap(), small);
        assert!(hole(face(), &loops, 1).is_none());
        assert!(hole(face(), &[border_loop], 0).is_none());
    }
}
