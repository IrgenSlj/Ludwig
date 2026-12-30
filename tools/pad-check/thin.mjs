// The lines of a drawing show thin and all alike at any zoom, whatever they print (V396); one switch shows how thick they are, a
// page always does, and a reload keeps the switch.
import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  const send = (cmd) => on(tab, (cmd) => void window.pad.send(cmd), cmd);
  /** Two level lines through the middle, 60 px apart as seen now, 0.13 and 0.7 mm thick. */
  const lines = () => on(tab, () => {
    const { pad } = window.pad;
    const [a, , , d, e, f] = pad.view(), { sheet } = pad.chrome();
    const row = (id, args) => window.pad.send({ do: 'row', id, sheet, args });
    const items = () => JSON.parse(pad.book()).sheets.find((s) => s.head.meta.id === sheet).items.filter((i) => !i.meta.deleted).map((i) => i.meta.id);
    for (const [y, weight] of [[370, 13], [430, 70]]) {
      const before = items();
      row('line', { refs: [450, 750].map((x) => [(x - e) / a, (y - f) / d]) });
      row('restyle', { items: items().filter((id) => !before.includes(id)), weight });
    }
    window.pad.send({ do: 'pick', tool: 'select' });
  });
  /** How many px of a column across the two are ink, for each line. */
  const wide = async () => {
    await drawn(tab);
    return on(tab, async (png) => {
      const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
      const g = Object.assign(document.createElement('canvas'), { width: image.width, height: image.height }).getContext('2d');
      g.drawImage(image, 0, 0);
      const px = g.getImageData(580, 250, 1, 300).data, runs = [];
      for (let i = 0, n = 0; i <= 300; i++) {
        if (i < 300 && px[4 * i] + px[4 * i + 1] + px[4 * i + 2] < 600) n++;
        else if (n) runs.push(n), n = 0;
      }
      return runs;
    }, await tab.shot());
  };
  await lines();
  const zoomed = async (k) => { await send({ do: 'zoom', k }); return wide(); };
  const alike = ([a, b, ...more]) => a <= 2 && a === b && !more.length;
  const apart = ([a, b, ...more]) => b >= 3 * a && !more.length;
  const is = async (test, found, what) => check(test(found), `thin: ${what}: ${JSON.stringify(found)}`);
  await is(alike, await zoomed(0.25), 'far out both lines are as thin');
  await is(alike, await zoomed(16), 'and near');
  await send({ do: 'run', id: 'line_weights' });
  await is(apart, await zoomed(1), 'the switch shows how thick they are');
  await tab.open(url());
  await ready(tab);
  check(await on(tab, () => window.pad.pad.chrome().assist.weights), 'thin: a reload keeps the switch');
  await send({ do: 'run', id: 'line_weights' });
  await send({ do: 'new_sheet', kind: 'paper', name: 'Page' });
  await lines();
  await is(apart, await zoomed(4), 'a page shows them as they print');
} finally {
  await close();
}
