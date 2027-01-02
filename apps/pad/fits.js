// The window of commands at the pointer (T7, V246, V438): the wheel clicked opens it where it happened, with the usual commands of the mode
// as pictures, over them what hides and locks (V621), under them what fits what is chosen in groups (V557), then the last command and the latest ones as rows (V393); at
// the foot what chooses all that is alike, and the windows of what is chosen. Two fingers tapped bring it too. By Change they are the person's own: a picture pressed goes out, a row pressed comes in. While a tool looks for
// a place it has the snaps for that one place instead (V402). The pad says which (crates/sketchbook/src/pad/fitting.rs, own_keys.rs);
// this file paints them.

import { sign } from './assist.js';
import { h, esc, letters } from './dom.js';
import { icon } from './icons.js';
import { QUICK, TAP } from './pointer3d.js';
import { Popup } from './popup.js';

/** The icons of commands that have none of their own. */
const LIKE = { put_on_layer: 'layers', hide_layer: 'layers', layer_alone: 'eye', delete: 'remove' };
const row = (e, last, run) =>
  h('button', { class: last ? 'fit last' : 'fit', 'data-run': last ? 'again' : e.id, title: last ? `${e.name}: the last command again` : null, onclick: run },
    `${icon(LIKE[e.id] ?? e.id, 20) || '<svg width="20" height="20"></svg>'}<span>${esc(e.name)}</span>${letters(last ? { by: 'Space' } : e)}`);

/** The commands of layers and those of a group stand as words: no sign tells them apart, and the group says what of. */
const WORDS = {
  put_on_layer: 'Put on', work_on_layer: 'Work on', hide_layer: 'Hide', lock_layer: 'Lock', layer_alone: 'Alone', show_layers: 'Show all',
};
const SHORT = {
  swap_hidden: 'Swap hidden', swap_locked: 'Swap locks', same_layer: 'Layer', same_type: 'Type', same_material: 'Material',
  hide_others: 'Hide others', lock_others: 'Lock others', make_block: 'Block', take_apart: 'Unblock', to_front: 'To front', to_back: 'To back', restore: 'Restore',
};
/** The group that stands on top, without its name: what hides and locks (V621). */
const TOP = 'Show';
/** The keys of a group (V557): one that would change nothing is grey, and keeps its place. */
const words = ({ keys, idle }, does) =>
  keys.map((k) => {
    const word = WORDS[k.id] ?? SHORT[k.id] ?? k.name;
    return h('button', { class: 'tile word', 'data-run': k.id, title: k.by ? `${k.name} (${k.by})` : k.name, 'aria-label': k.name, disabled: idle.includes(k.id) ? '' : null, onclick: does(k.id) }, word);
  });
/** A group over what is chosen, its name before it. */
const grouped = (group, does) => {
  const [{ name }, all] = [group, words(group, does)];
  const el = h('div', { class: 'tiles named', role: 'group', 'aria-label': name });
  el.append(h('span', { class: 'of', style: `grid-row:1/span ${Math.ceil(all.length / 3)}` }, name), ...all);
  return el;
};
const tile = (e, run) =>
  h('button', { class: WORDS[e.id] ? 'tile word' : 'tile', 'data-run': e.id, title: e.by ? `${e.name} (${e.by})` : e.name, 'aria-label': e.name, onclick: run }, WORDS[e.id] ?? icon(LIKE[e.id] ?? e.id, 24));

const snap = (id, name, inside, run) => h('button', { class: 'tile snap', 'data-snap': id, title: `${name}, for the next place`, onclick: run }, `${inside}<span>${esc(name)}</span>`);

/** Tells of the wheel clicked on `el`: let go where it was pressed, at once. `tell` has the event; pressed twice it is `twice` instead, as
 * the window of the first press may not be on the page yet. */
export function wheelClicks(el, tell, twice) {
  let from = null;
  el.addEventListener('pointerdown', (e) => { from = e.pointerType === 'mouse' && e.button === 1 ? e : null; });
  el.addEventListener('pointermove', (e) => { if (from && Math.hypot(e.clientX - from.clientX, e.clientY - from.clientY) > TAP) from = null; });
  el.addEventListener('auxclick', (e) => {
    if (e.button === 1 && e.detail > 1) twice();
    else if (e.button === 1 && from && e.timeStamp - from.timeStamp < QUICK) tell(e);
    from = null;
  });
}

export class Fits extends Popup {
  /** `act(id)` starts a command; `zero()` is where the pad's own px begin on the page. */
  constructor(send, act, zero) {
    super('fits', 'What fits what is chosen');
    Object.assign(this, { send, act, zero, changing: false });
    this.el.addEventListener('keydown', (e) => {
      const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
      if (!step) return;
      const all = [...this.body.querySelectorAll('.fit')];
      all[(all.indexOf(document.activeElement) + step + all.length) % all.length]?.focus();
      e.preventDefault();
      e.stopPropagation();
    });
    // A press beside them only puts them away: on the sheet and on a view it does nothing more, but for the wheel, which moves those.
    // The right button takes the last command, and a drag with it, which scrolls the sheet or turns the view, puts them away.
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
    if (!now) return void (this.changing = false);
    const { at, chosen, again, groups: every, same, keys, usual, latest, own, snaps } = s.fits;
    const [top, groups] = [every.find((g) => g.name === TOP), every.filter((g) => g.name !== TOP)];
    const whole = usual.length > 0 || own;
    const zero = this.zero();
    const [x, y] = [zero.left + at[0], zero.top + at[1]];
    const changing = this.changing && whole;
    this.title = () => (snaps ? 'Snap for the next place' : changing ? 'Press to take out or put in' : chosen ? `${chosen} chosen` : 'Nothing chosen');
    const tiles = h('div', { class: 'tiles', role: 'group', 'aria-label': snaps ? 'Snaps' : 'Usual commands' });
    // Pressed, a command starts; while the window is changed it goes out of it, or comes in.
    const does = (id, on) => () => (changing ? this.send({ do: 'own_key', id, on }) : (this.close(), this.act(id)));
    // What stands in a group or a row is not there twice, and over what is chosen the layers have their group or nothing to do.
    // While the window is changed all of it is there: then it is what the person put in.
    const below = new Set([...every.flatMap((g) => g.keys), ...keys].map((k) => k.id));
    const twice = (k) => !changing && (below.has(k.id) || (chosen > 0 && k.id in WORDS));
    const all = usual.filter((k) => !twice(k)).map((k) => tile(k, does(k.id, false)));
    const layers = all.findIndex((t) => t.classList.contains('word'));
    if (layers >= 0) all.splice(layers, 0, h('span', { class: 'of' }, 'Layers'));
    tiles.append(...all);
    const once = (kind) => () => this.send({ do: 'once', kind });
    if (snaps) tiles.append(...snaps.map((k) => snap(k.id, k.name, sign(k.lines), once(k.id))), snap('none', 'None', '', once('none')));
    const has = (id) => usual.some((k) => k.id === id);
    const change = () => {
      this.changing = !this.changing;
      this.shown = null;
      this.render(s);
    };
    const foot = h('div', { class: 'own' });
    if (!changing && !snaps) foot.append(...keys.map((k) => tile(k, does(k.id))));
    if (whole) foot.append(h('button', { 'data-own': 'change', 'aria-pressed': String(changing), onclick: change }, changing ? 'Done' : 'Change'));
    if (changing && own) foot.append(h('button', { 'data-own': 'usual', onclick: () => this.send({ do: 'own_key' }) }, 'Usual ones'));
    const over = top && !snaps && !changing && h('div', { class: 'tiles top', role: 'group', 'aria-label': top.name });
    if (over) over.append(...words(top, does));
    this.rows = () => [
      over,
      (usual.length > 0 || snaps) && tiles,
      ...(snaps || changing ? [] : groups.map((g) => grouped(g, does))),
      ...(snaps ? [] : changing
        ? [again, ...latest].filter((k) => k && !has(k.id)).map((k) => row(k, false, does(k.id, true)))
        : [again && row(again, true, () => (this.close(), this.send({ do: 'again' }))), ...latest.map((k) => row(k, false, does(k.id)))]),
      same && !snaps && !changing && grouped(same, does),
      foot.childElementCount > 0 && foot,
    ];
    this.at = { left: x + 4, right: x - 4, top: y - 8 };
    this.el.classList.add('on');
    this.el.classList.toggle('wide', whole || groups.length > 0 || Boolean(snaps));
    this.el.classList.toggle('changing', changing);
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
    this.changing = false;
    if (was) this.send({ do: 'aside' });
    return was;
  }
}
