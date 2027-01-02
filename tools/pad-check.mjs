// Drives Ludwig's built modules the way the browser client does, and checks their budgets.
// Run tools/pad.sh first, then: node tools/pad-check.mjs
// Exits 1 when a check fails, timings included (in CI too). Prints the measurements as JSON.
// `node tools/pad-check.mjs curves rail` runs those parts alone, a few at a time, and says in one line each how long it took.
// SHARE=2/3 runs the second of three shares, as the site's machines do side by side (docs/decisions/checks.md); without it all run.
// The parts, in tools/pad-check/: the pen, then the drafting tools with the analysis and files modules, then the
// page beside a program and, in the system's browser, its proposal and the person's answer, the program itself with the page
// and an agent, a typed label, a title block, a DXF file read in, the lists of
// sheets and layers, where the page keeps its book, its 3D with its looks and the parts of
// its window, and the house that comes with it.

import { availableParallelism } from 'node:os';
import { ANALYSIS_GZIP, BUDGET, DRAFTING_GZIP, FILES_GZIP, SOLID_GZIP, check, fails } from './pad-check/common.mjs';
import { byClock, dealt, heavy } from './pad-check/dealt.mjs';

const page = (part) => import(`./pad-check/${part}.mjs`).catch((e) => {
  throw new Error(`the part "${part}": ${e.message}`, { cause: e });
});
/** How long the houses at the end take, in s on the site's machine: 24 for the first, and for the villa (`speed`) guessed from 131 s here without a
 * graphics card (2027-01-02). The second share has them. */
const HOUSE = 155;
const AT_ONCE = Number(process.env.AT_ONCE) || Math.min(4, availableParallelism());
/** How long each part that opens a browser took, in ms. */
const timings = {};
const timed = async (part) => {
  const started = performance.now();
  try {
    return await page(part);
  } finally {
    timings[part] = Math.round(performance.now() - started);
  }
};
/** Runs the parts of a list, a few at a time and half as many heavy ones, and those that go by the clock after them, half as many too: what each gave, by its name. */
const all = async (parts) => {
  const first = await some(parts.filter((part) => !byClock(part)), AT_ONCE);
  return { ...first, ...(await some(parts.filter(byClock), Math.ceil(AT_ONCE / 2))) };
};
const some = async (parts, hands) => {
  const done = {};
  const [heavies, others] = [parts.filter(heavy), parts.filter((part) => !heavy(part))];
  const hand = async (_, nth) => {
    const next = () => (nth < hands / 2 ? (heavies.shift() ?? others.shift()) : others.shift());
    // One that stops is a fault like any other, and the others say theirs in the same run.
    for (let part; (part = next()); ) done[part] = await timed(part).catch((e) => void fails.push(`${e.message} (it stopped)`));
  };
  await Promise.all(Array.from({ length: hands }, hand));
  return done;
};
if (process.argv.length > 2) {
  await all(process.argv.slice(2));
  console.log(Object.entries(timings).map(([part, ms]) => `${part} ${(ms / 1000).toFixed(1)} s`).join('\n'));
  for (const fault of fails) console.log(`✗ ${fault}`);
  process.exit(fails.length ? 1 : 0);
}
// The timed parts, one after another and before all others. A part waits at its top level, so written as plain imports they ran side by
// side, and three times in two days the pen's slowest input was timed beside starting browsers: 2 to 3 ms, alone 0.3 (2026-12-25).
const [nth, of] = (process.env.SHARE ?? '1/1').split('/').map(Number);
if (!(nth >= 1 && nth <= of)) throw new Error(`SHARE is ${process.env.SHARE}: say 2/3 for the second of three`);
/** Whether this share has what is no part of the list: one more is the last of three. */
const mine = (at) => at % of === nth - 1;
const own = mine(2) && {
  pad: await page('pad'),
  drafting: await page('drafting'),
  calls: await page('drafting-calls'),
  files: await page('files'),
  regions: await page('regions'),
  autosave: await page('autosave'),
};

// The parts that open a browser come after the timed ones above: six browsers starting beside the pen once made its slowest
// inputs three times slower (2026-12-22). They run a few at a time. All at once, forty browsers shared the four cores of
// the check's machine, and the longest part had its answer after 50 s, or not within the minute it may take (2026-12-24).
// Even on eight cores, launching eight at once timed out opening the storage test.
const PARTS = [
  'play', 'beside', 'agent', 'back', 'ai', 'talks', 'program', 'stopped', 'solid', 'section', 'opened', 'elevation', 'floor-plan', 'list', 'construction', 'pointed', 'pieces', 'curves',
  'shapes', 'stretch', 'touch', 'label', 'title', 'import', 'mies', 'file', 'model', 'layers', 'prints', 'blocks', 'families', 'recipes',
  'present', 'start', 'windows', 'modes', 'still', 'combine', 'collage', 'press', 'laser', 'light', 'typewriter',
  'notes', 'colours', 'linetype', 'phone', 'pocket', 'in-sight', 'write', 'steps', 'match', 'ask', 'about', 'props', 'points', 'sift', 'materials', 'assist', 'thin', 'standing', 'makes-way', 'fits', 'looks', 'sunlight', 'shadows', 'below', 'ground', 'rests', 'edges', 'through', 'finer', 'shine', 'batch', 'roof', 'site', 'camera', 'back-forth', 'view-menu', 'scenes', 'folders', 'walks', 'clash', 'lost', 'grid', 'grid-names', 'grid-space', 'areas', 'revolve', 'bar', 'finish', 'open', 'line', 'typed', 'at-pointer', 'strip', 'frames', 'shortcuts', 'wheel', 'live', 'move-solid', 'in-space', 'first-solid', 'in-view', 'one-set', 'stands-anew', 'every-view', 'extents', 'touch3d', 'measure', 'issue', 'work-plane', 'pointer', 'names', 'soft', 'picture', 'export-full', 'export-hand', 'over3d', 'follows', 'dark', 'behind', 'sketch-layers', 'hung', 'fade', 'papers', 'sticks', 'tape', 'washes', 'palette', 'spray', 'oil', 'hair', 'scale-bar', 'mouse', 'rail', 'loads', 'again',
];
// The longest first. The house's opening, which is timed, and the large book in the database come alone at the end.
const done = await all(dealt(PARTS, Array.from({ length: of }, (_, at) => (at === 1 ? HOUSE : 0)))[nth - 1]);
// Its opening and the hand on it are timed, so they run after the others: beside some forty browsers it took 20 s on the check's machine (2026-12-24).
const house = mine(1) && (await timed('house'));
const hand = mine(1) && (await timed('keeps-up'));
const speed = mine(1) && (await timed('speed'));
// It writes a book of 8.5 MB to the browser's database again and again: 9 s alone, 28 to 75 s beside three others, and twice
// it had no answer within the minute (2026-12-29).
const store = mine(2) && (await timed('store'));

const { sizes } = await page('modules');

const report = { budget: BUDGET };
if (own) {
  const { lat, p, STROKES, book, loadMs, crossP99, crossKeep } = own.pad;
  const { dBytes, aBytes, dP99, dimP99, denseP95, fP99, hP99 } = own.drafting;
  report.input = { n: lat.length, p50: +p(0.5).toFixed(4), p99: +p(0.99).toFixed(4), max: +lat.at(-1).toFixed(3) };
  report.across = { p99: +crossP99.toFixed(4), keep: +crossKeep.toFixed(3) };
  report.load = { strokes: STROKES, bookBytes: book.length, ms: +loadMs.toFixed(1) };
  report.drafting = { raw: dBytes.length, gzip: sizes.drafting, gzipBudget: DRAFTING_GZIP, hoverP99: +dP99.toFixed(4), dimensionHoverP99: +dimP99.toFixed(4), denseHoverP95: +denseP95.toFixed(4), hatchHoverP99: +hP99.toFixed(4) };
  report.analysis = { raw: aBytes.length, gzip: sizes.analysis, gzipBudget: ANALYSIS_GZIP, boundaryHoverP99: +fP99.toFixed(4), regions: await own.regions.regionBench(aBytes) };
  report.files = { raw: own.files.fBytes.length, gzip: sizes.files, gzipBudget: FILES_GZIP };
}
if (done.solid) report.solid = { raw: done.solid.sBytes.length, gzip: sizes.solid, gzipBudget: SOLID_GZIP, ...done.solid.solidReport };
if (done.section) report.section = done.section.sectionReport;
if (house) report.house = house.houseReport;
if (hand) report.hand = hand.handReport;
if (speed) report.speed = speed.speedReport;
if (store) report.store = store.storeReport;
Object.assign(report, { timings, fails });
console.log(JSON.stringify(report, null, 2));
process.exit(fails.length ? 1 : 0);
