// The page: it opens with the mark alone, the other keys soon appear, and they rest only in the flow of the work (B26).

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  // Every state of the keys from the first on, as the page itself saw them.
  await on(tab, () => {
    window.seen = [];
    const groups = ['modes', 'tools', 'values', 'foot', 'line', 'file'];
    const look = () => {
      const shown = groups.filter((g) => !document.body.classList.contains(`rest-${g}`)).join(' ');
      if (window.seen.at(-1) !== shown) window.seen.push(shown);
    };
    new MutationObserver(look).observe(document.body, { attributes: true, attributeFilter: ['class'] });
    look();
  });
  await ready(tab);
  const shown = () => on(tab, () => window.seen.at(-1));
  const ALL = 'modes tools values foot line file';
  const all = (what) => until(tab, () => window.seen.at(-1), (s) => s === ALL, what);
  await all('the keys soon appear');
  const first = await on(tab, () => window.seen);
  const opening = ['file', 'modes file', 'modes tools file', 'modes tools values file', 'modes tools values foot file', ALL];
  check(opening.join().endsWith(first.join()), `the opening: ${first.join(' | ')}`);

  const beside = () => on(tab, () => ['.view-key', '#hint', '#bar'].map((q) => document.querySelector(q)).filter((e) => e && getComputedStyle(e).opacity !== '1').length);
  await wait(400);
  check((await beside()) === 0 && !(await on(tab, () => document.body.classList.contains('opening'))), 'what stands beside the keys shows with them');

  // The words beside the tool begin after the keys of what one draws with, and cover none of them (S4 of the test of 30 December).
  const covered = () => {
    const [a, b] = ['#hint', '#values'].map((q) => document.querySelector(q).getBoundingClientRect());
    return { said: a.width > 0 && b.width > 0, over: a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top };
  };
  for (const tool of ['rectangle', 'circle', 'line']) {
    await on(tab, (tool) => window.pad.send({ do: 'pick', tool }), tool);
    await wait(100);
    const { said, over } = await on(tab, covered);
    check(said && !over, `the hint of ${tool} covers no key: said ${said}, over ${over}`);
  }

  // The shortest times there are.
  const usual = await on(tab, () => window.pad.pad.chrome().display.rest);
  const rest = { idle_s: 3, group_s: 2, plain_s: 2 };
  await on(tab, (rest) => window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { ...window.pad.pad.chrome().display.rest, ...rest } } }), rest);
  const press = (n) =>
    on(tab, (n) => {
      const at = { clientX: 700, clientY: 400, pointerId: 1, pointerType: 'mouse', bubbles: true };
      for (let i = 0; i < n; i++) for (const t of ['pointerdown', 'pointerup']) document.getElementById('pad').dispatchEvent(new PointerEvent(t, at));
    }, n);
  await press(3);
  await wait(3600);
  check((await shown()) === ALL, `out of the flow they stay: ${await shown()}`);
  await press(4);
  await wait(2500);
  await until(tab, () => window.seen.at(-1), (s) => s === '', 'in the flow they rest, the mark last');
  const order = await on(tab, () => window.seen.at(-2));
  check(order === 'file', `the mark rests last: ${order}`);
  await wait(1000);
  await press(1);
  await all('after a pause every key is back');
  await wait(3600);
  check((await shown()) === ALL, `and stays: ${await shown()}`);

  // The right button by a real mouse in Ludwig's Design (B25): it finishes and leaves, and Space starts the command again (V246).
  // In Sketch (V149) a second click does; held, it brings the values.
  await tab.open(url());
  await ready(tab);
  await on(tab, () => {
    window.pad.send({ do: 'mode', mode: 'design' });
    window.pad.send({ do: 'pick', tool: 'polyline' });
  });
  const right = async (hold = 0) => {
    await tab.mouse('mouseMoved', 700, 600);
    const down = tab.mouse('mousePressed', 700, 600, { button: 'right', clickCount: 1, buttons: 2 });
    if (hold) await down.then(() => wait(hold));
    // A click's two halves are sent together: a slow machine that answers the first late would make it a hold.
    await Promise.all([down, tab.mouse('mouseReleased', 700, 600, { button: 'right', clickCount: 1 })]);
  };
  const state = () => {
    const c = window.pad.pad.chrome();
    return `${c.tool} ${c.can_undo}`;
  };
  for (const [x, y] of [[500, 300], [800, 300], [800, 500]]) {
    await tab.click(x, y);
    await wait(500); // each a tap of its own
  }
  await right();
  await until(tab, state, (s) => s === 'select true', 'a right click finishes the line and leaves it');
  await right();
  await until(tab, state, (s) => s === 'polyline true', 'the next starts it again (V418)');
  await right();
  await until(tab, state, (s) => s === 'select true', 'and the next leaves it');
  await tab.key(' ');
  await until(tab, state, (s) => s === 'polyline true', 'the space bar starts it again');
  const look = () => {
    const c = window.pad.pad.chrome();
    return `${c.tool} ${c.style.pen.colour} ${c.style.pen.size} ${c.values_at ? 'values' : 'none'}`;
  };
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'sketch' }));
  for (const tool of ['pen', 'polyline']) {
    const took = await on(tab, (tool) => [
      window.pad.send({ do: 'pick', tool }),
      window.pad.send({ do: 'style', colour: '#2050c0', size: 'bold' }),
    ].join(), tool);
    check(took === 'true,true', `Sketch takes the tool and its looks: ${took}`);
    const had = await on(tab, look);
    check(had.startsWith(`${tool} `) && had.endsWith(' none'), `Sketch begins with its tool: ${had}`);
    await right();
    await until(tab, look, (s) => s.startsWith('select ') && s.endsWith(' none'), `${tool}: a right click puts the tool down`);
    await right();
    await until(tab, look, (s) => s === had, `${tool}: the next starts it again with its colour and width`);
    await right(700);
    await until(tab, look, (s) => s === had.replace(/none$/, 'values'), `${tool}: held, it brings the values`);
    await right();
    await until(tab, look, (s) => s === had, `${tool}: the next click sends them home`);
  }

  // A mouse that rests by a key before the page knows its settings wakes it at once: until it moved again, a press there went to the paper.
  // The page's own keys never rest meanwhile: on a slow computer they had come to rest before, and were counted here.
  await on(tab, () => window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { ...window.pad.pad.chrome().display.rest, idle_s: 0, group_s: 0, plain_s: 0 } } }));
  await until(tab, () => [...document.body.classList].filter((c) => c.startsWith('rest-')).join(), (s) => s === '', 'no key of the page itself rests');
  const woken = await on(tab, async (usual) => {
    const { Rest } = await import('./rest.js');
    const r = document.getElementById('line-key').getBoundingClientRect();
    const rest = new Rest();
    document.body.classList.add('rest-line', 'rest-modes');
    dispatchEvent(new PointerEvent('pointermove', { clientX: r.left + 9, clientY: r.top + 9, pointerType: 'mouse' }));
    rest.render({ ...window.pad.pad.chrome().display, rest: usual });
    await new Promise((ok) => setTimeout(ok, 200));
    return [...document.body.classList].filter((c) => c.startsWith('rest-')).join();
  }, usual);
  check(woken === 'rest-modes', `the key by the mouse is there at once, and it alone: ${woken}`);
} finally {
  await close();
}
