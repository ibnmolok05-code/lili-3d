//! Lili3D's name for the shared kernel's profiler.
//!
//! The spans that used to live here are the kernel's (`lili-geom-profile`), so a profile taken in
//! Lili3D and one taken in another app in the family measure the same calls the same way. The
//! `enabled` feature is forwarded. See `docs/kernel-cutover.md`.

pub use lili_geom_profile::*;
