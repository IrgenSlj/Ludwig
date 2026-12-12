// Buttons and bars, built from the pad's chrome state. Every button sends a command; nothing here decides.

import { icon, GLYPH } from './icons.js';

const SIZES = [
  ['fine', 3],
  ['medium', 5],
  ['bold', 8],
];

const h = (tag, attrs = {}, html = '') => {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else el.setAttribute(k, v);
  }
  el.innerHTML = html;
  return el;
};

export class Chrome {
  /** `send(cmd)` runs a pad command; `io` has `save()` and `open()` for the book file. */
  constructor(root, send, io) {
    this.send = send;
    this.io = io;
    this.el = {
      tray: root.querySelector('#tray'),
      flyout: root.querySelector('#flyout'),
      sheets: root.querySelector('#sheets'),
      zoom: root.querySelector('#zoom'),
      latch: root.querySelector('#latch'),
      toast: root.querySelector('#toast'),
      bar: root.querySelector('#bar'),
    };
    this.open = null; // the group whose flyout shows
    this.state = null;
    this.bar();
    document.addEventListener('pointerdown', (e) => {
      if (this.open && !this.el.flyout.contains(e.target) && !this.el.tray.contains(e.target)) this.closeFlyout();
    });
  }

  bar() {
    const b = this.el.bar;
    b.append(
      (this.undo = h('button', { title: 'Undo (Ctrl Z)', onclick: () => this.send({ do: 'undo' }) }, GLYPH.undo)),
      (this.redo = h('button', { title: 'Redo (Ctrl Shift Z)', onclick: () => this.send({ do: 'redo' }) }, GLYPH.redo)),
      h('span', { class: 'sep' }),
      h('button', { title: 'Home framing', onclick: () => this.send({ do: 'home' }) }, GLYPH.home),
      h('span', { class: 'sep' }),
      (this.lift = h('button', { class: 'text', onclick: () => this.toggleLift() })),
      h('span', { class: 'sep' }),
      h('button', { class: 'text', title: 'Open a sketch file', onclick: () => this.io.open() }, 'Open'),
      h('button', { class: 'text', title: 'Save the sketch file', onclick: () => this.io.save() }, 'Save'),
    );
  }

  toggleLift() {
    const on = this.state.lift === 'press' ? 'double_tap' : 'press';
    this.send({ do: 'lift', on });
  }

  /** Redraws from a chrome state. */
  render(s) {
    this.state = s;
    this.undo.disabled = !s.can_undo;
    this.redo.disabled = !s.can_redo;
    this.lift.textContent = s.lift === 'press' ? 'Lift: one tap' : 'Lift: double tap';
    this.lift.title = 'What stops a pen latched down by a double tap';
    this.tray(s);
    this.sheets(s);
    const pct = Math.round((s.px_per_unit / (96 / 25.4)) * 100);
    this.el.zoom.textContent = s.scale ? `1:${fmt(s.scale)}` : `${pct} %`;
    this.el.latch.classList.toggle('on', s.latched);
    this.el.latch.textContent = s.lift === 'press' ? 'Pen down · tap to lift' : 'Pen down · double tap to lift';
    if (s.notice && s.notice.seq !== this.noticeSeq) {
      this.noticeSeq = s.notice.seq;
      this.toast(s.notice.text);
    }
    if (this.open) this.flyout(s.groups.find((g) => g.id === this.open));
  }

  tray(s) {
    const t = this.el.tray;
    t.replaceChildren();
    for (const g of s.groups) {
      const active = g.id === s.group;
      const entry = g.entries.find((e) => e.id === g.last);
      const btn = h(
        'button',
        {
          class: 'group',
          'aria-pressed': String(active),
          'aria-expanded': String(this.open === g.id),
          title: `${g.name}: ${entry.name}`,
          onclick: () => (active && g.entries.length > 1 ? this.toggleFlyout(g) : this.send({ do: 'pick', tool: g.id })),
        },
        icon(g.last, 26) + `<small>${g.name}</small>` + (g.entries.length > 1 ? '<i></i>' : ''),
      );
      t.append(btn);
    }
    const sizes = h('div', { class: 'sizes', role: 'group', 'aria-label': 'Nib size' });
    for (const [id, d] of SIZES) {
      sizes.append(
        h(
          'button',
          { 'aria-pressed': String(s.style.size === id), title: id, onclick: () => this.send({ do: 'style', size: id }) },
          `<b style="width:${d}px;height:${d}px"></b>`,
        ),
      );
    }
    t.append(sizes);
  }

  toggleFlyout(g) {
    if (this.open === g.id) return this.closeFlyout();
    this.open = g.id;
    this.flyout(g);
    this.render(this.state);
  }

  closeFlyout() {
    this.open = null;
    this.el.flyout.classList.remove('on');
    if (this.state) this.tray(this.state);
  }

  flyout(g) {
    const f = this.el.flyout;
    if (!g) return this.closeFlyout();
    const anchor = this.el.tray.querySelector(`[aria-expanded="true"]`);
    f.replaceChildren(
      ...g.entries.map((e) =>
        h(
          'button',
          {
            'aria-pressed': String(e.id === this.state.tool),
            onclick: () => {
              this.closeFlyout();
              this.send({ do: 'pick', tool: e.id });
            },
          },
          icon(e.id, 24) + `<span>${e.name}</span>`,
        ),
      ),
    );
    if (anchor) f.style.top = `${anchor.getBoundingClientRect().top}px`;
    f.classList.add('on');
  }

  sheets(s) {
    const box = this.el.sheets;
    box.replaceChildren(
      ...s.sheets.map((sh) =>
        h(
          'button',
          {
            class: sh.id === s.sheet ? 'on' : '',
            title: sh.kind === 'trace' ? 'Trace sheet' : 'Paper sheet',
            onclick: () => this.send({ do: 'select', sheet: sh.id }),
          },
          (sh.kind === 'trace' ? '<i class="tr"></i>' : '') + esc(sh.name),
        ),
      ),
      h(
        'button',
        {
          title: 'Lay a trace sheet over the stack',
          onclick: () => this.send({ do: 'new_sheet', kind: 'trace', name: `Trace ${s.sheets.length}` }),
        },
        GLYPH.trace,
      ),
    );
  }

  toast(text) {
    const t = this.el.toast;
    t.textContent = text;
    t.classList.add('on');
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => t.classList.remove('on'), 2400);
  }
}

function fmt(n) {
  return n >= 10 ? String(Math.round(n)) : n.toFixed(1);
}

function esc(s) {
  return s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
}
