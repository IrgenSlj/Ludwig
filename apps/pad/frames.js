// The windows beside the keys (design system, `Panel`). At the bottom right the command line is lowest, then the AI window,
// then Assist, the scenes, the materials, Choose by and the properties; at the bottom left the grid's stands over the layers'.
// One whose key is pressed at the right opens, and those that are open stay so and share the height (V402). At the left one alone
// stands open, and two fold to a line. One that comes along with a choice is a line beside the one at work.
// On a phone one is there at a time, whatever its side, and the others are keys. Which one the person keeps open, how large it
// is and where they put it is kept by the browser.

import { ABOVE, LEAST, PHONE, SLIM, TWO, WIDE, asides, measures, most, stack, width } from './tiles.js';

const STORE = 'ludwig.frames/1';

function stored() {
  try {
    const kept = JSON.parse(localStorage.getItem(STORE));
    if (!kept || typeof kept !== 'object') return {};
    // Before a window could be drawn to any width (2026-12-27) it was a wide one or not.
    for (const w of Object.values(kept)) if (typeof w?.wide === 'boolean') w.wide = w.wide ? WIDE : SLIM;
    return kept;
  } catch {
    return {}; // blocked, or not ours
  }
}

export class Frames {
  /** `changed()` hears that a window opened or folded. */
  constructor(changed) {
    this.kept = stored();
    this.all = []; // from the lowest up, on each side
    this.hears = changed;
    this.touched = 0;
    this.there = {}; // how many stand on each side
    this.lastly = null; // the one used last, which a phone shows
    this.hand = null; // the same, until the sheet is pressed: the one at work
    this.count = null; // how many the right ones are as wide as, while the one at work must stay as it is
    for (const it of ['resize', 'views']) addEventListener(it, () => this.lay());
    this.low = [...document.querySelectorAll('#bar, #solid-facts, #confirm, #hint')]; // what stands at the foot, over the windows
    addEventListener('words', () => this.lift()); // they come after the windows are laid
    // A press on the sheet folds a window that is not kept open.
    document.addEventListener('pointerdown', (e) => {
      if (!(e.target instanceof Element) || !e.target.closest('canvas, .eye')) return;
      this.hand = null;
      const open = this.all.filter((w) => w.open && !w.kept);
      for (const w of open) w.over = w.stands = false;
      if (open.length) this.changed();
    }, true);
  }

  get phone() {
    return innerWidth <= PHONE;
  }

  /** Whether a window is open. */
  get some() {
    return this.all.some((w) => w.open);
  }

  add(frame) {
    this.all.push(frame);
    this.all.sort((a, b) => ORDER.indexOf(a.id) - ORDER.indexOf(b.id));
  }

  /** A window comes or goes; `fresh` says that it has something new to show, which one alone opens for, and `along` that its key
   * was not pressed: the one at work then stays open, and as wide as it is. */
  show(frame, on, fresh = false, along = false) {
    const comes = on && !frame.on;
    const still = along && this.hand !== frame && Boolean(this.hand?.open);
    if (on === frame.on && !fresh) return this.lay();
    if (on !== frame.on && frame.way === 'right') this.count = still ? (this.count ?? this.beside('right').length) : null;
    frame.on = on;
    if (!on) frame.over = frame.stands = frame.held = false;
    if (comes && !still) this.touch(frame);
    const there = this.beside(frame.way);
    if (there.length === 1 && (there.length !== this.there[frame.way] || fresh)) there[0].stands = true;
    if (there.length > 1 && comes && !still) {
      if (frame.way === 'right' && !this.phone) frame.stands = true;
      else for (const w of there) w.stands = false;
    }
    // Away from the others it stands as one alone, and so does one that was asked for in a window.
    if (comes && (frame.moved || !frame.key)) frame.stands = true;
    this.there[frame.way] = there.length;
    this.changed();
  }

  /** Those that stand beside their keys on this side. */
  beside(way) {
    return this.all.filter((w) => w.on && !w.moved && w.way === way);
  }

  /** Brings back the line of a window that is there while a phone shows another: whether it did. */
  bring(frame) {
    if (!frame.on || !this.phone || this.lastly === frame) return false;
    this.touch(frame);
    this.changed();
    return true;
  }

  touch(frame) {
    this.hand = frame;
    if (this.lastly === frame) return;
    this.lastly = frame;
    frame.used = ++this.touched;
    if (this.phone) for (const w of this.all) if (w !== frame) w.over = w.stands = false;
    this.lay();
  }

  changed(frame = null) {
    if (frame) this.touch(frame);
    this.lay();
    // Those that are not there yet keep what is known of them.
    this.kept = { ...this.kept, ...Object.fromEntries(this.all.map(({ id, kept, wide, high, moved }) => [id, { kept, wide, high, moved }])) };
    try {
      localStorage.setItem(STORE, JSON.stringify(this.kept));
    } catch { /* a browser that keeps nothing still has it until the page is left */ }
    this.hears();
  }

  /** How large a window may be drawn, px: the least and the most of its width, and of its height with its line. */
  get room() {
    return { wide: [SLIM, width(1, innerWidth, innerWidth, innerHeight)], high: [LEAST, innerHeight - ABOVE] };
  }

  /** Where the line of a window belongs: its left edge, and how far it is from the bottom. */
  home(frame) {
    const m = measures(innerWidth, innerHeight);
    if (this.phone) return [m.edge, m.edge];
    if (frame.way === 'right') return [innerWidth - m.edge - m.row - m.key - frame.el.offsetWidth, m.edge + frame.at() * (m.row + m.gap)];
    const r = (frame.key ?? frame.by).getBoundingClientRect();
    return [(r.left + r.right + m.row) / 2 + m.key, innerHeight - (r.top + r.bottom + m.row) / 2];
  }

  lay() {
    const m = measures(innerWidth, innerHeight);
    const { phone } = this;
    if (phone && !this.lastly?.on) this.lastly = this.all.find((w) => w.on) ?? null;
    const shown = this.all.filter((w) => w.on && (!phone || w === this.lastly));
    for (const w of this.all) {
      const there = shown.includes(w);
      w.el.classList.toggle('on', there);
      for (const it of ['aria-expanded', 'aria-pressed']) w.key?.setAttribute(it, String(there));
    }
    const on = (way) => shown.filter((w) => w.way === way && (phone || !w.moved));
    const right = on('right');
    const left = on('left');
    if (!right.some((w) => w.open)) this.count = null;
    const read = right.filter((w) => w.tight).flatMap((w) => [...w.body.querySelectorAll('.f-rows, .talk')].map((el) => [el, el.scrollTop]));
    for (const w of shown) {
      const wide = width(w.way === 'right' ? (this.count ?? right.length) : 1, w.wide, innerWidth, innerHeight, w.own);
      w.el.style.width = `${wide}px`;
      w.el.classList.toggle('wide', wide > 300);
      w.el.classList.toggle('two', wide >= TWO && !phone); // two columns
      w.el.classList.toggle('sized', !phone && Boolean(w.high));
      this.size(w, most((!phone && w.moved?.[1]) || this.home(w)[1], innerWidth, innerHeight));
    }
    const laid = stack(right.map((w) => ({ at: phone ? 0 : w.at(), tall: w.tall, open: w.open, used: w.used })), innerWidth, innerHeight);
    const edge = m.edge + m.row + m.key;
    right.forEach((w, i) => this.put(w, laid[i], { right: `${edge}px`, left: '' }));
    for (const [el, top] of read) el.scrollTop = top; // measured at its full height, it would have lost its place
    const beside = asides(left.map((w) => ({ open: w.open, aside: w.aside, keyless: !w.key })));
    let next = 0;
    left.forEach((w, i) => {
      w.aside = !phone && beside[i];
      const [from, below] = this.home(w);
      const over = w.aside ? next : 0;
      if (w.aside || !i) next += parseFloat(w.el.style.width) + m.gap;
      this.put(w, { below, tall: w.open ? w.tall : m.row }, { left: `${from + over}px`, right: '' });
    });
    for (const w of shown.filter((w) => w.moved && !phone)) {
      const [x, y] = [Math.min(w.moved[0], innerWidth - w.el.offsetWidth), Math.min(w.moved[1], innerHeight - m.row)].map((n) => Math.max(0, n));
      this.put(w, { below: y, tall: w.open ? w.tall : m.row }, { left: `${x}px`, right: '' });
    }
    const low = phone ? shown : right;
    this.top = Math.max(0, ...low.map((w) => parseFloat(w.el.style.bottom) + parseFloat(w.el.style.height)));
    this.from = phone ? 0 : innerWidth - edge - Math.max(0, ...right.map((w) => parseFloat(w.el.style.width)));
    this.lift();
    // The words about a solid are higher than the room under the windows at the left, so they stand beside those.
    const till = phone ? 0 : Math.max(0, ...left.map((w) => parseFloat(w.el.style.left) + parseFloat(w.el.style.width) + m.gap));
    document.getElementById('solid-facts')?.style.setProperty('--beside', `${till}px`);
    document.body.classList.toggle('has-window', shown.length > 0);
  }

  /** What the windows would cover at the foot, the scale, the line about the parts, a phone's row of options and the key of a finger's Enter, stands
   * over them: on a phone also what comes later, as a window takes its whole width. */
  lift() {
    for (const el of this.low) el.style.setProperty('--lift', this.top && (!this.from || el.getBoundingClientRect().right > this.from) ? `${this.top + 12}px` : '0px');
  }

  /** As high as its rows ask for, `most` at most; one that the person made higher is as high as they made it. */
  size(w, most) {
    const { row } = measures(innerWidth, innerHeight);
    const least = (high) => Math.max(LEAST, Math.min(high, innerHeight - ABOVE));
    const high = !this.phone && w.high ? least(w.high) : null;
    w.body.style.height = high ? `${high - row}px` : '';
    w.body.style.maxHeight = `${(high ?? most) - row}px`;
    w.body.style.minHeight = w.steady && w.held && !high ? `${Math.min(w.tall, most) - row}px` : '';
    w.tall = row + w.body.offsetHeight;
  }

  put(w, { below, tall }, sides) {
    const { row } = measures(innerWidth, innerHeight);
    const open = tall > row;
    w.tight = open && tall < w.tall;
    if (w.tight) Object.assign(w.body.style, { minHeight: '', maxHeight: `${tall - row}px` }); // its share: the rest is scrolled to
    const over = this.all.filter((o) => o.moved && o.used < w.used).length;
    Object.assign(w.el.style, { zIndex: String(3 + (w.moved ? over : 0)), height: `${tall}px`, bottom: `${below}px` }, sides);
    w.el.classList.toggle('open', open);
    w.el.classList.toggle('kept', w.kept && open);
    w.pin.setAttribute('aria-pressed', String(w.kept));
    w.body.inert = !open;
    w.sign.setAttribute('aria-expanded', String(open));
  }
}

const ORDER = ['line', 'agent', 'assist', 'scenes', 'materials', 'choose', 'properties', 'layers', 'grid', 'scale'];
