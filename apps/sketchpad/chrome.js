// The chrome, drawn from the pad's chrome state: the top bar, the tool keys, the context bar and the book
// panel. Every button sends a command; nothing here decides.

import { h, esc } from './dom.js';
import { icon } from './icons.js';
import { Keys } from './keys.js';
import { Context } from './context.js';
import { Book } from './book.js';

export class Chrome {
  /** `send(cmd)` runs a pad command and says whether the pad took it; `pad.book()` gives the book's text. */
  constructor(root, send, pad) {
    const $ = (sel) => root.querySelector(sel);
    this.send = send;
    this.el = { sheets: $('#sheets'), zoom: $('#zoom'), latch: $('#latch'), toastBox: $('#toast'), bar: $('#bar') };
    this.keys = new Keys($('#keys'), $('#column'), send);
    this.context = new Context($('#context'), send);
    this.book = new Book($('#book'), pad, send, (t) => this.toast(t));
    this.state = null;
    this.bar();
  }

  bar() {
    const glyph = (id, title, onclick) => h('button', { class: 'glyph', title, 'aria-label': title, onclick }, icon(id, 20));
    this.undo = glyph('undo', 'Undo (Ctrl Z)', () => this.send({ do: 'undo' }));
    this.redo = glyph('redo', 'Redo (Ctrl Shift Z)', () => this.send({ do: 'redo' }));
    this.lift = h('button', { class: 'text', title: 'What lifts a pen latched down by a double tap', onclick: () => this.toggleLift() });
    const bookBtn = h('button', { class: 'text', 'aria-haspopup': 'dialog', onclick: () => this.book.toggle(bookBtn) }, 'Book');
    this.el.bar.append(
      this.undo,
      this.redo,
      h('span', { class: 'sep' }),
      glyph('home', 'Home framing (Ctrl 0)', () => this.send({ do: 'home' })),
      h('span', { class: 'sep' }),
      this.lift,
      h('span', { class: 'sep' }),
      bookBtn,
    );
  }

  toggleLift() {
    this.send({ do: 'lift', on: this.state.lift === 'press' ? 'double_tap' : 'press' });
  }

  /** Closes whatever is open over the sheet; says whether anything was. */
  dismiss() {
    return this.keys.close() || this.book.close();
  }

  render(s) {
    this.state = s;
    this.undo.disabled = !s.can_undo;
    this.redo.disabled = !s.can_redo;
    this.lift.textContent = s.lift === 'press' ? 'Lift: one tap' : 'Lift: double tap';
    this.keys.render(s);
    this.context.render(s);
    this.sheets(s);
    const pct = Math.round((s.px_per_unit / (96 / 25.4)) * 100);
    this.el.zoom.textContent = s.scale ? `1:${fmt(s.scale)}` : `${pct} %`;
    this.el.latch.classList.toggle('on', s.latched);
    this.el.latch.textContent = s.lift === 'press' ? 'Pen down · tap to lift' : 'Pen down · double tap to lift';
    if (s.notice && s.notice.seq !== this.noticeSeq) {
      this.noticeSeq = s.notice.seq;
      this.toast(s.notice.text);
    }
  }

  sheets(s) {
    this.el.sheets.replaceChildren(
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
          class: 'glyph',
          title: 'Lay a trace sheet over the stack',
          'aria-label': 'New trace sheet',
          onclick: () => this.send({ do: 'new_sheet', kind: 'trace', name: `Trace ${s.sheets.length}` }),
        },
        icon('trace', 20),
      ),
    );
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
