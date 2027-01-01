// How much of the sky's shade this machine can count within a frame. It is timed, not guessed from the name of its graphics: a machine without a
// graphics card needs 100 times as long for a spot of the sky as one with it. What does not fit waits until the view stands and no hand
// moves (settle3d.js), so a shade never stops a hand.

/** The time that the shade may take after a change, ms. */
const ROOM = 64;
/** Spots that are timed, and the fewest that are counted at a time. */
export const TRIED = 8;
/** So many times are kept, and the shortest counts: one that fell beside other work says nothing of the machine. */
const KEPT = 5;

export class Pace {
  constructor(gl) {
    this.gl = gl;
    this.times = []; // ms for a spot
    this.whole = false; // all at once, whatever it takes: for a check that reads the finished shade
  }

  /** Waits until all that was asked of the graphics is painted. */
  ends() {
    this.gl.readPixels(0, 0, 1, 1, this.gl.RGBA, this.gl.UNSIGNED_BYTE, new Uint8Array(4));
  }

  /** Times `count`, which counts as many spots as it is told. The first time of all it runs once before, as the graphics make ready then. A quick
   * machine is timed again with more, as the start alone takes longer than a few spots there. */
  tries(count) {
    if (!this.times.length) count(TRIED);
    const [few, more] = [TRIED, 4 * TRIED];
    let took = this.takes(count, few);
    if (took * 4 * more < ROOM) took = this.takes(count, more);
    this.times = [...this.times.slice(1 - KEPT), took];
  }

  /** How long each of so many spots takes, ms, without what the waiting alone takes. */
  takes(count, many) {
    this.ends();
    const idle = performance.now();
    this.ends();
    const began = performance.now();
    count(many);
    this.ends();
    return Math.max(0, performance.now() - began - (began - idle)) / many;
  }

  /** How many spots fit into a frame. */
  get fits() {
    return this.whole || !this.times.length ? Infinity : Math.max(TRIED, Math.floor(ROOM / Math.min(...this.times)));
  }
}
