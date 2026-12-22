// A DXF file drawn into the book as a figure (PLAN D2f). The pad calls the row `import_dxf` dry, as for an agent: this
// pop-up shows what it says the file would make, takes a name and a unit, and commits on Import. No rule is here.

import { Popup, actions, field, keys, note } from './popup.js';

const UNITS = ['mm', 'cm', 'm', 'in', 'ft'];

export class Import {
  /**
   * `files` reads the file's text; `fx` takes a commit's effect bits; `anchor()` is the key the pop-up stands beside;
   * `drafting()` loads the module that draws exactly, and answers whether it is there.
   */
  constructor({ pad, files, fx, send, toast, anchor, drafting }) {
    Object.assign(this, { pad, files, fx, send, toast, anchor, drafting });
    this.popup = new Popup('import', 'Import a drawing');
  }

  async open(file) {
    try {
      if (!(await this.drafting())) return; // told already
      const dxf = await this.files.text(new Uint8Array(await file.arrayBuffer()));
      this.args = { dxf, name: file.name.replace(/\.[^.]*$/, '') || file.name };
    } catch (e) {
      return void this.toast(`${file.name} did not open: ${e.message}`);
    }
    this.call();
    this.popup.show(this.anchor(), () => file.name, () => this.rows());
  }

  close() {
    return this.popup.close();
  }

  /** What the pad says these arguments would make; a call that makes nothing says why. */
  call() {
    try {
      this.made = this.pad.call({ id: 'import_dxf', args: this.args, checks: [] });
      this.lines = this.made.notes ?? [];
    } catch (e) {
      this.made = null;
      this.lines = [e.message];
    }
  }

  rows() {
    const set = (change) => {
      Object.assign(this.args, change);
      this.call();
      setTimeout(() => this.popup.fill());
    };
    const { name, unit } = this.args;
    const units = [{ text: 'As the file says', pressed: !unit }, ...UNITS.map((u) => ({ value: u, text: u, pressed: unit === u }))];
    return [
      field('Name', { name: 'name', value: name }, (text) => text !== name && set({ name: text })),
      keys('Unit', units, (value) => set({ unit: value })),
      ...this.lines.map(note),
      actions([
        { text: 'Import', icon: 'open', disabled: !this.made, run: () => this.run() },
        { text: 'Cancel', run: () => this.close() },
      ]),
    ];
  }

  /** Makes the figure, one undo step, and opens it. */
  run() {
    // Called again: the book may have changed under the open pop-up, by a program beside the hand.
    this.call();
    if (!this.made) return this.popup.fill();
    this.fx(this.pad.commit(this.made));
    this.send({ do: 'select', sheet: this.made.figures[0].id });
    this.close();
  }
}
