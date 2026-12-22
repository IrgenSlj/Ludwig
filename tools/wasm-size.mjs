#!/usr/bin/env node
// Where a wasm module's bytes go: its sections, then its code by crate, by module and by function.
//
//   node tools/wasm-size.mjs pad|drafting|analysis|files|solid [--top N] [--json FILE]
//   node tools/wasm-size.mjs some.wasm [--top N]
//
// A module named by its page builds as tools/pad.sh builds it, with the function names kept (the wasm profile
// strips them), into target/size, so the page's own builds and their cache stay untouched. The code bytes per
// function are the bodies the names section names; the data section and the rest are reported as sections.
// Raw bytes only: gzip does not split by function, so a share of the raw code is the estimate of its share of gzip.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { gzipSize } from './gzip.mjs';

const BUILDS = {
  pad: ['ludwig-sketchbook-web', [], 'ludwig_sketchbook_web'],
  drafting: ['ludwig-sketchbook-web', ['--features', 'drafting'], 'ludwig_sketchbook_web'],
  analysis: ['ludwig-analysis-web', [], 'ludwig_analysis_web'],
  files: ['ludwig-files-web', [], 'ludwig_files_web'],
  solid: ['ludwig-solid-web', [], 'ludwig_solid_web'],
};

const args = process.argv.slice(2);
const flag = (name, fallback) => {
  const i = args.indexOf(name);
  return i < 0 ? fallback : args.splice(i, 2)[1];
};
const top = Number(flag('--top', 25));
const json = flag('--json', null);
const target = args[0];
if (!target) {
  console.error('usage: node tools/wasm-size.mjs pad|drafting|analysis|files|solid|FILE.wasm [--top N] [--json FILE]');
  process.exit(2);
}

function build([crate, features, file]) {
  const dir = 'target/size';
  const run = spawnSync('cargo', ['rustc', '--target', 'wasm32-unknown-unknown', '--profile', 'wasm', '--locked',
    '-p', crate, ...features, '--', '-C', 'link-arg=--compress-relocations'], {
    stdio: ['ignore', 'ignore', 'inherit'],
    env: { ...process.env, CARGO_TARGET_DIR: dir, CARGO_PROFILE_WASM_STRIP: 'debuginfo' },
  });
  if (run.status !== 0) process.exit(run.status ?? 1);
  return `${dir}/wasm32-unknown-unknown/wasm/${file}.wasm`;
}

const path = BUILDS[target] ? build(BUILDS[target]) : target;
const bytes = readFileSync(path);

// A reader over the module's bytes: unsigned LEB128 and names.
let at = 0;
const u32 = () => {
  let value = 0, shift = 0, byte;
  do {
    byte = bytes[at++];
    value += (byte & 0x7f) * 2 ** shift;
    shift += 7;
  } while (byte & 0x80);
  return value;
};
const name = () => {
  const len = u32();
  const text = bytes.toString('utf8', at, at + len);
  at += len;
  return text;
};

const SECTIONS = ['custom', 'type', 'import', 'function', 'table', 'memory', 'global', 'export', 'start', 'element',
  'code', 'data', 'datacount'];
const sections = [];
let imported = 0;
const bodies = [];
const names = new Map();

at = 8;
while (at < bytes.length) {
  const id = bytes[at++];
  const size = u32();
  const start = at;
  let label = SECTIONS[id] ?? `section ${id}`;
  if (id === 0) {
    const custom = name();
    label = `custom ${custom}`;
    if (custom === 'name') {
      while (at < start + size) {
        const sub = bytes[at++];
        const len = u32();
        const end = at + len;
        if (sub === 1) {
          for (let n = u32(); n > 0; n--) {
            const index = u32();
            names.set(index, name());
          }
        }
        at = end;
      }
    }
  } else if (id === 2) {
    for (let n = u32(); n > 0; n--) {
      name();
      name();
      const kind = bytes[at++];
      if (kind === 0) { u32(); imported++; }
      else if (kind === 1) { at++; const flags = u32(); u32(); if (flags & 1) u32(); }
      else if (kind === 2) { const flags = u32(); u32(); if (flags & 1) u32(); }
      else if (kind === 3) { at += 2; }
      else throw new Error(`import kind ${kind}`);
    }
  } else if (id === 10) {
    for (let n = u32(); n > 0; n--) {
      const len = u32();
      bodies.push(len);
      at += len;
    }
  }
  sections.push({ label, size });
  at = start + size;
}


// The linker keeps names mangled. Our crates use the legacy scheme (`_ZN…E`), the prebuilt std the v0 scheme
// (`_R…`); a v0 name is read only far enough to give its identifiers in order, which places it in its crate.
const ESCAPES = { SP: '@', BP: '*', RF: '&', LT: '<', GT: '>', LP: '(', RP: ')', C: ',' };
function legacy(sym) {
  const parts = [];
  let i = 3;
  while (i < sym.length && sym[i] !== 'E') {
    let len = 0;
    while (sym[i] >= '0' && sym[i] <= '9') len = len * 10 + Number(sym[i++]);
    parts.push(sym.slice(i, i + len));
    i += len;
  }
  if (/^h[0-9a-f]{16}$/.test(parts.at(-1) ?? '')) parts.pop();
  return parts.join('::').replace(/^_\$/, '$').replace(/::_\$/g, '::$')
    .replace(/\$([A-Z]+|u[0-9a-f]+)\$/g, (_, e) => (e[0] === 'u' ? String.fromCharCode(parseInt(e.slice(1), 16))
      : ESCAPES[e] ?? `$${e}$`))
    .replace(/\.\./g, '::');
}
function v0(sym) {
  const s = sym.replace(/s[0-9A-Za-z]*_(?=\d)/g, '');
  const parts = [];
  for (let i = 2; i < s.length;) {
    if (s[i] >= '0' && s[i] <= '9') {
      let len = 0;
      while (s[i] >= '0' && s[i] <= '9') len = len * 10 + Number(s[i++]);
      if (s[i] === '_') i++;
      parts.push(s.slice(i, i + len));
      i += len;
    } else i++;
  }
  return parts.join('::');
}
// The path a function is counted under: its own, or for `<T as Trait>::f` the type's when the type is a path and
// the trait's when the type is generic (`<A as …>`, `<&mut W as …>`, `<[T] as …>`).
function owner(fn) {
  const impl = fn.match(/^<+(.*?) as (.*?)>/);
  const path = impl ? (/^[a-z_]+::/.test(impl[1]) ? impl[1] : impl[2]) : fn;
  return path.split(/[<> ]/)[0].split('::').filter(Boolean);
}
const crateOf = (fn) => owner(fn)[0] ?? '?';
const moduleOf = (fn) => {
  const parts = owner(fn);
  return parts.slice(0, Math.min(2, Math.max(1, parts.length - 1))).join('::') || '?';
};
const tidy = (sym) => (sym.startsWith('_ZN') ? legacy(sym) : sym.startsWith('_R') ? v0(sym) : sym);

const functions = bodies.map((size, i) => ({ name: tidy(names.get(imported + i) ?? `func ${imported + i}`), size }));
const code = functions.reduce((sum, f) => sum + f.size, 0);
const group = (key) => {
  const sums = new Map();
  for (const f of functions) sums.set(key(f.name), (sums.get(key(f.name)) ?? 0) + f.size);
  return [...sums].map(([name, size]) => ({ name, size })).sort((a, b) => b.size - a.size || (a.name < b.name ? -1 : 1));
};
const byCrate = group(crateOf);
const byModule = group(moduleOf);
const largest = [...functions].sort((a, b) => b.size - a.size || (a.name < b.name ? -1 : 1));

const stripped = sections.filter((s) => !s.label.startsWith('custom')).reduce((sum, s) => sum + s.size, 0);
const pct = (n, of) => `${(100 * n / of).toFixed(1).padStart(5)} %`;
const row = (size, of, label) => `${String(size).padStart(9)}  ${pct(size, of)}  ${label}`;

console.log(`${path}: ${bytes.length} B with names; about ${stripped} B in the non-custom sections;`
  + ` ${functions.length} functions, ${imported} imported`);
if (BUILDS[target] && existsSync(`apps/pad/${target}.wasm`)) {
  const shipped = readFileSync(`apps/pad/${target}.wasm`);
  console.log(`apps/pad/${target}.wasm as built: ${shipped.length} B, gzip ${gzipSize(shipped).size} B`);
}
console.log('\nSections');
for (const s of sections) console.log(row(s.size, bytes.length, s.label));
console.log('\nCode by crate');
for (const g of byCrate.slice(0, top)) console.log(row(g.size, code, g.name));
console.log('\nCode by module');
for (const g of byModule.slice(0, top)) console.log(row(g.size, code, g.name));
console.log('\nLargest functions');
for (const f of largest.slice(0, top)) console.log(row(f.size, code, f.name));

if (json) writeFileSync(json, JSON.stringify({ path, bytes: bytes.length, code, sections, byCrate, byModule,
  largest: largest.slice(0, top) }, null, 1) + '\n');
