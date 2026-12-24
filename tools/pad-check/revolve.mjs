// Revolve in a real browser (PLAN K3b): two picks turn a ring, 3D measures it, a half turn halves it, and a section along its
// axis cuts both its sides.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const hint = () => document.querySelector('#hint span').textContent;
/** What a pick of each part would say, all of them together: with none picked the view itself says one line. */
const facts = () => {
  const all = document.createElement('div');
  all.innerHTML = window.pad.solids.rows.map((r) => window.pad.solids.row(r)).join(' ');
  return all.textContent;
};
const middle = (sel) => {
  const r = document.querySelector(sel).getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};
/** A point of the figure, in model mm, on the screen. */
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
/** Each cut line's box, as `least x, least y, most x, most y`. */
const cut = () => {
  const { sheets } = JSON.parse(window.pad.pad.book());
  const section = sheets.find((s) => s.head.name === 'Section 1' && !s.head.meta.deleted);
  return (section?.items ?? []).filter((i) => !i.meta.deleted && i.meta.id.startsWith('cut/')).map(({ body: { start, spans } }) => {
    const [xs, ys] = [0, 1].map((k) => [start[k], ...spans.map((s) => s.to[k])]);
    return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)].map(Math.round).join();
  }).sort().join(' ');
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ring' });
  await on(tab, call, 'rectangle', { corners: [[100, 0], [200, 50]] });
  await on(tab, call, 'line', { refs: [[0, -100], [0, 200]] });
  await on(tab, send, { do: 'home' });

  const turn = async (degrees) => {
    await on(tab, send, { do: 'pick', tool: 'revolve' });
    await until(tab, hint, (t) => t.includes('Pick the outline'), 'revolve: the hint asks for the outline');
    check((await on(tab, () => document.getElementById('corner-length').value)) === '360', 'revolve: all the way round is there at the start');
    if (degrees) {
      await tab.click(...(await on(tab, middle, '#corner-length')));
      await on(tab, () => document.getElementById('corner-length').select());
      await tab.type(degrees);
    }
    await tab.click(...(await on(tab, place, 200, 25)));
    await until(tab, hint, (t) => t.includes('the straight line it turns about'), 'revolve: then for the line');
    if (process.env.SHOT) {
      (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
    }
    await tab.click(...(await on(tab, place, 0, 150)));
    await until(tab, () => document.getElementById('toast').textContent, (t) => /Part \d is made/.test(t), 'revolve: the part is made');
  };
  await turn('');
  await on(tab, send, { do: 'mode', mode: '3d' });
  // π (200² − 100²) × 50 mm³.
  const whole = await until(tab, facts, (t) => /0\.0047/.test(t), 'revolve: 3D measures the ring');
  check(/400 × 50 × 400 mm · 0\.00471\d* m³/.test(whole), `revolve: its size and volume: ${whole.slice(0, 200)}`);
  check(/The solid passed its checks/.test(whole), 'revolve: it passed its checks');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}.3d.png`, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, send, { do: 'mode', mode: 'design' });

  await on(tab, send, { do: 'pick', tool: 'section' });
  for (const [says, ...at] of [['where the section line starts', 0, -100], ['where it ends', 0, 200], ['the side to look at', -150, 100]]) {
    await until(tab, hint, (t) => t.includes(says), `revolve: the section asks for ${says}`);
    await tab.click(...(await on(tab, place, ...at)));
  }
  const sides = await until(tab, cut, (t) => t.split(' ').length >= 2, 'revolve: the section is made');
  check(/^-?\d+,-200,-?\d+,-100 /.test(sides) && /100,-?\d+,200$/.test(sides), `revolve: both sides are cut: ${sides}`);
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });

  await turn('180');
  await on(tab, send, { do: 'mode', mode: '3d' });
  const half = await until(tab, facts, (t) => /0\.0023/.test(t), 'revolve: half a turn is half the ring');
  check(/400 × 50 × 200 mm/.test(half), `revolve: and half as high: ${half.slice(0, 200)}`);
} finally {
  await close();
}
