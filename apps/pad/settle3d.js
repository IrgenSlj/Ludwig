// A view of 3D with a light grows finer while it stands (4.11): the same picture is painted again and again, and all of them are added up (sum3d.js).
// So edges and the ends of shadows grow smooth, a corner is darker than what lies open, the same view twice is the same to the bit, and after the last pass nothing runs. Any change of
// what is shown drops it.

import { FINGER, SEES, says } from './brush3d.js';
import { Sum, skiesOf } from './sum3d.js';

/** Pictures that are added up; 8 bits each, so their sum stays within 16. Under a finger a quarter: on a small screen nobody tells them apart, and the machine stays cool. */
const PASSES = FINGER ? 16 : 64;
/** As many until it stands for the picture there was. */
const OVER = PASSES / 2;
/** So long nothing changes and no hand moves before a pass, ms: whoever draws or moves the view has the computer for themselves. */
export const QUIET = 200;
/** A machine that takes longer for one, twice running, ms, has no graphics card that is worth the name: it would be at it for minutes, and answer nobody. It is left in peace for so long. */
const SLOW = 300;
const PEACE = 60_000;

export class Settle {
  constructor(solids) {
    this.solids = solids;
    this.view = null; // the one that grows finer
    this.waits = this.due = 0;
    this.held = null; // the paintings so far, while the view stands
    this.tells = () => {}; // the window that shows how far it is
    this.began = this.took = 0;
    this.last = this.slow = 0; // when the last pass began, and how many were slow one after another
    this.peace = 0; // until then none is begun
    this.patient = false; // all of them, whatever it takes: for a check that reads the finished picture
    this.hand = -QUIET; // when one last moved or pressed
    for (const kind of ['pointerdown', 'pointermove', 'keydown', 'wheel']) addEventListener(kind, () => (this.hand = performance.now()), { capture: true, passive: true });
  }

  /** The graphics were lost, and all that was made with them. */
  lost() {
    this.drop();
  }

  /** Passes that are added up. */
  get count() {
    return this.held?.count ?? 0;
  }

  /** How far it is, in a few words; none where there is no light. */
  get says() {
    if (!this.count) return '';
    return this.count < PASSES ? `Growing finer: ${this.count} of ${PASSES}` : `Fine after ${(this.took / 1000).toFixed(1)} s`;
  }

  /** What is shown changed: the sum is of something else. It begins again once all is quiet, where there is a light or a shade on the ground. */
  again() {
    this.drop();
    const v = this.solids.eye;
    const { light, ground } = v?.looks ? says(v.looks) : {};
    if (light || ground) this.waits = setTimeout(() => this.next(v), QUIET);
  }

  /** Nothing is added up, and the memory is free. */
  drop() {
    clearTimeout(this.waits);
    cancelAnimationFrame(this.due);
    this.waits = this.due = 0;
    this.view = null;
    this.last = this.slow = 0;
    this.tells('');
    this.held?.free();
    this.held = null;
  }

  next(v) {
    this.waits = 0;
    this.due = requestAnimationFrame(() => {
      this.due = 0;
      const { solids } = this;
      if (!solids.views.includes(v) || solids.gl.isContextLost()) return this.drop();
      if (performance.now() - this.hand < QUIET) {
        this.last = 0;
        return void (this.waits = setTimeout(() => this.next(v), QUIET));
      }
      const { ground } = solids.brush;
      if (ground.lacks(v.shade)) {
        if (ground.more(v, solids)) solids.paint();
        return this.next(v);
      }
      if (!says(v.looks).light) return;
      const now = performance.now();
      if (this.tires(now)) {
        this.peace = now + PEACE;
        this.drop();
        return solids.paint();
      }
      if (now < this.peace || (solids.brush.pace.slow && !this.patient)) return; // the shade was timed already, and tells it before the first
      if (!this.count) this.began = now;
      const [, , wide, high] = solids.brush.lies(v.box);
      this.held ??= new Sum(solids.brush, { passes: PASSES, wide, high, sees: SEES });
      this.view = v;
      this.held.add(v, solids, { sky: skiesOf(solids, v, this.count, 1, PASSES)[0] });
      this.took = performance.now() - this.began;
      this.tells(this.says);
      solids.paint();
      if (this.count < PASSES) this.next(v);
    });
  }

  /** Whether this machine is too slow for it. A page asks for its next frame when the graphics have taken the last ones, so the time between two tells it. */
  tires(now) {
    const slow = this.last && now - this.last > SLOW;
    this.slow = slow ? this.slow + 1 : 0;
    this.last = now;
    return this.slow > 1 && !this.patient;
  }

  /** How much of a view's picture the sum has, 0 to 1. */
  share(v) {
    return v === this.view ? Math.min(1, this.count / OVER) : 0;
  }

  /** Lays the sum over its view's part of the canvas, as much of it as its share. */
  lay(v) {
    const share = this.share(v);
    if (share) this.held.lay(this.solids.brush.lies(v.box), share);
  }
}
