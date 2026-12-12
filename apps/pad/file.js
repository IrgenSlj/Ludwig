// The file panel, opened by the file key top left (the mark): take the sketch book out as a file or text, bring
// one in, export the view as an image, and reach the settings. Works where downloads or the file picker are
// blocked (an embedded frame): copy and paste carry the same text.

import { h } from './dom.js';
import { icon } from './icons.js';
import { Panel } from './panel.js';

export class FileMenu extends Panel {
  /**
   * `pad.book()` gives the book's text; `send(cmd)` runs a pad command; `toast(text)` tells the user;
   * `canvas` is the drawn sheet; `settings(anchor)` opens the settings beside the file key.
   */
  constructor(panel, { pad, send, toast, canvas, settings }) {
    super(panel);
    Object.assign(this, { pad, send, toast, canvas });
    this.text = h('textarea', { rows: '4', spellcheck: 'false', placeholder: 'Paste a sketch book here' });
    const row = (...keys) => {
      const r = h('div', { class: 'row' });
      r.append(...keys);
      return r;
    };
    const build = document.documentElement.dataset.build;
    panel.append(
      row(
        h('button', { onclick: () => this.download() }, `${icon('save', 20)}Save file`),
        h('button', { onclick: () => this.pick() }, `${icon('open', 20)}Open file`),
        h('button', { onclick: () => this.image() }, `${icon('image', 20)}Export image`),
      ),
      row(h('button', { onclick: () => this.copy() }, 'Copy'), h('button', { onclick: () => this.paste() }, 'Load pasted')),
      this.text,
      h('p', { class: 'note' }, 'The book is also kept in this browser between visits.'),
      h('hr'),
      h(
        'button',
        {
          'aria-haspopup': 'dialog',
          onclick: () => {
            const at = this.anchor;
            this.close();
            settings(at);
          },
        },
        `${icon('settings', 20)}Settings`,
      ),
    );
    if (build) panel.append(h('p', { class: 'note' }, `Test build ${build}`));
  }

  download() {
    this.save(new Blob([this.pad.book()], { type: 'application/json' }), 'sketch.json');
  }

  /** The view as drawn, at the screen's own resolution, without the keys. */
  image() {
    this.canvas.toBlob((blob) => (blob ? this.save(blob, 'sketch.png') : this.toast('The image could not be made')));
  }

  save(blob, name) {
    const a = h('a', { download: name });
    a.href = URL.createObjectURL(blob);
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
