// A row of a window's list that is dragged onto another: a mouse or a pen drags at once, a finger after it has held still. Escape
// lets it go where it was.

/** A pointer that moves this far drags, px; a finger holds as long as this first, ms. */
const DRAGS = 4;
const HOLD = 400;

export class Drag {
  /** `take(el)` is the row that a press on `el` takes, of those in `rows`, or none. `over(now, el)` is told of each place it comes
   * over and sets `now.onto`, undefined where it can't land; `drop(now)` ends one that landed, `off()` one that did not. */
  constructor(rows, { take, over, drop, off }) {
    Object.assign(this, { rows, drop, off, now: null, landed: false });
    rows.addEventListener('pointerdown', (e) => {
      const row = take(e.target);
      if (!row || e.button) return;
      const touch = e.pointerType === 'touch';
      this.now = { row, x: e.clientX, y: e.clientY, moves: false, ready: !touch, onto: undefined };
      if (touch) this.now.due = setTimeout(() => this.now && Object.assign(this.now, { ready: true }) && row.classList.add('held'), HOLD);
    });
    addEventListener('pointermove', (e) => {
      const { now } = this;
      if (!now) return;
      if (!now.moves && Math.hypot(e.clientX - now.x, e.clientY - now.y) < DRAGS) return;
      if (!now.ready) return this.end(false); // the finger scrolls
      now.moves = true;
      now.row.classList.add('held');
      over(now, document.elementFromPoint(e.clientX, e.clientY));
    });
    // A finger that holds a row does not scroll the others.
    rows.addEventListener('touchmove', (e) => this.now?.ready && e.preventDefault(), { passive: false });
    addEventListener('pointerup', () => this.now && this.end(this.now.moves));
    addEventListener('pointercancel', () => this.now && this.end(false));
    // The press that ends a drag is none on the name under it; the next one is a press of its own, however soon it comes.
    addEventListener('pointerdown', () => (this.landed = false), true);
    addEventListener('click', (e) => this.landed && ((this.landed = false), e.stopPropagation(), e.preventDefault()), true);
    addEventListener('keydown', (e) => e.key === 'Escape' && this.moves && (e.stopPropagation(), this.end(false)), true);
  }

  /** A row goes along with the pointer: the list is not built anew. */
  get moves() {
    return Boolean(this.now?.moves);
  }

  /** Shows the row it would land on, where it can. */
  lands(on) {
    for (const r of this.rows.querySelectorAll('.lands')) r.classList.remove('lands');
    if (this.now.onto !== undefined) on?.classList.add('lands');
  }

  end(lands) {
    const { now } = this;
    clearTimeout(now.due);
    this.now = null;
    for (const r of this.rows.querySelectorAll('.lands,.held')) r.classList.remove('lands', 'held');
    if (!now.moves) return;
    this.landed = true;
    setTimeout(() => (this.landed = false));
    if (lands && now.onto !== undefined) this.drop(now);
    else this.off();
  }
}
