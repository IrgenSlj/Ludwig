// The projects a person saved in this browser (design system, `FileWindow`): each a whole file with its name, when it was saved
// and a picture of it. The drawing being worked on is kept apart from them, after every change (autosave.js).

import { ours } from './own.js';

const TABLE = 'projects';

/** `name` is the database's: Ludwig and the pad have one each. */
export class Projects {
  constructor(name) {
    this.name = name;
  }

  db() {
    return (this.opened ??= new Promise((ok, no) => {
      const r = indexedDB.open(ours(this.name), 1);
      r.onupgradeneeded = () => r.result.createObjectStore(TABLE, { keyPath: 'id' });
      r.onsuccess = () => ok(r.result);
      r.onerror = () => no(r.error);
    }));
  }

  async within(mode, f) {
    const db = await this.db();
    return new Promise((ok, no) => {
      const t = db.transaction(TABLE, mode);
      const r = f(t.objectStore(TABLE));
      t.oncomplete = () => ok(r.result);
      t.onerror = t.onabort = () => no(t.error);
    });
  }

  /** All of them, the newest first: `{ id, name, at, picture, file }`, `at` in ms. */
  async list() {
    return (await this.within('readonly', (s) => s.getAll())).sort((a, b) => b.at - a.at);
  }

  put(project) {
    return this.within('readwrite', (s) => s.put(project));
  }

  /** Another name for one of them, as it is saved now: another tab may have saved it since it was listed. */
  rename(id, name) {
    return this.within('readwrite', (s) => {
      const r = s.get(id);
      r.onsuccess = () => r.result && s.put({ ...r.result, name });
      return r;
    });
  }

  remove(id) {
    return this.within('readwrite', (s) => s.delete(id));
  }
}

const DAY = 86400000;
const hour = (at) => new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
/** Whole days from then to now, by the calendar. */
const ago = (at, now) => Math.round((new Date(now).setHours(0, 0, 0, 0) - new Date(at).setHours(0, 0, 0, 0)) / DAY);
const date = (at) => new Date(at).toLocaleDateString('en-GB', { day: 'numeric', month: 'long' });

/** When something was, under a picture: "Today 11:52", "Yesterday", "21 December". */
export const when = (at, now = Date.now()) => ([`Today ${hour(at)}`, 'Yesterday'][ago(at, now)] ?? date(at));
/** The same within a sentence: "11:52", "yesterday", "21 December". */
export const since = (at, now = Date.now()) => ([hour(at), 'yesterday'][ago(at, now)] ?? date(at));
