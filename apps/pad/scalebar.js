// The scale bar (V285): a key at the foot beside the rail, where the sheet is to scale: equal parts of a round length, which
// the pad gives. A press opens its window over it: how the bar looks, or that only its key is there, and how long it is.
// Both stand in the display settings.

import { h, esc, railEdge } from './dom.js';
import { PanelFrame } from './panelframe.js';
import { note, oneOf } from './popup.js';

const LOOKS = [['blocks', 'Blocks'], ['line', 'Line'], ['none', 'None']];
const LONG = [['short', 'Short'], ['medium', 'Medium'], ['long', 'Long']];
const TIMES = { short: 0.5, medium: 1, long: 2 };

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
  /** `over` is the key whose row the window stands in, right over the bar; `choose` changes what is shown. */
  constructor(el, side, over, choose) {
    Object.assign(this, { el, bar: null, on: false, choose, set: { bar: 'blocks', bar_length: 'medium' } });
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

  fill() {
    if (!this.on) return;
    const row = (label, all, what) => oneOf(label, all.map(([value, text]) => ({ value, text, title: text, pressed: this.set[what] === value })), (v) => this.choose({ [what]: v }));
    this.frame.rows.replaceChildren(row('Look', LOOKS, 'bar'), ...(this.set.bar === 'none' ? [note('Its key stays.')] : [row('Length', LONG, 'bar_length')]));
  }

  /** `bar` as the pad tells it, none where the sheet has no scale; `shown` says how it looks and how long it is. */
  render(bar, shown) {
    this.bar = bar ?? null;
    const other = shown.bar !== this.set.bar || shown.bar_length !== this.set.bar_length;
    this.set = shown;
    if (other) this.fill();
    if (!bar && this.on) this.toggle();
    this.paint();
  }

  paint() {
    const { el, bar } = this;
    const look = this.set.bar;
    const long = TIMES[this.set.bar_length];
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
