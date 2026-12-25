// The windows beside the keys at the bottom right (design system, `Panel`): the command line lowest, then the AI window,
// then the properties. One alone stands open; as soon as two are there both fold to a line. On a phone one is there at a
// time, and the others are keys. Which one the person keeps open, how large it is and where they put it is kept by the browser.

import { ABOVE, LEAST, PHONE, measures, stack, width } from './tiles.js';

const STORE = 'ludwig.frames/1';

function stored() {
  try {
    const kept = JSON.parse(localStorage.getItem(STORE));
    return kept && typeof kept === 'object' ? kept : {};
  } catch {
    return {}; // blocked, or not ours
  }
}

export class Frames {
  /** `changed()` hears that a window opened or folded. */
  constructor(changed) {
    this.kept = stored();
    this.all = []; // from the lowest up
    this.hears = changed;
    this.touched = 0;
    this.there = 0;
    this.lastly = null; // the one used last, which a phone shows
    for (const it of ['resize', 'views']) addEventListener(it, () => this.lay());
    // A press on the sheet folds a window that is not kept open.
    document.addEventListener('pointerdown', (e) => {
      if (!(e.target instanceof Element) || !e.target.closest('canvas, .eye')) return;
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

  /** A window comes or goes; `fresh` says that it has something new to show, which one alone opens for. */
  show(frame, on, fresh = false) {
    const comes = on && !frame.on;
    if (on === frame.on && !fresh) return this.lay();
    frame.on = on;
    if (!on) frame.over = frame.stands = frame.held = false;
    if (comes) this.touch(frame);
    const there = this.all.filter((w) => w.on && !w.moved);
    if (there.length === 1 && (there.length !== this.there || fresh)) there[0].stands = true;
    if (there.length > 1 && comes) for (const w of there) w.stands = false;
    if (comes && frame.moved) frame.stands = true; // away from the others it stands as one alone
    this.there = there.length;
    this.changed();
  }

  /** Brings back the line of a window that is there while a phone shows another: whether it did. */
  bring(frame) {
    if (!frame.on || !this.phone || this.lastly === frame) return false;
    this.touch(frame);
    this.changed();
    return true;
  }

  touch(frame) {
    if (this.lastly === frame) return;
    this.lastly = frame;
    frame.used = ++this.touched;
    if (this.phone) for (const w of this.all) if (w !== frame) w.over = w.stands = false;
    this.lay();
  }

  changed(frame = null) {
    if (frame) this.touch(frame);
    this.lay();
    this.kept = Object.fromEntries(this.all.map(({ id, kept, wide, high, moved }) => [id, { kept, wide, high, moved }]));
    try {
      localStorage.setItem(STORE, JSON.stringify(this.kept));
    } catch { /* a browser that keeps nothing still has it until the page is left */ }
    this.hears();
  }

  /** Whether a window this wide is a wide one. */
  wider(px) {
    return px > (width(1, false, innerWidth, innerHeight) + width(1, true, innerWidth, innerHeight)) / 2;
  }

  /** Half the height of the view that lies under the windows. */
  get half() {
    return (parseFloat(document.documentElement.style.getPropertyValue('--view-tall')) || innerHeight) / 2;
  }

  /** Where one that was moved belongs: its left edge, and its foot from the bottom. */
  home(frame) {
    const m = measures(innerWidth, innerHeight);
    return [innerWidth - m.edge - m.row - m.key - frame.el.offsetWidth, m.edge + frame.at() * (m.row + m.gap)];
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
    const beside = shown.filter((w) => phone || !w.moved);
    const across = innerWidth;
    for (const w of shown) {
      const wide = width(beside.length, w.wide, across, innerHeight);
      w.el.style.width = `${wide}px`;
      w.el.classList.toggle('wide', wide > 300);
      w.el.classList.toggle('sized', !phone && Boolean(w.high));
      const below = phone ? m.edge : w.moved?.[1] ?? m.edge + w.at() * (m.row + m.gap);
      const most = Math.max(LEAST, Math.min(w.most?.(below) ?? this.half, innerHeight - ABOVE - below));
      // One that the person made higher is as high as they made it.
      const high = !phone && w.high ? Math.max(LEAST, Math.min(w.high, innerHeight - ABOVE - below)) : null;
      w.body.style.height = high ? `${high - m.row}px` : '';
      w.body.style.maxHeight = `${(high ?? most) - m.row}px`;
      w.tall = m.row + w.body.offsetHeight;
    }
    const laid = stack(beside.map((w) => ({ at: phone ? 0 : w.at(), tall: w.tall, open: w.open, used: w.used })), across, innerHeight);
    const right = m.edge + m.row + m.key;
    beside.forEach((w, i) => this.put(w, laid[i], { right: `${right}px`, left: '' }));
    for (const w of shown.filter((w) => !beside.includes(w))) {
      const left = Math.max(0, Math.min(w.moved[0], innerWidth - w.el.offsetWidth));
      const below = Math.max(0, Math.min(w.moved[1], innerHeight - m.row));
      this.put(w, { below, tall: w.open ? w.tall : m.row }, { left: `${left}px`, right: '' });
    }
    // What they would cover at the foot, the scale and the line about the parts, stands over them.
    const top = laid.length ? Math.max(...laid.map((l) => l.below + l.tall)) : 0;
    const from = phone ? 0 : innerWidth - right - Math.max(0, ...beside.map((w) => parseFloat(w.el.style.width)));
    for (const el of document.querySelectorAll('#bar, #solid-facts')) el.style.setProperty('--lift', top && el.getBoundingClientRect().right > from ? `${top + 12}px` : '0px');
    document.body.classList.toggle('has-window', shown.length > 0);
  }

  put(w, { below, tall }, sides) {
    const open = tall > measures(innerWidth, innerHeight).row;
    const over = this.all.filter((o) => o.moved && o.used < w.used).length;
    Object.assign(w.el.style, { zIndex: String(3 + (w.moved ? over : 0)), bottom: `${below}px`, height: `${tall}px` }, sides);
    w.el.classList.toggle('open', open);
    w.el.classList.toggle('kept', w.kept && open);
    w.body.inert = !open;
    w.sign.setAttribute('aria-expanded', String(open));
  }
}

const ORDER = ['line', 'agent', 'properties'];
