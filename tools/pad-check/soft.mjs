// The views of 3D on their way (CAM1): softly to a place, round and round by the key, once round by an agent's one call about a
// point that stays, stopped by a touch or Escape, and there at once on a system set to less motion.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.at(-1).meta.id;
const stands = () => {
  const { solids } = window.pad;
  return solids.x && solids.eye?.looks && { ...solids.stands(), name: window.pad.windows.name(solids.eye), on: solids.trips.on.size };
};
const middle = (selector, text) => {
  const b = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text)?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
const press = async (tab, selector, text) => tab.click(...(await until(tab, middle, Boolean, `soft: ${selector} ${text ?? ''} is there`, selector, text)));
const views = (asked) => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'views', ...asked })));
/** The turns and tilts the view goes through until it stands, one a frame. */
const watched = (asked) =>
  new Promise((ok) => {
    const { solids } = window.pad;
    if (asked) window.pad.answer(JSON.stringify({ ask: 'views', ...asked }));
    const seen = [];
    const look = () => {
      const { turn, tilt } = solids.stands();
      seen.push([turn, tilt]);
      solids.trips.on.size && seen.length < 2000 ? requestAnimationFrame(look) : ok(seen);
    };
    requestAnimationFrame(look);
  });
const room = async (tab) => {
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  for (const [name, corners] of [['Wall', [[0, 2000], [4000, 2300]]], ['Post', [[9000, 0], [9300, 300]]]]) {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name });
  }
  await on(tab, () => (window.pad.solids.changed(), true)); // `call` tells the page nothing, and 3D may have read the first one already
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, () => window.pad.solids.rows.length, (n) => n >= 2, 'soft: both stand');
  await until(tab, stands, (s) => s && s.on === 0, 'soft: the first look is there at once');
};

try {
  const tab = await browser.tab();
  await room(tab);
  // To a place: several pictures on the way, and exactly there.
  const went = await on(tab, watched, { show: ['Side'], seconds: 1.5 });
  check(went.length > 4, `soft: it goes there in several pictures: ${went.length}`);
  // One slow picture, as the first of a large model may be, does not eat the way: what follows it is still soft.
  const held = (asked) => {
    const { solids } = window.pad;
    window.pad.answer(JSON.stringify({ ask: 'views', ...asked }));
    return new Promise((ok) => {
      let n = 0;
      const look = () => {
        n += 1;
        if (n === 1) for (const end = performance.now() + 700; performance.now() < end; );
        solids.trips.on.size && n < 2000 ? requestAnimationFrame(look) : ok(n);
      };
      requestAnimationFrame(look);
    });
  };
  const slow = await on(tab, held, { show: ['Top'], seconds: 0.5 });
  check(slow > 4, `soft: after one slow picture it goes on softly: ${slow}`);
  await on(tab, watched, { show: ['Side'], seconds: 0.1 });
  const side = await on(tab, stands);
  check(side.tilt === 0 && side.name === 'Side' && !side.perspective, `soft: and stands exactly there: ${JSON.stringify(side)}`);

  // "Orbit the house at eye level" is one call, right after the person looked at it in 3D: level all the way, once round.
  const said = await on(tab, views, { show: ['Eye level'], orbit: 360, seconds: 0.8 });
  check(said.show?.[0] === 'Eye level' && !/drawing/.test(said.note ?? ''), `soft: an agent has it go round at once: ${JSON.stringify(said)}`);
  const round = await on(tab, watched);
  const level = round.slice(-10).every(([, tilt]) => tilt === 0);
  const eye = await on(tab, stands);
  check(level && eye.name === 'Eye level' && eye.tilt === 0, `soft: level, and it ends where it began: ${JSON.stringify(eye)}`);
  const began = round.at(-1)[0];
  const farthest = Math.max(...round.map(([turn]) => Math.abs(((turn - began + 540) % 360) - 180)));
  check(farthest > 90, `soft: it was behind the model on its way: ${farthest}`);
  const post = await on(tab, () => window.pad.solids.rows.find((r) => r.name === 'Post')?.id ?? window.pad.solids.rows[1].id);
  check((await on(tab, views, { orbit: 10, about: 'none' })).refused?.code === 'no_part', 'soft: about a part there is none of is refused');
  await on(tab, watched, { orbit: 90, about: post, seconds: 0.2 });
  check((await on(tab, stands)).turn !== eye.turn, 'soft: and a quarter about one part');
  const height = () => window.pad.solids.stands().height;
  const far = await on(tab, height);
  await on(tab, watched, { about: post, seconds: 0.2 });
  check((await on(tab, height)) < far, `soft: it comes near one part: ${far} ${await on(tab, height)}`);

  // By the key it goes on, until the view is touched, or Escape is pressed.
  for (const stop of ['a touch', 'Escape']) {
    await press(tab, '.view-key');
    await press(tab, '#views .round', 'Go round');
    const one = await until(tab, stands, (s) => s.on === 1, 'soft: the key has it go round');
    await until(tab, stands, (s) => s.turn !== one.turn, 'soft: it goes');
    stop === 'Escape' ? await tab.key('Escape') : await tab.click(600, 700);
    const at = await until(tab, stands, (s) => s.on === 0, `soft: ${stop} stops it`);
    await wait(100);
    check((await on(tab, stands)).turn === at.turn, `soft: and there it stays after ${stop}`);
  }

  // A system set to less motion: there at once, and once round is no motion at all.
  const calm = await browser.tab();
  await calm.still();
  await room(calm);
  const at = await on(calm, () => {
    const { solids } = window.pad;
    window.pad.answer(JSON.stringify({ ask: 'views', show: ['Side'] }));
    return { tilt: solids.stands().tilt, on: solids.trips.on.size };
  });
  check(at.tilt === 0 && at.on === 0, `soft: with less motion it is there at once: ${JSON.stringify(at)}`);
} finally {
  await close();
}
