// The mode follows the view that is touched (V271): in a window of several views the keys are those of the one in hand, 3D, a sketch
// or a drawing. Only the keys change: each view stays as it lies, and a command that waits for a place in 3D goes on.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.at(-1).meta.id;
/** The mode, and the parts in sight with a star at the one in hand. */
const stands = () => {
  const { windows, pad } = window.pad;
  return `${pad.chrome().modes.find((m) => m.on)?.id}: ${windows.parts.map((p) => windows.name(p).split(',')[0] + (p === windows.worked ? '*' : '')).join(' | ')}`;
};
/** From where each drawing in sight is seen, by its name: five digits, for a view goes over as f64 and is painted in px. */
const lies = () => {
  const { windows, pad } = window.pad;
  const of = (part, [a, b, c, d, e, f], x = 0, y = 0) => `${windows.name(part)} ${[a, b, c, d, e + x, f + y].map((n) => n.toPrecision(5)).join()}`;
  const panes = windows.panes.flatMap(({ part }, at) => (part ? [of(part, pad.paneView(at), ...part.box)] : []));
  return [...(windows.worked ? [of(windows.worked, pad.view())] : []), ...panes].sort().join(' | ');
};
/** How many dark px each drawing's own part has on the screen. */
const inked = async (png, [left, top, w, h]) => {
  const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
  const k = image.width / innerWidth;
  const g = Object.assign(document.createElement('canvas'), { width: w, height: h }).getContext('2d');
  g.drawImage(image, left * k, top * k, w * k, h * k, 0, 0, w, h);
  const px = g.getImageData(0, 0, w, h).data;
  let n = 0;
  for (let i = 0; i < px.length; i += 4) n += px[i] + px[i + 1] + px[i + 2] < 300;
  return n;
};
const mode = (m) => window.pad.send({ do: 'mode', mode: m });

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'run', id: 'line_weights' }); // lines as thick as they print, so that their ink can be counted
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 2300]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name: 'Wall' });
  await on(tab, () => window.pad.windows.shape('beside'));
  const split = await until(tab, stands, (s) => /^design: Room\* \| Persp/.test(s), 'follows: a drawing beside 3D');
  const deep = split.replace('design', '3d').replace('*', '');
  await until(tab, () => window.pad.solids.rows.filter((r) => r.places?.length).length, (n) => n === 1, 'follows: the solid stands in 3D');

  // The drawing is seen from a place of the person's own, which it keeps.
  const first = await on(tab, lies);
  await on(tab, () => {
    const to = { clientX: 300, clientY: 300, bubbles: true, cancelable: true };
    const canvas = document.elementFromPoint(300, 300);
    canvas.dispatchEvent(new WheelEvent('wheel', { ...to, deltaX: 40, deltaY: 30 }));
    canvas.dispatchEvent(new WheelEvent('wheel', { ...to, deltaY: -30, ctrlKey: true }));
  });
  const at = await until(tab, lies, (l) => l !== first && l.startsWith('Room'), 'follows: the drawing is seen from somewhere else');
  const box = await on(tab, () => {
    const [a, , , d, e, f] = window.pad.pad.view();
    return [e - 10, f + 2300 * d - 10, 4000 * a + 20, -2300 * d + 20].map(Math.round); // the wall's outline, and a little round it
  });
  await tab.shot();
  const ink = await on(tab, inked, await tab.shot(), box);

  const keys = () => [...document.querySelectorAll('#tools button')].map((b) => b.title || b.textContent).join();
  const plan = await on(tab, keys);

  // Turning the view of 3D takes it in hand; the drawing stays, to the px.
  const looks = () => [...window.pad.solids.eye.looks].join();
  const before = await on(tab, looks);
  await tab.turn([900, 500], [960, 520]);
  await until(tab, stands, (s) => s === deep, 'follows: 3D is touched, and the keys are those of 3D');
  check((await on(tab, looks)) !== before, 'follows: the same touch turned the view');
  check((await on(tab, lies)) === at, `follows: the drawing stays as it lies: ${await on(tab, lies)}, before ${at}`);
  const beside = await on(tab, inked, await tab.shot(), box);
  check(ink > 100 && Math.abs(beside - ink) < ink / 10, `follows: and is painted: ${beside} dark px, before ${ink}`);
  const solid = await until(tab, keys, (k) => k && k !== plan, 'follows: the keys of 3D stand there');

  // And back.
  await tab.click(300, 700);
  await until(tab, stands, (s) => s === split, 'follows: the drawing is touched, and the keys are those of 2D');
  check((await on(tab, lies)) === at, `follows: it is seen from where it was: ${await on(tab, lies)}, before ${at}`);
  await until(tab, keys, (k) => k === plan && k !== solid, 'follows: the keys are those from before');

  // The switch goes to a view of its mode that is in sight, and the window stays.
  await on(tab, mode, '3d');
  await until(tab, stands, (s) => s === deep, 'follows: the switch takes the view of 3D in hand');
  await on(tab, mode, 'design');
  await until(tab, stands, (s) => s === split, 'follows: and the drawing');
  check((await on(tab, lies)) === at, 'follows: which has not moved');

  // A line that has its first point keeps it while the view of 3D is turned, and has its second after that.
  if ((await on(tab, () => window.pad.pad.chrome().tool)) !== 'line') await on(tab, send, { do: 'pick', tool: 'line' });
  const count = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Room').items.length;
  const had = await on(tab, count);
  await tab.click(200, 600);
  await tab.turn([900, 500], [930, 500]);
  check((await on(tab, stands)) === split, `follows: what is begun goes on: ${await on(tab, stands)}`);
  await tab.click(500, 650);
  await until(tab, count, (n) => n === had + 1, 'follows: the line has both its points');
  await on(tab, send, { do: 'finish' });
  await on(tab, send, { do: 'pick', tool: 'select' });

  // A click there takes 3D in hand, from a line that is begun as well: whoever clicks into a view means that view.
  await on(tab, send, { do: 'pick', tool: 'line' });
  const lines = await on(tab, count);
  await tab.click(200, 600);
  check(await on(tab, () => window.pad.pad.chrome().begun), 'follows: a line has its first point');
  await tab.click(1150, 720);
  await until(tab, stands, (s) => s === deep, 'follows: a click into 3D takes it in hand');
  check((await on(tab, count)) === lines, 'follows: and half a line leaves nothing');
  await tab.click(300, 700);
  await until(tab, stands, (s) => s === split, 'follows: the drawing is in hand again');
  await on(tab, send, { do: 'pick', tool: 'select' });

  // Move, begun in 3D, takes its places from the drawing.
  await tab.turn([900, 500], [930, 500]);
  await until(tab, stands, (s) => s === deep, 'follows: 3D is in hand again');
  await on(tab, send, { do: 'pick', tool: 'move' });
  await on(tab, () => window.pad.send({ do: 'part', part: JSON.parse(window.pad.pad.book()).parts[0].meta.id }));
  await tab.key('Enter');
  await until(tab, () => window.pad.pad.chrome().aims, Boolean, 'follows: Move waits for a place');
  await tab.click(300, 700);
  await until(tab, stands, (s) => s === split, 'follows: the drawing is touched');
  check(await on(tab, () => window.pad.pad.chrome().tool === 'move' && window.pad.pad.chrome().aims), 'follows: and Move still waits for its place');
  await on(tab, send, { do: 'cancel' });
  await on(tab, send, { do: 'pick', tool: 'select' });

  // A sketch in a part has its own mode.
  await on(tab, send, { do: 'new_sheet', kind: 'trace', name: 'Idea' });
  const idea = await until(tab, stands, (s) => s.includes('Idea*'), 'follows: a sketch lies over the drawing');
  check(/^design|^sketch/.test(idea), `follows: ${idea}`);
  await on(tab, () => window.pad.windows.shape('four'));
  await until(tab, stands, (s) => s.split(' | ').length === 4, 'follows: four views');
  const two = await on(tab, () => {
    const { windows, pad } = window.pad;
    const room = pad.chrome().sheets.find((s) => s.name === 'Room').id;
    const other = windows.now.parts.find((p) => p !== windows.worked);
    windows.show(other, { sheet: room });
    return windows.parts.map((p) => [windows.name(p), p.box[0] + p.box[2] / 2, p.box[1] + p.box[3] / 2]);
  });
  const middle = (name) => two.find(([n]) => n === name).slice(1);
  await tab.click(...middle('Room'));
  await until(tab, stands, (s) => /^design: .*Room\*/.test(s), 'follows: a drawing is touched');
  await tab.click(...middle('Idea'));
  await until(tab, stands, (s) => /^sketch: .*Idea\*/.test(s), 'follows: a sketch is touched, and the keys are those of Sketch');
  await tab.click(...middle('Room'));
  await until(tab, stands, (s) => /^design: .*Room\*/.test(s), 'follows: and those of 2D again');
} finally {
  await close();
}
