// A label by hand in the page, in a real browser (PLAN D1): Ludwig's text key opens a field where it is tapped, and
// what is typed closes as strokes of the lettering; tapped again it opens with its text; one undo takes it back.

import { check } from './common.mjs';
import { on, ready, served, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const labels = () =>
  JSON.parse(window.pad.pad.book()).sheets[0].items.filter((i) => i.body.kind === 'note' && !i.meta.deleted).map((i) => i.body);
const field = () => {
  const f = document.querySelector('textarea.on');
  return f && { text: f.value, focused: document.activeElement === f };
};
/** Waits until the field is open, or shut. */
const until = async (tab, open) => {
  for (let i = 0; i < 100 && Boolean(await on(tab, field)) !== open; i++) await wait(20);
  return on(tab, field);
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'pick', tool: 'text' });
  await tab.click(500, 300);
  check((await until(tab, true))?.focused, 'a tap with the text key opens a field to type in');
  await tab.type('Living room');
  await tab.click(800, 600);
  await until(tab, false);
  let [label, ...more] = await on(tab, labels);
  check(label?.text === 'Living room' && label.lettered === true && more.length === 0, 'a tap beside it keeps one label');
  const wide = label.extent[0];

  await tab.click(520, 312);
  check((await until(tab, true))?.text === 'Living room', 'a tap on the label opens it with its text');
  await tab.type(' 2');
  await tab.click(800, 600);
  await until(tab, false);
  [label, ...more] = await on(tab, labels);
  check(label?.text === 'Living room 2' && label.lettered && more.length === 0, 'it says something else');
  check(label.extent[0] > wide, 'and its box grew with it');
  await on(tab, send, { do: 'undo' });
  check((await on(tab, labels))[0].text === 'Living room', 'one undo brings the first text back');
} finally {
  await close();
}
