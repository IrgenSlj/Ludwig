// The file window (design system, `FileWindow`): what it says of the open drawing, projects saved in the browser as pictures and
// opened again, renamed and removed, a new drawing, the last way out again, and the device's own window for sharing.

import { check } from './common.mjs';
import { handed, on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const says = () => document.querySelector('#file.on .sub')?.textContent;
const stands = () => document.querySelector('#file.on') !== null;
const press = (text) => [...document.querySelectorAll('#file button')].find((b) => b.textContent === text).click();
const waits = () => [...document.querySelectorAll('#file button:disabled')].map((b) => b.textContent).join(', ');
const pictures = () => [...document.querySelectorAll('#file [aria-label=Latest] .project')].map((b) => `${b.querySelector('.named').textContent}${b.querySelector('img')?.naturalWidth ? '*' : ''}`).join(', ');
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
  await tab.open(url());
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

  // Opened by the mouse and closed by Escape, it leaves no ring on the mark; opened by the keys it does.
  const ring = () => [document.querySelector('#file.on') !== null, document.activeElement.matches(':focus-visible')].join();
  const mark = await on(tab, () => {
    window.pad.chrome.file.close();
    const r = window.pad.chrome.file.key().getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  });
  await tab.click(...mark);
  await until(tab, stands, Boolean, 'file: a press on the mark opens the window');
  await tab.key('Escape');
  await until(tab, ring, (s) => s === 'false,false', 'file: Escape closes it and leaves no ring on the mark');
  await on(tab, () => window.pad.chrome.file.key().focus());
  await tab.key('Enter');
  await until(tab, stands, Boolean, 'file: Enter on the mark opens it too');
  await tab.key('Escape');
  await until(tab, ring, (s) => s === 'false,true', 'file: and there Escape goes back to the mark, with its ring');
  await on(tab, () => (document.activeElement.blur(), window.pad.chrome.file.toggle()));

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
  await tab.open(url());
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

  // A copy to hand on has nothing in it that was deleted; what is open keeps it, and its name and place.
  const copied = await on(tab, async () => {
    const { pad, chrome: { file } } = window.pad;
    const gone = (book) => JSON.parse(book).sheets.flatMap((s) => s.items).filter((i) => i.meta.deleted).length;
    const press = (text) => [...document.querySelectorAll('#file button')].find((b) => b.textContent === text).click();
    const drawn = JSON.parse(pad.book()).sheets.find((s) => s.items.some((i) => !i.meta.deleted));
    window.pad.send({ do: 'select', sheet: drawn.head.meta.id });
    pad.commit(pad.call({ id: 'delete', args: { items: [drawn.items.find((i) => !i.meta.deleted).meta.id] } }));
    const [was, { name }] = [gone(pad.book()), file.project];
    const saved = new Promise((ok) => (HTMLAnchorElement.prototype.click = function () { ok([this.download, this.href]); }));
    press('Save as');
    press('Clean copy');
    document.querySelector('#file .yes').click();
    const [called, href] = await saved;
    const { book } = await file.mies.read(new Uint8Array(await (await fetch(href)).arrayBuffer()));
    return [called, was > 0, gone(book), gone(pad.book()) === was, file.project.name === name].join();
  });
  check(copied === 'Kiosk.mies,true,0,true,true', `file: a clean copy: ${copied}`);

  // A packed file is smaller, opens as any other, and is packed again when it is saved, until it is saved as a plain one.
  const packs = await on(tab, async () => {
    const { file } = window.pad.chrome;
    let blob;
    window.showSaveFilePicker = async () => ({ createWritable: async () => ({ write: async (b) => void (blob = b), close: async () => {} }) });
    const keys = () => [...document.querySelectorAll('#file button')];
    const saves = async (place) => {
      file.saveAs();
      const was = keys().find((b) => b.ariaPressed === 'true' && ['In this browser', 'As a file', 'Packed'].includes(b.textContent)).textContent;
      if (place) keys().find((b) => b.textContent === place).click();
      document.querySelector('#file .yes').click();
      await new Promise((r) => setTimeout(r, 400));
      const bytes = new Uint8Array(await blob.arrayBuffer());
      return [was, bytes.length, await file.mies.read(bytes)];
    };
    const plain = await saves('As a file');
    const packed = await saves('Packed');
    const again = await saves(null);
    const back = await saves('As a file');
    return [
      packed[1] < 0.8 * plain[1], packed[2].packed, packed[2].book === plain[2].book, again[0], again[1] === packed[1], back[0], back[1] === plain[1], back[2].packed,
    ].join();
  });
  check(packs === 'true,true,true,Packed,true,Packed,true,false', `file: a packed file: ${packs}`);

  // A project gets another name in place, the open one too: Enter keeps it, Escape and an empty name leave the old one.
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.chrome.file.toggle());
  await until(tab, pictures, (p) => p === 'Other*, Kiosk*', 'file: both are there before one is renamed');
  const rename = (from, to, by) => {
    [...document.querySelectorAll('#file .project .named')].find((b) => b.textContent === from).click();
    const input = document.activeElement;
    input.value = to;
    if (by) input.dispatchEvent(new KeyboardEvent('keydown', { key: by, bubbles: true, cancelable: true }));
    else input.blur();
    return [document.querySelector('#file.on') !== null, document.activeElement.textContent].join();
  };
  check((await on(tab, rename, 'Other', 'Barn', 'Enter')) === 'true,Barn', 'file: Enter keeps the name, and the keyboard stays on it');
  check((await on(tab, rename, 'Kiosk', 'Hut', 'Escape')) === 'true,Kiosk', 'file: Escape leaves the old name and the window open');
  await on(tab, rename, 'Kiosk', ' ', 'Enter');
  check((await on(tab, pictures)) === 'Barn*, Kiosk*', `file: no project is without a name: ${await on(tab, pictures)}`);
  // The browser writes the name down a moment later; a page that goes before that takes it along.
  const kept = async () => (await window.pad.chrome.file.projects.list()).map((p) => p.name).join();
  await until(tab, kept, (names) => names === 'Barn,Kiosk', 'file: the new name is written down');
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.chrome.file.toggle());
  await until(tab, pictures, (p) => p === 'Barn*, Kiosk*', 'file: the name is there after a reload, and the order stays');
  await on(tab, () => document.querySelector('#file .project .pictured').click());
  await until(tab, () => window.pad.chrome.file.project?.name, (n) => n === 'Barn', 'file: the renamed one opens');
  await on(tab, () => window.pad.chrome.file.open || window.pad.chrome.file.toggle());
  await on(tab, rename, 'Barn', 'Stable');
  check((await on(tab, says)).startsWith('Stable · saved'), `file: the open one is called so at once: ${await on(tab, says)}`);

  // A list that was asked for before a new name does not bring the old one back.
  const raced = await on(tab, async () => {
    const { file } = window.pad.chrome;
    const listed = file.gather();
    file.renamed(file.latest[0], 'Mews');
    await listed;
    return file.latest[0].name;
  });
  check(raced === 'Mews', `file: the new name stays: ${raced}`);
  await on(tab, rename, 'Mews', 'Stable', 'Enter');

  // Removal says what is lost and waits for a yes; what is open stays on the screen, and is saved no more.
  const removes = (name) => document.querySelector(`#file [aria-label="Remove ${name}"]`).click();
  const alert = () => document.querySelector('#file [role=alert]')?.textContent;
  await on(tab, removes, 'Stable');
  check(/^Remove Stable\? .*Undo does not bring it back\. What is open stays/.test(await on(tab, alert)), `file: what would be lost: ${await on(tab, alert)}`);
  check((await on(tab, () => document.activeElement.textContent)) === 'Keep it', 'file: the keyboard is on the harmless key');
  await on(tab, press, 'Keep it');
  await until(tab, pictures, (p) => p === 'Stable*, Kiosk*', 'file: kept');
  const before = await on(tab, items);
  await on(tab, removes, 'Stable');
  await on(tab, press, 'Yes, remove');
  await until(tab, pictures, (p) => p === 'Kiosk*', 'file: removed');
  check((await on(tab, says)) === 'Not saved yet' && (await on(tab, items)) === before, 'file: what was open stays, without a project');
  await on(tab, removes, 'Kiosk');
  check(!(await on(tab, alert)).includes('What is open'), 'file: another one says nothing of what is open');
  await on(tab, press, 'Yes, remove');
  await until(tab, () => document.getElementById('file').textContent.includes('No projects yet.'), (x) => x, 'file: the last one too');
  await wait(600);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.chrome.file.toggle());
  await until(tab, () => document.getElementById('file').textContent.includes('No projects yet.'), (x) => x, 'file: they are gone after a reload');

  // Its place, and on a phone.
  const place = () => {
    const { left, top, width } = document.getElementById('file').getBoundingClientRect();
    return [left, top, width].map(Math.round).join();
  };
  await until(tab, place, (p) => p === '80,68,730', 'file: where it hangs, over the whole of the standard width (V622)');
  await tab.size(390, 844);
  await until(tab, place, (p) => p === '10,68,317', 'file: on a phone');
  await on(tab, () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })));
  await until(tab, stands, (x) => !x, 'file: Escape closes it');
} finally {
  await close();
}
