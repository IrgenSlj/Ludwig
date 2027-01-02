// The issued page read by readers we did not write. The system's browser opens the saved
// SVG (tools/browser.mjs) and measures it against what the Rust side says it drew. The saved PDF is turned into SVG by
// a PDF reader (tools/pdf-svg, built here) and measured the same way. Each passes when the page reads at its size in mm, the 1,000 mm model line reads 20 mm on the A4 at 1:50,
// and every stroke runs through the middle of each of its own curves and nowhere off them: a flipped arc or a wrong
// number moves a stroke off its curve. The browser and the PDF reader work in single precision and draw an arc as
// cubics, hence the slack.
// The PDF viewport is also checked directly, since vector readback does not use the measurement scale.
//
//   node tools/page-check.mjs [PAGE]   reads PAGE.svg, PAGE.pdf and PAGE.json; BROWSER=path overrides where the
//                                      browser is looked for.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { launch } from './browser.mjs';
import { calibration, mmPerPoint } from './pdf-calibration.mjs';

const name = resolve(process.argv[2] ?? 'crates/book/tests/golden/page-a4');
const expect = JSON.parse(readFileSync(name + '.json', 'utf8'));

// The PDF reader, built outside the workspace so that no lockfile we ship holds it.
const root = resolve(import.meta.dirname, '..');
const READER = ['run', '-q', '--locked', '--manifest-path', join(root, 'tools/pdf-svg/Cargo.toml')];
READER.push('--target-dir', join(root, 'target/tools'), '--');

const browser = launch();

// What the page measures, in the page itself: its size in mm, then for each stroke its length, samples along it and
// whether each curve's middle is on its stroke (unless it is dashed, where a middle may fall in a gap). An element
// may carry its own transform: its points are taken to the root's units, then to mm. With `paper` the first shape is
// the white paper under it all (5.11), told by its box in mm and its colour and not counted as a stroke.
const measure = (strokes, paper) => `(() => {
  const root = document.documentElement, w = root.width.baseVal, h = root.height.baseVal;
  w.convertToSpecifiedUnits(SVGLength.SVG_LENGTHTYPE_MM);
  h.convertToSpecifiedUnits(SVGLength.SVG_LENGTHTYPE_MM);
  const unit = w.valueInSpecifiedUnits / root.viewBox.baseVal.width;
  const out = { size: [w.valueInSpecifiedUnits, h.valueInSpecifiedUnits], unit, strokes: [] };
  const shapes = [...root.children].filter((e) => e instanceof SVGGeometryElement);
  if (${paper}) {
    const el = shapes.shift(), { left, top, right, bottom } = el.getBoundingClientRect(), all = root.getBoundingClientRect();
    const mm = w.valueInSpecifiedUnits / all.width;
    out.paper = { box: [left - all.left, top - all.top, right - all.left, bottom - all.top].map((n) => n * mm), fill: getComputedStyle(el).fill };
  }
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

// Opens one SVG file and measures it.
let tab;
const open = async (file, paper = false) => {
  await tab.open('file://' + file);
  return tab.run(measure(expect.strokes, paper));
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
  if (page.paper) {
    const { box, fill } = page.paper;
    check(fill === 'rgb(255, 255, 255)' && [0, 0, ...expect.size].every((n, k) => Math.abs(box[k] - n) < 0.01), `${what}: white paper lies under it all: ${fill} ${box}`);
  }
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
  tab = await browser.tab();
  const report = { browser: browser.path, svg: judge('svg', await open(name + '.svg'), 1e-4, 1) };
  if (!existsSync(name + '.pdf')) check(false, `pdf: no ${name}.pdf`);
  else {
    report.calibration = checkCalibration(readFileSync(name + '.pdf', 'latin1'));
    const out = join(work, 'page.svg');
    const made = spawnSync('cargo', [...READER, name + '.pdf', out]);
    if (made.status !== 0) check(false, `pdf: the reader failed: ${made.error ?? made.stderr}`);
    else report.pdf = judge('pdf', await open(out, true), 2e-3, mmPerPoint);
  }
  console.log(JSON.stringify({ ...report, fails }, null, 2));
} finally {
  await browser.close();
  rmSync(work, { recursive: true, force: true });
}
process.exit(fails.length ? 1 : 0);
