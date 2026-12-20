// The issued page read by readers we did not write (docs/PLANE.md 14.3, 14.5). The system's browser opens the saved
// SVG, headless, over its remote debugging protocol on a pipe (no package, no port), and measures it against what the
// Rust side says it drew. The saved PDF is turned into SVG by a PDF reader, where one is installed, and measured the
// same way. Each passes when the page reads at its size in mm, the 1,000 mm model line reads 20 mm on the A4 at 1:50,
// and every stroke runs through the middle of each of its own curves and nowhere off them: a flipped arc or a wrong
// number moves a stroke off its curve. The browser draws in single precision and an arc as cubics; the PDF reader
// keeps its points on a grid of 1/256 pt (1.4 um), hence the slack.
// The PDF viewport is also checked directly, since vector readback does not use the measurement scale.
//
//   node tools/page-check.mjs [PAGE]   reads PAGE.svg, PAGE.pdf and PAGE.json; BROWSER=path and PDF_READER=path
//                                      override where each is looked for.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const name = resolve(process.argv[2] ?? 'crates/sketchbook/tests/golden/page-a4');
const expect = JSON.parse(readFileSync(name + '.json', 'utf8'));
const mmPerPoint = 25.4 / 72;

const CANDIDATES = [
  process.env.BROWSER,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  'google-chrome',
  'google-chrome-stable',
  'chromium',
  'chromium-browser',
];
const runs = (c, flag) => c && spawnSync(c, [flag]).status === 0;
const browserPath = CANDIDATES.find((c) => runs(c, '--version'));
if (!browserPath) throw new Error('no browser found: set BROWSER');
// The PDF reader, told to keep the page's own size: by default it fits a page to whole points of paper.
const readerPath = [process.env.PDF_READER, 'pdftocairo'].find((c) => runs(c, '-v'));
const READER_FLAGS = ['-svg', '-noshrink', '-nocenter'];

// A CI runner's kernel may refuse the browser's sandbox; it opens only our own file there, so it runs without one.
const profile = mkdtempSync(join(tmpdir(), 'page-check-'));
const flags = ['--headless=new', '--remote-debugging-pipe', '--no-first-run', '--no-default-browser-check'];
if (process.env.CI) flags.push('--no-sandbox');
const browser = spawn(browserPath, [...flags, '--user-data-dir=' + profile, 'about:blank'], {
  stdio: ['ignore', 'ignore', 'pipe', 'pipe', 'pipe'],
});
let said = '';
browser.stderr.on('data', (chunk) => (said = (said + chunk).slice(-2000)));

// The protocol on the pipe: JSON messages, each ended by a NUL.
let id = 0;
let buffered = '';
const pending = new Map();
// If the browser dies, every question still open fails with what it last said.
let dead = '';
const died = (why) => {
  dead ||= `the browser ${why}: ${said.trim() || 'it said nothing'}`;
  for (const [, fail] of pending.values()) fail(new Error(dead));
  pending.clear();
};
browser.once('exit', (code, signal) => died(`exited (${code ?? signal})`));
browser.stdio[3].on('error', (e) => died(`closed its pipe (${e.code})`));
browser.stdio[4].on('error', (e) => died(`closed its pipe (${e.code})`));
browser.stdio[4].on('data', (chunk) => {
  buffered += chunk.toString('utf8');
  for (let end; (end = buffered.indexOf('\0')) >= 0; buffered = buffered.slice(end + 1)) {
    const m = JSON.parse(buffered.slice(0, end));
    if (pending.has(m.id)) {
      const [ok, fail] = pending.get(m.id);
      pending.delete(m.id);
      m.error ? fail(new Error(JSON.stringify(m.error))) : ok(m.result);
    }
  }
});
const send = (method, params = {}, sessionId) =>
  new Promise((ok, fail) => {
    if (dead) return fail(new Error(dead));
    pending.set(++id, [ok, fail]);
    browser.stdio[3].write(JSON.stringify({ id, method, params, sessionId }) + '\0');
  });

// What the page measures, in the page itself: its size in mm, then for each stroke its length, samples along it and
// whether each curve's middle is on its stroke (unless it is dashed, where a middle may fall in a gap). An element
// may carry its own transform: its points are taken to the root's units, then to mm.
const measure = (strokes) => `(() => {
  const root = document.documentElement, w = root.width.baseVal, h = root.height.baseVal;
  w.convertToSpecifiedUnits(SVGLength.SVG_LENGTHTYPE_MM);
  h.convertToSpecifiedUnits(SVGLength.SVG_LENGTHTYPE_MM);
  const unit = w.valueInSpecifiedUnits / root.viewBox.baseVal.width;
  const out = { size: [w.valueInSpecifiedUnits, h.valueInSpecifiedUnits], unit, strokes: [] };
  const shapes = [...root.children].filter((e) => e instanceof SVGGeometryElement);
  for (const [i, curves] of ${JSON.stringify(strokes)}) {
    const el = shapes[i], m = root.getScreenCTM().inverse().multiply(el.getScreenCTM()), back = m.inverse();
    const uniform = m.b === 0 && m.c === 0 && Math.abs(m.a - m.d) <= 1e-6 * Math.abs(m.a);
    const mm = (q) => { const r = q.matrixTransform(m); return [r.x * unit, r.y * unit]; };
    const length = el.getTotalLength() * Math.abs(m.a) * unit, n = 64;
    const samples = Array.from({ length: n + 1 }, (_, k) => mm(el.getPointAtLength(el.getTotalLength() * k / n)));
    const dashed = getComputedStyle(el).strokeDasharray !== 'none';
    const middles = dashed ? [] : curves.map((c) => {
      const [x, y] = c.slice(-2), p = new DOMPoint(x / unit, y / unit).matrixTransform(back);
      const q = root.createSVGPoint(); [q.x, q.y] = [p.x, p.y];
      return el.isPointInStroke(q);
    });
    out.strokes.push({ i, tag: el.tagName, uniform, length, samples, middles });
  }
  return out;
})()`;

const fails = [];
const check = (ok, what) => ok || fails.push(what);
let sessionId;

// Opens one SVG file and measures it.
const open = async (file) => {
  await send('Page.navigate', { url: 'file://' + file }, sessionId);
  for (let ready = ''; ready !== 'complete'; ) {
    await new Promise((r) => setTimeout(r, 50));
    ready = (await send('Runtime.evaluate', { expression: 'document.readyState', returnByValue: true }, sessionId)).result.value;
  }
  const got = await send('Runtime.evaluate', { expression: measure(expect.strokes), returnByValue: true }, sessionId);
  if (got.exceptionDetails) throw new Error(JSON.stringify(got.exceptionDetails));
  return got.result.value;
};

// How far a point is from a curve, each given with its middle last: a segment [L, ax, ay, bx, by, mx, my], an arc
// [A, cx, cy, r, mx, my] or a circle [C, cx, cy, r, mx, my]; on an arc or a circle within the browser's cubic error.
const off = ([kind, ...v], [x, y]) => {
  if (kind === 'L') {
    const [ax, ay, bx, by] = v, dx = bx - ax, dy = by - ay;
    const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)));
    return Math.hypot(x - ax - t * dx, y - ay - t * dy);
  }
  return Math.abs(Math.hypot(x - v[0], y - v[1]) - v[2]) - 3e-4 * v[2];
};

// The checks on one reading: `what` names it, `slack` is how far in mm its reader may move a point.
const judge = (what, page, slack, unit) => {
  check(page.size.every((s, k) => Math.abs(s - expect.size[k]) < slack), `${what}: page ${page.size} mm`);
  check(Math.abs(page.unit - unit) <= 1e-6 * unit, `${what}: ${page.unit} mm a unit, not ${unit}`);
  const line = page.strokes.find((s) => s.i === expect.line);
  check(Math.abs(line.length - 20) < slack, `${what}: the line reads ${line.length} paper mm`);
  for (const [s, [, curves]] of page.strokes.map((s, k) => [s, expect.strokes[k]])) {
    const worst = Math.max(...s.samples.map((p) => Math.min(...curves.map((c) => off(c, p)))));
    check(s.uniform, `${what}: stroke ${s.i} (${s.tag}) is stretched`);
    check(worst < slack, `${what}: stroke ${s.i} (${s.tag}) strays ${worst} mm off its curves`);
    check(s.middles.every(Boolean), `${what}: stroke ${s.i} (${s.tag}) misses the middle of curve ${s.middles.indexOf(false)}`);
  }
  return { page: page.size, line: line.length, strokes: page.strokes.length };
};

// Read the page dictionary of the issued single-page PDF. The viewport and its number formats are inline.
const calibration = (source) => {
  const page = [...source.matchAll(/^\d+ \d+ obj\r?\n([\s\S]*?)^endobj\b/gm)]
    .map(match => match[1]).find(body => /\/Type\s+\/Page\b/.test(body.split(/\bstream\r?\n/, 1)[0]));
  const viewport = page?.match(/\/VP\s*\[\s*<<([\s\S]*)>>\s*\]\s*>>\s*$/)?.[1];
  if (!viewport || !/\/Type\s+\/Viewport\b/.test(viewport)) return null;
  const bbox = viewport.match(/\/BBox\s*\[([^\]]+)\]/)?.[1].trim().split(/\s+/).map(Number);
  const measure = viewport.match(/\/Measure\s*<<([\s\S]*)>>\s*$/)?.[1];
  if (bbox?.length !== 4 || !bbox.every(Number.isFinite) || !/\/Subtype\s+\/RL\b/.test(measure ?? '')) return null;
  const format = key => measure.match(new RegExp(String.raw`/${key}\s*\[\s*<<\s*/Type\s+/NumberFormat\s+/U\s*\(mm\)\s+/C\s+([\d.]+)\s*>>\s*\]`));
  const x = format('X'), d = format('D');
  if (!x || !d || !(Number(x[1]) > 0) || !(Number(d[1]) > 0)) return null;
  return { bbox, modelMmPerPaperMm: Number(x[1]) * Number(d[1]) / mmPerPoint, x };
};

const scaleMatches = reading => Math.abs(20 * reading?.modelMmPerPaperMm - 1000) < 1e-9;

const checkCalibration = (source) => {
  const reading = calibration(source);
  if (!reading) {
    check(false, 'pdf viewport: no readable distance calibration');
    return null;
  }
  const modelMm = 20 * reading.modelMmPerPaperMm;
  check(scaleMatches(reading), `pdf viewport: 20 paper mm read ${modelMm} model mm`);
  const [x0, y0, x1, y1] = reading.bbox.map(p => p * mmPerPoint);
  check(Math.abs(x0) < 1e-9 && Math.abs(y0) < 1e-9 && [x1, y1].every((n, k) => Math.abs(n - expect.size[k]) < 1e-9),
    `pdf viewport: paper bounds ${[x0, y0, x1, y1]}`);
  const [format, factor] = reading.x;
  const altered = source.replace(format, format.replace(factor, String(Number(factor) * 10)));
  const wrong = calibration(altered);
  check(wrong && Math.abs(wrong.modelMmPerPaperMm / reading.modelMmPerPaperMm - 10) < 1e-9 && !scaleMatches(wrong),
    'pdf viewport: tenfold conversion change must fail the calibration check');
  return { paperMm: 20, modelMm };
};

const work = mkdtempSync(join(tmpdir(), 'page-check-pdf-'));
try {
  const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
  ({ sessionId } = await send('Target.attachToTarget', { targetId, flatten: true }));
  const report = { browser: browserPath, svg: judge('svg', await open(name + '.svg'), 1e-4, 1) };
  if (!existsSync(name + '.pdf')) check(false, `pdf: no ${name}.pdf`);
  else {
    report.calibration = checkCalibration(readFileSync(name + '.pdf', 'latin1'));
    if (!readerPath) report.pdf = 'skipped: no PDF reader found (BACKLOG Q22)';
    else {
      const out = join(work, 'page.svg');
      const made = spawnSync(readerPath, [...READER_FLAGS, name + '.pdf', out]);
      if (made.status !== 0) check(false, `pdf: the reader failed: ${made.stderr}`);
      else report.pdf = { reader: readerPath, ...judge('pdf', await open(out), 2e-3, mmPerPoint) };
    }
  }
  console.log(JSON.stringify({ ...report, fails }, null, 2));
} finally {
  if (browser.exitCode === null && browser.signalCode === null) {
    const gone = new Promise((r) => browser.once('exit', r));
    browser.kill();
    await gone;
  }
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
  rmSync(work, { recursive: true, force: true });
}
process.exit(fails.length ? 1 : 0);
