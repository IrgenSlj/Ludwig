// The book in a file, when a program on this computer opened the page (docs/AGENT-MODEL.md "Hosts"): that program
// reads and writes the file, this keeps it up to date. It stands where the browser's autosave does (`autosave.js`).

/** Ms before a write that failed is tried again. */
const AGAIN = 2000;

/** Why the program does not write the file: over for this window. */
const OVER = {
  taken: 'Another window now has this drawing. Nothing more is saved from this one.',
  file_changed: 'The file changed outside this window. Saving is paused: save this drawing to another file, or reload to take the changed one.',
  forbidden: 'The program that opened this drawing no longer knows this window. Use Save as in the file window to keep your edits.',
};
const LATER = 'The file could not be saved. Trying again; use Save as for a separate copy.';

export class FileBook {
  /**
   * `call(method, body)` asks the program for the file or gives it the book. `pack` makes the file from the book and
   * what stands beside it, `unpack` takes the book out of the file's bytes. `report` tells the person, or takes the note back.
   */
  constructor({ call, pack, unpack, report, wait = (ms) => new Promise((r) => setTimeout(r, ms)) }) {
    Object.assign(this, { call, pack, unpack, report, wait });
    this.dirty = false;
    this.saving = false;
    this.paused = true;
    this.message = '';
  }

  /** Loads the file; says whether the page has the drawing. */
  async restore(load) {
    try {
      const reply = await this.call('GET');
      if (!reply.ok) throw new Error(await said(reply));
      if (!load(await this.unpack(new Uint8Array(await reply.arrayBuffer())))) throw new Error('the pad does not read it');
      this.paused = false;
    } catch (e) {
      this.notice(`The file could not be opened, and nothing is saved to it: ${e.message}`);
    }
    return !this.paused;
  }

  change() {
    this.dirty = true;
    return !this.paused;
  }

  /** The book can't be read any more: saves nothing further. What the file has of it, as `BookAutosave.halt` says it. */
  halt() {
    const kept = this.paused ? 'none' : this.dirty ? 'most' : 'all';
    this.dirty = false;
    this.paused = true;
    return kept;
  }

  /** Something the person drew is not in the file yet. */
  get unsaved() {
    return this.dirty || this.saving;
  }

  /** The page is about to go. False while the file is behind, so the browser asks. */
  leave() {
    return !this.unsaved;
  }

  /** Writes the book, one write at a time: what changes meanwhile goes into the next. Done when all of it is written. */
  flush() {
    return (this.writing ??= this.writeAll().finally(() => (this.writing = null)));
  }

  async writeAll() {
    this.saving = true;
    while (this.dirty && !this.paused) {
      this.dirty = false;
      const over = await this.write().catch(() => LATER);
      if (over === LATER) {
        this.dirty = true;
        this.notice(over);
        await this.wait(AGAIN);
      } else if (over) {
        this.dirty = this.paused = true;
        this.notice(over);
      } else {
        this.notice('');
      }
    }
    this.saving = false;
  }

  /** Null when the file has the book, else why not. */
  async write() {
    const reply = await this.call('POST', await this.pack());
    return reply.ok ? null : (OVER[await said(reply)] ?? LATER);
  }

  notice(message) {
    if (message === this.message) return;
    this.message = message;
    this.report(message, null);
  }
}

/** The word the program refused with. */
async function said(reply) {
  const { error } = await reply.json();
  return OVER[error.code] ? error.code : error.detail;
}
