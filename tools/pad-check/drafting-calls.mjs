// The drafting rows by call, one after the other: circles to arrays, each made, committed, undone and reopened.

import { decode, KIND } from '../../apps/pad/scene.js';
import { check } from './common.mjs';
import { analysis, bits, drafting, ignore, refusal } from './drafting-pad.mjs';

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
