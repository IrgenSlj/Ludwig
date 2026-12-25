// The building's grid (V228): laid once, it is on every plan and once in 3D, and its one layer hides it in both.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  pad.commit(pad.call({ id, args }));
};
/** How many pieces of loose lines 3D draws. */
const lines = () => {
  const { solids } = window.pad;
  return solids.figures(false)?.length / 16;
};
/** How many px in the middle of the picture, where no button lies, are dark as lines are. */
const inked = async (tab, name) => {
  await wait(300);
  const shot = await tab.shot();
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(shot, 'base64'));
  return on(tab, async (shot) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${shot}`)).blob());
    const flat = new OffscreenCanvas(image.width, image.height).getContext('2d');
    flat.drawImage(image, 0, 0);
    const { data } = flat.getImageData(image.width / 3, image.height / 4, image.width / 2, image.height / 2);
    let n = 0;
    for (let i = 0; i < data.length; i += 4) if (data[i] < 160) n += 1;
    return n;
  }, shot);
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, send, { do: 'new_figure', name: 'First floor' });
  const bare = await inked(tab, 'bare');
  await on(tab, call, 'grid', { steps_across: '3x6000 4500', steps_up: '2x5000' });
  await on(tab, send, { do: 'home' });
  const laid = await inked(tab, 'laid');
  check(laid > bare + 300, `grid: a plan shows it: ${bare} px drawn, then ${laid}`);
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, lines, (n) => n > 100, 'grid: 3D shows it');
  // The lines run on behind all else there is.
  const space = await inked(tab, 'space');
  check(space > 1000, `grid: and as far as they run: ${space} px`);
  await on(tab, call, 'layer', { layer: 'Grid', hidden: true });
  await until(tab, lines, (n) => n === 0, 'grid: its layer hides it in 3D');
  await on(tab, send, { do: 'mode', mode: 'design' });
  check((await inked(tab, 'hidden')) === 0, 'grid: and on the plan');
} finally {
  await close();
}
