# The cutover to the shared kernel

Lili3D's solid geometry now comes from the kernel (`lili-geom`), not from a copy of it inside this
repository. This page is the inventory the cutover was made from: what moved, what is still
computed here and why, and what the kernel does not have yet.

## What moved: five crates became re-exports

The kernel repository was seeded by copying five of this repository's crates (`lili-geom`
`docs/inventory.md` records the same move from the kernel's side). Until this branch, both copies
compiled: the app's copy was the one that ran, and the kernel's copy was checked by one smoke test.

| here | the kernel's crate | lines deleted here | files |
|---|---|---|---|
| `crates/geom` | `lili-geom-core` | 36,712 | 77 |
| `crates/kernel` | `lili-geom` | 74,308 | 165 |
| `crates/step` | `lili-geom-step` | 8,967 | 16 |
| `crates/smlib` | `lili-geom-smlib` | 24,771 | 55 |
| `crates/profile` | `lili-geom-profile` | 757 | 4 |
| **total** | | **145,515** | **317** |

Three of them keep their name and their public API, and their `src/lib.rs` is now
`pub use lili_geom…::*;`. That is deliberate: every `sketcraft_geom::`, `sketcraft_kernel::` and
`sketcraft_profile::` path in the crates that use them resolves to the kernel's item with no edit at
the call sites, so the diff that removed 145k lines changed no behaviour. The `enabled` feature of
`sketcraft-profile` is forwarded to the kernel's crate, which is what the engine's `profile` feature
turns on.

`crates/step` and `crates/smlib` were not even given a re-export. Nothing outside the kernel used
their names once `sketcraft-kernel` carried the kernel's crate, so they are gone and the kernel's
STEP and sketcore wrappers are reached through `sketcraft_kernel`. The workspace dependency on
`spade` (the kernel's constrained triangulation) went with them: the kernel declares it itself.

The kernel's own tests came with the code (`tests/chamfer_curved_holder.rs`, `hidden_lines`,
`revolve_on_axis`, `shell_barrel`, `boolean_props`, and the lib's `*_tests.rs`), plus the kernel's
extra ones (`milestone`, `boolean_robustness`, `profile_bridge`, `ssi_investigation`, `bim_scale`).
Nothing was dropped: the kernel repository carries every test file this repository had, at the
revision pinned here.

## What the app's numbers are now

`crates/kernel-pin/tests/cutover.rs` holds the proof in two forms:

- **The type is the kernel's.** `std::any::type_name::<sketcraft_kernel::Body>()` is the kernel's
  `Body`, and the same for `sketcraft_geom::Mesh`, so a solid the app builds is a kernel solid.
- **The number is the kernel's.** A 100 × 60 mm rectangle extruded 25 mm is measured through the
  app's crate name and through `lili_geom` directly, printed side by side, and checked against the
  analytic 150,000 mm³.
- **The pin in the code is the pin in the lock.** `KERNEL_REV` (which had drifted to a revision no
  pin named) is read out of `Cargo.lock` and asserted.

## What is still computed here, and why

The five crates above were the whole of the app's *solid* geometry. What is left in the tree is
either not model geometry or geometry the kernel cannot do yet.

### Not model geometry (belongs in the app)

| where | what it computes | why it stays |
|---|---|---|
| `crates/render`, `crates/gpu` | display meshes, ray tracing, camera, hatching | presentation of kernel meshes; the model is the B-rep |
| `crates/ui-egui` | projection, picking, gizmos, dimension placement | screen-space work on kernel results |
| `crates/engine/src/snap.rs`, `panels/` | snapping and inference, panel rectangles | input, not the model |
| `crates/io` (`dxf.rs` 646, `svg.rs` 783, `threemf.rs` 1,894, `gltf_in.rs` 890) | format readers and writers, welding | exchange formats; the solids they produce are kernel solids |
| `crates/doc/sheet.rs`, `eval.rs` | feature evaluation, plane placement | calls the kernel for every solid; the arithmetic left is bookkeeping |

### Kernel gaps (reported, not worked around)

1. **Splines as a profile curve.** The kernel's `Curve2` is `Line`, `Arc`, `EllipseArc` and `Cubic`
   only. `crates/sketch` has a `Spline` curve kind (`model.rs:109`, fit points or a clamped
   B-spline), so `crates/sketch/src/profiles.rs` (2,359 lines, the region builder every extrude in
   the app feeds) cannot hand its loops to `lili_geom::regions_from_loops` until `Curve2` takes a
   spline or a NURBS piece. The kernel's own `docs/capabilities.md` lists this ("NURBS مباشرة:
   مفيش"). Until then the profile builder stays here, and it is the largest piece of model geometry
   still outside the kernel.
2. **Sheet metal unfolding.** `crates/doc/sheet.rs` (10,278 lines) bends and flattens sheet parts
   with its own arithmetic; the kernel has no unfold. The kernel's capabilities page lists sheet
   metal as missing and large.
3. **An editable edge/face model.** `crates/mesh` (2,226 lines: vertices, edges, faces with holes,
   push/pull, face gluing) has no kernel equivalent: the kernel's `Mesh` is a triangle soup built
   from a B-rep for display. Note that `crates/mesh` currently has **no dependents in the
   workspace**; it is the seed of the proposed edge/face rewrite (`docs/edge-face-rewrite-plan.md`,
   status: proposed), not a path the app runs today.
4. **A 2D constraint solver.** `crates/sketch/src/solver.rs` (3,561 lines) plus the offsets and
   loci around it. The family architecture assigns constraints to LiliCad, and the kernel has none.
5. **Import formats.** The kernel reads and writes STEP and IGES. DXF, SVG, 3MF, glTF, STL and
   SketchUp are read here; DWG and ACIS are listed as kernel gaps.

## How it is checked

```sh
cargo test -p sketcraft-mesh          # the edge/face model, unchanged by the cutover
cargo test -p sketcraft-sketch        # the sketcher, on the kernel's geometry crate
cargo test -p sketcraft-kernel-pin    # the pin, the type identity and the side-by-side number
```

Run on a 2 GB, one-core box, `cargo check -p sketcraft-geom -p sketcraft-mesh` passes, and
`cargo test -p sketcraft-mesh` passes 29 tests (1 ignored). Checking the kernel itself means checking
`solidcore`, which takes minutes on one core; the CI workflow (`.github/workflows/kernel-pin.yml`)
runs the kernel-pin tests on every pull request.

`crates/kernel-pin` is now the app's kernel module, as `docs/kernel-link.md` said it would become:
it holds the pin, the cutover tests, and no product code.
