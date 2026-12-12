# The link to the shared kernel (lili-geom)

Lili3D is one of the Lili apps that sweep profiles into solids, and every one of them uses the same
kernel. This repository takes it through one pinned revision, and since the cutover it *is* the
app's geometry: the five crates that used to hold a copy of the kernel are re-exports of it now
(see [kernel-cutover.md](kernel-cutover.md)).

## The pinned revision

`Cargo.toml`, `[workspace.dependencies]`:

```toml
lili-geom = { git = "https://github.com/ibnmolok05-code/lili-geom", tag = "v0.2.0" }
```

Pinned to a revision, never a branch, so the kernel cannot move under a build. LiliCad, LiliBIM and
LiliBuilding pin the same one.

`crates/kernel-pin` holds no product code: it carries the pin and the tests that hold the cutover
down. `tests/kernel_pin.rs` builds a 100 x 60 mm rectangle through the kernel, extrudes it 25 mm and
asserts the 150,000 mm3 the analytic volume says. `tests/cutover.rs` checks that the app's crate
names are the kernel's (the same types, the same functions), prints the app's volume and the
kernel's side by side, and fails if `KERNEL_REV` and `Cargo.lock` disagree about the pinned commit.

## Switching to a vendored copy or a submodule

One line. In `Cargo.toml`, `[workspace.dependencies]`, replace the `git = ...` entry above with:

```toml
lili-geom = { path = "vendor/lili-geom/crates/lili-geom" }
```

`vendor/lili-geom` is either a copy (a vendored kernel) or a git submodule; the line is the same
either way, and no crate changes, because each takes the kernel through `[workspace.dependencies]`.
Do the switch if the kernel goes private: a public repository cannot fetch a private one without a
token, and a token in a public repository is a leak.

## Running the test

```sh
cargo test -p sketcraft-kernel-pin
```

`.github/workflows/kernel-pin.yml` runs it on every push and pull request. The release build in
`build.yml` only runs on a tag, which is late to find a kernel break.
