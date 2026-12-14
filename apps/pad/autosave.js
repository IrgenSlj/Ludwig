// Browser persistence for the book. Rust decides which input changed the saved document.

export class BookAutosave {
  constructor({ read, write, snapshot, report }) {
    Object.assign(this, { read, write, snapshot, report });
    this.base = null;
    this.dirty = false;
    this.paused = false;
    this.message = '';
  }

  restore(load) {
    try {
      this.base = this.read();
    } catch {
      this.paused = true;
      this.notice('Browser storage is unavailable. Use Save file to keep this book.');
      return;
    }
    if (this.base !== null && !load(this.base)) {
      this.paused = true;
      this.notice('The browser copy could not be opened. Autosave is paused. Use Save file to keep edits.', this.base);
    }
  }

  change() {
    this.dirty = true;
    return !this.paused;
  }

  flush() {
    if (!this.dirty || this.paused) return;
    try {
      // Check for a newer copy before replacing it. This is a stale-copy check, not a transaction.
      if (this.read() !== this.base) {
        this.paused = true;
        this.notice('The browser copy changed. Autosave is paused. Save this tab to a file before reloading.');
        return;
      }
      const book = this.snapshot();
      this.write(book);
      this.base = book;
      this.dirty = false;
      this.notice('');
    } catch (error) {
      this.notice(error?.name === 'QuotaExceededError'
        ? 'Browser storage is full. Use Save file to keep this book.'
        : 'Browser autosave failed. Use Save file to keep this book.');
    }
  }

  notice(message, recovery = null) {
    if (message === this.message) return;
    this.message = message;
    this.report(message, recovery);
  }
}
