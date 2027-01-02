// The files module: an open sheet as SVG, PDF and DXF. Its SVG and PDF of a paper sheet are
// the CLI's, byte for byte, from the page's own book; a sheet with no paper size has neither, and says why.

import { readFileSync } from 'node:fs';
import { Files } from '../../apps/pad/wasm.js';
import { check } from './common.mjs';
import { analysis, drafting } from './drafting-pad.mjs';

export const fBytes = readFileSync(new URL('../../apps/pad/files.wasm', import.meta.url));
const files = new Files(fBytes);
const golden = (name) => readFileSync(new URL(`../../crates/book/tests/golden/${name}`, import.meta.url), 'utf8');
const written = (made, kind) => files.write(kind, made.chrome().sheet, made.book());
const refused = (made, kind) => written(made, kind).then(() => '', (e) => e.message);

// A fault in it is told, and the next file is written by a fresh one (LC9).
const x = await files.load();
let fault = '';
try {
  x.io_reserve(-1); // more than there is: the module traps
} catch (e) {
  fault = e.message;
}
check(/stopped; try again/.test(fault) && (await files.load()) !== x, `a files module that stopped is loaded anew: ${fault}`);

const made = await drafting(4, analysis);
made.command({ do: 'load', book: golden('page-a4-book.json') });
for (const kind of ['svg', 'pdf']) {
  const { bytes: file, told } = await written(made, kind);
  check(new TextDecoder().decode(file) === golden(`page-a4.${kind}`) && told === '', `the module writes the A4's ${kind} as the CLI does`);
}
// Two asked for at once do not get into each other's request.
const both = await Promise.all(['svg', 'pdf'].map((kind) => written(made, kind).then(({ bytes }) => new TextDecoder().decode(bytes), (e) => e.message)));
check(both[0] === golden('page-a4.svg') && both[1] === golden('page-a4.pdf'), `two files at once are each its own: ${both.map((t) => t.slice(0, 50))}`);
const { bytes: file } = await written(made, 'dxf');
check(/^\s*0\r?\nSECTION/.test(new TextDecoder().decode(file)), 'the module writes the A4 as DXF');
const pictured = JSON.parse(made.book());
const like = pictured.sheets[0].items[0];
pictured.sheets[0].items.push({ ...like, meta: { ...like.meta, id: 'photo' }, body: { kind: 'image', hash: '0f'.repeat(32), w: 9, h: 9 } });
const { told } = await files.write('pdf', made.chrome().sheet, JSON.stringify(pictured));
check(/^Left out: 1 of/.test(told), `a picture left out of a PDF is told: ${told}`);
check((await written(made, 'pdf')).told === '', 'and not told again of the next file');
const scaled = JSON.parse(made.book());
const line = scaled.sheets[0].items.find(i => i.meta.id === 'line');
line.body.start = [0, 0];
line.body.spans[0].to = [1, 0];
line.place = [0.0000005, 0, 209.999998, 297];
made.command({ do: 'load', book: JSON.stringify(scaled) });
for (const kind of ['svg', 'pdf']) {
  const { bytes: file, told } = await written(made, kind);
  check(file.length > 0 && told === 'Too short to print at this scale: 1', `the module leaves out the tiny placed line in ${kind} and says so: ${told}`);
}
made.command({ do: 'new_sheet', kind: 'trace', name: 'No page' });
const why = await refused(made, 'pdf');
check(/no paper size/.test(why), `an endless sheet is no page: ${why}`);

// A module that did not come is asked for again.
const late = new Files(new Uint8Array(4));
check(await late.load().then(() => false, () => true), 'a broken module is no module');
late.source = fBytes;
check(await late.load().then(() => true, () => false), 'and the next export loads it');
