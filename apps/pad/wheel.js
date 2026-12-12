// The size wheel: a ridged thumb wheel beside the rail for a size the pad keeps as a number (a nib's, a note's, the
// eraser circle's). It turns through the stops the pad lists (`chrome.wheel`), and each stop it rests on is a style
// command. Drag along it, turn the scroll wheel over it or over its key, or use the arrow keys; a double tap brings
// the default size back. The readout is what the size draws as it lands on the paper. Nothing here decides a size:
// the stops, the default and the readout come from the pad.

import { h } from './dom.js';

/** Travel along the wheel, in CSS px, that turns it one stop; the ridges are half that apart. */
const STEP_PX = 14;
/** Scroll travel that turns it one stop: a mouse wheel's notch. */
const NOTCH = 100;
/** The widest preview spot, px. */
const SPOT_PX = 40;
/** Two taps on the wheel this close, ms, bring the default size back. */
const TAP_MS = 350;

/** Whether control `c` is the tool's size wheel. */
export function isWheel(c, s) {
  return s.wheel?.control === c;
}

/** What the size draws, in mm on the paper, written short: 0.35, 1.2, 24. */
export function mm(s) {
  const x = s.wheel.mm;
  return x >= 10 ? String(Math.round(x)) : String(Number(x.toPrecision(2)));
}

/** The stop nearest `v` by ratio. */
function nearest(stops, v) {
  const i = stops.findIndex((x) => x >= v);
  if (i <= 0) return i < 0 ? stops.length - 1 : 0;
  return stops[i] / v < v / stops[i - 1] ? i : i - 1;
}

export class Wheel {
  /** `set(c, v)` sends the size. */
  constructor(set) {
    this.set = set;
    this.c = null;
    this.s = null;
    this.walk = null;
    this.acc = 0;
    this.tapped = -Infinity;
    this.el = h('div', { class: 'wheel', role: 'slider', tabindex: '0', 'aria-valuemin': '0' });
    this.drum = this.el.appendChild(h('div', { class: 'drum' }));
    this.out = this.el.appendChild(h('div', { class: 'out' }));
    this.el.addEventListener('pointerdown', (e) => this.down(e));
    this.el.addEventListener('pointermove', (e) => this.drag(e.clientX, e.clientY));
    this.el.addEventListener('pointerup', (e) => this.release(e.timeStamp));
    this.el.addEventListener('pointercancel', () => this.release());
    this.el.addEventListener('wheel', (e) => this.scroll(e), { passive: false });
    this.el.addEventListener('keydown', (e) => this.keydown(e));
  }

  /** Shows the size from chrome `s`. */
  update(s, label) {
    this.c = s.wheel.control;
    this.s = s;
    const stops = s.wheel.stops;
    const v = this.value();
    const i = nearest(stops, v);
    const text = `${mm(s)} mm`;
    this.el.setAttribute('aria-label', label);
    this.el.setAttribute('aria-valuemax', String(stops.length - 1));
    this.el.setAttribute('aria-valuenow', String(i));
    this.el.setAttribute('aria-valuetext', text);
    if (!this.walk) this.drum.style.setProperty('--turn', `${-i * STEP_PX}px`);
    const d = Math.min(s.wheel.px, SPOT_PX);
    const spot = this.c === 'radius' ? 'spot ring' : 'spot';
    const sig = `${this.c}|${v}|${text}|${s.ink}`;
    if (this.out.dataset.shows === sig) return;
    this.out.dataset.shows = sig;
    this.out.innerHTML = `<i class="${spot}" style="width:${d}px;height:${d}px;--c:${s.ink}"></i><b>${text}</b>`;
  }

  value() {
    return this.c === 'radius' ? this.s.style.radius : this.s.style.pen.size;
  }

  /** Turns `n` stops from the stop nearest the value (up is larger). */
  turn(n, from = nearest(this.s.wheel.stops, this.value())) {
    const stops = this.s.wheel.stops;
    const j = Math.min(Math.max(from + n, 0), stops.length - 1);
    if (stops[j] === this.value()) return;
    navigator.vibrate?.(4);
    this.set(this.c, stops[j]);
  }

  down(e) {
    if (e.button !== 0) return;
    e.preventDefault();
    this.el.setPointerCapture(e.pointerId);
    this.grab(e.clientY);
  }

  /** Starts turning from height `y`: from the wheel itself, or a hold on its key (the column passes it on). */
  grab(y) {
    this.walk = { y, from: nearest(this.s.wheel.stops, this.value()), moved: false };
  }

  drag(_x, y) {
    const w = this.walk;
    if (!w) return;
    const dy = w.y - y;
    w.moved ||= Math.abs(dy) >= STEP_PX / 2;
    this.drum.style.setProperty('--turn', `${-w.from * STEP_PX - dy}px`);
    this.turn(Math.round(dy / STEP_PX), w.from);
  }

  /** Ends a turn; whether the wheel moved. A tap on the wheel itself (at time `t`) that follows another resets it. */
  release(t) {
    const w = this.walk;
    const moved = !!w?.moved;
    this.walk = null;
    if (w && !moved && t !== undefined) {
      if (t - this.tapped < TAP_MS) {
        this.tapped = -Infinity;
        this.reset();
      } else this.tapped = t;
    }
    if (this.s?.wheel) this.update(this.s, this.el.getAttribute('aria-label'));
    return moved;
  }

  /** Back to the default size. */
  reset() {
    const d = this.s.wheel.default;
    if (d === this.value()) return;
    navigator.vibrate?.(4);
    this.set(this.c, d);
  }

  scroll(e) {
    e.preventDefault();
    this.acc += e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
    const n = Math.trunc(this.acc / NOTCH);
    if (!n) return;
    this.acc -= n * NOTCH;
    this.turn(-n);
  }

  keydown(e) {
    const last = this.s.wheel.stops.length - 1;
    const i = nearest(this.s.wheel.stops, this.value());
    const n = { ArrowUp: 1, ArrowDown: -1, PageUp: 4, PageDown: -4, Home: -i, End: last - i }[e.key];
    if (n === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    this.turn(n);
  }
}
