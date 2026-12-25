// The frame of a window beside its key (design system, `Panel`): a key made longer. Folded it is one line, with its sign
// and what was used last; open it grows upwards from that line, which stays where it is, or down where its key is at the top.
// What is in it is its owner's: rows in `rows`, the line in `last`. Which windows are open, and where they stand, is their
// side's (frames.js).

import { h } from './dom.js';
import { icon } from './icons.js';

/** The pointer waits so long over a folded window before it opens, less where another is open, and so long after it left, ms. */
const OPEN = 160;
const NEXT = 60;
const FOLD = 380;
/** A press that moves less than this is a press, and a window let go this near its place goes back to it, px. */
const STILL = 4;
const HOME = 24;

export class PanelFrame {
  /**
   * `el` becomes a window of `side`; `key` opens it and `toggle()` is what a press on it does. `way` is where it stands:
   * `right`, where `at()` says how many keys stand under its own, `left`, or `under` its key. While `busy()` Esc is not its.
   * `own` is its least width, px, where slim is too narrow.
   */
  constructor(side, el, { id, name, sign, key, toggle, way = 'right', at, busy, own = 0 }) {
    Object.assign(this, { side, el, id, key, way, at, busy, own, on: false, over: false, stands: false, held: false, aside: false, used: 0, tall: 0 });
    Object.assign(this, { kept: false, wide: null, high: null, moved: null }, side.kept[id]);
    el.classList.add('panel', 'framed');
    this.title = h('b');
    this.sub = h('span');
    this.head = h('header', { class: 'f-head' });
    const shut = () => h('button', { class: 'ib', title: `Close ${name}`, 'aria-label': `Close ${name}`, onclick: toggle }, icon('close', 14));
    this.head.append(this.title, this.sub, shut());
    this.title.textContent = name;
    this.rows = h('div', { class: 'f-rows' });
    this.body = h('div', { class: 'f-body' });
    this.body.append(this.head, this.rows);
    const says = `${name}: keep open or fold`;
    this.sign = h('button', { class: 'f-sign', title: says, 'aria-label': says, onclick: () => this.keep() }, sign);
    this.last = h('div', { class: 'f-last' });
    this.foot = h('footer', { class: 'f-foot' });
    this.foot.append(this.sign, this.last, ...(way === 'under' ? [shut()] : []));
    // The line first: Tab enters there, and then goes through the rows from the top.
    el.append(this.foot, this.body);
    this.pointed();
    this.draggable();
    for (const edge of [way === 'under' ? 'bottom' : 'top', way === 'right' ? 'left' : 'right']) this.edge(edge);
    el.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !e.defaultPrevented && !this.busy?.()) this.fold();
    });
    el.addEventListener('lists', (e) => this.hold(e.detail)); // a field shows what there is to choose from
    new ResizeObserver(() => this.on && side.lay()).observe(this.body);
    side.add(this);
  }

  get open() {
    return this.on && (this.kept || this.over || this.stands || this.held);
  }

  /** Its line is above and it opens down; on a phone all are alike. */
  get hangs() {
    return this.way === 'under' && !this.side.phone;
  }

  /** Whether something is being typed in one of its rows. */
  get typing() {
    const at = document.activeElement;
    return this.body.contains(at) && at.matches('input, select, textarea');
  }

  /** Stays open, or folds. */
  keep(kept = !this.open || !this.kept) {
    this.kept = kept;
    if (!kept) this.over = this.stands = this.held = false;
    this.side.changed(this);
  }

  fold() {
    if (!this.open) return;
    this.keep(false);
    if (this.body.contains(document.activeElement)) this.sign.focus();
  }

  bring() {
    return this.side.bring(this);
  }

  show(on, fresh) {
    this.side.show(this, on, fresh);
  }

  /** Open for as long as something in it asks for it, such as what is being typed. */
  hold(on) {
    if (this.held === on) return;
    this.held = on;
    this.side.changed(this);
  }

  pointed() {
    const { el } = this;
    let due = 0;
    const wait = (over, ms) => {
      clearTimeout(due);
      due = setTimeout(() => {
        if (over === this.over || (!over && this.typing)) return;
        this.over = over;
        this.side.changed(over ? this : null);
      }, ms);
    };
    el.addEventListener('pointerenter', (e) => e.pointerType !== 'touch' && !e.buttons && wait(true, this.side.some ? NEXT : OPEN));
    el.addEventListener('pointerleave', (e) => e.pointerType !== 'touch' && wait(false, FOLD));
    el.addEventListener('focusout', () => setTimeout(() => el.matches(':hover') || wait(false, FOLD)));
    el.addEventListener('pointerdown', () => this.side.touch(this), true);
  }

  /** By its title, or by an empty place in its line. */
  draggable() {
    let from = null;
    const start = (e) => {
      if (e.button || this.side.phone || e.target.closest('button, input, select, textarea, label')) return;
      const r = this.el.getBoundingClientRect();
      from = { x: e.clientX, y: e.clientY, left: r.left, off: this.hangs ? r.top : innerHeight - r.bottom, moves: false };
      e.currentTarget.setPointerCapture(e.pointerId);
    };
    const move = (e) => {
      if (!from) return;
      const [x, y] = [e.clientX - from.x, e.clientY - from.y];
      from.moves ||= Math.hypot(x, y) > STILL;
      if (!from.moves) return;
      this.el.classList.add('dragged');
      this.moved = [from.left + x, this.hangs ? Math.max(0, from.off + y) : from.off - y];
      this.side.lay();
    };
    const end = () => {
      if (!from) return;
      const { moves } = from;
      from = null;
      if (!moves) return this.head.matches(':hover') && this.keep();
      this.el.classList.remove('dragged');
      const [left, off] = this.side.home(this);
      if (Math.hypot(this.moved[0] - left, this.moved[1] - off) < HOME) this.moved = null;
      this.side.changed(this);
    };
    for (const part of [this.head, this.foot]) {
      part.addEventListener('pointerdown', start);
      part.addEventListener('pointermove', move);
      for (const it of ['pointerup', 'pointercancel']) part.addEventListener(it, end);
    }
    this.head.addEventListener('dblclick', (e) => e.target.closest('button') || ((this.moved = null), this.side.changed(this)));
  }

  /** The edge away from its line gives it more or fewer rows; the one away from its key has two stops, slim and wide. */
  edge(way) {
    const el = h('div', { class: `f-edge ${way}` });
    const [rows, out] = [way === 'top' || way === 'bottom', way === 'top' || way === 'left' ? -1 : 1];
    let from = null;
    el.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      const r = this.el.getBoundingClientRect();
      from = { x: e.clientX, y: e.clientY, wide: r.width, high: r.height };
      el.setPointerCapture(e.pointerId);
      this.el.classList.add('dragged');
    });
    el.addEventListener('pointermove', (e) => {
      if (!from) return;
      if (rows) this.high = from.high + out * (e.clientY - from.y);
      else this.wide = this.side.wider(from.wide + out * (e.clientX - from.x));
      this.side.lay();
    });
    for (const it of ['pointerup', 'pointercancel']) el.addEventListener(it, () => {
      from = null;
      this.el.classList.remove('dragged');
      this.side.changed(this);
    });
    // As high as its rows ask for again.
    el.addEventListener('dblclick', () => ((this[rows ? 'high' : 'wide'] = null), this.side.changed(this)));
    this.el.append(el);
  }
}
