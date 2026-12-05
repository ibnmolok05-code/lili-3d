//! Draw In Object: which object a drawing lands in, and carrying geometry between contexts.
//!
//! Curic DIO 2 lets a user draw on and cut into an object without opening it, choosing the object
//! from where the pointer is (or overriding that pick with CTRL + click), and transcribing geometry
//! from one context into another. This module is the model side of that: a flat list of nodes with
//! parent links and transforms, the pick that finds the deepest object under a point, and the
//! conversions a command needs to write geometry into the right object's own coordinates.
//!
//! Written from the tool's public description. Where that leaves a case open, the choice is ours
//! and says so.

use crate::stretch::Bounds;
use crate::{add, dot, norm, scale, sub, Plane, Seg3, P3};

/// A rigid transform: a rotation (rows of the basis) and a translation, applied as `R * p + t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub basis: [P3; 3],
    pub translation: P3,
}

impl Default for Transform {
    fn default() -> Self {
        Transform::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Transform =
        Transform { basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], translation: [0.0, 0.0, 0.0] };

    /// A pure translation, the common case for nested groups.
    pub fn translation(t: P3) -> Transform {
        Transform { translation: t, ..Transform::IDENTITY }
    }

    /// A rotation about `axis` (through the origin) by `radians`, then a translation.
    pub fn rotation(axis: P3, radians: f64, translation: P3) -> Transform {
        let (s, c) = radians.sin_cos();
        let k = norm(axis);
        let [x, y, z] = k;
        let one = 1.0 - c;
        Transform {
            basis: [
                [c + x * x * one, x * y * one - z * s, x * z * one + y * s],
                [y * x * one + z * s, c + y * y * one, y * z * one - x * s],
                [z * x * one - y * s, z * y * one + x * s, c + z * z * one],
            ],
            translation,
        }
    }

    /// `self` applied to a point: each row of the basis dotted with the point.
    pub fn point(&self, p: P3) -> P3 {
        let r = self.direction(p);
        add(r, self.translation)
    }

    /// `self` applied to a direction: no translation.
    pub fn direction(&self, v: P3) -> P3 {
        [dot(self.basis[0], v), dot(self.basis[1], v), dot(self.basis[2], v)]
    }

    /// The inverse, for a rigid transform (an orthonormal basis): transpose the rotation and undo
    /// the translation.
    pub fn inverse(&self) -> Transform {
        let b = &self.basis;
        let basis = [
            [b[0][0], b[1][0], b[2][0]],
            [b[0][1], b[1][1], b[2][1]],
            [b[0][2], b[1][2], b[2][2]],
        ];
        let t = self.translation;
        let translation = [
            -dot(basis[0], t),
            -dot(basis[1], t),
            -dot(basis[2], t),
        ];
        Transform { basis, translation }
    }

    /// `self` after `inner`: the transform of a child placed in a parent.
    pub fn then(&self, inner: &Transform) -> Transform {
        let b = &self.basis;
        let ib = &inner.basis;
        let mut basis = [[0.0; 3]; 3];
        for row in 0..3 {
            for col in 0..3 {
                basis[row][col] = b[row][0] * ib[0][col] + b[row][1] * ib[1][col] + b[row][2] * ib[2][col];
            }
        }
        Transform { basis, translation: self.point(inner.translation) }
    }
}

/// One object in the model: a group, a component instance, or raw geometry at the root.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: u32,
    pub parent: Option<u32>,
    /// The node's own transform, relative to its parent.
    pub transform: Transform,
    /// The node's box in its own coordinates.
    pub bounds: Bounds,
    /// Shown in the object-info overlay; the layer and material live on the engine side.
    pub name: String,
}

impl Node {
    /// A node with axis-aligned bounds and no rotation.
    pub fn new(id: u32, parent: Option<u32>, min: P3, max: P3) -> Node {
        Node {
            id,
            parent,
            transform: Transform::IDENTITY,
            bounds: Bounds { min, max },
            name: format!("Object#{id}"),
        }
    }

    /// The same node placed by `transform`.
    pub fn placed(mut self, transform: Transform) -> Node {
        self.transform = transform;
        self
    }

    pub fn named(mut self, name: &str) -> Node {
        self.name = name.to_owned();
        self
    }
}

fn find(nodes: &[Node], id: u32) -> Option<&Node> {
    nodes.iter().find(|node| node.id == id)
}

/// How many levels deep a node sits; the root is 0.
pub fn depth(nodes: &[Node], id: u32) -> usize {
    let mut levels = 0;
    let mut current = find(nodes, id).and_then(|node| node.parent);
    while let Some(parent) = current {
        levels += 1;
        current = find(nodes, parent).and_then(|node| node.parent);
        if levels > nodes.len() {
            break; // a broken parent chain must not spin
        }
    }
    levels
}

/// The node's transform in world coordinates: its own, placed inside every parent's.
pub fn world_transform(nodes: &[Node], id: u32) -> Option<Transform> {
    let node = find(nodes, id)?;
    let mut transform = node.transform;
    let mut parent = node.parent;
    let mut steps = 0;
    while let Some(parent_id) = parent {
        let parent_node = find(nodes, parent_id)?;
        transform = parent_node.transform.then(&transform);
        parent = parent_node.parent;
        steps += 1;
        if steps > nodes.len() {
            return None;
        }
    }
    Some(transform)
}

/// A world point in the node's own coordinates.
pub fn to_local(nodes: &[Node], id: u32, world: P3) -> Option<P3> {
    Some(world_transform(nodes, id)?.inverse().point(world))
}

/// A point in the node's own coordinates, in the world.
pub fn to_world(nodes: &[Node], id: u32, local: P3) -> Option<P3> {
    Some(world_transform(nodes, id)?.point(local))
}

/// The deepest object whose box contains `world`, which is how DIO picks the object to draw in
/// when the user starts drawing. The root is never a target: with the picker off, drawing lands
/// at the top level anyway, and the engine says so by passing no target.
pub fn pick(nodes: &[Node], world: P3) -> Option<u32> {
    let mut best: Option<(usize, u32)> = None;
    for node in nodes {
        let Some(local) = to_local(nodes, node.id, world) else { continue };
        if !node.bounds.contains(local) {
            continue;
        }
        let levels = depth(nodes, node.id);
        if best.is_none_or(|(deepest, _)| levels > deepest) {
            best = Some((levels, node.id));
        }
    }
    best.map(|(_, id)| id)
}

/// The object a drawing lands in: an explicit Get Object (CTRL + click) wins over the pick, and
/// `None` means the top level.
pub fn target(nodes: &[Node], chosen: Option<u32>, world: P3) -> Option<u32> {
    match chosen {
        Some(id) => Some(id),
        None => pick(nodes, world),
    }
}

/// Geometry drawn in `from` re-expressed in `to`'s coordinates, which is what Get Object does
/// during a command: start drawing on one object, finish inside another.
pub fn transcribe(nodes: &[Node], from: u32, to: u32, points: &[P3]) -> Option<Vec<P3>> {
    let there = world_transform(nodes, from)?;
    let back = world_transform(nodes, to)?.inverse();
    Some(points.iter().map(|&p| back.point(there.point(p))).collect())
}

/// What the object-info overlay shows: the name, how deep the object is, and how many levels of
/// hierarchy hang below the level it lives on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub name: String,
    pub depth: usize,
    pub levels: usize,
}

pub fn info(nodes: &[Node], id: u32) -> Option<Info> {
    let node = find(nodes, id)?;
    let deepest = nodes.iter().filter(|n| is_below(nodes, n.id, id)).map(|n| depth(nodes, n.id)).max();
    let levels = match deepest {
        Some(deepest) => deepest.saturating_sub(depth(nodes, id)) + 1,
        None => 1,
    };
    Some(Info { name: node.name.clone(), depth: depth(nodes, id), levels })
}

/// Is `id` inside `ancestor`?
pub fn is_below(nodes: &[Node], id: u32, ancestor: u32) -> bool {
    let mut current = find(nodes, id).and_then(|node| node.parent);
    let mut steps = 0;
    while let Some(parent) = current {
        if parent == ancestor {
            return true;
        }
        current = find(nodes, parent).and_then(|node| node.parent);
        steps += 1;
        if steps > nodes.len() {
            return false;
        }
    }
    false
}

/// A direction in the node's own coordinates, in the world: for drawing a normal or an axis.
pub fn direction_to_world(nodes: &[Node], id: u32, local: P3) -> Option<P3> {
    Some(world_transform(nodes, id)?.direction(local))
}

/// The same, the other way.
pub fn direction_to_local(nodes: &[Node], id: u32, world: P3) -> Option<P3> {
    Some(world_transform(nodes, id)?.inverse().direction(world))
}

/// The corner-to-corner diagonal of a box, used by the tools that take a box as input.
pub fn diagonal(bounds: &Bounds) -> P3 {
    sub(bounds.max, bounds.min)
}

/// A box's eight corners, in the order the picker and the bounding-box tool expect.
pub fn corners(bounds: &Bounds) -> [P3; 8] {
    let [x0, y0, z0] = bounds.min;
    let [x1, y1, z1] = bounds.max;
    [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ]
}

/// The six faces of a box, each wound outwards, with an offset on each of its sides
/// (`[x-, x+, y-, y+, z-, z+]`). This is the volume the Bounding Box tool subtracts with: it works
/// on objects that are not solids, because a box always is one.
pub fn box_faces(bounds: &Bounds, offsets: [f64; 6]) -> Vec<Vec<P3>> {
    let [x0, y0, z0] = bounds.min;
    let [x1, y1, z1] = bounds.max;
    let (x0, x1) = (x0 - offsets[0], x1 + offsets[1]);
    let (y0, y1) = (y0 - offsets[2], y1 + offsets[3]);
    let (z0, z1) = (z0 - offsets[4], z1 + offsets[5]);
    vec![
        vec![[x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]],
        vec![[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]],
        vec![[x0, y0, z0], [x0, y0, z1], [x1, y0, z1], [x1, y0, z0]],
        vec![[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]],
        vec![[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]],
        vec![[x0, y0, z1], [x0, y1, z1], [x1, y1, z1], [x1, y0, z1]],
    ]
}

/// Coplanar Intersection: the faces that lie in `plane` (within `tolerance`), so the caller can
/// treat them and the face being troweled as one surface. Faces that merely cross the plane are
/// not included.
pub fn coplanar_faces(plane: Plane, faces: &[Vec<P3>], tolerance: f64) -> Vec<usize> {
    faces
        .iter()
        .enumerate()
        .filter(|(_, face)| {
            face.len() >= 3 && face.iter().all(|&p| plane.signed_distance(p).abs() <= tolerance)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Slice Face: where `plane` cuts each face, one segment per face it crosses. Faces lying in the
/// plane contribute nothing, since they are already part of the surface.
pub fn slice(plane: Plane, faces: &[Vec<P3>]) -> Vec<Seg3> {
    let mut out = Vec::new();
    for face in faces {
        if face.len() < 3 {
            continue;
        }
        let mut crossings: Vec<P3> = Vec::new();
        for i in 0..face.len() {
            let a = face[i];
            let b = face[(i + 1) % face.len()];
            let da = plane.signed_distance(a);
            let db = plane.signed_distance(b);
            if da.abs() <= 1e-9 && db.abs() <= 1e-9 {
                // The whole edge lies in the plane: it is the slice of this face.
                crossings = vec![a, b];
                break;
            }
            if da.abs() <= 1e-9 {
                crossings.push(a);
                continue;
            }
            if db.abs() <= 1e-9 {
                continue; // counted when the loop reaches it as a start point
            }
            if (da < 0.0) != (db < 0.0) {
                let t = da / (da - db);
                crossings.push(add(a, scale(sub(b, a), t)));
            }
        }
        if crossings.len() == 2 && crossings[0] != crossings[1] {
            out.push((crossings[0], crossings[1]));
        }
    }
    out
}

fn near(a: P3, b: P3) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// Pick Zone, end to end: slice a plane through the model's faces and hand back the closed
/// boundaries that result, ready to push or pull with the trowel. This is the tool that turns a
/// plane through a whole assembly into one usable boundary.
pub fn pick_zone(plane: Plane, faces: &[Vec<P3>]) -> Vec<Vec<P3>> {
    loops_from(&slice(plane, faces), 1e-6)
}

/// Pick Zone: the closed loops a plane's slice segments make, which is what the tool hands to the
/// trowel once it has sliced a plane through the whole model. Segments that do not close a loop are
/// dropped: an open chain cannot be pushed or pulled.
pub fn loops_from(segments: &[Seg3], tolerance: f64) -> Vec<Vec<P3>> {
    let mut unused: Vec<Seg3> = segments.to_vec();
    let mut loops = Vec::new();
    while let Some((start, mut end)) = unused.pop() {
        let mut path = vec![start, end];
        loop {
            if near(start, end) <= tolerance {
                path.pop(); // the closing point repeats the first
                if path.len() >= 3 {
                    loops.push(path);
                }
                break;
            }
            let Some(index) = unused.iter().position(|(a, b)| {
                near(*a, end) <= tolerance || near(*b, end) <= tolerance
            }) else {
                break; // an open chain: nothing to push or pull
            };
            let (a, b) = unused.swap_remove(index);
            end = if near(a, end) <= tolerance { b } else { a };
            path.push(end);
        }
    }
    loops
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Vec<Node> {
        vec![
            Node::new(1, None, [-500.0, -500.0, -500.0], [500.0, 500.0, 500.0]).named("Wall"),
            Node::new(2, Some(1), [-100.0, -100.0, -100.0], [100.0, 100.0, 100.0])
                .placed(Transform::translation([200.0, 0.0, 0.0]))
                .named("Window"),
            Node::new(3, Some(2), [-10.0, -10.0, -10.0], [10.0, 10.0, 10.0]).named("Handle"),
        ]
    }

    #[test]
    fn the_pick_finds_the_deepest_object_under_the_point() {
        let nodes = model();
        // At the window's origin, which is also the handle's, so the handle wins: the deepest
        // object under the pointer is the one DIO draws in.
        assert_eq!(pick(&nodes, [200.0, 0.0, 0.0]), Some(3));
        // Inside the window but outside the handle.
        assert_eq!(pick(&nodes, [280.0, 0.0, 0.0]), Some(2));
        // Inside the wall but outside the window.
        assert_eq!(pick(&nodes, [-300.0, 0.0, 0.0]), Some(1));
        // Outside everything.
        assert_eq!(pick(&nodes, [900.0, 900.0, 900.0]), None);
    }

    #[test]
    fn a_handle_inside_a_window_inside_a_wall_is_three_levels_deep() {
        let mut nodes = model();
        nodes[2].transform = Transform::translation([5.0, 0.0, 0.0]);
        assert_eq!(depth(&nodes, 1), 0);
        assert_eq!(depth(&nodes, 2), 1);
        assert_eq!(depth(&nodes, 3), 2);
        assert_eq!(pick(&nodes, [205.0, 0.0, 0.0]), Some(3));
    }

    #[test]
    fn get_object_overrides_the_pick() {
        let nodes = model();
        assert_eq!(target(&nodes, None, [200.0, 0.0, 0.0]), Some(3));
        assert_eq!(target(&nodes, Some(1), [200.0, 0.0, 0.0]), Some(1));
        assert_eq!(target(&nodes, None, [900.0, 900.0, 900.0]), None);
    }

    #[test]
    fn geometry_drawn_on_one_object_lands_in_another() {
        let nodes = model();
        // A point at the window's own origin, drawn while the window is the reference.
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let moved = transcribe(&nodes, 2, 1, &points).unwrap();
        assert_eq!(moved[0], [200.0, 0.0, 0.0]);
        assert_eq!(moved[1], [210.0, 0.0, 0.0]);
        // And back again, which is the same pair of transforms the other way.
        let back = transcribe(&nodes, 1, 2, &moved).unwrap();
        assert_eq!(back, points);
    }

    #[test]
    fn a_rotation_round_trips_between_world_and_local() {
        let nodes = vec![Node::new(1, None, [-100.0; 3], [100.0; 3])
            .placed(Transform::rotation([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2, [50.0, 0.0, 0.0]))];
        let world = [50.0, 10.0, 0.0];
        let local = to_local(&nodes, 1, world).unwrap();
        assert!((local[0] - 10.0).abs() < 1e-9, "{local:?}");
        let back = to_world(&nodes, 1, local).unwrap();
        assert!((back[0] - world[0]).abs() < 1e-9 && (back[1] - world[1]).abs() < 1e-9, "{back:?}");
        // A direction ignores the translation.
        let up = direction_to_world(&nodes, 1, [0.0, 1.0, 0.0]).unwrap();
        assert!((up[0] + 1.0).abs() < 1e-9, "{up:?}");
    }

    #[test]
    fn the_object_info_counts_the_levels_below() {
        let nodes = model();
        let wall = info(&nodes, 1).unwrap();
        assert_eq!(wall.name, "Wall");
        assert_eq!(wall.depth, 0);
        assert_eq!(wall.levels, 3);
        assert_eq!(info(&nodes, 3).unwrap().levels, 1);
        assert!(is_below(&nodes, 3, 1));
        assert!(!is_below(&nodes, 1, 3));
    }

    #[test]
    fn a_box_volume_carries_its_offsets_on_every_side() {
        let bounds = Bounds { min: [0.0, 0.0, 0.0], max: [10.0, 10.0, 10.0] };
        let faces = box_faces(&bounds, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(faces.len(), 6);
        assert!(faces[0].iter().all(|p| p[0] == -1.0));
        assert!(faces[1].iter().all(|p| p[0] == 12.0));
        assert!(faces[2].iter().all(|p| p[1] == -3.0));
        assert!(faces[3].iter().all(|p| p[1] == 14.0));
        assert!(faces[4].iter().all(|p| p[2] == -5.0));
        assert!(faces[5].iter().all(|p| p[2] == 16.0));
    }

    #[test]
    fn coplanar_faces_are_the_ones_lying_in_the_plane() {
        let plane = Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let faces = vec![
            vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]],
            vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 0.0, 10.0], [0.0, 0.0, 10.0]],
        ];
        assert_eq!(coplanar_faces(plane, &faces, 1e-6), vec![0]);
    }

    #[test]
    fn a_slice_returns_one_segment_per_face_the_plane_crosses() {
        let plane = Plane::new([0.0, 0.0, 5.0], [0.0, 0.0, 1.0]);
        // A box's four walls, as quads running up through z = 5.
        let faces = vec![
            vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 0.0, 10.0], [0.0, 0.0, 10.0]],
            vec![[10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [10.0, 10.0, 10.0], [10.0, 0.0, 10.0]],
        ];
        let segs = slice(plane, &faces);
        assert_eq!(segs.len(), 2);
        for (a, b) in segs {
            assert!((a[2] - 5.0).abs() < 1e-9 && (b[2] - 5.0).abs() < 1e-9, "{a:?} {b:?}");
        }
    }

    #[test]
    fn pick_zone_turns_a_box_into_one_boundary() {
        // The six faces of a 10 mm box, sliced at z = 5: the walls cut into one square loop.
        let b = Bounds { min: [0.0, 0.0, 0.0], max: [10.0, 10.0, 10.0] };
        let faces = box_faces(&b, [0.0; 6]);
        let loops = pick_zone(Plane::new([0.0, 0.0, 5.0], [0.0, 0.0, 1.0]), &faces);
        assert_eq!(loops.len(), 1, "{loops:?}");
        assert_eq!(loops[0].len(), 4);
        assert!(loops[0].iter().all(|p| (p[2] - 5.0).abs() < 1e-9));
    }

    #[test]
    fn slice_segments_close_into_the_loops_a_trowel_can_use() {
        // A square cut into four separate segments, handed over in the order a slice finds them.
        let square = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]];
        let segs: Vec<Seg3> = (0..4).map(|i| (square[i], square[(i + 1) % 4])).collect();
        let loops = loops_from(&segs, 1e-6);
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0].len(), 4);

        // A chain that never closes is dropped rather than handed on as a broken boundary.
        let open = vec![([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]), ([1.0, 0.0, 0.0], [2.0, 0.0, 0.0])];
        assert!(loops_from(&open, 1e-6).is_empty());

        // Two separate loops stay separate.
        let far = [[100.0, 0.0, 0.0], [110.0, 0.0, 0.0], [110.0, 10.0, 0.0], [100.0, 10.0, 0.0]];
        let both: Vec<Seg3> = segs.iter().copied().chain((0..4).map(|i| (far[i], far[(i + 1) % 4]))).collect();
        assert_eq!(loops_from(&both, 1e-6).len(), 2);
    }

    #[test]
    fn the_box_corners_and_diagonal() {
        let bounds = Bounds { min: [0.0, 0.0, 0.0], max: [1.0, 2.0, 3.0] };
        assert_eq!(diagonal(&bounds), [1.0, 2.0, 3.0]);
        assert_eq!(corners(&bounds)[6], [1.0, 2.0, 3.0]);
        assert_eq!(corners(&bounds)[0], [0.0, 0.0, 0.0]);
    }
}
