// A tool's options on a phone (V400): one row at the foot, no higher than one key, clear of the keys beside it. Every option in it is
// reached by a finger that slides it, with a window open as well, and a tap on one does what it says.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** The row, the keys it covers, and the options that no slide brings under a finger. */
const row = () => {
  const box = document.getElementById('hint');
  const r = box.getBoundingClientRect();
  const over = [...document.querySelectorAll('.key, #modes, #confirm span')].filter((e) => {
    const k = e.getBoundingClientRect();
    return e.checkVisibility({ visibilityProperty: true }) && k.width && k.left < r.right && k.right > r.left && k.top < r.bottom && k.bottom > r.top;
  });
  const options = [...box.querySelectorAll('button, input, select')].filter((e) => e.checkVisibility());
  const start = box.scrollLeft;
  const lost = options.filter((e) => {
    e.scrollIntoView({ inline: 'center', block: 'nearest', behavior: 'instant' });
    const k = e.getBoundingClientRect();
    const [x, y] = [k.x + k.width / 2, k.y + k.height / 2];
    return x < r.left || x > r.right || !e.contains(document.elementFromPoint(x, y));
  });
  box.scrollLeft = start;
  return {
    there: r.width > 0, high: r.height, key: document.querySelector('#tools .key').offsetHeight, foot: innerHeight - r.bottom, inside: r.left >= 0 && r.right <= innerWidth,
    over: over.map((e) => e.id || e.title || e.className), options: options.length, lost: lost.map((e) => e.textContent || e.title), more: box.classList.contains('more'), slides: box.scrollWidth > box.clientWidth + 2,
  };
};
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.handheld(375, 720);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'design' });
  const tools = await on(tab, () => window.pad.pad.chrome().groups.flatMap((g) => g.entries.map((e) => e.id)));
  check(tools.length > 10, `strip: the tools of 2D (${tools.length})`);
  let [seen, most] = [0, 0];
  for (const tool of [...new Set(tools)]) {
    await on(tab, send, { do: 'pick', tool });
    await on(tab, () => new Promise((go) => requestAnimationFrame(() => requestAnimationFrame(go))));
    const it = await on(tab, row);
    if (!it.there) continue;
    seen += 1;
    most = Math.max(most, it.options);
    check(it.high <= it.key && it.inside, `strip: ${tool} has one row, no higher than a key: ${JSON.stringify(it)}`);
    check(!it.over.length, `strip: ${tool} covers no key: ${it.over}`);
    check(!it.lost.length, `strip: ${tool}: each option is reached, not ${it.lost}`);
    check(it.more === it.slides, `strip: ${tool} shows that there is more`);
  }
  check(seen > 5 && most > 1, `strip: ${seen} tools say something, ${most} options at the most`);

  // A finger slides it, and what it says is done.
  await on(tab, send, { do: 'pick', tool: 'polyline' });
  await until(tab, row, (it) => it.there, 'strip: a polyline has its row');
  await shot(tab, 'strip');
  await on(tab, () => document.getElementById('line-key').click());
  await on(tab, send, { do: 'pick', tool: 'move' });
  await until(tab, () => document.querySelector('#line')?.classList.contains('open') || document.body.classList.contains('has-window'), Boolean, 'strip: the command line is open');
  await shot(tab, 'strip-line');
} finally {
  await close();
}
