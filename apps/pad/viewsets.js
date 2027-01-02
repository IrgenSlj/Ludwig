// Custom, the views manager (W3d, V133): which set-ups of the window the view key offers, and the ones a person makes:
// their shape, what each part shows and their name. A change shows in the window at once where that set-up is in use.

import { h, esc } from './dom.js';
import { Popup, actions, choose, field, note, oneOf } from './popup.js';
import { SHAPES, boxes, drawings, flat, places, plain, righted, shaped, titled } from './setup.js';

/** The picture of the set-up being made, px. */
const [WIDE, HIGH] = [268, 178];

/** A set-up as a small picture, 28 by 24 px. */
export const picture = (setup) =>
  `<svg viewBox="0 0 28 24" width="28" height="24" aria-hidden="true">${boxes(setup, 2200, 1600)
    .map(([x, y, w, b]) => `<rect x="${3 + x / 100}" y="${4 + y / 100}" width="${w / 100}" height="${b / 100}"/>`).join('')}</svg>`;

export class ViewSets {
  constructor(windows) {
    this.windows = windows;
    this.popup = new Popup('view-sets', 'Set-ups of the window');
    this.made = null; // the own set-up being changed
  }

  /** Opens beside `anchor`, with the set-up in sight chosen where it is one's own. */
  show(anchor) {
    const { own, now } = this.windows;
    this.made = own.find((o) => o.name === now.own) ?? null;
    this.kept = this.windows.keptNames();
    this.popup.show(anchor, () => 'Set-ups of the window', () => this.rows());
  }

  rows() {
    const { windows } = this;
    const offered = (id, name) => {
      const on = !windows.hidden.includes(id);
      const title = on ? `The view key offers ${name}` : `The view key does not offer ${name}`;
      return h('button', { class: 'offer', 'aria-pressed': String(on), title, onclick: () => (windows.offer(id, !on), this.popup.fill()) }, on ? 'In the key' : 'Not in the key');
    };
    const row = (id, name, setup, attrs) => {
      const el = h('div', { class: 'view-set' });
      el.append(h('button', attrs, `${picture(setup)}<span>${esc(name)}</span>`), offered(id, name));
      return el;
    };
    const list = [
      ...Object.entries(SHAPES).map(([shape, { name, x, y }]) => row(shape, name, { shape, x, y }, { title: `Use: ${name}`, onclick: () => windows.shape(shape) })),
      ...windows.own.map((o) => row(`own:${o.name}`, o.name, o.setup, {
        title: `Use and change: ${o.name}`,
        'aria-pressed': String(o === this.made),
        onclick: () => ((this.made = o), windows.use(o), this.popup.fill()),
      })),
    ];
    return [...list, actions([{ text: 'New set-up', title: 'A set-up of your own, from what the window shows now', run: () => this.make() }]), ...(this.made ? this.change(this.made) : [note('A new set-up starts as the window is now. Its shape, its views and its name are yours to change.')])];
  }

  /** The set-up in sight under a free name. */
  make() {
    const { windows } = this;
    let n = 1;
    while (windows.own.some((o) => o.name === `Set-up ${n}`)) n++;
    this.made = { name: `Set-up ${n}`, setup: { ...plain(windows.now), own: undefined, over: undefined } };
    windows.own.push(this.made);
    windows.use(this.made);
    this.popup.fill();
  }

  /** What there is to change in one's own set-up. */
  change(o) {
    const { windows } = this;
    const again = () => {
      windows.use(o);
      this.popup.fill();
    };
    const shapes = oneOf('', Object.entries(SHAPES).map(([value, { name }]) => ({ value, title: name, pressed: o.setup.shape === value })), (shape) => {
      o.setup = plain(righted(shaped(shape, o.setup, null, windows.s.sheet, windows.seen)));
      again();
    });
    [...shapes.querySelectorAll('button')].forEach((b, i) => {
      const [shape, { x, y }] = Object.entries(SHAPES)[i];
      b.innerHTML = picture({ shape, x, y });
    });
    const plan = h('div', { class: 'view-plan', style: `width:${WIDE}px;height:${HIGH}px` });
    boxes(o.setup, WIDE * 10, HIGH * 10).forEach(([x, y, w, b], i) => {
      const cell = h('div', { style: `left:${x / 10}px;top:${y / 10}px;width:${w / 10}px;height:${b / 10}px` });
      cell.append(this.pick(o.setup.parts[i], i, (part) => {
        o.setup.parts[i] = part;
        o.setup.worked = flat(part) && o.setup.worked < 0 ? i : o.setup.parts.findIndex(flat);
        again();
      }));
      plan.append(cell);
    });
    return [
      field('Name', { value: o.name }, (name) => {
        if (name && name !== o.name && !windows.own.some((p) => p.name === name)) windows.rename(o, name);
        this.popup.fill();
      }),
      shapes,
      plan,
      actions([{ text: 'Remove', title: `Remove ${o.name}`, danger: true, run: () => ((this.made = null), windows.forget(o), this.popup.fill()) }]),
    ];
  }

  /** What a part can show, as one list. */
  pick(part, i, set) {
    const { sheets, sheet, views } = this.windows.s;
    const listed = drawings(sheets);
    const drawn = sheets.filter((sh) => listed.includes(sh) || sh.id === part.sheet || sh.id === sheet).map((sh) => [{ sheet: sh.id }, titled(sh)]);
    const solid = places(views).map(({ name, place }) => [{ place }, `3D: ${name}`]);
    const kept = this.kept.map((name) => [{ kept: name }, `3D: ${name}`]);
    // One part at most is live, and never the only one.
    const { parts } = this.made.setup;
    const live = part.live || (parts.length > 1 && !parts.some((p) => p.live)) ? [[{ live: true }, 'Live']] : [];
    const all = [...drawn, ...solid, ...kept, ...live].map(([to, text]) => [JSON.stringify(to), text]);
    return choose(`View ${i + 1}`, all, JSON.stringify({ ...plain({ parts: [part] }).parts[0], dress: undefined }), (to) => set(JSON.parse(to)));
  }
}
