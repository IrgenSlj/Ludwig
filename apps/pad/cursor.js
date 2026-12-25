// Ludwig's own pointer (PLAN OC19), which says what a click does: an arrow selects, and is blue over a thing that a click takes; a
// thin open cross takes a place for the command in hand, and has its sign beside it; an arrow with a sign picks what that command
// works on; a hand holds the view. The same over the drawing and over 3D. The pad says which (`picks`, `aims`); the signs are the
// keys' own.

import { icon } from './icons.js';

const [INK, PAPER, BLUE] = ['#1C1B19', '#FBFCFE', '#3E63C4'];
/** The side of the picture, px. */
const SIDE = 42;
const ARROW = 'M8 6V22.5L12.3 18.4H18.6Z';
const CROSS = 'M4 16H12M20 16H28M16 4V12M16 20V28';
const HAND = 'M11 17V10.5a1.6 1.6 0 0 1 3.2 0V8.6a1.6 1.6 0 0 1 3.2 0v1a1.6 1.6 0 0 1 3.2 0v1.8a1.5 1.5 0 0 1 3 0V18c0 4-2.6 6.6-6.4 6.6-3 0-4.7-1.3-6-3.6l-2.7-4.6a1.5 1.5 0 0 1 2.5-1.6Z';

/** A line in ink with paper round it, so it shows on lines and in the dark. */
const drawn = (d, fill, ink = INK) =>
  [[PAPER, 3.9], [ink, 1.5]].map(([c, w]) => `<path d="${d}" fill="${fill}" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`).join('');

/** The key's sign, small, at the lower right, without the room that it has round it on the key; nothing where it has none. */
function sign(id) {
  const [, body] = icon(id, 24).match(/>(.*)<\/svg>/s) ?? [];
  if (!body) return '';
  return `<rect x="22" y="22" width="20" height="20" rx="4" fill="${PAPER}" fill-opacity=".85"/><svg x="23" y="23" width="18" height="18" viewBox="-1 -1 26 26">${body}</svg>`;
}

/** As the browser takes it, with the point that points; `or` where it takes no picture. */
const cursor = (body, [x, y], or) => {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${SIDE}" height="${SIDE}" viewBox="0 0 ${SIDE} ${SIDE}">${body}</svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}") ${x} ${y}, ${or}`;
};
const arrow = (ink, of) => cursor(drawn(ARROW, ink, ink) + of, [8, 6], 'default');
const cross = (of) => cursor(drawn(CROSS, 'none') + of, [16, 16], 'crosshair');
const HOLD = cursor(drawn(HAND, PAPER), [16, 16], 'grabbing');

/** What the pointer looks like for a state of the pad: over nothing and over a thing, on the drawing and in 3D. */
export function looks({ current, picks, aims, zooming }) {
  const of = zooming ? sign('rectangle') : current === 'select' ? '' : sign(current);
  const places = current === 'pan' && !zooming ? HOLD : cross(of);
  const selects = (of) => [arrow(INK, of), arrow(BLUE, of)];
  // A click in 3D picks a solid whatever draws on the drawing: only a command that waits for its things shows its sign there.
  return {
    drawing: picks && !zooming ? selects(of) : [places, places],
    space: aims || zooming ? [places, places] : selects(picks ? of : ''),
  };
}

export class Cursor {
  constructor(root) {
    this.root = root;
    this.over = new Map(); // each element watched, and how it is asked again
    root.style.setProperty('--hold', HOLD);
  }

  /** The pointer of `el` is blue where `takes([x, y])` says that a click takes something: asked once a frame, of a mouse or a pen
   * that presses nothing. */
  watch(el, takes) {
    let [at, frame] = [null, 0];
    const ask = () => {
      frame ||= requestAnimationFrame(() => {
        frame = 0;
        el.classList.toggle('over', Boolean(at && takes(at)));
      });
    };
    el.addEventListener('pointermove', (e) => {
      if (e.pointerType === 'touch' || e.buttons) return;
      const r = el.getBoundingClientRect();
      at = [e.clientX - r.left, e.clientY - r.top];
      ask();
    });
    el.addEventListener('pointerleave', () => (at = null));
    // The middle button holds the drawing; 3D says itself when its view is held (`pointer3d.js`).
    el.addEventListener('pointerdown', (e) => e.button === 1 && el.classList.add('held'));
    for (const end of ['pointerup', 'pointercancel']) el.addEventListener(end, () => el.classList.remove('held'));
    this.over.set(el, ask);
  }

  /** The pad's state changed: another command, or it waits for something else. */
  show(state) {
    const key = [state.current, state.picks, state.aims, state.zooming].join();
    if (key !== this.key) {
      this.key = key;
      for (const [where, [free, over]] of Object.entries(looks(state))) {
        this.root.style.setProperty(`--${where}`, free);
        this.root.style.setProperty(`--${where}-over`, over);
      }
    }
    for (const ask of this.over.values()) ask();
  }
}
