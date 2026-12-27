// Kept pictures (N6c): their bytes in the browser's database under their SHA-256, the name the book holds, and
// decoded once into bitmaps for the painter. The book never holds pixels; a picture not here yet is drawn as its
// outline until its bytes arrive.

import { ours } from './own.js';

const DB = ours('ludwig.pictures');
const STORE = 'pictures';
/** What a picture is called in a saved file, before its hash. */
export const MEDIA = 'media/';

let opened = null;
const open = () =>
  (opened ??= new Promise((ok, no) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE);
    r.onsuccess = () => ok(r.result);
    r.onerror = () => no(r.error);
  }));

/** Runs `f` on the store in one transaction; resolves with its request's result once the transaction is done. */
async function within(mode, f) {
  const db = await open();
  return new Promise((ok, no) => {
    const t = db.transaction(STORE, mode);
    const r = f(t.objectStore(STORE));
    t.oncomplete = () => ok(r.result);
    t.onerror = t.onabort = () => no(t.error);
  });
}

/** The SHA-256 of `bytes`, as 64 lower-case hex digits. */
export async function hash(bytes) {
  const d = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  return Array.from(d, (b) => b.toString(16).padStart(2, '0')).join('');
}

export class Pictures {
  /** `arrived()` asks for a frame once a picture's bytes are decoded. */
  constructor(arrived) {
    this.arrived = arrived;
    this.bitmaps = new Map(); // hash -> ImageBitmap
    this.asked = new Set();
    this.coming = new Set(); // what is being fetched
  }

  /** Stores a picture's bytes; resolves with its hash and size once the painter can draw it. */
  async put(blob) {
    const name = await hash(await blob.arrayBuffer());
    const bitmap = await createImageBitmap(blob);
    await within('readwrite', (s) => s.put(blob, name));
    this.bitmaps.set(name, bitmap);
    return { hash: name, w: bitmap.width, h: bitmap.height };
  }

  /** The bitmap to draw for `name`, or nothing yet: the first ask fetches it, and a frame follows when it comes. */
  get(name) {
    const b = this.bitmaps.get(name);
    if (b || this.asked.has(name)) return b;
    this.asked.add(name);
    const comes = this.blob(name)
      .then((blob) => blob && createImageBitmap(blob))
      .then((bitmap) => {
        if (!bitmap) return;
        this.bitmaps.set(name, bitmap);
        this.arrived();
      })
      .catch(() => {})
      .then(() => this.coming.delete(comes));
    this.coming.add(comes);
    return undefined;
  }

  /** Once each that was asked for is here, or cannot come. */
  async here() {
    while (this.coming.size) await Promise.all(this.coming);
  }

  /** The stored bytes of `name`, or undefined. */
  blob(name) {
    return within('readonly', (s) => s.get(name));
  }

  /** The parts of its file that no Ludwig here knows, for the book kept as `book`: `{ name, blob }` each. */
  async beside(book) {
    return (await within('readonly', (s) => s.get(`beside ${book}`))) ?? [];
  }

  keepBeside(book, parts) {
    return within('readwrite', (s) => s.put(parts, `beside ${book}`));
  }
}
