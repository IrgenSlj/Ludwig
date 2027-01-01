// A sheet's settings, opened by EDIT on its row in the lists: its paper (stock, size and how it lies, edge), a
// trace's own opacity, the scale of a page, and the keys to turn it into a trace or back into paper, to edit the
// paper by hand and to remove the sheet. Every change is a pad command, undone like a stroke; the window follows the
// book as the pad answers.

import { h } from './dom.js';
import { familyRows } from './family.js';
import { Hung } from './hung.js';
import { Popup, keys, oneOf, choose, slider, field, actions, note } from './popup.js';

/** Where the sun of a sheet stands that says nothing of it: round from the right, and over the paper, in degrees. */
const SUN = [135, 45];
const EDGES = [
  ['cut', 'Cut'],
  ['torn', 'Torn'],
  ['taped', 'Taped'],
];

/** How a print look prints all that it does not name. */
const REST = [
  ['black', 'Black'],
  ['grey', 'Grey'],
  ['drawn', 'As drawn'],
];

/** The title block's words in the order they are asked for, by the names the pad gives them. */
const WORDS = [
  ['studio', 'Studio'],
  ['project', 'Project'],
  ['number', 'Number'],
  ['revision', 'Revision'],
  ['date', 'Date'],
  ['drawn_by', 'Drawn by'],
];

export class SheetSettings {
  /** `send(cmd)` runs a pad command; `done()` closes the windows so the sheet is free to work on; `hung` keeps the bytes of files and gives them back. */
  constructor(send, done, hung) {
    this.send = send;
    this.hung = new Hung(send, hung);
    this.done = done;
    this.popup = new Popup('sheet-settings', 'Sheet settings');
    this.state = null;
    this.id = null;
    this.linked = new Set(); // the sketches whose two sliders move together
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
    this.fill();
  }

  /** Builds the rows again, but not under a field being typed in: they wait until it is left. */
  fill() {
    if (!document.activeElement?.matches('.field input, .family input')) this.popup.fill();
  }

  close() {
    this.touching?.();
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
      .filter((x) => trace || !x.trace)
      .sort((a, b) => b.trace - a.trace)
      .map((st) => ({ value: st.id, title: st.name, pressed: st.id === sh.paper, cls: 'stock', style: `--c:${st.tone}` }));
    const sized = sh.format !== 'endless';
    const sizes = [['endless', 'Endless'], ...s.formats.map((f) => [f, f])];
    if (sh.format === 'custom') sizes.push(['custom', 'Own size', true]);
    const lies = oneOf(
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
      oneOf('Edge', edges, (edge) => look({ edge })),
      ...(trace ? this.strengths(sh) : []),
      ...(trace ? this.lights(sh) : []),
      trace
        ? slider('Paper', { min: 0, max: s.stocks.find((x) => x.id === sh.paper)?.trace === false ? 1 : 0.9, step: 0.05, value: sh.veil }, (veil) => look({ veil }))
        : slider('Opacity', { min: 0, max: 1, step: 0.05, value: sh.opacity }, (opacity) => this.send({ do: 'sheet_state', sheet: sh.id, opacity })),
      sh.page ? this.scale(sh) : sh.figure ? note('Drawn in model mm') : sh.scale ? note(`Over the model at 1:${round(sh.scale)}`) : null,
      ...(sh.page && s.prints ? this.prints(sh) : []),
      ...(s.layers ? familyRows(sh, (cmd) => this.block(sh, cmd)) : []),
      ...(sized && sh.page ? this.title(sh) : []),
      ...(s.prints && sh.lists ? [this.lists(sh)] : []),
      s.layers && sized && sh.page && !sh.scale && s.sheets.some((v) => v.figure) ? this.views(sh) : null,
      ...this.hung.rows(sh),
      actions([
        // A view that every project has is not made another kind, and not removed.
        ...(sh.stands ? [] : [trace
          ? { text: 'Make drawing', icon: 'paper', title: 'Turn this sketch into a drawing: it hides what lies below', run: () => look({ kind: 'paper' }) }
          : { text: 'Make sketch', icon: 'trace', title: 'Turn this drawing into a sketch: what lies below shows through', run: () => look({ kind: 'trace' }) }]),
        ...(trace
          ? [{ text: 'Copy', icon: 'copy', title: 'Lay it once more over itself, with its layers and all that lies on it', run: () => this.send({ do: 'copy_sketch', sheet: sh.id }) }]
          : this.steps(sh)),
        { text: 'Edit paper', title: hand ?? 'Drag a corner, an edge, or the paper', disabled: hand !== null, run: () => this.edit(sh) },
        ...(sh.stands ? [] : [{ text: 'Remove', icon: 'remove', danger: true, disabled: top === 0, title: 'The solids made on it stay', run: () => this.send({ do: 'delete_sheet', sheet: sh.id }) }]),
      ]),
    ];
  }

  /** How strong a sketch shows, and what lies under it: each by its own slider, or both by either while they are linked. */
  strengths(sh) {
    const one = (text, name, value) => slider(text, { min: 0, max: 1, step: 0.05, value }, (v) => this.fade(sh, { [name]: v }));
    const link = () => {
      if (!this.linked.delete(sh.id)) this.linked.add(sh.id);
      this.fill();
    };
    return [
      one('Sketch', 'opacity', sh.opacity),
      one('Under it', 'below', sh.below ?? 1),
      actions([{ text: 'Move both together', pressed: this.linked.has(sh.id), title: 'One slider moves the other as well', run: link }]),
    ];
  }

  /** Where the light on its paint and its paper comes from: round the sheet, and how high over it. */
  lights(sh) {
    const sun = sh.sun ?? SUN;
    const one = (text, i, min, max) => slider(text, { min, max, step: 5, value: sun[i] }, (v) => this.send({ do: 'sheet_state', sheet: sh.id, sun: sun.with(i, v) }));
    return [one('Light from', 0, 0, 360), one('Its height', 1, 15, 75)];
  }

  /** Sets how strong a sketch shows (`opacity`) or what lies `below` it, in one step; linked, both take the same. */
  fade(sh, to) {
    const [v] = Object.values(to);
    return this.send({ do: 'sheet_state', sheet: sh.id, ...(this.linked.has(sh.id) ? { opacity: v, below: v } : to) });
  }

  /** Up and down among the drawings of its kind, over those of other kinds between them. */
  steps(sh) {
    const { sheets } = this.state;
    const kind = (x) => [x.kind, Boolean(x.page), Boolean(x.block)].join();
    const held = sheets.filter((x) => kind(x) === kind(sh));
    const at = held.indexOf(sh);
    return [['Up', 'Over the next one', at + 1], ['Down', 'Under the one below', at - 1]].map(([text, title, to]) => ({
      text, title, disabled: !held[to], run: () => this.send({ do: 'move_sheet', sheet: sh.id, by: sheets.indexOf(held[to]) - sheets.indexOf(sh) }),
    }));
  }

  /** A change of a block's values. The tool that names one works in the block, so that is opened and the windows close. */
  block(sh, cmd) {
    if (cmd.do !== 'run') return this.send(cmd);
    if (sh.id !== this.state.sheet && !this.send({ do: 'select', sheet: sh.id })) return false;
    if (this.send(cmd)) this.done();
    return true;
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

  /** The look the page prints in: how the rest prints, a line for each layer or kind that prints otherwise, and a key to
   * touch a thing on the page, whose layer then has a line here. The page shows what it prints. */
  prints(sh) {
    const { list, touched, alike, starts } = this.state.prints;
    const own = list.find((l) => l.id === sh.print);
    const named = [...new Set([...starts, ...list.map((l) => l.name)])];
    let n = 1;
    while (named.includes(`Look ${n}`)) n++;
    const looks = [['', 'As drawn'], ...named.map((name) => [name, name]), [`Look ${n}`, 'New look']];
    const row = keys('Prints', [], () => {});
    // As an agent says it: the same row, the same fields.
    const set = (args) => this.send({ do: 'row', id: 'print_look', sheet: sh.id, args });
    row.append(choose('Prints', looks, own?.name ?? '', (name) => set({ look: name || null })));
    // One that a page still prints in is refused, with the reason.
    const gone = list.map((l) => ({ value: l.name, text: `Remove ${l.name}` }));
    if (!own) return gone.length ? [row, keys('Looks', gone, (look) => set({ look, remove: true }))] : [row];
    const rest = REST.map(([value, text]) => ({ value, text, pressed: own.rest === value }));
    const lines = own.but.map((b) => this.line(b, set));
    const seen = sh.id === this.state.sheet ? touched : null;
    const layers = this.state.layers.list;
    if (seen && !own.but.some((b) => b.layer === seen.layer)) {
      const layer = layers.find((l) => l.id === seen.layer);
      if (layer) lines.push(this.line({ layer: layer.id, name: layer.name, colour: null }, set));
    }
    const free = [
      ...layers.filter((l) => !own.but.some((b) => b.layer === l.id)).map((l) => [`layer ${l.id}`, l.name]),
      ...this.state.layers.kinds.filter((k) => !own.but.some((b) => b.kind === k)).map((k) => [`kind ${k}`, `Every ${k}`]),
    ];
    const add = keys('', [{ value: null, text: 'Touch a thing', title: 'Then touch something on the sheet, to say how its layer prints' }], () => this.touch(sh));
    add.append(choose('Another line', [['', 'Another line'], ...free], '', (v) => {
      const at = v.indexOf(' ');
      set({ but: [{ [v.slice(0, at)]: v.slice(at + 1), colour: 'drawn' }] });
    }));
    return [
      row,
      !starts.includes(own.name) ? field('Name', { name: 'look', value: own.name, hint: '' }, (name) => name && set({ name })) : null,
      oneOf('The rest', rest, (value) => set({ rest: value })),
      ...lines,
      lines.length ? null : note('Nothing prints otherwise yet. Touch a thing to say how its layer prints.'),
      seen ? note(`${seen.said}.`) : null,
      add,
      alike && sh.id === this.state.sheet ? note(`${alike[0].toUpperCase()}${alike.slice(1)}.`) : null,
      oneOf('Legend', [[false, 'None'], [true, 'Bottom right']].map(([value, text]) => ({ value, text, pressed: !!sh.legend === value })), (legend) => set({ legend })),
    ];
  }

  /** How one layer or kind prints. */
  line(b, set) {
    const row = keys(b.name, [], () => {});
    const inks = this.state.palette.map((p) => [p.colour, p.name]);
    if (b.colour && b.colour !== 'drawn' && !inks.some(([c]) => c === b.colour)) inks.push([b.colour, b.colour]);
    const about = b.layer ? { layer: b.layer } : { kind: b.kind };
    row.append(choose(b.name, [['', 'As the rest'], ['drawn', 'As drawn'], ...inks], b.colour ?? '', (c) => set({ but: [{ ...about, colour: c || null }] })));
    if (b.colour) row.append(h('i', { class: 'ink', style: b.colour === 'drawn' ? null : `--c:${b.colour}` }));
    return row;
  }

  /** The next press on the page asks how what lies there prints; Escape and the key again leave it. */
  touch(sh) {
    if (this.touching) return this.touching();
    if (sh.id !== this.state.sheet && !this.send({ do: 'select', sheet: sh.id })) return;
    const veil = h('div', { id: 'touch' });
    // Before the windows hear of the press, which they would take as one outside them.
    const press = (e) => {
      if (e.target !== veil) return;
      e.stopPropagation();
      e.preventDefault();
      const r = document.querySelector('#pad').getBoundingClientRect();
      this.send({ do: 'touch_print', x: e.clientX - r.left, y: e.clientY - r.top });
      window.addEventListener('pointerup', () => this.touching?.(), { once: true });
    };
    const leave = (e) => e.key === 'Escape' && (e.stopPropagation(), this.touching?.());
    this.touching = () => {
      window.removeEventListener('pointerdown', press, true);
      window.removeEventListener('keydown', leave, true);
      veil.remove();
      this.touching = null;
    };
    window.addEventListener('pointerdown', press, true);
    window.addEventListener('keydown', leave, true);
    document.body.append(veil);
  }

  /** The lists of parts the page can have, by kind: a tap puts one at the top left, or takes it off. The key List of parts puts
   * it anywhere. */
  lists(sh) {
    const kinds = sh.lists.map((l) => ({ value: l, text: l.name, pressed: l.on }));
    return keys('Lists', kinds, (l) => this.send({ do: 'row', id: 'part_list', sheet: sh.id, args: { ...(l.asks ? { asks: l.asks } : { role: l.role }), remove: l.on } }));
  }

  /** Every drawing of the building on the page, or its own views in order again. */
  views(sh) {
    const title = 'All views on this sheet, or every section, elevation and floor plan, at the largest scale that fits';
    return keys('Views', [{ text: 'Lay out', title }], () => this.send({ do: 'row', id: 'lay_out', sheet: sh.id, args: {} }));
  }

  /** The strip at the page's bottom right: on or off, and its words. The title is the sheet's name. */
  title(sh) {
    const send = (title) => this.send({ do: 'title', sheet: sh.id, title });
    const on = sh.title !== null;
    const shown = [{ value: false, text: 'None', pressed: !on }, { value: true, text: 'Bottom right', pressed: on }];
    const rows = [oneOf('Title block', shown, (want) => want !== on && send(want ? {} : null))];
    if (!on) return rows;
    const [own, full] = sh.title;
    // One set of words for all the fields: a second may be left before the rows are built from the first one's answer.
    const words = { ...own };
    const word = ([name, label]) =>
      field(label, { name, value: own[name] ?? '', hint: full[name] ?? '' }, (text) => {
        if (text === (words[name] ?? '')) return void setTimeout(() => this.fill());
        words[name] = text;
        send(words);
      });
    return [...rows, ...WORDS.map(word), note('The drawing\'s title is its name. The scale and the paper are its own.')];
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
