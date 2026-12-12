// The book panel: take the sketch book out as a file or text, and bring one in. Works where downloads or the
// file picker are blocked (an embedded frame): copy and paste carry the same text. The pen latch setting lives
// here too, as it holds for the whole book.

import { h, onPressOutside, beside } from './dom.js';
import { icon } from './icons.js';

export class Book {
  /** `pad.book()` gives the book's text; `send(cmd)` runs a pad command; `toast(text)` tells the user. */
  constructor(panel, pad, send, toast) {
    this.panel = panel;
    this.pad = pad;
    this.send = send;
    this.toast = toast;
    this.unlisten = null;
    this.anchor = null;
    this.lift = {
      press: h('button', { onclick: () => send({ do: 'lift', on: 'press' }) }, 'one tap'),
      double_tap: h('button', { onclick: () => send({ do: 'lift', on: 'double_tap' }) }, 'double tap'),
    };
    const latch = h('div', { class: 'row', role: 'group', 'aria-label': 'A latched pen lifts with' });
    latch.append(h('span', { class: 'label' }, 'A pen latched by a double tap lifts with'), this.lift.press, this.lift.double_tap);
    this.text = h('textarea', { rows: '4', spellcheck: 'false', placeholder: 'Paste a sketch book here' });
    panel.append(
      h('div', { class: 'row' }),
      this.text,
      h('div', { class: 'row' }),
      h('p', { class: 'note' }, 'The book is also kept in this browser between visits.'),
      latch,
    );
    const [top, bottom] = panel.querySelectorAll('.row');
    top.append(
      h('button', { onclick: () => this.download() }, `${icon('save', 20)}Save file`),
      h('button', { onclick: () => this.copy() }, 'Copy'),
      h('button', { onclick: () => this.pick() }, `${icon('open', 20)}Open file`),
    );
    bottom.append(h('button', { onclick: () => this.paste() }, 'Load pasted'));
    panel.addEventListener('keydown', (e) => e.key === 'Escape' && (e.stopPropagation(), this.close()));
  }

  render(s) {
    for (const [on, b] of Object.entries(this.lift)) b.setAttribute('aria-pressed', String(s.lift === on));
  }

  toggle(anchor) {
    if (this.anchor) return this.close();
    this.anchor = anchor;
    anchor.setAttribute('aria-expanded', 'true');
    this.panel.classList.add('on');
    beside(this.panel, anchor);
    this.unlisten = onPressOutside([this.panel, anchor], () => this.close());
  }

  close() {
    if (!this.anchor) return false;
    this.anchor.setAttribute('aria-expanded', 'false');
    this.anchor = null;
    this.panel.classList.remove('on');
    this.unlisten?.();
    this.unlisten = null;
    return true;
  }

  download() {
    const a = h('a', { download: 'sketch.json' });
    a.href = URL.createObjectURL(new Blob([this.pad.book()], { type: 'application/json' }));
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }

  async copy() {
    const text = this.pad.book();
    try {
      await navigator.clipboard.writeText(text);
      this.toast('The book is on the clipboard');
    } catch {
      // No clipboard access: put the text where it can be copied by hand.
      this.text.value = text;
      this.text.select();
      this.toast('Copy the selected text');
    }
  }

  pick() {
    const input = h('input', { type: 'file', accept: '.json,application/json' });
    input.onchange = async () => {
      const file = input.files[0];
      if (file) this.load(await file.text());
    };
    input.click();
  }

  paste() {
    const text = this.text.value.trim();
    if (text) this.load(text);
  }

  load(book) {
    if (this.send({ do: 'load', book })) {
      this.text.value = '';
      this.close();
    }
  }
}
