// The frame of a window beside its key (design system, `Panel`): a key made longer. Folded it is one line, with its sign
// and what was used last; open it grows upwards from that line, which stays where it is. What is in it is its owner's:
// rows in `rows`, the line in `last`. Which windows are open, and where they stand, is their side's (frames.js).

import { h } from './dom.js';
import { icon } from './icons.js';

/** The pointer waits so long over a folded window before it opens, less where another is open, and so long after it left, ms. */
const OPEN = 160;
const NEXT = 60;
const FOLD = 380;
/** A press that moves less than this is a press, and a window let go this near its place goes back to it, px. */
const STILL = 4;
const HOME = 24;
/** Two taps so soon after each other, ms, and so near, px, are a double tap. */
const TWICE = 400;
const NEAR = 24;
/** What takes a press itself; the rest of a window is empty. */
const PRESSED = 'button, input, select, textarea, label, a, summary, canvas, [role=slider], [draggable=true], [contenteditable]';

export class PanelFrame {
  /**
   * `el` becomes a window of `side`; `key` opens it, where it has one, and `toggle()` is what a press on it does; without one it stands at the key `by`. `way` is where it stands:
   * `right`, where `at()` says how many keys stand under its own, or `left`. While `busy()` Esc is not its.
   * `thirds` says how wide it is by itself (`THIRDS`). A `steady` one does not shrink while one types in it.
   */
  constructor(side, el, { id, name, sign, key, toggle, way = 'right', at, busy, thirds = 1, steady = false }) {
    Object.assign(this, { side, el, id, key, way, at, busy, thirds, steady, on: false, over: false, stands: false, held: false, aside: false, used: 0, tall: 0 });
    Object.assign(this, { kept: false, wide: null, high: null, moved: null, by: null }, side.kept[id]);
    el.classList.add('panel', 'framed');
    this.title = h('b');
    this.sub = h('span');
    this.head = h('header', { class: 'f-head' });
    const shut = h('button', { class: 'ib', title: `Close ${name}`, 'aria-label': `Close ${name}`, onclick: toggle }, icon('close', 14));
    // Stays open, whatever is pressed beside it (V277).
    this.pin = h('button', { class: 'ib pin', title: 'Keep it open', 'aria-label': `Keep ${name} open`, onclick: () => this.keep(!this.kept) }, icon('pin', 14));
    this.head.append(this.title, this.sub, this.pin, shut);
    this.title.textContent = name;
    this.rows = h('div', { class: 'f-rows' });
    this.body = h('div', { class: 'f-body' });
    this.body.append(this.head, this.rows);
    const says = `${name}: keep open or fold`;
    this.sign = h('button', { class: 'f-sign', title: says, 'aria-label': says, onclick: () => this.keep() }, sign);
    this.last = h('div', { class: 'f-last' });
    this.foot = h('footer', { class: 'f-foot' });
    this.foot.append(this.sign, this.last);
    // The line first: Tab enters there, and then goes through the rows from the top.
    el.append(this.foot, this.body);
    this.pointed();
    this.draggable();
    this.doubled();
    for (const across of ['', 'left', 'right']) for (const up of ['', 'top', 'bottom']) if (across || up) this.edge(up, across);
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

  /** Whether something is being typed in one of its rows. */
  get typing() {
    const at = document.activeElement;
    return this.body.contains(at) && at.matches('input, select, textarea');
  }

  /** Stays open, or folds. What the pointer waited for is over: a quick press on the sign folded it, and then it opened again. */
  keep(kept = !this.open || !this.kept) {
    clearTimeout(this.due);
    this.kept = kept;
    if (!kept) this.over = this.stands = this.held = false;
    this.side.changed(this);
  }

  /** Esc folds it, unless it is pinned: the pin alone lets it go (V277, V415). */
  fold() {
    if (!this.open || this.kept) return;
    this.keep(false);
    if (this.body.contains(document.activeElement)) this.sign.focus();
  }

  bring() {
    return this.side.bring(this);
  }

  show(on, fresh, along) {
    this.side.show(this, on, fresh, along);
  }

  /** Open for as long as something in it asks for it, such as what is being typed; `stays`: and then till the sheet is pressed. */
  hold(on, stays = false) {
    if (this.held === on) return;
    this.held = on;
    this.stands ||= stays;
    this.side.changed(this);
  }

  pointed() {
    const { el } = this;
    const wait = (over, ms) => {
      clearTimeout(this.due);
      this.due = setTimeout(() => {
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
      from = { x: e.clientX, y: e.clientY, left: r.left, off: innerHeight - r.bottom, moves: false };
      e.currentTarget.setPointerCapture(e.pointerId);
    };
    const move = (e) => {
      if (!from) return;
      const [x, y] = [e.clientX - from.x, e.clientY - from.y];
      from.moves ||= Math.hypot(x, y) > STILL;
      if (!from.moves) return;
      this.el.classList.add('dragged');
      this.moved = [from.left + x, from.off - y];
      this.side.lay();
    };
    const end = () => {
      if (!from) return;
      const { moves } = from;
      from = null;
      if (!moves) return;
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
  }

  /** Two taps on an empty place of it: it stands where it belongs again, as large as it is by itself (V277). On an edge they give back only the size that the
   * edge draws, and the side across from it stays (V620). */
  doubled() {
    let [down, last] = [null, null];
    const near = (a, b) => a && Math.hypot(a.x - b.x, a.y - b.y) < NEAR;
    const at = (e) => ({ x: e.clientX, y: e.clientY, t: e.timeStamp });
    this.el.addEventListener('pointerdown', (e) => (down = at(e)), true);
    this.el.addEventListener('pointerup', (e) => {
      const now = at(e);
      // A word that can be marked is marked by two taps.
      const empty = !e.target.closest(PRESSED) && getComputedStyle(e.target).userSelect !== 'text';
      if (!empty || this.side.phone || !near(down, now)) return (last = null);
      if (!near(last, now) || now.t - last.t > TWICE) return (last = now);
      last = null;
      const edge = e.target.closest('.f-edge')?.classList;
      if (!edge) this.moved = this.wide = this.high = null;
      const { right, bottom } = this.el.getBoundingClientRect();
      if (edge?.contains('left') || edge?.contains('right')) this.wide = null;
      if (edge?.contains('top') || edge?.contains('bottom')) this.high = null;
      this.side.changed(this);
      if (!this.moved) return;
      if (edge.contains('left')) this.moved[0] = right - parseFloat(this.el.style.width);
      if (edge.contains('bottom')) this.moved[1] = innerHeight - bottom;
      this.side.changed(this);
    }, true);
  }

  /** An edge or a corner is drawn, and the ones across from it stay. One that belongs to its place, beside the key or in the
   * row of its line, takes the window away from there. */
  edge(up, across) {
    const el = h('div', { class: `f-edge ${up} ${across}` });
    let from = null;
    el.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      const { left, right, top, bottom, width, height } = this.el.getBoundingClientRect();
      from = { x: e.clientX, y: e.clientY, left, right, top, bottom, width, height, moves: false };
      el.setPointerCapture(e.pointerId);
      this.el.classList.add('dragged');
    });
    el.addEventListener('pointermove', (e) => {
      if (!from) return;
      const [x, y] = [e.clientX - from.x, e.clientY - from.y];
      from.moves ||= Math.hypot(x, y) > STILL;
      if (!from.moves) return;
      const { wide, high } = this.side.room;
      const within = ([least, most], n) => Math.min(Math.max(n, least), most);
      if (across) this.wide = within(wide, from.width + (across === 'left' ? -x : x));
      if (up) this.high = within(high, from.height + (up === 'top' ? -y : y));
      const held = across === (this.way === 'right' ? 'right' : 'left') || up === 'bottom';
      if (this.moved || held) {
        const [w, tall] = [across ? this.wide : from.width, up ? this.high : from.height];
        this.moved = [across === 'left' ? from.right - w : from.left, innerHeight - (up === 'bottom' ? from.top + tall : from.bottom)];
      }
      this.side.lay();
    });
    for (const it of ['pointerup', 'pointercancel']) el.addEventListener(it, () => {
      if (!from) return;
      from = null;
      this.el.classList.remove('dragged');
      this.side.changed(this);
    });
    this.el.append(el);
  }
}
