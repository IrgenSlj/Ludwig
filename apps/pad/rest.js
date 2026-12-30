// The keys at rest (B20): out of sight while nothing comes near them, back as the pointer nears their place. Each
// group (the mode switch, the tools, what they draw with, the foot) rests after the pointer was last within `near`
// key widths of it, the switch and the tools `group_s` and the plain keys under them `plain_s`, and wakes as it comes
// that near again; a touch does not, since the hand rests near the keys. A press on the file key wakes the switch
// beside it (V47). The file key rests on its own, `idle_s` after the last input of any kind
// and only once the others rest, and is the first back on any input. Where a press lands among the resting keys goes
// to the pad with it, and the pad says whether the press woke them (and draws nothing); focus wakes the group it
// lands on. Nothing rests while a column or a panel is open (the command line's window, which is there to stay, does
// not count), while the values float at the pointer, while presenting (every key is out of sight), under reduced
// motion, or at a time of 0.
//
// The page opens with the file key alone, and soon the others appear, one group after another (B26). They begin to rest
// only once the person is in the flow of the work: `STEPS` presses on the sheet or keys, none longer than `GAP_MS` after
// the one before. A pause as long as the file key's time ends the flow: the next input brings every key back, and they stay.
// The times of rest come from the display settings (`ludwig_ops::display`); this file only shows and hides.

const GROUPS = {
  file: () => document.querySelectorAll('#rail > .key.mark'),
  modes: () => document.querySelectorAll('#modes'), // the whole switch, its track too
  tools: () => document.querySelectorAll('#tools > *'),
  values: () => document.querySelectorAll('#values > *'),
  foot: () => document.querySelectorAll('#foot > *'),
  line: () => document.querySelectorAll('#line-key, #ai-key:not(.waits), #choose-key, #scenes-key, #materials-key, #props-key, #assist-key'), // a corner of its own
};
const OTHERS = ['modes', 'tools', 'values', 'foot', 'line'];
const OPEN_MS = 900; // the file key alone, then each group this long after the one before:
const NEXT_MS = 140;
const STEPS = 4; // in the flow from this many on
const GAP_MS = 8000;
const PAUSE_S = 20; // ends the flow where the file key never rests
const reduced = matchMedia('(prefers-reduced-motion: reduce)');

export class Rest {
  constructor() {
    this.display = null;
    this.on = false; // whether the keys rest, as last rendered
    this.asleep = new Set(OTHERS); // as the page's `body` has them, until the keys appear
    this.opened = false;
    this.steps = 0; // presses and keys in quick succession
    this.stepped = -Infinity; // when the last was, and the last input of any kind, ms
    this.last = Infinity;
    this.due = {}; // when each awake group rests, ms
    this.at = null; // the pointer, while it is over the window
    this.boxes = null; // each group's box, until the keys change
    this.landed = null; // the last press: its pointer and the resting groups it is on and near
    this.timer = 0;
    this.next = Infinity; // when the timer fires, ms
    const opt = { capture: true, passive: true };
    addEventListener('pointermove', (e) => this.moved(e), opt);
    addEventListener('wheel', (e) => this.moved(e), opt);
    addEventListener('pointerdown', (e) => this.pressed(e), opt);
    for (const t of ['pointerup', 'pointercancel']) addEventListener(t, (e) => this.lifted(e), opt);
    addEventListener('pointerout', (e) => e.relatedTarget || (this.at = null), opt);
    addEventListener('keydown', (e) => this.typed(e), opt);
    addEventListener('focusin', (e) => this.focused(e.target), opt);
    addEventListener('resize', () => (this.boxes = null), opt);
    reduced.addEventListener('change', () => this.display && this.render(this.display));
  }

  /** The display settings as the pad sent them, and whether it is presenting; the keys may have changed too. */
  render(display, presenting = false) {
    this.display = display;
    this.presenting = presenting;
    this.boxes = null;
    const was = this.on;
    this.on = this.rests();
    if (!this.on) {
      for (const g of [...this.asleep]) this.wake(g);
      document.body.classList.remove('opening');
      this.due = {};
      clearTimeout(this.timer);
      this.timer = 0;
    } else if (!this.opened) {
      this.stay('file');
      OTHERS.forEach((g, i) => setTimeout(() => this.stay(g), OPEN_MS + i * NEXT_MS));
      setTimeout(() => document.body.classList.remove('opening'), OPEN_MS + OTHERS.length * NEXT_MS);
      // The mouse may stand by a key already, from before the settings came: that one is there once all are laid out.
      requestAnimationFrame(() => {
        this.boxes = null;
        if (this.at) for (const g of OTHERS) if (this.near(g, this.at)) this.stay(g);
      });
    } else if (!was) {
      this.pause(); // every group counts from now
    }
    this.opened = true;
  }

  /** Whether the person is in the flow of the work, where the keys may rest. */
  get flow() {
    return this.steps >= STEPS;
  }

  /** A press on the sheet or a key: one more step of the flow, or the first of a new one. */
  step() {
    const now = performance.now();
    if (!this.flow) this.steps = now - this.stepped > GAP_MS ? 1 : this.steps + 1;
    this.stepped = now;
    if (this.steps === STEPS) {
      this.steps++; // once
      for (const g of Object.keys(GROUPS)) if (!this.asleep.has(g)) this.stay(g);
    }
  }

  /** The flow is over: every key shows, and stays until the next. */
  pause() {
    this.steps = 0;
    for (const g of Object.keys(GROUPS)) this.stay(g);
  }

  /** Whether the keys rest at all. */
  rests() {
    const d = this.display;
    if (!d || this.presenting || d.motion === 'reduced' || (d.motion === 'system' && reduced.matches)) return false;
    return d.rest.idle_s > 0 || d.rest.group_s > 0 || d.rest.plain_s > 0;
  }

  moved(e) {
    this.at = { x: e.clientX, y: e.clientY };
    this.input();
    if (e.pointerType !== 'touch') for (const g of OTHERS) if (this.near(g, this.at)) this.stay(g);
  }

  /** Notes the resting groups a press is on and near, before its approach wakes any. */
  pressed(e) {
    const at = { x: e.clientX, y: e.clientY };
    const asleep = [...this.asleep];
    const on = asleep.filter((g) =>
      [...GROUPS[g]()].some((k) => {
        const r = k.getBoundingClientRect();
        return r.width && at.x >= r.left && at.x <= r.right && at.y >= r.top && at.y <= r.bottom;
      }),
    );
    this.landed = { id: e.pointerId, on, near: asleep.filter((g) => this.near(g, at)) };
    this.moved(e);
    if (e.target instanceof Element && e.target.closest('canvas')) this.step();
    if (e.target instanceof Element && e.target.closest('#rail > .key.mark')) this.stay('modes');
  }

  /** Where pointer event `e`'s press landed among the resting keys: 0 clear, 1 near, 2 on a key. */
  place(e) {
    const l = this.landed;
    return l?.id !== e.pointerId ? 0 : l.on.length ? 2 : l.near.length ? 1 : 0;
  }

  /** The pad took the last press as waking the keys it landed on, or near. */
  woke() {
    const l = this.landed;
    if (l) for (const g of l.on.length ? l.on : l.near) this.stay(g);
  }

  /** Whether `e`'s press on a 3D view landed on a resting key: it wakes that and does nothing else, as on the sheet. */
  wakes(e) {
    const on = this.place(e) === 2;
    if (on) this.woke();
    return on;
  }

  lifted(e) {
    if (e.pointerType === 'touch') this.at = null;
  }

  focused(el) {
    for (const g of Object.keys(GROUPS)) if ([...GROUPS[g]()].some((k) => k.contains(el))) this.stay(g);
  }

  typed(e) {
    this.input();
    if (!(e.target instanceof Element && e.target.closest('input, textarea'))) this.step();
  }

  /** Any input: the file key is first back, and rests `idle_s` after the last; after a pause every key is. */
  input() {
    if (!this.on) return;
    const now = performance.now();
    if (this.flow && now - this.last > (this.display.rest.idle_s || PAUSE_S) * 1000) this.pause();
    this.last = now;
    this.stay('file');
  }

  /** Wakes a group and puts off its rest, which comes only in the flow. */
  stay(g) {
    if (!this.on) return;
    this.wake(g);
    const r = this.display.rest;
    const s = g === 'file' ? r.idle_s : g === 'tools' || g === 'modes' ? r.group_s : r.plain_s;
    this.due[g] = s > 0 && this.flow ? performance.now() + s * 1000 : Infinity;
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
    const open = document.querySelector('#column.on, .panel.on:not(.framed), #note.on');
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
    const box = this.display && this.boxOf(g); // the pointer may move before the pad has sent its settings
    if (!box) return false;
    const dx = Math.max(box.l - at.x, 0, at.x - box.r);
    const dy = Math.max(box.t - at.y, 0, at.y - box.b);
    return Math.hypot(dx, dy) <= this.display.rest.near * this.boxes.key;
  }
}
