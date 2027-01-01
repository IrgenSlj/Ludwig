// The palette of watercolour (7.4, A12): pans of paint, a cup of coffee, a glass of water, and slots to mix in, at the foot of the window while
// Watercolour is in hand. The brush takes a pan's paint; in a slot it leaves a brushful, stirs, and lifts with the colour
// that is under it. The paint module works the slots out (crates/paint/src/tray.rs); the pad is only told the brush's colour.
// The browser keeps what was mixed last in each slot.

import { h } from './dom.js';
import { withPaint } from './dry.js';
import { keyIcon } from './icons.js';

const KEPT = 'ludwig.palette/1';
const PANS = [
  ['Lemon', '#f5dc2f'],
  ['Ochre', '#c9923e'],
  ['Scarlet', '#dc4a34'],
  ['Rose', '#c9386a'],
  ['Ultramarine', '#34489e'],
  ['Sky blue', '#1c86b8'],
  ['Green', '#2c8068'],
  ['Sienna', '#9a5230'],
  ['Umber', '#64483a'],
  ['Grey', '#48525e'],
];
const COFFEE = '#7c5230';
const WATER = '#ffffff';
const SLOTS = 6;
/** Cells along a slot's side, and steps that what lies in it makes in a frame. */
const SIDE = 64;
const STEPS = 2;
/** The module's answer where there is nothing. */
const NONE = 0xffffffff;
const MIDDLE = [SIDE / 2, SIDE / 2];

const number = (colour) => parseInt(colour.slice(1), 16);
const named = (n) => `#${n.toString(16).padStart(6, '0')}`;

function stored() {
  try {
    const all = JSON.parse(localStorage.getItem(KEPT));
    return Array.from({ length: SLOTS }, (_, n) => (/^#[0-9a-f]{6}$/.test(all?.[n]) ? all[n] : null));
  } catch {
    return Array(SLOTS).fill(null); // nothing is kept, or storage is blocked
  }
}

export class Palette {
  /** `send(cmd)` runs a pad command. */
  constructor(send) {
    Object.assign(this, { send, colour: WATER, kept: null, sponge: false, runs: new Set(), asked: 0 });
    const pan = (name, colour, more = '') => h('button', { type: 'button', class: `pan ${more}`, title: name, 'aria-label': name, style: `--c:${colour}`, onclick: () => this.take(colour) });
    this.load = h('i', { class: 'load', role: 'img' });
    this.slots = Array.from({ length: SLOTS }, (_, n) => this.slot(n));
    this.cloth = h('button', { type: 'button', class: 'cloth', title: 'Sponge: wipes the slots you press', 'aria-label': 'Sponge', 'aria-pressed': 'false', onclick: () => this.wipes(!this.sponge) }, keyIcon('eraser'));
    const box = (cls, all) => {
      const el = h('div', { class: cls });
      el.append(...all);
      return el;
    };
    this.el = h('div', { id: 'palette', role: 'group', 'aria-label': 'Palette', hidden: '' });
    this.el.append(
      this.load,
      box('pans', PANS.map(([name, colour]) => pan(name, colour))),
      box('slots', this.slots),
      box('glasses', [pan('Coffee', COFFEE, 'cup'), pan('Water: a clean brush', WATER, 'glass'), this.cloth]),
    );
    document.body.append(this.el);
  }

  slot(n) {
    const el = h('canvas', { width: SIDE, height: SIDE, class: 'slot', role: 'button', tabindex: '0', 'aria-label': `Slot ${n + 1}`, title: 'Mix here: press and stir' });
    const at = (e) => {
      const r = el.getBoundingClientRect();
      return [((e.clientX - r.left) / r.width) * SIDE, ((e.clientY - r.top) / r.height) * SIDE];
    };
    let held = null;
    el.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || held !== null) return;
      e.preventDefault();
      if (this.sponge) return this.empty(n);
      held = e.pointerId;
      el.setPointerCapture(held);
      this.press(n, at(e));
    });
    el.addEventListener('pointermove', (e) => e.pointerId === held && this.stir(n, at(e)));
    const end = (e) => {
      if (e.pointerId !== held) return;
      held = null;
      this.lift(n);
    };
    el.addEventListener('pointerup', end);
    el.addEventListener('pointercancel', end);
    el.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' && e.key !== ' ') return;
      e.preventDefault();
      if (this.sponge) return this.empty(n);
      this.mix(n, this.colour);
      this.lift(n);
    });
    return el;
  }

  /** The pad's state: shown while Watercolour is in hand, with what is on its brush. */
  render(s) {
    const on = s.current === 'watercolour' && withPaint(() => true) === true;
    this.el.hidden = !on;
    if (!on) return;
    this.colour = s.style.pen.colour ?? PANS[5][1];
    this.load.style.setProperty('--c', this.colour);
    this.load.setAttribute('aria-label', this.colour === WATER ? 'On the brush: water' : `On the brush: ${this.colour}`);
    if (!this.kept) this.fill();
  }

  /** What was mixed last time lies in the slots again. */
  fill() {
    this.kept = stored();
    this.kept.forEach((colour, n) => {
      if (!colour) return;
      for (let k = 0; k < 3; k++) this.mix(n, colour);
      withPaint((x) => x.tray_lift(n));
    });
  }

  take(colour) {
    this.wipes(false);
    this.colour = colour;
    this.send({ do: 'style', colour });
  }

  wipes(on) {
    this.sponge = on;
    this.cloth.setAttribute('aria-pressed', String(on));
    this.el.classList.toggle('wipes', on);
  }

  press(n, [x, y]) {
    withPaint((m) => m.tray_press(n, x, y, number(this.colour)));
    this.show(n);
  }

  stir(n, [x, y]) {
    withPaint((m) => m.tray_stir(n, x, y));
    this.show(n);
  }

  /** A brushful in the middle, stirred round once. */
  mix(n, colour) {
    withPaint((m) => m.tray_press(n, ...MIDDLE, number(colour)));
    for (const [x, y] of [[42, 32], [32, 42], [22, 32], [32, 22], MIDDLE]) this.stir(n, [x, y]);
  }

  lift(n) {
    const got = withPaint((m) => m.tray_lift(n) >>> 0);
    if (got === null || got === NONE) return;
    this.keep(n, named(got));
    this.take(named(got));
  }

  empty(n) {
    withPaint((m) => m.tray_empty(n));
    this.keep(n, null);
    this.show(n);
  }

  keep(n, colour) {
    this.kept[n] = colour;
    try {
      localStorage.setItem(KEPT, JSON.stringify(this.kept));
    } catch {
      // The slots hold it until the page is left.
    }
  }

  /** Draws a slot in the next frame, and on while what lies in it runs. */
  show(n) {
    this.runs.add(n);
    this.asked ||= requestAnimationFrame(() => {
      this.asked = 0;
      const all = [...this.runs];
      this.runs.clear();
      for (const k of all) {
        const goes = withPaint((m) => m.tray_go(k, STEPS));
        withPaint((m) => this.slots[k].getContext('2d').putImageData(picture(m, k), 0, 0));
        if (goes) this.show(k);
      }
    });
  }
}

function picture(m, n) {
  const long = m.tray_picture(n);
  return new ImageData(new Uint8ClampedArray(m.memory.buffer, m.io_ptr(), long).slice(), SIDE, SIDE);
}
