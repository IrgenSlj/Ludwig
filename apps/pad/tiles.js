// Where the windows beside the keys stand (design system, `Panel`): each in the row of its key. At the right one that opens
// pushes up only what stands above it; at the left it stands beside the other. Sums alone, so that a test can ask them
// (tools/pad-check/frames.mjs).

/** A window no wider than this, px, has one window at a time, over the whole width beside the keys. */
export const PHONE = 640;

/** The measures: a row, as tall as the key beside it, which shrinks in a low window (tokens.css); the gap between two windows,
 * from the window's edge, and from a key. */
export function measures(across, height) {
  if (across <= PHONE) return { row: 44, gap: 11, edge: 10, key: 9 };
  return { row: Math.min(34, Math.max(42, Math.min(0.074 * height, 56)) * 0.85 * 0.76), gap: 11, edge: 13, key: 9 };
}

/** A window's two own widths, px: beside others, and where it has room; no one is made narrower than the first. */
export const SLIM = 236;
export const WIDE = 483;
/** What is in a window stands in two columns from this width on, px. */
export const TWO = 400;
/** The least a window opens to, and is pressed together to; and what stays free above the highest one, px. */
export const LEAST = 120;
export const ABOVE = 64;

/** How high a window may be whose foot is so far from the bottom: half the program's window, on a phone up to what stays free. */
export function most(below, across, height) {
  const free = height - ABOVE - below;
  return Math.max(LEAST, across <= PHONE ? free : Math.min(height / 2, free));
}

/** Which of the windows at the left stand beside the first one, `{ open, aside, keyless }` from the lowest up: a line, or one that is
 * open already, moves there while the one under it is open; one open there stays until it folds, so that nothing moves under a
 * hand. One without a key of its own has no row of its own, so it always does. */
export function asides(all) {
  return all.map((w, i) => i > 0 && (all[0].open || w.keyless || Boolean(w.open && w.aside)));
}

/** How wide one of `count` windows is: as wide as the person made it, `wide` px; else two have a row each and are wide, one alone
 * and more than two are slim. `own` is the least width of one that needs more, until the person sizes it: folded too, so that
 * its sign stays under the pointer that opens it. */
export function width(count, wide, across, height, own = 0) {
  const m = measures(across, height);
  if (across <= PHONE) return across - m.edge - 2 * m.key - m.row - 1;
  const most = across - 2 * m.edge - m.row - m.key - 80; // beside the keys at the left too
  return Math.min(wide ? Math.max(wide, SLIM) : Math.max(own, count === 2 ? WIDE : SLIM), most);
}

/**
 * The windows from the lowest up, `{ at, tall, open, used }`: `at` counts the keys under its own, `tall` is how high it is
 * open, `used` says how lately it was. Answers how far each one's foot is from the bottom and how high it is. Where all that
 * are open have no room they share the height: none is higher than a share, and one that needs less leaves the rest to the
 * others (V402). In a window so low that a share is under `LEAST`, the ones used longest ago are folded.
 */
export function stack(all, across, height) {
  const m = measures(across, height);
  const lay = (folded, share) => {
    let top = 0;
    return all.map((w) => {
      const tall = w.open && !folded.includes(w) ? Math.max(Math.min(w.tall, share), m.row) : m.row;
      const below = Math.max(m.edge + w.at * (m.row + m.gap), top && top + m.gap);
      top = below + tall;
      return { below, tall };
    });
  };
  const fit = (laid) => !laid.length || laid.at(-1).below + laid.at(-1).tall <= height - ABOVE;
  const open = all.filter((w) => w.open).sort((a, b) => a.used - b.used);
  const most = Math.max(LEAST, ...open.map((w) => Math.ceil(w.tall)));
  for (let n = 0; ; n++) {
    const folded = open.slice(0, n);
    for (let share = most; share >= LEAST; share--) {
      const laid = lay(folded, share);
      if (fit(laid)) return laid;
    }
    if (n >= open.length - 1) return lay(folded, LEAST);
  }
}
