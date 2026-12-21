#!/usr/bin/env node
// Set the app version everywhere it is stored.
// usage: node rust/scripts/set-version.mjs 2.0.1
//
// Updates (keeping the files' formatting):
//   rust/app/src-tauri/tauri.conf.json  "version"
//   rust/app/package.json               "version"
//   rust/app/package-lock.json          root "version" fields
//   rust/Cargo.toml                     [workspace.package] version
//   rust/Cargo.lock                     tai-core / tai-app entries

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const RUST = join(dirname(fileURLToPath(import.meta.url)), '..');
const REPO = join(RUST, '..');

const version = (process.argv[2] ?? '').replace(/^v/, '');
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error('usage: node rust/scripts/set-version.mjs <x.y.z>');
  process.exit(1);
}

let changed = 0;

/** Apply `edit` to a file; report old -> new. `edit` returns [newText, oldVersion] or null when nothing matched. */
function update(file, edit, { optional = false } = {}) {
  const path = join(RUST, file);
  const label = relative(REPO, path).replaceAll('\\', '/');
  if (!existsSync(path)) {
    if (optional) return;
    console.error(`${label}: not found`);
    process.exit(1);
  }
  const text = readFileSync(path, 'utf8');
  const res = edit(text);
  if (!res) {
    console.error(`${label}: version field not found`);
    process.exit(1);
  }
  const [next, old] = res;
  if (next === text) {
    console.log(`  ${label}: already ${version}`);
    return;
  }
  writeFileSync(path, next);
  changed++;
  console.log(`  ${label}: ${old} -> ${version}`);
}

/** Replace the first top-level `"version": "..."` of a JSON file (the first one in document order). */
function jsonVersion(text) {
  const re = /("version"\s*:\s*")([^"]*)(")/;
  const m = text.match(re);
  return m ? [text.replace(re, `$1${version}$3`), m[2]] : null;
}

update('app/src-tauri/tauri.conf.json', jsonVersion);
update('app/package.json', jsonVersion);

// package-lock.json: the top-level "version" and packages[""].version (the first two occurrences).
update(
  'app/package-lock.json',
  (text) => {
    const re = /("version"\s*:\s*")([^"]*)(")/g;
    let old = null;
    let n = 0;
    const next = text.replace(re, (all, a, v, b) => {
      if (n++ >= 2) return all;
      old ??= v;
      return `${a}${version}${b}`;
    });
    return old === null ? null : [next, old];
  },
  { optional: true },
);

// Cargo.toml: only the version line inside [workspace.package].
update('Cargo.toml', (text) => {
  const re = /(^\[workspace\.package\][ \t]*\r?\n(?:(?!\[)[^\n]*\n)*?version[ \t]*=[ \t]*")([^"]*)(")/m;
  const m = text.match(re);
  return m ? [text.replace(re, `$1${version}$3`), m[2]] : null;
});

// Cargo.lock: the [[package]] entries of the workspace crates.
update(
  'Cargo.lock',
  (text) => {
    let old = null;
    let next = text;
    for (const name of ['tai-core', 'tai-app']) {
      const re = new RegExp(`(\\[\\[package\\]\\]\\r?\\nname = "${name}"\\r?\\nversion = ")([^"]*)(")`);
      const m = next.match(re);
      if (!m) continue;
      old ??= m[2];
      next = next.replace(re, `$1${version}$3`);
    }
    if (old === null) {
      console.log('  rust/Cargo.lock: no tai-core / tai-app entries, run `cargo check` in rust/ to refresh it');
      return [text, version];
    }
    return [next, old];
  },
  { optional: true },
);

console.log(changed ? `Version set to ${version} (${changed} file(s) changed).` : `Nothing to change, already ${version}.`);
