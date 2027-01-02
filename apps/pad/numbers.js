// The speed readings (V606): a small window that says how quick the page is on this device, for a person to send back (10.4): when the
// solids stood, what each part of the way took, the longest hold in it, and the frames of the last times a hand moved something. It is there while the setting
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

/** The parts of the opening, by the marks that end them (`performance.mark` in app.js and solid.js); what is left is the solids. */
const PARTS = { program: 'program', project: 'project', painted: 'first painting', module: '3D module' };
const SOLIDS = 'solids';

/** How many of the ms `from` to `to` something was fetched, from the network or the browser's store: several at once count once. */
function fetching(from, to, fetched) {
  let [sum, at] = [0, from];
  for (const [began, ended] of fetched.toSorted((a, b) => a[0] - b[0])) {
    const [begins, ends] = [Math.max(began, at), Math.min(ended, to)];
    if (ends > begins) (sum += ends - begins), (at = ends);
  }
  return sum;
}

/** A line for each part of an opening that took `stood` ms, in the order in which they ended; of a hold over two of them each has its
 * share. `marks` are [name, ms], `holds` [began, ms] and `fetched` [began, ended]. */
export function parts(stood, marks, holds, fetched) {
  const ends = marks.filter(([, at]) => at < stood).toSorted((a, b) => a[1] - b[1]).concat([[SOLIDS, stood]]);
  return ends.map(([name, to], i) => {
    const from = i ? ends[i - 1][1] : 0;
    const held = Math.max(0, ...holds.map(([at, took]) => Math.min(at + took, to) - Math.max(at, from)));
    return `   ${name.padEnd(15)}${ms(to - from).padStart(8)} · fetching ${ms(fetching(from, to, fetched))} · hold ${ms(held)}`;
  });
}

/** Those of this page. */
function opened(stood, holds) {
  const marks = Object.entries(PARTS).flatMap(([mark, name]) => performance.getEntriesByName(mark, 'mark').slice(0, 1).map((m) => [name, m.startTime]));
  const fetched = ['navigation', 'resource'].flatMap((kind) => performance.getEntriesByType(kind)).map((e) => [e.startTime, e.responseEnd]);
  return parts(stood, marks, holds, fetched);
}

/** Puts them on the page; what it gives takes them away. `opening`: whether the page is still opening, as only then that can be timed. */
export function numbers(opening, doc = document) {
  const el = h('output', {
    id: 'numbers',
    style: `position:fixed;z-index:99;left:50%;top:${innerWidth < 640 ? 112 : 64}px;transform:translateX(-50%);padding:6px 10px;white-space:pre;pointer-events:none;font:12px/1.5 ui-monospace,monospace;color:#1c1b19;background:#fffe;border:1px solid #1c1b1933;border-radius:6px`,
  });
  doc.body.append(el);
  const moves = [];
  const holds = []; // of the opening, each [when it began, ms]
  let [last, way, stood, move, until] = [performance.now(), [], null, null, 0];
  const gone = new AbortController();
  const say = () => {
    const first = stood ? `3D stood after ${(stood / 1000).toFixed(1)} s · longest hold ${ms(Math.max(...holds.map(([, took]) => took)))}` : opening ? 'opening …' : 'Move the view or draw; the opening is timed at the next start';
    el.textContent = [first, ...way, ...moves.map((m, i) => `${i + 1}  ${m}`)].join('\n');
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
      holds.push([now - took, took]);
      if (/· (all )?passed/.test(doc.getElementById('solid-facts')?.textContent)) (stood = now), (way = opened(now, holds)), say();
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
