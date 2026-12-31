// Rounded-square keys and the column of smaller keys one opens beside the rail. A key acts
// on a tap (a tool key picks its group's last tool; a value key opens its choices). Holding any key opens its
// column; still holding, sliding up or down walks through its keys (or onto one), and letting go picks the key
// the walk rests on. A column may hold a wheel instead (`wheel.js`), which the same hold turns. A mouse or pen
// resting on a group key for a second previews its column at half size; coming onto it brings it to full size,
// and leaving both closes it. Nothing here decides: a pick is a pad command.

import { h, onPressOutside, railEdge } from './dom.js';

export const HOLD_MS = 350;
/** Vertical travel, in CSS px, that moves a walk one key on: shorter than a key, so a thumb's slide covers a group. */
const STEP_PX = 28;
/** A pointer resting this long on a key previews its column. */
const PEEK_MS = 1000;
/** A preview closes this long after the pointer has left both the key and the column. */
const LEAVE_MS = 400;

/** A rail key: `big` for a group, else the small size every other key has. */
export function key(big, attrs, html = '') {
  return h('button', { class: big ? 'key' : 'key s', ...attrs }, html);
}

/** The one column of keys open beside the rail. */
export class Column {
  constructor(el) {
    this.el = el;
    this.anchor = null;
    this.unlisten = null;
    this.walk = null;
    this.wheel = null;
    this.previewed = false;
    this.leave = 0;
    this.coming = null; // listens while the pointer is on its way to a preview
    el.addEventListener('keydown', (e) => this.keydown(e));
    el.addEventListener('pointerenter', () => this.stay());
    el.addEventListener('pointerleave', () => this.away());
  }

  /**
   * Shows `items` beside `anchor`; `grid` lays them so many across, or as many as the window has room for, `rows` one row a group, each row's keys and then
   * its name (a `.group`); `named` keeps each key's name in sight; `focus` moves the keyboard in. A `wheel` among
   * them takes the hold that opened the column (`grab`, `drag`, `release`) instead of a walk through the keys.
   * A `preview` closes again when the pointer goes.
   */
  show(anchor, items, { grid = false, rows = false, named = false, focus = false, label = '', wheel = null, preview = false } = {}) {
    if (this.anchor !== anchor) this.close();
    this.anchor = anchor;
    this.wheel = wheel;
    this.previewed = preview;
    this.stay();
    this.el.replaceChildren(...items);
    this.el.classList.toggle('grid', !!grid);
    if (grid) this.el.style.setProperty('--across', grid);
    this.el.classList.toggle('rows', rows);
    this.el.classList.toggle('named', named);
    this.el.classList.add('on');
    this.el.setAttribute('aria-label', label);
    anchor.setAttribute('aria-expanded', 'true');
    this.place();
    this.unlisten?.();
    this.unlisten = onPressOutside([this.el, anchor], () => this.close());
    if (focus) (this.el.querySelector('[aria-pressed="true"]') || this.el.firstElementChild)?.focus();
  }

  /** Whether the column shows `anchor`'s choices. */
  shows(anchor) {
    return this.anchor === anchor;
  }

  /** Whether a preview of `anchor` may open: nothing is open, or only another key's preview. */
  free(anchor) {
    return !this.anchor || (this.previewed && this.anchor !== anchor);
  }

  /** The pointer is back on the previewed key or its column. */
  stay() {
    clearTimeout(this.leave);
    this.coming?.abort();
  }

  /** The pointer has left the key or the column: a preview closes unless it comes back. */
  away() {
    this.stay();
    if (!this.previewed) return;
    const late = () => (this.leave = setTimeout(() => this.previewed && this.close(), LEAVE_MS));
    late();
    // On its way to the column, however slanted, the pointer comes nearer to it with each move, and it stays open.
    const r = this.el.getBoundingClientRect();
    let least = Infinity;
    this.coming = new AbortController();
    addEventListener('pointermove', ({ clientX: x, clientY: y }) => {
      const off = Math.hypot(Math.max(r.left - x, 0, x - r.right), Math.max(r.top - y, 0, y - r.bottom));
      if (off < least - 1) {
        if (least < Infinity) clearTimeout(this.leave), late();
        least = off;
      }
    }, { signal: this.coming.signal });
  }

  /** Marks the column's keys pressed where `on(key)` says so. */
  mark(on) {
    for (const k of this.keys()) k.setAttribute('aria-pressed', String(on(k)));
  }

  /** The column's keys in reading order; a group's name is not one. */
  keys() {
    return [...this.el.querySelectorAll(':scope > .key')];
  }

  /** The keys as laid out, a row each; and `k`'s row and place in it, -1 when it is not a key here. */
  where(k) {
    const rows = [];
    for (const key of this.keys()) {
      const last = rows.at(-1);
      if (last && last[0].offsetTop === key.offsetTop) last.push(key);
      else rows.push([key]);
    }
    const r = rows.findIndex((row) => row.includes(k));
    return { rows, r, c: r < 0 ? -1 : rows[r].indexOf(k) };
  }

  /** The key `dr` rows from `k`, wrapping round or held at the ends, at `k`'s place or its row's last. */
  below(k, dr, wrap) {
    const { rows, r, c } = this.where(k);
    if (r < 0) return rows[0]?.[0];
    const n = rows.length;
    const to = wrap ? (((r + dr) % n) + n) % n : Math.min(Math.max(r + dr, 0), n - 1);
    return rows[to][Math.min(c, rows[to].length - 1)];
  }

  /** A list with its names that is taller than the window stands in as many columns as it needs, read row by row. */
  folds() {
    const { el } = this;
    el.classList.remove('folded');
    const room = innerHeight - document.getElementById('modes').getBoundingClientRect().bottom - 16;
    if (!el.classList.contains('named') || el.offsetHeight <= room) return;
    const names = [...el.querySelectorAll('.name')].map((n) => n.offsetWidth);
    el.style.setProperty('--across', Math.ceil(el.offsetHeight / room));
    el.style.setProperty('--name', `${Math.max(...names) + 26}px`);
    el.classList.add('folded');
  }

  /** Centred on the anchor, clear of the rail and of the switch of the modes, inside the window. */
  place() {
    const k = this.anchor.getBoundingClientRect();
    this.folds();
    const height = this.el.offsetHeight;
    const top = Math.min(k.top + k.height / 2 - height / 2, innerHeight - height - 8);
    // Beside the rail, or beside a key floating out of it (the values at the pointer), on the side with room.
    let left = Math.max(railEdge(), k.right) + 14;
    if (left + this.el.offsetWidth > innerWidth - 8) left = Math.max(8, k.left - 14 - this.el.offsetWidth);
    this.el.style.left = `${left}px`;
    const modes = document.getElementById('modes').getBoundingClientRect(); // empty while the switch is hidden
    const least = left < modes.right && innerHeight - height - 8 > modes.bottom ? modes.bottom + 8 : 8;
    this.el.style.top = `${Math.max(top, least)}px`;
    this.wheel?.placePreview();
  }

  close() {
    if (!this.anchor) return false;
    const anchor = this.anchor;
    this.anchor = null;
    this.wheel?.finely(false);
    this.wheel = null;
    this.previewed = false;
    this.stay();
    this.unlisten?.();
    this.unlisten = null;
    const focused = this.el.contains(document.activeElement);
    this.el.classList.remove('on');
    this.el.replaceChildren();
    anchor.setAttribute('aria-expanded', 'false');
    if (focused) anchor.focus();
    return true;
  }

  /** The column's key under a point. */
  at(x, y) {
    const el = document.elementFromPoint(x, y)?.closest('.key');
    return el && this.el.contains(el) ? el : null;
  }

  /** Starts a walk from the pressed key, at the held pointer's height `y` (a hold has just opened the column). */
  grab(y) {
    if (this.wheel) return this.wheel.grab(y);
    const keys = this.keys();
    const start = keys.find((k) => k.getAttribute('aria-pressed') === 'true') ?? keys[0];
    this.walk = { y, start, at: null, moved: false };
  }

  /** Follows the held pointer: a key under it wins; else each step of travel up or down moves one row on. */
  drag(x, y, shift) {
    if (this.wheel) return this.wheel.drag(x, y, shift);
    const w = this.walk;
    if (!w) return;
    let hot = this.at(x, y);
    if (!hot) {
      const dy = y - w.y;
      if (!w.moved && Math.abs(dy) < STEP_PX / 2) return;
      hot = this.below(w.start, Math.round(dy / STEP_PX), false);
    }
    w.moved = true;
    if (hot === w.at) return;
    w.at = hot;
    for (const k of this.keys()) k.classList.toggle('hot', k === hot);
    navigator.vibrate?.(4);
  }

  /** A hold taken away (the pointer cancelled): nothing is picked. */
  cancel() {
    this.walk = null;
    this.wheel?.release();
  }

  /**
   * Ends the walk and picks the key it rests on, or ends a turn of the wheel where it rests; a hold let go without
   * moving leaves the column open for a tap.
   */
  release(x, y) {
    if (this.wheel) {
      if (this.wheel.release()) this.close();
      return;
    }
    const w = this.walk;
    this.walk = null;
    const hot = this.at(x, y) || (w?.moved ? w.at : null);
    for (const k of this.keys()) k.classList.remove('hot');
    hot?.click();
  }

  /** Up and down go a row, round from the ends; left and right along it; left from a row's first key closes. */
  keydown(e) {
    const k = document.activeElement;
    const { rows, r, c } = this.where(k);
    if (e.key === 'Escape' || (e.key === 'ArrowLeft' && c <= 0)) {
      e.preventDefault();
      e.stopPropagation();
      this.close();
      return;
    }
    const to = {
      ArrowDown: () => this.below(k, 1, true),
      ArrowUp: () => this.below(k, -1, true),
      ArrowRight: () => rows[r]?.[c + 1],
      ArrowLeft: () => rows[r][c - 1],
    }[e.key]?.();
    if (!to) return;
    e.preventDefault();
    to.focus();
  }
}

/**
 * Wires a rail key: a quick tap calls `tap(keyboard)`; holding calls `open(false)` and starts a walk through the
 * open column, and letting go picks where it rests. Enter and Space tap, the right arrow opens. With `preview`, a
 * mouse or pen resting on the key calls `preview()` to show its column.
 */
export function bind(el, column, { tap, open, preview = null }) {
  let hold = null;
  let rest = 0;
  const cancel = () => {
    if (hold) clearTimeout(hold.timer);
    hold = null;
  };
  if (preview) {
    el.addEventListener('pointerenter', (e) => {
      if (e.pointerType === 'touch' || e.buttons) return;
      column.stay();
      rest = setTimeout(() => column.free(el) && preview(), PEEK_MS);
    });
    el.addEventListener('pointerleave', () => {
      clearTimeout(rest);
      if (column.shows(el)) column.away();
    });
  }
  el.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    clearTimeout(rest);
    e.preventDefault();
    try {
      el.setPointerCapture(e.pointerId);
    } catch {
      // The pointer is already gone; its release still comes here.
    }
    cancel();
    const mine = { pointer: e.pointerId, opened: false, y: e.clientY };
    mine.timer = setTimeout(() => {
      mine.opened = true;
      open(false);
      if (column.shows(el)) column.grab(mine.y);
    }, HOLD_MS);
    hold = mine;
  });
  el.addEventListener('pointermove', (e) => {
    if (hold && e.pointerId === hold.pointer) {
      hold.y = hold.opened ? hold.y : e.clientY;
      if (hold.opened) column.drag(e.clientX, e.clientY, e.shiftKey);
    }
  });
  el.addEventListener('pointerup', (e) => {
    const was = hold;
    if (!was || e.pointerId !== was.pointer) return;
    cancel();
    if (was.opened) column.release(e.clientX, e.clientY);
    else tap(false);
  });
  el.addEventListener('pointercancel', () => {
    if (hold?.opened) column.cancel();
    cancel();
  });
  el.addEventListener('contextmenu', (e) => e.preventDefault());
  el.addEventListener('click', (e) => e.detail === 0 && tap(true));
  el.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowRight' || e.key === 'ContextMenu') {
      e.preventDefault();
      open(true);
    }
  });
}
