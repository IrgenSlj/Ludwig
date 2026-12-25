// The second module, the pad with Ludwig's 2D drafting tools, and the analysis module it asks for regions.

import { readFileSync } from 'node:fs';
import { performance } from 'node:perf_hooks';
import { instantiate, Analysis, Files, Modules, Pad, FX } from '../../apps/pad/wasm.js';
import { decode } from '../../apps/pad/scene.js';
import { calibration, mmPerPoint } from '../pdf-calibration.mjs';
import { BUDGET, check } from './common.mjs';
import { pad, bytes, book as strokes } from './pad.mjs';
import { aBytes, analysis, bits, dBytes, drafting, ignore, refusal } from './drafting-pad.mjs';

const dPad = await drafting(7, analysis);
const dLat = [];
let dT = 0;
let dDraft = null;
const dTake = () => decode(dPad.scene(), { ...ignore, draft: (sheet, ox, oy, parts) => (dDraft = parts) });
const dAt = (phase, x, y) => {
  const a = performance.now();
  if (dPad.input(phase, 0, 1, 0, x, y, 0.5, 0, (dT += 8), 0) & FX.SCENE) dTake();
  if (phase === 1) dLat.push(performance.now() - a);
};
const dPick = (x, y) => (dAt(1, x, y), dAt(0, x, y), dAt(2, x, y), dPad.tick((dT += 700)), dTake());
const paths = () => JSON.parse(dPad.book()).sheets[0].items.map((i) => i.body).filter((b) => b.kind === 'path');
dPad.command({ do: 'resize', width: 1200, height: 800 });
dTake();
check(pad.chrome().groups.every((g) => g.entries.every((e) => e.id !== 'polyline')), 'the pad has no exact polyline');
check(dPad.chrome().groups.find((g) => g.id === 'lines').entries.some((e) => e.id === 'polyline'), 'polyline on the rail');
dPad.command({ do: 'pick', tool: 'line' });
dPick(300, 300);
dPick(600, 300);
dPick(600, 500);
dPad.command({ do: 'cancel' });
dPad.command({ do: 'pick', tool: 'line' });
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
// A dimension placed over the same sheet: each move snaps and lays the dimension out at the pointer, a linear one
// between two line ends, then an angle at the end two lines share (docs/PLANE.md 12.5). Escape drops each.
const placing = (picks, tabs) => {
  dPad.command({ do: 'pick', tool: 'dimension' });
  dPick(...picks[0]);
  for (let i = 0; i < tabs; i++) dPad.command({ do: 'cycle' });
  for (const p of picks.slice(1)) dPick(...p);
  const p99 = Math.min(
    ...[0, 1, 2].map((r) => {
      dLat.length = 0;
      for (let i = 0; i < 300; i++) hover(r * 300 + i);
      return [...dLat].sort((a, b) => a - b)[Math.floor(0.99 * (dLat.length - 1))];
    }),
  );
  const drawn = dDraft?.length > 0;
  dPad.command({ do: 'cancel' });
  return [p99, drawn];
};
const [linearP99, linearDrawn] = placing([[40, 40], [96, 40]], 0);
const [angleP99, angleDrawn] = placing([[68, 49], [40, 40], [96, 40]], 2);
check(linearDrawn && angleDrawn, 'a dimension being placed is drawn at the pointer');
const dimP99 = Math.max(linearP99, angleP99);
check(dimP99 <= BUDGET.inputP99Ms, `dimension placing hover p99 ${dimP99.toFixed(3)} ms`);
check(paths().length === 1003 && !JSON.parse(dPad.book()).sheets[0].items.some((i) => i.body.kind === 'dimension'),
  'Escape leaves no dimension');
// Fill one aperture with 1,000 parallel lines in scrambled order. Far ends
// keep the endpoint snap from hiding the intersection sweep's cost.
const dense = await drafting(12, analysis);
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

// Boundary and the section hatch in the page: the fixture's calls replayed give the native bridge's answers to the
// bit; a pick gives the call's paths; a hover over the arched frame stays inside the input budget.
const frame = JSON.parse(readFileSync(new URL('../../fixtures/plane/boundary.json', import.meta.url), 'utf8'));
const unloaded = await drafting(frame.seed, new Analysis());
check(/not loaded yet/.test(refusal(() => unloaded.call(frame.boundary))), 'a region before the analysis module loads');
const early = unloaded.call({ id: 'line', args: { refs: [[0, 0], [10, 0]] } });
unloaded.commit(early);
check(/not loaded yet/.test(refusal(() => unloaded.call({ id: 'offset', args: { item: early.made[0].id, side: 'left', distance: 5 } }))),
  'an offset before the analysis module loads');
const framePad = await drafting(frame.seed, analysis);
for (const c of frame.calls) framePad.commit(framePad.call(c));
const region = framePad.call(frame.boundary);
check(bits(region) === bits(frame.proposal), "the page's region of the arched frame is the native one to the bit");
const hatched = framePad.call(frame.hatch);
check(bits(hatched) === bits(frame.hatched), "the page's section hatch of the arched frame is the native one to the bit");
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
// The scene sends a draft only when it changes: off the frame first, then back in.
fAt(1, 2, 2);
fDraft = null;
fAt(1, hx, hy);
check(fDraft?.length > 0, 'a hover inside the frame shows its region');
fAt(0, hx, hy);
fAt(2, hx, hy);
const kept = JSON.parse(framePad.book()).sheets[0].items.slice(-2).map((i) => i.body);
check(bits(kept) === bits(region.made.map((m) => m.body)), 'boundary by hand in the page equals the call to the bit');
// The section hatch's hover lays the whole face's hatch on each move: at the fit, in the band and in the opening, then
// with the opening forty times the screen (docs/PLANE.md 11.5).
framePad.command({ do: 'pick', tool: 'hatch' });
const hoverP99 = (x, y) =>
  Math.min(
    ...[0, 1, 2].map((r) => {
      fLat.length = 0;
      for (let i = 0; i < 300; i++) fAt(1, x + ((i * 3.7 + r) % 20), y - ((i * 2.3) % 20));
      return [...fLat].sort((a, b) => a - b)[Math.floor(0.99 * (fLat.length - 1))];
    }),
  );
const hBand = hoverP99(hx, hy);
const [ox, oy] = [va * 600 + vc * 800 + ve, vb * 600 + vd * 800 + vf];
const hOpening = hoverP99(ox, oy);
framePad.command({ do: 'zoom', k: 40 });
const hNear = hoverP99(600, 400);
const hP99 = Math.max(hBand, hOpening, hNear);
check(hP99 <= BUDGET.inputP99Ms, `section hatch hover p99 ${hP99.toFixed(3)} ms`);

// The material key (N5a): once the style names a material, a pick in the face lays the call's hatch in it.
const keyPad = await drafting(frame.seed, analysis);
for (const c of frame.calls) keyPad.commit(keyPad.call(c));
keyPad.command({ do: 'resize', width: 1200, height: 800 });
const metal = keyPad.call({ id: 'hatch', args: { ...frame.hatch.args, material: 'LW-METAL' } });
keyPad.command({ do: 'style', material: 'LW-METAL' });
keyPad.command({ do: 'pick', tool: 'hatch' });
const [ka, kb, kc, kd, ke, kf] = keyPad.view();
const [kx, ky] = [ka * 50 + kc * 50 + ke, kb * 50 + kd * 50 + kf];
for (const phase of [0, 2]) keyPad.input(phase, 0, 1, 0, kx, ky, 0.5, 0, (fT += 8), 0);
const laid = JSON.parse(keyPad.book()).sheets[0].items.at(-1).body;
check(laid.section?.material === 'LW-METAL' && bits(laid) === bits(metal.made[0].body),
  "a pick after the material key lays the call's hatch in that material");


// The page's first Design (N6): the pad alone refuses Design; moved into the drafting module as the page moves it, with
// its book and settings, it opens in Design with the sheet's items, and Sketch is a tap away there.
const keys = (p) => p.chrome().modes.map((m) => `${m.id}:${m.state}${m.on ? '*' : ''}`).join(' ');
const counts = (p) => JSON.parse(p.book()).sheets.map((s) => s.items.length).join();
const lone = new Pad(await instantiate(bytes), 5, 0);
lone.command({ do: 'resize', width: 1200, height: 800 });
lone.command({ do: 'load', book: strokes });
check(keys(lone) === 'sketch:ready* design:load art:load', `the pad alone: ${keys(lone)}`);
check(/not ready/.test(refusal(() => lone.command({ do: 'mode', mode: 'design' }))), 'the pad alone refuses Design');
const before = counts(lone);
const carried = lone.book();
const settings = { ...lone.chrome().prefs, mode: 'design' };
lone.swap(await instantiate(dBytes, new Modules(analysis.serve)), 5, 0);
lone.command({ do: 'resize', width: 1200, height: 800 });
lone.command({ do: 'load', book: carried });
lone.command({ do: 'prefs', prefs: settings });
check(keys(lone) === 'sketch:ready design:ready* art:ready', `moved into the drafting module: ${keys(lone)}`);
check(counts(lone) === before && before !== '0', `the sheet's items carry over: ${counts(lone)} of ${before}`);
lone.command({ do: 'mode', mode: 'sketch' });
check(lone.chrome().groups.some((g) => g.id === 'draw'), 'Sketch is a tap away in the drafting module');
const ludwig = await drafting(6, analysis);
ludwig.command({ do: 'program', program: 'ludwig' });
check(keys(ludwig) === 'design:ready* 3d:ready' && ludwig.chrome().launch?.id === 'pad',
  `Ludwig: a switch of 2D and 3D, the launch key opens the pad: ${keys(ludwig)}`);

// N11. Use the sheet controls and pointer for the arched A4, then reopen its saved book before issue.
const acceptance = await drafting(59, analysis);
acceptance.command({ do: 'program', program: 'ludwig' });
acceptance.command({ do: 'resize', width: 900, height: 700 });
acceptance.command({ do: 'calibrate', px_per_mm: 4 });
acceptance.command({ do: 'home' });
// Ludwig opens in the modelling space (M1); this sheet is a page to scale.
acceptance.command({ do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
acceptance.command({ do: 'look', sheet: acceptance.chrome().sheet, format: 'A4', landscape: false });
acceptance.command({ do: 'scale', sheet: acceptance.chrome().sheet, n: 50 });
// The page opened fitted; at its printed size 4 px are 1 mm, so each click is on a round number.
acceptance.command({ do: 'home' });
let acceptanceTime = 0;
const gesture = (tool, points) => {
  acceptance.command({ do: 'pick', tool });
  for (const [x, y] of points) {
    const [a, b, c, d, e, f] = acceptance.view();
    for (const phase of [1, 0, 2]) {
      acceptance.input(phase, 0, 1, 0, a*x + c*y + e, b*x + d*y + f, 0.5, 0, acceptanceTime += 8, 0);
    }
    acceptance.tick(acceptanceTime += 700);
  }
};
gesture('polyline', [[90, 160], [90, 140], [110, 140]]);
gesture('line', [[110, 160], [110, 134]]);
acceptance.command({ do: 'cancel' });
gesture('arc', [[110, 160], [100, 170], [90, 160]]);
gesture('circle', [[100, 150], [104, 150]]);
gesture('dimension', [[100, 140], [90, 140], [100, 130]]);
gesture('trim', [[110, 136]]);

const reopenedArch = await drafting(60, analysis);
reopenedArch.command({ do: 'load', book: acceptance.book() });
const archItems = JSON.parse(reopenedArch.book()).sheets.at(-1).items.filter(i => !i.meta.deleted);
const archDimension = archItems.find(i => i.body.kind === 'dimension')?.body;
check(archItems.length === 5 && bits(archItems[1].body.spans[0].to) === bits([110, 140]),
  'N11: one trim closes the right edge');
check(bits(archDimension?.a) === bits([100, 140]) && archDimension?.a_on?.curve.item === archItems[0].meta.id
  && archDimension?.a_on?.curve.span === 1 && archDimension.text === '500', 'N11: the saved bottom midpoint still measures 500 mm');
const rims = reopenedArch.call({ id: 'boundary', args: { at: [107, 150] } }).made;
check(rims.length === 2 && Math.abs(rims[0].length - (60 + 10 * Math.PI)) < 1e-8
  && Math.abs(rims[1].length - 8 * Math.PI) < 1e-8, 'N11: the reopened arch and hole have exact perimeters');
const files = new Files(readFileSync(new URL('../../apps/pad/files.wasm', import.meta.url)));
const issued = await files.write('pdf', reopenedArch.chrome().sheet, reopenedArch.book());
const issue = new TextDecoder().decode(issued.bytes);
const viewport = calibration(issue);
check(viewport && Math.abs(20 * viewport.modelMmPerPaperMm - 1000) < 1e-9
  && Math.abs(viewport.bbox[2] * mmPerPoint - 210) < 1e-9
  && Math.abs(viewport.bbox[3] * mmPerPoint - 297) < 1e-9, 'N11: the issued A4 PDF measures 20 paper mm as 1,000 model mm');

export { dBytes, aBytes, dP99, dimP99, denseP95, fP99, hP99 };
