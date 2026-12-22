// A DXF file drawn into the book as a figure (PLAN D2f). The pad calls the row `import_dxf` dry, as for an agent: this
// pop-up shows what it says the file would make, takes a name, a unit and a weight for each colour whose lines state none,
// and commits on Import. The files module reads the file, again for each answer. No rule is here.

import { h } from './dom.js';
import { Popup, actions, choose, field, keys, note } from './popup.js';

const UNITS = ['mm', 'cm', 'm', 'in', 'ft'];

export class Import {
  /**
   * `files` reads the file; `fx` takes a commit's effect bits; `anchor()` is the key the pop-up stands beside;
   * `drafting()` loads the module that draws exactly, and answers whether it is there.
   */
  constructor({ pad, files, fx, send, toast, anchor, drafting }) {
    Object.assign(this, { pad, files, fx, send, toast, anchor, drafting });
    this.popup = new Popup('import', 'Import a drawing');
  }

  async open(file) {
    try {
      if (!(await this.drafting())) return; // told already
      this.bytes = new Uint8Array(await file.arrayBuffer());
      this.args = { name: file.name.replace(/\.[^.]*$/, '') || file.name };
      this.weights = new Map(); // colour -> the weight chosen
      await this.files.load();
    } catch (e) {
      return void this.toast(`${file.name} did not open: ${e.message}`);
    }
    await this.read();
    this.popup.show(this.anchor(), () => file.name, () => this.rows());
  }

  close() {
    return this.popup.close();
  }

  /** Reads the file in the unit chosen; until that is done there is nothing to import. */
  async read() {
    this.made = null;
    try {
      this.args.dxf = await this.files.read(this.bytes, {
        unit: this.args.unit ?? null,
        weights: [...this.weights].map(([colour, weight]) => ({ colour, weight })),
      });
    } catch (e) {
      this.args.dxf = null;
      this.lines = [e.message];
    }
    this.call();
  }

  /** What the pad says these arguments would make; a call that makes nothing says why. */
  call() {
    if (!this.args.dxf) return;
    try {
      this.made = this.pad.call({ id: 'import_dxf', args: this.args, checks: [] });
      this.lines = this.made.notes ?? [];
    } catch (e) {
      this.made = null;
      this.lines = [e.message];
    }
  }

  /** A row for each colour the file leaves open, or null; in Ludwig alone, as a sketch is drawn in the hand's ink. */
  asks() {
    const { layers, palette, own } = this.pad.chrome();
    const asks = layers && this.made ? this.args.dxf.asks : [];
    const named = (c) => (c === 'medium' ? 'Black' : palette.find((p) => p.colour === c)?.name ?? c);
    if (!asks.length) return null;
    const all = h('div', { class: 'asks' });
    all.append(note('The file gives no weight for the lines in:'));
    for (const { colour, items, weight } of asks) {
      const swatch = h('i', { class: 'stock', style: `--c:${colour === 'medium' ? own : colour}` });
      const options = layers.weights.map((w) => [String(w), `${(w / 100).toFixed(2)} mm`]);
      const pick = choose(`Line weight of ${named(colour)}`, options, String(weight), async (w) => {
        this.weights.set(colour, Number(w));
        await this.read();
        this.popup.fill();
      });
      const row = h('div', { class: 'row' });
      row.append(swatch, pick, h('span', { class: 'label' }, `${items} ${items === 1 ? 'line' : 'lines'}`));
      all.append(row);
    }
    return all;
  }

  rows() {
    const set = async (change) => {
      Object.assign(this.args, change);
      if ('unit' in change) await this.read();
      else this.call();
      setTimeout(() => this.popup.fill());
    };
    const { name, unit } = this.args;
    const units = [{ text: 'As the file says', pressed: !unit }, ...UNITS.map((u) => ({ value: u, text: u, pressed: unit === u }))];
    return [
      field('Name', { name: 'name', value: name }, (text) => text !== name && set({ name: text })),
      keys('Unit', units, (value) => set({ unit: value })),
      ...this.lines.map(note),
      this.asks(),
      actions([
        { text: 'Import', icon: 'open', disabled: !this.made, run: () => this.run() },
        { text: 'Cancel', run: () => this.close() },
      ]),
    ];
  }

  /** Makes the figure, one undo step, and shows all of it. */
  run() {
    // Called again: the book may have changed under the open pop-up, by a program beside the hand.
    this.call();
    if (!this.made) return this.popup.fill();
    this.fx(this.pad.commit(this.made));
    this.send({ do: 'select', sheet: this.made.figures[0].id });
    this.send({ do: 'run', id: 'zoom_selection' }); // nothing is selected on it yet: all of it
    this.close();
  }
}
