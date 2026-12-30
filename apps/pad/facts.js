// What stands at the foot of the 3D view (design system, `OverDrawing`): the line about the parts, a pill that goes after a
// while unless something did not pass, and in its place the words about the part that is picked, for as long as it is.

import { esc } from './dom.js';

/** How long the line stays, ms. */
const STAYS = 6000;

/** The words of the line: how many parts there are, `bad` of them with a fault, read by a finger or not. */
export function words(count, bad, touch) {
  if (!count) return ['No parts yet', 'draw a closed path and extrude it'];
  const parts = count === 1 ? '1 part' : `${count} parts`;
  if (bad) return [parts, `${bad} did not pass`, touch ? 'tap to see' : 'press to see them'];
  return count === 1 ? [parts, 'passed'] : [parts, 'all passed', `${touch ? 'tap' : 'pick'} one to read it`];
}

export class Facts {
  /** `see()` shows the parts that did not pass. */
  constructor(el, see) {
    Object.assign(this, { el, see, bad: 0, timer: null, over: false });
    // The first press on the drawing puts it away, but not while something is wrong.
    el.ownerDocument.addEventListener('pointerdown', (e) => {
      if (e.target instanceof Element && e.target.closest('canvas, .eye') && !this.bad) this.away();
    }, true);
    el.addEventListener('pointerenter', () => ((this.over = true), clearTimeout(this.timer)));
    el.addEventListener('pointerleave', () => ((this.over = false), this.wait()));
    el.addEventListener('click', (e) => e.target.closest('button') && this.see());
    el.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape' || !this.line) return;
      e.stopPropagation(); // the pad's Esc is the next one
      this.away();
    });
  }

  /** The line about `count` parts; `fresh` when they were checked just now, else it stays away if it was. */
  parts(count, bad, fresh) {
    const [first, ...rest] = words(count, bad, matchMedia('(pointer:coarse)').matches);
    const text = [bad ? `<b>${esc(first)}</b>` : esc(first), ...rest.map((w, i) => (bad && !i ? `<b>${esc(w)}</b>` : esc(w)))].join(' · ');
    const was = this.line;
    this.put(bad ? `<button type="button"><b aria-hidden="true">!</b> ${text}</button>` : `<span>${text}</span>`, 'line', bad);
    if (fresh) return this.come();
    if (!was && !bad) this.away(); // it takes the place of a part's words
  }

  /** Words that stay for as long as they are true: about the part that is picked, or about 3D itself. */
  say(html) {
    this.put(html, 'card', 0);
    this.come();
  }

  put(html, kind, bad) {
    Object.assign(this, { line: kind === 'line', bad });
    this.el.className = `${kind}${bad ? ' bad-parts' : ''}${this.el.classList.contains('gone') ? ' gone' : ''}`;
    if (this.html !== html) this.el.innerHTML = this.html = html; // else a reader would say it again
  }

  come() {
    this.el.classList.remove('gone');
    this.room();
    this.wait();
  }

  wait() {
    clearTimeout(this.timer);
    if (this.line && !this.bad && !this.over) this.timer = setTimeout(() => this.away(), STAYS);
  }

  away() {
    clearTimeout(this.timer);
    if (this.line) this.el.classList.add('gone');
    this.room();
  }

  /** How far a phone's keys at the foot move up for it, px. */
  room() {
    dispatchEvent(new Event('words')); // they stand over the windows at the foot (frames.js)
    const there = !this.el.hidden && !this.el.classList.contains('gone');
    this.el.ownerDocument.body.style.setProperty('--told', `${there ? this.el.offsetHeight + 10 : 0}px`);
  }
}
