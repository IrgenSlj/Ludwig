// The pad with Ludwig's 2D drafting tools, and the analysis module it asks for regions, for the checks that draw with them.

import { readFileSync } from 'node:fs';
import { instantiate, Analysis, Modules, Pad } from '../../apps/pad/wasm.js';

// The second module: the pad with Ludwig's 2D drafting tools on top (docs/PLANE.md, 2.4d). Line and polyline driven
// as the client does; their picks snap, so a pick near an end lands on it to the bit.
const dBytes = readFileSync(new URL('../../apps/pad/drafting.wasm', import.meta.url));
// Its region work, which it asks of the analysis module through two imports (docs/PLANE.md 11.4a).
const aBytes = readFileSync(new URL('../../apps/pad/analysis.wasm', import.meta.url));
const analysis = new Analysis();
await analysis.load(aBytes);
// A pad on the drafting module starts in Design with its line in hand; each check picks its tool from Select, since a
// pick of the tool in hand puts it down.
const drafting = async (seed, link) => {
  const made = new Pad(await instantiate(dBytes, new Modules(link.serve)), seed, 0);
  made.command({ do: 'pick', tool: 'select' });
  return made;
};
/** A value as text, equal only to the bit. */
const bits = (p) => JSON.stringify(p);
/** What a refused call says. */
const refusal = (f) => {
  try {
    f();
  } catch (e) {
    return e.message;
  }
};

/** A picture's sink that keeps nothing. */
const ignore = { reset() {}, layers() {}, remove() {}, upsert() {}, order() {} };

export { analysis, drafting, dBytes, aBytes, bits, ignore, refusal };
