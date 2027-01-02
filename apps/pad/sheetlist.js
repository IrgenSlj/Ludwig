// The project's drawings and its sketches, two of the lists of the window (lists.js), the top of the stack first. A drawing shows
// the model or is a page with such drawings on it; blocks and recipes (recipes.js) stand under them. A sketch is a trace laid over any of them, and has its
// settings in its row, as in a sketchbook: how opaque it is, its eye, its lock and its place in the stack. A row picks the sheet
// to draw on (once more it is renamed), and EDIT opens its settings (sheet.js). They lie in folders (folders.js). Every change is a pad command, undone like a stroke.

import { h, esc, rename } from './dom.js';
import { Drag } from './drag.js';
import { Folders, inFolders } from './folders.js';
import { icon } from './icons.js';
import { Popup, actions } from './popup.js';
import { Recipes } from './recipes.js';
import { SheetSettings } from './sheet.js';
import { titled } from './setup.js';

/** What a new drawing can be: its name, its sign, what it is, and the command. */
const NEW = [
  ['Floor plan', 'figure', 'Cut from the solids at a height', { do: 'pick', tool: 'floor_plan' }],
  ['Section', 'figure', 'Cut from the solids along a line', { do: 'pick', tool: 'section' }],
  ['Elevation', 'figure', 'The solids, seen from a line', { do: 'pick', tool: 'elevation' }],
  ['Empty drawing', 'figure', 'Drawn by hand, in the size of the model', { do: 'new_figure' }],
  ['Sheet', 'paper', 'Paper of a size, to show drawings on', { do: 'new_sheet', kind: 'paper' }],
];
const sketch = (sh) => sh.kind === 'trace';

export class SheetList {
  /** `lists` is the window; `send(cmd)` runs a pad command and says whether the pad took it. */
  constructor(lists, send, screen, hung) {
    Object.assign(this, { lists, frame: lists.frame, el: lists.el, send, state: null, shown: '' });
    this.settings = new SheetSettings(send, () => this.close(), hung);
    this.recipes = new Recipes(send, () => this.fill(true));
    this.more = new Popup('new-drawing', 'New drawing');
    const all = () => this.listed.map((sh) => ({ id: sh.id, folder: sh.folder, fixed: sh.stands }));
    const id = (row) => row?.dataset.sheet;
    this.folders = new Folders('sheet-folder', { el: this.el, of: 'sheets', all, hand: () => this.listed.find((sh) => sh.id === this.state.sheet)?.id, id, fill: () => this.fill(true) }, send);
    this.frame.head.insertBefore(this.folders.key, this.frame.pin);
    const onto = (el) => el?.closest?.('#layers .list > [data-sheet], #layers .list > [data-folder]');
    this.drag = new Drag(this.frame.rows, {
      take: (el) => this.on && el.closest('.name')?.closest('[data-sheet]'),
      over: (now, el) => (this.folders.over(now, now.row.dataset.sheet, onto(el)), this.drag.lands(onto(el) ?? this.frame.rows.lastElementChild)),
      drop: ({ row, onto }) => this.folders.drop(row.dataset.sheet, onto),
      off: () => this.fill(true),
    });
    this.share(screen);
  }

  /** What another window shows, under the drawing (screen.js): its key, and its row while it runs. */
  share(screen) {
    const row = h('div', { class: 'screen-layer' });
    this.keys = screen.sources.map((source) => [h('button', { type: 'button', class: 'screen-share' }), source]);
    const name = h('span', {});
    const visibility = h('button', { type: 'button' });
    const stop = h('button', { type: 'button', id: 'screen-stop', hidden: '' }, 'Stop sharing');
    const status = h('small', { class: 'screen-status', role: 'status' });
    row.append(name, visibility);
    document.body.append(stop);
    this.shared = [row, status];
    screen.mount({ keys: this.keys, status, row, name, visibility, stop });
  }

  render(s) {
    this.state = s;
    this.settings.render(s);
    this.recipes.render(s);
    this.more.fill();
  }

  /** Whether 3D is in hand: no drawing is drawn on, and a press on one goes to it. */
  get solid() {
    return Boolean(this.state.in_space);
  }

  /** Whether it is the list that shows. */
  get on() {
    return this.lists.on && this.lists.now !== 'layers';
  }

  /** What the list that shows holds, from the top, each of its parts for itself. */
  get listed() {
    const all = this.state.sheets.toReversed();
    if (this.lists.now === 'sketches') return all.filter(sketch);
    const held = all.filter((sh) => !sketch(sh) && !sh.outlines);
    return [held.filter((sh) => !sh.page && !sh.block), held.filter((sh) => sh.block), held.filter((sh) => sh.page)].flat();
  }

  fill(anew = false) {
    if (this.drag.moves) return;
    const s = this.state;
    const sketches = this.lists.now === 'sketches';
    const now = JSON.stringify([s.sheets, s.sheet, sketches, this.solid, Recipes.told(s)]);
    if (now === this.shown && !anew) return;
    // A name being typed keeps the rows as they are until it is done.
    if (!anew && this.el.contains(document.activeElement) && document.activeElement.matches('input[type=text]')) return;
    this.shown = now;
    const of = (is) => s.sheets.filter(is);
    const listed = (name, all) => {
      const el = h('div', { class: 'list', role: 'list', 'aria-label': name });
      el.append(...all);
      return el;
    };
    const list = (name, held) => {
      const row = (sh) => [this.row(held, held.indexOf(sh), sketches), ...(sh.behind ? [this.behind(sh)] : [])];
      const of = ({ folder, held: [first, ...more] }) => (folder ? this.folders.rows(folder, [first, ...more], this.all(folder, [first, ...more]), row) : row(first));
      return listed(name, inFolders(held.toReversed()).flatMap(of).flat());
    };
    const head = (text) => h('div', { class: 'section', 'aria-hidden': 'true' }, text);
    const { rows, last, sub } = this.frame;
    const { scrollTop } = rows;
    if (sketches) {
      const held = of(sketch);
      sub.textContent = held.length ? `${held.length}` : '';
      rows.replaceChildren(list('Sketches', held), ...(held.length ? [] : [h('p', { class: 'note' }, 'No sketch yet.')]), ...this.shared);
    } else {
      const [drawings, blocks, pages] = [of((sh) => !sketch(sh) && !sh.page && !sh.block), of((sh) => sh.block), of((sh) => sh.page && !sketch(sh))];
      sub.textContent = `${drawings.length + pages.length}`;
      const parts = [['Drawings', drawings], ['Blocks', blocks], ['Recipes', this.recipes.all], ['Sheets', pages]].filter(([, held]) => held.length);
      const shown = ([name, held]) => (name === 'Recipes' ? listed(name, this.recipes.rows(this.el)) : list(name, held));
      rows.replaceChildren(...parts.flatMap((part) => [...(parts.length > 1 ? [head(part[0])] : []), shown(part)]));
    }
    rows.scrollTop = scrollTop;
    last.replaceChildren(...this.foot(sketches));
    this.folders.able();
  }

  /** The line of the window: folded the sheet that is drawn on, open what can be made. */
  foot(sketches) {
    const on = this.state.sheets.find((sh) => sh.id === this.state.sheet);
    const folded = h('div', { class: 'in-hand' });
    folded.append(this.sign(on), h('b', {}, esc(titled(on))));
    const does = h('div', { class: 'does' });
    if (sketches) {
      does.append(
        h('button', { title: 'Tracing paper over what you see', onclick: () => this.lists.over() || this.send({ do: 'new_sheet', kind: 'trace' }) }, 'New sketch'),
        h('button', { class: 'keep-behind', title: 'What shows behind the sketch in hand stays with it as a picture', disabled: sketch(on) && !this.solid ? null : '', onclick: () => this.lists.behind() }, 'Keep what is behind'),
        ...this.keys.map(([button]) => button),
      );
    } else {
      const add = h('button', { title: 'A plan, a section, an elevation or a sheet', 'aria-haspopup': 'dialog' }, 'New drawing');
      add.addEventListener('click', () => this.more.show(add, () => 'New drawing', () => this.kinds(), [this.el]));
      does.append(add);
    }
    return [folded, does];
  }

  kinds() {
    return NEW.map(([text, sign, title, cmd]) => actions([{ text, icon: sign, title, run: () => this.make(cmd) }]));
  }

  /** A new drawing is begun on a drawing, with the keys there are; those of Sketch have none for it. */
  make(cmd) {
    this.more.close();
    const sketching = this.state.prefs.mode === 'sketch';
    if (sketching || this.solid) this.send({ do: 'in_view', space: false });
    if (sketching) this.send({ do: 'mode', mode: 'design' });
    this.send(cmd);
  }

  sign(sh) {
    return h('span', { class: 'sort' }, icon(sketch(sh) ? 'trace' : sh.figure ? 'figure' : 'paper', 18));
  }

  /** The row of one of the sheets a list holds. */
  row(held, i, sketches) {
    const s = this.state;
    const sh = held[i];
    const { id } = sh;
    const on = id === s.sheet;
    const row = h('div', { class: `sheet${on ? ' on' : ''}${sh.hidden ? ' hidden' : ''}`, role: 'listitem', 'data-sheet': id });
    const named = on && !this.solid && !sh.stands; // a view that every project has keeps its name
    const name = h('button', {
      class: 'name', title: `${titled(sh)} · ${named ? 'press to rename' : 'draw on it'}`, 'aria-current': on ? 'true' : null,
      onclick: (e) => this.folders.picks(e, id) || (named ? this.rename(sh, name) : this.lists.draw(id)),
    }, `<span>${esc(titled(sh))}</span>`);
    row.append(name);
    row.classList.toggle('picked', this.folders.picked.has(id));
    if (sh.outlines) {
      // Open from a solid: it is no drawing to set up, and leaves the list with the next one that is opened.
      Object.assign(name, { title: 'What solids are made from', onclick: null });
      return row;
    }
    const ib = (...is) => this.ib(sh.name, ...is);
    const state = (more) => ({ do: 'sheet_state', sheet: id, ...more });
    const edit = h('button', { class: 'edit', title: 'Its paper, its scale and more', 'aria-haspopup': 'dialog' }, 'Edit');
    edit.addEventListener('click', () => this.settings.open(edit, id, [this.el]));
    if (sketches) {
      row.append(h('input', {
        class: 'fade', type: 'range', min: '0', max: '1', step: '0.05', value: String(sh.opacity),
        title: `Opacity ${Math.round(sh.opacity * 100)}%`, 'aria-label': `Opacity of ${sh.name}`,
        onchange: (e) => this.settings.fade(sh, { opacity: Number(e.target.value) }),
      }));
    }
    row.append(...this.states(sh.name, sh, state));
    if (sketches) {
      const step = (to) => ({ do: 'move_sheet', sheet: id, by: s.sheets.indexOf(held[to] ?? sh) - s.sheets.indexOf(sh) });
      row.append(
        ib('up', 'Up the stack', { disabled: i === held.length - 1 ? '' : null }, step(i + 1)),
        ib('down', 'Down the stack', { disabled: i === 0 ? '' : null }, step(i - 1)),
      );
    }
    row.append(edit);
    return row;
  }

  /** The picture kept behind a sketch, in a row under it: on a layer of its own, and hidden and locked with the sketch as well. */
  behind(sh) {
    const { layer, hidden, old } = sh.behind;
    const row = h('div', { class: `sheet inside${hidden || sh.hidden ? ' hidden' : ''}`, role: 'listitem', 'data-behind': sh.id });
    row.append(
      h('span', { class: 'name', title: 'What showed behind the sketch, kept as a picture: unlocked, it is moved, sized or deleted as any other' }, `<span>Background</span>${old ? '<small title="The model changed since it was kept">older</small>' : ''}`),
      ...(old && !this.solid && sh.id === this.state.sheet ? [h('button', { class: 'anew', title: 'Keeps the model as it is now in its place', onclick: () => this.lists.behind() }, 'Anew')] : []),
      ...this.states(`the background of ${sh.name}`, sh.behind, (more) => ({ do: 'set_layer', layer, ...more })),
    );
    return row;
  }

  ib(of, sign, title, attrs, cmd) {
    return h('button', { class: 'ib', title, 'aria-label': `${title} ${of}`, onclick: () => this.send(cmd), ...attrs }, icon(sign, 18));
  }

  /** The eye and the lock of a folder: shown while one in it is, and locked when all are. */
  all(name, held) {
    const is = { hidden: held.every((sh) => sh.hidden), locked: held.every((sh) => sh.locked) };
    return this.states(`folder ${name}`, is, (change) => ({ do: 'together', sheets: held.map((sh) => sh.id), ...change }));
  }

  /** The eye and the lock of what is `hidden` and `locked`; `cmd` makes the command that changes one of them. */
  states(of, { hidden, locked }, cmd) {
    return [
      this.ib(of, 'eye', hidden ? 'Show' : 'Hide', { class: hidden ? 'ib off' : 'ib' }, cmd({ hidden: !hidden })),
      this.ib(of, 'lock', locked ? 'Unlock' : 'Lock', { 'aria-pressed': String(locked) }, cmd({ locked: !locked })),
    ];
  }

  rename(sh, button) {
    rename(button, sh.name, 'Name', (name) => this.send({ do: 'rename_sheet', sheet: sh.id, name }), () => this.fill(true));
  }

  close() {
    const open = [this.more, this.recipes, this.settings, this.folders].map((win) => win.close());
    return open.some(Boolean);
  }
}
