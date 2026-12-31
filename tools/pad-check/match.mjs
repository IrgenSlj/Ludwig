// Match in three places (V188), with real clicks: the key under a line's values takes the look of the thing clicked, the one in the
// colour's window its colour alone, both over a line in progress; and with something selected it is that which takes the look.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const chrome = () => { const c = window.pad.pad.chrome(); return { pen: c.style.pen, likes: c.likes ?? null, likens: c.status.likens ?? false, n: c.status.selected }; };
const press = (sel) => document.querySelector(sel).click();

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, (all) => all.forEach((cmd) => window.pad.send(cmd)), [{ do: 'mode', mode: 'design' }, { do: 'run', id: 'line' }, { do: 'style', dash: 'dashed', colour: '#c13c3b' }]);
  const line = async (y) => {
    for (const x of [500, 800]) await tab.click(x, y);
    await tab.key('Enter');
  };
  await line(300);
  await on(tab, (all) => all.forEach((cmd) => window.pad.send(cmd)), [{ do: 'run', id: 'line' }, { do: 'style', dash: 'solid', colour: '#1570d1' }]);
  await line(500);
  await on(tab, (cmd) => window.pad.send(cmd), { do: 'run', id: 'line' });
  await tab.click(500, 600);

  await on(tab, press, '#values .key.swatch');
  await on(tab, press, '#column [data-match="colour"]');
  check((await on(tab, chrome)).likes === 'colour', 'match: the key in the window of the colour waits for a thing');
  await tab.click(650, 300);
  let now = await until(tab, chrome, (c) => !c.likes, 'match: and takes the click');
  check(now.pen.colour === '#c13c3b' && now.pen.dash === 'solid', `match: the colour alone (${JSON.stringify(now.pen)})`);

  await on(tab, press, '#values [data-match="tool"]');
  await until(tab, () => document.querySelector('#values [data-match="tool"]').getAttribute('aria-pressed'), (v) => v === 'true', 'match: the key under the values shows that it waits');
  await tab.click(650, 300);
  now = await until(tab, chrome, (c) => !c.likes, 'match: and takes the click');
  check(now.pen.dash === 'dashed', 'match: all that the tool draws with');
  await tab.click(800, 600);
  await tab.key('Enter');

  await on(tab, (cmd) => window.pad.send(cmd), { do: 'pick', tool: 'select' });
  await tab.click(650, 500);
  await until(tab, chrome, (c) => c.n === 1, 'match: one line is selected');
  await until(tab, () => document.querySelector('#values [data-match="tool"]')?.title ?? '', (t) => t.includes('selected'), 'match: the key speaks of what is selected');
  await on(tab, press, '#values [data-match="tool"]');
  await until(tab, chrome, (c) => c.likens, 'match: what is selected waits for a look');
  await tab.click(650, 600);
  now = await until(tab, chrome, (c) => !c.likens, 'match: and has it');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
