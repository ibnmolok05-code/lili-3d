# Defects

What is wrong or unproven in Lili3D right now, split by how it was found. Read the second section
before trusting a build: the desktop app has never been compiled by anyone, so nothing about its
runtime behaviour has been observed.

## Found and fixed

Each of these was found by a test or by reading output, not by a user report.

| What | How it showed | Fix |
| --- | --- | --- |
| The offset tool refused any boundary carrying a repeated corner, so offset and the trowel's Enable Offset did nothing on imported geometry, with no message | a degenerate-input test | repeated points are dropped before offsetting (`3f4510d0`) |
| A boundary carrying one NaN or infinity came back from the offset as a valid three-point loop: silently the wrong shape | a degenerate-input test | `offset_loop`, `trowel`, `section::cut` and `make2d::project` refuse non-finite input (`4eb824a5`) |
| A stretch with a NaN delta wrote NaN into every vertex it moved, corrupting part of the model silently | a degenerate-input test | `stretch` refuses a non-finite delta and moves nothing (`b2781dd7`) |
| Select Border returned an empty boundary, and Select Hole could hand back the border as a hole, on faces whose loop data carries a stray point | a degenerate-input test | loops of fewer than three points are not boundaries (`734ddd14`) |
| The generated IFC glued the last entity and `ENDSEC;` onto one line; readers that split the DATA section on newlines can fail on it | reading a generated file | section markers on their own lines, and the crate checks its own line format (`82c30eab`) |
| `build.cmd` jumped to a label that did not exist when the asset check failed, so cmd's own error appeared instead of the message written for it | reading the script | the label exists (`203179b2`) |
| `build.cmd` skipped the asset and vendor checks when Node was missing, so the build went on and everyone believed they had run | reading the script | missing Node stops the build with one line saying why (`6f2de40b`) |
| A cargo build inside `vendor/lili-interop` rewrote its `Cargo.lock`, which is part of the vendored digest, so the copy silently stopped being the release | the vendoring check | lock restored, and `tools/check-vendor.mjs` runs in `build.cmd` step 3 (`aa15906e`, `203179b2`) |

## Open

- **The desktop app has never been compiled.** `cadmpeg-ir` and `solidcore` cannot build outside a
  Windows toolchain, so the GUI, the engine and the kernel are unverified. Everything checked here
  is a standalone crate: `sketcraft-studio`, `sketcraft-ifc`, `sketcraft-lili`. How to build it and
  what to look at first: [first-run.md](first-run.md).
- **No runtime defect list exists yet.** One needs a machine where the app builds and runs. The
  first build on Hassan's machine is what produces it.
- **`PUBKEY_B64URL` is empty**, so no key can be verified and the app runs read-only licensed. This
  fails closed rather than open, and the activation path now says exactly that instead of reporting
  a bad signature: a build with no public key cannot tell a good key from a bad one, and blaming the
  user's key would be a lie that looks like a verdict. Closed by LiliKeys minting Lili3D's keypair.
- **The GitHub Actions workflows are written but have never run** (Actions is disabled on the
  account), so no CI claim is made anywhere.
- **The kernel command layer is parked** on branch `studio-kernel-commands`, written and never
  compiled, off main until the kernel branch has built once.

## How the degenerate cases are tested

`crates/studio/src/robustness.rs` feeds the geometry cores what a real model produces and a
hand-written test never does: zero-length edges, repeated corners, a triangle naming a vertex it
does not have, a plane that only grazes the geometry, a parent chain that loops, a face with no
area, geometry a tenth of a millimetre wide, a square a kilometre from the origin, and NaN in a
coordinate. Nothing there may panic, and nothing may put a non-finite number into the model.
