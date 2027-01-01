// The hint beside the tool takes no click that is meant for the drawing (2.38, V440): a place under one of its keys or fields is taken as
// anywhere else, in 2D and in 3D, and the way stays as it was. A pointer that rests there lights it, and then a click presses it.

import { check } from './common.mjs';
import { drawn, hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** What the hint says, and what its keys and fields hold: a place changes the words alone. */
const says = () => document.querySelector('#hint span').textContent;
const holds = () => [...document.querySelectorAll('#hint :is(button, input, select)')].filter((e) => e.checkVisibility({ visibilityProperty: true })).map((e) => e.value || e.textContent).join(' · ');
/** The middle of what can be pressed in the hint, one after the other. */
const parts = () => [...document.querySelectorAll('#hint :is(button, input, select)')].filter((e) => e.checkVisibility({ visibilityProperty: true })).map((e) => {
  const r = e.getBoundingClientRect();
  return [r.left + r.width / 2, r.top + r.height / 2];
});
/** A click by a hand that does not rest: it comes with the move. Sent after a frame it was a rest, where one took over a third of a second. */
const passing = (tab, at) => {
  const left = { button: 'left', clickCount: 1 };
  return Promise.all([tab.mouse('mouseMoved', ...at), tab.mouse('mousePressed', ...at, { ...left, buttons: 1 }), tab.mouse('mouseReleased', ...at, left)]);
};
const focused = () => document.activeElement.closest('#hint') !== null;

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  // In 3D the hint shows beside the commands that have their key there.
  for (const [mode, tools] of [['design', ['dimension', 'circle', 'arc', 'polygon', 'bar']], ['3d', ['bar']]]) {
    await hands(tab, mode);
    if (mode === '3d') await until(tab, () => Boolean(window.pad.solids.x && window.pad.solids.eye), Boolean, 'makes way: 3D stands'); // until then it hears no click
    for (const tool of tools) {
      await on(tab, send, { do: 'pick', tool });
      await drawn(tab);
      const at = await on(tab, parts);
      check(at.length > 0, `makes way: ${tool} in ${mode} has a way or a number beside it`);
      for (const [i, place] of at.entries()) {
        const [words, held] = [await on(tab, says), await on(tab, holds)];
        await passing(tab, place);
        await drawn(tab);
        const now = [await on(tab, says), await on(tab, holds), await on(tab, focused)];
        check(now[0] !== words && !now[2], `makes way: ${tool} in ${mode} takes a place under part ${i + 1} of the hint: ${words} > ${now}`);
        check(now[1] === held, `makes way: ${tool} in ${mode} keeps its way: ${held} > ${now[1]}`);
        await on(tab, send, { do: 'pick', tool: 'select' });
        await on(tab, send, { do: 'pick', tool });
        await drawn(tab);
      }
      await on(tab, send, { do: 'cancel' });
      await tab.mouse('mouseMoved', 700, 500);
    }
  }
  // At rest it lights, and is pressed; within the hint the next click presses at once. The key moves as its words change.
  await hands(tab, 'design');
  await on(tab, send, { do: 'pick', tool: 'circle' });
  await drawn(tab);
  const [at] = await on(tab, parts);
  const lit = () => document.querySelector('#hint:not(.through) button:hover') !== null;
  await tab.mouse('mouseMoved', ...at);
  await until(tab, lit, Boolean, 'makes way: a pointer that rests on the key lights it');
  for (const press of ['a click', 'one more']) {
    const way = await on(tab, holds);
    await tab.click(...(await on(tab, parts))[0]);
    await until(tab, holds, (now) => now !== way, `makes way: then ${press} changes the way`);
  }
  // Off it and back at once it is the drawing's again.
  await tab.mouse('mouseMoved', 700, 500);
  await tab.mouse('mouseMoved', ...at);
  check(!(await on(tab, lit)), 'makes way: a pointer that only passes goes through');
} finally {
  await close();
}
