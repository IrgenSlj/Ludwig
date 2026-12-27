// The colours a pen is offered beyond the palette of the pad: sixteen of building and land, then eight hues in four even
// tones. The last key doubles how many are shown, 16, 32 and 64, and then goes back; the browser keeps the choice.
import { ours } from './own.js';

const KEPT = ours('ludwig.colours/1');
const NAMED = 'Brick 8f3b2e,Terracotta c46f4e,Sienna 9a5a33,Ochre c08a2e,Olive 7c7a36,Moss 5a6b3b,Pine 2f5d4a,Sage 9db08b,'
  + 'Sky 8db8dc,Steel 5f7f99,Navy 23365f,Aqua 7cc6c3,Lavender b3a4dc,Plum 6b3560,Blush eab8b4,Sand d8c3a0';
const HUES = ['red', 'orange', 'yellow', 'green', 'teal', 'blue', 'violet', 'pink'];
const TONES = {
  Pale: 'fee0dd fee2cf f2e8c3 d4f1d4 c3f3ef d9eaff ebe3fe fedeec',
  Bright: 'ff958e ff9b52 d6b529 75d079 08d2ca 86bafe c4a4fe fe8dc5',
  Deep: 'c13c3b ac5701 867003 098926 05837e 1570d1 8254c4 b53c7f',
  Dark: '65201e 5b2c01 463a00 0c4714 014441 0e3a6d 432b66 5f2042',
};
const LEVELS = [
  NAMED.split(',').map((one) => one.split(' ')).map(([name, hex]) => ({ name, colour: `#${hex}` })),
  Object.entries(TONES).flatMap(([tone, all]) => all.split(' ').map((hex, i) => ({ name: `${tone} ${HUES[i]}`, colour: `#${hex}` }))),
];

let level = 0;
try {
  level = Math.min(Math.max(Math.trunc(Number(localStorage.getItem(KEPT))) || 0, 0), LEVELS.length);
} catch {
  // Storage is blocked: the first colours.
}

/** Those shown after the palette. */
export const more = () => LEVELS.slice(0, level).flat();

/** Whether all are shown: the next step goes back to the first. */
export const all = () => level === LEVELS.length;

export function step() {
  level = all() ? 0 : level + 1;
  try {
    localStorage.setItem(KEPT, String(level));
  } catch {
    // This session still shows them.
  }
}

/** The name of a colour of the palette or of these. */
export const nameOf = (colour, palette) => [...palette, ...LEVELS.flat()].find((p) => p.colour === colour)?.name ?? colour;
