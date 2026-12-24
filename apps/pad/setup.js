// The set-ups of the window (PLAN W3): how many views it shows, how they lie and what each shows. No page here, only the
// arithmetic of it. A part is what one view shows: `{ sheet }`, a sheet's id; `{ place }`, a place 3D is looked at from,
// by its number in `view::From::ALL`; or `{ kept }`, a kept view's name. One of 3D may say its `dress`, what the solids look like. A set-up is `{ shape, x, y, parts, worked }`: where
// its upright and its level line lie, as shares of the window, and the part that is drawn in, none (-1) where all are 3D;
// `own` is its name where a person made it.

/** Each shape: its name, how many parts it has, and which lines part them with the share they start at. */
export const SHAPES = {
  one: { name: 'One view', count: 1 },
  beside: { name: 'Two, side by side', count: 2, x: 0.5 },
  above: { name: 'Two, stacked', count: 2, y: 0.5 },
  three: { name: 'Three, one large', count: 3, x: 2 / 3, y: 0.5 },
  four: { name: 'Four', count: 4, x: 0.5, y: 0.5 },
};

/** The places of 3D, in the order of `view::From::ALL`. */
export const PLACES = ['Top', 'Front', 'Side', 'Axonometric', 'Perspective', 'Eye level'];
const PERSPECTIVE = 4;

/** No part gets narrower or lower than this, px. */
const LEAST = 160;

export const flat = (part) => part.sheet !== undefined;

/** What the lists of views offer of the project's sheets: the views of the building and the pages, no trace and no block. */
export const drawings = (sheets) => sheets.filter((sh) => sh.seen || (sh.page && sh.kind === 'paper'));

/** Where the lines lie in a window of `w` by `h`: `[x, y]`, px. */
function lines({ x, y }, w, h) {
  const at = (share, all) => Math.round(Math.max(Math.min(LEAST, all / 2), Math.min(Math.max(all - LEAST, all / 2), share * all)));
  return [at(x ?? 1, w), at(y ?? 1, h)];
}

/** The parts' boxes, `[x, y, width, height]` in px, in order: from the left, then from the top. */
export function boxes(setup, w, h) {
  const [x, y] = lines(setup, w, h);
  return {
    one: () => [[0, 0, w, h]],
    beside: () => [[0, 0, x, h], [x, 0, w - x, h]],
    above: () => [[0, 0, w, y], [0, y, w, h - y]],
    three: () => [[0, 0, x, h], [x, 0, w - x, y], [x, y, w - x, h - y]],
    four: () => [[0, 0, x, y], [x, 0, w - x, y], [0, y, x, h - y], [x, y, w - x, h - y]],
  }[setup.shape]();
}

/** The lines between them, by the share each moves: `{ x, y }`, each a box without a thickness, or none. */
export function edges(setup, w, h) {
  const [x, y] = lines(setup, w, h);
  const from = setup.shape === 'three' ? x : 0;
  const has = SHAPES[setup.shape];
  return { x: has.x && [x, 0, 0, h], y: has.y && [from, y, w - from, 0] };
}

export const same = (a, b) => a.sheet === b.sheet && a.place === b.place && a.kept === b.kept;

/** The shape for as many views as a program names, where it names no shape. */
export const SHAPE_FOR = [undefined, 'one', 'beside', 'three', 'four'];

/** The part a program names: a sheet by its id, a place of 3D or a kept view by its name, in capitals or not; `kept()` lists those. */
export function named(name, sheets, kept) {
  if (sheets.some((sh) => sh.id === name)) return { sheet: name };
  const is = (one) => one.toLowerCase() === name.toLowerCase();
  const place = PLACES.findIndex(is);
  if (place >= 0) return { place };
  const own = kept().find(is);
  return own === undefined ? null : { kept: own };
}

/**
 * A set-up of this shape from the one in sight: its parts stay, and more come from the set-up before it, then from what the
 * project has: the drawing worked on, Perspective, the other views of the building, and the plain places. `sheet` is the
 * drawing worked on, `seen` the ids of the building's views. The part drawn in stays in sight.
 */
export function shaped(shape, now, last, sheet, seen) {
  const { count, x, y } = SHAPES[shape];
  const parts = [...now.parts];
  const at = now.worked;
  if (at >= count) [parts[count - 1], parts[at]] = [parts[at], parts[count - 1]];
  const more = [...(last?.parts ?? []), { sheet }, { place: PERSPECTIVE }, ...seen.map((id) => ({ sheet: id })), { place: 0 }, { place: 1 }, { place: 2 }];
  for (const part of more) if (parts.length < count && !parts.some((p) => same(p, part))) parts.push(part);
  parts.length = count;
  const drawn = parts.indexOf(now.parts[at]);
  return { shape, x, y, parts, worked: drawn < 0 ? parts.findIndex(flat) : drawn };
}

/** A set-up as it is kept, without what the page adds to its parts. */
export const plain = (setup) =>
  setup && { ...setup, parts: setup.parts.map(({ sheet, place, kept, dress }) => ({ sheet, place, kept, dress })) };

/** A kept set-up read back; null for what is none. */
export function read(setup) {
  const shape = SHAPES[setup?.shape];
  const parts = Array.isArray(setup?.parts) ? setup.parts : [];
  const whole = parts.every((p) => typeof p?.sheet === 'string' || typeof p?.kept === 'string' || PLACES[p?.place]);
  if (!shape || !whole || parts.length !== shape.count) return null;
  const share = (of) => shape[of] && (setup[of] > 0 && setup[of] < 1 ? setup[of] : shape[of]);
  const worked = parts[setup.worked] && flat(parts[setup.worked]) ? setup.worked : parts.findIndex(flat);
  return { shape: setup.shape, x: share('x'), y: share('y'), parts: parts.map((p) => ({ ...p })), worked, own: setup.own };
}
