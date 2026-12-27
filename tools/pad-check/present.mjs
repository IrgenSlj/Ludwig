// The page: how long the keys show, full screen with its keys, and presenting without them (V129, V130).

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'sketch' }));

  // Every choice sets the three times, so that "never" is never for the plain keys too.
  const times = await on(tab, async () => {
    const row = document.querySelector('[aria-label="Keys rest out of sight"]');
    const got = {};
    const keys = [...row.querySelectorAll('button')];
    const pressed = () => keys.filter((k) => k.getAttribute('aria-pressed') === 'true').map((k) => k.textContent);
    // The keys know the settings from the first frame on, which nobody clicks ahead of.
    for (let i = 0; i < 500 && !pressed().length; i++) await new Promise((r) => setTimeout(r, 20));
    for (const b of keys) {
      b.click();
      // A frame or two here, more on a busy machine.
      for (let i = 0; i < 100 && pressed().join() !== b.textContent; i++) await new Promise((r) => setTimeout(r, 20));
      const { idle_s, group_s, plain_s } = pad.pad.chrome().display.rest;
      const on = pressed();
      got[b.textContent] = [idle_s, group_s, plain_s, on.join()];
    }
    return got;
  });
  const want = { soon: [10, 6, 6, 'soon'], calm: [20, 12, 10, 'calm'], late: [60, 30, 30, 'late'], never: [0, 0, 0, 'never'] };
  check(JSON.stringify(times) === JSON.stringify(want), `rest times: ${JSON.stringify(times)}`);

  const state = () => {
    const c = pad.pad.chrome();
    const seen = (q) => getComputedStyle(document.querySelector(q)).opacity !== '0';
    return `${c.full ? 'full ' : ''}${c.presenting ? 'presenting ' : ''}${seen('#rail') && seen('#foot') ? 'keys' : 'none'}`;
  };
  const key = (k, shiftKey = false) =>
    on(tab, (key, shiftKey) => {
      document.activeElement?.blur?.();
      dispatchEvent(new KeyboardEvent('keydown', { key, shiftKey, bubbles: true }));
    }, k, shiftKey);
  // All in one go: asked for one by one, they came too far apart on a slow computer (2026-12-23).
  const taps = (n) =>
    on(tab, (n) => {
      for (let i = 0; i < n; i++) document.querySelector('#rail > .key.mark').click();
    }, n);
  const shows = (what, how) => until(tab, state, (s) => s === what, `${how}: ${what}`);

  await shows('keys', 'at the start');
  await on(tab, () => pad.send({ do: 'run', id: 'full_screen' }));
  await shows('full keys', 'full screen keeps its keys');
  await on(tab, () => pad.send({ do: 'run', id: 'full_screen' }));
  await shows('keys', 'full screen left');
  // The same two from the file panel, which stands open as a person presses.
  const press = async (text) => {
    await wait(600); // three quick taps on the mark would present
    await on(tab, (text) => {
      pad.chrome.file.key().click();
      [...document.querySelectorAll('#file button')].find((b) => b.textContent === text).click();
    }, text);
  };
  await press('Full screen');
  await shows('full keys', 'full screen from the file panel');
  await press('Full screen');
  await shows('keys', 'and back');
  await press('Present');
  await shows('presenting none', 'presenting from the file panel');
  await on(tab, () => pad.send({ do: 'run', id: 'present' }));
  await shows('keys', 'presenting left');
  await wait(600);

  await taps(3);
  await shows('presenting none', 'three taps on the mark');
  check(await on(tab, () => !document.querySelector('.panel.on')), 'the file panel is not left open');
  await wait(600);
  await taps(1);
  await wait(100);
  check((await on(tab, state)) === 'presenting none', 'one tap where the mark was opens nothing');
  await wait(600);
  await taps(3);
  await shows('keys', 'three taps bring the keys back');

  await key('F', true);
  await shows('presenting none', 'Shift F');
  await key('Escape');
  await shows('keys', 'Escape brings the keys back');

  await wait(600);
  await taps(1);
  check(await on(tab, () => !!document.querySelector('.panel.on')), 'one tap opens the file panel');
  await wait(600);
  await taps(1);
  check((await on(tab, state)) === 'keys', 'two slow taps do not present');
} finally {
  await close();
}
