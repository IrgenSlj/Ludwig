// The file window (design system, `FileWindow`): what it says of the open drawing, projects saved in the browser as pictures and
// opened again, a new drawing, the last way out again, and the device's own window for sharing.

import { check } from './common.mjs';
import { handed, on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const says = () => document.querySelector('#file.on .sub')?.textContent;
const stands = () => document.querySelector('#file.on') !== null;
const press = (text) => [...document.querySelectorAll('#file button')].find((b) => b.textContent === text).click();
const waits = () => [...document.querySelectorAll('#file button:disabled')].map((b) => b.textContent).join(', ');
const pictures = () => [...document.querySelectorAll('#file [aria-label=Latest] .pictured')].map((b) => `${b.querySelector('.of').textContent}${b.querySelector('img')?.naturalWidth ? '*' : ''}`).join(', ');
const items = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).length;
const line = (y) => {
  const { pad } = window.pad;
  pad.commit(pad.call({ id: 'line', args: { refs: [[0, y], [5000, y]] } }));
  window.pad.send({ do: 'home' });
};
const key = (k, more) => window.dispatchEvent(new KeyboardEvent('keydown', { key: k, metaKey: true, bubbles: true, cancelable: true, ...more }));
const named = (name) => {
  const input = document.querySelector('#file .field input');
  input.focus();
  input.value = name;
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
};
const TIME = String.raw`\d\d:\d\d`;

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await until(tab, says, (s) => s === 'New drawing', 'file: it stands open where nothing is drawn');
  check((await on(tab, waits)) === 'Export, Export as, Share', `file: nothing to export: ${await on(tab, waits)}`);
  check((await on(tab, () => document.getElementById('file').textContent)).includes('No projects yet.'), 'file: no projects yet');
  await ready(tab);
  check(!(await on(tab, stands)), 'file: it closes');

  // Saved the first time it asks for a name; afterwards it says when.
  await on(tab, () => window.pad.send({ do: 'new_figure', name: 'Ground' }));
  await on(tab, line, 0);
  await until(tab, () => window.pad.chrome.state !== null, (x) => x, 'file: the keys are there');
  await on(tab, key, 's');
  await until(tab, says, (s) => s === 'Not saved yet', 'file: Save opens it for a name');
  await on(tab, named, 'Kiosk');
  await until(tab, says, (s) => new RegExp(`^Kiosk · saved ${TIME}$`).test(s), 'file: saved, and when');
  await until(tab, pictures, (p) => p === 'Kiosk*', 'file: with its picture');
  await on(tab, () => window.pad.send({ do: 'new_figure', name: 'First' }));
  await until(tab, says, (s) => new RegExp(`^Kiosk · not saved since ${TIME}$`).test(s), 'file: a change shows');
  await on(tab, press, 'Save');
  await until(tab, says, (s) => s.startsWith('Kiosk · saved'), 'file: Save again asks nothing');

  // A new one; and the first again, which asks for this one's name.
  await on(tab, press, 'New');
  await until(tab, items, (n) => n === 0, 'file: a new drawing is empty');
  await on(tab, () => window.pad.send({ do: 'new_figure', name: 'Other' }));
  await on(tab, () => window.pad.chrome.file.toggle());
  await until(tab, pictures, (p) => p === 'Kiosk*', 'file: the project is still there');
  await on(tab, () => document.querySelector('#file [aria-label=Latest] .pictured').click());
  await until(tab, () => document.querySelector('#file .field input') !== null, (x) => x, 'file: what is open asks for its name first');
  await on(tab, named, 'Other');
  await until(tab, items, (n) => n === 1, 'file: the project is open again');
  await on(tab, () => window.pad.chrome.file.toggle());
  await until(tab, says, (s) => s?.startsWith('Kiosk · saved'), 'file: and is saved as it is');
  await until(tab, pictures, (p) => p === 'Other*, Kiosk*', 'file: the other one is the newest');
  await wait(600);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, () => window.pad.chrome.file.toggle());
  await until(tab, says, (s) => s?.startsWith('Kiosk · saved'), 'file: a reload knows which project it is');

  // Export repeats the last way out, and Share hands the file to the device.
  await on(tab, () => window.pad.chrome.file.close());
  check((await handed(tab, 'Image')).startsWith('Kiosk.png '), 'file: an image has the name of the project');
  const again = await on(tab, async () => {
    window.saved = new Promise((ok) => (HTMLAnchorElement.prototype.click = function () { ok(this.download); }));
    window.pad.chrome.file.toggle();
    [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Export').click();
    return window.saved;
  });
  check(again === 'Kiosk.png', `file: Export is the last one again: ${again}`);
  const shared = await on(tab, () => new Promise((ok) => {
    navigator.canShare = () => true;
    navigator.share = async ({ files, title }) => ok(`${title}: ${files[0].name}`);
    [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Share').click();
  }));
  check(shared === 'Kiosk: Kiosk.mies', `file: Share gives the file: ${shared}`);

  // As a file, where the person chooses; and there again without a question.
  const written = await on(tab, async () => {
    const { file } = window.pad.chrome;
    const did = [];
    window.showSaveFilePicker = async ({ suggestedName }) => (did.push(suggestedName), {
      createWritable: async () => ({ write: async (blob) => did.push(blob.size > 0), close: async () => {} }),
    });
    const press = (text) => [...document.querySelectorAll('#file button')].find((b) => b.textContent === text).click();
    const waits = () => new Promise((r) => setTimeout(r, 300));
    press('Save as');
    press('As a file');
    document.querySelector('#file .yes').click();
    await waits();
    await file.save();
    return did.join();
  });
  check(written === 'Kiosk.mies,true,true', `file: a file in a chosen place: ${written}`);

  // Its place, and on a phone.
  const place = () => {
    const { left, top, width } = document.getElementById('file').getBoundingClientRect();
    return [left, top, width].map(Math.round).join();
  };
  await until(tab, place, (p) => p === '80,68,483', 'file: where it hangs');
  await tab.size(390, 844);
  await until(tab, place, (p) => p === '10,68,317', 'file: on a phone');
  await on(tab, () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })));
  await until(tab, stands, (x) => !x, 'file: Escape closes it');
} finally {
  await close();
}
