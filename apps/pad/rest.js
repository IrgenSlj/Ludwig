// The keys at rest (B20): out of sight while nothing comes near them, back as the pointer nears their place. Each
// group (the tools, what they draw with, the foot) rests after the pointer was last within `near` key widths of it,
// the tools `group_s` and the plain keys under them `plain_s`, and wakes as it comes that near again. The file key rests on its own, `idle_s` after the last input
// of any kind and only once the others rest, and is the first back on any input. A touch or a pen that lands near a
// resting group wakes it and does not draw; focus wakes the group it lands on. Nothing rests while a column or a
// panel is open, while the values float at the pointer, in full screen (every key is out of sight), under reduced
// motion, or at a time of 0. The times come
// from the display settings (`ludwig_ops::display`); this file only shows and hides.

const GROUPS = {
  file: () => document.querySelectorAll('#rail > .key.mark'),
  tools: () => document.querySelectorAll('#tools > *'),
  values: () => document.querySelectorAll('#values > *'),
  foot: () => document.querySelectorAll('#foot > *, #close'),
};
const OTHERS = ['tools', 'values', 'foot'];
const reduced = matchMedia('(prefers-reduced-motion: reduce)');

export class Rest {
  constructor() {
    this.display = null;
    this.on = false; // whether the keys rest, as last rendered
    this.asleep = new Set();
    this.due = {}; // when each awake group rests, ms
    this.at = null; // the pointer, while it is over the window
    this.boxes = null; // each group's box, until the keys change
    this.swallowed = new Set(); // pointers whose press only woke keys
    this.timer = 0;
    this.next = Infinity; // when the timer fires, ms
    const opt = { capture: true, passive: true };
    addEventListener('pointermove', (e) => this.moved(e), opt);
    addEventListener('wheel', (e) => this.moved(e), opt);
    addEventListener('pointerdown', (e) => this.pressed(e), { capture: true });
    for (const t of ['pointerup', 'pointercancel']) addEventListener(t, (e) => this.lifted(e), { capture: true });
    addEventListener('pointerout', (e) => e.relatedTarget || (this.at = null), opt);
    addEventListener('keydown', () => this.input(), opt);
    addEventListener('focusin', (e) => this.focused(e.target), opt);
    addEventListener('resize', () => (this.boxes = null), opt);
    reduced.addEventListener('change', () => this.display && this.render(this.display));
  }

  /** The display settings as the pad sent them, and whether it is in full screen; the keys may have changed too. */
  render(display, full = false) {
    this.display = display;
    this.full = full;
    this.boxes = null;
    const was = this.on;
    this.on = this.rests();
    if (!this.on) {
      for (const g of [...this.asleep]) this.wake(g);
      this.due = {};
      clearTimeout(this.timer);
      this.timer = 0;
    } else if (!was) {
      for (const g of Object.keys(GROUPS)) this.stay(g); // every group counts from now
    }
  }

  /** Whether the keys rest at all. */
  rests() {
    const d = this.display;
    if (!d || this.full || d.motion === 'reduced' || (d.motion === 'system' && reduced.matches)) return false;
    return d.rest.idle_s > 0 || d.rest.group_s > 0 || d.rest.plain_s > 0;
  }

  moved(e) {
    if (this.swallowed.has(e.pointerId)) e.stopPropagation();
    this.at = { x: e.clientX, y: e.clientY };
    this.input();
    for (const g of OTHERS) if (this.near(g, this.at)) this.stay(g);
  }

  pressed(e) {
    const at = { x: e.clientX, y: e.clientY };
    const woken = Object.keys(GROUPS).filter((g) => this.asleep.has(g) && this.near(g, at));
    this.moved(e);
    if (!woken.length || e.target.closest?.('.key')) return;
    // The press only woke keys: it reaches nothing under them, and draws nothing.
    e.stopPropagation();
    e.preventDefault();
    this.swallowed.add(e.pointerId);
  }

  lifted(e) {
    if (e.pointerType === 'touch') this.at = null;
    if (this.swallowed.delete(e.pointerId)) e.stopPropagation();
  }

  focused(el) {
    for (const g of Object.keys(GROUPS)) if ([...GROUPS[g]()].some((k) => k.contains(el))) this.stay(g);
  }

  /** Any input: the file key is first back, and rests `idle_s` after the last. */
  input() {
    if (this.on) this.stay('file');
  }

  /** Wakes a group and puts off its rest. */
  stay(g) {
    if (!this.on) return;
    this.wake(g);
    const r = this.display.rest;
    const s = g === 'file' ? r.idle_s : g === 'tools' ? r.group_s : r.plain_s;
    this.due[g] = s > 0 ? performance.now() + s * 1000 : Infinity;
    if (!this.timer || this.due[g] < this.next) this.arm(); // else the timer set fires sooner and settles then
  }

  wake(g) {
    if (this.asleep.delete(g)) document.body.classList.remove(`rest-${g}`);
  }

  arm() {
    clearTimeout(this.timer);
    this.next = Math.min(...Object.values(this.due));
    const wait = Math.max(0, this.next - performance.now()) + 20;
    this.timer = Number.isFinite(this.next) ? setTimeout(() => this.settle(), wait) : 0;
  }

  /** The groups whose time is up rest, unless something holds them. */
  settle() {
    this.timer = 0;
    if (!this.on) return;
    const now = performance.now();
    const open = document.querySelector('#column.on, .panel.on, #note.on');
    const order = [...OTHERS, 'file']; // the file key rests last
    for (const g of order) {
      if (this.asleep.has(g) || !(this.due[g] <= now)) continue;
      const held =
        open ||
        (g === 'values' && document.querySelector('#values.near')) ||
        (g !== 'file' && this.at && this.near(g, this.at)) ||
        (g === 'file' && OTHERS.some((o) => !this.asleep.has(o) && this.boxOf(o))) ||
        [...GROUPS[g]()].some((k) => k.contains(document.activeElement));
      if (held) {
        this.stay(g);
        continue;
      }
      delete this.due[g];
      this.asleep.add(g);
      document.body.classList.add(`rest-${g}`);
    }
    this.arm();
  }

  /** A group's box on screen, or null when it has no keys. */
  boxOf(g) {
    this.boxes ??= { key: document.querySelector('#tools > .key')?.offsetWidth || 48 };
    if (!(g in this.boxes)) {
      let box = null;
      for (const k of GROUPS[g]()) {
        const r = k.getBoundingClientRect();
        if (!r.width) continue;
        box = box
          ? {
              l: Math.min(box.l, r.left),
              t: Math.min(box.t, r.top),
              r: Math.max(box.r, r.right),
              b: Math.max(box.b, r.bottom),
            }
          : { l: r.left, t: r.top, r: r.right, b: r.bottom };
      }
      this.boxes[g] = box;
    }
    return this.boxes[g];
  }

  /** Whether `at` is within the wake distance of group `g`. */
  near(g, at) {
    const box = this.boxOf(g);
    if (!box) return false;
    const dx = Math.max(box.l - at.x, 0, at.x - box.r);
    const dy = Math.max(box.t - at.y, 0, at.y - box.b);
    return Math.hypot(dx, dy) <= this.display.rest.near * this.boxes.key;
  }
}
