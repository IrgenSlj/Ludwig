// Oil, acrylic and the palette knife (7.5, A13): blue oil drawn through yellow oil is green there, acrylic covers, an undo leaves the yellow as it was; the
// palette mixes thick paint in slots of its own, where white lightens; the knife spreads what it has and moves what lies there; the light on all of it turns with the sliders of the sketch.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** All the paint, as a number. */
const paint = () => {
  let n = 0;
  for (const { now } of window.pad.painter.runs.laid) {
    for (const { g } of now.canvases.values()) g.getImageData(0, 0, 512, 512).data.forEach((v, i) => (n += v * (1 + (i % 251))));
  }
  return n;
};
/** Which share of the px about a place is green. */
const about = ([x, y, far]) => {
  const { canvas } = window.pad.painter, k = canvas.width / canvas.clientWidth;
  const px = canvas.getContext('2d').getImageData((x - far) * k, (y - far) * k, 2 * far * k, 2 * far * k).data;
  let [green, all] = [0, 0];
  for (let i = 0; i < px.length; i += 4) {
    const [r, g, b] = px.subarray(i, i + 3);
    all++, (green += g > r + 20 && g > b + 10);
  }
  return green / all;
};
/** The paint once it stands still: a stroke is kept a moment after the hand has lifted, its points rounded. */
const settled = async (tab) => {
  for (let was = NaN; ; ) {
    const now = await on(tab, paint);
    if (now === was) return now;
    was = now;
    await new Promise((r) => setTimeout(r, 200));
  }
};
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-oil-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1280, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  const seen = {};
  for (const [tool, y] of [['oil', 240], ['acrylic', 560]]) {
    await on(tab, send, { do: 'pick', tool });
    await on(tab, send, { do: 'style', colour: '#f6d628' });
    await tab.drag([300, y], [450, y + 4], [620, y]);
    await on(tab, send, { do: 'style', colour: '#2878c8' });
    await drawn(tab);
    const bare = await settled(tab);
    await tab.drag([460, y - 90], [462, y], [460, y + 90]);
    await drawn(tab);
    seen[tool] = await on(tab, about, [460, y + 2, 8]);
    await shot(tab, tool);
    await on(tab, send, { do: 'undo' });
    await until(tab, paint, (n) => n === bare, `oil: an undo leaves the ${tool} under it as it was, ${bare}`);
    await on(tab, send, { do: 'redo' });
    await drawn(tab);
  }
  const pen = () => window.pad.chrome.state.style.pen.colour;
  const press = (name) => document.querySelector(`#palette [aria-label="${name}"]`).click();
  const place = (n) => {
    const r = document.querySelectorAll('#palette .slot')[n].getBoundingClientRect();
    return [r.left + r.width / 2, r.top + r.height / 2];
  };
  const bare = (n) => document.querySelectorAll('#palette .slot')[n].getContext('2d').getImageData(0, 0, 64, 64).data.every((v) => v === 0);
  const stirs = async (name, was) => {
    await on(tab, press, name);
    const [x, y] = await on(tab, place, 0);
    await tab.drag([x - 8, y], [x + 8, y + 4], [x, y - 8], [x - 8, y + 2], [x + 6, y]);
    return until(tab, pen, (c) => c && !was.includes(c), `oil: the brush lifts with what it stirred with ${name}`);
  };
  const light = (c) => [1, 3, 5].reduce((sum, i) => sum + parseInt(c.slice(i, i + 2), 16), 0);
  await on(tab, send, { do: 'pick', tool: 'oil' });
  const blue = await stirs('Ultramarine', []); // one paint alone stays what it is
  const pale = await stirs('White', ['#ffffff', blue]);
  check(light(pale) > light(blue) + 60, `oil: white lightens in a slot: ${blue} and then ${pale}`);
  await on(tab, send, { do: 'pick', tool: 'watercolour' });
  await until(tab, bare, (v) => v, 'oil: watercolour has slots of its own', 0);
  await on(tab, send, { do: 'pick', tool: 'knife' });
  await until(tab, bare, (v) => !v, 'oil: what was mixed for oil is there for the knife', 0);
  await on(tab, send, { do: 'style', colour: '#ffffff' });
  await settled(tab);
  const green = await on(tab, about, [460, 242, 8]);
  await tab.drag([400, 242], [460, 242], [520, 242]);
  await drawn(tab);
  await settled(tab);
  await shot(tab, 'knife');
  const spread = await on(tab, about, [460, 242, 8]);
  check(spread < green - 0.3, `oil: the knife lays white over it: ${green.toFixed(2)}, ${spread.toFixed(2)}`);
  check(seen.oil > 0.5 && seen.acrylic < 0.1, `oil: blue through yellow is green, and acrylic covers: ${seen.oil.toFixed(2)}, ${seen.acrylic.toFixed(2)}`);

  // The light: what faces up is light while it comes from above, and dark when it comes from below.
  const faces = ([x, y]) => {
    const c = document.querySelector('canvas'), k = c.width / c.clientWidth;
    const row = (y) => {
      const { data } = c.getContext('2d').getImageData(Math.round(k * (x - 15)), Math.round(k * y), Math.round(k * 30), 1);
      let sum = 0;
      for (let i = 0; i < data.length; i += 4) sum += data[i];
      return sum / (data.length / 4);
    };
    let sum = 0;
    for (let d = -7; d < 7; d++) sum += Math.abs(row(y + d + 1) - row(y + d));
    return sum;
  };
  const sun = (sun) => window.pad.send({ do: 'sheet_state', sheet: window.pad.chrome.state.sheet, sun });
  const usual = await settled(tab);
  await on(tab, sun, [270, 45]);
  await until(tab, paint, (n) => n !== usual, 'oil: the light turns');
  const below = await settled(tab);
  await shot(tab, 'below');
  await on(tab, sun, [135, 15]);
  await until(tab, paint, (n) => n !== below, 'oil: and sinks');
  const low = await on(tab, faces, [360, 242]);
  await shot(tab, 'low');
  await on(tab, sun, [135, 75]);
  await until(tab, paint, (n) => n !== below && n !== usual, 'oil: and rises');
  await settled(tab);
  const high = await on(tab, faces, [360, 242]);
  check(low > 1.5 * high, `oil: furrows show more under a low sun: ${low.toFixed(0)}, ${high.toFixed(0)}`);
  for (let n = 0; n < 3; n++) await on(tab, send, { do: 'undo' });
  await until(tab, paint, (n) => n === usual, 'oil: an undo brings the light back');
} finally {
  await close();
}
