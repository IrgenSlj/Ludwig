// The issued page read by a reader we did not write (docs/PLANE.md 14.3): opens a saved SVG in the system's browser,
// headless, over its remote debugging protocol on a pipe (no package, no port), and measures it against what the Rust side
// says it drew. Passes when the page reads at its size in mm, the 1,000 mm model line reads 20 mm on the A4 at 1:50,
// and every stroke runs through the middle of each of its own curves and nowhere off them: a flipped arc flag or a
// wrong number moves a stroke off its curve. The browser draws in single precision and an arc as cubics, hence the slack.
//
//   node tools/svg-check.mjs [PAGE.svg [PAGE.json]]    BROWSER=path overrides where the browser is looked for.
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const svg = resolve(process.argv[2] ?? 'crates/sketchbook/tests/golden/page-a4.svg');
const expect = JSON.parse(readFileSync(process.argv[3] ?? svg.replace(/\.svg$/, '.json'), 'utf8'));

const CANDIDATES = [
  process.env.BROWSER,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  'google-chrome',
  'google-chrome-stable',
  'chromium',
  'chromium-browser',
];
const browserPath = CANDIDATES.find((c) => c && spawnSync(c, ['--version']).status === 0);
if (!browserPath) throw new Error('no browser found: set BROWSER');

// A CI runner's kernel may refuse the browser's sandbox; it opens only our own file there, so it runs without one.
const profile = mkdtempSync(join(tmpdir(), 'svg-check-'));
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
// whether each curve's middle is on its stroke (unless it is dashed, where a middle may fall in a gap).
const measure = (strokes) => `(() => {
  const root = document.documentElement, w = root.width.baseVal, h = root.height.baseVal;
  w.convertToSpecifiedUnits(SVGLength.SVG_LENGTHTYPE_MM);
  h.convertToSpecifiedUnits(SVGLength.SVG_LENGTHTYPE_MM);
  const out = { size: [w.valueInSpecifiedUnits, h.valueInSpecifiedUnits], unit: w.valueInSpecifiedUnits / root.viewBox.baseVal.width, strokes: [] };
  for (const [i, curves] of ${JSON.stringify(strokes)}) {
    const el = root.children[i], length = el.getTotalLength(), n = 64;
    const samples = Array.from({ length: n + 1 }, (_, k) => { const q = el.getPointAtLength(length * k / n); return [q.x, q.y]; });
    const middles = el.hasAttribute('stroke-dasharray') ? [] : curves.map((c) => { const p = root.createSVGPoint(); [p.x, p.y] = c.slice(-2); return el.isPointInStroke(p); });
    out.strokes.push({ i, tag: el.tagName, length, samples, middles });
  }
  return out;
})()`;

const fails = [];
const check = (ok, what) => ok || fails.push(what);
try {
  const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
  await send('Page.navigate', { url: 'file://' + svg }, sessionId);
  for (let ready = ''; ready !== 'complete'; ) {
    await new Promise((r) => setTimeout(r, 50));
    ready = (await send('Runtime.evaluate', { expression: 'document.readyState', returnByValue: true }, sessionId)).result.value;
  }
  const got = await send('Runtime.evaluate', { expression: measure(expect.strokes), returnByValue: true }, sessionId);
  if (got.exceptionDetails) throw new Error(JSON.stringify(got.exceptionDetails));
  const page = got.result.value;

  check(page.size.every((s, k) => Math.abs(s - expect.size[k]) < 1e-9) && page.unit === 1, `page ${page.size} mm, ${page.unit} mm a unit`);
  const line = page.strokes.find((s) => s.i === expect.line);
  check(Math.abs(line.length - 20) < 1e-4 && Math.abs(line.length * expect.scale - 1000) < 5e-3, `the 1,000 mm line reads ${line.length} mm at 1:${expect.scale}`);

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
  for (const [s, [, curves]] of page.strokes.map((s, k) => [s, expect.strokes[k]])) {
    const worst = Math.max(...s.samples.map((p) => Math.min(...curves.map((c) => off(c, p)))));
    check(worst < 1e-4, `stroke ${s.i} (${s.tag}) strays ${worst} mm off its curves`);
    check(s.middles.every(Boolean), `stroke ${s.i} (${s.tag}) misses the middle of curve ${s.middles.indexOf(false)}`);
  }
  console.log(JSON.stringify({ browser: browserPath, page: page.size, line: line.length, strokes: page.strokes.length, fails }, null, 2));
} finally {
  if (browser.exitCode === null && browser.signalCode === null) {
    const gone = new Promise((r) => browser.once('exit', r));
    browser.kill();
    await gone;
  }
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}
process.exit(fails.length ? 1 : 0);
