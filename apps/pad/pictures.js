// Kept pictures (N6c): their bytes in the browser's database under their SHA-256, the name the book holds, and
// decoded once into bitmaps for the painter. The book never holds pixels; a picture not here yet is drawn as its
// outline until its bytes arrive.

const DB = 'ludwig.pictures';
const STORE = 'pictures';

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
    this.blob(name)
      .then((blob) => blob && createImageBitmap(blob))
      .then((bitmap) => {
        if (!bitmap) return;
        this.bitmaps.set(name, bitmap);
        this.arrived();
      })
      .catch(() => {});
    return undefined;
  }

  /** The stored bytes of `name`, or undefined. */
  blob(name) {
    return within('readonly', (s) => s.get(name));
  }
}

// A saved file with pictures (N6c.3): the book's text exactly, and the bytes of each picture it names, by hash. A
// book that names none is saved as it is.
const FILE = 'ludwig.sketch-file/1';

const dataUrl = (blob) =>
  new Promise((ok, no) => {
    const r = new FileReader();
    r.onload = () => ok(r.result);
    r.onerror = () => no(r.error);
    r.readAsDataURL(blob);
  });

function bytesOf(url) {
  const comma = url.indexOf(',');
  const head = url.slice(0, comma);
  if (!/^data:image\/[a-z+.-]+;base64$/.test(head)) throw new Error('a picture in the file is not an image');
  const type = head.slice(5, head.indexOf(';'));
  return new Blob([Uint8Array.from(atob(url.slice(comma + 1)), (c) => c.charCodeAt(0))], { type });
}

/** The file for `book`, which names the pictures `names`; `missing` counts those this browser does not have. */
export async function pack(book, names, pictures) {
  if (!names.length) return { blob: new Blob([book], { type: 'application/json' }), missing: 0 };
  const kept = {};
  let missing = 0;
  for (const name of names) {
    const blob = await pictures.blob(name);
    if (blob) kept[name] = await dataUrl(blob);
    else missing++;
  }
  const text = JSON.stringify({ format: FILE, book, pictures: kept });
  return { blob: new Blob([text], { type: 'application/json' }), missing };
}

/** The book's text in a file's text. A file with pictures stores them first, each checked against its name. */
export async function unpack(text, pictures) {
  let file;
  try {
    file = JSON.parse(text);
  } catch {
    return text; // the pad says what is wrong with it
  }
  if (file?.format !== FILE) return text;
  for (const [name, url] of Object.entries(file.pictures ?? {})) {
    const blob = bytesOf(url);
    const named = await hash(await blob.arrayBuffer());
    if (named !== name) throw new Error('a picture in the file does not match its name');
    await pictures.put(blob);
  }
  if (typeof file.book !== 'string') throw new Error('the file holds no book');
  return file.book;
}
