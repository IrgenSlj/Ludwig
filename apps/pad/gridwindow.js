// The grid's window (design system, `Grid`; V249), opened from its row among the layers and beside them: every line by its name and how far it
// stands after the one before, those that stand equally far apart in one row; the floors; and how all of it looks. The book
// says the rows (crates/book/src/grid/table.rs); what is typed here is a call of the grid, or of a level.

import { h, esc, rename } from './dom.js';
import { PanelFrame } from './panelframe.js';
import { icon, keyIcon } from './icons.js';
import { actions, choose, field, holds, note, oneOf, reason, typed } from './popup.js';

const LOOKS = [['dash_dot', 'Centre'], ['solid', 'Solid']];
/** `7200` as `7 200`, with a space that does not break. */
const spaced = (n) => String(n).replace(/\B(?=(\d{3})+(?!\d))/g, '\u00a0');
const plain = (text) => text.replace(/\s/g, '').replace(',', '.');
/** What is typed for a distance: `7200`, or how many of it, `7 × 7200`; null where it is neither. */
function distance(text) {
  const [, count, far] = /^(?:(\d+)[x×*])?(\d+(?:\.\d+)?)$/i.exec(plain(text)) ?? [];
  return far === undefined ? null : { count: count && Number(count), far: Number(far) };
}

export class GridWindow {
  /** `side` holds the window; `table(which)` is what the book tells of the grid at hand, or of the `which`th; `why()` is what was last said of a call that was refused. */
  constructor(side, send, table, why) {
    Object.assign(this, { send, table, why, state: null, on: false, tab: 'across', which: 0, spread: new Set(), wrong: null, asks: null, shown: '' });
    this.el = h('div', { id: 'grid', class: 'popup', role: 'group', 'aria-label': 'Grid' });
    document.body.append(this.el);
    this.points = () => {}; // told whose row the pointer is on: the grid, and the names of the lines
    this.over = [];
    this.frame = new PanelFrame(side, this.el, { id: 'grid', name: 'Grid', sign: keyIcon('grid'), toggle: () => this.toggle(), way: 'left' });
    this.el.addEventListener('keydown', (e) => e.stopPropagation()); // a key typed in a field is not a tool's
    // The next field has the focus after the rows are built anew.
    holds(this);
    this.el.addEventListener('blur', (e) => (this.next = this.stops().indexOf(e.relatedTarget)), true);
    this.el.addEventListener('focusin', () => (this.next = -1));
  }

  stops() {
    return [...this.el.querySelectorAll('input, select, button')];
  }

  toggle() {
    if (this.frame.bring()) return;
    this.on = !this.on;
    if (this.state) this.render(this.state);
  }

  render(s) {
    this.state = s;
    const at = s.status.grid ?? null;
    if (at !== this.at) this.which = 0; // the one that is chosen on the drawing
    this.at = at;
    if (this.on) this.fill();
    else this.shown = '';
    this.frame.show(this.on);
  }

  fill(anew = false) {
    if (!this.on) return;
    if (this.held) return void (this.shown = '');
    const t = this.table(this.which);
    const now = JSON.stringify([t, this.tab]);
    if (now === this.shown && !anew) return;
    // What is typed is not taken away under the person's hand.
    if (!anew && this.el.contains(document.activeElement) && document.activeElement.matches('input')) return;
    this.shown = now;
    this.t = t;
    const some = t.grids.length > 0;
    const floors = this.tab === 'floors';
    this.frame.sub.textContent = floors ? `${t.floors.length} floor${t.floors.length === 1 ? '' : 's'}` : some ? `${t.across.count} × ${t.up.count}` : '';
    const { rows, last } = this.frame;
    const { scrollTop } = rows;
    const body = { floors: () => this.floors(t), look: () => this.look(t) }[this.tab] ?? (() => this.sides(t));
    const none = () => [note('There is no grid yet.'), note('Lines help walls and posts to stand in place.')];
    rows.replaceChildren(...[this.tabs(t), some && t.grids.length > 1 && !floors && this.several(t), ...(some || floors ? body() : none())].filter(Boolean));
    last.replaceChildren(...this.foot(t, some, floors));
    rows.scrollTop = scrollTop;
    this.lit(this.over);
    if (this.next >= 0) this.stops()[this.next]?.focus();
  }

  /** Lights the rows of these lines: they stand out on the drawing. */
  lit(lines) {
    this.over = lines;
    for (const row of this.el.querySelectorAll('.grid-line')) {
      const own = row.dataset.lines?.split('\n') ?? [];
      row.classList.toggle('lit', lines.some((line) => line.grid === this.t.id && own.includes(line.name)));
    }
  }

  /** The pointer on this row has its lines stand out on the drawing. */
  watch(row, lines) {
    row.dataset.lines = lines.join('\n');
    row.addEventListener('pointerenter', (e) => e.pointerType !== 'touch' && !e.buttons && this.points(this.t.id, lines));
    row.addEventListener('pointerleave', (e) => e.pointerType !== 'touch' && this.points(this.t.id, []));
  }

  tabs(t) {
    const ends = (side, name) => (side?.ends ? [...new Set(side.ends)].join('–') : name);
    const lines = this.tab === 'across' || this.tab === 'up';
    const all = [['across', ends(t.across, 'Lines')], ['up', ends(t.up, 'Letters')], ['lines', 'Lines'], ['floors', 'Floors'], ['look', 'Look']];
    const row = oneOf('', all.filter(([id]) => t.grids.length || id === 'floors' || id === 'across').map(([value, text]) => (
      { value, text, pressed: value === this.tab || (value === 'lines' && lines), cls: { across: 'slim', up: 'slim', lines: 'broad' }[value] }
    )), (tab) => {
      Object.assign(this, { tab: tab === 'lines' ? 'across' : tab, wrong: null, asks: null });
      this.fill();
    });
    row.setAttribute('aria-label', 'What it shows');
    row.classList.add('tabs');
    return row;
  }

  several(t) {
    const row = h('label', { class: 'field' }, '<span>Grid</span>');
    row.append(choose('Which grid', t.grids.map((name, i) => [i + 1, name]), t.grids.indexOf(t.name) + 1, (n) => ((this.which = Number(n)), this.fill())));
    return row;
  }

  /** The numbers and the letters: one of them, or side by side where the window is wide. */
  sides(t) {
    const both = h('div', { class: 'sides' });
    for (const side of ['across', 'up']) {
      const el = h('div', { class: `side${side === this.tab ? ' at' : ''}`, role: 'group', 'aria-label': side === 'up' ? 'Letters' : 'Numbers' });
      el.append(note('From the line before'), ...t[side].runs.flatMap((r) => this.run(r, t)));
      both.append(el);
    }
    return [both];
  }

  /** One line, or the row of those that stand equally far apart, and under it each of them where it is spread. */
  run(r, t) {
    if (r.lines.length === 1) return [this.line(r.lines[0], r, t)];
    const [from, to] = [r.lines[0], r.lines.at(-1)];
    const open = this.spread.has(from);
    const all = this.row(`${from}–${to}`, `${r.lines.length} × ${spaced(r.far)}`, { grid_line: `${from}-${to}` }, r, t);
    const name = h('button', { class: 'named', 'aria-expanded': String(open), onclick: () => this.open(from, !open) }, `${esc(`${from}–${to}`)}<i>${open ? '▾' : '▸'}</i>`);
    all.querySelector('.grid-line').prepend(name);
    this.watch(all.querySelector('.grid-line'), r.lines);
    return [all, ...(open ? r.lines.map((line) => this.line(line, r, t, true)) : [])];
  }

  /** Spreads the row that begins with `from`, or folds it again. */
  open(from, on) {
    this.spread[on ? 'add' : 'delete'](from);
    this.fresh = on ? from : null;
    this.fill(true);
    this.fresh = null;
  }

  line(line, r, t, inside = false) {
    const held = Boolean(r.held?.includes(line));
    const row = this.row(line, spaced(r.far), { grid_line: line }, r, t, held);
    const el = row.querySelector('.grid-line');
    this.watch(el, [line]);
    el.classList.toggle('inside', inside);
    el.classList.toggle('fresh', inside && this.fresh === r.lines[0]);
    const name = h('button', { class: 'named', title: `Line ${line}: press to rename`, onclick: () => rename(name, line, `Name of line ${line}`, (to) => this.set({ grid_line: line, rename: to }), () => this.fill(true)) }, esc(line));
    el.prepend(name);
    el.append(
      h('button', { class: 'ib', 'aria-pressed': String(held), title: held ? 'Locked where it is: free it' : 'Lock it where it is', 'aria-label': `Lock line ${line}`, onclick: () => this.set({ grid_line: line, held: !held }) }, icon('lock', 16)),
      h('button', { class: 'ib', title: 'Remove it: the others stay', 'aria-label': `Remove line ${line}`, onclick: () => this.set({ grid_line: line, remove: true, ...this.order(t) }) }, icon('close', 14)),
    );
    return row;
  }

  /** Names close up where the lines were named as they stand. */
  order(t) {
    return t.in_order ? { in_order: true } : {};
  }

  row(name, said, to, r, t, held = false) {
    const wrong = this.wrong?.name === name ? this.wrong : null;
    const input = typed({ value: wrong?.value ?? said, label: `${name}, mm ${r.first ? 'from the corner' : 'from the line before'}` }, (text) => {
      if (!text || text === said) return;
      if (r.first) {
        const stands = Number(plain(text));
        return Number.isFinite(stands) ? this.set({ ...to, stands }, name, text) : this.refuse(name, text, `Not a distance. Try ${said}.`);
      }
      const d = distance(text);
      if (!d) return this.refuse(name, text, 'Not a distance. Try 7200 or 3 × 7200.');
      if (!d.far || d.count === 0) return this.refuse(name, text, `Two lines cannot lie on each other. Try ${r.far}.`);
      this.set({ ...to, after: d.count ? `${d.count}x${d.far}` : d.far, ...(d.count ? this.order(t) : {}) }, name, text);
    });
    input.readOnly = held;
    const box = h('div', { class: `field grid-line${held ? ' held' : ''}${wrong ? ' wrong' : ''}`, role: 'group', 'aria-label': `Line ${name}` });
    box.append(input, h('small', {}, 'mm'));
    return this.said(box, wrong);
  }

  /** A row with why what was typed in it was refused, under it. */
  said(box, wrong) {
    const all = h('div', { class: 'why' });
    all.append(box);
    if (wrong) {
      box.querySelector('input:not([readonly])')?.setAttribute('aria-invalid', 'true');
      all.append(h('p', { class: 'note', role: 'alert' }, esc(wrong.why)));
    }
    return all;
  }

  floors(t) {
    const rows = t.floors.map((f, i) => {
      const call = (more) => this.call('level', { name: f.name, ...more });
      const top = f.storey === null;
      const wrong = this.wrong?.name === `floor ${f.name}` ? this.wrong : null;
      const box = h('div', { class: `field floor${wrong ? ' wrong' : ''}`, role: 'group', 'aria-label': `Floor ${f.name}` });
      // The highest has none over it: what is typed there says where it lies.
      const label = top ? `${f.name}: ${f.level} mm over zero` : `${f.name}, mm up to ${t.floors[i - 1].name}`;
      box.append(
        h('b', {}, String(f.number)),
        typed({ value: f.name, label: `Name of floor ${f.number}` }, (v) => v && v !== f.name && call({ rename: v })),
        typed({ value: wrong?.value ?? (top ? '' : spaced(f.storey)), hint: '–', label }, (v) => {
          if (!v || v === spaced(f.storey ?? '')) return;
          const n = Number(plain(v));
          if (!Number.isFinite(n)) return this.refuse(`floor ${f.name}`, v, 'Not a height. Try 3000.');
          this.call('level', { name: f.name, [top ? 'level' : 'storey']: n }, `floor ${f.name}`, v);
        }),
        h('button', { class: 'ib', title: `Remove floor ${f.name}`, 'aria-label': `Remove floor ${f.name}`, onclick: () => call({ remove: true }) }, icon('close', 14)),
      );
      return this.said(box, wrong);
    });
    return [note(t.floors.length ? 'Name, and height to the next' : 'There is no floor yet.'), ...rows];
  }

  look(t) {
    const of = (name, value, unit, given) => {
      const wrong = this.wrong?.name === name ? this.wrong : null;
      const box = field(name, { value: wrong?.value ?? value }, (v) => {
        if (!v || v === value) return;
        const to = given(v);
        if (typeof to === 'string') this.refuse(name, v, to);
        else this.set(to, name, v);
      });
      box.classList.toggle('wrong', Boolean(wrong));
      box.append(h('small', {}, unit));
      return this.said(box, wrong);
    };
    const number = (v) => (Number.isFinite(Number(plain(v))) ? Number(plain(v)) : v);
    return [
      oneOf('Look', LOOKS.map(([value, text]) => ({ value, text, pressed: value === t.dash })), (dash) => this.set({ dash })),
      of('Text', String(t.text), 'mm', (v) => ({ name_height: number(v) })),
      this.clear(t, of),
      of('Corner', t.corner.join(', '), 'mm', (v) => ({ corner: v.split(/[\s,;]+/).map(Number) })),
      of('Turn', String(t.turned), '°', (v) => ({ turned: number(v) })),
      ...this.whole(t),
    ];
  }

  /** How far the lines go past what is built, in m: by itself, as far everywhere, or on the left, on the right, below and above. */
  clear(t, of) {
    const metres = (mm) => String(mm / 1000);
    const all = t.clear && (new Set(t.clear).size === 1 ? t.clear.slice(0, 1) : t.clear);
    const now = all ? all.map(metres).join(', ') : t.past === null ? 'Auto' : `${t.past} mm on paper`;
    const row = of('Clear', now, all ? 'm' : '', (v) => {
      const far = v.split(/[\s;]+|,\s+/).filter(Boolean).map((n) => Math.round(Number(plain(n)) * 1e6) / 1000);
      if (/^auto$/i.test(v)) return { run_clear: 'auto' };
      return far.every(Number.isFinite) && [1, 4].includes(far.length) ? { run_clear: far.length === 1 ? far[0] : far } : 'Not a distance in m. Try 10, or Auto.';
    });
    row.title = 'How far the lines go past what is built, in m: Auto, one distance, or four: left, right, below, above';
    return row;
  }

  /** What is done with all of it. It goes only after a yes: much stands on it. */
  whole(t) {
    const ask = (asks) => ((this.asks = asks), this.fill(true));
    const name = t.grids.length > 1 ? t.name : 'the grid';
    if (!this.asks) {
      return [actions([
        ...(t.in_order ? [] : [{ text: 'Name in order', title: 'Name the lines anew as they stand: 1, 2, 3 across and A, B, C up', run: () => this.set({ in_order: true }) }]),
        { text: 'Explode', title: `Turn ${name} into plain lines: asks first`, run: () => ask('explode') },
        { text: 'Delete', title: `Delete ${name}: asks first`, run: () => ask('delete') },
      ])];
    }
    const apart = this.asks === 'explode';
    const what = apart ? `Explode ${name}? Every plan keeps its lines and names as plain ones, a group on each.` : `Delete ${name}?`;
    return [
      h('p', { class: 'note', role: 'alert' }, esc(`${what} What stands on it stays where it is, but no longer goes along with its lines. Undo brings it back.`)),
      actions([
        { text: 'Keep it', run: () => ask(null) },
        { text: apart ? 'Yes, explode' : 'Yes, delete', cls: 'yes', run: () => ((this.asks = null), apart ? this.call('take_apart', { grid: t.name }) : this.set({ remove: true })) },
      ]),
    ];
  }

  foot(t, some, floors) {
    const press = (text, run, more = {}) => h('button', { onclick: run, ...more }, text);
    if (floors) {
      const free = () => {
        let n = t.floors.length;
        while (t.floors.some((f) => f.name === `Floor ${n}`)) n++;
        return `Floor ${n}`;
      };
      return [press('Add floor', () => this.call('level', { name: free(), level: t.next }), { class: 'does' })];
    }
    if (!some) return [press('Make a grid', () => this.send({ do: 'run', id: 'grid' }), { class: 'does' })];
    const side = this.tab === 'up' ? 'up' : 'across';
    const far = t[side].runs.findLast((r) => !r.first)?.far;
    return [
      press('Shown', () => this.call('layer', { layer: 'Grid', hidden: !t.hidden }), { 'aria-pressed': String(!t.hidden), title: 'Whether the drawing shows the grid; hidden, it stays' }),
      press('Lock all', () => this.set({ held: !t.held }), { 'aria-pressed': String(t.held), title: 'No line can be moved' }),
      press('Add line', () => this.set({ row: side, after: far ?? 6000 }), { class: 'does', disabled: t.held ? '' : null, title: 'One more after the last, as far as that one stands' }),
    ];
  }

  refuse(name, value, why) {
    this.wrong = { name, value, why };
    this.fill(true);
  }

  set(more, name, value) {
    this.call('grid', this.t.grids.length > 1 ? { grid: this.t.name, ...more } : more, name, value);
  }

  /** One step. What was refused stays in its field, with the reason under it. */
  call(id, args, name, value) {
    this.wrong = null;
    const took = this.send({ do: 'row', id, sheet: this.state.sheet, args });
    if (!took && name) this.wrong = { name, value, why: reason(this.why()) };
    this.fill(true);
  }
}
