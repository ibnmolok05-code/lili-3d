//! The cutover: the app's crate names are the kernel's, and the numbers agree.
//!
//! Before the cutover this repository compiled its own copy of five geometry crates and the kernel
//! compiled another. Now `sketcraft_geom`, `sketcraft_kernel`, `sketcraft_step`, `sketcraft_smlib`
//! and `sketcraft_profile` are re-exports of `lili-geom`'s crates, and these tests hold that down:
//! the types are the kernel's types, the functions are the kernel's functions (the same address),
//! and a solid built through the app's name measures what the kernel measures, against the number
//! arithmetic gives.

use std::any::type_name;

use sketcore_record::{Plane, Region2, Vec2};

type ExtrudeFn = fn(&Plane, &[Region2], f64, f64) -> Result<Vec<lili_geom::Body>, lili_geom::KernelError>;
type MeasureFn = fn(&lili_geom::Body) -> Result<lili_geom::MassMeasure, lili_geom::KernelError>;

/// A 100 x 60 mm rectangle, as a region the kernel takes.
fn rectangle() -> Region2 {
    let loop_ = sketcraft_kernel::loop_from_polyline(&[
        Vec2::new(0.0, 0.0),
        Vec2::new(100.0, 0.0),
        Vec2::new(100.0, 60.0),
        Vec2::new(0.0, 60.0),
    ])
    .expect("a rectangle");
    sketcraft_kernel::region_from_loops(&[loop_]).expect("one region")
}

/// The volume of the rectangle extruded 25 mm, through whichever `extrude`/`measure` pair it is
/// given: the app's crate name or `lili_geom` itself.
fn extruded_volume(extrude_fn: ExtrudeFn, measure_fn: MeasureFn) -> f64 {
    let bodies = extrude_fn(&Plane::XY, &[rectangle()], 0.0, 25.0).expect("extruded");
    assert_eq!(bodies.len(), 1, "one region, one body");
    measure_fn(&bodies[0]).expect("measured").volume
}

#[test]
fn a_solid_built_through_the_apps_name_is_a_kernel_solid() {
    assert_eq!(type_name::<sketcraft_kernel::Body>(), type_name::<lili_geom::Body>());
    assert_eq!(type_name::<sketcraft_geom::Mesh>(), type_name::<lili_geom_core::Mesh>());
    assert!(
        type_name::<sketcraft_kernel::Body>().starts_with("lili_geom::"),
        "the app's Body is defined in the kernel, not here: {}",
        type_name::<sketcraft_kernel::Body>()
    );
    assert!(
        type_name::<sketcraft_geom::Mesh>().starts_with("lili_geom_core::"),
        "the app's Mesh is defined in the kernel, not here: {}",
        type_name::<sketcraft_geom::Mesh>()
    );
}

#[test]
fn the_apps_functions_are_the_kernels_functions() {
    // Not equal results: the same function, so no local implementation can drift from it.
    let app: ExtrudeFn = sketcraft_kernel::extrude;
    let kernel: ExtrudeFn = lili_geom::extrude;
    assert_eq!(app as usize, kernel as usize, "sketcraft_kernel::extrude is not lili_geom::extrude");
    let app: MeasureFn = sketcraft_kernel::measure_mass;
    let kernel: MeasureFn = lili_geom::measure_mass;
    assert_eq!(app as usize, kernel as usize, "sketcraft_kernel::measure_mass is not lili_geom::measure_mass");
}

#[test]
fn the_apps_number_and_the_kernels_number_side_by_side() {
    let app = extruded_volume(sketcraft_kernel::extrude, sketcraft_kernel::measure_mass);
    let kernel = extruded_volume(lili_geom::extrude, lili_geom::measure_mass);
    let analytic = 100.0 * 60.0 * 25.0;
    println!("rectangle 100 x 60 x 25 mm: app {app:.9} kernel {kernel:.9} analytic {analytic:.9}");
    assert_eq!(app, kernel, "the app's volume and the kernel's differ");
    assert!((app - analytic).abs() < 1e-6, "app {app}, analytic {analytic}");
}

#[test]
fn the_pin_recorded_in_the_code_is_the_pin_in_the_lock() {
    let lock = include_str!("../../../Cargo.lock");
    let mut rev = None;
    for block in lock.split("[[package]]") {
        if !block.contains("name = \"lili-geom\"") {
            continue;
        }
        for line in block.lines() {
            let Some(rest) = line.trim().strip_prefix("source = \"git+") else { continue };
            if let Some((_, after)) = rest.rsplit_once('#') {
                rev = Some(after.trim_end_matches('"').to_string());
            }
        }
    }
    let rev = rev.expect("lili-geom in Cargo.lock");
    assert_eq!(
        sketcraft_kernel_pin::KERNEL_REV, rev,
        "KERNEL_REV in crates/kernel-pin/src/lib.rs is not the revision Cargo.lock pins"
    );
}
