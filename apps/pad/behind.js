// The drawings that are behind the solids are cut here, a little at a time while no hand moves: those in sight first and, on a computer, the others after them,
// so that they stand when they are opened. Where a finger draws none is cut that nobody opened, for the memory it takes. Who saves or sends the book asks
// for all of them first (`whole` in app.js).

import { FINGER } from './brush3d.js';
import { QUIET } from './settle3d.js';

export const pause = (ms) => new Promise((done) => setTimeout(done, ms));

export class Behind {
  /** `settle` knows when a hand last moved, `next(all)` has the next one cut, of those in sight or of all, and says whether more are left; 3D comes first as
   * long as `first()` says so. */
  constructor(settle, next, first) {
    Object.assign(this, { settle, next, first });
    this.coming = null;
    this.soon = 0;
  }

  /** The module has come, or something in sight is behind: that is cut at once, in goes that a hand comes between. What it showed last stands
   * meanwhile. Each go looks anew at what is in sight, so one round of them is enough, whoever asks. */
  come() {
    return (this.coming ??= this.goes());
  }

  async goes() {
    try {
      if (!document.hidden) await pause(0); // who asked is answered first
      for (let all = false; ; ) {
        while (this.first() && !document.hidden) await pause(20);
        if (!this.next(all)) {
          if (all || FINGER) break;
          all = true; // those in sight are done: the others follow, not in the same go
        }
        // Nobody waits for a page out of sight, where a timer takes a second: there it is one go.
        if (!document.hidden) await this.rests();
      }
    } finally {
      this.coming = null;
    }
  }

  /** The book changed: what was in sight went with it, the others follow. */
  changed() {
    if (FINGER) return;
    clearTimeout(this.soon);
    this.soon = setTimeout(() => this.rests().then(() => this.come()), QUIET);
  }

  async rests() {
    do await pause(performance.now() - this.settle.hand < QUIET ? QUIET : 0);
    while (performance.now() - this.settle.hand < QUIET && !document.hidden);
  }
}
