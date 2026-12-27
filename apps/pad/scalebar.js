// The scale bar (V285): a key at the foot beside the rail, where the sheet is to scale: equal parts of a round length, which
// the pad gives. A press opens its window over it: how the bar looks, or that only its key is there, and how long it is.
// The browser keeps both.

import { h, esc, railEdge } from './dom.js';
import { ours } from './own.js';
import { PanelFrame } from './panelframe.js';
import { note, oneOf } from './popup.js';

const KEPT = ours('ludwig.scalebar/1');
const LOOKS = [['blocks', 'Blocks'], ['line', 'Line'], ['none', 'None']];
const LONG = [[0.5, 'Short'], [1, 'Medium'], [2, 'Long']];

/** `parts` equal parts, `px` long together: filled in turn, or a line with a stroke at each end of a part. */
function drawn(look, px, parts) {
  const part = px / parts;
  const at = [...Array(parts).keys()].map((i) => i * part);
  const cells = at.map((x, i) => `<rect x="${(0.5 + x).toFixed(2)}" y="2.5" width="${part.toFixed(2)}" height="5"${i % 2 ? '' : ' class="dark"'}/>`);
  const ticks = [...at, px].map((x, i) => `M${(0.5 + x).toFixed(2)} ${i % parts ? 5 : 1}V9.5`);
  const inside = look === 'line' ? `<path d="M.5 9.5H${(0.5 + px).toFixed(2)}${ticks.join('')}"/>` : cells.join('');
  return `<svg width="${Math.ceil(px + 1)}" height="10" aria-hidden="true">${inside}</svg>`;
}

/** The label of a length `k` times as long: `1 m` by half is `500 mm`. */
export function longer(label, k) {
  const [n, unit] = label.split(' ');
  const mm = Number(n) * (unit === 'm' ? 1000 : 1) * k;
  return mm >= 1000 ? `${+(mm / 1000).toFixed(3)} m` : `${+mm.toFixed(3)} mm`;
}

export class ScaleBar {
  /** `over` is the key whose row the window stands in, right over the bar. */
  constructor(el, side, over) {
    Object.assign(this, { el, bar: null, on: false, set: { look: 'blocks', long: 1 } });
    try {
      const { look, long } = JSON.parse(localStorage.getItem(KEPT)) ?? {};
      if (LOOKS.some(([id]) => id === look)) this.set.look = look;
      if (LONG.some(([k]) => k === long)) this.set.long = long;
    } catch { /* blocked, or not ours: as it comes */ }
    this.win = document.body.appendChild(h('div', { id: 'scale-bar', class: 'popup', role: 'group', 'aria-label': 'Scale bar' }));
    el.addEventListener('click', () => this.toggle());
    this.frame = new PanelFrame(side, this.win, { id: 'scale', name: 'Scale bar', sign: drawn('blocks', 20, 4), toggle: () => this.toggle(), way: 'left' });
    this.frame.by = over;
  }

  toggle() {
    if (this.frame.bring()) return;
    this.on = !this.on;
    this.el.setAttribute('aria-pressed', String(this.on));
    this.fill();
    this.frame.show(this.on);
  }

  choose(what) {
    Object.assign(this.set, what);
    try {
      localStorage.setItem(KEPT, JSON.stringify(this.set));
    } catch { /* it holds until the page is left */ }
    this.paint();
    this.fill();
  }

  fill() {
    if (!this.on) return;
    const row = (label, all, what) => oneOf(label, all.map(([value, text]) => ({ value, text, title: text, pressed: this.set[what] === value })), (v) => this.choose({ [what]: v }));
    this.frame.rows.replaceChildren(row('Look', LOOKS, 'look'), ...(this.set.look === 'none' ? [note('Its key stays.')] : [row('Length', LONG, 'long')]));
  }

  /** `bar` as the pad tells it; none where the sheet has no scale. */
  render(bar) {
    this.bar = bar ?? null;
    if (!bar && this.on) this.toggle();
    this.paint();
  }

  paint() {
    const { el, bar } = this;
    const { look, long } = this.set;
    const shows = bar ? `${(bar.px * long).toFixed(1)}|${bar.parts}|${bar.label}|${look}` : '';
    if (el.dataset.shows === shows) return;
    el.dataset.shows = shows;
    el.classList.toggle('on', Boolean(bar));
    if (!bar) return;
    const label = longer(bar.label, long);
    el.innerHTML = look === 'none' ? drawn('blocks', 20, 4) : `${drawn(look, bar.px * long, bar.parts)}<span class="read">${esc(label)}</span>`;
    el.title = look === 'none' ? 'Scale bar' : `Scale bar: ${label}`;
    el.setAttribute('aria-label', el.title);
    el.style.left = `max(${railEdge() + 14}px, calc(var(--part-left, 0px) + 14px))`;
  }
}
