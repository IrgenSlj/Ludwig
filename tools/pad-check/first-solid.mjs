// A view of 3D that a hand is at work in stays where it is: the first solid drawn there does not bring it nearer, and the last one that
// goes does not turn it. A solid that is typed, where nothing was touched, comes into sight. And 3D stands as it was left when it takes
// the place of a drawing again.

import { check } from './common.mjs';
import { hands, on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const solids = () => window.pad.solids.rows?.filter((r) => r.places?.length).length ?? 0;
const stands = () => JSON.stringify(window.pad.solids.stands());
/** The middle of the key in sight that says so, on the view's name or in what opens from it. */
const says = (selector, text) => {
  const el = [...document.querySelectorAll(selector)].find((e) => e.checkVisibility() && e.textContent.trim().startsWith(text));
  const r = el?.getBoundingClientRect();
  return r && [r.x + r.width / 2, r.y + r.height / 2];
};
const press = async (tab, selector, text) => {
  const at = await until(tab, says, Boolean, `first solid: ${text} is in sight`, selector, text);
  await tab.click(...at);
};
try {
  for (const typed of [false, true]) {
    const tab = await browser.tab();
    await tab.still();
    await tab.size(1200, 800);
    await tab.open(url());
    await ready(tab);
    await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
    await hands(tab, '3d');
    await until(tab, () => Boolean(window.pad.solids.x && window.pad.solids.eye), Boolean, 'first solid: 3D stands');
    const before = await on(tab, stands);
    if (typed) {
      await on(tab, () => window.pad.send({ do: 'row', id: 'box', sheet: window.pad.pad.chrome().sheet, args: { corners: [[90000, 0], [91000, 500]], height: 300 } }));
      await until(tab, solids, (n) => n === 1, 'first solid: it is made');
      await until(tab, stands, (at) => at !== before, 'first solid: one that is typed far away comes into sight');
      continue;
    }
    await on(tab, send, { do: 'run', id: 'box' });
    for (const at of [[500, 420], [640, 440], [640, 380]]) await tab.click(...at);
    await until(tab, solids, (n) => n === 1, 'first solid: three clicks make a box');
    await wait(300);
    check((await on(tab, stands)) === before, 'first solid: the view stays where it was drawn');
    await tab.turn([300, 300], [340, 315], [380, 330]);
    const turned = await on(tab, stands);
    check(turned !== before, 'first solid: the right button turns the view');
    await press(tab, '.view-key', 'Perspective');
    await press(tab, '#views button', 'Plans');
    await press(tab, '#views .names button', 'Ground floor');
    await until(tab, () => window.pad.solids.on, (is) => !is, 'first solid: the plan has the window');
    await press(tab, '.view-key', 'Ground floor');
    await press(tab, '#views button', '3D');
    await until(tab, () => window.pad.solids.on, Boolean, 'first solid: and 3D has it again');
    await until(tab, stands, (at) => at === turned, 'first solid: as it was left');
    await tab.key('Escape');
    await on(tab, send, { do: 'undo' });
    await until(tab, solids, (n) => n === 0, 'first solid: it is gone');
    check((await on(tab, stands)) === turned, 'first solid: and where the last one went');
  }
} finally {
  await close();
}
