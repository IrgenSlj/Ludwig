// The view key (PLAN W3b, V133): at the top right of each part of the window, the name of the view it shows. Under it, on a
// hover or a tap: the set-ups of the window, and what the part can show, what runs in another tab or window (live.js), the project's
// drawings by their kinds, its sheets, and the places 3D is looked at from, with the views a person kept. Two taps give the part the whole window, and two more bring back
// the set-up before. A kept view is kept, renamed and removed by the row `view`, as a program does it.

import { esc, h, onPressOutside, rename } from './dom.js';
import { DISPLAY } from './screen.js';
import { PLACES, SHAPES, drawings, flat, inSpace } from './setup.js';
import { ViewSets, picture } from './viewsets.js';

const KINDS = [['plan', 'Plans'], ['section', 'Sections'], ['elevation', 'Elevations'], [undefined, 'Sheets']];
const TITLES = { 3: 'From the front left and above, with parallel lines', 4: 'From the front left and above, as a camera sees it' };
/** What the solids look like in 3D, by `dress::Style`. */
const LOOKS = [
  ['paper', 'Paper', 'Paper and ink'], ['white', 'White', 'White, with thin edges'], ['see-through', 'See-through', 'All seen through, the edges behind faint'],
  ['lines', 'Lines', 'Edges alone, those behind faint'], ['element', 'By element', 'Coloured by what each part says'],
];
/** Ms between the two taps of a double one, and that the list waits for a pointer that left it. */
const TWICE = 400;
const LEAVES = 300;

export class ViewKeys {
  constructor(doc, windows) {
    this.windows = windows;
    this.doc = doc;
    this.keys = [];
    this.at = null; // the part whose list is open
    this.pinned = false; // opened by a tap, so it stays when the pointer leaves
    this.tapped = [null, 0]; // the last tap: its part and its time
    this.list = h('div', { id: 'views', class: 'panel', role: 'dialog', 'aria-label': 'Views' });
    doc.body.append(this.list);
    this.sets = new ViewSets(windows);
    this.hovers(this.list);
    // A press elsewhere between two taps makes them two single ones.
    doc.addEventListener('pointerdown', (e) => this.keys.includes(e.target) || (this.tapped = [null, 0]), true);
  }

  /** While the pointer is on `el` the list stays. */
  hovers(el, enter = () => {}) {
    el.addEventListener('pointerenter', (e) => {
      if (e.pointerType !== 'mouse') return;
      clearTimeout(this.leaves);
      if (!e.buttons) enter();
    });
    el.addEventListener('pointerleave', (e) => {
      if (e.pointerType !== 'mouse') return;
      clearTimeout(this.leaves);
      this.leaves = setTimeout(() => this.pinned || this.typing || this.close(), LEAVES);
    });
  }

  get typing() {
    return this.list.querySelector('input');
  }

  key(i) {
    const key = h('button', { class: 'view-key', 'aria-haspopup': 'dialog' });
    const part = () => this.windows.parts[i];
    key.addEventListener('click', (e) => {
      const [was, when] = this.tapped;
      this.tapped = [part(), e.timeStamp];
      if (was === part() && e.timeStamp - when < TWICE) {
        this.tapped = [null, 0];
        this.close();
        return this.windows.toggle(part());
      }
      const again = this.pinned && this.at === part();
      this.close();
      if (!again) this.open(part(), true);
    });
    this.hovers(key, () => this.at === part() || this.open(part(), false));
    this.doc.body.append(key);
    return key;
  }

  /** Writes the keys again, and the list where it is open. */
  render() {
    const { parts = [], worked, solids } = this.windows;
    parts.forEach((part, i) => {
      const key = (this.keys[i] ??= this.key(i));
      const [x, y, w] = part.box;
      const name = this.windows.name(part);
      if (key.textContent !== name) key.textContent = name;
      key.title = `${name}: hover or tap for the views · double tap ${this.windows.now.parts.length > 1 ? 'for the whole window' : 'for several views'}`;
      key.classList.toggle('worked', parts.length > 1 && part === (worked ?? solids.eye));
      Object.assign(key.style, { top: `${y}px`, right: `${innerWidth - x - w}px`, maxWidth: `${w - 24}px` });
      key.hidden = false;
    });
    this.keys.forEach((key, i) => (key.hidden = i >= parts.length));
    // What the part shows may be another kind of view now.
    if (this.at) this.at = parts[this.i] ?? (this.close(), null);
    this.fill();
  }

  open(part, pinned) {
    this.close();
    clearTimeout(this.leaves);
    this.at = part;
    this.i = this.windows.parts.indexOf(part);
    this.pinned = pinned;
    this.kept = this.windows.keptNames();
    this.list.classList.add('on');
    this.fill();
    this.unlisten = onPressOutside([this.list, ...this.keys], () => this.close());
  }

  close() {
    if (!this.at) return false;
    this.at = null;
    this.list.classList.remove('on');
    this.list.replaceChildren();
    this.unlisten();
    return true;
  }

  fill() {
    const { at } = this;
    if (!at || this.typing) return;
    const { windows } = this;
    const { s, now } = windows;
    const row = (label, ...keys) => {
      const el = h('div', { role: 'group', 'aria-label': label }, `<span class="label">${esc(label)}</span>`);
      el.append(...keys);
      return el;
    };
    const key = (text, does, attrs = {}) => h('button', { onclick: does, ...attrs }, esc(text));
    const shows = (name, to, on, title = name) => key(name, () => windows.show(at, to), { 'aria-pressed': String(on), title });
    const held = drawings(s.sheets);
    this.list.replaceChildren(
      row('Window', ...Object.entries(SHAPES).filter(([shape]) => !windows.hidden.includes(shape)).map(([shape, { name, x, y }]) => {
        const does = () => (this.close(), windows.shape(shape));
        return h('button', { class: 'shape', 'data-shape': shape, 'aria-label': name, title: name, 'aria-pressed': String(!now.own && now.shape === shape), onclick: does }, picture({ shape, x, y }));
      }), ...windows.own.filter((o) => !windows.hidden.includes(`own:${o.name}`)).map((o) => {
        const does = () => (this.close(), windows.use(o));
        return h('button', { class: 'shape', title: o.name, 'aria-pressed': String(now.own === o.name), onclick: does }, `${picture(o.setup)}${esc(o.name)}`);
      }), key('Custom…', () => {
        const anchor = this.keys[this.i];
        this.close();
        this.sets.show(anchor);
      }, { title: 'Set-ups of your own, and which ones are offered here' })),
      ...(DISPLAY.available() ? [row('Live', key('Tab or window', () => (this.close(), windows.share(at)), {
        'aria-pressed': String(Boolean(at.live)), title: 'A call or a video that runs in another tab or window, shown here while you draw',
      }))] : []),
      ...KINDS.map(([kind, label]) => [label, held.filter((sh) => sh.seen === kind)])
        .filter(([, of]) => of.length)
        .map(([label, of]) => row(label, ...of.map((sh) => shows(sh.name, { sheet: sh.id }, at.sheet === sh.id)))),
      ...this.switches(row, key, held),
      row('3D', ...PLACES.map((name, place) => shows(name, { place }, at.place === place, TITLES[place]))),
      ...this.looks(row, key),
      this.kepts(row, key, shows),
    );
    const { bottom, right } = this.keys[this.i].getBoundingClientRect();
    const { width, height } = this.list.getBoundingClientRect();
    this.list.style.left = `${Math.max(8, right - width)}px`;
    this.list.style.top = `${Math.max(8, Math.min(bottom + 4, innerHeight - height - 8))}px`;
  }

  /** What a drawing made from the solids shows of them, each switched by a tap. */
  switches(row, key, held) {
    const { at, windows } = this;
    const shows = held.find((sh) => sh.id === at.sheet)?.shows;
    if (!shows) return [];
    const one = (text, is, field, title) => is === undefined ? [] : [key(text, () => {
      if (windows.worked !== at) windows.work(this.i); // the row works on the drawing in hand
      windows.row({ [field]: !is });
    }, { 'aria-pressed': String(is), title })];
    return [row('Shows',
      ...one('Beyond the cut', shows.beyond, 'beyond', 'What lies behind the cut, in fine lines'),
      ...one('Hidden lines', shows.hidden, 'hidden_lines', 'What lies hidden behind other parts, dashed'))];
  }

  /** What the solids look like in this part, and what their colours go by where they have some. */
  looks(row, key) {
    const { at, windows } = this;
    if (!inSpace(at)) return [];
    const { style = 'paper', by = 'role', figures } = at.dress ?? {};
    const one = (text, dress, on, title = text) => key(text, () => {
      windows.solids.dress(at, { figures, ...dress });
      windows.keep();
      this.render();
    }, { 'aria-pressed': String(on), title });
    const looks = row('Look', ...LOOKS.map(([id, text, title]) => one(text, id === 'element' ? { style: id, by } : { style: id }, style === id, title)),
      one('Drawn figures', { style, by, figures: !figures }, !!figures, 'What is drawn on the plans, sections and elevations, in its place'));
    if (style !== 'element') return [looks];
    return [looks, row('Colours', ...windows.solids.labels.map(({ id, name }) => one(name, { style, by: id }, by === id, `Coloured by ${name}`)))];
  }

  /** The views a person kept, and in a 3D part the keys that keep one, rename it and remove it. */
  kepts(row, key, shows) {
    const { at, windows } = this;
    const { solids } = windows;
    const names = solids.on ? solids.names : this.kept;
    const el = row('Kept', ...names.flatMap((name) => {
      const own = shows(name, { kept: name }, at.kept === name);
      if (at.kept !== name) return [own];
      const again = (to) => {
        if (!windows.row({ kept: name, name: to })) return;
        for (const p of [...windows.now.parts, ...(windows.last?.parts ?? [])]) if (p.kept === name) p.kept = p.stood = to;
        windows.keep();
      };
      return [
        own,
        key('Rename', () => rename(own, name, 'Name of the view', again, () => this.fill()), { class: 'does' }),
        key('Remove', () => windows.row({ kept: name, remove: true }), { class: 'does' }),
      ];
    }));
    if (inSpace(at)) el.append(key('Keep view', () => this.keep(el, names), { class: 'does keep', title: 'Keep this view by a name' }));
    el.hidden = !names.length && !inSpace(at);
    return el;
  }

  /** Asks for a name, a free one already typed, and keeps the view as it stands. */
  keep(el, names) {
    const { at, windows } = this;
    let n = 1;
    while (names.some((name) => name.toLowerCase() === `view ${n}`)) n++;
    windows.solids.eye = at;
    const as = (name) => {
      if (!windows.row({ kept: name, stand: windows.solids.stands(), dress: at.dress })) return;
      delete at.place;
      at.kept = at.stood = name;
      windows.keep();
    };
    rename(el.querySelector('.keep'), '', 'Name of the view', as, () => this.fill());
    const input = this.typing;
    input.value = `View ${n}`;
    input.select();
  }
}
