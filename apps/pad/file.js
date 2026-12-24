// The file panel, opened by the file key top left (the mark): take the sketch book out as a file or text, bring
// one in, export the view as an image, the open sheet as SVG, PDF or DXF, or the solids as STEP, and reach the settings. Works where downloads
// or the file picker are blocked (an embedded frame): copy and paste carry the same text.

import { h } from './dom.js';
import { icon } from './icons.js';
import { Panel } from './panel.js';
import { pack, unpack } from './pictures.js';
import { read } from './shown.js';

export class FileMenu extends Panel {
  /**
   * `pad.book()` gives the book's text; `files` writes a sheet as a file; `step()` the solids as one, where there are any; `send(cmd)` runs a pad command; `toast(text)` tells the user;
   * `canvas` is the drawn sheet; `settings(anchor)` opens the settings beside the file key; `pictures` holds the
   * kept pictures' bytes and `named()` the hashes of those the book names, which a saved file carries; `saved` says
   * where the book is kept without asking; `drawing(file)` draws a DXF file into the book. `shown` opens the project that
   * comes with the page; where that is the one open, it is the project itself, to be opened again as it came.
   */
  constructor(panel, {
    pad, files, step, send, toast, canvas, settings, pictures, named, drawing, shown,
    saved = 'This browser keeps an autosave. Use Save file for a separate copy.',
  }) {
    super(panel);
    Object.assign(this, { pad, files, step, send, toast, canvas, pictures, named, drawing, saved });
    this.text = h('textarea', { rows: '4', spellcheck: 'false', placeholder: 'Paste a sketch book here' });
    const row = (...keys) => {
      const r = h('div', { class: 'row' });
      r.append(...keys);
      return r;
    };
    const build = document.documentElement.dataset.build;
    this.status = h('p', { class: 'note', role: 'status' });
    this.recoveryButton = h('button', {
      onclick: () => this.save(new Blob([this.recovery], { type: 'application/json' }), 'browser-sketch-recovery.json'),
    }, 'Download browser copy');
    this.autosaveStatus('', null);
    const label = h('label', { class: 'note' }, 'Beam, mm ');
    this.beam = h('input', { type: 'number', value: '0.2', min: '0', max: '5', step: '0.05' });
    label.append(this.beam);
    panel.append(
      row(
        h('button', { onclick: () => this.download() }, `${icon('save', 20)}Save file`),
        h('button', { onclick: () => this.pick() }, `${icon('open', 20)}Open file`),
        h('button', { onclick: () => this.image() }, `${icon('image', 20)}Export image`),
      ),
      row(h('button', { onclick: () => this.copy() }, 'Copy'), h('button', { onclick: () => this.paste() }, 'Load pasted')),
      row(
        h('button', { onclick: () => this.page('svg') }, 'Export SVG'),
        h('button', { onclick: () => this.page('pdf') }, 'Export PDF'),
        h('button', { onclick: () => this.page('dxf') }, 'Export DXF'),
        ...(step ? [h('button', { onclick: () => this.solids() }, 'Export STEP')] : []),
        h('button', { onclick: () => window.print() }, 'Plot view'),
      ),
      row(
        h('button', { onclick: () => this.page('laser') }, 'Export for laser'),
        label,
      ),
      this.text,
      this.status,
      this.recoveryButton,
      h('hr'),
      row(
        h('button', { onclick: () => this.close() || send({ do: 'run', id: 'full_screen' }) }, 'Full screen'),
        h('button', { onclick: () => this.close() || send({ do: 'run', id: 'present' }) }, 'Present'),
        ...(shown ? [this.house(shown)] : []),
      ),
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

  autosaveStatus(message, recovery) {
    this.status.textContent = message || this.saved;
    this.recovery = recovery;
    this.recoveryButton.hidden = recovery === null;
    if (message) this.toast(message);
  }

  async download() {
    try {
      const { blob, missing } = await pack(this.pad.book(), this.named(), this.pictures);
      this.save(blob, 'sketch.json');
      const are = missing > 1 ? 's are' : ' is';
      if (missing) this.toast(`${missing} kept picture${are} not in this browser: saved without`);
    } catch (e) {
      this.toast(`The file was not saved: ${e.message}`);
    }
  }

  /** The view as drawn, at the screen's own resolution, without the keys. */
  image() {
    this.canvas.toBlob((blob) => (blob ? this.save(blob, 'sketch.png') : this.toast('The image could not be made')));
  }

  /** The open sheet at true size as 'svg', 'pdf' or 'dxf', or its 'laser' jobs as DXF, written by the files module; the page hands
   *  the bytes on. */
  async page(kind) {
    const type = { svg: 'image/svg+xml', pdf: 'application/pdf' }[kind] ?? 'image/vnd.dxf';
    const [asked, name] = kind === 'laser' ? [`laser ${this.beam.value}`, 'laser.dxf'] : [kind, `sheet.${kind}`];
    try {
      const { bytes, told } = await this.files.write(asked, this.pad.chrome().sheet, this.pad.book());
      this.save(new Blob([bytes], { type }), name);
      if (told) this.toast(told);
    } catch (e) {
      this.toast(`No ${kind === 'laser' ? 'laser file' : kind.toUpperCase()}: ${e.message}`);
    }
  }

  /** Every solid of the book as one STEP file, for other programs. */
  async solids() {
    try {
      const { text, left } = await this.step();
      this.save(new Blob([text], { type: 'model/step' }), 'solids.step');
      if (left.length) this.toast(`Left out: ${left.join('; ')}`);
    } catch (e) {
      this.toast(`No STEP: ${e.message}`);
    }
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
    const input = h('input', { type: 'file', accept: '.json,application/json,.dxf' });
    input.onchange = () => {
      const file = input.files[0];
      if (file) this.take(file);
    };
    input.click();
  }

  /** The key of the project that comes with the page. */
  house(shown) {
    if (typeof shown === 'function') return h('button', { onclick: () => this.close() || shown() }, 'Farnsworth House');
    const again = () => read(shown).then((text) => this.load(text), (e) => this.toast(e.message));
    return h('button', { onclick: again }, 'The house as it came');
  }

  /** A picked file: a DXF drawing goes into the book, a book takes its place. */
  async take(file) {
    if (!/\.dxf$/i.test(file.name)) return this.load(await file.text());
    this.close();
    this.drawing(file);
  }

  /** A file dropped on the page: only a drawing, as a book would take this one's place unasked. */
  dropped(file) {
    if (/\.dxf$/i.test(file.name)) this.drawing(file);
    else this.toast('Drop a DXF file here. To open a saved book, use File, Open file.');
  }

  paste() {
    const text = this.text.value.trim();
    if (text) this.load(text);
  }

  async load(text) {
    let book;
    try {
      book = await unpack(text, this.pictures);
    } catch (e) {
      this.toast(`The file did not open: ${e.message}`);
      return;
    }
    if (this.send({ do: 'open', book })) {
      this.text.value = '';
      this.close();
    }
  }
}
