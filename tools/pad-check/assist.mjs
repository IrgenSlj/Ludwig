// The keys, the window and the saved choices agree.
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  const state = () => window.pad.pad.chrome().assist;
  await until(tab, () => document.querySelector('#assist-key') && document.querySelector('#tools [data-hue]') !== null, Boolean, 'the first tool rail and its shortcuts are ready');
  await tab.key('4', 2);
  await until(tab, () => document.querySelectorAll('#assist .snaps button').length, (n) => n === 9, 'Ctrl 4 shows the snap choices');
  await tab.key('F8');
  await until(tab, () => document.querySelector('#assist button[title^="Ortho"]')?.ariaPressed, (v) => v === 'true', 'F8 lights Ortho');
  // Points has one key for all views, and its row in the window follows (V442).
  const points = () => on(tab, () => document.querySelector('#assist button[title^="Points"]')?.ariaPressed);
  if ((await points()) !== 'true') throw new Error('points show at first');
  await tab.key('F9');
  await until(tab, () => document.querySelector('#assist button[title^="Points"]')?.ariaPressed, (v) => v === 'false', 'F9 turns the points off');
  const press = (title) => on(tab, (title) => document.querySelector('#assist button[title="' + title + '"]').click(), title);
  await press('Steps of 30 degrees');
  await until(tab, state, (a) => a.step === 30, 'the angle step changed');
  // The last choice is kept too when the page goes before its next frame: here no frame comes any more.
  await drawn(tab);
  await on(tab, () => void (window.requestAnimationFrame = () => 0));
  await press('Snap: End');
  await until(tab, state, (a) => a.out === 1 && a.off.includes('end'), 'the solid view leaves ends out');
  await tab.open(url());
  await ready(tab);
  await until(tab, state, (a) => a.step === 30 && a.ortho && a.out === 1, 'Assist choices survive a reload');
} finally {
  await close();
}
