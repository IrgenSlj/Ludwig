// Ludwig's own file, `.mies` (O11), in the page. The pad's module takes one apart, also as books were saved before, and the files
// module puts one together (`book::file`), which is fetched only then (10.9); here the pictures go to where the painter finds them, and the parts that this
// Ludwig does not know are kept, to be saved again with the book.

import { MEDIA } from './pictures.js';

export const TYPE = 'application/x-mies';
/** The type of a part that is a text of ours, as the talks. */
export const JSON_PART = 'application/json';
/** From here on a file is mostly pictures, in bytes: a module keeps the room that it once took, so that is then another's than the pad's. */
const LARGE = 8 << 20;

export class Mies {
  /**
   * `pad` takes a file apart and `files`, the files module, a very large one; that one puts each together. `pictures` are the kept pictures, `named()` the hashes of those the open book names, as
   * the session knows them: what was drawn last may be older. `name` is
   * what the browser keeps the book under; none where a program keeps its file, which then has the parts too.
   */
  constructor({ pad, files, pictures, named, name }) {
    Object.assign(this, { pad, files, pictures, named, name });
    this.packed = false; // whether the open project goes into packed files
    this.came = null; // hears that another book's parts are here
    this.beside = name ? pictures.beside(name).catch(() => []) : [];
  }

  /** The file for `book`, but for its parts named in `less`; `missing` counts the pictures this browser does not have.
   *  A `clean` one is to hand on, without what was deleted and without the talks; `told` says what that was. */
  async write(book, less = [], { clean = false, packed = this.packed } = {}) {
    const parts = (await this.beside).filter((p) => !less.includes(p.name));
    let missing = 0;
    for (const hash of this.named()) {
      const blob = await this.pictures.blob(hash);
      if (blob) parts.push({ name: MEDIA + hash, blob });
      else missing++;
    }
    const { bytes, told } = await this.files.save(book, parts, { clean, packed });
    return { blob: new Blob([bytes], { type: TYPE }), missing, told };
  }

  /** What a program that keeps the file is given for `book`: the text alone where nothing stands beside it, as the program
   *  makes the file itself and this runs after every change. It knows by its file whether that is a packed one. */
  async pack(book) {
    if (!this.named().length && !(await this.beside).length) return new Blob([book]);
    return (await this.write(book, [], { packed: false })).blob;
  }

  /** The book in a file's bytes. Its pictures are stored; `keep` its other parts once the book is open. */
  async read(bytes) {
    const { book, parts, packed } = bytes.length < LARGE ? this.pad.apart(bytes) : await this.files.open(bytes);
    await new Promise((go) => setTimeout(go)); // a hand fits between the file unpacked and the book read
    const beside = [];
    for (const part of parts) {
      if (part.name.startsWith(MEDIA)) await this.pictures.store(part.blob); // a picture is read when it is drawn
      else beside.push(part);
    }
    return { book, beside, packed };
  }

  /** From now on the open book has these parts beside it, and goes into a `packed` file or a plain one. */
  async keep(beside, packed = false) {
    this.packed = packed;
    this.beside = beside;
    this.came?.();
    if (this.name) await this.pictures.keepBeside(this.name, beside);
  }

  /** The text of one of these parts, or null. */
  async text(name) {
    return (await this.beside).find((p) => p.name === name)?.blob.text() ?? null;
  }

  /** One of these parts has this text from now on, or is gone where it is null. */
  async put(name, type, text) {
    const now = Promise.resolve(this.beside).then((all) => {
      const others = all.filter((p) => p.name !== name);
      return text === null ? others : [...others, { name, blob: new Blob([text], { type }) }];
    });
    this.beside = now; // the next change goes on from this one
    if (this.name) await this.pictures.keepBeside(this.name, await now);
  }
}
