// The second module, the pad with Ludwig's 2D drafting tools, and the analysis module it asks for regions.

import { readFileSync } from 'node:fs';
import { performance } from 'node:perf_hooks';
import { instantiate, Analysis, Files, Modules, Pad, FX } from '../../apps/pad/wasm.js';
import { decode, KIND } from '../../apps/pad/scene.js';
import { calibration, mmPerPoint } from '../pdf-calibration.mjs';
import { BUDGET, check } from './common.mjs';
import { pad, bytes, book as strokes } from './pad.mjs';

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
const dPad = await drafting(7, analysis);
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

const circlePad = await drafting(12, analysis);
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

const tangentPad = await drafting(14, analysis);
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

const arcPad = await drafting(13, analysis);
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

const shapePad = await drafting(15, analysis);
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

const cutPad = await drafting(16, analysis);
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

const dimensionPad = await drafting(33, analysis);
const draw = (id, args) => {
  const proposal = dimensionPad.call({ id, args });
  dimensionPad.commit(proposal);
  return proposal.made[0].id;
};
const rectangle = draw('rectangle', { corners: [[20, 20], [40, 40]] });
const across = draw('line', { refs: [[30, 30], [50, 30]] });
const midpoint = span => ({ on: 'middle', curve: { item: rectangle, span } });
const keptDimension = draw('dimension', { a: midpoint(0), b: [35, 10], line: [30, 5], text: '11' });
const lost = draw('dimension', { a: midpoint(1), b: [50, 25], line: [35, 10], text: '11' });
const split = draw('line', { refs: [[30, 25], [50, 25]] });
const right = dimensionPad.call({
  id: 'trim', args: { pick: { curve: { item: rectangle, span: 1 }, near: [40, 27] },
    boundaries: [{ item: across }, { item: split }] },
});
const change = id => right.changed.find(c => c.id === id)?.body;
check(change(rectangle)?.names?.join() === '4,2,3,0,5' && !change(keptDimension),
  'trim keeps the names of the untouched edges, so their dimension does not change');
check(bits(change(lost)?.a) === bits([40, 30]) && change(lost)?.unresolved === true,
  'trim reports the split dimension at its last point');
dimensionPad.commit(right);
dimensionPad.command({ do: 'load', book: dimensionPad.book() });
const held = id => JSON.parse(dimensionPad.book()).sheets[0].items.find(i => i.meta.id === id);
const still = held(keptDimension)?.body;
check(bits(still?.a) === bits([30, 20]) && still.a_on.curve.item === rectangle && !still.a_on.curve.span && !still.unresolved,
  'after a reopen the dimension is still on the untouched edge');
const reopened = held(lost);
check(reopened?.body.unresolved === true && !reopened.body.a_on, 'an unresolved dimension survives reopen');

const cornerPad = await drafting(17, analysis);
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

const offsetPad = await drafting(19, analysis);
const slab = offsetPad.call({ id: 'rectangle', args: { corners: [[0, 0], [60, 30]] } });
offsetPad.commit(slab);
const slabId = slab.made[0].id;
const offset = (side, distance, join) => offsetPad.call({ id: 'offset', args: { item: slabId, side, distance, join } });
const [grown, shrunk] = ['left', 'right'].map(side => offset(side, 5, 'round').made).sort((a, b) => b[0].length - a[0].length);
check(grown.length === 1 && Math.abs(grown[0].length - (180 + 10 * Math.PI)) < 1e-9
  && shrunk.length === 1 && Math.abs(shrunk[0].length - 140) < 1e-9, 'offset rounds the outer corners and keeps the inner ones sharp');
const inward = Math.abs(offset('left', 5, 'miter').made[0].length - 140) < 1e-9 ? 'left' : 'right';
check(/nothing is left/.test(refusal(() => offset(inward, 15, 'miter'))), 'an offset by half the width is refused as a collapse');
offsetPad.commit(offset(inward, 5, 'miter'));
const offsetBook = offsetPad.book();
const offsetItems = () => JSON.parse(offsetPad.book()).sheets[0].items.filter(i => !i.meta.deleted).length;
offsetPad.command({ do: 'undo' });
const undone = offsetItems();
offsetPad.command({ do: 'load', book: offsetBook });
check(undone === 1 && offsetItems() === 2, 'one undo takes the offset back, and it reopens');

const edgePad = await drafting(23, analysis);
const jambs = edgePad.call({ id: 'rectangle', args: { corners: [[110, 200], [1090, 1380]] } });
edgePad.commit(jambs);
const jambsId = jambs.made[0].id;
const sides = [1, 3].map(span => ({ item: jambsId, span }));
const edgesX = () => JSON.parse(edgePad.book()).sheets[0].items.find(i => i.meta.id === jambsId).body.spans.map(s => s.to[0]);
edgePad.commit(edgePad.call({ id: 'move_edge', args: { edges: sides, by: 10 } }));
check(edgesX().join() === '1100,1100,100,100', 'both jambs go out by 10: 980 becomes 1,000 about the centre');
edgePad.command({ do: 'undo' });
check(edgesX().join() === '1090,1090,110,110', 'one undo brings both jambs back');
check(/edge 0: would fold over/.test(refusal(() => edgePad.call({ id: 'move_edge', args: { edges: sides.slice(0, 1), by: -980 } }))),
  'an edge moved onto the other jamb is refused by its name');

const bookPad = await drafting(24, analysis);
const pageId = bookPad.chrome().sheet;
bookPad.command({ do: 'new_figure', name: 'Flat frame' });
const figureId = bookPad.chrome().sheet;
for (const corners of [[[0, 0], [1200, 1450]], [[110, 200], [1090, 1380]]]) bookPad.commit(bookPad.call({ id: 'rectangle', args: { corners } }));
bookPad.command({ do: 'select', sheet: pageId });
for (const [scale, middle] of [[50, [32, 34.5]], [10, [130, 180]]]) {
  bookPad.commit(bookPad.call({ id: 'place_view', args: { figure: figureId, scale, middle } }));
}
const placedViews = () => JSON.parse(bookPad.book()).sheets.find(s => s.head.meta.id === pageId).items.filter(i => !i.meta.deleted);
check(placedViews().map(i => [i.body.of, i.body.scale, ...i.place.slice(2)].join()).join(' ') === `${figureId},50,20,20 ${figureId},10,70,107.5`,
  'one figure stands on the page at 1:50 and at 1:10, its middle where it was put');
bookPad.command({ do: 'undo' });
check(placedViews().length === 1, 'one undo takes a view and its place');
bookPad.command({ do: 'redo' });
const openingId = JSON.parse(bookPad.book()).sheets.find(s => s.head.meta.id === figureId).items[1].meta.id;
const jambEnd = t => ({ on: 'end', curve: { item: openingId, span: 0 }, t });
for (const [i, line] of [[0, [32, 15]], [1, [130, 100]]]) {
  bookPad.commit(bookPad.call({ id: 'dimension', args: { view: placedViews()[i].meta.id, a: jambEnd(0), b: jambEnd(1), line, along: 0 } }));
}
const widths = () => placedViews().filter(i => i.body.kind === 'dimension').map(i => i.body.text).join();
check(widths() === '980,980', 'the opening measures 980 through either view');
bookPad.commit(bookPad.call({ id: 'move_edge', args: { view: placedViews()[1].meta.id, by: 10,
  edges: [1, 3].map(span => ({ item: openingId, span })) } }));
check(widths() === '1000,1000', 'widened through one view, it measures 1,000 through both');
bookPad.command({ do: 'select', sheet: figureId });
const outlineId = JSON.parse(bookPad.book()).sheets.find(s => s.head.meta.id === figureId).items[0].meta.id;
const part = bookPad.call({ id: 'extrude', args: { outline: outlineId, depth: 90 } });
check(part.parts?.[0].holes.join() === openingId, 'the frame extruded has the opening as its hole');
bookPad.commit(part);
check(JSON.parse(bookPad.book()).parts.length === 1, 'the book keeps the part');

for (let order = 0; order < 8; order++) {
  const near = await drafting(18, analysis);
  const ends = [[10, 0], [-10, 0]];
  const diameter = [[10 - 0.8e-6, 0], [-10 - 0.8e-6, 0]];
  if (order & 1) ends.reverse();
  if (order & 2) diameter.reverse();
  const calls = [
    { id: 'arc', args: { center: [0, 0], start: ends[0], end: ends[1], ccw: !(order & 1) } },
    { id: 'line', args: { refs: diameter } },
  ];
  if (order & 4) calls.reverse();
  for (const call of calls) near.commit(near.call(call));
  const before = near.book();
  const why = refusal(() => near.call({ id: 'boundary', args: { at: [0, 5] } }));
  check(why?.endsWith('the region loop fails at (-10.0000008, 0.0) because an arc end is off its circle'),
    `the analysis module reports the arc error in order ${order}: ${why}`);
  check(near.book() === before, 'a refused region keeps the book');
  near.commit(near.call({ id: 'line', args: { refs: [[40, 0], [42, 0]] } }));
  check(JSON.parse(near.book()).sheets[0].items.length === 3, 'the drafting module can still commit');
}

const wired = await drafting(19, analysis);
for (const call of [
  { id: 'rectangle', args: { corners: [[0, 0], [10, 10]] } },
  { id: 'line', args: { refs: [[10, 5], [7, 5]] } },
  { id: 'line', args: { refs: [[2, 2], [4, 3]] } },
]) wired.commit(wired.call(call));
const wiredRim = wired.call({ id: 'boundary', args: { at: [1, 1] } });
check(wiredRim.made.length === 1 && wiredRim.made[0].length === 40, 'only the square contributes to its boundary length');
const wiredHatch = wired.call({ id: 'hatch', args: { at: [1, 1], material: 'LW-RC' } });
check(wiredHatch.made.length === 1 && !wiredHatch.made[0].body.holes?.length, 'loose strokes create no hatch hole');
const wiredCircle = wired.call({ id: 'circle', args: { center: [7, 7], radius: 1 } });
wired.commit(wiredCircle);
const wiredWithHole = wired.call({ id: 'boundary', args: { at: [1, 1] } });
check(wiredWithHole.made.length === 2, 'the boundary sees a new hole after a drawing edit');
wired.command({ do: 'undo' });
const wiredUndone = wired.call({ id: 'boundary', args: { at: [1, 1] } });
check(wiredUndone.made.length === 1 && bits(wiredUndone.made[0].body) === bits(wiredRim.made[0].body),
  'the boundary sees the exact original loop after undo');

// Boundary and the section hatch in the page: the fixture's calls replayed give the native bridge's answers to the
// bit; a pick gives the call's paths; a hover over the arched frame stays inside the input budget.
const frame = JSON.parse(readFileSync(new URL('../../fixtures/plane/boundary.json', import.meta.url), 'utf8'));
const unloaded = await drafting(frame.seed, new Analysis());
check(/not loaded yet/.test(refusal(() => unloaded.call(frame.boundary))), 'a region before the analysis module loads');
// Array: every copy from the original, by rows and columns and round a centre, one undo, reopened.
const arrayPad = await drafting(21, analysis);
const tile = arrayPad.call({ id: 'rectangle', args: { corners: [[0, 0], [30, 20]] } });
arrayPad.commit(tile);
const tileId = tile.made[0].id;
const array = args => arrayPad.call({ id: 'array', args: { items: [tileId], ...args } });
const arrayGrid = array({ columns: 4, rows: 3, spacing: [40, -25] });
check(/lie on each other/.test(refusal(() => array({ columns: 2, rows: 2, spacing: [40, 0] }))), 'rows without a spacing are refused');
const arrayRing = array({ base: [100, 0], count: 4 });
check(arrayGrid.made.length === 11 && arrayGrid.made.every(m => m.length === 100), 'an array of four columns by three rows makes eleven copies');
check(arrayRing.made.length === 3, 'an array of four places round a centre makes three copies');
arrayPad.commit(arrayRing);
const arrayItems = () => JSON.parse(arrayPad.book()).sheets[0].items.filter(i => !i.meta.deleted);
const arrayStarts = arrayItems().slice(1).map(i => i.body.start.join());
check(arrayStarts.join(' ') === '100,-100 200,0 100,100', 'copies on quarter turns are exact');
const arrayBook = arrayPad.book();
arrayPad.command({ do: 'undo' });
const arrayUndone = arrayItems().length;
arrayPad.command({ do: 'load', book: arrayBook });
check(arrayUndone === 1 && arrayItems().length === 4, 'one undo takes the array back, and it reopens');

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

export { analysis, drafting, dBytes, aBytes, dP99, dimP99, denseP95, fP99, hP99 };
