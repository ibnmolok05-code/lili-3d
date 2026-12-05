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

## Lifting it into another app

Copy `tools/assets.mjs`, add a `tools/assets.json` with `{"include": ["assets"]}`, run `--emit`, and
call `node tools/assets.mjs` from the build script before `cargo build`. Nothing in the script knows
about this repository: no globs, no dependencies, plain Node.
