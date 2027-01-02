// The folders in the lists of sketches, drawings and scenes (V545), by the same hand as the systems of the layers (layerlist.js). A folder is a
// name on what lies in it: it stands where its first row stands, and goes with its last. A row dragged onto a folder goes in it, onto
// another row it makes a folder of both, and anywhere else it comes out. What is done to a folder is done to all in it, one step to
// undo (crates/sketchbook/src/pad/folders.rs). Whether one is folded is the page's, and not the project's.

import { h, esc, rename } from './dom.js';
import { icon } from './icons.js';
import { Popup, actions, note } from './popup.js';

/** Rows `{ id, folder }` as they are listed: a folder where the first of it stands, with all of it. */
export function inFolders(all) {
  const rows = [];
  for (const one of all) {
    const folder = one.folder && rows.find((r) => r.folder === one.folder);
    if (folder) folder.held.push(one);
    else rows.push({ folder: one.folder, held: [one] });
  }
  return rows;
}

export class Folders {
  /** `list` has `el`, its window; `all()`, its rows `{ id, folder }` in their order; `of`, `sheets` or `scenes`, as the pad has them;
   * `hand()`, the id of the row in hand, if one is; and `fill()`. `key` makes a folder, in the window's title. `send(cmd)` runs a pad
   * command and says whether the pad took it. */
  constructor(id, list, send) {
    Object.assign(this, { list, send, folded: new Set(), picked: new Set(), naming: null });
    const title = 'New folder of the one in hand; with Ctrl, Cmd or Shift more are picked first. A row is dragged in and out';
    this.key = h('button', { class: 'ib new-folder', title, 'aria-label': 'New folder', onclick: () => this.make(list.hand()) }, icon('folder', 14));
    this.more = new Popup(id, 'Folder');
    this.more.el.addEventListener('keydown', (e) => e.stopPropagation());
  }

  does(ids, change) {
    return this.send({ do: 'together', [this.list.of]: ids, ...change });
  }

  held(name) {
    return this.list.all().filter((one) => one.folder === name).map((one) => one.id);
  }

  /** The folder of `name` and, where it is open, the rows of what lies in it. `states` are its eye and its lock, if it has them. */
  rows(name, held, states, row) {
    const open = !this.folded.has(name);
    const el = h('div', { class: 'folder', role: 'group', 'aria-label': `Folder ${name}`, 'data-folder': name });
    const fold = () => (this.folded[open ? 'add' : 'delete'](name), this.list.fill());
    const key = h('button', { class: 'name', 'aria-expanded': String(open), title: open ? 'Fold it' : 'Unfold it', onclick: fold }, `<i>${open ? '▾' : '▸'}</i><span>${esc(name)}</span><small>${held.length}</small>`);
    const more = h('button', { class: 'ib more', title: `Name ${name}, take it apart or remove it`, 'aria-label': `More of ${name}`, 'aria-haspopup': 'dialog', onclick: () => this.settings(more, name) }, '…');
    el.append(key, more, ...states);
    if (this.naming === name) queueMicrotask(() => key.isConnected && this.name(key, name));
    const inside = open ? held.map(row) : [];
    for (const r of inside.flat()) r.classList.add('inside');
    return [el, ...inside];
  }

  /** Has it typed where it stands. */
  name(key, name) {
    this.naming = null;
    rename(key, name, 'Name of the folder', (to) => this.call(name, to), () => this.list.fill());
  }

  /** Gives it another name; one that another has puts both in one. */
  call(name, to) {
    if (this.folded.delete(name)) this.folded.add(to);
    this.does(this.held(name), { folder: to });
  }

  settings(anchor, name) {
    let asks = false;
    const shut = (does) => () => (this.more.close(), does());
    this.more.show(anchor, () => name, () => {
      const ids = this.held(name);
      if (!ids.length) return null;
      if (asks) {
        return [note(`All ${ids.length} in it go too. Undo brings them back.`), actions([
          { text: 'Keep', run: () => ((asks = false), this.more.fill()) },
          { text: 'Remove all', danger: true, run: shut(() => this.does(ids, { delete: true })) },
        ])];
      }
      const fixed = this.list.all().some((one) => one.folder === name && one.fixed);
      return [actions([
        { text: 'Rename', run: shut(() => ((this.naming = name), this.list.fill())) },
        { text: 'Take apart', title: 'What lies in it stays, each on its own', run: shut(() => this.does(ids, { folder: null })) },
        { text: 'Remove', icon: 'remove', danger: true, disabled: fixed, title: fixed ? 'A view that every project has lies in it' : 'The folder and all in it: asks first', run: () => ((asks = true), this.more.fill()) },
      ])];
    }, [this.list.el]);
  }

  /** A press on the name of a row with Ctrl, Cmd or Shift picks it too, for a folder; whether this one did. */
  picks(e, id) {
    if (!(e.ctrlKey || e.metaKey || e.shiftKey)) {
      this.picked.clear();
      return false;
    }
    const ids = this.list.all().map((one) => one.id);
    const from = ids.indexOf([...this.picked].at(-1));
    if (e.shiftKey && from >= 0) {
      const to = ids.indexOf(id);
      for (const one of ids.slice(Math.min(from, to), Math.max(from, to) + 1)) this.picked.add(one);
    } else if (!this.picked.delete(id)) this.picked.add(id);
    this.list.fill();
    return true;
  }

  /** What a hand on the row `id` holds: all that are picked, if it is one of them. */
  hand(id) {
    return this.picked.has(id) ? this.list.all().map((one) => one.id).filter((one) => this.picked.has(one)) : [id];
  }

  /** Whether the key has something to put in one. */
  able() {
    this.key.disabled = !this.picked.size && this.list.hand() === undefined;
  }

  /** A new folder of what is picked, or else of `id`; its name is typed at once. */
  make(id) {
    const ids = this.picked.size ? this.hand([...this.picked][0]) : [id];
    this.both(ids);
  }

  both(ids) {
    const used = this.list.all().map((one) => one.folder?.toLowerCase());
    let n = 1;
    while (used.includes(`folder ${n}`)) n++;
    this.naming = `Folder ${n}`;
    this.picked.clear();
    if (!this.does(ids, { folder: this.naming })) this.naming = null;
    this.list.fill();
  }

  /** Where the row `id` that is dragged would land on `row`: in a folder, with another to make one, or in none. */
  over(now, id, row) {
    const all = this.list.all();
    const find = (one) => all.find((of) => of.id === one);
    const on = row?.dataset.folder ?? find(this.list.id(row))?.folder ?? null;
    const other = on === null ? find(this.list.id(row))?.id : undefined;
    const ids = this.hand(id);
    if (other !== undefined) now.onto = ids.includes(other) ? undefined : { with: other };
    else now.onto = ids.every((one) => (find(one)?.folder ?? null) === on) ? undefined : { folder: on };
  }

  drop(id, { with: other, folder }) {
    const ids = this.hand(id);
    if (other !== undefined) return this.both([other, ...ids]);
    this.picked.clear();
    if (folder) this.folded.delete(folder);
    this.does(ids, { folder });
  }

  close() {
    return this.more.close();
  }
}
