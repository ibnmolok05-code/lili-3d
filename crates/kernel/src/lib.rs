//! Lili3D's name for the shared kernel.
//!
//! The B-rep boundary that used to live here (bodies, extrude/revolve/loft/sweep, booleans, fillets
//! and chamfers, shell and offset, tessellation, measures, validity, STEP and IGES) is the kernel's:
//! it was copied into `lili-geom` and this crate is now the workspace's name for it. Every
//! `sketcraft_kernel::` path resolves to the kernel's item, so a solid Lili3D builds is a kernel
//! solid, measured and exported by kernel code.
//!
//! The kernel's own tests (`tests/` and the lib's `*_tests.rs`) run in the kernel's CI, at the same
//! revision this workspace pins. See `docs/kernel-cutover.md`.

pub use lili_geom::*;
