//! Lili3D's name for the shared kernel's geometry foundation.
//!
//! The code that used to live here (vectors, planes, axis-aligned boxes, triangle meshes and their
//! measures, the B-rep records, NURBS and T-splines) is the kernel's: it was copied into `lili-geom`
//! as `lili-geom-core`, and this crate is now the workspace's name for it. Every `sketcraft_geom::`
//! path resolves to the kernel's item, so the workspace compiles one copy of the maths, the one the
//! other apps in the family compile too.
//!
//! No geometry is computed in this repository any more: see `docs/kernel-cutover.md` for what moved,
//! what stayed, and the test that shows the app's number and the kernel's number together.

pub use lili_geom_core::*;
