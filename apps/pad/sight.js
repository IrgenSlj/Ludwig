// Places taken in a 3D view for the tool in hand (PLAN OC18b). The 3D module says what lies under the pointer: the line of
// sight, and the corner or edge of a solid near it. The session makes it a place of the figure (`pad/sight.rs`) and says what
// the tool shows in the model; this file passes on the one and has the other painted.

import { Marks } from './marks3d.js';

/** How near the pointer a corner or an edge catches it, px: more under a finger, as on a drawing (`taps.rs`). */
const NEAR = { touch: 24, other: 10 };

export class Sight {
  /** `send` runs a command of the pad's, `space()` reads what the tool shows in the model. */
  constructor(solids, { send, space }) {
    Object.assign(this, { solids, send, space });
    this.marks = new Marks(() => solids.again());
    this.over = 0; // the frame in which the pointer's place is asked for
  }

  /** The pointer lies over the view `v` at `[x, y]`, px; told once a frame. */
  hover(v, at, touch) {
    this.next = [v, at, touch];
    this.over ||= requestAnimationFrame(() => {
      this.over = 0;
      if (this.solids.aims) this.tell(...this.next, false);
    });
  }

  /** A tap there: the tool takes the place. */
  take(v, at, touch) {
    cancelAnimationFrame(this.over);
    this.over = 0;
    this.tell(v, at, touch, true);
  }

  /** What a hand does there to a line of the grid: `tap`, `more`, `hold`, `drag`, `drop` or `leave` (`pad/sight.rs`). */
  grid(v, at, touch, press) {
    this.tell(v, at, touch, false, press);
  }

  tell(v, at, touch, take, grid) {
    const { x } = this.solids;
    if (!x) return;
    x.solid_look(v.n);
    const seen = this.solids.json(x.solid_sight(...at, touch ? NEAR.touch : NEAR.other));
    if (!seen) return;
    this.send({ do: 'sight', ...seen, touch, take, ...(grid && { grid }) });
    this.show(this.solids.aims && seen.caught && !take ? seen : null);
  }

  /** What the tool shows in the model may have changed. */
  show(caught = this.solids.aims ? this.marks.caught : null) {
    const { marks } = this;
    const any = marks.any;
    marks.space = this.space();
    marks.catches(caught);
    if (any || marks.any) this.solids.again();
  }
}
