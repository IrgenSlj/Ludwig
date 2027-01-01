// What a program did last and how long ago, as a line in the talk (V510): a person who waits sees that it is alive, and is told nothing
// that the page cannot know, as that it still works.

import { h } from './dom.js';

const DID = { looked: 'looked at the drawing', proposed: 'sent a step', showed: 'showed a view', held: 'has a step ready for when your hand is free' };
/** From so many seconds on they are said; after so many the line goes: whoever is quiet so long has most likely ended. */
const SAID = 10;
const ENDS = 300;

export class GoesOn {
  constructor(now = () => performance.now()) {
    this.now = now;
    this.el = h('p', { class: 'waits', role: 'status', hidden: '' });
  }

  /** The program as the pad has it, or null where none is connected. One that waits for the person's word says so itself. */
  hears(program) {
    const n = program?.did ? program.n : 0;
    if (n !== this.n) this.since = this.now();
    Object.assign(this, { n, program });
    this.says();
  }

  says() {
    const { program, n } = this;
    const s = Math.floor((this.now() - this.since) / 1000);
    const on = Boolean(n) && !program.waits && s < ENDS;
    this.el.hidden = !on;
    clearTimeout(this.due);
    if (!on) return;
    const ago = s < SAID || program.did === 'held' ? '' : s < 60 ? ` · ${s} s ago` : ` · ${Math.floor(s / 60)} min ago`;
    const text = `${program.name} ${DID[program.did]}${ago}`;
    if (text !== this.el.textContent) this.el.textContent = text;
    this.due = setTimeout(() => this.says(), 1000);
  }
}
