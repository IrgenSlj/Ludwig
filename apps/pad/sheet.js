// A sheet's settings, opened by EDIT on its row in the layers: its paper (stock, size and how it lies, edge), a
// trace's own opacity, the scale of a page, and the keys to turn it into a trace or back into paper, to edit the
// paper by hand and to remove the sheet. Every change is a pad command, undone like a stroke; the window follows the
// book as the pad answers.

import { Popup, keys, choose, slider, actions, note } from './popup.js';

const EDGES = [
  ['cut', 'Cut'],
  ['torn', 'Torn'],
  ['taped', 'Taped'],
];

export class SheetSettings {
  /** `send(cmd)` runs a pad command; `done()` closes the windows so the sheet is free to work on. */
  constructor(send, done) {
    this.send = send;
    this.done = done;
    this.popup = new Popup('sheet-settings', 'Sheet settings');
    this.state = null;
    this.id = null;
  }

  get el() {
    return this.popup.el;
  }

  /** Opens the settings of sheet `id` beside `anchor`; `inside` holds the layers window. */
  open(anchor, id, inside) {
    this.id = id;
    this.popup.show(anchor, () => this.sheet()?.name ?? '', () => this.rows(), inside);
  }

  render(s) {
    this.state = s;
    this.popup.fill();
  }

  close() {
    return this.popup.close();
  }

  sheet() {
    return this.state?.sheets.find((x) => x.id === this.id);
  }

  rows() {
    const sh = this.sheet();
    if (!sh) return null;
    const s = this.state;
    const look = (restyle) => this.send({ do: 'look', sheet: sh.id, ...restyle });
    const trace = sh.kind === 'trace';
    const stocks = s.stocks
      .filter((x) => x.trace === trace)
      .map((st) => ({ value: st.id, title: st.name, pressed: st.id === sh.paper, cls: 'stock', style: `--c:${st.tone}` }));
    const sized = sh.format !== 'endless';
    const sizes = [['endless', 'Endless'], ...s.formats.map((f) => [f, f])];
    if (sh.format === 'custom') sizes.push(['custom', 'Own size', true]);
    const lies = keys(
      '',
      [
        [false, 'Stand'],
        [true, 'Landscape'],
      ].map(([land, text]) => ({ value: land, text, pressed: sized && sh.landscape === land, disabled: !sized || sh.format === 'custom' })),
      (landscape) => look({ landscape }),
    );
    lies.prepend(choose('Paper size', sizes, sh.format, (format) => look({ format })));
    const edges = EDGES.map(([edge, text]) => ({ value: edge, text, pressed: sh.edge === edge, disabled: !sized }));
    const top = s.sheets.length - 1;
    const hand = !sized ? 'Endless paper has no edges' : sh.locked ? 'Unlock it first' : sh.hidden ? 'Show it first' : null;
    return [
      keys('', stocks, (paper) => look({ paper })),
      lies,
      keys('Edge', edges, (edge) => look({ edge })),
      trace ? slider('Opacity', { min: 0, max: 0.9, step: 0.05, value: sh.veil }, (veil) => look({ veil })) : null,
      sh.page ? this.scale(sh) : sh.figure ? note('Drawn in model mm') : sh.scale ? note(`Over the model at 1:${round(sh.scale)}`) : null,
      actions([
        trace
          ? { text: 'Make paper', icon: 'paper', title: 'Turn this trace into paper: it hides what lies below', run: () => look({ kind: 'paper' }) }
          : { text: 'Make trace', icon: 'trace', title: 'Turn this sheet into a trace: what lies below shows through', run: () => look({ kind: 'trace' }) },
        { text: 'Edit paper', title: hand ?? 'Drag a corner, an edge, or the sheet', disabled: hand !== null, run: () => this.edit(sh) },
        { text: 'Remove', icon: 'remove', danger: true, disabled: top === 0, run: () => this.send({ do: 'delete_sheet', sheet: sh.id }) },
      ]),
    ];
  }

  /** A page's scale: one of the standard scales, or not to scale. */
  scale(sh) {
    const stops = this.state.stops.map((n) => [String(n), `1:${n}`]);
    if (sh.scale && !this.state.stops.includes(sh.scale)) stops.push([String(sh.scale), `1:${round(sh.scale)}`]);
    const row = keys('Scale', [], () => {});
    const set = (v) => this.send({ do: 'scale', sheet: sh.id, n: v ? Number(v) : null });
    row.append(choose('Scale', [['', 'Not to scale'], ...stops], sh.scale ? String(sh.scale) : '', set));
    return row;
  }

  /** Edit paper on this sheet: it becomes the one drawn on, and the windows make way. */
  edit(sh) {
    if (sh.id !== this.state.sheet && !this.send({ do: 'select', sheet: sh.id })) return;
    if (this.send({ do: 'run', id: 'edit_paper' })) this.done();
  }
}

function round(n) {
  return n >= 10 ? String(Math.round(n)) : String(Math.round(n * 10) / 10);
}
