// Drives the built Ludwig Pad module the way the browser client does, and checks its budgets.
// Run tools/pad.sh first, then: node tools/pad-check.mjs
// Exits 1 when a check fails, timings included (in CI too: docs/PLANE.md, step 0.2). Prints the measurements as JSON.

import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { performance } from 'node:perf_hooks';
import { instantiate, Analysis, Pad, FX } from '../apps/pad/wasm.js';
import { decode, KIND } from '../apps/pad/scene.js';
import { BookAutosave } from '../apps/pad/autosave.js';

// docs/DECISIONS.md, "Ludwig Pad's module budget" and "Ludwig Pad reads and writes its JSON itself".
const BUDGET = { rawBytes: 512 * 1024, gzipBytes: 170 * 1024, inputP99Ms: 1, loadMs: 1500 };
// The drafting module's gzip ceiling, set at the M2 review and looked at again after each milestone (docs/PLANE.md).
const DRAFTING_GZIP = 246 * 1024;
// The analysis module's, set when the region work left the drafting module (docs/PLANE.md 11.4a).
const ANALYSIS_GZIP = 52 * 1024;
const bytes = readFileSync(new URL('../apps/pad/pad.wasm', import.meta.url));
const pad = new Pad(await instantiate(bytes), 7, 0);
const fails = [];
const check = (ok, what) => ok || fails.push(what);

// Exercise the browser save policy with the real Wasm book reader and an injectable storage slot.
const savePad = new Pad(await instantiate(bytes), 8, 0);
const originalBook = savePad.book();
let slot = originalBook;
let writes = 0;
let full = false;
let inaccessible = false;
const reports = [];
const autosave = () => new BookAutosave({
  read: () => {
    if (inaccessible) throw new DOMException('Denied', 'SecurityError');
    return slot;
  },
  write: (book) => {
    if (full) throw new DOMException('Full', 'QuotaExceededError');
    slot = book;
    writes++;
  },
  snapshot: () => savePad.book(),
  report: (message, recovery) => reports.push({ message, recovery }),
});
const load = (book) => {
  try {
    check(savePad.command({ do: 'load', book }) & FX.BOOK, 'load signals a book change');
    return true;
  } catch {
    return false;
  }
};
const save = autosave();
save.restore(load);
const canvasOnly = savePad.command({ do: 'resize', width: 800, height: 600 });
const emptyUndo = savePad.command({ do: 'undo' });
check(!(canvasOnly & FX.BOOK) && !(emptyUndo & FX.BOOK), 'resize and empty undo are not book changes');
save.flush();
check(writes === 0, 'restoring and presenting a book does not rewrite it');

const sheetEdit = savePad.command({ do: 'new_sheet', kind: 'paper', name: 'Autosave fixture' });
check(sheetEdit & FX.BOOK, 'editing a sheet signals a book change');
save.change();
full = true;
save.flush();
save.flush();
check(slot === originalBook && writes === 0 && reports.length === 1 && /full/.test(reports[0].message),
  'quota failure retains the old copy, and repeated attempts report once');
full = false;
save.flush();
check(slot === savePad.book() && writes === 1 && reports.at(-1).message === '', 'pending book retries after quota clears');
const undo = savePad.command({ do: 'undo' });
const redo = savePad.command({ do: 'redo' });
check(undo & FX.BOOK && redo & FX.BOOK, 'undo and redo of an edit are book changes');

const staleTab = autosave();
staleTab.restore(load);
slot = originalBook;
staleTab.change();
staleTab.flush();
check(slot === originalBook && writes === 1 && /changed/.test(reports.at(-1).message),
  'a stale tab leaves the newer browser copy in place');

for (const unreadable of ['', '{"format":"ludwig.sketch/99"}']) {
  slot = unreadable;
  const recovering = autosave();
  recovering.restore(load);
  check(!recovering.change(), 'unreadable browser copy pauses autosave');
  recovering.flush();
  check(slot === unreadable && reports.at(-1).recovery === unreadable, 'the recovery download retains the raw bytes');
}
inaccessible = true;
const blocked = autosave();
blocked.restore(load);
check(!blocked.change() && /unavailable/.test(reports.at(-1).message), 'blocked storage leaves the file workflow available');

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
// Its region work, which it asks of the analysis module through two imports (docs/PLANE.md 11.4a).
const aBytes = readFileSync(new URL('../apps/pad/analysis.wasm', import.meta.url));
const analysis = new Analysis();
await analysis.load(aBytes);
const dPad = new Pad(await instantiate(dBytes, analysis), 7, 0);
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
// Fill one aperture with 1,000 parallel lines in scrambled order. Far ends
// keep the endpoint snap from hiding the intersection sweep's cost.
const dense = new Pad(await instantiate(dBytes, analysis), 12, 0);
dense.command({ do: 'resize', width: 1200, height: 800 });
const one = dense.call({ id: 'line', args: { refs: [[-100, 0], [100, 0]] } });
dense.commit(one);
const denseBook = JSON.parse(dense.book());
const sample = denseBook.sheets[0].items[0];
const [, , , sy] = dense.view();
denseBook.sheets[0].items = Array.from({ length: 1000 }, (_, i) => {
  const item = structuredClone(sample);
  const y = ((i * 37 % 1000) * 0.018 - 9) / sy;
  item.meta.id = `dense-${i}`;
  item.body.start[1] = item.body.spans[0].to[1] = y;
  return item;
});
dense.command({ do: 'load', book: JSON.stringify(denseBook) });
dense.command({ do: 'pick', tool: 'line' });
dense.scene();
const denseTimes = Array.from({ length: 150 }, (_, i) => {
  const start = performance.now();
  dense.input(1, 0, 1, 0, 600 + i % 3, 400, 0, 0, i * 16, 0);
  return performance.now() - start;
}).slice(20).sort((a, b) => a - b);
const denseP95 = denseTimes[Math.floor(0.95 * (denseTimes.length - 1))];
check(denseP95 <= BUDGET.inputP99Ms, `dense drafting hover p95 ${denseP95.toFixed(3)} ms`);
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
dPad.commit(proposal);
check(paths().length === 1004, 'the commit makes it');
const stale = dPad.call(ask([fx + 6, fy + 8]));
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

const translate = (id) => dPad.call({
  id,
  args: { items: [origin.meta.id], base: [fx, fy], target: [fx, fy + 5] },
});
const moved = translate('move');
const copied = translate('copy');
check(moved.base === copied.base && moved.proposal !== copied.proposal, 'same revision gives distinct candidates');
check(/superseded/.test(refusal(() => dPad.commit(moved))), 'cannot approve the wrong candidate');
check(moved.made.length === 0 && moved.changed[0].id === origin.meta.id
  && moved.changed[0].body.start[1] === fy + 5, 'move reports changed geometry under its original id');
check(copied.made.length === 1 && copied.made[0].id !== origin.meta.id, 'copy proposes a fresh id');
dPad.commit(copied);
check(live().length === 1004, 'copy preserves the original and adds one');
dPad.command({ do: 'undo' });
check(live().length === 1003, 'one undo removes the copy');

const rotated = dPad.call({ id: 'rotate', args: { items: [origin.meta.id], base: [fx, fy], degrees: 90 } });
const pathAfterTurn = rotated.changed[0].body;
const exact = origin.body.spans[0].to;
check(bits(pathAfterTurn.start) === bits([fx, fy]), 'the rotation keeps its pivot');
check(bits(pathAfterTurn.spans[0].to) === bits([fx - (exact[1] - fy), fy + (exact[0] - fx)]),
  'the proposed quarter turn uses an exact axis swap');
dPad.commit(rotated);
check(bits(live().find((i) => i.meta.id === origin.meta.id).body.spans[0].to) === bits(pathAfterTurn.spans[0].to),
  'the committed quarter turn matches the proposal');
dPad.command({ do: 'undo' });
check(bits(live().find((i) => i.meta.id === origin.meta.id).body.spans[0].to) === bits(exact), 'one undo restores the path');

const byId = (id) => live().find((i) => i.meta.id === id);
const mirror = (copy) => dPad.call({
  id: 'mirror',
  args: { items: [origin.meta.id], base: [fx, fy], target: [fx + 5, fy], copy },
});
const mirrored = mirror(false);
const flip = [exact[0], fy - (exact[1] - fy)];
check(mirrored.made.length === 0 && mirrored.changed[0].id === origin.meta.id
  && bits(mirrored.changed[0].body.spans[0].to) === bits(flip), 'mirror reflects a path in place');
dPad.commit(mirrored);
check(bits(byId(origin.meta.id).body.spans[0].to) === bits(flip), 'mirror replacement matches its proposal');
dPad.command({ do: 'undo' });
const twin = mirror(true);
dPad.commit(twin);
check(!twin.changed?.length && bits(byId(twin.made[0].id).body.spans[0].to) === bits(flip)
  && bits(byId(origin.meta.id).body.spans[0].to) === bits(exact), 'mirror copy keeps the original');
dPad.command({ do: 'undo' });
check(!byId(twin.made[0].id), 'one undo removes the mirrored copy');

const scaleArgs = { items: [origin.meta.id], base: [fx, fy], factor: 2 };
const scaled = dPad.call({ id: 'scale', args: scaleArgs });
const twice = [fx + (exact[0] - fx) * 2, fy + (exact[1] - fy) * 2];
check(bits(scaled.changed[0].body.start) === bits([fx, fy])
  && bits(scaled.changed[0].body.spans[0].to) === bits(twice), 'uniform scale keeps the pivot and doubles the vector');
dPad.commit(scaled);
check(bits(byId(origin.meta.id).body.spans[0].to) === bits(twice), 'scale commit matches its proposal');
dPad.command({ do: 'undo' });
check(bits(byId(origin.meta.id).body.spans[0].to) === bits(exact), 'one undo restores the unscaled path');
check(/uniform scale/.test(refusal(() => dPad.call({ id: 'scale', args: { ...scaleArgs, factor_y: 3 } }))),
  'scale refuses an axis-specific factor');

const circlePad = new Pad(await instantiate(dBytes, analysis), 12, 0);
const circleArgs = [{ center: [0, 0], radius: 5 }, { diameter: [[-5, 0], [5, 0]] }, { through: [[0, 5], [-5, 0], [5, 0]] }];
const circles = circleArgs.map((args) => circlePad.call({ id: 'circle', args, checks: [{ item: 0, length: 10 * Math.PI }] }));
check(circles.every((p) => p.ok && p.made[0].body.circle_radius === 5
  && bits(p.made[0].body) === bits(circles[0].made[0].body)), 'all circle calls produce the same exact body');
circlePad.commit(circles.at(-1));
const circleBook = circlePad.book();
circlePad.command({ do: 'undo' });
check(JSON.parse(circlePad.book()).sheets[0].items.every((i) => i.meta.deleted), 'circle is one undo step');
circlePad.command({ do: 'load', book: circleBook });
const circleItem = JSON.parse(circleBook).sheets[0].items[0];
const curve = { item: circleItem.meta.id };
const fromCircle = (on) => circlePad.call({ id: 'line', args: { refs: [on, [10, 0]] } });
check(fromCircle({ on: 'quadrant', curve, quarter: 0 }).made[0].length === 5, 'reopened circle provides quadrant snaps');
check(/does not resolve/.test(refusal(() => fromCircle({ on: 'end', curve, t: 0 }))), 'circle has no seam endpoint');

const tangentPad = new Pad(await instantiate(dBytes, analysis), 14, 0);
tangentPad.command({ do: 'resize', width: 1200, height: 800 });
const tangentLines = [[[-80, 0], [80, 0]], [[0, -80], [0, 80]]].map(refs => {
  const proposal = tangentPad.call({ id: 'line', args: { refs } });
  tangentPad.commit(proposal);
  return proposal.made[0].id;
});
const tangent = [[17, 1], [1, 17]].map((near, i) => ({ curve: { item: tangentLines[i] }, near }));
const radius = 17;
const ttr = tangentPad.call({
  id: 'circle', args: { tangent, radius }, checks: [{ item: 0, length: 2 * Math.PI * radius }],
});
check(ttr.ok && ttr.made[0].body.circle_radius === radius
  && bits(ttr.made[0].body.spans[0].center) === bits([radius, radius]), 'the typed picks choose the requested tangent branch');
const [ta, tb, tc, td, te, tf] = tangentPad.view();
let ttrTime = 0;
const ttrPoint = ([x, y], place) => {
  for (const phase of place ? [1, 0, 2] : [1]) {
    tangentPad.input(phase, 0, 1, 0, ta * x + tc * y + te, tb * x + td * y + tf, 0.5, 0, (ttrTime += 16), 0);
  }
  if (place) tangentPad.tick((ttrTime += 700));
};
tangentPad.command({ do: 'pick', tool: 'circle' });
for (let i = 0; i < 3; i++) tangentPad.command({ do: 'cycle' });
tangentPad.command({ do: 'text', text: String(radius) });
for (const pick of tangent) ttrPoint(pick.near, true);
ttrPoint([45, 50], false);
let ttrDraft = [];
decode(tangentPad.scene(), { ...ignore, draft: (sheet, ox, oy, parts) => (ttrDraft = parts) });
check(ttrDraft.length > 2, 'tangent circle previews its outline and contacts');
ttrPoint([45, 50], true);
const ttrItems = () => JSON.parse(tangentPad.book()).sheets[0].items.filter(i => !i.meta.deleted);
check(ttrItems().some(i => bits(i.body) === bits(ttr.made[0].body)), 'the pointer commits the exact typed circle');
tangentPad.command({ do: 'undo' });
check(ttrItems().length === 2, 'one undo removes the tangent circle alone');

const diagonal = tangentPad.call({ id: 'line', args: { refs: [[60, 0], [0, 60]] } });
tangentPad.commit(diagonal);
const three = [...tangent, { curve: { item: diagonal.made[0].id }, near: [29, 29] }];
const inscribed = tangentPad.call({ id: 'circle', args: { tangent: three } });
check(Math.abs(inscribed.made[0].body.circle_radius - 60 / (2 + Math.SQRT2)) < 1e-10,
  'the three finite edges give the triangle’s incircle');
tangentPad.command({ do: 'cycle' });
for (const pick of three.slice(0, 2)) ttrPoint(pick.near, true);
ttrPoint(three[2].near, false);
ttrDraft = [];
decode(tangentPad.scene(), { ...ignore, draft: (sheet, ox, oy, parts) => (ttrDraft = parts) });
check(ttrDraft.length === 4 && ttrDraft[0].kind === KIND.PATH && ttrDraft[0].spans.every(s => s.radius > 0),
  'the three-tangent preview is an analytic circle with three contact marks');
ttrPoint(three[2].near, true);
check(ttrItems().some(i => bits(i.body) === bits(inscribed.made[0].body)), 'the third pick commits the typed incircle');
tangentPad.command({ do: 'undo' });
check(ttrItems().length === 3, 'one undo removes only the three-tangent circle');

const arcPad = new Pad(await instantiate(dBytes, analysis), 13, 0);
const arcArgs = [
  { through: [[0, 0], [5, 5], [10, 0]] },
  { start: [0, 0], center: [5, 0], end: [10, 0], ccw: false },
  { start: [0, 0], end: [10, 0], radius: 5, side: 'left' },
];
const arcs = arcArgs.map(args => arcPad.call({ id: 'arc', args, checks: [{ item: 0, length: 5 * Math.PI }] }));
check(arcs.every(p => p.ok && bits(p.made[0].body) === bits(arcs[0].made[0].body)),
  'three arc constructions agree on an exact semicircle');
arcPad.commit(arcs.at(-1));
const arcBook = arcPad.book();
const savedArc = JSON.parse(arcBook).sheets[0].items[0];
arcPad.command({ do: 'undo' });
check(JSON.parse(arcPad.book()).sheets[0].items.every(i => i.meta.deleted), 'arc is one undo step');
arcPad.command({ do: 'load', book: arcBook });
const reopenedArc = arcPad.call({
  id: 'line', args: { refs: [{ on: 'end', curve: { item: savedArc.meta.id }, t: 1 }, [13, 4]] },
});
check(reopenedArc.made[0].length === 5, 'reopened arc provides its exact endpoint');
check(/half the chord/.test(refusal(() => arcPad.call({ id: 'arc', args: { ...arcArgs[2], radius: 4 } }))),
  'radius smaller than half the chord is refused');

const tangentChain = arcPad.call({
  id: 'polyline',
  args: { refs: [[-5, 0], [0, 0], [5, 5], [0, 10]], tangent_ends: [2, 3] },
  checks: [{ item: 0, length: 5 + 5 * Math.PI }],
});
check(tangentChain.ok && tangentChain.made[0].body.spans.length === 3,
  'a line and two tangent arcs make one exact polyline');
check(tangentChain.made[0].body.spans.slice(1).every(s => s.ccw && bits(s.center) === bits([0,5])),
  'successive tangent continuations share the expected centre');
check(/tangent_ends/.test(refusal(() => arcPad.call({
  id: 'polyline', args: { refs: [[-5, 0], [0, 0], [5, 5]], tangent_ends: [1] },
}))), 'a tangent arc needs a previous span');

const shapePad = new Pad(await instantiate(dBytes, analysis), 15, 0);
for (const [id, args, start, spans] of [
  ['rectangle', { corners: [[8530000, -6000000], [8530010, -5999993]] }, [8530000, -6000000], 4],
  ['rectangle', { side_height: [[0, 0], [4, 3], [0, 5]] }, [0, 0], 4],
  ['polygon', { sides: 8, vertex: [[-25, -25], [-15, -25]] }, [-15, -25], 8],
]) {
  const shape = shapePad.call({ id, args });
  const body = shape.made[0].body;
  check(bits(body.start) === bits(start) && bits(body.spans.at(-1).to) === bits(start) && body.spans.length === spans,
    `${id} makes one closed path in model millimetres`);
  shapePad.commit(shape);
}
check(/sides/.test(refusal(() => shapePad.call({
  id: 'polygon', args: { sides: 2, side_midpoint: [[0, 0], [10, 0]] },
}))), 'an invalid polygon count refuses');

const cutPad = new Pad(await instantiate(dBytes, analysis), 16, 0);
const fences = [[[-25, 0], [25, 0]], [[-10, -5], [-10, 5]], [[10, -5], [10, 5]], [[35, -5], [35, 5]]];
const cutIds = fences.map(refs => {
  const line = cutPad.call({ id: 'line', args: { refs } });
  cutPad.commit(line);
  return line.made[0].id;
});
const trim = cutPad.call({ id: 'trim', args: { pick: { curve: { item: cutIds[0] }, near: [0, 0] } } });
check(trim.changed[0].id === cutIds[0] && bits(trim.changed[0].body.spans[0].to) === bits([-10, 0])
  && bits(trim.made[0].body.start) === bits([10, 0]), 'trim splits the exact path and keeps the first id');
cutPad.commit(trim);
const savedCut = cutPad.book();
cutPad.command({ do: 'undo' });
const cutItems = () => JSON.parse(cutPad.book()).sheets[0].items.filter(i => !i.meta.deleted);
check(cutItems().length === 4 && cutItems()[0].body.spans[0].to[0] === 25, 'one undo restores the entire trim');
cutPad.command({ do: 'load', book: savedCut });
const extension = cutPad.call({
  id: 'extend',
  args: { pick: { curve: { item: trim.made[0].id }, near: [22, 0] }, boundaries: [{ item: cutIds[3] }] },
});
check(extension.made.length === 0 && bits(extension.changed[0].body.spans[0].to) === bits([35, 0]),
  'reopened trimmed span extends to the named finite boundary');
cutPad.commit(extension);
check(cutItems().find(i => i.meta.id === trim.made[0].id).body.spans[0].to[0] === 35, 'extend retains the path id');

const cornerPad = new Pad(await instantiate(dBytes, analysis), 17, 0);
const square = cornerPad.call({ id: 'rectangle', args: { corners: [[0, 0], [60, 30]] } });
cornerPad.commit(square);
const squareId = square.made[0].id;
const picks = [
  { curve: { item: squareId, span: 0 }, near: [40, 0] },
  { curve: { item: squareId, span: 1 }, near: [60, 15] },
];
const rounded = cornerPad.call({ id: 'fillet', args: { picks: picks.slice().reverse(), radius: 40 } });
const roundedSpans = rounded.changed[0].body.spans;
check(rounded.changed[0].id === squareId && roundedSpans.length === 4
  && bits(roundedSpans[0].to) === bits([30, 0]) && bits(roundedSpans[1].center) === bits([30, 30])
  && bits(roundedSpans[1].to) === bits([60, 30]), 'oversized fillet reaches the finite endpoint on the same closed path');
cornerPad.commit(rounded);
const savedCorner = cornerPad.book();
cornerPad.command({ do: 'undo' });
check(/setback/.test(refusal(() => cornerPad.call({ id: 'chamfer', args: { picks, setbacks: [5, 31] } }))),
  'undo restores the original sides and chamfer refuses to exceed them');
const bevel = cornerPad.call({ id: 'chamfer', args: { picks, setbacks: [5, 7] } });
check(bits(bevel.changed[0].body.spans[0].to) === bits([55, 0])
  && bits(bevel.changed[0].body.spans[1].to) === bits([60, 7]), 'chamfer uses the two setbacks in pick order');
cornerPad.command({ do: 'load', book: savedCorner });
const roundedSaved = JSON.parse(cornerPad.book()).sheets[0].items.find(i => i.meta.id === squareId);
check(bits(roundedSaved.body.spans[1].center) === bits([30, 30]), 'reopened fillet retains its analytic centre');

// Boundary in the page: the fixture's calls replayed give the native bridge's answer to the bit; a pick gives the
// call's paths; a hover over the arched frame stays inside the input budget.
const frame = JSON.parse(readFileSync(new URL('../fixtures/plane/boundary.json', import.meta.url), 'utf8'));
const unloaded = new Pad(await instantiate(dBytes, new Analysis()), frame.seed, 0);
check(/not loaded yet/.test(refusal(() => unloaded.call(frame.boundary))), 'a region before the analysis module loads');
const framePad = new Pad(await instantiate(dBytes, analysis), frame.seed, 0);
for (const c of frame.calls) framePad.commit(framePad.call(c));
const region = framePad.call(frame.boundary);
check(bits(region) === bits(frame.proposal), "the page's region of the arched frame is the native one to the bit");
framePad.command({ do: 'resize', width: 1200, height: 800 });
framePad.command({ do: 'pick', tool: 'boundary' });
const [va, vb, vc, vd, ve, vf] = framePad.view();
const [hx, hy] = [va * 50 + vc * 50 + ve, vb * 50 + vd * 50 + vf];
let fT = 0;
let fDraft = null;
const fLat = [];
const fAt = (phase, x, y) => {
  const a = performance.now();
  const fx = framePad.input(phase, 0, 1, 0, x, y, 0.5, 0, (fT += 8), 0);
  if (phase === 1) fLat.push(performance.now() - a);
  if (fx & FX.SCENE) decode(framePad.scene(), { ...ignore, draft: (sheet, ox, oy, parts) => (fDraft = parts) });
};
const fP99 = Math.min(
  ...[0, 1, 2].map((r) => {
    fLat.length = 0;
    for (let i = 0; i < 300; i++) fAt(1, hx + ((i * 3.7 + r) % 20), hy - ((i * 2.3) % 20));
    return [...fLat].sort((a, b) => a - b)[Math.floor(0.99 * (fLat.length - 1))];
  }),
);
check(fP99 <= BUDGET.inputP99Ms, `boundary hover p99 ${fP99.toFixed(3)} ms`);
fDraft = null;
fAt(1, hx, hy);
check(fDraft?.length > 0, 'a hover inside the frame shows its region');
fAt(0, hx, hy);
fAt(2, hx, hy);
const kept = JSON.parse(framePad.book()).sheets[0].items.slice(-2).map((i) => i.body);
check(bits(kept) === bits(region.made.map((m) => m.body)), 'boundary by hand in the page equals the call to the bit');

const coverPad = new Pad(await instantiate(bytes), 14, 0);
let visibleSheets;
const readSheets = () => decode(coverPad.scene(), {
  reset() {}, layers: list => { visibleSheets = list; }, remove() {}, upsert() {}, order() {}, draft() {},
});
const coverSheet = coverPad.chrome().sheet;
readSheets();
check(visibleSheets.length === 1 && visibleSheets[0].covers, 'full paper reports that it covers lower ink');
coverPad.command({ do: 'sheet_state', sheet: coverSheet, opacity: 1 - 1e-10 });
readSheets();
check(visibleSheets[0].opacity === 1 && !visibleSheets[0].covers,
  'cover decision remains exact when scene opacity rounds to full in f32');
coverPad.command({ do: 'new_sheet', kind: 'trace', name: 'Clear cover fixture' });
readSheets();
check(visibleSheets[1].trace && !visibleSheets[1].covers, 'trace never hides lower ink');

const gzip = gzipSync(bytes, { level: 9 }).length;
check(bytes.length <= BUDGET.rawBytes, `wasm ${bytes.length} B`);
check(gzip <= BUDGET.gzipBytes, `wasm gzip ${gzip} B`);
const dGzip = gzipSync(dBytes, { level: 9 }).length;
check(dGzip <= DRAFTING_GZIP, `drafting gzip ${dGzip} B`);
const aGzip = gzipSync(aBytes, { level: 9 }).length;
check(aGzip <= ANALYSIS_GZIP, `analysis gzip ${aGzip} B`);
// The arrangement's panic paths mark where it is linked: in the analysis module alone.
check(!dBytes.includes('plane/src/graph.rs') && aBytes.includes('plane/src/graph.rs'), 'the arrangement is linked once');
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
  drafting: { raw: dBytes.length, gzip: dGzip, gzipBudget: DRAFTING_GZIP, hoverP99: +dP99.toFixed(4), denseHoverP95: +denseP95.toFixed(4) },
  analysis: { raw: aBytes.length, gzip: aGzip, gzipBudget: ANALYSIS_GZIP, boundaryHoverP99: +fP99.toFixed(4) },
  budget: BUDGET,
  fails,
};
console.log(JSON.stringify(report, null, 2));
process.exit(fails.length ? 1 : 0);
