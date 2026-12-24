// The size wheel: a line beside the rail, turned like a thumb wheel, for a size the pad keeps as a number (a nib's, a
// note's, the eraser circle's). The drum follows the hand: drag along it, or scroll over it or over its key. Each bit it
// turns is a command with the place it stands at, in stops (`turn`); the pad says which size that is, and rests lightly on
// the ones worth finding again. The Fine key under it, or Shift, makes the drum ten times as long, for every size between.
// The arrow keys go a stop, and a double tap brings the default size back. It shows no roller, only the line as a wedge under a
// red hairline, all its stops scaled by one factor to fit the drum, so turning it shows the line grow or thin; the readout
// samples the actual width, dash and colour (a spot for letters, a ring for the eraser's circle) and what the size draws on
// the paper. Nothing here decides a size: the stops, their widths, the pattern, the default and the readout come from the pad.

import { h } from './dom.js';
import { key } from './keys.js';

/** Travel of the drum, in CSS px, from one stop to the next. */
const STEP_PX = 14;
/** How many times as long the drum is when it is turned finely. */
const FINE = 10;
/** What the drum travels for each px scrolled; one notch of a mouse wheel turns it a stop at most. */
const SCROLLED = 0.5;
/** A scroll that pauses this long, ms, has ended. */
const PAUSE_MS = 160;
/** A press that moves less than this, px, is a tap. */
const SLOP_PX = 3;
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

/** The same as it is turned: hundredths of a mm, and thousandths when it is turned finely. */
function reading(s, fine) {
  const x = s.wheel.mm;
  return x.toFixed((x >= 10 ? 1 : 2) + (fine ? 1 : 0));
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
  /** `turn(to, fine)` sends where the drum stands, in stops, `set(c, v)` a size. */
  constructor({ turn, set }) {
    this.turn = turn;
    this.set = set;
    this.c = null;
    this.s = null;
    /** Where the hand has the drum, in stops; `null` while it rests on the size. */
    this.place = null;
    this.walk = null;
    this.pause = 0;
    this.shift = false;
    this.tapped = -Infinity;
    this.el = h('div', { class: 'wheel', role: 'slider', tabindex: '0', 'aria-valuemin': '0' });
    this.drum = this.el.appendChild(h('div', { class: 'drum' }));
    this.wedge = this.drum.appendChild(document.createElementNS('http://www.w3.org/2000/svg', 'svg'));
    this.wedge.setAttribute('class', 'wedge');
    this.wedge.setAttribute('aria-hidden', 'true');
    this.wedge.setAttribute('preserveAspectRatio', 'none');
    this.out = this.el.appendChild(h('div', { class: 'out' }));
    const title = 'Fine: ten times slower (Shift)';
    this.key = key(false, { title, 'aria-label': title, 'aria-pressed': 'false' }, '<span class="read">Fine</span>');
    this.key.addEventListener('click', () => this.finely(!this.kept));
    this.el.addEventListener('pointerdown', (e) => this.down(e));
    this.el.addEventListener('pointermove', (e) => this.drag(e.clientX, e.clientY, e.shiftKey));
    this.el.addEventListener('pointerup', (e) => this.release(e.timeStamp));
    this.el.addEventListener('pointercancel', () => this.release());
    this.el.addEventListener('wheel', (e) => this.scroll(e), { passive: false });
    this.el.addEventListener('keydown', (e) => this.keydown(e));
  }

  /** Whether the Fine key is down. */
  get kept() {
    return this.key.getAttribute('aria-pressed') === 'true';
  }

  /** Whether it is turned finely: by its key, or for as long as Shift is held. */
  get fine() {
    return this.kept || this.shift;
  }

  /** Puts the Fine key down, or lets it up. */
  finely(on) {
    this.key.setAttribute('aria-pressed', String(on));
    if (this.s?.wheel) this.show();
  }

  /** Shows the size from chrome `s`. */
  update(s, label) {
    this.c = s.wheel.control;
    this.s = s;
    this.el.setAttribute('aria-label', label);
    this.drawWedge(s);
    this.show();
  }

  /** Lays the drum where it stands, and writes the readout. */
  show() {
    const { stops, at, line, px } = this.s.wheel;
    const step = STEP_PX * (this.fine ? FINE : 1);
    this.el.classList.toggle('turning', this.place !== null);
    this.wedge.style.height = `${(stops.length - 1) * step}px`;
    this.drum.style.setProperty('--turn', `${-(this.place ?? at) * step}px`);
    const text = `${reading(this.s, this.fine)} mm`;
    this.el.setAttribute('aria-valuemax', String(stops.length - 1));
    this.el.setAttribute('aria-valuenow', at.toFixed(1));
    this.el.setAttribute('aria-valuetext', text);
    const opacity = this.s.style.pen.opacity ?? 1;
    const ink = this.s.ink_shown || this.s.ink;
    const sig = `${this.c}|${px}|${text}|${ink}|${opacity}|${line}`;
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
    // Stop j sits STEP_PX * j below the hairline before the turn; the drum's turn lifts the place it stands at to it.
    const left = half.map((r, j) => `${(c - r).toFixed(2)},${j * STEP_PX}`);
    const right = half.map((r, j) => `${(c + r).toFixed(2)},${j * STEP_PX}`).reverse();
    const tall = (widths.length - 1) * STEP_PX;
    this.wedge.setAttribute('viewBox', `0 0 ${most} ${tall}`);
    this.wedge.setAttribute('width', String(most));
    this.wedge.style.left = `calc(50% - ${most / 2}px)`;
    this.wedge.innerHTML = `<polygon points="${[...left, ...right].join(' ')}" fill="${ink}" fill-opacity="${opacity}"/>`;
  }

  /** Rolls the drum on by `px` (up is larger) and sends where it stands now. */
  roll(px, shift) {
    this.shift = shift;
    const was = this.place ?? this.s.wheel.at;
    const last = this.s.wheel.stops.length - 1;
    this.place = Math.min(Math.max(was + px / (STEP_PX * (this.fine ? FINE : 1)), 0), last);
    if (Math.round(was) !== Math.round(this.place)) navigator.vibrate?.(4);
    this.show();
    if (this.place !== was) this.turn(this.place, this.fine);
  }

  /** The hand has let go: the drum comes to rest on the size. */
  settle() {
    clearTimeout(this.pause);
    this.place = null;
    this.shift = false;
    if (this.s?.wheel) this.show();
  }

  down(e) {
    if (e.button !== 0) return;
    e.preventDefault();
    this.el.setPointerCapture(e.pointerId);
    this.grab(e.clientY);
  }

  /** Starts turning from height `y`: from the wheel itself, or a hold on its key (the column passes it on). */
  grab(y) {
    this.settle(); // a scroll just before may have left the drum elsewhere
    this.walk = { y, moved: false };
  }

  drag(_x, y, shift = false) {
    const w = this.walk;
    if (!w) return;
    if (!w.moved && Math.abs(w.y - y) < SLOP_PX) return;
    const px = w.moved ? w.y - y : 0;
    w.moved = true;
    w.y = y;
    this.roll(px, shift);
  }

  /** Ends a turn; whether the wheel moved. A tap on the wheel itself (at time `t`) that follows another resets it. */
  release(t) {
    const w = this.walk;
    this.walk = null;
    if (w && !w.moved && t !== undefined) {
      if (t - this.tapped < TAP_MS) {
        this.tapped = -Infinity;
        this.reset();
      } else this.tapped = t;
    }
    this.settle();
    return !!w?.moved;
  }

  /** Back to the default size. */
  reset() {
    navigator.vibrate?.(4);
    this.set(this.c, this.s.wheel.default);
  }

  scroll(e) {
    e.preventDefault();
    // Shift turns a mouse wheel sideways on some systems.
    const by = (e.deltaY || e.deltaX) * (e.deltaMode === 1 ? 16 : 1) * SCROLLED;
    this.roll(-Math.min(Math.max(by, -STEP_PX), STEP_PX), e.shiftKey);
    clearTimeout(this.pause);
    this.pause = setTimeout(() => this.settle(), PAUSE_MS);
  }

  keydown(e) {
    const all = this.s.wheel.stops.length * FINE; // past the end, however finely it is turned
    const n = { ArrowUp: 1, ArrowDown: -1, PageUp: 4, PageDown: -4, Home: -all, End: all }[e.key];
    if (n === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    this.roll(n * STEP_PX, e.shiftKey);
    this.settle();
  }
}
