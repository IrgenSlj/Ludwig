// A window that hangs from the top (design system, `Panel`: the file window and the menu of a view): its name and a few quiet
// words, rows that scroll, and a foot. It lies over everything, never folds to a line, and goes on its close key, on Escape and
// on a press beside it.

import { esc, h, onPressOutside } from './dom.js';
import { Popup } from './popup.js';

/** Room under it, px. */
const BELOW = 12;
/** It never begins higher than this, where the mark and the names of the views end, px. */
const LEAST = 66;

export class Hanging extends Popup {
  constructor(id, label) {
    super(id, label);
    this.el.classList.add('hang');
    this.name.innerHTML = `<b>${esc(label)}</b>`;
    this.sub = h('span', { class: 'sub' });
    this.name.append(this.sub);
    this.foot = h('div', { class: 'foot' });
    this.el.append(this.foot);
    this.el.addEventListener('keydown', (e) => this.steps(e));
    window.addEventListener('resize', () => this.at && this.place());
  }

  /** Opens under `anchor`. `parts()` gives `{ sub, rows, foot }` at every `fill`, `where()` its left side and its top, px. */
  hang(anchor, parts, where) {
    Object.assign(this, { parts, where, anchor });
    this.pressed = !anchor.matches(':focus-visible'); // by the mouse or a finger, and not by the keys
    this.show(anchor, () => '', () => []);
    anchor.setAttribute('aria-expanded', 'true');
  }

  /** What it hangs under is another key now. */
  follow(anchor) {
    if (anchor === this.anchor) return;
    this.anchor.setAttribute('aria-expanded', 'false');
    anchor.setAttribute('aria-expanded', 'true');
    this.anchor = anchor;
    this.unlisten?.();
    this.unlisten = onPressOutside([this.el, anchor], () => this.close());
  }

  fill() {
    if (!this.at || this.held) return;
    const { sub, rows, foot } = this.parts();
    // What is typed is not taken away under the person's hand, and the focus stays on the key it was on.
    if (this.el.contains(document.activeElement) && document.activeElement.matches('input')) return;
    const stops = () => [...this.el.querySelectorAll('button')];
    const at = stops().indexOf(document.activeElement);
    const { scrollTop } = this.body;
    this.sub.textContent = sub;
    this.body.replaceChildren(...rows.filter(Boolean));
    this.foot.replaceChildren(...foot.filter(Boolean));
    this.body.scrollTop = scrollTop;
    if (at >= 0) stops()[at]?.focus({ preventScroll: true });
    this.place();
  }

  /** Builds the rows again after a key of its own: a field that is typed in is left first, and what was typed is kept. */
  again() {
    this.held = false;
    if (this.el.contains(document.activeElement)) document.activeElement.blur();
    this.fill();
  }

  place() {
    const { width } = this.el.getBoundingClientRect();
    let [left, below] = this.where(width);
    // In a low view it begins higher, so that all of it is seen where the window has the room.
    const tall = this.el.offsetHeight - this.body.offsetHeight + this.body.scrollHeight;
    const top = Math.min(below, Math.max(LEAST, innerHeight - BELOW - tall));
    // Then it lies beside its key where there is room, never over it: the second of two taps is the key's.
    const key = this.anchor?.getBoundingClientRect();
    if (key && top < key.bottom && left < key.right && left + width > key.left && key.left - width >= 16) left = key.left - width - 8;
    Object.assign(this.el.style, { left: `${Math.max(8, Math.min(left, innerWidth - width - 8))}px`, top: `${top}px`, maxHeight: `${innerHeight - top - BELOW}px` });
  }

  close() {
    if (!super.close()) return false;
    this.anchor.setAttribute('aria-expanded', 'false');
    // Escape would draw a ring on the key that the mouse pressed, for as long as it had the focus.
    if (this.pressed) this.anchor.blur();
    return true;
  }

  /** The arrows go from key to key in a row. */
  steps(e) {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    const row = by && e.target.matches('button') && e.target.closest('[role=group]');
    if (!row) return;
    const all = [...row.querySelectorAll('button')];
    all.at((all.indexOf(e.target) + by) % all.length).focus();
    e.preventDefault();
  }
}

/** Has a press by mouse on `el` count as it goes down, so that a hand still on its way does not lose it by letting go beside (V620). A finger, which
 * may be about to scroll, and the keyboard count with the click. */
export function atOnce(el, run) {
  let counted = false;
  el.addEventListener('pointerdown', (e) => {
    counted = e.pointerType === 'mouse' && e.button === 0;
    if (counted) run();
  });
  el.addEventListener('click', (e) => (e.detail && counted ? undefined : run()));
  return el;
}

/** A small picture with its name under it: `{ name, title, says, on, run, look }`, `look` an element or an address. */
export function pictured({ name, title, says, on, run, look, more }) {
  const el = h('button', { class: 'pictured', title: title ?? name, 'aria-pressed': on === undefined ? null : String(on), onclick: run, ...more });
  const sheet = h('span', { class: 'sheet-of' });
  if (typeof look === 'string') sheet.append(h('img', { src: look, alt: '' }));
  else if (look) sheet.append(look);
  el.append(sheet, h('span', { class: 'of' }, esc(name)));
  if (says) el.append(h('span', { class: 'says' }, esc(says)));
  return el;
}
