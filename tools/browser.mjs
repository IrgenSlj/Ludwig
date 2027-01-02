// The system's browser, headless, driven over its remote debugging protocol on a pipe (no package, no port).
// BROWSER=path overrides where it is looked for.

import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const CANDIDATES = [
  process.env.BROWSER,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  'google-chrome',
  'google-chrome-stable',
  'chromium',
  'chromium-browser',
];
/** Ms a browser may take over one answer: a page that hangs fails by name instead of holding the check. It is no speed
 * limit: on a Mac with a busy disk a saved book of 8 MB once took 19 s. */
const PATIENCE = 60_000;
/** SLOWER=6 runs the pages six times slower: what only the check's machine finds shows here too (2026-12-24). */
const SLOWER = Number(process.env.SLOWER) || 1;
const runs = (c, flag) => c && spawnSync(c, [flag]).status === 0;

/** The keys with names, by the number a browser knows them by, and the character they type. */
const KEYS = {
  Tab: [9], Enter: [13, '\r'], Escape: [27], Backspace: [8], Delete: [46], ' ': [32, ' '], ArrowUp: [38], ArrowDown: [40], ArrowLeft: [37], ArrowRight: [39], PageUp: [33], PageDown: [34],
};

/** Starts a browser with a profile of its own: `path`, `tab(url)`, `thrown`, every error that a page threw and nobody caught,
 * and `close()`. `room()` is the same once more within it: tabs, storage and errors of its own, as in a browser just started. */
export function launch() {
  const path = CANDIDATES.find((c) => runs(c, '--version'));
  if (!path) throw new Error('no browser found: set BROWSER');
  // A CI runner's kernel may refuse the browser's sandbox; it opens only our own files there, so it runs without one.
  const profile = mkdtempSync(join(tmpdir(), 'ludwig-browser-'));
  // A CI runner has no graphics card: the 3D view is then drawn in software, which the browser wants said.
  const flags = ['--headless=new', '--remote-debugging-pipe', '--no-first-run', '--no-default-browser-check'];
  flags.push('--enable-unsafe-swiftshader');
  if (process.env.CARD === 'none') flags.push('--use-angle=swiftshader'); // as on GitHub: no graphics card
  // A page that is not in front would run on this Mac's two slow cores alone: beside its indexing one had no answer in 60 s (2026-12-31).
  flags.push('--disable-renderer-backgrounding');
  if (process.env.CI) flags.push('--no-sandbox');
  const browser = spawn(path, [...flags, '--user-data-dir=' + profile, 'about:blank'], {
    stdio: ['ignore', 'ignore', 'pipe', 'pipe', 'pipe'],
  });
  let said = '';
  browser.stderr.on('data', (chunk) => (said = (said + chunk).slice(-2000)));

  // The protocol on the pipe: JSON messages, each ended by a NUL.
  let id = 0;
  let buffered = '';
  const pending = new Map();
  const thrown = [];
  /** Which room's errors a tab's go to, by its session. */
  const whose = new Map();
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
  browser.stdio[4].setEncoding('utf8');
  browser.stdio[4].on('data', (chunk) => {
    buffered += chunk;
    for (let end; (end = buffered.indexOf('\0')) >= 0; buffered = buffered.slice(end + 1)) {
      const m = JSON.parse(buffered.slice(0, end));
      if (pending.has(m.id)) {
        const [ok, fail] = pending.get(m.id);
        pending.delete(m.id);
        m.error ? fail(new Error(JSON.stringify(m.error))) : ok(m.result);
      } else if (m.method === 'Runtime.exceptionThrown') {
        const { text, exception } = m.params.exceptionDetails;
        (whose.get(m.sessionId) ?? thrown).push(exception?.description ?? text);
      }
    }
  });
  const send = (method, params = {}, sessionId) =>
    new Promise((ok, fail) => {
      if (dead) return fail(new Error(dead));
      const mine = ++id;
      const late = setTimeout(() => {
        pending.delete(mine);
        fail(new Error(`no answer in ${PATIENCE / 1000} s: ${method} ${(params.expression ?? params.url ?? '').slice(0, 120)}`));
      }, PATIENCE);
      const settled = (f) => (v) => (clearTimeout(late), f(v));
      pending.set(mine, [settled(ok), settled(fail)]);
      browser.stdio[3].write(JSON.stringify({ id: mine, method, params, sessionId }) + '\0');
    });

  /** What a part does with a browser, or with one room of it. */
  const seat = (thrown, room) => ({
    path,
    thrown,
    /** The tabs there are, those a page opened too: any of them can be given to `tab`. */
    tabs: async () => (await send('Target.getTargets')).targetInfos.filter((t) => t.type === 'page' && (!room || t.browserContextId === room)),
    /** A tab, new or one of `tabs`: `open(url)` waits for the page, `run(expression)` answers with its value, a promise's too; `size` is the
     * window's in px, `click(x, y, held)` a press of the mouse there, for `held` ms, `twice(x, y)` a double tap, `drag(from, …to)` a drag with the left button, `turn` with the
     * right one and `pan` with the wheel pressed, `type(text)` goes to the field that has the caret,
     * `key(name, modifiers)` presses a key as a person does (Ctrl is 2, Cmd 4), `tabKey()` is Tab, and `shot()` is the window as a PNG in base64. */
    async tab(opened) {
      const { targetId } = opened ?? (await send('Target.createTarget', { url: 'about:blank', browserContextId: room }));
      const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
      whose.set(sessionId, thrown);
      await send('Runtime.enable', {}, sessionId);
      if (SLOWER > 1) await send('Emulation.setCPUThrottlingRate', { rate: SLOWER }, sessionId);
      const run = async (expression) => {
        const got = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }, sessionId);
        if (got.exceptionDetails) throw new Error(JSON.stringify(got.exceptionDetails));
        return got.result.value;
      };
      // The page before may still answer after the address changed, so it is marked, and the new one is waited for.
      const open = async (url) => {
        await run('window.isBefore = true');
        const { errorText } = await send('Page.navigate', { url }, sessionId);
        if (errorText) throw new Error(`${url}: ${errorText}`);
        const end = Date.now() + PATIENCE;
        while (!(await run("!window.isBefore && document.readyState === 'complete'").catch(() => false))) {
          if (Date.now() > end) throw new Error(`${url} did not load in ${PATIENCE / 1000} s`);
          await new Promise((r) => setTimeout(r, 50));
        }
      };
      /** A system set to less motion, from the next page on. */
      const still = () => send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] }, sessionId);
      const size = (width, height) =>
        send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
      const mouse = (type, x, y, more) => send('Input.dispatchMouseEvent', { type, x, y, ...more }, sessionId);
      // A window that still comes down has no keys yet where they will be, so its end is waited for, as a person does.
      const down = "Promise.all([...document.querySelectorAll('.hang')].flatMap((e) => e.getAnimations()).map((a) => a.finished.catch(() => 0))).then(() => 0)";
      // Keys at rest wake as the mouse comes near, so a press in the same instant can go to the paper under one (2026-12-27). No hand is so quick:
      // the move is drawn first. A tab in the background draws nothing: 50 ms then.
      const seen = 'new Promise((r) => (requestAnimationFrame(() => requestAnimationFrame(() => r(0))), setTimeout(r, 50, 0)))';
      const click = async (x, y, held = 0) => {
        const left = { button: 'left', clickCount: 1 };
        await run(down);
        await mouse('mouseMoved', x, y);
        await run(seen);
        await mouse('mousePressed', x, y, { ...left, buttons: 1 });
        if (held) await new Promise((r) => setTimeout(r, held));
        await mouse('mouseReleased', x, y, left);
      };
      // Both taps are sent in one go: on a busy computer the answer to the first came so late that they were two single ones (2026-12-23).
      const twice = (x, y) => {
        const left = { button: 'left', clickCount: 1 };
        const tap = () => [mouse('mousePressed', x, y, { ...left, buttons: 1 }), mouse('mouseReleased', x, y, left)];
        return Promise.all([mouse('mouseMoved', x, y), ...tap(), ...tap()]);
      };
      const drags = (button, buttons) => async (...line) => {
        const by = { button, clickCount: 1 };
        await mouse('mouseMoved', ...line[0]);
        await mouse('mousePressed', ...line[0], { ...by, buttons });
        for (const [i, to] of line.slice(1).entries()) {
          const from = line[i];
          for (const k of [0.3, 0.7, 1]) {
            await mouse('mouseMoved', from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k, { button, buttons });
          }
        }
        await mouse('mouseReleased', ...line[line.length - 1], by);
      };
      const drag = drags('left', 1);
      const turn = drags('right', 2);
      const pan = drags('middle', 4);
      /** Whether the screen takes fingers. */
      const fingers = (enabled) => send('Emulation.setTouchEmulationEnabled', { enabled, ...(enabled && { maxTouchPoints: 5 }) }, sessionId);
      /** A phone's or a tablet's screen, touched with fingers: nothing hovers. */
      const handheld = async (width, height) => {
        await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: true }, sessionId);
        await fingers(true);
      };
      /** Fingers on the screen: `touchStart`, `touchMove` with every finger that is down, `touchEnd` with those that stay. */
      const touch = (type, ...at) =>
        send('Input.dispatchTouchEvent', { type, touchPoints: at.map(([x, y], id) => ({ x, y, id })) }, sessionId);
      // In one go too: a finger that comes up late may be a long press, which is no click.
      const tap = (x, y) => Promise.all([touch('touchStart', [x, y]), touch('touchEnd')]);
      /** Two fingers that go apart (`by` over 1) or together, both where the browser itself would enlarge the page. They are sent one place after
       * the other, as the browser's own gesture never came through on the check's machine, which has another system (2027-01-01). */
      const pinch = async (x, y, by) => {
        const far = (d) => [[x - d, y], [x + d, y]];
        const [from, to] = by > 1 ? [100 / by, 100] : [100, 100 * by];
        await touch('touchStart', ...far(from));
        for (let i = 1; i <= 12; i++) await touch('touchMove', ...far(from + ((to - from) * i) / 12));
        await touch('touchEnd');
      };
      /** The page enlarged by the browser, as it is after such a pinch or a small text field. */
      const enlarged = (pageScaleFactor) => send('Emulation.setPageScaleFactor', { pageScaleFactor }, sessionId);
      const type = (text) => send('Input.insertText', { text }, sessionId);
      const key = async (name, modifiers = 0) => {
        // A sign has no number here: that of its character is another key's, as the full stop's is Delete's.
        const [number, text] = KEYS[name] ?? [/^\w$/.test(name) ? name.toUpperCase().charCodeAt(0) : 0, modifiers ? undefined : name];
        const pressed = { key: name, code: name.length > 1 ? name : undefined, windowsVirtualKeyCode: number, modifiers };
        await send('Input.dispatchKeyEvent', { type: 'keyDown', ...pressed, text }, sessionId);
        await send('Input.dispatchKeyEvent', { type: 'keyUp', ...pressed }, sessionId);
      };
      const tabKey = () => key('Tab');
      const shot = async () => (await send('Page.captureScreenshot', { format: 'png' }, sessionId)).data;
      return { raw: (method, params) => send(method, params, sessionId), open, run, size, still, handheld, fingers, touch, tap, pinch, enlarged, mouse, click, twice, drag, turn, pan, type, key, tabKey, shot, close: () => send('Target.closeTarget', { targetId }) };
    },
  });
  const end = () => {
    browser.kill('SIGKILL');
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
  };
  process.once('exit', end);
  return {
    ...seat(thrown),
    async room() {
      const { browserContextId } = await send('Target.createBrowserContext', { disposeOnDetach: true });
      return { ...seat([], browserContextId), close: () => send('Target.disposeBrowserContext', { browserContextId }) };
    },
    /** At rest it keeps no program running: it ends with the one that started it. */
    rest(still) {
      for (const held of [browser, ...browser.stdio.slice(2)]) still ? held.unref() : held.ref();
    },
    async close() {
      process.off('exit', end);
      if (browser.exitCode === null && browser.signalCode === null) {
        const gone = new Promise((r) => browser.once('exit', r));
        browser.kill();
        await gone;
      }
      for (const pipe of browser.stdio) pipe?.destroy(); // its crash reporter may live on with them, and this program with it
      rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
    },
  };
}
