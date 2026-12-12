// The tool keys: one round key per group, showing the group's last used tool. A quick tap picks that tool;
// holding the key opens the group's tools as a column of smaller keys beside it, and releasing over one picks
// it. Every pick is a command to the pad; this file only places keys and reads the pointer.

import { h, esc, onPressOutside } from './dom.js';
import { icon } from './icons.js';

const HOLD_MS = 350;

export class Keys {
  /** `tray` holds the group keys, `column` shows a group's tools; `send(cmd)` runs a pad command. */
  constructor(tray, column, send) {
    this.tray = tray;
    this.column = column;
    this.send = send;
    this.keys = new Map(); // group id -> key element
    this.state = null;
    this.open = null; // the group whose column shows
    this.hold = null; // { group, pointer, timer, opened }
    this.unlisten = null;
    column.addEventListener('keydown', (e) => this.columnKey(e));
  }

  render(s) {
    this.state = s;
    const ids = s.groups.map((g) => g.id).join();
    if (ids !== this.ids) this.build(s);
    for (const g of s.groups) {
      const key = this.keys.get(g.id);
      const entry = g.entries.find((e) => e.id === g.last);
      key.setAttribute('aria-pressed', String(g.id === s.group));
      key.setAttribute('aria-expanded', String(this.open === g.id));
      key.setAttribute('aria-label', `${g.name}: ${entry.name}`);
      key.title = `${entry.name} · hold for ${g.name.toLowerCase()} tools`;
      if (key.dataset.shows !== g.last) {
        key.dataset.shows = g.last;
        key.firstChild.innerHTML = icon(g.last, 30);
      }
    }
    if (this.open) this.fill(s.groups.find((g) => g.id === this.open));
  }

  build(s) {
    this.ids = s.groups.map((g) => g.id).join();
    this.keys.clear();
    this.tray.replaceChildren(
      ...s.groups.map((g) => {
        const key = h('button', { class: 'key', 'aria-haspopup': 'true', 'data-group': g.id }, '<span class="face"></span>');
        key.addEventListener('pointerdown', (e) => this.press(e, g.id));
        key.addEventListener('pointermove', (e) => this.drag(e));
        key.addEventListener('pointerup', (e) => this.release(e));
        key.addEventListener('pointercancel', () => this.cancelHold());
        key.addEventListener('contextmenu', (e) => e.preventDefault());
        key.addEventListener('click', (e) => e.detail === 0 && this.pickGroup(g.id)); // keyboard only
        key.addEventListener('keydown', (e) => {
          if (e.key === 'ArrowRight' || e.key === 'ContextMenu') {
            e.preventDefault();
            this.show(g.id, true);
          }
        });
        this.keys.set(g.id, key);
        return key;
      }),
    );
  }

  press(e, group) {
    if (e.button !== 0) return;
    e.preventDefault();
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // The pointer is already gone; the release still arrives on the key.
    }
    this.cancelHold();
    if (this.open && this.open !== group) this.close();
    const timer = setTimeout(() => {
      this.hold.opened = true;
      this.show(group, false);
    }, HOLD_MS);
    this.hold = { group, pointer: e.pointerId, timer, opened: false };
  }

  drag(e) {
    if (!this.hold || e.pointerId !== this.hold.pointer || !this.hold.opened) return;
    const over = this.entryAt(e.clientX, e.clientY);
    for (const b of this.column.children) b.classList.toggle('hot', b === over);
  }

  release(e) {
    const hold = this.hold;
    if (!hold || e.pointerId !== hold.pointer) return;
    this.cancelHold();
    if (!hold.opened) return this.pickGroup(hold.group);
    const over = this.entryAt(e.clientX, e.clientY);
    if (over) this.pickEntry(over.dataset.entry);
    // Released elsewhere: the column stays open for a tap.
  }

  cancelHold() {
    if (this.hold) clearTimeout(this.hold.timer);
    this.hold = null;
  }

  entryAt(x, y) {
    const el = document.elementFromPoint(x, y);
    return el && el.closest('.subkey');
  }

  pickGroup(group) {
    this.close();
    this.send({ do: 'pick', tool: group });
  }

  pickEntry(id) {
    this.close();
    this.send({ do: 'pick', tool: id });
  }

  /** Opens a group's column beside its key; `focus` moves the keyboard into it. */
  show(group, focus) {
    const g = this.state.groups.find((x) => x.id === group);
    if (!g) return;
    this.open = group;
    this.fill(g);
    this.column.classList.add('on');
    this.place(this.keys.get(group));
    this.keys.get(group).setAttribute('aria-expanded', 'true');
    this.unlisten?.();
    this.unlisten = onPressOutside([this.column, this.tray], () => this.close());
    if (focus) (this.column.querySelector('[aria-pressed="true"]') || this.column.firstChild)?.focus();
  }

  fill(g) {
    if (!g) return this.close();
    const shown = [...this.column.children].map((b) => b.dataset.entry).join();
    if (shown !== g.entries.map((e) => e.id).join()) {
      this.column.replaceChildren(
        ...g.entries.map((e) =>
          h(
            'button',
            {
              class: 'subkey',
              'data-entry': e.id,
              'aria-label': e.name,
              onclick: () => this.pickEntry(e.id),
            },
            `<span class="face">${icon(e.id, 22)}</span><span class="name">${esc(e.name)}</span>`,
          ),
        ),
      );
    }
    for (const b of this.column.children) b.setAttribute('aria-pressed', String(b.dataset.entry === this.state.tool));
  }

  /** Centres the column on the key, kept inside the window. */
  place(key) {
    const k = key.getBoundingClientRect();
    const c = this.column.getBoundingClientRect();
    const top = Math.min(Math.max(k.top + k.height / 2 - c.height / 2, 54), innerHeight - c.height - 8);
    this.column.style.left = `${k.right + 14}px`;
    this.column.style.top = `${Math.max(top, 8)}px`;
  }

  close() {
    if (!this.open) return false;
    const key = this.keys.get(this.open);
    this.open = null;
    this.unlisten?.();
    this.unlisten = null;
    this.column.classList.remove('on');
    key?.setAttribute('aria-expanded', 'false');
    if (this.column.contains(document.activeElement)) key?.focus();
    return true;
  }

  columnKey(e) {
    const items = [...this.column.children];
    const i = items.indexOf(document.activeElement);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const n = items.length;
      items[(i + (e.key === 'ArrowDown' ? 1 : n - 1)) % n].focus();
    } else if (e.key === 'Escape' || e.key === 'ArrowLeft') {
      e.preventDefault();
      e.stopPropagation();
      this.close();
    }
  }
}
