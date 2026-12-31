// Line types made by hand (V282): a small window with a strip of a few pieces. A tap makes one a line, a dot or a gap, a drag along
// it sets its length, and a slider how strong it is. The pad reads what is made (`made 10 -3 0 -3 6@40 -3`, in line widths)
// and says whether it is a line type; the project keeps it by its name (2.18).

import { h } from './dom.js';
import { icon } from './icons.js';
import { Popup, actions, note, slider, typed } from './popup.js';

/** The most pieces one has (`dash::MOST`). */
const PIECES = 8;
/** A line width in the strip, px; the least a piece is there, and how far a finger goes before it drags. */
const UNIT = 4;
const LEAST = 30;
const SLOP = 5;
const NAMES = { line: 'Line', dot: 'Dot', gap: 'Gap' };
const NEXT = { line: 'dot', dot: 'gap', gap: 'line' };
const START = 'made 10 -3 4 -3';

export const BY_HAND = 'Made by hand';

/** Whether it has pieces or lengths of its own; one of the usual kinds is a word. */
export const isMade = (dash) => dash?.includes(' ') ?? false;

/** The project's own as `[dash, name]`, and `now` with them where that is made by hand and not kept. */
export function made(kept = [], now) {
  const own = kept.map((k) => [k.dash, k.name]);
  return isMade(now) && !kept.some((k) => k.dash === now) ? [...own, [now, BY_HAND]] : own;
}

/** The pieces of what the pad says: `{ kind, long, strong }`, long in line widths. One of a usual kind is told by its lengths. */
function read(dash) {
  const [kind, ...words] = dash.split(' ');
  const [a, b] = words;
  const pieces = { dashed: [a, `-${b}`], dotted: ['0', `-${a}`], dash_dot: [a, `-${b}`, '0', `-${b}`] }[kind] ?? words;
  return pieces.map((word) => {
    const [long, strong = 100] = word.split('@').map(Number);
    return { kind: long < 0 ? 'gap' : long ? 'line' : 'dot', long: Math.abs(long) || 3, strong };
  });
}

/** What the pad reads. It begins with a line or a dot, so gaps at the front go to the end. */
function said(pieces) {
  const first = Math.max(0, pieces.findIndex((p) => p.kind !== 'gap'));
  const word = ({ kind, long, strong }) => (kind === 'gap' ? `-${long}` : `${kind === 'dot' ? 0 : long}${strong < 100 ? `@${strong}` : ''}`);
  return `made ${[...pieces.slice(first), ...pieces.slice(0, first)].map(word).join(' ')}`;
}

/** What a dash is called: one made by hand or kept by all of it, another without lengths of its own. */
export const called = (dash, kept = []) => (dash?.startsWith('made ') || kept.some((k) => k.dash === dash) ? dash : dash?.split(' ')[0]);

const stroke = (x, to, y, w, strong) => `<path d="M${x.toFixed(1)} ${y}H${to.toFixed(1)}" stroke-width="${w}" opacity="${strong / 100}"/>`;

/** A sample of it, `wide` by `high` px, its line `w` thick. */
export function sampled(dash, wide, high, w) {
  const pieces = read(dash);
  let [x, out] = [w / 2, ''];
  for (let i = 0; x < wide - w / 2 && i < 200; i++) {
    const { kind, long, strong } = pieces[i % pieces.length];
    const to = x + (kind === 'dot' ? 0 : long * w);
    if (kind !== 'gap') out += stroke(x, Math.min(to, wide - w / 2), high / 2, w, strong);
    x = to;
  }
  return `<svg width="${wide}" height="${high}" viewBox="0 0 ${wide} ${high}" fill="none" stroke="currentColor" stroke-linecap="round" aria-hidden="true">${out}</svg>`;
}

/** The face of a key that has it. */
export const face = (dash) => sampled(dash, 26, 26, 1.6);

class LineType {
  constructor() {
    this.popup = new Popup('line-type', 'Line type');
    this.pieces = [];
    this.at = 0;
  }

  /** Opens beside `anchor` with `dash`, or a plain one where that is not made by hand. `of` has the pad's `state` and its `send`;
   * `use(dash)` gets what is made. */
  open(anchor, dash, of, use) {
    this.pieces = read(isMade(dash) ? dash : START);
    this.at = 0;
    this.of = of;
    this.use = use;
    this.name = null; // what the person called it
    this.popup.show(anchor, () => 'Line type', () => this.rows(), [anchor]);
  }

  /** What the project keeps, and the one of it that has these pieces. */
  kept() {
    const all = this.of.state.line_types ?? [];
    return { all, same: all.find((k) => said(read(k.dash)) === said(this.pieces)) };
  }

  /** What it is called: as the person says, else as the project calls these pieces, else by the next free number. */
  called({ all, same } = this.kept()) {
    let n = 1;
    while (all.some((k) => k.name.toLowerCase() === `line type ${n}`)) n++;
    return this.name || same?.name || `Line type ${n}`;
  }

  row(args) {
    return this.of.send({ do: 'row', id: 'line_type', sheet: this.of.state.sheet, args }) !== false;
  }

  /** Its name, and the key that takes it out of the project. */
  title() {
    const { all, same } = this.kept();
    const box = h('label', { class: 'field' }, '<span>Name</span>');
    box.append(typed({ value: this.called({ all, same }), label: 'Name' }, (name) => (this.name = name)));
    const says = `Take ${same?.name} out of the project`;
    if (same) box.append(h('button', { class: 'ib', title: says, 'aria-label': says, onclick: () => this.row({ name: same.name, remove: true }) && this.popup.fill() }, icon('remove', 14)));
    return box;
  }

  rows() {
    const { pieces } = this;
    const now = pieces[this.at];
    const change = (to) => (Object.assign(now, to), this.popup.fill());
    const sample = h('div', { class: 'sample' }, sampled(said(pieces), 260, 22, 3));
    const strip = h('div', { class: 'pieces', role: 'group', 'aria-label': 'Pieces' });
    strip.append(...pieces.map((p, i) => this.piece(p, i, sample)));
    const alone = pieces.length < 2;
    return [
      this.title(),
      sample,
      strip,
      now.kind === 'dot' ? null : slider(`Length ${now.long}`, { min: 1.5, max: 30, step: 0.5, value: now.long }, (long) => change({ long })),
      now.kind === 'gap' ? null : slider(`Strength ${now.strong} %`, { min: 10, max: 100, step: 10, value: now.strong }, (strong) => change({ strong })),
      note('Tap a piece: line, dot, gap. Drag along it: its length.'),
      actions([
        { text: 'Add', title: 'One more piece after this one', disabled: pieces.length >= PIECES, run: () => this.add() },
        { text: 'Remove', title: 'Take this piece out', disabled: alone, run: () => this.drop() },
        { text: 'Use', title: 'Draw with it', cls: 'inked', run: () => this.done() },
      ]),
    ];
  }

  piece(p, i, sample) {
    const shown = () => {
      const wide = p.kind === 'dot' ? LEAST : Math.max(LEAST, p.long * UNIT);
      el.style.flexGrow = String(wide);
      el.innerHTML = p.kind === 'gap' ? '' : `<i style="opacity:${p.strong / 100}"></i>`;
    };
    const el = h('button', { class: p.kind, 'aria-pressed': String(i === this.at), 'aria-label': `${NAMES[p.kind]}, piece ${i + 1}`, title: NAMES[p.kind] });
    let from = null;
    let moved = false;
    el.addEventListener('pointerdown', (e) => {
      from = { x: e.clientX, long: p.long };
      moved = false;
      el.setPointerCapture(e.pointerId);
    });
    el.addEventListener('pointermove', (e) => {
      if (!from || p.kind === 'dot') return;
      const by = e.clientX - from.x;
      if (!moved && Math.abs(by) < SLOP) return;
      moved = true;
      p.long = Math.min(30, Math.max(1.5, Math.round((from.long + by / UNIT) * 2) / 2));
      shown();
      sample.innerHTML = sampled(said(this.pieces), 260, 22, 3);
    });
    el.addEventListener('pointercancel', () => (from = null));
    // A key that is pressed by the keyboard clicks too.
    el.addEventListener('click', () => {
      from = null;
      if (!moved) p.kind = NEXT[p.kind];
      this.at = i;
      this.popup.held = false;
      this.popup.fill();
      this.popup.body.querySelectorAll('.pieces button')[i].focus({ focusVisible: false });
    });
    shown();
    return el;
  }

  /** After a line or a dot comes a gap, and after a gap a line. */
  add() {
    const gap = this.pieces[this.at].kind !== 'gap';
    this.pieces.splice(this.at + 1, 0, gap ? { kind: 'gap', long: 3, strong: 100 } : { kind: 'line', long: 6, strong: 100 });
    this.at += 1;
    this.popup.fill();
  }

  drop() {
    this.pieces.splice(this.at, 1);
    this.at = Math.max(0, this.at - 1);
    this.popup.fill();
  }

  done() {
    const dash = said(this.pieces);
    const { all, same } = this.kept();
    const name = this.called({ all, same });
    if (!same ? !this.row({ name, dash }) : name !== same.name && !this.row({ name: same.name, rename: name })) return;
    if (this.use(dash) === false) return;
    this.popup.close();
  }
}

let one = null;
/** The window, made when it is first asked for. */
export const lineType = () => (one ??= new LineType());
