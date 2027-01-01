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
  /** Two level lines through the middle, 60 px apart as seen now, 0.13 and 0.7 mm thick; `at` is a place on each, off the middle. */
  const lines = () => on(tab, () => {
    const { pad } = window.pad;
    const [a, , , d, e, f] = pad.view(), { sheet } = pad.chrome();
    const row = (id, args) => window.pad.send({ do: 'row', id, sheet, args });
    const items = () => JSON.parse(pad.book()).sheets.find((s) => s.head.meta.id === sheet).items.filter((i) => !i.meta.deleted).map((i) => i.meta.id);
    const at = (x, y) => [(x - e) / a, (y - f) / d];
    window.at = [at(500, 370), at(500, 430)];
    for (const [y, weight] of [[370, 13], [430, 70]]) {
      const before = items();
      row('line', { refs: [at(450, y), at(750, y)] });
      row('restyle', { items: items().filter((id) => !before.includes(id)), weight });
    }
    window.pad.send({ do: 'pick', tool: 'select' });
  });
  /** How many px of a column across the two are ink, for each line, in whichever view has the drawing. */
  const wide = async () => {
    await drawn(tab);
    return on(tab, async (png) => {
      const { pad, windows } = window.pad;
      const beside = windows.panes.findIndex((p) => p.part);
      const [a, , , d, e, f] = beside < 0 ? pad.view() : pad.paneView(beside);
      const [left, top] = beside < 0 ? [0, 0] : windows.panes[beside].part.box;
      const [[x, y1], [, y2]] = window.at.map(([x, y]) => [Math.round(left + a * x + e), Math.round(top + d * y + f)]);
      const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
      const g = Object.assign(document.createElement('canvas'), { width: image.width, height: image.height }).getContext('2d');
      g.drawImage(image, 0, 0);
      const high = y2 - y1 + 30, px = g.getImageData(x, y1 - 15, 1, high).data, runs = [];
      for (let i = 0, n = 0; i <= high; i++) {
        if (i < high && px[4 * i] + px[4 * i + 1] + px[4 * i + 2] < 660) n++;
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
  // A hatch laid far out shows its marks as thin when near, lines and dots both.
  await send({ do: 'zoom', k: 1 / 40 });
  await on(tab, () => {
    const { pad } = window.pad;
    const [a, , , d, e, f] = pad.view(), { sheet } = pad.chrome();
    const at = (x, y) => [(x - e) / a, (y - f) / d];
    const row = (id, args) => window.pad.send({ do: 'row', id, sheet, args });
    for (const [x, material] of [[300, 'LW-MASONRY'], [800, 'LW-SAND']]) {
      row('polyline', { refs: [at(x, 550), at(x + 150, 550), at(x + 150, 700), at(x, 700)], closed: true });
      row('hatch', { at: at(x + 75, 625), material });
    }
    window.hatched = [at(375, 625), at(875, 625)];
  });
  /** The widest run of ink in the rows about the middle of each hatch, px, once that middle is brought there, 100 times as near. */
  const marks = async () => {
    const most = [];
    for (const i of [0, 1]) {
      await on(tab, (i) => {
        window.pad.send({ do: 'zoom', k: 100 });
        const [a, , , d, e, f] = window.pad.pad.view(), [x, y] = window.hatched[i];
        window.pad.send({ do: 'pan_view', dx: 600 - (a * x + e), dy: 400 - (d * y + f) });
      }, i);
      await drawn(tab);
      most.push(await on(tab, async (png) => {
        const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
        const g = Object.assign(document.createElement('canvas'), { width: image.width, height: image.height }).getContext('2d');
        g.drawImage(image, 0, 0);
        let most = 0;
        for (let y = 250; y < 550; y++) {
          const px = g.getImageData(400, y, 400, 1).data;
          for (let x = 0, n = 0; x < 400; x++) most = Math.max(most, n = px[4 * x] + px[4 * x + 1] + px[4 * x + 2] < 600 ? n + 1 : 0);
        }
        return most;
      }, await tab.shot()));
      await send({ do: 'zoom', k: 1 / 100 });
    }
    return most;
  };
  await is((found) => found.every((n) => n > 0 && n <= 4), await marks(), 'the marks of a hatch are thin near by');
  await send({ do: 'run', id: 'line_weights' });
  await is((found) => found.every((n) => n >= 8), await marks(), 'the switch shows how thick a hatch is');
  await send({ do: 'undo' }); await send({ do: 'undo' }); await send({ do: 'undo' }); await send({ do: 'undo' });
  await on(tab, () => {
    window.pad.send({ do: 'zoom', k: 40 });
    const [a, , , d, e, f] = window.pad.pad.view(), [x, y] = window.at[0];
    window.pad.send({ do: 'pan_view', dx: 500 - (a * x + e), dy: 370 - (d * y + f) });
  });
  await is(apart, await wide(), 'the switch shows how thick they are');
  // The same in a view beside the one in hand.
  await zoomed(0.5);
  await on(tab, () => (window.pad.windows.shape('beside'), window.pad.windows.space()));
  await until(tab, () => window.pad.windows.panes.some((p) => p.part), Boolean, 'thin: 3D is in hand beside the drawing');
  await is(apart, await wide(), 'a drawing beside 3D shows them thick too');
  await send({ do: 'run', id: 'line_weights' });
  await is(alike, await wide(), 'and thin at once');
  await send({ do: 'run', id: 'line_weights' });
  await tab.open(url());
  await ready(tab);
  check(await on(tab, () => window.pad.pad.chrome().assist.weights), 'thin: a reload keeps the switch');
  await send({ do: 'run', id: 'line_weights' });
  await on(tab, () => window.pad.windows.shape('one'));
  await send({ do: 'mode', mode: 'design' });
  await send({ do: 'new_sheet', kind: 'paper', name: 'Page' });
  await lines();
  await is(apart, await zoomed(4), 'a page shows them as they print');
} finally {
  await close();
}
