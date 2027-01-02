// What the built modules may weigh and may not link, and what no script of the page may say twice. It opens no browser, so on its own it answers in a second: run it after
// tools/pad.sh, before a round's full check (one stood red at its very end for this alone, 2026-12-29).

import { readFileSync, readdirSync } from 'node:fs';
import { gzipSize } from '../gzip.mjs';
import { ANALYSIS_GZIP, DRAFTING_GZIP, FILES_GZIP, PAINT_GZIP, SOLID_GZIP, check } from './common.mjs';

const bytes = (name) => readFileSync(new URL(`../../apps/pad/${name}.wasm`, import.meta.url));
const [dBytes, aBytes] = [bytes('drafting'), bytes('analysis')];
/** Bytes of each, gzipped. */
export const sizes = {};
for (const [name, limit] of Object.entries({ drafting: DRAFTING_GZIP, analysis: ANALYSIS_GZIP, files: FILES_GZIP, solid: SOLID_GZIP, paint: PAINT_GZIP })) {
  sizes[name] = gzipSize(bytes(name)).size;
  // GitHub's build of a module can be 0.05 % larger: a check elsewhere keeps a thousandth free, so it is red here first.
  const room = process.env.CI ? 0 : Math.ceil(limit / 1000);
  check(sizes[name] + room <= limit, `${name} gzip ${sizes[name]} B, limit ${limit} B, of which ${room} B stay free here`);
}

// The arrangement's panic paths mark where it is linked: in the analysis module alone.
check(!dBytes.includes('plane/src/graph.rs') && aBytes.includes('plane/src/graph.rs'), 'the arrangement is linked once');
// Debug formatting of a string (an `expect` on an error that holds text, a `{:?}`) links the Unicode escape tables, and so does a
// text cut at an index (`text[..1]`, `split_at`), whose panic prints it: take `get`, `split_once`. A search from the end for more
// than one letter (`rsplit_once(" copy")`) cuts so too: take `strip_suffix`. That is about 5 KB gzip. Their panic path is the marker.
check(!dBytes.includes('unicode/printable.rs'), 'the module links string escaping');
// Debug formatting of a float (`f64::clamp`'s panic message, a `{:?}` of a number) links core's float printer:
// about 9 KB gzip. Numbers are written by `zmij`; use `.max(lo).min(hi)` for a clamp.
check(!dBytes.includes('num/flt2dec'), 'the module links core float printing');
// The standard float parser (`str::parse::<f64>`) carries a table of powers of ten: the module is about 11.5 KB gzip
// larger with it than with the JSON reader's own (`json::decimal`).
check(!dBytes.includes('num/dec2flt'), 'the module links the standard float parser');

// Of two methods with one name in a class the first is gone, and nothing says so: 3D stood empty for it twice on 2027-01-02.
const pad = new URL('../../apps/pad/', import.meta.url);
for (const file of readdirSync(pad).filter((name) => name.endsWith('.js'))) {
  let [within, seen] = ['', new Set()];
  for (const line of readFileSync(new URL(file, pad), 'utf8').split('\n')) {
    const [, opens] = /^(?:export )?(?:default )?class (\w+)/.exec(line) ?? [];
    if (opens) [within, seen] = [opens, new Set()];
    if (line === '}') within = '';
    const [, kind, name] = (within && /^  (?:static )?(?:async )?\*?(get |set )?([#\w]+)\(.*\{$/.exec(line)) || [];
    if (!name) continue;
    check(!seen.has(`${kind}${name}`), `${file}: ${within} has two methods called ${name}`);
    seen.add(`${kind}${name}`);
  }
}
