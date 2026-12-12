// The context bar: the style controls the active tool reads (the pad lists them in `chrome.controls`), as
// small round keys. Each one sends a style command; the pad's chrome state says which is on.

import { h, esc } from './dom.js';
import { icon } from './icons.js';

const SIZES = [
  ['fine', 'Fine'],
  ['medium', 'Medium'],
  ['bold', 'Bold'],
];
const DASHES = [
  ['solid', 'Solid'],
  ['dashed', 'Dashed'],
  ['dotted', 'Dotted'],
  ['dash_dot', 'Dash dot'],
];
const PATTERNS = [
  ['lines45', 'Diagonal lines'],
  ['cross', 'Crossed lines'],
  ['lines0', 'Level lines'],
  ['grid', 'Grid'],
  ['dash45', 'Diagonal dashes'],
  ['dots', 'Dots'],
  ['solid', 'Solid'],
];

export class Context {
  constructor(bar, send) {
    this.bar = bar;
    this.send = send;
    this.shown = ''; // the control list the bar was built for
  }

  render(s) {
    const list = s.controls.join();
    if (list !== this.shown) this.build(s);
    const pen = s.style.pen;
    this.mark('size', pen.size);
    this.mark('dash', pen.dash);
    this.mark('pattern', s.style.pattern);
    this.mark('colour', pen.colour || 'medium');
    const own = this.bar.querySelector('[data-colour="medium"] .chip');
    if (own) own.style.background = pen.colour ? 'transparent' : s.ink;
    const pick = this.bar.querySelector('input[type=color]');
    if (pick && document.activeElement !== pick) pick.value = s.ink;
    this.bar.classList.toggle('on', s.controls.length > 0);
  }

  build(s) {
    this.shown = s.controls.join();
    const parts = s.controls.map((c) => this[c](s));
    this.bar.replaceChildren(...parts.flatMap((p, i) => (i ? [h('span', { class: 'rule' }), p] : [p])));
  }

  /** Presses the control's button whose value is `value`. */
  mark(control, value) {
    for (const b of this.bar.querySelectorAll(`[data-${control}]`)) {
      b.setAttribute('aria-pressed', String(b.dataset[control] === value));
    }
  }

  wrap(label, buttons) {
    const g = h('div', { class: 'ctl', role: 'group', 'aria-label': label });
    g.append(...buttons);
    return g;
  }

  mini(attrs, title, html, onclick) {
    return h('button', { class: 'mini', title, 'aria-label': title, onclick, ...attrs }, `<span class="face">${html}</span>`);
  }

  size() {
    return this.wrap(
      'Nib size',
      SIZES.map(([id, name]) =>
        this.mini({ 'data-size': id }, name, icon(id, 20), () => this.send({ do: 'style', size: id })),
      ),
    );
  }

  dash() {
    return this.wrap(
      'Line',
      DASHES.map(([id, name]) =>
        this.mini({ 'data-dash': id }, name, icon(id, 20), () => this.send({ do: 'style', dash: id })),
      ),
    );
  }

  pattern() {
    return this.wrap(
      'Fill pattern',
      PATTERNS.map(([id, name]) =>
        this.mini({ 'data-pattern': id }, name, icon(`p_${id}`, 20), () => this.send({ do: 'style', pattern: id })),
      ),
    );
  }

  colour(s) {
    const chip = (colour, name) =>
      this.mini({ 'data-colour': colour }, name, `<i class="chip" style="background:${colour}"></i>`, () =>
        this.send({ do: 'style', colour }),
      );
    const own = this.mini({ 'data-colour': 'medium' }, 'The instrument’s own colour', '<i class="chip own"></i>', () =>
      this.send({ do: 'style', colour: 'medium' }),
    );
    const input = h('input', {
      type: 'color',
      'aria-label': 'Any colour',
      onchange: (e) => this.send({ do: 'style', colour: e.target.value }),
    });
    const any = h('label', { class: 'mini any', title: 'Any colour' }, '<span class="face"><i class="chip">+</i></span>');
    any.append(input);
    return this.wrap('Colour', [own, ...s.palette.map((p) => chip(p.colour, esc(p.name))), any]);
  }
}
