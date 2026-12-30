// The scenes that go along (4.5): what the window of the scenes says of a walk and lets one change of it. Where the eye is at each moment
// is worked out in Rust (crates/engine/src/walk.rs), and what it goes through too.

import { h } from './dom.js';
import { note, typed } from './popup.js';

const MOST = 3; // of the things in the way that are told by name
const metres = (mm) => `${(mm / 1000).toFixed(1)} m`;

/** What a walk goes through, in words; nothing where the way is free. */
export function inTheWay({ meets }) {
  if (!meets?.length) return '';
  const more = meets.length > MOST ? ` and ${meets.length - MOST} more` : '';
  return `goes through ${meets.slice(0, MOST).map(({ name, far }) => `${name} at ${metres(far)}`).join(', ')}${more}`;
}

/** What a program is told of a walk it shows; null for a view that stands still. */
export function walkNote(solids, name) {
  const told = solids.walk(name);
  if (!told) return null;
  if (!told.seconds) return `${name} has nothing to go along any more`;
  return [`${name}: ${metres(told.far)} in ${Math.round(told.seconds)} s`, inTheWay(told)].filter(Boolean).join(', ');
}

/** Under the row of a walk: that it goes through something, or cannot go; null where there is nothing wrong. */
export function warns(walk, told) {
  if (!told) return null;
  if (!told.seconds) return note(walk.line === undefined ? 'Fewer than two of its views are left.' : 'Its line is gone.');
  const way = inTheWay(told);
  return way ? note(`${way[0].toUpperCase()}${way.slice(1)}.`) : null;
}

/** What can be changed of a walk: `set(walk)` has the whole of it anew. `still` are the views it could go through. */
export function walkFields(walk, still, set) {
  const number = (key, name) => {
    const to = (text) => {
      const n = Number(text.replace(',', '.'));
      if (text && Number.isFinite(n) && n !== walk[key]) set({ ...walk, [key]: n });
    };
    const field = h('label', { class: 'field' }, `<span>${name}</span>`);
    field.append(typed({ value: String(walk[key]), label: name }, to));
    return field;
  };
  const pace = number('pace', 'Metres a second');
  if (walk.line !== undefined) {
    const back = h('button', { class: 'does', 'aria-pressed': String(walk.back), onclick: () => set({ ...walk, back: !walk.back }) }, 'From the other end');
    return [number('eye', 'Height of the eye, mm'), pace, back];
  }
  // Each view with its places in the walk; a tap puts it at the end, or takes it out.
  const views = h('div', { class: 'through', role: 'group', 'aria-label': 'Goes through' });
  for (const name of still) {
    const at = walk.through.flatMap((n, i) => (n === name ? [i + 1] : []));
    const through = at.length ? walk.through.filter((n) => n !== name) : [...walk.through, name];
    const b = h('button', { class: 'does', 'aria-pressed': String(at.length > 0), disabled: at.length > 0 && through.length < 2, onclick: () => set({ ...walk, through }) });
    b.textContent = at.length ? `${at.join(', ')} ${name}` : name;
    views.append(b);
  }
  return [pace, views];
}
