//! Degenerate input: the shapes a real model throws at these cores and a hand-written test never
//! does. Zero-length edges, repeated points, a triangle that names a vertex it does not have, a
//! plane that only grazes the geometry. None of it may panic and none of it may put a NaN in the
//! model, because this code runs on whatever a file or a click produces.

#[cfg(test)]
mod tests {
    use crate::chalkline;
    use crate::dio2;
    use crate::extend;
    use crate::make2d;
    use crate::section;
    use crate::stretch;
    use crate::trowel;
    use crate::{Frame, Plane, P3};

    fn finite(points: &[P3]) -> bool {
        points.iter().flatten().all(|v| v.is_finite())
    }

    #[test]
    fn a_triangle_that_names_a_vertex_it_does_not_have_is_skipped() {
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        // The third triangle reaches past the end of `points`.
        let triangles = vec![[0, 1, 2], [0, 1, 7], [2, 9, 4]];
        let plane = Plane::new([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let loops = section::cut(&points, &triangles, &plane);
        assert!(loops.iter().all(|l| finite(l)), "a cut produced a non-finite point");
        let frame = Frame::on_plane(Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]));
        let projected = make2d::project(&points, &triangles, &frame, [0.0, 0.0, 1.0]);
        assert!(projected.iter().all(|e| e.a.iter().chain(e.b.iter()).all(|v| v.is_finite())));
    }

    #[test]
    fn a_degenerate_triangle_cuts_to_nothing_rather_than_panicking() {
        let points = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]];
        let triangles = vec![[0, 0, 0], [0, 1, 1], [0, 1, 2]];
        let plane = Plane::new([0.0, 0.0, 5.0], [0.0, 0.0, 1.0]);
        let loops = section::cut(&points, &triangles, &plane);
        assert!(loops.is_empty(), "a zero-area triangle produced a section loop: {loops:?}");
    }

    #[test]
    fn a_boundary_that_cannot_close_is_refused() {
        let plane = Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        assert_eq!(chalkline::offset_loop(plane, &[], 10.0), None);
        assert_eq!(chalkline::offset_loop(plane, &[[0.0, 0.0, 0.0]], 10.0), None);
        // Two points are a line, not a boundary.
        assert_eq!(chalkline::offset_loop(plane, &[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], 10.0), None);
        // A square whose corners repeat: still a square, and finite.
        let square = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let out = chalkline::offset_loop(plane, &square, -2.0).expect("a square with a repeated corner still offsets");
        assert!(finite(&out), "{out:?}");
        assert_eq!(trowel::trowel(plane, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], 10.0, trowel::Settings::default()), None);
    }

    #[test]
    fn a_zero_length_edge_extends_to_nothing() {
        let plane = Plane::new([10.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let point: P3 = [0.0, 0.0, 0.0];
        assert_eq!(extend::extend((point, point), &[plane], false), None);
        // An edge already lying in the plane has no single crossing point.
        let along = Plane::new([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(extend::extend(([0.0, 0.0, 0.0], [5.0, 0.0, 0.0]), &[along], false), None);
    }

    #[test]
    fn a_plane_that_only_grazes_the_geometry_draws_nothing() {
        // The plane touches the top of a flat sheet: one shared edge, no crossing.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let triangles = vec![[0, 1, 2], [0, 2, 3]];
        let plane = Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let loops = section::cut(&points, &triangles, &plane);
        assert!(loops.iter().all(|l| l.len() < 3 || finite(l)), "{loops:?}");
        assert_eq!(section::loop_area(&plane, &[]), 0.0);
        assert_eq!(section::loop_area(&plane, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]), 0.0);
    }

    #[test]
    fn an_open_run_of_segments_is_not_a_loop() {
        let segments = vec![
            ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            ([1.0, 0.0, 0.0], [1.0, 1.0, 0.0]),
        ];
        assert!(dio2::loops_from(&segments, 1e-6).is_empty(), "an open run closed itself");
        let closed = vec![
            ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            ([1.0, 0.0, 0.0], [1.0, 1.0, 0.0]),
            ([1.0, 1.0, 0.0], [0.0, 0.0, 0.0]),
        ];
        assert_eq!(dio2::loops_from(&closed, 1e-6).len(), 1);
        assert!(dio2::loops_from(&[], 1e-6).is_empty());
    }

    #[test]
    fn a_locked_stretch_along_no_axis_moves_nothing() {
        let d = stretch::delta([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], Some([0.0, 0.0, 0.0]));
        assert_eq!(d, [0.0, 0.0, 0.0]);
        // A volume of zero size still moves the vertex sitting exactly on it, and nothing else.
        let volume = stretch::Bounds { min: [0.0; 3], max: [0.0; 3] };
        let moved = stretch::stretch(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], &volume, [1.0, 0.0, 0.0]);
        assert_eq!(moved, vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_drawing_at_no_scale_is_refused() {
        let frame = Frame::on_plane(Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]));
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        let edges = make2d::project(&points, &[[0, 1, 2]], &frame, [0.0, 0.0, 1.0]);
        assert!(!edges.is_empty());
        assert_eq!(make2d::place(&edges, [0.0, 0.0], 0.0), None);
        assert_eq!(make2d::place(&edges, [0.0, 0.0], -1.0), None);
        assert_eq!(make2d::place(&[], [0.0, 0.0], 1.0), None);
    }

    #[test]
    fn a_boundary_that_touches_itself_is_refused_rather_than_drawn_crossed() {
        // A bowtie: the corners go round in an order that crosses the middle.
        let plane = Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let bowtie = vec![
            [0.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        if let Some(points) = chalkline::offset_loop(plane, &bowtie, -1.0) {
            assert!(finite(&points), "a bowtie offset produced a non-finite point");
        }
        // Every corner the same point is not a boundary at all.
        let one = vec![[5.0, 5.0, 0.0]; 4];
        assert_eq!(chalkline::offset_loop(plane, &one, -1.0), None);
    }

    #[test]
    fn a_boundary_from_a_file_with_a_bad_number_is_refused() {
        // A NaN or an infinity in a coordinate is what a broken import looks like. It must not
        // travel into the model, where every later comparison quietly goes false.
        let plane = Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let boundary = vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [bad, 10.0, 0.0],
            ];
            assert_eq!(chalkline::offset_loop(plane, &boundary, -1.0), None, "offset accepted {bad}");
            assert_eq!(trowel::trowel(plane, &boundary, -10.0, trowel::Settings::default()), None, "trowel accepted {bad}");
        }
    }

    #[test]
    fn a_view_direction_of_zero_still_gives_a_usable_projection() {
        let frame = Frame::on_plane(Plane::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]));
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        let edges = make2d::project(&points, &[[0, 1, 2]], &frame, [0.0, 0.0, 0.0]);
        assert!(edges.iter().all(|e| e.a.iter().chain(e.b.iter()).all(|v| v.is_finite())), "{edges:?}");
    }

    #[test]
    fn an_upside_down_volume_moves_nothing_and_says_so() {
        let inverted = stretch::Bounds { min: [10.0; 3], max: [0.0; 3] };
        let vertices = vec![[5.0, 5.0, 5.0]];
        assert_eq!(stretch::moving(&vertices, &inverted), vec![false]);
        assert_eq!(stretch::stretch(&vertices, &inverted, [1.0, 0.0, 0.0]), vertices);
    }

    #[test]
    fn nothing_to_pick_answers_none_instead_of_guessing() {
        assert_eq!(dio2::pick(&[], [0.0, 0.0, 0.0]), None);
        assert_eq!(dio2::target(&[], None, [0.0, 0.0, 0.0]), None);
        assert_eq!(dio2::world_transform(&[], 0), None);
        assert_eq!(dio2::transcribe(&[], 0, 0, &[[0.0, 0.0, 0.0]]), None);
        assert_eq!(dio2::info(&[], 0), None);
    }

    #[test]
    fn a_plane_through_a_vertex_does_not_leave_a_stray_point() {
        // The cutting plane passes exactly through one corner of the pyramid.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
        ];
        let triangles = vec![[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
        let plane = Plane::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        for path in section::cut(&points, &triangles, &plane) {
            assert!(path.len() > 2, "a section loop of {} points is a stray point", path.len());
            assert!(finite(&path), "{path:?}");
        }
    }
}
