//! The pinned shared kernel.
//!
//! This crate holds no code of its own. It exists so the workspace carries one pinned revision of
//! `lili-geom` (the root `Cargo.toml`, and `docs/kernel-link.md`) and so a test proves that revision
//! builds here and does the thing every app in the family needs: sweep a drawn profile into a solid
//! and measure it. When Lili3D starts using the kernel for real, its own kernel module replaces this
//! crate.

/// The kernel revision this workspace is pinned to: the commit `Cargo.lock` records for the
/// `v0.3.1` tag. `tests/cutover.rs` fails if this line and the lock disagree.
pub const KERNEL_REV: &str = "2264afd0b98ba1931803ac85969ac69e75ae5773";
