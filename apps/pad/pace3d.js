// How much of the sky's shade this machine can count within a frame. It is timed, not guessed from the name of its graphics: a machine without a
// graphics card needs 100 times as long for a spot of the sky as one with it, and longer still to smooth what it counted. What does not fit waits
// until the view stands and no hand moves (settle3d.js), so a shade never stops a hand. To time it the page must wait for the graphics, so it
// is done a few times and then no more, until there is much more to count.

/** The time that the shade may take after a change, ms. */
const ROOM = 64;
/** Spots that are timed, and the fewest that are counted at a time. */
export const TRIED = 8;
/** So many times are taken, and the shortest counts: one that fell beside other work says nothing of the machine. */
const KEPT = 5;
/** The shade that solids give each other is looked up in every frame, which takes as long as 32 spots (3 ms where one takes 0.1, 2.30 d): a quarter of
 * the room is for it, and an eighth under a finger. */
const READ = 4 * 32;

export class Pace {
  constructor(gl, finger) {
    this.gl = gl;
    this.read = finger ? 2 * READ : READ;
    this.times = []; // ms for a spot
    this.smooths = []; // ms for a smoothing
    this.of = 0; // how many solids threw the shade that was timed
    this.held = undefined; // whether solids shade each other, as it was said first (`reads`)
    this.whole = false; // all at once, whatever it takes: for a check that reads the finished shade
  }

  /** Waits until all that was asked of the graphics is painted. */
  ends() {
    this.gl.readPixels(0, 0, 1, 1, this.gl.RGBA, this.gl.UNSIGNED_BYTE, new Uint8Array(4));
  }

  /** Times `count`, which counts as many spots as it is told. The first time of all it runs once before, as the graphics make ready then. A quick
   * machine is timed again with more, as the start alone takes longer than a few spots there, and as often as half of the room allows, so that one
   * try beside other work does not decide. */
  tries(count, solids) {
    if (solids > 1.5 * this.of) Object.assign(this, { of: solids, times: [], held: undefined });
    if (this.times.length === KEPT || this.slow) return; // once is enough where each time holds the hand for seconds
    if (!this.times.length) count(TRIED);
    const [few, more] = [TRIED, 4 * TRIED];
    const began = performance.now();
    do {
      const took = this.takes(count, few);
      this.times.push(took * 4 * more < ROOM ? this.takes(count, more) : took);
    } while (this.times.length < KEPT && performance.now() - began < ROOM / 2);
  }

  /** Times `ease`, which smooths what was counted. */
  eases(ease) {
    if (this.smooths.length === KEPT) return ease();
    if (!this.smooths.length) ease(); // the graphics make ready
    this.smooths.push(this.takes(ease, 1));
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

  /** Whether one spot alone takes half of the room: a machine without a graphics card, or with a house too large for it. */
  get slow() {
    return this.times.length > 0 && Math.min(...this.times) > ROOM / 2;
  }

  /** Whether the shade that solids give each other fits into every frame. It is said once for a model, by what was timed by then: if a machine that
   * is found a little quicker later said yes then, the view would grow darker under the hand that turns it (V613). Another look asks anew. */
  get reads() {
    if (this.whole || !this.times.length) return true;
    return (this.held ??= this.fits(false) >= this.read);
  }

  /** How many spots fit into a frame, where they are smoothed in it too if `smoothed`; 0 where the smoothing alone is too much. */
  fits(smoothed) {
    if (this.whole || !this.times.length) return Infinity;
    const room = ROOM - (smoothed && this.smooths.length ? Math.min(...this.smooths) : 0);
    return room > 0 ? Math.max(TRIED, Math.floor(room / Math.min(...this.times))) : 0;
  }
}
