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
let measuredFar = null;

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

// T11: the page's view maths, run here as the page runs them. A vertex of a part 9 km out, seen from 500 mm, keeps its
// place in eye space to a hundredth of a millimetre when the GPU does its sums in f32; f32 world coordinates would not.
{
  const page = readFileSync(new URL('../apps/web/index.html', import.meta.url), 'utf8');
  const block = page.split('// ---------- view maths ----------')[1]?.split('// ---------- end view maths ----------')[0];
  check(block, 'the page has its view maths block');
  const m = new Function(`${block}\nreturn { mul, view, modelOf, sub };`)();
  const f = Math.fround;
  // A column-major 4×4 matrix times a point, each product and sum rounded to f32 as the GPU does.
  const gpu = (a, p) => [0, 1, 2].map((r) => f(f(f(f(a[r] * p[0]) + f(a[4 + r] * p[1])) + f(a[8 + r] * p[2])) + a[12 + r]));
  const inst = { origin: [9e6 + 0.37, 2500.25, -300.5], axes: [[0, 0, -1], [0, 1, 0], [1, 0, 0]] };
  const pos = [123.4567, 7.891, 0.25];
  const target = [9e6 + 40, 2520, -290], eye = [target[0] + 300, target[1] + 120, target[2] + 380];
  const r = m.view(eye, target, [0, 1, 0]);
  const world = [0, 1, 2].map((k) => inst.origin[k] + inst.axes[0][k] * pos[0] + inst.axes[1][k] * pos[1] + inst.axes[2][k] * pos[2]);
  const exact = [0, 1, 2].map((k) => r[k] * (world[0] - eye[0]) + r[4 + k] * (world[1] - eye[1]) + r[8 + k] * (world[2] - eye[2]));
  const off = (q) => Math.hypot(...q.map((v, k) => v - exact[k]));
  const rel = gpu(r.map(f), gpu(m.modelOf(inst, eye).map(f), pos.map(f)));
  // As before T11: the world position and the view's translation in f32.
  const full = m.mul(r, [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, ...eye.map((v) => -v), 1]);
  const old = gpu(full.map(f), gpu(m.modelOf(inst, [0, 0, 0]).map(f), pos.map(f)));
  check(off(rel) < 0.01, `a part at 9 km is off by ${off(rel)} mm`);
  check(off(old) > 0.1, `the check sees f32 world coordinates (${off(old)} mm)`);
  measuredFar = { rteMm: +off(rel).toExponential(2), f32WorldMm: +off(old).toFixed(3) };
}

const measured = { gzipBytes: gzipSync(bytes, { level: 9 }).length, openMs: Math.round(openMs), editMs: Math.round(editMs) };
for (const [k, max] of Object.entries(BUDGET)) {
  const ok = measured[k] <= max;
  const what = `${k} ${measured[k]} > ${max}`;
  if (k === 'gzipBytes' || timed) check(ok, what);
  else if (!ok) over.push(what);
}
console.log(JSON.stringify({ measured, far: measuredFar, budget: BUDGET, timing: timed ? 'enforced' : 'reported', over, fails }, null, 2));
process.exit(fails.length ? 1 : 0);
