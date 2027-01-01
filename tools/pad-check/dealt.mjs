// Which of the page's checks runs on which machine, and in what order. Dealt by their place in the list, one new check moved all that came
// after it: the two longest of 3D came to one machine, and one of them had no answer within its minute (2027-01-01). So they are dealt by
// how long they take, the longest first, each to the machine with the least to do.

/** The long ones, in s on the site's machine of a green run (2027-01-01). Most of it is 3D painted without a graphics card. */
const LONG = {
  shadows: 121, play: 114, finer: 84, solid: 82, looks: 51, rests: 50, below: 50, program: 47, ground: 39, standing: 36, typed: 34, batch: 33,
  walks: 32, sunlight: 31, grid: 29, 'in-space': 24, section: 23, over3d: 23, start: 20, ai: 20, washes: 18, line: 18, elevation: 18, back: 18,
  opened: 17, sticks: 16, frames: 16, windows: 15, agent: 15,
};
/** Any other, and from where on one is heavy: of those no more than two run beside each other. */
const [SHORT, HEAVY] = [7, 30];
const long = (part) => LONG[part] ?? SHORT;
export const heavy = (part) => long(part) >= HEAVY;

/** The parts of each of `loads.length` machines, where each has so many s to do already; the longest first. */
export function dealt(parts, loads) {
  const unknown = Object.keys(LONG).filter((part) => !parts.includes(part));
  if (unknown.length) throw new Error(`no such check: ${unknown}`);
  const shares = loads.map((load) => ({ load, parts: [] }));
  for (const part of [...parts].sort((a, b) => long(b) - long(a))) {
    const least = shares.reduce((a, b) => (b.load < a.load ? b : a));
    least.parts.push(part);
    least.load += long(part);
  }
  return shares.map((share) => share.parts);
}
