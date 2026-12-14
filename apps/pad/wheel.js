// The size wheel: a line beside the rail, turned like a thumb wheel, for a size the pad keeps as a number (a nib's, a
// note's, the eraser circle's). It turns through the stops the pad lists (`chrome.wheel`), and each stop it rests on is
// a style command. Drag along it, turn the scroll wheel over it or over its key, or use the arrow keys; a double tap
// brings the default size back. It shows no roller, only the line as a wedge under a red hairline, each stop scaled by the same factor
// to fit the drum, so turning it shows the line grow or thin; the readout samples the actual width, dash and
// colour (a spot for letters, a ring for the eraser's circle) and what the size draws on the paper. Nothing here
// decides a size: the stops, their widths, the pattern, the default and the readout come from the pad.

import { h } from './dom.js';

/** Travel along the wheel, in CSS px, that turns it one stop. */
const STEP_PX = 14;
/** Scroll travel that turns it one stop: a mouse wheel's notch. */
const NOTCH = 100;
/** The widest preview spot, px. */
const SPOT_PX = 40;
/** Two taps on the wheel this close, ms, bring the default size back. */
const TAP_MS = 350;
/** The wedge leaves this much of the drum either side, px. */
const WEDGE_MARGIN = 5;
/** The line sample's length, px: at least, and at most when a pattern asks for two periods. */
const SAMPLE_PX = [64, 180];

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

/** A stroke at its actual width in CSS pixels. A long dash cannot limit the thickness. */
function sample(w, line, ink, opacity) {
  const period = line.reduce((a, b) => a + b, 0) * w;
  const long = Math.max(w + 12, Math.min(Math.max(period * 2, SAMPLE_PX[0]), SAMPLE_PX[1]));
  const dash = line.length ? ` stroke-dasharray="${line.map((x) => (x * w).toFixed(2)).join(' ')}"` : '';
  const y = w / 2 + 1;
  const ends = `x1="${w / 2}" y1="${y}" x2="${long - w / 2}" y2="${y}"`;
  const pen = `stroke="${ink}" stroke-opacity="${opacity}" stroke-width="${w}" stroke-linecap="round"${dash}`;
  return `<svg class="sample" width="${long}" height="${w + 2}" aria-hidden="true"><line ${ends} ${pen}/></svg>`;
}

/** A spot as wide as the size draws: letters' height, or the eraser's circle as a ring. */
function spot(px, c, ink) {
  const d = Math.min(px, SPOT_PX);
  return `<i class="${c === 'radius' ? 'spot ring' : 'spot'}" style="width:${d}px;height:${d}px;--c:${ink}"></i>`;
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
    this.wedge = this.drum.appendChild(document.createElementNS('http://www.w3.org/2000/svg', 'svg'));
    this.wedge.setAttribute('class', 'wedge');
    this.wedge.setAttribute('aria-hidden', 'true');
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
    this.drawWedge(s);
    const { line, px } = s.wheel;
    const opacity = s.style.pen.opacity ?? 1;
    const ink = s.ink_shown || s.ink;
    const sig = `${this.c}|${v}|${px}|${text}|${ink}|${opacity}|${line}`;
    if (this.out.dataset.shows !== sig) {
      this.out.dataset.shows = sig;
      this.out.innerHTML = `${line ? sample(px, line, ink, opacity) : spot(px, this.c, ink)}<b>${text}</b>`;
    }
    this.placePreview();
  }

  /** Fits the readout in the viewport without resizing its stroke sample. */
  placePreview() {
    if (!this.el.isConnected) return;
    const wheel = this.el.getBoundingClientRect();
    const [sample, label] = this.out.children;
    const inset = 8;
    this.out.classList.toggle('stacked', sample.getBoundingClientRect().width + label.offsetWidth + 32 > innerWidth - 2 * inset);
    const maxLeft = innerWidth - inset - this.out.offsetWidth;
    const x = Math.max(inset, Math.min(wheel.right + 9, maxLeft));
    const half = this.out.offsetHeight / 2;
    const centre = wheel.top + wheel.height / 2;
    let preferred = centre;
    if (x < wheel.right) {
      preferred = centre + half + inset < innerHeight - inset - half ? centre + half + inset : centre - half - inset;
    }
    const y = Math.max(inset + half, Math.min(preferred, innerHeight - inset - half));
    this.out.style.left = `${x - wheel.left}px`;
    this.out.style.top = `${y - wheel.top}px`;
  }

  /** The drum fits the full ladder by one factor, so its widths never hit a fixed plateau. */
  drawWedge(s) {
    const { widths } = s.wheel;
    const across = document.querySelector('#values .key')?.offsetWidth || 36;
    const most = Math.max(1, across - 2 * WEDGE_MARGIN);
    const ink = s.ink_shown || s.ink;
    const opacity = s.style.pen.opacity ?? 1;
    const sig = `${widths}|${ink}|${opacity}|${most}`;
    if (this.wedge.dataset.shows === sig) return;
    this.wedge.dataset.shows = sig;
    const ratio = Math.min(1, most / Math.max(...widths));
    const half = widths.map((w) => w * ratio / 2);
    const c = most / 2;
    // Stop j sits STEP_PX * j below the hairline before the turn; the drum's turn lifts the one it rests on to it.
    const left = half.map((r, j) => `${(c - r).toFixed(2)},${j * STEP_PX}`);
    const right = half.map((r, j) => `${(c + r).toFixed(2)},${j * STEP_PX}`).reverse();
    const tall = (widths.length - 1) * STEP_PX;
    this.wedge.setAttribute('viewBox', `0 0 ${most} ${tall}`);
    this.wedge.setAttribute('width', String(most));
    this.wedge.style.left = `calc(50% - ${most / 2}px)`;
    this.wedge.setAttribute('height', String(tall));
    this.wedge.innerHTML = `<polygon points="${[...left, ...right].join(' ')}" fill="${ink}" fill-opacity="${opacity}"/>`;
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
    const minTurn = -(this.s.wheel.stops.length - 1) * STEP_PX;
    const turn = Math.max(minTurn, Math.min(0, -w.from * STEP_PX - dy));
    this.drum.style.setProperty('--turn', `${turn}px`);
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
