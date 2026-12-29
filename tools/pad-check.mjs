// Drives Ludwig's built modules the way the browser client does, and checks their budgets.
// Run tools/pad.sh first, then: node tools/pad-check.mjs
// Exits 1 when a check fails, timings included (in CI too). Prints the measurements as JSON.
// The parts, in tools/pad-check/: the pen, then the drafting tools with the analysis and files modules, then the
// page beside a program and, in the system's browser, its proposal and the person's answer, the program itself with the page
// and an agent, a typed label, a title block, a DXF file read in, the lists of
// sheets and layers, where the page keeps its book, its 3D with its looks and the parts of
// its window, and the house that comes with it.

import { availableParallelism } from 'node:os';
import { gzipSize } from './gzip.mjs';
import { ANALYSIS_GZIP, BUDGET, DRAFTING_GZIP, FILES_GZIP, SOLID_GZIP, check, fails } from './pad-check/common.mjs';

const page = (part) => import(`./pad-check/${part}.mjs`).catch((e) => {
  throw new Error(`the part "${part}": ${e.message}`, { cause: e });
});
// The timed parts, one after another and before all others. A part waits at its top level, so written as plain imports they ran side by
// side, and three times in two days the pen's slowest input was timed beside starting browsers: 2 to 3 ms, alone 0.3 (2026-12-25).
const { lat, p, STROKES, book, loadMs, crossP99, crossKeep } = await page('pad');
const { dBytes, aBytes, dP99, dimP99, denseP95, fP99, hP99 } = await page('drafting');
await page('drafting-calls');
const { fBytes } = await page('files');
const { regionBench } = await page('regions');
await page('autosave');

// The parts that open a browser come after the timed ones above: six browsers starting beside the pen once made its slowest
// inputs three times slower (2026-12-22). They run a few at a time. All at once, forty browsers shared the four cores of
// the check's machine, and the longest part had its answer after 50 s, or not within the minute it may take (2026-12-24).
// Even on eight cores, launching eight at once timed out opening the storage test.
const AT_ONCE = Number(process.env.AT_ONCE) || Math.min(4, availableParallelism());
const PARTS = [
  'play', 'beside', 'agent', 'back', 'ai', 'talks', 'program', 'stopped', 'solid', 'section', 'elevation', 'floor-plan', 'list', 'construction', 'pointed', 'pieces', 'curves',
  'shapes', 'stretch', 'touch', 'label', 'title', 'import', 'mies', 'file', 'model', 'layers', 'prints', 'blocks', 'families',
  'present', 'start', 'windows', 'modes', 'still', 'combine', 'collage', 'press', 'laser', 'light', 'typewriter',
  'notes', 'colours', 'ask', 'about', 'props', 'sift', 'assist', 'fits', 'looks', 'clash', 'lost', 'grid', 'grid-names', 'grid-space', 'revolve', 'bar', 'finish', 'open', 'line', 'frames', 'shortcuts', 'wheel', 'live',
  'move-solid', 'in-space', 'measure', 'work-plane', 'pointer', 'names', 'soft', 'picture', 'over3d', 'follows', 'dark', 'behind', 'scale-bar', 'mouse', 'loads',
];
// Start the long house playback first. The house's opening, which is timed, and the large book in the database come alone at the end.
const timings = {};
const timed = async (part) => {
  const started = performance.now();
  try {
    return await page(part);
  } finally {
    timings[part] = Math.round(performance.now() - started);
  }
};
const done = {};
const left = [...PARTS];
const hand = async () => {
  for (let part; (part = left.shift()); ) done[part] = await timed(part);
};
await Promise.all(Array.from({ length: AT_ONCE }, hand));
const { sBytes, solidReport } = done.solid;
const { sectionReport } = done.section;
// Its opening is timed, so it runs after the others: beside some forty browsers it took 20 s on the check's machine (2026-12-24).
const { houseReport } = await timed('house');
// It writes a book of 8.5 MB to the browser's database again and again: 9 s alone, 28 to 75 s beside three others, and twice
// it had no answer within the minute (2026-12-29).
const { storeReport } = await timed('store');

const dGzip = gzipSize(dBytes).size;
check(dGzip <= DRAFTING_GZIP, `drafting gzip ${dGzip} B`);
const aGzip = gzipSize(aBytes).size;
check(aGzip <= ANALYSIS_GZIP, `analysis gzip ${aGzip} B`);
const fGzip = gzipSize(fBytes).size;
check(fGzip <= FILES_GZIP, `files gzip ${fGzip} B`);
const sGzip = gzipSize(sBytes).size;
check(sGzip <= SOLID_GZIP, `solid gzip ${sGzip} B`);
// The arrangement's panic paths mark where it is linked: in the analysis module alone.
check(!dBytes.includes('plane/src/graph.rs') && aBytes.includes('plane/src/graph.rs'), 'the arrangement is linked once');
// Debug formatting of a string (an `expect` on an error that holds text, a `{:?}`) links the Unicode escape tables:
// about 5 KB gzip. Their panic path is the marker.
check(!dBytes.includes('unicode/printable.rs'), 'the module links string escaping');
// Debug formatting of a float (`f64::clamp`'s panic message, a `{:?}` of a number) links core's float printer:
// about 9 KB gzip. Numbers are written by `zmij`; use `.max(lo).min(hi)` for a clamp.
check(!dBytes.includes('num/flt2dec'), 'the module links core float printing');
// The standard float parser (`str::parse::<f64>`) carries a table of powers of ten: the module is about 11.5 KB gzip
// larger with it than with the JSON reader's own (`json::decimal`).
check(!dBytes.includes('num/dec2flt'), 'the module links the standard float parser');

const report = {
  input: { n: lat.length, p50: +p(0.5).toFixed(4), p99: +p(0.99).toFixed(4), max: +lat.at(-1).toFixed(3) },
  across: { p99: +crossP99.toFixed(4), keep: +crossKeep.toFixed(3) },
  load: { strokes: STROKES, bookBytes: book.length, ms: +loadMs.toFixed(1) },
  drafting: { raw: dBytes.length, gzip: dGzip, gzipBudget: DRAFTING_GZIP, hoverP99: +dP99.toFixed(4), dimensionHoverP99: +dimP99.toFixed(4), denseHoverP95: +denseP95.toFixed(4), hatchHoverP99: +hP99.toFixed(4) },
  analysis: { raw: aBytes.length, gzip: aGzip, gzipBudget: ANALYSIS_GZIP, boundaryHoverP99: +fP99.toFixed(4), regions: await regionBench(aBytes) },
  files: { raw: fBytes.length, gzip: fGzip, gzipBudget: FILES_GZIP },
  solid: { raw: sBytes.length, gzip: sGzip, gzipBudget: SOLID_GZIP, ...solidReport, ...sectionReport },
  house: houseReport,
  timings,
  store: storeReport,
  budget: BUDGET,
  fails,
};
console.log(JSON.stringify(report, null, 2));
process.exit(fails.length ? 1 : 0);
