// Ludwig's own pointer (OC19), which says what a click does: an arrow selects, and is blue over a thing that a click takes; a
// thin open cross takes a place for the command in hand, and has its sign beside it; an arrow with a sign picks what that command
// works on; a hand holds the view. The same over the drawing and over 3D. The pad says which (`picks`, `aims`); the signs are the
// keys' own.

import { icon } from './icons.js';

// The colours are the tokens `mark-axis`, `mark-casing` and `mark-line`: a picture of a pointer cannot read them.
const [INK, CASING, BLUE] = ['#1E2026', '#FDFCF8', '#3266C4'];
/** The drawings of the design system (`Pointer`), px from the point that points. */
const ARROW = 'M0 0V17.2L4.7 12.9L12.2 12.4Z';
const CROSS = 'M0 -9V-18M9 0H18M0 9V18M-9 0H-18';
const FINGERS = 'M-4.1 1L-4.6 -5.6M-.9 0L-1 -7.2M2.3 0L2.7 -6.4M5.3 1.6L6.1 -3.8M-4.6 6.6L-8.6 1.5';
const PALM = 'M-5.4 0C-5.4 5 -5.6 6.2 -4 8.4C-2.4 10.7 3 10.9 4.8 8.6C6.5 6.4 6.7 3.6 6.7 0Z';

const line = (d, ink, wide, more = '') => `<path d="${d}" fill="none" stroke="${ink}" stroke-width="${wide}"${more}/>`;
const shape = (d, ink, wide) => `<path d="${d}" fill="${ink}" stroke="${ink}" stroke-width="${wide}" stroke-linejoin="round"/>`;
const ROUND = ' stroke-linecap="round"';
/** In the middle of the cross while Caps Lock is on, in place of the sign: the very place (V624). */
const POINT = `<circle r="2.2" fill="${CASING}"/><circle r="1" fill="${INK}"/>`;

/** The key's sign, small, at the lower right, with a light band round it; nothing where it has none. */
function sign(id) {
  const [, body] = icon(id, 24).match(/>(.*)<\/svg>/s) ?? [];
  if (!body) return '';
  return `<svg x="12" y="12" width="18" height="18" viewBox="-8 -8 40 40"><g stroke="${CASING}" stroke-width="7.5" stroke-linejoin="round">${body}</g>${body}</svg>`;
}

/** As the browser takes it, `before` px to the left of the point that points and above it; `or` where it takes no picture. */
const cursor = (body, before, or) => {
  const side = before + 31;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${side}" height="${side}" viewBox="${-before} ${-before} ${side} ${side}">${body}</svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}") ${before} ${before}, ${or}`;
};
const arrow = (ink, of) => cursor(shape(ARROW, CASING, 4) + shape(ARROW, ink, 1.1) + of, 3, 'default');
const cross = (of) => cursor(line(CROSS, CASING, 5.75, ROUND) + line(CROSS, INK, 1.75) + of, 21, 'crosshair');
const HOLD = cursor([[CASING, 7.4, 5.3], [INK, 4.9, 2.8], [CASING, 2.1, 0]].map(([ink, fingers, palm]) => line(FINGERS, ink, fingers, ROUND) + shape(PALM, ink, palm)).join(''), 21, 'grabbing');

/** Over an instrument, by what a press there does, as its own signs show it: move all of it or its mark, turn it, size it. */
const ROUND_ARROW = 'M4.2 -5.2A6.7 6.7 0 1 0 6.7 0M4.6 -9.6L4.2 -5.2L-.2 -5.6';
const BOTH_WAYS = 'M-7 7L7 -7M1 -7H7V-1M-1 7H-7V1';
const [TURN, SIZE] = [ROUND_ARROW, BOTH_WAYS].map((d) => cursor(line(d, CASING, 5, ROUND) + line(d, BLUE, 1.9, ROUND), 21, 'pointer'));
const GRIPS = { '-1': HOLD, '-2': TURN, '-3': SIZE, '-4': HOLD };

/** What the pointer looks like for a state of the pad: over nothing and over a thing, on the drawing and in 3D. */
export function looks({ current, picks, aims, zooming }, fine = false) {
  const of = zooming ? sign('zoom_window') : current === 'select' ? '' : sign(current);
  const places = current === 'pan' && !zooming ? HOLD : cross(fine ? POINT : of);
  const selects = (of) => [arrow(INK, of), arrow(BLUE, of)];
  // A click in 3D picks a solid whatever draws on the drawing: only a command that waits for its things shows its sign there.
  return {
    drawing: picks && !zooming ? selects(of) : [places, places],
    space: aims || zooming || current === 'pan' ? [places, places] : selects(picks ? of : ''),
  };
}

export class Cursor {
  constructor(root) {
    this.root = root;
    this.over = new Map(); // each element watched, and how it is asked again
    root.style.setProperty('--hold', HOLD);
    this.fine = false;
    for (const kind of ['keydown', 'keyup', 'pointerdown']) addEventListener(kind, (e) => this.capped(e.getModifierState?.('CapsLock') ?? false), { capture: true, passive: true });
  }

  /** The pointer of `el` is blue where `takes([x, y])` says that a click takes something: asked once a frame, of a mouse or a pen
   * that presses nothing. */
  watch(el, takes) {
    let [at, frame] = [null, 0];
    const ask = () => {
      frame ||= requestAnimationFrame(() => {
        frame = 0;
        const what = at ? takes(at) : 0;
        el.classList.toggle('over', what > 0 || what === true);
        el.style.cursor = GRIPS[what] ?? '';
      });
    };
    const holds = () => (el.classList.add('held'), (el.style.cursor = ''));
    el.addEventListener('pointermove', (e) => {
      if (e.pointerType === 'mouse' && e.buttons === 2) holds();
      if (e.pointerType === 'touch' || e.buttons) return;
      const r = el.getBoundingClientRect();
      at = [e.clientX - r.left, e.clientY - r.top];
      ask();
    });
    el.addEventListener('pointerleave', () => (at = null));
    // The middle button holds the drawing, and a mouse's right one that drags; 3D says itself when a finger or a pen holds its view (`pointer3d.js`).
    el.addEventListener('pointerdown', (e) => e.button === 1 && holds());
    for (const end of ['pointerup', 'pointercancel']) el.addEventListener(end, () => el.classList.remove('held'));
    this.over.set(el, ask);
  }

  /** Caps Lock went on or off. */
  capped(on) {
    if (on === this.fine) return;
    this.fine = on;
    this.key = null;
    if (this.state) this.show(this.state);
  }

  /** The pad's state changed: another command, or it waits for something else. */
  show(state) {
    this.state = state;
    const key = [state.current, state.picks, state.aims, state.zooming].join();
    if (key !== this.key) {
      this.key = key;
      for (const [where, [free, over]] of Object.entries(looks(state, this.fine))) {
        this.root.style.setProperty(`--${where}`, free);
        this.root.style.setProperty(`--${where}-over`, over);
      }
    }
    for (const ask of this.over.values()) ask();
  }
}
