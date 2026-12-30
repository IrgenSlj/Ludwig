// The views of 3D on their way (CAM1): softly to a place, and round the solids or one of them. The 3D module knows where a
// view is at each share of the time (`ludwig_engine::trip`); this file only gives it that share, frame by frame, and stops where the
// person takes the view, presses Escape or has another move come. With a system set to less motion a view is there at once.

import { MOVE } from './pointer3d.js';

const STILL = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');
/** A way to a place that nobody timed, and once round by the key, seconds. */
export const [SOON, ROUND] = [0.6, 24];
/** The most of the way that one picture takes, ms: after a slow one the view goes on from where it was, and does not jump. */
const STEP = 100;

export class Trips {
  /** `solids` paints them; `ended(v, whole)` hears of each that is over, `whole` where it came to its end. */
  constructor(solids, ended) {
    Object.assign(this, { solids, ended });
    this.on = new Map(); // a view -> `{ gone, last, seconds, round, forever, then }`
  }

  /** Has `act` put the view somewhere else, and takes it there in `seconds`; `then()` once it is there. */
  go(v, act, seconds = SOON, then) {
    const was = this.on.get(v);
    this.on.delete(v);
    if (STILL?.matches || !(seconds > 0)) return act(), then?.();
    // One that comes while another is under way goes on from the end of that one, so three quick turns are three turns; a walk is left
    // where it is.
    this.solids.view(v, MOVE.LEAVE, was && !was.round && !was.walk ? 1 : 0);
    act();
    this.start(v, { seconds, then });
  }

  /** Goes round by so many degrees in `seconds`, as `act` has the view set out: about one part or all of them; or on and on. */
  round(v, act, degrees, seconds, forever = false) {
    this.on.delete(v);
    if (forever && STILL?.matches) return;
    act();
    if (STILL?.matches || !(seconds > 0)) return this.solids.view(v, MOVE.ALONG, 1), this.over(v, { round: true, degrees }, true);
    this.start(v, { seconds, round: true, degrees, forever });
  }

  /** Goes the way that `act` has the view set out on (4.5), in `seconds`. */
  walk(v, act, seconds, then) {
    this.on.delete(v);
    act();
    if (STILL?.matches || !(seconds > 0)) return this.solids.view(v, MOVE.ALONG, 1), this.over(v, { then }, true);
    this.start(v, { seconds, walk: true, then });
  }

  start(v, trip) {
    Object.assign(trip, { gone: 0, last: performance.now() });
    this.on.set(v, trip);
    this.solids.view(v, MOVE.ALONG, 0);
    this.next();
  }

  next() {
    this.due ||= requestAnimationFrame((now) => {
      this.due = 0;
      for (const [v, trip] of this.on) this.step(v, trip, now);
      if (this.on.size) this.next();
    });
  }

  step(v, trip, now) {
    const { solids } = this;
    if (!solids.x || !solids.views.includes(v)) return void this.on.delete(v);
    trip.gone += Math.min(Math.max(0, now - trip.last), STEP) / 1000 / trip.seconds;
    trip.last = Math.max(now, trip.last);
    const { gone } = trip;
    solids.view(v, MOVE.ALONG, trip.forever ? gone % 1 : Math.min(gone, 1), trip.forever ? 1 : 0);
    solids.draw();
    if (gone < 1 || trip.forever) return;
    this.on.delete(v);
    this.over(v, trip, true);
  }

  over(v, trip, whole) {
    this.ended(v, trip.round ? whole && trip.degrees % 360 === 0 : whole);
    if (whole) trip.then?.();
  }

  /** Whether it goes round until it is stopped. */
  rounds(v) {
    return Boolean(this.on.get(v)?.forever);
  }

  /** The view stays where it is now, or all of them do; whether one was under way. */
  stop(v = null) {
    const all = v ? [v].filter((v) => this.on.has(v)) : [...this.on.keys()];
    for (const v of all) {
      const trip = this.on.get(v);
      this.on.delete(v);
      this.over(v, trip, false);
    }
    return all.length > 0;
  }
}
