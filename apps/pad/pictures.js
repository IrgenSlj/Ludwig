// Kept pictures (N6c): their bytes in the browser's database under their SHA-256, the name the book holds, and
// decoded once into bitmaps for the painter. The book never holds pixels; a picture not here yet is drawn as its
// outline until its bytes arrive.


const DB = 'ludwig.pictures';
const STORE = 'pictures';
/** What a picture is called in a saved file, before its hash. */
export const MEDIA = 'media/';

const pack = (canvas, type, q) => new Promise((ok) => canvas.toBlob(ok, type, q));
/** A canvas as a picture that is right to the dot. */
export const png = (canvas) => pack(canvas, 'image/png');
/** The same for the eye, in a twentieth of the bytes or less: the grain of the paper is heavy. A browser that writes no WebP says so by a PNG. */
export async function small(canvas) {
  const blob = await pack(canvas, 'image/webp', 0.9);
  return blob?.type === 'image/webp' ? blob : pack(canvas, 'image/jpeg', 0.9);
}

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

  /** Stores the bytes of a file that hangs on a sketch, or of a picture that is drawn later; resolves with their hash. */
  async store(blob) {
    const name = await hash(await blob.arrayBuffer());
    await within('readwrite', (s) => s.put(blob, name));
    return name;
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
