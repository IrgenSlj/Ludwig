// A view that shows what runs elsewhere (OC16a, V208): Live in the view key's list, the browser's own choice of a tab or
// a window, the picture in one part while the others are drawn in, another choice, the end of it, and a reload.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const parts = () => {
  const { windows } = window.pad;
  return windows.parts.map((p) => `${windows.name(p)}${p === windows.worked ? '*' : ''} ${p.box?.join()}`).join(' | ');
};
/** Presses the key of that text among those in sight, as a person does. */
const press = async (tab, selector, text) => {
  const at = await until(tab, `(${(selector, text) => {
    const all = [...document.querySelectorAll(selector)].filter((e) => e.checkVisibility());
    const r = all.find((e) => !text || e.textContent === text)?.getBoundingClientRect();
    return r ? [r.x + r.width / 2, r.y + r.height / 2] : all.map((e) => e.textContent);
  }}).bind(null, ${JSON.stringify(selector)}, ${JSON.stringify(text)})`, (at) => typeof at[0] === 'number', `live: ${selector} ${text ?? ''} is in sight`);
  if (typeof at[0] !== 'number') throw new Error('the check cannot go on');
  await tab.click(...at);
};
/** Stands in for the browser's own window of choice: a canvas of one colour, streamed. */
const screens = () => {
  const colours = ['rgb(200, 30, 30)', 'rgb(30, 160, 60)'];
  window.shares = [];
  navigator.mediaDevices.getDisplayMedia = async (asked) => {
    if (window.refuses) throw new DOMException('no', 'NotAllowedError');
    const canvas = Object.assign(document.createElement('canvas'), { width: 320, height: 180 });
    const g = canvas.getContext('2d');
    g.fillStyle = colours[window.shares.length % 2];
    const paint = () => g.fillRect(0, 0, 320, 180);
    paint();
    const timer = setInterval(paint, 30);
    const stream = canvas.captureStream();
    window.shares.push({ asked: { video: Boolean(asked.video), audio: Boolean(asked.audio) }, track: stream.getVideoTracks()[0], timer });
    return stream;
  };
};
/** The live view: its box, whether a picture is in it, the colour of its middle, and what it says without one. */
const live = () => {
  const el = document.querySelector('.live');
  if (!el?.checkVisibility()) return null;
  const video = el.querySelector('video');
  const r = el.getBoundingClientRect();
  const shows = video.checkVisibility() && video.videoWidth > 0;
  let colour = null;
  if (shows) {
    const g = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d');
    g.drawImage(video, video.videoWidth / 2, video.videoHeight / 2, 1, 1, 0, 0, 1, 1);
    const [red, green] = g.getImageData(0, 0, 1, 1).data;
    colour = red > green ? 'red' : 'green';
  }
  return { box: [r.x, r.y, r.width, r.height].join(), colour, says: shows ? '' : el.innerText };
};
const ended = () => window.shares.map(({ track }) => track.readyState).join();
const items = () => JSON.parse(window.pad.pad.book()).sheets.reduce((n, s) => n + s.items.length, 0);

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, screens);
  await on(tab, send, { do: 'new_figure', name: 'Frame' });
  await until(tab, parts, (p) => p === 'Frame* 0,0,1200,800', 'live: one drawing at first');

  const choose = async () => {
    await press(tab, '#views button', 'Live');
    await press(tab, '#views button', 'A tab or window of this computer');
  };
  // From one view it opens beside the drawing, and the browser is asked at once, without the sound: that stays where it runs.
  await press(tab, '.view-key');
  await choose();
  await until(tab, parts, (p) => p === 'Frame* 0,0,600,800 | Live 600,0,600,800', 'live: it opens beside the drawing');
  await until(tab, live, (l) => l?.colour === 'red' && l.box === '600,0,600,800', 'live: its picture runs in its own part');
  check(JSON.stringify(await on(tab, () => window.shares[0].asked)) === '{"video":true,"audio":false}', 'live: the picture alone is asked for');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-live.png`, Buffer.from(await tab.shot(), 'base64'));

  // The drawing beside it is drawn in as ever, and nothing of the picture goes into the book.
  const before = await on(tab, items);
  await tab.click(200, 300);
  await tab.click(400, 500);
  await on(tab, send, { do: 'finish' });
  await until(tab, items, (n) => n === before + 1, 'live: a line is drawn beside it, and is all that the book gets');
  await until(tab, live, (l) => l?.colour === 'red', 'live: and the picture runs on');

  // Another set-up keeps it, and it is in one part only.
  await press(tab, '.view-key', 'Live');
  await press(tab, '[data-shape=four]');
  await until(tab, parts, (p) => /^Frame\* 0,0,600,400 \| Perspective 600,0,600,400 \| Live 0,400,600,400 \| /.test(p), 'live: four views, one of them live');
  await until(tab, live, (l) => l?.colour === 'red' && l.box === '0,400,600,400', 'live: it runs on in its new place');
  // Closed and opened again at once, as a busy page has it: the menu is of the view that was pressed.
  const again = () => {
    const press = (el) => (['pointerdown', 'pointerup'].forEach((t) => el.dispatchEvent(new PointerEvent(t, { bubbles: true }))), el.click());
    press(document.querySelector('#views .ib'));
    press([...document.querySelectorAll('.view-key')].find((key) => key.textContent === 'Perspective'));
    return document.querySelector('#views .sub').textContent;
  };
  check((await on(tab, again)) === 'Perspective', 'live: the menu opened at once is not the one that was closed');
  await choose();
  await until(tab, parts, (p) => /^Frame\* 0,0,600,400 \| Live 600,0,600,400 \| Perspective 0,400,600,400 \| /.test(p), 'live: in another part it changes places with what was there');
  await until(tab, live, (l) => l?.colour === 'green', 'live: another choice takes the place of the first');
  check((await on(tab, ended)) === 'ended,live', 'live: and the first one is let go');

  // The end of it, by the key and from the browser; a choice that is taken back changes nothing else.
  await press(tab, '.live button', 'Stop');
  await until(tab, live, (l) => l && !l.colour && /tab or window/i.test(l.says), 'live: Stop leaves the view, with the key that starts it');
  check((await on(tab, ended)) === 'ended,ended', 'live: and nothing is taken any more');
  await on(tab, () => (window.refuses = true));
  await press(tab, '.live button', 'Tab or window');
  await until(tab, live, (l) => /nothing was chosen/i.test(l?.says), 'live: a choice taken back is told in the view');
  await on(tab, () => (window.refuses = false));
  await press(tab, '.live button', 'Tab or window');
  await until(tab, live, (l) => l?.colour === 'red', 'live: and it starts again');
  await on(tab, () => (window.shares[2].track.stop(), window.shares[2].track.dispatchEvent(new Event('ended'))));
  await until(tab, live, (l) => l && !l.colour, 'live: it ends with what it showed');

  // Another view in its place lets it go; the whole window is never the live view alone.
  await press(tab, '.live button', 'Tab or window');
  await until(tab, live, (l) => l?.colour === 'green', 'live: once more');
  await press(tab, '.view-key', 'Live');
  await press(tab, '#views button', '3D');
  await until(tab, live, (l) => l === null, 'live: another view takes its place');
  check((await on(tab, ended)).endsWith('ended'), 'live: which ends it');
  await until(tab, () => Boolean(document.querySelector('#views [aria-label=From]')), Boolean, 'live: the menu, open still, has the places to look from');
  await choose();
  await until(tab, live, (l) => l?.colour === 'red', 'live: and back');

  // The drawing alone for a moment: two taps on its key and two more, and it runs on without being chosen again.
  const all = await on(tab, parts);
  const twice = async (text) => {
    const [x, y] = await on(tab, (text) => {
      const r = [...document.querySelectorAll('.view-key')].find((k) => k.checkVisibility() && k.textContent === text).getBoundingClientRect();
      return [r.x + r.width / 2, r.y + r.height / 2];
    }, text);
    await tab.twice(x, y);
  };
  await twice('Frame');
  await until(tab, parts, (p) => p === 'Frame* 0,0,1200,800', 'live: two taps give the drawing the whole window');
  check((await on(tab, live)) === null, 'live: and the live view is out of sight');
  await twice('Frame');
  await until(tab, parts, (p) => p === all, 'live: two more bring the set-up back');
  await until(tab, live, (l) => l?.colour === 'red', 'live: and its picture, which ran on');
  check((await on(tab, () => window.shares.length)) === 5, 'live: without another choice');

  // A program's views come beside it, and it is no view that a program can have alone.
  const views = (asked) => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'views', ...asked })));
  await on(tab, send, { do: 'ai', follow: true });
  const sheet = await on(tab, () => window.pad.windows.worked.sheet);
  const got = await on(tab, views, { show: [sheet, 'Top'] });
  check(got.show?.join() === [sheet, 'Top', 'Live'].join(), `live: it stays beside what a program shows: ${JSON.stringify(got)}`);
  await until(tab, live, (l) => l?.colour === 'red', 'live: and runs on there');
  check((await on(tab, views, { show: ['Live'] })).refused?.code === 'no_view', 'live: a program cannot have it alone');

  // After a reload its part is there, and waits for a press: a page can't begin by itself.
  const kept = await on(tab, parts);
  await tab.open(url());
  await ready(tab);
  await until(tab, parts, (p) => p === kept, 'live: its part is kept');
  await until(tab, live, (l) => l && !l.colour && /tab or window/i.test(l.says), 'live: and says how to begin');
} finally {
  await close();
}
