// The speed readings (V606): a small window that says how quick the page is on this device, for a person to send back (10.4): when the
// solids stood, the longest hold on the way, and the frames of the last times a hand moved something. It is there while the setting
// Speed readings is on, or with `numbers` in the page's address. Loaded for nobody else.

import { h } from './dom.js';

/** So many of the last moves are told. */
const TOLD = 4;
/** Ms that still belong to a move after the hand let go: it runs out, and what it made is painted. */
const AFTER = 400;

const ms = (n) => `${Math.round(n)} ms`;
const mid = (all) => all.toSorted((a, b) => a - b)[all.length >> 1];

/** The words for the frames of a move, ms from one to the next. */
export const tells = (frames) => `${frames.length} frames · ${ms(mid(frames))} each · longest ${ms(Math.max(...frames))}`;

/** Puts them on the page; what it gives takes them away. `opening`: whether the page is still opening, as only then that can be timed. */
export function numbers(opening, doc = document) {
  const el = h('output', {
    id: 'numbers',
    style: `position:fixed;z-index:99;left:50%;top:${innerWidth < 640 ? 112 : 64}px;transform:translateX(-50%);padding:6px 10px;white-space:pre;pointer-events:none;font:12px/1.5 ui-monospace,monospace;color:#1c1b19;background:#fffe;border:1px solid #1c1b1933;border-radius:6px`,
  });
  doc.body.append(el);
  const moves = [];
  let [last, hold, stood, move, until] = [performance.now(), 0, null, null, 0];
  const gone = new AbortController();
  const say = () => {
    const first = stood ? `3D stood after ${(stood / 1000).toFixed(1)} s · longest hold ${ms(hold)}` : opening ? 'opening …' : 'Move the view or draw; the opening is timed at the next start';
    el.textContent = [first, ...moves.map((m, i) => `${i + 1}  ${m}`)].join('\n');
  };
  const begins = () => ((move ??= []), (until = Infinity));
  const ends = () => (until = performance.now() + AFTER);
  for (const [name, does] of [['pointerdown', begins], ['pointerup', ends], ['pointercancel', ends]]) addEventListener(name, does, { capture: true, signal: gone.signal });
  addEventListener('wheel', () => (begins(), ends()), { capture: true, passive: true, signal: gone.signal });
  const tick = (now) => {
    if (gone.signal.aborted) return;
    const took = now - last;
    last = now;
    if (opening && !stood) {
      hold = Math.max(hold, took);
      if (/· (all )?passed/.test(doc.getElementById('solid-facts')?.textContent)) (stood = now), say();
    }
    move?.push(took);
    if (move && now > until) {
      moves.push(tells(move));
      if (moves.length > TOLD) moves.shift();
      move = null;
      say();
    }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
  say();
  return () => (gone.abort(), el.remove());
}
