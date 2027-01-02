// The window of the scenes (4.4, V368) and its key, under the one of the materials: the views of 3D that a person kept, each with a
// small picture, in the order of the show. A tap goes there. A view that was moved is no scene any more, until Save or a
// new name keeps it: so keeping is one step to undo, and moving is none. While the pad presents, the arrow keys go
// from one to the next. They lie in folders (folders.js), all of one beside each other. A scene can be a walk (walks.js): then it goes
// along. The pad says their names (crates/sketchbook/src/pad/scenes.rs) and the row `view` changes them.

import { h, esc, rename } from './dom.js';
import { Drag } from './drag.js';
import { Folders, inFolders } from './folders.js';
import { icon, keyIcon } from './icons.js';
import { key } from './keys.js';
import { PanelFrame } from './panelframe.js';
import { actions, holds, note, typed } from './popup.js';
import { inSpace } from './setup.js';
import { walkFields, warns } from './walks.js';

const TITLE = 'Scenes (V, Ctrl 6)';
/** The pictures wait so long after the model changed, ms. */
const SETTLES = 300;
/** What a key does in the show, as `chord` writes it: so many scenes on. */
const STEPS = { arrowright: 1, arrowdown: 1, pagedown: 1, ' ': 1, arrowleft: -1, arrowup: -1, pageup: -1 };

/** Keeps the view `at` as it stands, as a new scene or as the one of that name; false where the pad refuses. */
export function keepScene({ solids, s, row }, at, name) {
  solids.eye = at;
  const without = (solids.camera(at)?.without ?? []).map((id) => s.layers?.list.find((l) => l.id === id)?.name).filter(Boolean);
  if (!row({ kept: name, stand: solids.stands(), dress: at.dress, without })) return false;
  delete at.place;
  delete at.turned;
  at.kept = at.scene = at.stood = name;
  return true;
}

/** Has `button` ask for the name of a new one, with a free one already typed: `as(name)` gets it, `done()` comes after either way. */
export function askName(button, names, as, done, kind = 'View') {
  let n = 1;
  while (names.some((name) => name.toLowerCase() === `${kind} ${n}`.toLowerCase())) n++;
  const at = button.parentElement;
  rename(button, '', `Name of the ${kind.toLowerCase()}`, as, done);
  const input = at.querySelector('input');
  input.value = `${kind} ${n}`;
  input.select();
}

/** The scene `by` places on from the one that stands, which the ends of the list hold; from none it is the first. */
export function beside(names, now, by) {
  const on = names.indexOf(now);
  return names[on < 0 ? 0 : Math.max(0, Math.min(names.length - 1, on + by))];
}

export class Scenes {
  /** `side` holds the window; `send(cmd)` runs a pad command; `views()` are the parts of the page's window (windows.js). */
  constructor(side, send, views) {
    Object.assign(this, { send, views, names: null, all: [], line: undefined, told: new Map(), presenting: false, shown: '', opened: null, turn: 0, due: 0 });
    this.key = key(false, { id: 'scenes-key', title: TITLE, 'aria-label': TITLE, 'aria-controls': 'scenes', onclick: () => this.toggle() }, keyIcon('scenes'));
    this.el = h('div', { id: 'scenes', class: 'panel', role: 'dialog', 'aria-label': 'Scenes' });
    document.body.append(this.key, this.el);
    this.frame = new PanelFrame(side, this.el, {
      id: 'scenes', name: 'Scenes', sign: keyIcon('scenes'), key: this.key, toggle: () => this.toggle(), thirds: 2, busy: () => this.drag.moves,
      at: () => 3, // over the one of Assist
    });
    holds(this);
    this.drag = new Drag(this.frame.rows, {
      take: (el) => el.closest('.one')?.closest('[data-is]'), over: (...at) => this.over(...at), drop: (now) => this.drop(now.row.dataset.is, now.onto), off: () => this.fill(),
    });
    const all = () => this.all.map(({ name, folder }) => ({ id: name, folder }));
    this.folders = new Folders('scene-folder', { el: this.el, of: 'scenes', all, id: (row) => row?.dataset.is, hand: () => this.opened ?? this.names?.find((name) => name === this.at.kept), fill: () => this.fill(true) }, send);
    this.frame.head.insertBefore(this.folders.key, this.frame.pin);
    this.el.addEventListener('keydown', (e) => this.pressed(e));
    this.foot();
  }

  toggle() {
    if (!this.frame.bring()) this.send({ do: 'run', id: 'view' });
  }

  /** The view of 3D a tap is for: the one last touched, or another in sight; without one, the drawing makes way. */
  get at() {
    const { now, solids, worked } = this.views();
    return now.parts.find((p) => p === solids.eye && inSpace(p)) ?? now.parts.find(inSpace) ?? worked;
  }

  foot() {
    this.keeps = h('button', { class: 'does', title: 'Keep the view as it stands, as a new scene', onclick: () => this.keep() }, '+ View');
    this.shows = h('button', { class: 'does', title: 'Show them full screen: the arrow keys go from one to the next, Escape ends it', onclick: () => this.show() }, 'Show');
    this.goes = h('button', { class: 'does', onclick: () => this.along() }, '+ Walk');
    this.frame.last.replaceChildren(this.keeps, this.goes, h('span', { class: 'f-about' }), this.shows);
  }

  pressed(e) {
    if (e.target.matches('input')) return e.stopPropagation(); // a key typed in a field is not a tool's
    const name = e.target.closest('.one')?.closest('[data-is]').dataset.is;
    const by = e.altKey && { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (name === undefined || !by) return;
    e.preventDefault();
    e.stopPropagation();
    this.move(name, by);
  }

  row(args) {
    return this.views().row(args);
  }

  go(name) {
    this.views().show(this.at, { kept: name });
  }

  keep() {
    askName(this.keeps, this.names, (name) => this.save(name), () => (this.foot(), this.fill()));
  }

  /** The scenes a walk can go through. */
  get still() {
    return this.all.filter((one) => one.still).map((one) => one.name);
  }

  /** Makes a walk along the line that is picked, or else through the views as they stand in the list, and goes it. */
  along() {
    const { line, still, at } = this;
    const as = (name) => {
      if (!this.row({ kept: name, walk: line ? { line } : { through: still }, dress: at.dress })) return;
      this.opened = name;
      this.fresh = name;
    };
    askName(this.goes, this.names, as, () => (this.foot(), this.fill()), 'Walk');
  }

  save(name) {
    const windows = this.views();
    if (keepScene(windows, this.at, name)) windows.keep();
  }

  called(name, to) {
    if (!to || to === name || !this.row({ kept: name, name: to })) return;
    const windows = this.views();
    for (const p of [...windows.now.parts, ...(windows.last?.parts ?? [])]) {
      if (p.kept === name) p.kept = p.stood = to;
      if (p.scene === name) p.scene = to;
    }
    if (this.opened === name) this.opened = to;
    windows.keep();
  }

  /** Puts it at the `nth` place, from 1. */
  put(name, nth) {
    this.row({ kept: name, nth });
  }

  move(name, by) {
    const nth = this.names.indexOf(name) + 1 + by;
    if (nth < 1 || nth > this.names.length) return;
    this.put(name, nth);
    this.frame.rows.querySelector(`[data-is="${CSS.escape(name)}"] .one`)?.focus();
  }

  /** The one that is dragged takes the place of the one it is let go on, in the folder of that one; on a folder it goes in, last of
   * all, and beside everything it comes out. */
  over(now, el) {
    const row = el?.closest?.('#scenes :is([data-is],[data-folder])');
    const name = now.row.dataset.is;
    const of = (id) => this.all.find((one) => one.name === id)?.folder ?? null;
    const nth = this.names.indexOf(row?.dataset.is) + 1;
    const folder = row?.dataset.folder ?? of(row?.dataset.is);
    if (nth) now.onto = row !== now.row ? { nth, folder } : undefined;
    else now.onto = folder !== of(name) ? { folder } : undefined;
    this.drag.lands(row ?? this.frame.rows.lastElementChild);
    row?.classList.toggle('above', this.names.indexOf(name) >= nth && nth > 0);
  }

  drop(name, { nth, folder }) {
    if (nth) this.row({ kept: name, nth, folder: folder ?? '' });
    else this.folders.drop(name, { folder });
  }

  /** Begins the show, at the scene in sight or the first. */
  show() {
    const { at, names } = this;
    this.go(names.find((name) => name === (at.kept ?? at.scene)) ?? names[0]);
    if (!this.presenting) this.send({ do: 'run', id: 'present' });
  }

  /** In the show a key goes to the scene before or the next, from the one last gone to; whether this one does. */
  steps(chord) {
    const by = this.presenting && STEPS[chord];
    const { at } = this;
    const names = by && inSpace(at) ? this.views().keptNames() : [];
    if (!names.length) return false;
    const to = beside(names, at.kept ?? at.scene, by);
    if (to !== at.kept) this.go(to);
    return true;
  }

  render(s) {
    this.key.disabled = s.modes.some((m) => m.on && m.id === 'sketch'); // a sketch has no 3D
    this.all = s.scenes?.all ?? [];
    this.line = s.scenes?.line;
    this.names = s.scenes ? this.all.map((one) => one.name) : null;
    this.presenting = s.presenting;
    if (!this.names) Object.assign(this, { shown: '', opened: null });
    this.frame.show(Boolean(this.names));
    this.fill();
  }

  /** 3D read the book again: the pictures are painted anew once it rests. */
  came() {
    clearTimeout(this.due);
    if (this.names) this.due = setTimeout(() => (this.turn++, this.told.clear(), this.fill(), this.first()), SETTLES);
  }

  /** A walk that was just made is gone once, when 3D has it. */
  first() {
    const { fresh } = this;
    delete this.fresh;
    if (this.names?.includes(fresh) && inSpace(this.at)) this.go(fresh);
  }

  fill(anew = false) {
    const { names, at } = this;
    if (!names || !at || this.held || this.drag.moves) return;
    const seen = this.views().solids.on;
    const now = JSON.stringify([this.all, this.line, at.kept, at.scene, inSpace(at), seen, this.opened, this.turn]);
    if (!anew && now === this.shown) return;
    this.shown = now;
    const { rows, sub } = this.frame;
    const { scrollTop } = rows;
    const on = document.activeElement?.closest?.('#scenes .one')?.closest('[data-is]').dataset.is;
    sub.textContent = names.length ? String(names.length) : '';
    this.keeps.disabled = !(seen && inSpace(at));
    this.shows.disabled = !names.length;
    this.folders.able();
    this.goes.disabled = !this.line && this.still.length < 2;
    this.goes.title = this.line ? 'A walk along the line that is picked' : this.goes.disabled ? 'A walk goes along a line: pick one of a plan, or keep two views in perspective' : 'A walk through the views, in their order';
    const row = ({ id }) => this.one(id, names.indexOf(id), at, seen);
    const listed = inFolders(this.folders.list.all()).flatMap(({ folder, held }) => (folder ? this.folders.rows(folder, held, [], row) : held.map(row)));
    if (names.length) rows.replaceChildren(...listed);
    else rows.replaceChildren(note('Nothing is kept yet.'), note('Look at the model in 3D, and keep the view.'));
    rows.scrollTop = scrollTop;
    if (on) rows.querySelector(`[data-is="${CSS.escape(on)}"] .one`)?.focus({ preventScroll: true }); // else the list goes back to the one last touched
  }

  one(name, i, at, seen) {
    const box = h('div', { 'data-is': name });
    const row = h('div', { class: 'both' });
    const held = at.kept === name;
    const { walk } = this.all[i];
    const told = walk && this.tells(name);
    const go = h('button', { class: 'one', title: `Go to ${name}; drag it to sort`, 'aria-pressed': String(held), onclick: (e) => this.folders.picks(e, name) || this.go(name) }, `<b>${i + 1}</b><span>${esc(name)}</span>${told?.seconds ? `<small>${Math.round(told.seconds)} s</small>` : ''}`);
    if (seen) {
      const picture = h('canvas');
      go.prepend(picture);
      this.views().solids.portrait(picture, name);
    }
    row.append(go);
    box.classList.toggle('picked', this.folders.picked.has(name));
    if (!held && !walk && at.scene === name) row.append(h('button', { class: 'does', title: `${name} is from now on as the view stands`, onclick: () => this.save(name) }, 'Save'));
    const open = this.opened === name;
    const says = `Change ${name}`;
    row.append(h('button', { class: 'ib', title: says, 'aria-label': says, 'aria-expanded': String(open), onclick: () => ((this.opened = open ? null : name), this.fill()) }, icon('settings', 14)));
    box.append(row);
    const wrong = walk && warns(walk, told);
    if (wrong) box.append(wrong);
    if (open) box.append(this.change(name, i));
    return box;
  }

  /** What 3D says of a walk, asked once for each change of the model. */
  tells(name) {
    if (!this.told.get(name)) this.told.set(name, this.views().solids.walk(name));
    return this.told.get(name);
  }

  /** What can be changed of it: how it goes along, its name, its place, and whether it is there. */
  change(name, i) {
    const box = h('div', { class: 'change', role: 'group', 'aria-label': name });
    const named = h('label', { class: 'field' }, '<span>Name</span>');
    named.append(typed({ value: name, label: 'Name' }, (to) => this.called(name, to)));
    const { walk, folder } = this.all[i];
    box.append(named, ...(walk ? walkFields(walk, this.still, (walk) => this.row({ kept: name, walk })) : []), actions([
      { text: 'Up', title: 'Earlier in the show (Alt and the arrow up)', disabled: i === 0, run: () => this.move(name, -1) },
      { text: 'Down', title: 'Later in the show (Alt and the arrow down)', disabled: i === this.names.length - 1, run: () => this.move(name, 1) },
      ...(folder ? [{ text: 'Take out', title: `Out of ${folder}`, run: () => this.folders.does([name], { folder: null }) }] : []),
      { text: 'Remove', title: `Remove ${name}`, danger: true, run: () => this.row({ kept: name, remove: true }) },
    ]));
    return box;
  }
}
