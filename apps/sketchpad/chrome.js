// The chrome, drawn from the pad's chrome state: one rail of round keys on the left (tools, what they draw with,
// then undo, redo, the notebook, the book and the zoom), the column and panels they open, the hint beside the
// active tool, the note field and the toast. Every key sends a command; nothing here decides.

import { esc } from './dom.js';
import { icon } from './icons.js';
import { key, bind, Column } from './keys.js';
import { Tools } from './tools.js';
import { Values } from './values.js';
import { Notebook } from './notebook.js';
import { Book } from './book.js';
import { Writer } from './writer.js';

const ZOOM = [
  ['zoom_in', 'Zoom in', { do: 'zoom', k: 1.25 }],
  ['zoom_out', 'Zoom out', { do: 'zoom', k: 0.8 }],
  ['home', 'Home framing (Ctrl 0)', { do: 'home' }],
];

export class Chrome {
  /** `send(cmd)` runs a pad command and says whether the pad took it; `pad.book()` gives the book's text. */
  constructor(root, send, pad) {
    const $ = (sel) => root.querySelector(sel);
    this.send = send;
    this.el = { rail: $('#rail'), hint: $('#hint'), toastBox: $('#toast') };
    this.column = new Column($('#column'));
    this.tools = new Tools($('#tools'), this.column, send);
    this.values = new Values($('#values'), this.column, send);
    this.notebook = new Notebook($('#notebook'), send);
    this.book = new Book($('#book'), pad, send, (t) => this.toast(t));
    this.writer = new Writer($('#note'), send);
    this.state = null;
    this.foot();
  }

  /** The keys at the rail's foot. */
  foot() {
    const plain = (id, title, onclick) => key(false, { title, 'aria-label': title, onclick }, icon(id, 22));
    this.undo = plain('undo', 'Undo (Ctrl Z)', () => this.send({ do: 'undo' }));
    this.redo = plain('redo', 'Redo (Ctrl Shift Z)', () => this.send({ do: 'redo' }));
    const notes = plain('notebook', 'Sheets', () => this.notebook.toggle(notes));
    const book = plain('book', 'Sketch book: save, open, pen latch', () => this.book.toggle(book));
    for (const k of [notes, book]) k.setAttribute('aria-haspopup', 'dialog');
    this.zoom = key(false, { 'aria-haspopup': 'true', title: 'Zoom · tap for zoom in, out and home' });
    const zoomTo = (focus) =>
      this.column.shows(this.zoom)
        ? this.column.close()
        : this.column.show(
            this.zoom,
            ZOOM.map(([id, name, cmd]) =>
              key(false, { 'aria-label': name, onclick: () => this.send(cmd) }, `${icon(id, 22)}<span class="name">${esc(name)}</span>`),
            ),
            { focus, label: 'Zoom' },
          );
    bind(this.zoom, this.column, { tap: zoomTo, open: zoomTo });
    this.el.rail.append(this.undo, this.redo, notes, book, this.zoom);
  }

  /** Closes whatever is open over the sheet; says whether anything was. */
  dismiss() {
    return this.column.close() || this.notebook.close() || this.book.close();
  }

  render(s) {
    this.state = s;
    this.undo.disabled = !s.can_undo;
    this.redo.disabled = !s.can_redo;
    this.tools.render(s);
    this.values.render(s);
    this.notebook.render(s);
    this.book.render(s);
    const pct = Math.round((s.px_per_unit / (96 / 25.4)) * 100);
    const zoom = s.scale ? `1:${fmt(s.scale)}` : `${pct}%`;
    if (this.zoom.dataset.shows !== zoom) {
      this.zoom.dataset.shows = zoom;
      this.zoom.innerHTML = `<span class="read">${zoom}</span>`;
      this.zoom.setAttribute('aria-label', `Zoom ${zoom}`);
    }
    this.hint(s);
    this.writer.show(s.status.editing, s.ink);
    if (s.notice && s.notice.seq !== this.noticeSeq) {
      this.noticeSeq = s.notice.seq;
      this.toast(s.notice.text);
    }
  }

  /** The view moved. */
  view(m) {
    this.writer.view(m);
  }

  /** What the tool holds, beside its key: a latched pen, a selection, which of several candidates shows. */
  hint(s) {
    const st = s.status;
    const say = [];
    if (s.latched) say.push(s.lift === 'press' ? 'Pen down · tap to lift' : 'Pen down · double tap to lift');
    if (st.selected) say.push(`${st.selected} selected · Delete removes · Alt drag copies`);
    if (st.choice) say.push(`${st.choice[0] + 1} of ${st.choice[1]} · Tab for the next`);
    const box = this.el.hint;
    const on = say.length > 0;
    box.classList.toggle('on', on);
    box.classList.toggle('latched', s.latched);
    if (!on) return;
    box.textContent = say.join(' · ');
    const k = this.tools.active()?.getBoundingClientRect();
    if (!k) return;
    box.style.left = `${k.right + 12}px`;
    box.style.top = `${k.top + k.height / 2 - box.offsetHeight / 2}px`;
  }

  toast(text) {
    const t = this.el.toastBox;
    t.textContent = text;
    t.classList.add('on');
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => t.classList.remove('on'), 2400);
  }
}

function fmt(n) {
  return n >= 10 ? String(Math.round(n)) : n.toFixed(1);
}
