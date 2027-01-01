// What the page saves in the browser, and when: the real Wasm book reader against a stand-in for the browser's database.
// The database itself is checked in a browser (`store.mjs`).

import { BookAutosave, late, saveIn } from '../../apps/pad/autosave.js';
import { FX } from '../../apps/pad/wasm.js';
import { check } from './common.mjs';
import { analysis, drafting } from './drafting-pad.mjs';

// A change is saved once the hand rests, but a long run of changes puts that off for 3 s at most, as when an agent draws on and on.
// In a window that is not in sight the browser slows every timer down, so there is none.
{
  let [now, since, due, saves] = [0, null, Infinity, 0];
  for (; now < 60_000; now += 100) {
    if (now >= due) (saves += 1, since = null, due = Infinity);
    since ??= now;
    due = now + saveIn(now - since, false);
  }
  check(saves >= 15, `an unbroken minute of changes is saved all along: ${saves} times`);
  check(saveIn(0, false) === 400 && saveIn(0, true) === 0, 'a rest of 400 ms, and out of sight none');
  check(late(3100) && !late(2900), 'a timer that did not run is seen to be late');
}

const savePad = await drafting(8, analysis);
const originalBook = savePad.book();
let slot = null; // the newest version kept: { n, book }
let former = originalBook; // the copy an earlier build kept beside the settings
let left = null; // what a page wrote on leaving
let writes = 0;
let full = false;
let gone = false; // the page goes while its save is written: it lands, and nobody hears of it
let inaccessible = false;
const reports = [];
const autosave = () => new BookAutosave({
  store: {
    newest: async () => {
      if (inaccessible) throw new DOMException('Denied', 'SecurityError');
      return slot;
    },
    add: async (n, book) => {
      if (full) throw new DOMException('Full', 'QuotaExceededError');
      if (slot && slot.n >= n) throw new DOMException('Taken', 'ConstraintError');
      slot = { n, book };
      writes++;
      if (gone) await new Promise(() => {});
    },
  },
  former: { read: () => former, clear: () => (former = null) },
  last: {
    read: () => left,
    write: (text) => {
      if (full) throw new DOMException('Full', 'QuotaExceededError');
      left = text;
    },
    clear: () => (left = null),
  },
  snapshot: () => savePad.book(),
  report: (message, recovery) => reports.push({ message, recovery }),
});
const load = (book) => {
  try {
    check(savePad.command({ do: 'load', book }) & FX.BOOK, 'load signals a book change');
    return true;
  } catch {
    return false;
  }
};
const save = autosave();
check(await save.restore(load), 'the copy of an earlier build opens');
const canvasOnly = savePad.command({ do: 'resize', width: 800, height: 600 });
const emptyUndo = savePad.command({ do: 'undo' });
check(!(canvasOnly & FX.BOOK) && !(emptyUndo & FX.BOOK), 'resize and empty undo are not book changes');
await save.flush();
check(writes === 0, 'restoring and presenting a book does not rewrite it');

const sheetEdit = savePad.command({ do: 'new_sheet', kind: 'paper', name: 'Autosave fixture' });
check(sheetEdit & FX.BOOK, 'editing a sheet signals a book change');
save.change();
full = true;
await save.flush();
await save.flush();
check(slot === null && former === originalBook && reports.length === 1 && /full/.test(reports[0].message),
  'quota failure retains the old copy, and repeated attempts report once');
full = false;
await save.flush();
check(slot.book === savePad.book() && writes === 1 && reports.at(-1).message === '', 'pending book retries after quota clears');
check(former === originalBook, 'the earlier copy stays until the new one has read back');
const undo = savePad.command({ do: 'undo' });
save.change();
const writing = save.flush();
const redo = savePad.command({ do: 'redo' });
save.change();
await Promise.all([writing, save.flush()]);
check(undo & FX.BOOK && redo & FX.BOOK, 'undo and redo of an edit are book changes');
check(slot.book === savePad.book() && slot.n === 3, 'a change made during a write goes into the next one');

const staleTab = autosave();
await staleTab.restore(load);
check(former === null, 'the earlier copy goes once the new one has read back');
slot = { n: slot.n + 1, book: originalBook };
staleTab.change();
await staleTab.flush();
check(slot.book === originalBook && /changed/.test(reports.at(-1).message),
  'a stale tab leaves the newer browser copy in place');

// A page that is left before its save lands: the next one takes up what it kept.
former = null;
slot = { n: 20, book: originalBook };
const leaving = autosave();
await leaving.restore(load);
leaving.flush();
check(leaving.leave() && left === null, 'a saved book is left without a copy');
savePad.command({ do: 'new_sheet', kind: 'paper', name: 'Drawn last' });
leaving.change();
const lastBook = savePad.book();
full = true;
check(!leaving.leave(), 'a book that fits nowhere makes the browser ask');
full = false;
check(leaving.leave() && left === `21 ${lastBook}`, 'an unsaved book is kept on leaving');
const next = autosave();
check(await next.restore(load) && savePad.book() === lastBook, 'the next page opens what was left');
await next.flush();
check(slot.n === 21 && slot.book === lastBook && left === null, 'and saves it as the next version');

// A page that is left while an older save is still being written: that one lands, and what came after it is newer.
const hurried = autosave();
await hurried.restore(load);
savePad.command({ do: 'new_sheet', kind: 'paper', name: 'Being written' });
hurried.change();
gone = true;
hurried.flush();
gone = false;
check(hurried.leave() && left === `22 ${savePad.book()}`, 'a book being written is kept under the number it is written as');
savePad.command({ do: 'new_sheet', kind: 'paper', name: 'Drawn while writing' });
hurried.change();
const newest = savePad.book();
hurried.flush();
check(hurried.leave() && slot.n === 22 && slot.book !== newest, 'the page is left with the older save landed');
savePad.command({ do: 'load', book: originalBook });
const after = autosave();
check(await after.restore(load) && savePad.book() === newest, 'the next page opens what was drawn last, not the save before it');
await after.flush();
check(slot.n === 23 && slot.book === newest && left === null, 'and saves it');
slot = { n: 21, book: lastBook };
savePad.command({ do: 'load', book: lastBook });

for (const stale of [`21 ${originalBook}`, '99 {"format":"ludwig.sketch/99"}']) {
  left = stale;
  await autosave().restore(load);
  check(savePad.book() === lastBook && left === null, 'a copy older than the database, or unreadable, is dropped');
}

for (const unreadable of ['', '{"format":"ludwig.sketch/99"}']) {
  former = 'kept';
  slot = { n: 7, book: unreadable };
  const recovering = autosave();
  check(!(await recovering.restore(load)) && !recovering.change(), 'unreadable browser copy pauses autosave');
  await recovering.flush();
  check(slot.book === unreadable && reports.at(-1).recovery === unreadable, 'the recovery download retains the raw bytes');
  check(former === 'kept', 'an unreadable copy never costs the earlier one');
}
inaccessible = true;
const blocked = autosave();
await blocked.restore(load);
check(!blocked.change() && /unavailable/.test(reports.at(-1).message), 'blocked storage leaves the file workflow available');
