// The set-ups of the window (W3): how many views it shows, how they lie and what each shows. No page here, only the
// arithmetic of it. A part is what one view shows: `{ sheet }`, a sheet's id; `{ place }`, a place 3D is looked at from,
// by its number in the session's table of views; `{ kept }`, a kept view's name; or `{ live: true }`, what the person shares from another
// tab or window, in one part at most and never alone. Each of a sheet or of 3D may say its `dress`, what the solids look like there. A set-up is `{ shape, x, y, parts, worked }`: where its upright and its level line lie, as shares of the window, and
// the part that is drawn in, none (-1) where all are 3D; `own` is its name where a person made it. Of four parts, one of the two lines may be in two pieces, each where it was
// dragged to: `below` is the upright line under the level one, `right` the level line right of the upright one.

import { renewed } from './looks.js';

/** Each shape: its name, how many parts it has, and which lines part them with the share they start at. */
export const SHAPES = {
  one: { name: 'One view', count: 1 },
  beside: { name: 'Two, side by side', count: 2, x: 0.5 },
  above: { name: 'Two, stacked', count: 2, y: 0.5 },
  three: { name: 'Three, one large', count: 3, x: 2 / 3, y: 0.5 },
  four: { name: 'Four', count: 4, x: 0.5, y: 0.5 },
};

/** What a view of 3D is called once it was turned: two of the places, by their numbers in the table of views (`ludwig_book::views`). */
export const [AXONOMETRIC, PERSPECTIVE] = [3, 4];
/** Those of the table that 3D is looked at from; the one of a number; and their names, as a refusal lists them. */
export const places = (views) => views.filter((v) => v.place !== undefined);
export const placed = (views, n) => views.find((v) => v.place === n);
export const offered = (views, kept) => [...places(views).map((v) => v.name), ...kept].join(', ');

/** No part gets narrower or lower than this, px. */
const LEAST = 160;
/** Two pieces of a line this near each other, px, are one line again. */
const CATCH = 8;

export const flat = (part) => part.sheet !== undefined;
/** A part that looks at the solids. */
export const inSpace = (part) => !flat(part) && !part.live;

/** Whether 3D lies beside a drawing. */
export const mixed = ({ parts }) => parts.some(flat) && parts.some(inSpace);

/** What a key and a list call a sheet: one that holds nothing but what solids are made from is no drawing, and says so. */
export const titled = (sh) => (sh?.outlines ? `Outlines · ${sh.name}` : sh?.name ?? '');

/** What the lists of views offer of the project's sheets: the views of the building and the pages, no trace and no block. */
export const drawings = (sheets) => sheets.filter((sh) => sh.seen || (sh.page && sh.kind === 'paper'));

/** The views of a kind that every project has (V395), a sheet each once it was asked for. */
export const standing = (views, sheets, seen) => views.filter((v) => v.stands && v.seen === seen).map((v) => drawingOf(v, sheets) ?? { name: v.name, view: v });
export const drawingOf = ({ stands, seen }, sheets) => sheets.find((sh) => sh.stands === stands && sh.seen === seen);

const within = (px, all) => Math.max(Math.min(LEAST, all / 2), Math.min(Math.max(all - LEAST, all / 2), px));

/** Where the lines lie in a window of `w` by `h`, px; a line in one piece lies the same on both sides of the other. */
function lines({ x = 1, y = 1, below = x, right = y }, w, h) {
  const at = (share, all) => Math.round(within(share * all, all));
  return { x: at(x, w), below: at(below, w), y: at(y, h), right: at(right, h) };
}

/** The parts' boxes, `[x, y, width, height]` in px, in order: from the left, then from the top. */
export function boxes(setup, w, h) {
  const { x, below, y, right } = lines(setup, w, h);
  return {
    one: () => [[0, 0, w, h]],
    beside: () => [[0, 0, x, h], [x, 0, w - x, h]],
    above: () => [[0, 0, w, y], [0, y, w, h - y]],
    three: () => [[0, 0, x, h], [x, 0, w - x, y], [x, y, w - x, h - y]],
    four: () => [[0, 0, x, y], [x, 0, w - x, right], [0, y, below, h - y], [below, right, w - below, h - right]],
  }[setup.shape]();
}

/** What can be dragged between them, by its name: each a box without a thickness, or none. Of four parts a line moves in two pieces
 * while the other one is whole, and `both` is where the two cross. */
export function edges(setup, w, h) {
  const { x, below, y, right } = lines(setup, w, h);
  const has = SHAPES[setup.shape];
  const four = setup.shape === 'four';
  const [rows, columns] = [setup.below !== undefined, setup.right !== undefined];
  const from = setup.shape === 'three' ? x : 0;
  return {
    x: has.x && [x, 0, 0, four && !columns ? y : h],
    below: four && !columns && [below, y, 0, h - y],
    y: has.y && [from, y, (four && !rows ? x : w) - from, 0],
    right: four && !rows && [x, right, w - x, 0],
    both: four && !rows && !columns && [x, y, 0, 0],
  };
}

/** The set-up with one of its edges dragged by `[dx, dy]` px in a window of `w` by `h`: a piece of a line goes its own way, and near
 * the other piece it is one line with it again. */
export function dragged(setup, of, [dx, dy], w, h) {
  const at = lines(setup, w, h);
  const upright = of === 'x' || of === 'below';
  const to = (line, by, all) => within(at[line] + by, all) / all;
  if (of === 'both') return { ...setup, x: to('x', dx, w), y: to('y', dy, h) };
  const share = upright ? to(of, dx, w) : to(of, dy, h);
  const [first, second, crossing] = upright ? ['x', 'below', 'right'] : ['y', 'right', 'below'];
  if (setup.shape !== 'four' || setup[crossing] !== undefined) return { ...setup, [first]: share };
  const other = of === first ? setup[second] ?? setup[first] : setup[first];
  if (Math.abs(share - other) * (upright ? w : h) < CATCH) return { ...setup, [first]: other, [second]: undefined };
  return of === first ? { ...setup, [first]: share, [second]: other } : { ...setup, [second]: share };
}

/** The set-up with an edge put back: a piece in line with the other piece, a whole line where its shape has it. */
export function straightened(setup, of) {
  const { x, y } = SHAPES[setup.shape];
  if (of === 'both') return { ...setup, x, y, below: undefined, right: undefined };
  const [first, second, home] = of === 'x' || of === 'below' ? ['x', 'below', x] : ['y', 'right', y];
  const line = setup[second] === undefined ? home : of === first ? setup[second] : setup[first];
  return { ...setup, [first]: line, [second]: undefined };
}

export const same = (a, b) => a.sheet === b.sheet && a.place === b.place && a.cut === b.cut && a.kept === b.kept && a.live === b.live;

/** The shape for as many views as a program names, where it names no shape. */
export const SHAPE_FOR = [undefined, 'one', 'beside', 'three', 'four'];

/** The part a program names: a sheet by its id, a place of 3D, `live` or a kept view by its name, in capitals or not; `kept()` lists those. */
export function named(name, { sheets, views }, kept) {
  if (typeof name !== 'string') return null;
  if (sheets.some((sh) => sh.id === name)) return { sheet: name };
  const is = (one) => one.toLowerCase() === name.toLowerCase();
  const place = places(views).find((v) => is(v.name));
  if (place) return { place: place.place };
  if (is('live')) return { live: true };
  const own = kept().find(is);
  return own === undefined ? null : { kept: own };
}

/**
 * A set-up of this shape from the one in sight: its parts stay, and more come from the set-up before it, then from what the
 * project has: the drawing worked on, Perspective, the other views of the building, and the plain places; the one from above
 * is last, as a new project draws on Top. `sheet` is the drawing worked on, `seen` the ids of the building's views. The part
 * drawn in stays in sight, and so does the live one.
 */
export function shaped(shape, now, last, sheet, seen) {
  const { count, x, y } = SHAPES[shape];
  const parts = now.parts.filter((p) => count > 1 || !p.live);
  const drawnIn = now.parts[now.worked];
  for (const held of [drawnIn, parts.find((p) => p.live)]) {
    const from = parts.indexOf(held);
    const to = held?.live && parts[count - 1] === drawnIn ? count - 2 : count - 1;
    if (from >= count) [parts[to], parts[from]] = [parts[from], parts[to]];
  }
  const more = [...(last?.parts ?? []), { sheet }, { place: PERSPECTIVE }, ...seen.map((id) => ({ sheet: id })), { place: 1 }, { place: 2 }, { place: 0 }];
  for (const part of more) if (parts.length < count && !parts.some((p) => same(p, part))) parts.push(part);
  parts.length = count;
  const drawn = parts.indexOf(drawnIn);
  return { shape, x, y, parts, worked: drawn < 0 ? parts.findIndex(flat) : drawn };
}

/** What a hand has on the right, so that it finds 3D without a look (V615): of two side by side the second, of three and of four the one at the top right. */
const RIGHT = ['beside', 'three', 'four'];

/** The set-up with 3D at the right, the other views in the order they had: one that was turned before one of the plain places. */
export function righted(setup) {
  const { parts, shape, worked } = setup;
  const spaces = [parts[1], ...parts].filter((p) => p && inSpace(p));
  const solid = spaces.find((p) => p.kept !== undefined || p.place >= AXONOMETRIC) ?? spaces[0];
  if (!RIGHT.includes(shape) || !solid) return setup;
  const all = parts.filter((p) => p !== solid).toSpliced(1, 0, solid);
  return { ...setup, parts: all, worked: all.indexOf(parts[worked]) };
}

/** The set-up with two of its views in each other's place (V616). */
export function swapped(setup, i, j) {
  const parts = setup.parts.with(i, setup.parts[j]).with(j, setup.parts[i]);
  return { ...setup, parts, worked: parts.indexOf(setup.parts[setup.worked]) };
}

/** A set-up as it is kept, without what the page adds to its parts. */
export const plain = (setup) =>
  setup && { ...setup, parts: setup.parts.map(({ sheet, place, cut, kept, live, dress }) => ({ sheet, place, cut, kept, live, dress })) };

/** A kept set-up read back; null for what is none. */
export function read(setup, views) {
  const shape = SHAPES[setup?.shape];
  const parts = Array.isArray(setup?.parts) ? setup.parts : [];
  const whole = parts.every((p) => typeof p?.sheet === 'string' || typeof p?.kept === 'string' || p?.live === true || placed(views, p?.place));
  if (!shape || !whole || parts.every((p) => p.live) || parts.length !== shape.count) return null;
  const share = (of) => shape[of] && (setup[of] > 0 && setup[of] < 1 ? setup[of] : shape[of]);
  const piece = (of) => (setup.shape === 'four' && setup[of] > 0 && setup[of] < 1 ? setup[of] : undefined);
  const below = piece('below');
  const right = below === undefined ? piece('right') : undefined;
  const worked = parts[setup.worked] && flat(parts[setup.worked]) ? setup.worked : parts.findIndex(flat);
  const over = Number.isInteger(setup.over?.at) ? setup.over : undefined;
  return { shape: setup.shape, x: share('x'), y: share('y'), below, right, parts: parts.map((p) => ({ ...p, dress: renewed(p.dress, flat(p)) })), worked, own: setup.own, over };
}
