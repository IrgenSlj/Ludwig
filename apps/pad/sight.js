// Places taken in a 3D view for the tool in hand (OC18b). The 3D module says what lies under the pointer: the line of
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
    this.rests = null; // where a finger let go on its way to the destination: the confirm key takes it
    this.confirms = () => {}; // told what there is to confirm, `{ words, does }`, or null
    this.over = 0; // the frame in which the pointer's place is asked for
    this.seeks = undefined; // `line` or `side` while the tool looks for what is drawn, which a solid may hide
    this.points = false; // the solids picked, as text, where 3D shows the points of the one thing that is
    this.out = 0; // the kinds of places that Assist leaves out, as the pad's chrome has them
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

  /** Alt and a drag turn a number of the command in hand (`pad/turn.rs`): `phase` is `down`, `move`, `up` or `cancel`. */
  turn(v, at, phase, fine) {
    if (phase === 'down') {
      const { x } = this.solids;
      x.solid_look(v.n);
      this.perPx = this.solids.json(x.solid_sight(...at, 0, 0))?.mm_per_px ?? 1;
    }
    this.send({ do: 'turn_number', phase, at, fine, mm_per_px: this.perPx });
  }

  /** A finger let go there: a place or a height is taken at once, a destination waits for the confirm key. */
  lift(v, at) {
    cancelAnimationFrame(this.over);
    this.over = 0;
    const seen = this.tell(v, at, true, false);
    this.rests = seen;
    if (seen && !this.marks.space?.waits) return this.confirm();
    this.show();
  }

  /** The place where the finger let go. */
  confirm() {
    const { rests } = this;
    this.rests = null;
    this.send({ do: 'sight', ...rests, touch: true, take: true });
    this.show(null);
  }

  /** A second finger came, to move the view: the slide of the first one counts for nothing. */
  leave() {
    cancelAnimationFrame(this.over);
    this.over = 0;
    if (this.rests) this.send({ do: 'sight', ...this.rests, touch: true, take: false });
    this.show(this.rests?.caught ? this.rests : null);
  }

  tell(v, at, touch, take, grid) {
    const { x } = this.solids;
    if (!x) return;
    x.solid_look(v.n);
    const seen = this.solids.json(x.solid_sight(...at, touch ? NEAR.touch : NEAR.other, this.out));
    if (!seen) return null;
    if (this.reference && (take || touch)) {
      if (this.solids.stale) return null;
      seen.reference = this.solids.json(x.solid_reference(...at, touch ? NEAR.touch : NEAR.other, this.reference));
    }
    v.held ||= take || Boolean(grid);
    const lies = this.seeks && !grid && this.solids.lies(v, at);
    this.send({ do: 'sight', ...seen, ...lies, touch, take, ...(grid && { grid }) });
    this.show(this.solids.aims && seen.caught && !take ? seen : null);
    return seen;
  }

  /** Whether 3D shows the points of the one thing that is picked. */
  pointed(on) {
    const now = on && JSON.stringify(this.solids.lit);
    if (now === this.points) return;
    this.points = now;
    this.show();
  }

  /** What the tool shows in the model may have changed. */
  show(caught = this.solids.aims ? this.marks.caught : null) {
    const { marks } = this;
    const any = marks.any;
    marks.space = this.space();
    marks.points = marks.space?.points ?? (this.points ? this.solids.corners() : []);
    marks.catches(caught);
    if (any || marks.any) this.solids.again();
    if (!this.solids.aims || !marks.space?.run) this.rests = null;
    this.confirms(this.rests && { words: marks.far, does: () => this.confirm() });
  }
}
