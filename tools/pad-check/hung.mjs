// Files and links hang on a sketch (2.7, V284): in its settings they are listed, given back byte for byte, taken off and brought back by
// an undo, and a saved project carries them to a browser that never had them.
import { check } from './common.mjs';
import { list, on, ready, served, until } from './page.mjs';

const { browser, url, close } = await served();
const rows = () => [...document.querySelectorAll('#sheet-settings .hung > :first-child')].map((el) => `${el.tagName} ${el.textContent}`).join();
const opens = async (tab) => {
  await list(tab, 'sketches');
  await until(tab, () => {
    const el = document.querySelector('#layers .sheet.on .edit');
    el?.click();
    return Boolean(el);
  }, Boolean, 'hung: the sketch in hand has its settings');
};
/** What a file row hands back: the bytes and the name that a download would have. */
const given = async (name) => {
  const { file } = window.pad.chrome;
  const hand = file.hand;
  const got = new Promise((ok) => (file.hand = async (blob, as) => ok([as, blob.type, await blob.text()])));
  [...document.querySelectorAll('#sheet-settings .hung > button')].find((b) => b.textContent === name).click();
  const all = await got;
  file.hand = hand;
  return all.join('|');
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, (cmd) => window.pad.send(cmd), { do: 'mode', mode: 'sketch' });
  await tab.drag([500, 300], [600, 340], [700, 300]);
  await opens(tab);
  await until(tab, () => document.querySelector('#sheet-settings').textContent.includes('No files or links yet'), Boolean, 'hung: a sketch has none at first');
  await on(tab, async () => {
    const { hung, id } = window.pad.chrome.lists.of.sketches.settings;
    await hung.file(id, new File(['<b>not a page</b>'], 'brief & notes.html', { type: 'text/html' }));
    await hung.file(id, { name: 'film.mov', size: 26e6 });
  });
  await on(tab, () => {
    const input = document.querySelector('#sheet-settings input[placeholder="https://…"]');
    input.focus();
    input.value = 'example.org/a?b=1';
    input.blur();
  });
  await until(tab, rows, (s) => s === 'BUTTON brief & notes.html,A example.org/a?b=1', 'hung: a file and a link are listed, one that is too large is not');
  const link = await on(tab, () => ((a) => [a.href, a.target, a.rel].join())(document.querySelector('#sheet-settings .hung a')));
  check(link === 'https://example.org/a?b=1,_blank,noopener noreferrer', `hung: the link leads out of the page: ${link}`);
  const back = await on(tab, given, 'brief & notes.html');
  check(back === 'brief & notes.html|application/octet-stream|<b>not a page</b>', `hung: the file comes back as it was, and as nothing to run: ${back}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-hung.png`, Buffer.from(await tab.shot(), 'base64'));

  const refused = await on(tab, () => {
    const { send, pad } = window.pad;
    send({ do: 'hang', sheet: pad.chrome().sheet, thing: { name: 'x', link: 'javascript:alert(1)' } });
    return pad.chrome().sheets.find((s) => s.id === pad.chrome().sheet).hung.length;
  });
  check(refused === 2, `hung: a link that would run is refused: ${refused}`);

  await on(tab, () => document.querySelector('#sheet-settings .hung .ib').click());
  await until(tab, rows, (s) => s === 'A example.org/a?b=1', 'hung: the first is taken off');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await until(tab, rows, (s) => s.startsWith('BUTTON brief'), 'hung: an undo hangs it there again');

  // The saved file, read where the bytes are not: the store is emptied between.
  const read = await on(tab, async () => {
    const { chrome, pad, painter } = window.pad;
    const { mies } = chrome.file;
    const { blob, missing } = await mies.write(pad.book());
    const hash = pad.chrome().sheets.flatMap((s) => s.hung ?? []).find((t) => t.file).file;
    await painter.pictures.store(new Blob(['other'])); // the store is open
    await new Promise((ok, no) => {
      const r = indexedDB.open('ludwig.pictures');
      r.onsuccess = () => {
        const t = r.result.transaction('pictures', 'readwrite');
        t.objectStore('pictures').delete(hash);
        t.oncomplete = () => (r.result.close(), ok());
        t.onerror = no;
      };
    });
    const gone = await painter.pictures.blob(hash);
    await mies.read(new Uint8Array(await blob.arrayBuffer()));
    return [missing, gone === undefined, await (await painter.pictures.blob(hash))?.text()].join('|');
  });
  check(read === '0|true|<b>not a page</b>', `hung: the saved project has the file inside: ${read}`);
} finally {
  await close();
}
