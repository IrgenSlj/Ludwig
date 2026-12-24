// A window drawn by hand over a 3D view while Zoom waits for one: from corner to corner, or by two clicks, as the session
// takes it on a drawing (`pad/zooming.rs`).
import { h } from './dom.js';

/** A press that moves less than this, px, is the click of a first corner. */
const TAP = 4;

export class Frame {
  /** `el` is the view's element, `at` its first corner in it, px. */
  constructor(el, at) {
    this.el = el;
    this.at = at;
    this.box = h('div', { class: 'frame' });
    el.append(this.box);
    this.to(at);
  }

  /** Its other corner is here now. */
  to([x, y]) {
    const [a, b] = this.at;
    this.size = [Math.abs(x - a), Math.abs(y - b)];
    this.middle = [(a + x) / 2, (b + y) / 2];
    const [left, top] = [Math.min(a, x), Math.min(b, y)];
    Object.assign(this.box.style, { left: `${left}px`, top: `${top}px`, width: `${this.size[0]}px`, height: `${this.size[1]}px` });
  }

  /** Whether it is one yet, and not a first corner alone. */
  get drawn() {
    return Math.max(...this.size) > TAP;
  }

  remove() {
    this.box.remove();
  }
}
