#!/usr/bin/env node
// Fetch, verify and bundle the binary assets an app needs before it can build.
//
// Why this exists: these apps include their assets with `include_bytes!`, so the files must be on
// disk before `cargo build`. A source checkout without them does not compile, and a tar of them is
// tens of megabytes. So the repository keeps a manifest of every asset file with its SHA-256 and a
// pointer at one bundle, and this script restores the bundle and checks every byte.
//
//   node tools/assets.mjs                 # restore what is missing, then verify everything
//   node tools/assets.mjs --check         # verify only; non-zero exit if anything is missing or wrong
//   node tools/assets.mjs --from <url|path>   # restore from this bundle instead of the manifest's
//   node tools/assets.mjs --bundle <path>     # make a bundle of the files that are present
//   node tools/assets.mjs --emit             # rewrite the manifest's file list from the tree
//
// No dependencies, no globs: plain Node, so it drops into any of the family's repos unchanged. The
// manifest is `tools/assets.json`:
//
//   {
//     "bundle": { "url": "https://…/assets.tar.gz", "sha256": "…" },
//     "include": ["assets/fonts", "assets/render"],
//     "files": [ { "path": "assets/fonts/x.ttf", "bytes": 123, "sha256": "…" } ]
//   }

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '..');
const manifestPath = join(here, 'assets.json');

const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');
const say = (line) => console.log(line);

function usage(problem) {
  console.error(`assets: ${problem}`);
  console.error('usage: node tools/assets.mjs [--check] [--from <url|path>] [--bundle <path>] [--emit]');
  process.exit(2);
}

const args = process.argv.slice(2);
let check = false;
let emit = false;
let from = '';
let bundleOut = '';
for (let i = 0; i < args.length; i += 1) {
  const arg = args[i];
  if (arg === '--check') check = true;
  else if (arg === '--emit') emit = true;
  else if (arg === '--from') from = args[++i] ?? usage('--from needs a value');
  else if (arg === '--bundle') bundleOut = args[++i] ?? usage('--bundle needs a value');
  else usage(`unknown option ${arg}`);
}

if (!existsSync(manifestPath)) usage(`no manifest at ${relative(repo, manifestPath)}`);
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));

/// Every file under the manifest's `include` directories, in one stable order.
function treeFiles() {
  const out = [];
  const walk = (dir) => {
    if (!existsSync(dir)) return;
    for (const name of readdirSync(dir).sort()) {
      const full = join(dir, name);
      if (statSync(full).isDirectory()) walk(full);
      else out.push(relative(repo, full).split(sep).join('/'));
    }
  };
  for (const entry of manifest.include ?? []) walk(join(repo, entry));
  return out;
}

/// The files the manifest lists, with the ones that are present and correct.
function survey() {
  const present = [];
  const missing = [];
  const wrong = [];
  for (const file of manifest.files ?? []) {
    const full = join(repo, file.path);
    if (!existsSync(full)) {
      missing.push(file);
      continue;
    }
    const size = statSync(full).size;
    const digest = sha256(full);
    if ((file.bytes && size !== file.bytes) || (file.sha256 && digest !== file.sha256)) wrong.push({ ...file, size, digest });
    else present.push(file);
  }
  return { present, missing, wrong };
}

if (emit) {
  const files = treeFiles().map((path) => {
    const full = join(repo, path);
    return { path, bytes: statSync(full).size, sha256: sha256(full) };
  });
  writeFileSync(manifestPath, `${JSON.stringify({ ...manifest, files }, null, 1)}\n`);
  const total = files.reduce((sum, file) => sum + file.bytes, 0);
  say(`assets: manifest lists ${files.length} files, ${(total / 1048576).toFixed(1)} MB`);
  process.exit(0);
}

if (bundleOut) {
  const files = treeFiles();
  if (files.length === 0) usage('nothing to bundle: no files under the manifest includes');
  const listing = join(mkdtempSync(join(tmpdir(), 'assets-')), 'files.txt');
  writeFileSync(listing, files.join('\n'));
  execFileSync('tar', ['-czf', resolve(bundleOut), '-T', listing], { cwd: repo });
  say(`assets: bundled ${files.length} files into ${bundleOut}`);
  say(`assets: sha256 ${sha256(resolve(bundleOut))}`);
  say('assets: put that hash in tools/assets.json next to the bundle url');
  process.exit(0);
}

const before = survey();
if (check && (before.missing.length || before.wrong.length)) {
  for (const file of before.missing) say(`assets: missing ${file.path}`);
  for (const file of before.wrong) say(`assets: wrong   ${file.path} (${file.size} bytes, ${file.digest.slice(0, 12)}…)`);
  say(`assets: ${before.missing.length} missing, ${before.wrong.length} wrong of ${manifest.files.length}`);
  process.exit(1);
}

if (before.missing.length > 0 || before.wrong.length > 0) {
  const source = from || manifest.bundle?.url || '';
  if (!source) {
    say(`assets: ${before.missing.length} missing, ${before.wrong.length} wrong, and no bundle url in the manifest`);
    say('assets: set bundle.url, or pass --from <url|path>');
    process.exit(1);
  }
  const work = mkdtempSync(join(tmpdir(), 'assets-'));
  const archive = join(work, 'assets.tar.gz');
  if (/^https?:/i.test(source)) {
    say(`assets: downloading ${source}`);
    const response = await fetch(source);
    if (!response.ok) usage(`download failed: ${response.status} ${response.statusText}`);
    writeFileSync(archive, Buffer.from(await response.arrayBuffer()));
  } else {
    say(`assets: reading ${source}`);
    copyFileSync(resolve(source), archive);
  }
  const expected = manifest.bundle?.sha256;
  if (expected) {
    const digest = sha256(archive);
    if (digest !== expected) {
      rmSync(work, { recursive: true, force: true });
      usage(`bundle sha256 ${digest} is not the manifest's ${expected}`);
    }
  }
  // The bundle holds paths relative to the repository root, so it extracts straight in.
  mkdirSync(repo, { recursive: true });
  execFileSync('tar', ['-xzf', archive, '-C', repo], { cwd: repo });
  rmSync(work, { recursive: true, force: true });
}

const after = survey();
for (const file of after.missing) say(`assets: missing ${file.path}`);
for (const file of after.wrong) say(`assets: wrong   ${file.path} (${file.size} bytes, ${file.digest.slice(0, 12)}…)`);
if (after.missing.length || after.wrong.length) {
  say(`assets: ${after.missing.length} missing, ${after.wrong.length} wrong of ${manifest.files.length}`);
  process.exit(1);
}
say(`assets: ${after.present.length} files verified, ${(after.present.reduce((sum, f) => sum + (f.bytes ?? 0), 0) / 1048576).toFixed(1)} MB`);
