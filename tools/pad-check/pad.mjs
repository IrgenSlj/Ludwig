// The pad's module: the save policy, 1000 strokes against the input and load budgets, paper, scale and instruments.

import { readFileSync } from 'node:fs';
import { performance } from 'node:perf_hooks';
import { instantiate, Pad, FX } from '../../apps/pad/wasm.js';
import { decode, KIND } from '../../apps/pad/scene.js';
import { BookAutosave } from '../../apps/pad/autosave.js';
import { BUDGET, check } from './common.mjs';

export const bytes = readFileSync(new URL('../../apps/pad/pad.wasm', import.meta.url));
export const pad = new Pad(await instantiate(bytes), 7, 0);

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

// A line over two papers: while it is drawn the page hears of the draft on each, and the next draft replaces both.
const crossPad = new Pad(await instantiate(bytes), 15, 0);
crossPad.command({ do: 'resize', width: 800, height: 600 });
const under = crossPad.chrome().sheet;
crossPad.command({ do: 'new_sheet', kind: 'paper', name: 'Crossed fixture' });
crossPad.command({ do: 'look', sheet: crossPad.chrome().sheet, format: 'A4' });
crossPad.command({ do: 'home' });
crossPad.command({ do: 'zoom', k: 0.5 });
crossPad.command({ do: 'select', sheet: under });
crossPad.command({ do: 'pick', tool: 'line' });
let drafts = [];
const readDraft = () => decode(crossPad.scene(), {
  reset() {}, layers() {}, remove() {}, upsert() {}, order() {},
  draft: (sheet, ox, oy, parts) => { drafts = [[sheet, parts.length]]; },
  aside: (sheet, ox, oy, parts) => drafts.push([sheet, parts.length]),
});
const press = (phase, x, at) => crossPad.input(phase, 1, 1, 0, x, 300, 0.5, 0, at, 0);
press(0, 5, 10);
press(2, 5, 20);
crossPad.tick(1000);
press(1, 400, 1010);
readDraft();
check(drafts.length === 2 && drafts[0][0] !== drafts[1][0] && drafts.every(([, n]) => n > 0), `a line's draft lies on both papers: ${JSON.stringify(drafts)}`);
crossPad.command({ do: 'cancel' });
readDraft();
check(drafts.length === 1 && drafts[0][1] === 0, 'dropping the line clears both papers');

// The pen across the same two papers, the upper one torn: a long scribble over its edges stays inside the input budget,
// and each paper keeps its stretches.
crossPad.command({ do: 'look', sheet: crossPad.chrome().sheets.at(-1).id, edge: 'torn' });
crossPad.command({ do: 'pick', tool: 'pencil' });
const crossMs = [];
let crossT = 2000;
const cross = (phase, x, y) => {
  const a = performance.now();
  if (crossPad.input(phase, 2, 1, 0, x, y, 0.5, 0, crossT += 4, 0) & FX.SCENE) readDraft();
  crossMs.push(performance.now() - a);
};
cross(0, 60, 300);
for (let i = 1; i <= 2000; i++) cross(1, 400 - 340 * Math.cos(i / 40), 300 + 200 * Math.sin(i / 170));
const shownOn = new Set(drafts.map(([sheet]) => sheet));
cross(2, 60, 300);
export const crossP99 = crossMs.toSorted((a, b) => a - b)[Math.floor(crossMs.length * 0.99)];
export const crossKeep = crossMs.at(-1);
check(shownOn.size === 2 && drafts.length === 1 && drafts[0][1] === 0, 'a stroke is shown on both papers, then kept');
check(crossP99 < BUDGET.inputP99Ms, `a stroke across papers: input p99 ${crossP99} ms`);

// The issued page (docs/PLANE.md 14.4, 14.5): the module's SVG and PDF of a paper sheet are the CLI's, byte for byte;
// a sheet with no paper size has neither, and says why.
const golden = (name) => readFileSync(new URL(`../../crates/sketchbook/tests/golden/${name}`, import.meta.url), 'utf8');
export const pageCheck = (made) => {
  made.command({ do: 'load', book: golden('page-a4-book.json') });
  for (const kind of ['svg', 'pdf']) {
    check(new TextDecoder().decode(made.page(kind)) === golden(`page-a4.${kind}`), `the module writes the A4's ${kind} as the CLI does`);
  }
  const scaled = JSON.parse(made.book());
  const line = scaled.sheets[0].items.find(i => i.meta.id === 'line');
  line.body.start = [0, 0];
  line.body.spans[0].to = [1, 0];
  line.place = [0.0000005, 0, 209.999998, 297];
  made.command({ do: 'load', book: JSON.stringify(scaled) });
  for (const kind of ['svg', 'pdf']) {
    let why = '';
    try {
      made.page(kind);
    } catch (e) {
      why = e.message;
    }
    check(/line.*paper resolution/.test(why), `the module refuses the tiny placed line in ${kind}: ${why}`);
  }
  made.command({ do: 'new_sheet', kind: 'trace', name: 'No page' });
  let why = '';
  try {
    made.page('pdf');
  } catch (e) {
    why = e.message;
  }
  check(/no paper size/.test(why), `an endless sheet is no page: ${why}`);
};
pageCheck(new Pad(await instantiate(bytes), 9, 0));

export { lat, p, STROKES, book, loadMs };
