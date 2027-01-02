// Which of the page's checks runs on which machine, and in what order. Dealt by their place in the list, one new check moved all that came
// after it: the two longest of 3D came to one machine, and one of them had no answer within its minute (2027-01-01). So they are dealt by
// how long they take, the longest first, each to the machine with the least to do.

/** The long ones, in s on the site's machine (the longer of two runs, 2027-01-01 and 02). Most of it is 3D painted without a graphics card. One that is missing here
 * counts as light, so a third heavy one ran beside two: with `view-menu` and `picture` so, four parts had no answer within their minute (2027-01-02). */
const LONG = {
  pocket: 279, shadows: 186, solid: 176, 'view-menu': 140, finer: 138, play: 129, below: 122, over3d: 111, looks: 108, batch: 104, 'export-hand': 87, picture: 83, program: 82,
  rests: 67, 'export-full': 65, 'in-space': 64, line: 54, grid: 45, ground: 42, typed: 42, sunlight: 40, start: 36, standing: 35, washes: 26, light: 25, ai: 25, windows: 24, points: 24,
  section: 22, walks: 22, sticks: 22, thin: 20, elevation: 18, back: 18, opened: 17, frames: 16, agent: 15,
  again: 30, // guessed from 30 s here without a graphics card (2027-01-02)
};
/** Any other, and from where on one is heavy: of those no more than two run beside each other. */
const [SHORT, HEAVY] = [7, 30];
const long = (part) => LONG[part] ?? SHORT;
export const heavy = (part) => long(part) >= HEAVY;
/** Those that paint by the clock: water dries, a hand that rests sprays on. Beside two of 3D one took 113 s in place of 18, and its water was
 * dry before it looked (2027-01-01); so they come when all others are done, two at a time:
 * as slow as there, four at once failed here as well. */
const CLOCK = ['washes', 'spray', 'tape', 'hair', 'sticks', 'oil', 'palette'];
export const byClock = (part) => CLOCK.includes(part);

/** The parts of each of `loads.length` machines, where each has so many s to do already; the longest first. */
export function dealt(parts, loads) {
  const unknown = [...Object.keys(LONG), ...CLOCK].filter((part) => !parts.includes(part));
  if (unknown.length) throw new Error(`no such check: ${unknown}`);
  const shares = loads.map((load) => ({ load, parts: [] }));
  for (const part of [...parts].sort((a, b) => long(b) - long(a))) {
    const least = shares.reduce((a, b) => (b.load < a.load ? b : a));
    least.parts.push(part);
    least.load += long(part);
  }
  return shares.map((share) => share.parts);
}
