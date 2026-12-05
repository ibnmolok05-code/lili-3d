# Assets: fetch, verify, bundle

The apps include their assets with `include_bytes!`, so every asset file must be on disk before
`cargo build`. This keeps the repository's binary assets out of any archive we hand over, and puts
them back with a checked download.

## In a repo that uses it

```
node tools/assets.mjs            # restore what is missing from the bundle, then verify every file
node tools/assets.mjs --check    # verify only; non-zero exit if a file is missing or wrong
```

`tools/assets.json` holds the manifest: the bundle's url and sha256, the directories it covers, and
one entry per file with its size and sha256. `--emit` rewrites the file list from the tree, so after
changing assets run it and commit the manifest with them.

## Making a bundle

```
node tools/assets.mjs --bundle ../lili-3d-assets.tar.gz
```

It prints the bundle's sha256; put that and the download url in `tools/assets.json`. The bundle holds
paths relative to the repo root, so it extracts straight in.

## What the manifest covers, and what it costs to be without the rest

The manifest lists only what the build needs at compile time, because everything else is either
cosmetic or test-only. For Lili3D that is 19 files, 6.3 MB: `assets/fonts` (5.4 MB, the interface
fonts, `include_bytes!`), `assets/samples` (0.4 MB, gallery images the UI includes) and
`assets/shaders` (0.05 MB, `include_str!`). The bundle of exactly those is 4.2 MB.

Left out on purpose, with what it costs:

- `assets/render` (14 MB, and 23.8 MB of PNG previews across the whole tree): the starter material
  texture maps and the HDR environment pack. The shipped app does not include them - the
  `bundled-render-library` feature is on only in `crates/ui-egui` and `crates/gpu` dev-dependencies -
  so the app builds and runs without them, and the render library reports those presets as not
  included in this build. **Running the tests does need them**: a second bundle over `assets/render`
  is 14 MB, and without it the render-library tests cannot compile.
- `assets/locales` (13.1 MB): the UI translations, loaded at runtime. Without them the interface is
  English only.
- `assets/icons`, `assets/screenshots` and the rest of `assets/render`'s previews: icon exports and
  documentation images. Neither compile-time nor runtime; the app falls back to its built-in icon.

A normal `git clone` has all of it. Only a hand-built delivery archive is thin.

## Lifting it into another app

Copy `tools/assets.mjs`, add a `tools/assets.json` with `{"include": ["assets"]}`, run `--emit`, and
call `node tools/assets.mjs` from the build script before `cargo build`. Nothing in the script knows
about this repository: no globs, no dependencies, plain Node.
