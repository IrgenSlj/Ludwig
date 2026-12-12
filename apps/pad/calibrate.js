// The screen's size: a card outline drawn at the screen's px per mm, matched by hand against a real card held to
// the glass, and a ruler to check it. The pad keeps the scale shown while the size changes, so a page at 1:50
// stays at 1:50, now true on this screen; the size is kept for the next visit.

import { h } from './dom.js';
import { Panel } from './panel.js';

/** An ID-1 card (bank and identity cards), in mm. */
const CARD = [85.6, 53.98];
/** What a screen is taken to have until it is measured: 96 px to the inch. */
const NOMINAL = 96 / 25.4;
const MIN = 2.5;
const MAX = 8;

export class Calibrate extends Panel {
  /** `send(cmd)` runs a pad command. */
  constructor(panel, send) {
    super(panel);
    this.send = send;
    this.card = h('div', { class: 'card', 'aria-hidden': 'true' });
    this.ruler = h('div', { class: 'ruler', 'aria-hidden': 'true' }, '<span>50 mm</span>');
    this.read = h('output', { class: 'label' });
    const to = (v) => this.send({ do: 'calibrate', px_per_mm: Math.min(MAX, Math.max(MIN, v)) });
    this.range = h('input', {
      type: 'range',
      min: String(MIN),
      max: String(MAX),
      step: '0.01',
      'aria-label': 'Screen px per mm',
      oninput: (e) => to(Number(e.target.value)),
    });
    const row = h('div', { class: 'row' });
    row.append(this.range, this.read);
    const foot = h('div', { class: 'row' });
    foot.append(
      h('button', { onclick: () => to(this.mm - 0.01), 'aria-label': 'Smaller' }, '−'),
      h('button', { onclick: () => to(this.mm + 0.01), 'aria-label': 'Larger' }, '+'),
      h('button', { onclick: () => to(NOMINAL) }, 'As the screen says'),
    );
    panel.append(
      h('p', { class: 'note' }, 'Hold a bank card to the screen and slide until the outline fits it.'),
      this.card,
      row,
      this.ruler,
      foot,
    );
    this.mm = NOMINAL;
  }

  render(s) {
    this.mm = s.px_per_mm;
    const tall = innerHeight > innerWidth;
    const [w, hgt] = tall ? [CARD[1], CARD[0]] : CARD;
    this.panel.style.setProperty('--mm', `${s.px_per_mm}px`);
    this.card.style.width = `calc(var(--mm) * ${w})`;
    this.card.style.height = `calc(var(--mm) * ${hgt})`;
    if (document.activeElement !== this.range) this.range.value = String(s.px_per_mm);
    this.read.textContent = `${s.px_per_mm.toFixed(2)} px/mm`;
    if (this.open) this.place();
  }
}
