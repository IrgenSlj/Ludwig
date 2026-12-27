// The window that chooses by what things are (G7b, V234; design system, `ChooseBy`). Its key stands beside Select's while that
// is in hand. Each step keeps some of what there is and stands one line lower, further in, like a stair; under it the values
// that would still divide what is left, one list at a time. The pad says what there is (crates/sketchbook/src/pad/choose.rs);
// this file paints it.

import { h, esc, railEdge } from './dom.js';
import { icon, keyIcon } from './icons.js';
import { key } from './keys.js';
import { PanelFrame } from './panelframe.js';
import { note, oneOf } from './popup.js';

const [ASIDE, DEEP] = [16, 5]; // px from the tools to its key; how many steps stand further in
const count = (n, what) => `${n} ${what}${n === 1 ? '' : 's'}`;

export class Sift {
  /** `side` holds the window; `send(cmd)` runs a pad command. */
  constructor(side, send) {
    this.send = send;
    this.by = null; // the list that is looked at
    this.key = key(false, { id: 'choose-key', hidden: '', title: 'Choose by', 'aria-label': 'Choose by', onclick: () => this.toggle() }, keyIcon('choose'));
    const el = h('div', { id: 'sift', class: 'panel', role: 'dialog', 'aria-label': 'Choose by' });
    document.body.append(this.key, el);
    this.frame = new PanelFrame(side, el, { id: 'choose', name: 'Choose by', sign: keyIcon('choose'), key: this.key, toggle: () => this.toggle(), way: 'under' });
    this.clear = h('button', { class: 'does', onclick: () => this.go({}) }, 'Clear');
    this.chosen = h('span', { class: 'f-about', role: 'status' });
    this.frame.last.append(this.chosen, this.clear);
    el.addEventListener('keydown', (e) => {
      if (e.key !== 'Backspace' || !this.steps.length) return;
      e.stopPropagation();
      this.go(this.but(this.steps.length - 1), true);
    });
  }

  toggle() {
    if (!this.frame.bring()) this.send({ do: 'run', id: 'choose' });
  }

  get steps() {
    return this.state?.choose?.steps ?? [];
  }

  /** The steps but the one at `i`, with `more` after them. */
  but(i, more = {}) {
    return { ...Object.fromEntries(this.steps.filter((_, at) => at !== i).map((s) => [s.by, s.is])), ...more };
  }

  /** Where each step, the values under them and the bars stand now: what `moves` starts from. */
  places() {
    const all = new Map();
    for (const el of this.frame.rows.querySelectorAll('.step, .values')) all.set(el.dataset.is, el.getBoundingClientRect().top);
    for (const el of this.frame.rows.querySelectorAll('.value')) all.set(el.dataset.is, el.style.getPropertyValue('--much'));
    return all;
  }

  /** A new step comes in from the value that was pressed, the rows under it make room, and the bars change their length. */
  moves(was) {
    const slide = getComputedStyle(document.documentElement).getPropertyValue('--slide').trim();
    const [, time, easing] = /^([\d.]+)s\s+(.+)$/.exec(slide) ?? [];
    if (!Number(time)) return; // reduced motion
    const timing = { duration: time * 1000, easing };
    for (const el of this.frame.rows.querySelectorAll('.step, .values')) {
      const from = was.get(el.dataset.is) ?? (el.matches('.step') ? this.pressed : undefined);
      const by = from - el.getBoundingClientRect().top;
      if (by) el.animate({ transform: [`translateY(${by}px)`, 'none'] }, timing);
    }
    for (const el of this.frame.rows.querySelectorAll('.value')) {
      const much = was.get(el.dataset.is);
      if (much) el.animate({ width: [much, el.style.getPropertyValue('--much')] }, { ...timing, pseudoElement: '::before' });
    }
  }

  /** Makes the steps; `first` puts the hand on the first value of what is left. */
  go(steps, first = false) {
    this.first = first;
    this.send({ do: 'sift', steps });
  }

  /** `select` is the key of Select, where there is one; `on` says that it is in hand. */
  render(s, select, on) {
    this.state = s;
    const c = s.choose;
    this.key.hidden = !(select && on) && !c;
    document.body.classList.toggle('chooses', !this.key.hidden);
    if (!this.key.hidden) {
      const at = (select ?? document.querySelector('#rail .mark')).getBoundingClientRect();
      this.key.style.left = `${railEdge('#rail .key.mark, #tools .key') + ASIDE}px`;
      this.key.style.top = `${(at.top + at.bottom - this.key.offsetHeight) / 2}px`;
    }
    this.frame.show(Boolean(c));
    const now = c && JSON.stringify([c, this.by, s.status.selected]);
    if (now && now !== this.shown) this.fill(c);
    this.shown = now;
  }

  fill(c) {
    const { steps, offers } = c;
    const chosen = c.solids ? this.state.solids.length : this.state.status.selected;
    this.chosen.innerHTML = `<b>${chosen}</b> chosen`;
    this.clear.disabled = !steps.length;
    this.frame.sub.textContent = steps.length ? `${steps.at(-1).left} of ${c.whole}` : count(c.whole, 'thing');
    const { rows } = this.frame;
    const { scrollTop } = rows;
    const was = this.places();
    if (!c.whole && !c.locked) rows.replaceChildren(note('There is nothing here yet.'), note('Draw something, then choose from it.'));
    else rows.replaceChildren(this.stair(c), this.values(c, offers));
    rows.scrollTop = scrollTop;
    this.moves(was);
    this.pressed = undefined;
    if (this.first) (rows.querySelector('.value') ?? rows.querySelector('.away'))?.focus();
    this.first = false;
  }

  /** A colour has its square and its name. */
  named(by, { is, said }) {
    if (by !== 'colour') return esc(said);
    const name = this.state.palette.find((p) => p.colour.toLowerCase() === is.toLowerCase())?.name ?? said;
    return `<i class="ink" style="--c:${esc(is === 'medium' ? this.state.own : is)}"></i>${esc(name)}`;
  }

  stair({ whole, steps, locked }) {
    const all = h('div', { class: 'stair' });
    const row = (i, name, n, ...more) => {
      const is = i ? `step ${steps[i - 1].by}` : 'all';
      const el = h('div', { class: `step${i === steps.length ? ' last' : ''}`, 'data-is': is, style: `--in:${Math.min(i, DEEP)}` }, `<span>${name}</span><b>${n}</b>`);
      el.append(...more);
      return el;
    };
    const without = h('p', { class: 'note', role: 'status' });
    without.hidden = !locked;
    const tell = (text) => {
      without.textContent = text || (locked ? `${locked} more ${locked === 1 ? 'lies on a locked layer' : 'lie on locked layers'}.` : '');
      without.hidden = !without.textContent;
    };
    tell('');
    all.append(row(0, 'Everything', whole));
    steps.forEach((s, i) => {
      const name = this.named(s.by, s);
      const label = `Take away ${s.said}`;
      const away = h('button', { class: 'ib away', title: label, 'aria-label': label, onclick: () => this.go(this.but(i), true) }, icon('close', 14));
      const el = row(i + 1, name, s.left, away);
      const over = (is) => {
        el.classList.toggle('goes', is);
        tell(is && `Without ${el.firstChild.textContent}: ${s.without}`);
        this.look(is ? this.but(i) : null);
      };
      this.watch(away, over);
      all.append(el);
    });
    all.append(without);
    return all;
  }

  values({ whole, steps }, offers) {
    const box = h('div', { class: 'values', 'data-is': 'values' });
    const left = steps.length ? steps.at(-1).left : whole;
    const list = offers.find((o) => o.by === this.by) ?? offers[0];
    if (!list) {
      box.append(note(left === 1 ? 'This one is left.' : `These ${left} are alike.`));
      return box;
    }
    const tabs = oneOf('', offers.map((o) => ({ value: o.by, text: o.label, pressed: o === list })), (by) => {
      this.by = by;
      this.fill(this.state.choose);
    });
    tabs.setAttribute('aria-label', 'Keep only');
    const most = Math.max(...list.choices.map((o) => o.of));
    box.append(note('Keep only'), tabs, ...list.choices.map((o) => {
      const steps = this.but(-1, { [list.by]: o.is });
      const el = h('button', { class: 'value', style: `--much:${Math.max(3, (80 * o.of) / most)}%`, 'data-is': `${list.by} ${o.is}`, onclick: () => ((this.pressed = el.getBoundingClientRect().top), this.go(steps, true)) }, `<span>${this.named(list.by, o)}</span><b>${o.of}</b>`);
      this.watch(el, (is) => this.look(is ? steps : null));
      return el;
    }));
    return box;
  }

  /** `over(is)` hears of the pointer and of the focus. */
  watch(el, over) {
    el.addEventListener('pointerenter', (e) => e.pointerType !== 'touch' && over(true));
    el.addEventListener('pointerleave', () => over(false));
    el.addEventListener('focus', () => el.matches(':focus-visible') && over(true));
    el.addEventListener('blur', () => over(false));
  }

  /** What the step would choose lights up on the drawing. */
  look(steps) {
    this.send(steps ? { do: 'preview', steps } : { do: 'preview' });
  }
}
