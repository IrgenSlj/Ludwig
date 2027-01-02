// The view before this one and the one after, in 3D by typed commands (V238, V595); and with `numbers` in its address the page says how
// quick it is on this device (10.4).

import { check } from './common.mjs';
import { drawn, hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const call = (id, args) => window.pad.pad.commit(window.pad.pad.call({ id, args }));
/** As the keys and the typed words do it while a view of 3D is in hand. */
const run = (id) => window.pad.solids.keys[id]();
const stands = () => window.pad.solids.brush.seen(window.pad.solids.eye).map((n) => n.toPrecision(4)).join();
/** Where it stands once ten frames passed without a move: it is fitted to the box some frames after that stands. */
const rests = async () => {
  const seen = () => window.pad.solids.brush.seen(window.pad.solids.eye).join();
  for (let at = seen(), still = 0; still < 10; ) {
    await new Promise((done) => requestAnimationFrame(done));
    const now = seen();
    still = now === at ? still + 1 : 0;
    at = now;
  }
};
const says = () => document.getElementById('numbers')?.textContent;

try {
  const tab = await browser.tab();
  await tab.size(900, 600);
  await tab.still();
  await tab.open(`${url()}&numbers`);
  await ready(tab);
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).at(-1).meta.id), depth: 2700, name: 'Box' });
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.rows.length, (n) => n === 1, 'back-forth: the box stands');
  await on(tab, rests);
  const first = await on(tab, stands);
  // The first move comes as soon as the page began, as on a quick machine; and the turn takes longer than the half second after which a
  // next move keeps the view, as on a slow one or under a hand that rests.
  await on(tab, () => {
    const { solids } = window.pad;
    const began = performance.now();
    performance.now = () => Performance.prototype.now.call(performance) - began;
    solids.move = (...by) => {
      Object.getPrototypeOf(solids).move.apply(solids, by);
      for (const from = performance.now(); performance.now() - from < 600; );
    };
  });
  await tab.turn([450, 300], [520, 320], [600, 330]);
  await on(tab, () => delete window.pad.solids.move && delete performance.now);
  await on(tab, rests);
  const second = await on(tab, stands);
  check(first !== second, 'back-forth: a turn moves the view');
  const goes = async (id, to, what) => {
    await on(tab, run, id);
    await until(tab, stands, (is) => is === to, `back-forth: ${what}`);
  };
  await goes('zoom_previous', first, 'back to where it stood before the turn');
  await goes('zoom_next', second, 'and forward again');
  await goes('zoom_previous', first, 'and back once more');
  await tab.turn([450, 300], [450, 360], [450, 400]);
  await on(tab, rests);
  const third = await on(tab, stands);
  await on(tab, run, 'zoom_next');
  check((await on(tab, stands)) === third, 'back-forth: a turn goes on from there: there is none after');

  const told = await until(tab, says, (t) => /^3D stood after [\d.]+ s · longest hold \d+ ms\n(   [\w ]+\d+ ms · fetching \d+ ms · hold \d+ ms\n)+1 {2}\d+ frames · \d+ ms each · longest \d+ ms/.test(t), 'back-forth: it says its numbers');
  const way = told.split('\n').filter((line) => line.startsWith('   '));
  check(told.split('\n').length <= 5 + way.length, `back-forth: the last moves only: ${told}`);
  // What each part of the opening took (10.8): together it is all of it.
  const names = way.map((line) => line.slice(3, 18).trim());
  check(names.toSorted().join() === '3D module,first painting,program,project,solids', `back-forth: the parts of the opening: ${names}`);
  const sum = way.reduce((all, line) => all + Number(line.slice(18).split(' ms')[0]), 0) / 1000;
  check(Math.abs(sum - Number(told.match(/after ([\d.]+) s/)[1])) < 0.06, `back-forth: they are all of it: ${told}`);

  // Without the address they wait behind a setting, off by default (V606).
  await tab.open(url());
  await ready(tab);
  await drawn(tab); // the settings know what is set from the first frame on
  check((await on(tab, says)) === undefined, 'back-forth: nobody sees them unasked');
  const box = () => [...document.querySelectorAll('label.row')].find((l) => l.textContent === 'Speed readings').querySelector('input').click();
  await on(tab, box);
  await until(tab, says, (t) => t?.startsWith('Move the view or draw'), 'back-forth: the setting shows them');
  await on(tab, box);
  await until(tab, says, (t) => t === undefined, 'back-forth: and takes them away');
} finally {
  await close();
}
