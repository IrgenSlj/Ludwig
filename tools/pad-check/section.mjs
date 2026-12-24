// A section in the page, in a real browser (PLAN S1b): the 3D module comes for it though 3D stays closed; three picks cut
// the part and show what lies beyond the cut, which a tap takes off; a page shows it to scale; it follows a change of the
// drawing in the same step, and a reload brings it back.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, asked, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** Each cut line's box, as `least x, least y, most x, most y`, in the order of the section. */
const cut = () => {
  const { sheets } = JSON.parse(window.pad.pad.book());
  const section = sheets.find((s) => s.head.name === 'Section 1' && !s.head.meta.deleted);
  return (section?.items ?? [])
    .filter((i) => !i.meta.deleted && i.meta.id.startsWith('cut/'))
    .map(({ body: { start, spans } }) => {
      const [xs, ys] = [0, 1].map((k) => [start[k], ...spans.map((s) => s.to[k])]);
      return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)].join();
    })
    .join(' ');
};
/** How many lines it shows beyond the cut. */
const seen = () => (JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Section 1')?.items ?? [])
  .filter((i) => !i.meta.deleted && i.meta.id.startsWith('seen/')).length;
const hint = () => document.querySelector('#hint span').textContent;
/** A point of the figure, in model mm, on the screen. */
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};

export let sectionReport;
try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Frame' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [1200, 1450]] });
  await on(tab, call, 'rectangle', { corners: [[110, 200], [1090, 1380]] });
  const outline = await on(tab, () => {
    const figure = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Frame');
    return figure.items.map((i) => i.meta.id);
  });
  await on(tab, call, 'extrude', { outline: outline[0], depth: 90 });
  await on(tab, send, { do: 'home' });
  check(!asked.includes('solid.wasm'), 'section: a part alone does not bring the 3D module');

  // Along the opening's left side, from its lower corner to its upper one, and looked at to the right.
  await on(tab, send, { do: 'pick', tool: 'section' });
  await until(tab, hint, (t) => t.includes('where the section line starts'), 'the hint asks for the start');
  await tab.click(...(await on(tab, place, 110, 200)));
  await until(tab, hint, (t) => t.includes('where it ends'), 'then for the end');
  await tab.click(...(await on(tab, place, 110, 1380)));
  await until(tab, hint, (t) => t.includes('the side to look at'), 'then for the side');
  if (process.env.SHOT) {
    (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }
  await tab.click(...(await on(tab, place, 700, 700)));
  // The two rails go through the plane; between them the far stile is seen: its long edges.
  const RAILS = '1180,0,1380,90 -70,0,0,90';
  await until(tab, cut, (c) => c === RAILS, 'the rails are cut');
  check((await on(tab, seen)) === 2, `section: the far stile is seen beyond the cut: ${await on(tab, seen)}`);
  check(asked.includes('solid.wasm'), 'section: the 3D module came for it');
  check(await on(tab, () => document.getElementById('solid').hidden), 'section: and 3D stays closed');

  // With the opening's top moved up the rail there is lower; one undo takes the drawing and its section back.
  await on(tab, call, 'move_edge', { edges: [{ item: outline[1], span: 2 }], by: 30 });
  check((await on(tab, cut)) === '1180,0,1380,90 -70,0,-30,90', `section: it follows in the same call: ${await on(tab, cut)}`);
  await on(tab, send, { do: 'undo' });
  check((await on(tab, cut)) === RAILS, 'section: one undo takes both back');
  await on(tab, send, { do: 'redo' });

  // The project's views at the top right: one tap to the section, and back to the drawing it is cut from.
  const views = () => [...document.querySelectorAll('#views [role=group]')].filter((g) => /^(Plans|Sections)$/.test(g.ariaLabel))
    .map((g) => `${g.ariaLabel}: ${[...g.querySelectorAll('button')].map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : ''))}`).join('; ');
  const viewKey = (name) => {
    const r = [...document.querySelectorAll('#views button')].find((b) => b.textContent === name).getBoundingClientRect();
    return [r.left + r.width / 2, r.top + r.height / 2];
  };
  await on(tab, () => document.querySelector('.view-key').click());
  await until(tab, views, (v) => v === 'Plans: Plan,Frame*; Sections: Section 1', 'the views are listed by kind');
  await tab.click(...(await on(tab, viewKey, 'Section 1')));
  await until(tab, views, (v) => v === 'Plans: Plan,Frame; Sections: Section 1*', 'one tap opens the section');
  // What it shows is switched there.
  const switches = () => [...document.querySelectorAll('#views [aria-label=Shows] button')]
    .map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join();
  await until(tab, switches, (v) => v === 'Beyond the cut*,Hidden lines', 'the section has its two switches');
  if (process.env.SHOT3) (await import('node:fs')).writeFileSync(process.env.SHOT3, Buffer.from(await tab.shot(), 'base64'));
  await tab.click(...(await on(tab, viewKey, 'Beyond the cut')));
  await until(tab, switches, (v) => v === 'Beyond the cut,Hidden lines', 'one tap shows the cut alone');
  check((await on(tab, cut)) === '1180,0,1380,90 -70,0,-30,90' && (await on(tab, seen)) === 0, `section: the cut alone: ${await on(tab, cut)}`);
  await tab.click(...(await on(tab, viewKey, 'Beyond the cut')));
  await until(tab, seen, (n) => n === 2, 'section: and one brings back what lies beyond');
  await tab.click(...(await on(tab, viewKey, 'Frame')));
  await until(tab, views, (v) => v === 'Plans: Plan,Frame*; Sections: Section 1', 'and one goes back');

  // On a page at 1:10 the cut is 145 mm wide.
  const id = await on(tab, () => window.pad.pad.chrome().sheets.find((s) => s.name === 'Section 1').id);
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
  // It starts at 0, 0, all of it is in sight, and the list of views has it.
  const page = await on(tab, () => {
    const { rect } = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Sheet 1').head;
    const [a, b, c, d, e, f] = window.pad.pad.view();
    const px = [[rect[0], rect[1]], [rect[2], rect[3]]].map(([x, y]) => [a * x + c * y + e, b * x + d * y + f]);
    return { rect, whole: px.every(([x, y]) => x >= 0 && y >= 0 && x <= innerWidth && y <= innerHeight) };
  });
  check(page.rect.join() === '0,0,420,297' && page.whole, `section: a new sheet starts at 0, 0 and is shown whole: ${JSON.stringify(page)}`);
  const sheets = () => [...document.querySelectorAll('#views [aria-label=Sheets] button')]
    .map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join();
  await on(tab, () => document.querySelector('#views').classList.contains('on') || document.querySelector('.view-key').click());
  await until(tab, sheets, (v) => v === 'Sheet 1*', 'the sheet stands in the list of views');
  await on(tab, () => document.querySelector('.view-key').click());
  const middle = [210, 148.5];
  await on(tab, call, 'place_view', { figure: id, scale: 10, middle });
  // A call made past the page is painted with the page's next own change.
  for (const step of ['undo', 'redo', 'home']) await on(tab, send, { do: step });
  await on(tab, () => new Promise((r) => setTimeout(r, 200)));
  if (process.env.SHOT2) (await import('node:fs')).writeFileSync(process.env.SHOT2, Buffer.from(await tab.shot(), 'base64'));

  // How long a change takes with a section to cut in it: the best of three rounds, as another program on the machine slows one.
  const round = () => on(tab, (item) => {
    const { pad } = window.pad;
    window.pad.send({ do: 'select', sheet: pad.chrome().sheets.find((s) => s.name === 'Frame').id });
    const took = [];
    for (let i = 0; i < 60; i++) {
      const p = pad.call({ id: 'move_edge', args: { edges: [{ item, span: 1 }], by: i % 2 ? -1 : 1 } });
      const t = performance.now();
      pad.commit(p);
      took.push(performance.now() - t);
    }
    return took.sort((a, b) => a - b)[30];
  }, outline[0]);
  let ms = Infinity;
  for (let i = 0; i < 3 && !(ms < 8); i++) ms = Math.min(ms, await round());
  if (process.env.SHOWN) console.log(`a change and its cut take ${ms.toFixed(2)} ms`);
  check(ms < 8, `section: a change and its cut take ${ms.toFixed(2)} ms`);

  // The key in the sheet's settings lays the page's view out: 1:5 is the largest scale at which it fits.
  await on(tab, send, { do: 'select', sheet: await on(tab, () => window.pad.pad.chrome().sheets.find((s) => s.name === 'Sheet 1').id) });
  await on(tab, () => document.querySelector('#layers.on') || document.querySelector('#foot [title^=Layers]').click());
  const inHand = () => document.querySelector('.sheet:not(.layer).on')?.textContent ?? '';
  await until(tab, inHand, (t) => t.includes('Sheet 1'), 'section: the sheet is listed');
  await on(tab, () => document.querySelector('.sheet:not(.layer).on .edit').click());
  const layOut = () => [...document.querySelectorAll('#sheet-settings [aria-label=Views] button')].map((b) => b.textContent).join();
  await until(tab, layOut, (t) => t === 'Lay out', 'section: its settings have the key');
  await on(tab, () => document.querySelector('#sheet-settings [aria-label=Views] button').click());
  const scales = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Sheet 1').items
    .filter((i) => i.body.kind === 'view' && !i.meta.deleted).map((i) => i.body.scale).join();
  await until(tab, scales, (s) => s === '5', 'section: laid out, its view is at 1:5');
  if (process.env.SHOT4) (await import('node:fs')).writeFileSync(process.env.SHOT4, Buffer.from(await tab.shot(), 'base64'));

  const before = await on(tab, cut);
  await new Promise((r) => setTimeout(r, 900)); // the book is kept 400 ms after a change
  await tab.open(url('ludwig'));
  await ready(tab);
  check((await on(tab, cut)) === before && before.length > 0, 'section: a reload has it');
  sectionReport = { change_ms: Number(ms.toFixed(2)) };
} finally {
  await close();
}
