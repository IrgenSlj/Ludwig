// Drives Ludwig's browser engine through apps/web/engine.js the way the page does: open the sample, mesh every part,
// cut a section, preview, commit and undo an edit, save and reopen, and refuse STEP. Run tools/web.sh first, then:
//   node tools/web-check.mjs
// Exits 1 when a check fails. Prints the measurements as JSON. In CI (CI=true) the timing budgets are reported in
// `over`, not enforced: a shared runner's timings are not this machine's (docs/PLANE.md, step 0.1).

import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { performance } from 'node:perf_hooks';
import { engine } from '../apps/web/engine.js';

// docs/DECISIONS.md, "Ludwig on the test site runs on the test kernel": a tablet must get the sample in seconds.
const BUDGET = { gzipBytes: 768 * 1024, openMs: 2000, editMs: 1000 };
const bytes = readFileSync(new URL('../apps/web/ludwig.wasm', import.meta.url));
const fails = [];
const check = (ok, what) => ok || fails.push(what);
const timed = process.env.CI !== 'true';
const over = [];

let t = performance.now();
const host = await engine(bytes);
const openMs = performance.now() - t;
const api = async (method, path, body) => {
  const r = await host.fetch(method, path, body === undefined ? undefined : JSON.stringify(body));
  return [r.status, await r.json()];
};

const [s0, state] = await api('GET', '/api/state');
check(s0 === 200 && state.revision === 1, 'state of the sample');
check(state.backend.name === 'truck', 'the test kernel');
for (const p of state.parts) {
  const [s, mesh] = await api('GET', `/api/mesh?part=${p.part}`);
  check(s === 200 && mesh.triangles.length > 0, `mesh of part ${p.part}`);
}
// The test kernel has no plane section (crates/geometry-truck/README.md); the reply says so.
const [s1, cut] = await api('GET', '/api/section?axis=y&offset=800');
check(s1 === 422 && cut.error.code === 'kernel_unsupported', 'section refused as the test kernel');

const part = state.document.parts[0].id;
const edit = (dry, base) => ({ base_revision: base, command: { op: 'set_depth', part, depth_mm: 120 }, dry_run: dry });
const [s2, dry] = await api('POST', '/api/command', edit(true, 1));
check(s2 === 200 && dry.state.revision === 1, 'a dry run changes nothing');
t = performance.now();
const [s3, done] = await api('POST', '/api/command', edit(false, 1));
const editMs = performance.now() - t;
check(s3 === 200 && done.state.revision === 2, 'commit');
check((await api('POST', '/api/command', edit(false, 1)))[0] === 409, 'stale revision');
const [s4, undone] = await api('POST', '/api/undo', { base_revision: 2 });
check(s4 === 200 && undone.state.document.parts[0].depth_mm === state.document.parts[0].depth_mm, 'undo');

const [s5, saved] = await api('POST', '/api/save');
check(s5 === 200 && typeof saved.file === 'string', 'save hands the document back');
check((await engine(bytes, saved.file).then(() => true, () => false)), 'the saved document opens');
check((await api('GET', `/api/step?part=${part}&unit=mm`))[0] === 501, 'STEP is the installed program');

const measured = { gzipBytes: gzipSync(bytes, { level: 9 }).length, openMs: Math.round(openMs), editMs: Math.round(editMs) };
for (const [k, max] of Object.entries(BUDGET)) {
  const ok = measured[k] <= max;
  const what = `${k} ${measured[k]} > ${max}`;
  if (k === 'gzipBytes' || timed) check(ok, what);
  else if (!ok) over.push(what);
}
console.log(JSON.stringify({ measured, budget: BUDGET, timing: timed ? 'enforced' : 'reported', over, fails }, null, 2));
process.exit(fails.length ? 1 : 0);
