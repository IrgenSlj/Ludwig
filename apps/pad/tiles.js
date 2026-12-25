// Where the windows at the right stand (design system, `Panel`): each in the row of its key, and one that opens pushes up
// only what stands above it. Sums alone, so that a test can ask them (tools/pad-check/frames.mjs).

/** A window no wider than this, px, has one window at a time, over the whole width beside the keys. */
export const PHONE = 640;

/** The measures: a row, as tall as the key beside it, which shrinks in a low window (tokens.css); the gap between two windows,
 * from the window's edge, and from a key. */
export function measures(across, height) {
  if (across <= PHONE) return { row: 44, gap: 11, edge: 10, key: 9 };
  return { row: Math.min(34, Math.max(42, Math.min(0.074 * height, 56)) * 0.85 * 0.76), gap: 11, edge: 13, key: 9 };
}

const SLIM = 236;
const WIDE = 483;
/** The least a window opens to, and what stays free above the highest one, px. */
export const LEAST = 120;
export const ABOVE = 64;

/** How wide one of `count` windows is: two have a row each and are wide, one alone and more than two are slim. */
export function width(count, wide, across, height) {
  const m = measures(across, height);
  if (across <= PHONE) return across - m.edge - 2 * m.key - m.row - 1;
  const most = across - 2 * m.edge - m.row - m.key - 80; // beside the keys at the left too
  return Math.min(wide ?? count === 2 ? WIDE : SLIM, most);
}

/**
 * The windows from the lowest up, `{ at, tall, open, used }`: `at` counts the keys under its own, `tall` is how high it is
 * open, `used` says how lately it was. Answers how far each one's foot is from the bottom and how high it is. Where all that
 * are open have no room, the ones used longest ago are folded.
 */
export function stack(all, across, height) {
  const m = measures(across, height);
  const lay = (folded) => {
    let top = 0;
    return all.map((w) => {
      const tall = w.open && !folded.includes(w) ? Math.max(w.tall, m.row) : m.row;
      const below = Math.max(m.edge + w.at * (m.row + m.gap), top && top + m.gap);
      top = below + tall;
      return { below, tall };
    });
  };
  const open = all.filter((w) => w.open).sort((a, b) => a.used - b.used);
  for (let n = 0; ; n++) {
    const laid = lay(open.slice(0, n));
    const last = laid.at(-1);
    if (!last || last.below + last.tall <= height - ABOVE || n >= open.length - 1) return laid;
  }
}
