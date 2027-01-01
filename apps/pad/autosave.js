// Browser persistence for the book. Rust decides which input changed the saved document.
//
// A book is kept in the browser's database, each save as a new version with a number of its own. Adding a number that is
// taken fails, so two tabs can't both save over the same version: the browser decides it in one transaction.
//
// The database does not finish a large write for a page that is gone. What changed just before the page is left also
// goes into a slot that is written at once (`localStorage`), if the book fits there; if not, the browser asks first.


const DB = 'ludwig.books';
const TABLE = 'versions';

/** The versions of the book `name`, keyed `[name, n]`. */
export class BookStore {
  constructor(name) {
    this.name = name;
    this.opened = null;
  }

  db() {
    return (this.opened ??= new Promise((ok, no) => {
      const r = indexedDB.open(DB, 1);
      r.onupgradeneeded = () => r.result.createObjectStore(TABLE);
      r.onsuccess = () => ok(r.result);
      r.onerror = () => no(r.error);
    }));
  }

  /** The newest version, `{ n, book }`, or null when there is none. */
  async newest() {
    const db = await this.db();
    return new Promise((ok, no) => {
      const all = IDBKeyRange.bound([this.name, 0], [this.name, Infinity]);
      const r = db.transaction(TABLE).objectStore(TABLE).openCursor(all, 'prev');
      r.onsuccess = () => ok(r.result && { n: r.result.key[1], book: r.result.value });
      r.onerror = () => no(r.error);
    });
  }

  /** Adds version `n` and drops the ones before it, both or neither; fails with a ConstraintError when `n` is taken. */
  async add(n, book) {
    const db = await this.db();
    return new Promise((ok, no) => {
      const t = db.transaction(TABLE, 'readwrite');
      t.oncomplete = () => ok();
      t.onabort = () => no(t.error);
      const versions = t.objectStore(TABLE);
      versions.add(book, [this.name, n]);
      versions.delete(IDBKeyRange.bound([this.name, 0], [this.name, n], false, true));
      t.commit();
    });
  }
}

const [REST, LONGEST] = [400, 3000];

/** In how many ms what changed is saved: when the hand rests, but never later than 3 s after the first change that is not saved
 * (`behind` ms ago). A window out of sight (`hidden`) does not wait: its timers come late, or not at all while more changes come. */
export const saveIn = (behind, hidden) => (hidden ? 0 : Math.max(0, Math.min(REST, LONGEST - behind)));

/** Whether a save that a timer should have made is late: one of a window behind others may not run at all, and the page is not told. */
export const late = (behind) => behind > LONGEST;

export class BookAutosave {
  /**
   * `store` keeps the versions. `former` is the one slot an earlier build kept the book in: read when the store has
   * nothing, cleared once a book has read back from the store. `last` is the slot written on leaving: the number of the
   * version it would have been, a space, the book.
   */
  constructor({ store, former, last, snapshot, report }) {
    Object.assign(this, { store, former, last, snapshot, report });
    this.n = 0; // the version this tab last read or wrote
    this.dirty = false;
    this.saving = null;
    this.paused = true; // until the copy is read
    this.message = '';
  }

  /** Loads the browser's copy; says whether edits will be saved. */
  async restore(load) {
    let kept;
    let earlier;
    try {
      kept = await this.store.newest();
      earlier = kept ? null : this.former.read();
    } catch {
      this.notice('Browser storage is unavailable. Use Save as in the file window to keep this book.');
      return false;
    }
    const book = kept ? kept.book : earlier;
    if (book !== null && !load(book)) {
      this.notice('The browser copy could not be opened. Autosave is paused. Use Save as in the file window to keep edits.', book);
      return false;
    }
    if (kept) {
      this.n = kept.n;
      this.former.clear();
    }
    this.paused = false;
    this.takeLast(load);
    return true;
  }

  /** Takes up the book as it was left, when its save did not land. A copy the pad can't read changes nothing. */
  takeLast(load) {
    const left = this.last.read();
    if (left === null) return;
    const [, n, book] = /^(\d+) ([^]*)$/.exec(left) ?? [];
    if (Number(n) > this.n && load(book)) {
      this.dirty = true;
      this.flush(); // clears the slot once it is kept
    } else {
      this.last.clear();
    }
  }

  /** The page is about to go: keeps what is not saved yet. False when it can't, so the browser asks. */
  leave() {
    if (this.paused || !(this.dirty || this.saving)) return true;
    // What changed during a write is newer than the version that may still land after the page is gone.
    const n = this.n + (this.saving && this.dirty ? 2 : 1);
    try {
      this.last.write(`${n} ${this.snapshot()}`);
      return true;
    } catch {
      return false;
    }
  }

  change() {
    this.dirty = true;
    return !this.paused;
  }

  /** The book can't be read any more: saves nothing further. What is kept of it: `all`, `most` (not the last change) or `none` of
   * what was drawn since the page saves no more. */
  halt() {
    const kept = this.paused ? 'none' : this.dirty ? 'most' : 'all';
    this.paused = true;
    return kept;
  }

  /** The newest copy the browser keeps, once what is being written has landed. */
  async copy() {
    await this.saving;
    return (await this.store.newest())?.book ?? this.former.read();
  }

  /** Saves what changed, one version at a time: what changes meanwhile goes into the next. */
  async flush() {
    if (!this.dirty || this.paused) return this.saving;
    return (this.saving ??= this.write().finally(() => (this.saving = null)));
  }

  async write() {
    while (this.dirty && !this.paused) {
      this.dirty = false;
      try {
        await this.store.add(this.n + 1, this.snapshot());
        this.n += 1;
        this.last.clear();
        this.notice('');
      } catch (error) {
        this.dirty = true;
        if (error?.name === 'ConstraintError') {
          this.paused = true;
          this.notice('The browser copy changed. Autosave is paused. Save this tab to a file before reloading.');
          return;
        }
        this.notice(error?.name === 'QuotaExceededError'
          ? 'Browser storage is full. Use Save as in the file window to keep this book.'
          : 'Browser autosave failed. Use Save as in the file window to keep this book.');
        return; // tried again at the next change
      }
    }
  }

  notice(message, recovery = null) {
    if (message === this.message) return;
    this.message = message;
    this.report(message, recovery);
  }
}
