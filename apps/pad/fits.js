// The keys that fit what is chosen (T7, V246): a quick click of the right button at rest, or two fingers tapped, opens them where
// it happened, the last command on top. The wheel clicked opens the same with the usual commands of the mode as pictures and the latest
// ones as rows (V393). The pad says which (crates/sketchbook/src/pad/fitting.rs); this file paints them.

import { h, esc, letters } from './dom.js';
import { icon } from './icons.js';
import { QUICK, TAP } from './pointer3d.js';
import { Popup } from './popup.js';

/** The icons of commands that have none of their own. */
const LIKE = { put_on_layer: 'layers', hide_layer: 'layers', layer_alone: 'eye', delete: 'remove' };
const row = (e, last, run) =>
  h('button', { class: last ? 'fit last' : 'fit', 'data-run': last ? 'again' : e.id, title: last ? `${e.name}: the last command again` : null, onclick: run },
    `${icon(LIKE[e.id] ?? e.id, 20) || '<svg width="20" height="20"></svg>'}<span>${esc(e.name)}</span>${letters(last ? { by: 'Space' } : e)}`);

/** The layer commands stand in a row of words: no sign tells them apart. */
const WORDS = { put_on_layer: 'Put on', work_on_layer: 'Work on', hide_layer: 'Hide', lock_layer: 'Lock', layer_alone: 'Alone', show_layers: 'Show all' };
const tile = (e, run) =>
  h('button', { class: WORDS[e.id] ? 'tile word' : 'tile', 'data-run': e.id, title: e.by ? `${e.name} (${e.by})` : e.name, 'aria-label': e.name, onclick: run }, WORDS[e.id] ?? icon(e.id, 24));

/** Tells of the wheel clicked on `el`: let go where it was pressed, at once, and not twice. `tell` has the event. */
export function wheelClicks(el, tell) {
  let from = null;
  el.addEventListener('pointerdown', (e) => { from = e.pointerType === 'mouse' && e.button === 1 ? e : null; });
  el.addEventListener('pointermove', (e) => { if (from && Math.hypot(e.clientX - from.clientX, e.clientY - from.clientY) > TAP) from = null; });
  el.addEventListener('auxclick', (e) => {
    if (e.button === 1 && e.detail < 2 && from && e.timeStamp - from.timeStamp < QUICK) tell(e);
    from = null;
  });
}

export class Fits extends Popup {
  /** `act(id)` starts a command; `zero()` is where the pad's own px begin on the page. */
  constructor(send, act, zero) {
    super('fits', 'What fits what is chosen');
    Object.assign(this, { send, act, zero });
    this.el.addEventListener('keydown', (e) => {
      const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
      if (!step) return;
      const all = [...this.body.querySelectorAll('.fit')];
      all[(all.indexOf(document.activeElement) + step + all.length) % all.length]?.focus();
      e.preventDefault();
      e.stopPropagation();
    });
    // A press beside them only puts them away: on the sheet and on a view it does nothing more, but for the wheel, which moves those.
    // The right button opens them anew, and a drag with it, which scrolls the sheet or turns the view, puts them away.
    window.addEventListener('pointerdown', (e) => {
      if (!this.open || this.el.contains(e.target)) return;
      const over = e.target instanceof Element && e.target.closest('canvas, .eye');
      if (over && e.button === 2) return void (this.from = [e.clientX, e.clientY]);
      this.close();
      if (over && e.button !== 1) e.stopPropagation(), e.preventDefault();
    }, true);
    window.addEventListener('pointermove', (e) => {
      if (this.open && e.buttons === 2 && this.from && Math.hypot(e.clientX - this.from[0], e.clientY - this.from[1]) > 8) this.close();
    }, true);
  }

  /** Open while the pad says so. */
  render(s) {
    const now = s.fits ? JSON.stringify(s.fits) : null;
    if (now === this.shown) return;
    this.shown = now;
    this.gone();
    if (!now) return;
    const { at, chosen, again, keys, usual, latest } = s.fits;
    const zero = this.zero();
    const [x, y] = [zero.left + at[0], zero.top + at[1]];
    this.title = () => (chosen ? `${chosen} chosen` : 'Nothing chosen');
    const tiles = h('div', { class: 'tiles', role: 'group', 'aria-label': 'Usual commands' });
    const all = usual.map((k) => tile(k, () => (this.close(), this.act(k.id))));
    const words = all.findIndex((t) => t.classList.contains('word'));
    if (words >= 0) all.splice(words, 0, h('span', { class: 'of' }, 'Layers'));
    tiles.append(...all);
    this.rows = () => [
      usual.length > 0 && tiles,
      again && row(again, true, () => (this.close(), this.send({ do: 'again' }))),
      ...[...keys, ...latest].map((k) => row(k, false, () => (this.close(), this.act(k.id)))),
    ];
    this.at = { left: x + 4, right: x - 4, top: y - 8 };
    this.el.classList.add('on');
    this.el.classList.toggle('wide', usual.length > 0);
    this.held = false;
    super.fill();
    this.body.querySelector('.fit')?.focus({ preventScroll: true, focusVisible: false });
  }

  /** The rows stand as they were opened, and the focus on one of them. */
  fill() {}

  /** Out of sight, and without the focus: the next key is the sheet's at once. */
  gone() {
    if (this.el.contains(document.activeElement)) document.activeElement.blur();
    return super.close();
  }

  /** Closed here, the pad is told; what is chosen stays. */
  close() {
    const was = this.gone();
    if (was) this.send({ do: 'aside' });
    return was;
  }
}
