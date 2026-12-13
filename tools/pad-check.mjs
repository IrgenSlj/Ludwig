// Drives the built Ludwig Pad module the way the browser client does, and checks its budgets.
// Run tools/pad.sh first, then: node tools/pad-check.mjs
// Exits 1 when a check fails, timings included (in CI too: docs/PLANE.md, step 0.2). Prints the measurements as JSON.

import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { performance } from 'node:perf_hooks';
import { instantiate, Pad, FX } from '../apps/pad/wasm.js';
import { decode, KIND } from '../apps/pad/scene.js';

// docs/DECISIONS.md, "Ludwig Pad's module budget" and "Ludwig Pad reads and writes its JSON itself".
const BUDGET = { rawBytes: 512 * 1024, gzipBytes: 160 * 1024, inputP99Ms: 1, loadMs: 1500 };
// The drafting module's gzip ceiling, set at the M2 review and looked at again after each milestone (docs/PLANE.md).
const DRAFTING_GZIP = 192 * 1024;
const bytes = readFileSync(new URL('../apps/pad/pad.wasm', import.meta.url));
const pad = new Pad(await instantiate(bytes), 7, 0);
const fails = [];
const check = (ok, what) => ok || fails.push(what);

/** A client view of the scene, as the painter keeps it, without drawing. */
const shown = { items: new Map(), orders: new Map(), layers: [], draft: null };
const take = () =>
  decode(pad.scene(), {
    reset: () => (shown.items.clear(), shown.orders.clear()),
    layers: (l) => (shown.layers = l),
    remove: (h) => shown.items.delete(h),
    upsert: (h, sheet, ox, oy, parts) => {
      for (const p of parts) {
        check([1, 2, 3, 4, 5, 6].includes(p.kind), `part kind ${p.kind}`);
        for (const run of p.runs) check(run.every(Number.isFinite), 'finite points');
      }
      shown.items.set(h, { sheet, ox, oy, parts });
    },
    order: (sheet, hs) => shown.orders.set(sheet, hs),
    draft: (sheet, ox, oy, parts, hidden) => (shown.draft = { parts, hidden }),
  });

let t = 0;
const lat = [];
const input = (phase, x, y) => {
  t += 8;
  const a = performance.now();
  const bits = pad.input(phase, 1, 1, 0, x, y, 0.4 + 0.2 * Math.sin(t / 50), 20, t, 0);
  if (bits & FX.SCENE) take();
  lat.push(performance.now() - a);
  return bits;
};

pad.command({ do: 'resize', width: 1200, height: 800 });
take();

// 1000 pen strokes of 40 samples each: draw, then read the scene as the client does every frame.
const STROKES = 1000;
for (let s = 0; s < STROKES; s++) {
  const x0 = 40 + (s % 40) * 28, y0 = 40 + Math.floor(s / 40) * 28;
  input(0, x0, y0);
  for (let i = 1; i < 40; i++) input(1, x0 + i * 0.6, y0 + Math.sin(i / 4) * 6);
  input(2, x0 + 24, y0);
}
lat.sort((a, b) => a - b);
const p = (q) => lat[Math.floor(q * (lat.length - 1))];
const order = [...shown.orders.values()][0] || [];
check(order.length === STROKES, `order has ${order.length} strokes`);
check(shown.items.size === STROKES, `scene shows ${shown.items.size} items`);
check(p(0.99) <= BUDGET.inputP99Ms, `input p99 ${p(0.99).toFixed(3)} ms`);
check(
  [...shown.items.values()].every((it) => it.parts[0].kind === KIND.INK),
  'strokes paint as ink',
);

// Undo removes one stroke from the scene; redo brings it back.
pad.command({ do: 'undo' });
take();
check(shown.items.size === STROKES - 1, 'undo removes one');
pad.command({ do: 'redo' });
take();
check(shown.items.size === STROKES, 'redo restores it');

// The saved book reloads to the same scene in a fresh pad.
const book = pad.book();
const fresh = new Pad(await instantiate(bytes), 8, 0);
fresh.command({ do: 'resize', width: 1200, height: 800 });
fresh.scene();
let a = performance.now();
fresh.command({ do: 'load', book });
const loadMs = performance.now() - a;
let upserts = 0;
decode(fresh.scene(), { reset() {}, layers() {}, remove() {}, upsert: () => upserts++, order() {}, draft() {} });
check(upserts === STROKES, `reload shows ${upserts}`);
check(fresh.book() === book, 'reload keeps the book');
check(loadMs <= BUDGET.loadMs, `load ${loadMs.toFixed(0)} ms`);

// Layers are papers: the first sheet lies opaque; cut to A4 with a taped edge it has an outline and tape over it.
take();
const first = shown.layers[0];
check(shown.layers.length === 1 && !first.trace && (first.tone & 255) === 255, 'the paper lies opaque');
const sheet = pad.chrome().sheet;
pad.command({ do: 'look', sheet, format: 'A4', edge: 'taped' });
take();
const cut = shown.layers[0];
check(cut.shape.length === 8 && cut.shape.every(Number.isFinite), 'an A4 sheet has its outline');
check(cut.over.length === 4, 'a taped sheet has tape at its corners');
pad.command({ do: 'scale', sheet, n: 50 });
check(pad.chrome().scale === 50 && pad.chrome().bar, 'a page at 1:50 shows its scale and a bar');
pad.command({ do: 'step', by: 1 });
check(pad.chrome().scale === 25, 'a step closer goes to 1:25');
// What was used last starts the next pad: its first sheet is cut the same way, at the same scale.
const next = new Pad(await instantiate(bytes), 9, 0);
next.command({ do: 'resize', width: 1200, height: 800 });
next.command({ do: 'prefs', prefs: pad.chrome().prefs });
const head = next.chrome().sheets[0];
check(head.format === 'A4' && head.edge === 'taped' && head.scale === 50, 'prefs hand the next pad the last paper');
const paper = JSON.stringify(pad.chrome().sheets);
pad.command({ do: 'undo' });
pad.command({ do: 'undo' });
check(pad.chrome().sheets[0].format === 'endless', 'paper changes undo');
pad.command({ do: 'redo' });
pad.command({ do: 'redo' });
check(JSON.stringify(pad.chrome().sheets) === paper, 'and redo');
const looked = pad.book();

// A refused command reports why and changes nothing.
try {
  pad.command({ do: 'pick', tool: 'laser' });
  check(false, 'unknown tool refused');
} catch (e) {
  check(/laser/.test(e.message), 'refusal names the tool');
}
check(pad.book() === looked, 'a refusal changes nothing');

// Instruments: a rule laid on the desk sends its body once, its pose with every view, and keeps the pen in hand.
const desk = { bodies: new Map(), poses: null, over: null };
const look = () =>
  decode(pad.scene(), {
    reset() {}, layers() {}, remove() {}, upsert() {}, order() {}, draft() {},
    instrument: (code, coats) => desk.bodies.set(code, coats),
    desk: (poses) => (desk.poses = poses),
    over: (figures) => (desk.over = figures),
  });
const sound = (coats) =>
  coats.length > 0 &&
  coats.every(
    (c) => [1, 2, 3, 4].includes(c.look) &&
      c.parts.every((p) => [1, 2, 3, 4, 5, 6].includes(p.kind) && p.runs.every((r) => r.every(Number.isFinite))),
  );
pad.command({ do: 'run', id: 'pencil' }); // takes the pencil; a pick of the key already pressed would put it down
look();
pad.command({ do: 'pick', tool: 'rule' });
look();
const laid = pad.chrome();
check(laid.tool === 'pencil' && laid.desk.includes('rule'), 'laying the rule keeps the pencil');
check(sound(desk.bodies.get(1) || []), 'the rule has a sound body');
const pose = desk.poses?.[0];
check(desk.poses?.length === 1 && pose.code === 1 && [pose.x, pose.y, pose.ax, pose.ay, pose.k].every(Number.isFinite), 'the rule has a pose');
check(Math.abs(Math.hypot(pose.ax, pose.ay) - 1) < 1e-6, 'its axis is a unit');
desk.bodies.clear();
pad.command({ do: 'pick', tool: 'template' });
pad.command({ do: 'pick', tool: 'compass' });
look();
check(sound(desk.bodies.get(6) || []), 'the template has a sound body');
check(desk.poses?.length === 2, 'two instruments lie on the desk');
check(pad.chrome().tool === 'compass', 'the compass is a tool in hand');
pad.command({ do: 'pick', tool: 'rule' });
check(pad.chrome().current === 'rule', 'the rule picked again has the turn');
pad.command({ do: 'cancel' });
pad.command({ do: 'pick', tool: 'template' });
pad.command({ do: 'cancel' });
look();
check(desk.poses?.length === 0 && pad.chrome().current === 'compass', 'Escape put both away');
check(pad.chrome().keys.some((k) => k.chord === 'primary+z' && k.id === 'undo'), 'the keys come from the table');
check(pad.book() === looked, 'instruments leave the book as it was');

// The second module: the pad with Ludwig's 2D drafting tools on top (docs/PLANE.md, 2.4d). Line and polyline driven
// as the client does; their picks snap, so a pick near an end lands on it to the bit.
const dBytes = readFileSync(new URL('../apps/pad/drafting.wasm', import.meta.url));
const dPad = new Pad(await instantiate(dBytes), 7, 0);
const dLat = [];
let dT = 0;
let dDraft = null;
const ignore = { reset() {}, layers() {}, remove() {}, upsert() {}, order() {} };
const dTake = () => decode(dPad.scene(), { ...ignore, draft: (sheet, ox, oy, parts) => (dDraft = parts) });
const dAt = (phase, x, y) => {
  const a = performance.now();
  if (dPad.input(phase, 0, 1, 0, x, y, 0.5, 0, (dT += 8), 0) & FX.SCENE) dTake();
  if (phase === 1) dLat.push(performance.now() - a);
};
const dPick = (x, y) => (dAt(1, x, y), dAt(0, x, y), dAt(2, x, y), dPad.tick((dT += 700)), dTake());
const paths = () => JSON.parse(dPad.book()).sheets[0].items.map((i) => i.body).filter((b) => b.kind === 'path');
const bits = (p) => JSON.stringify(p);
dPad.command({ do: 'resize', width: 1200, height: 800 });
dTake();
check(pad.chrome().groups.every((g) => g.entries.every((e) => e.id !== 'polyline')), 'the pad has no exact polyline');
check(dPad.chrome().groups.find((g) => g.id === 'sketch').entries.some((e) => e.id === 'polyline'), 'polyline on the rail');
dPad.command({ do: 'pick', tool: 'line' });
dPick(300, 300);
dPick(600, 300);
dPick(600, 500);
dPad.command({ do: 'cancel' });
const lines = paths();
check(lines.length === 2 && bits(lines[1].start) === bits(lines[0].spans[0].to), 'line: two segments end to end');
dDraft = null;
dAt(1, 303, 302);
check(dDraft?.length > 0, 'a target near an end is marked');
dPad.command({ do: 'pick', tool: 'polyline' });
dPick(603, 298);
dPick(800, 300);
dPick(800, 500);
dPick(602, 301);
const poly = paths()[2];
check(poly && bits(poly.start) === bits(lines[0].spans[0].to), "polyline: its first pick snapped to the line's end");
check(poly && poly.spans.length === 3 && bits(poly.spans[2].to) === bits(poly.start), 'polyline: closed on its start');
// Hover over a sheet of a thousand exact lines: each move reads the sheet's paths and snaps over them.
dPad.command({ do: 'pick', tool: 'line' });
for (let i = 0; i <= 1000; i++) dPick(40 + (i % 40) * 28, 40 + Math.floor(i / 40) * 28 + (i % 2) * 9);
// Three rounds of 300 moves, the best round's p99 kept: a stall of the machine spoils one round, a slow hover all three.
const hover = (i) => dAt(1, 50 + ((i * 3.7) % 1100), 50 + ((i * 2.3) % 700));
const dP99 = Math.min(
  ...[0, 1, 2].map((r) => {
    dLat.length = 0;
    for (let i = 0; i < 300; i++) hover(r * 300 + i);
    return [...dLat].sort((a, b) => a - b)[Math.floor(0.99 * (dLat.length - 1))];
  }),
);
check(paths().length === 1003, `drafting: ${paths().length} paths`);
check(dP99 <= BUDGET.inputP99Ms, `drafting hover p99 ${dP99.toFixed(3)} ms`);
for (const m of ['unicode/printable.rs', 'num/flt2dec', 'num/dec2flt']) check(!dBytes.includes(m), `drafting links ${m}`);
// A program's call (docs/PLANE.md 3.2): a line from the origin line's start, dry, with a check on its length, then
// committed on the proposal's base; a commit after the book has changed is refused.
check(!pad.x.pad_call && !pad.x.pad_commit, "the pad's module exports no call");
const origin = JSON.parse(dPad.book()).sheets[0].items.find((i) => i.body.kind === 'path');
const [fx, fy] = origin.body.start;
const ask = (to) => ({
  id: 'line',
  args: { refs: [{ on: 'end', curve: { item: origin.meta.id }, t: 0 }, to] },
  checks: [{ item: 0, length: Math.hypot(to[0] - fx, to[1] - fy) }],
});
const proposal = dPad.call(ask([fx + 3, fy + 4]));
check(proposal.ok && proposal.made.length === 1 && Math.abs(proposal.made[0].length - 5) < 1e-9, 'a 3-4-5 line proposed');
check(bits(proposal.made[0].body.start) === bits(origin.body.start), "the call's line starts on the origin's, to the bit");
check(paths().length === 1003, 'a proposal changes nothing');
dPad.commit(proposal.base);
check(paths().length === 1004, 'the commit makes it');
const stale = dPad.call(ask([fx + 6, fy + 8])).base;
dPad.command({ do: 'undo' });
const refusal = (f) => {
  try {
    f();
  } catch (e) {
    return e.message;
  }
};
const live = () => JSON.parse(dPad.book()).sheets[0].items.filter((i) => !i.meta.deleted && i.body.kind === 'path');
check(/stale/.test(refusal(() => dPad.commit(stale))) && live().length === 1003, 'a stale proposal is refused');
check(/segment 0 is refused/.test(refusal(() => dPad.call(ask([fx, fy])))), 'a call that makes nothing says why');

const gzip = gzipSync(bytes, { level: 9 }).length;
check(bytes.length <= BUDGET.rawBytes, `wasm ${bytes.length} B`);
check(gzip <= BUDGET.gzipBytes, `wasm gzip ${gzip} B`);
const dGzip = gzipSync(dBytes, { level: 9 }).length;
check(dGzip <= DRAFTING_GZIP, `drafting gzip ${dGzip} B`);
// Debug formatting of a string (an `expect` on an error that holds text, a `{:?}`) links the Unicode escape tables:
// about 5 KB gzip. Their panic path is the marker.
check(!bytes.includes('unicode/printable.rs'), 'the module links string escaping');
// Debug formatting of a float (`f64::clamp`'s panic message, a `{:?}` of a number) links core's float printer:
// about 9 KB gzip. Numbers are written by `zmij`; use `.max(lo).min(hi)` for a clamp.
check(!bytes.includes('num/flt2dec'), 'the module links core float printing');
// The standard float parser (`str::parse::<f64>`) carries a table of powers of ten: the module is about 11.5 KB gzip
// larger with it than with the JSON reader's own (`json::decimal`).
check(!bytes.includes('num/dec2flt'), 'the module links the standard float parser');

const report = {
  wasm: { raw: bytes.length, gzip },
  input: { n: lat.length, p50: +p(0.5).toFixed(4), p99: +p(0.99).toFixed(4), max: +lat.at(-1).toFixed(3) },
  load: { strokes: STROKES, bookBytes: book.length, ms: +loadMs.toFixed(1) },
  drafting: { raw: dBytes.length, gzip: dGzip, gzipBudget: DRAFTING_GZIP, hoverP99: +dP99.toFixed(4) },
  budget: BUDGET,
  fails,
};
console.log(JSON.stringify(report, null, 2));
process.exit(fails.length ? 1 : 0);
