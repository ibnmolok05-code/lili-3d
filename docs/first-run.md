# First build, and what to look at

This is the first build of Lili3D anyone will run. Nothing in the desktop app has been compiled or
observed before yours, so the most useful thing you can send back is simply what happens.

## Build

Double-click `build.cmd`. It needs Rust (https://rustup.rs) and Node (https://nodejs.org); it stops
with one line saying which one is missing.

1. finds cargo,
2. finds the project,
3. checks the assets and the vendored crates (both need Node),
4. builds `cargo build --release -p sketcraft`,
5. prints the SHA256 of `target\release\sketcraft.exe`.

If step 4 runs out of memory, the script retries once with a lighter profile and says so. The full
build log is at `%TEMP%\lili3d-build.log`; send that if anything fails.

The app is unsigned, so Windows SmartScreen will warn the first time. That is expected.

## Four things to look at, in this order

1. **Does it open?** A window, the viewport, and a grid. This is the first real signal that the GUI
   compiles and runs, and it is worth reporting even if nothing else works.
2. **The core loop.** Draw a rectangle, pull it up into a solid, then push a face back in. Then try
   the trowel: double-click a face to draw inside it, and push through.
3. **The Studio commands.** Offset a boundary (and once with a corner repeated, if you have
   imported geometry), stretch a selection, cut a section, and make a 2D drawing from a view.
4. **The IFC handover.** Export IFC and open that file in Lili BIM. This is the integration that
   matters most: Lili3D writes it, Lili BIM reads it.

## What is expected to look unfinished

- The app runs **read-only licensed**. LiliKeys has not minted Lili3D's keypair yet, so the build
  carries no public key and says so if you try to activate; nothing is wrong with your key.
- The release builds without the bundled render library, so it uses the system renderer.
- There is no CI. The workflows in `.github/` are written and have never run.

## What to send back

The build log, whether the window opened, and the first thing that looked wrong. That turns the open
list in [defects.md](defects.md) into a real one.
