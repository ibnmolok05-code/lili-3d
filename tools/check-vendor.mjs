#!/usr/bin/env node
// Check every vendored crate against the digest its own VENDORED.toml records.
//
//   node tools/check-vendor.mjs            # every directory under vendor/ with a VENDORED.toml
//   node tools/check-vendor.mjs <dir>...   # just these
//
// A vendored crate is a copy of a release, and its VENDORED.toml says which bytes that release was.
// The copy stops matching for two reasons worth telling apart: someone edited a file, or a build ran
// inside vendor/ (Cargo.lock is part of the digest, so cargo rewrites it). Both mean the copy is no
// longer the release, and both are silent without this check.
import { digestOf, recipe } from './tree.mjs';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const root = process.cwd();
const args = process.argv.slice(2);
const dirs = args.length ? args : (() => {
  const vendor = join(root, 'vendor');
  if (!existsSync(vendor)) return [];
  return readdirSync(vendor)
    .map((n) => join(vendor, n))
    .filter((d) => statSync(d).isDirectory() && existsSync(join(d, 'VENDORED.toml')));
})();

if (!dirs.length) {
  console.log('nothing to check: no VENDORED.toml under vendor/');
  process.exit(0);
}

const read = (file) => {
  const out = {};
  for (const line of readFileSync(file, 'utf8').split('\n')) {
    const m = line.match(/^(\w+)\s*=\s*"(.*)"\s*$/);
    if (m) out[m[1]] = m[2];
  }
  return out;
};

let failed = 0;
for (const dir of dirs) {
  const manifest = join(dir, 'VENDORED.toml');
  if (!existsSync(manifest)) {
    console.error(`no VENDORED.toml in ${dir}`);
    failed += 1;
    continue;
  }
  const m = read(manifest);
  const expected = (m.tree_sha256 || m.vendored || '').toLowerCase();
  const { digest, files } = digestOf(dir);
  if (digest === expected) {
    console.log(`ok    ${m.name || dir} ${m.version || ''}  ${files} files  ${digest.slice(0, 16)}…`);
    continue;
  }
  failed += 1;
  console.error(`FAIL  ${m.name || dir} ${m.version || ''}`);
  console.error(`      manifest ${expected || '(none recorded)'}`);
  console.error(`      files    ${digest}  (${files} files)`);
  console.error('      a build inside vendor/ rewrites Cargo.lock, which is part of the digest;');
  console.error('      otherwise a file was edited, added or removed. Re-vendor rather than patch.');
}
if (failed) {
  console.error('');
  console.error(`${failed} vendored crate(s) no longer match their manifest.`);
  console.error(recipe());
  process.exit(1);
}
console.log(`${dirs.length} vendored crate(s) match their manifests.`);
