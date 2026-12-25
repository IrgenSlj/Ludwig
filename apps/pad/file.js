// The file panel, opened by the file key top left (the mark): take the sketch book out as a file or text, bring
// one in, export the view as an image, the open sheet as SVG, PDF or DXF, or the solids as STEP, and reach the settings. Works where downloads
// or the file picker are blocked (an embedded frame): copy and paste carry the same text.

import { h } from './dom.js';
import { icon } from './icons.js';
import { TYPE } from './mies.js';
import { Panel } from './panel.js';
import { Popup, actions, note } from './popup.js';
import { read } from './shown.js';

/** A saved book's name ends in `.mies` (PLAN O11); one of before, in `.json`. */
const BOOK = /\.(mies|json)$/i;

export class FileMenu extends Panel {
  /**
   * `pad.book()` gives the book's text; `files` writes a sheet as a file; `step()` the solids as one, where there are any; `send(cmd)` runs a pad command; `toast(text)` tells the user;
   * `canvas` is the drawn sheet; `settings(anchor)` opens the settings beside the file key; `mies` puts a
   * file together and takes one apart, with the pictures and the other parts it carries; `saved` says
   * where the book is kept without asking; `drawing(file)` draws a DXF file into the book. `shown` opens the project that
   * comes with the page; where that is the one open, it is the project itself, to be opened again as it came. `beside(name, bytes)`,
   * where a program keeps the drawing in its file, opens another book in a window of its own. `key()` is
   * the key that opens this panel.
   */
  constructor(panel, {
    pad, files, step, send, toast, canvas, settings, mies, drawing, shown, beside, key,
    saved = 'This browser keeps an autosave. Use Save file for a separate copy.',
  }) {
    super(panel);
    Object.assign(this, { pad, files, step, send, toast, canvas, mies, drawing, saved, beside, key });
    this.instead = new Popup('instead', 'Open a drawing');
    this.text = h('textarea', { rows: '4', spellcheck: 'false', placeholder: 'Paste a sketch book here' });
    const row = (...keys) => {
      const r = h('div', { class: 'row' });
      r.append(...keys);
      return r;
    };
    /** A key that closes the panel and then does its work. */
    const away = (text, act) => h('button', { onclick: () => (this.close(), act()) }, text);
    const build = document.documentElement.dataset.build;
    this.status = h('p', { class: 'note', role: 'status' });
    this.recoveryButton = h('button', {
      onclick: () => this.book(new Blob([this.recovery]), 'browser-sketch-recovery'),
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
        away('Full screen', () => send({ do: 'run', id: 'full_screen' })),
        away('Present', () => send({ do: 'run', id: 'present' })),
        ...(shown ? this.house(shown, away) : []),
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

  /** Saves the book as a file; `given` is another than the one that is open, or its promise. */
  async download(given = null) {
    try {
      const { blob, missing } = await this.mies.write((await given) ?? this.pad.book());
      this.book(blob, 'sketch');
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

  /** A book's file. The type says no more than the name: a browser that knows the type would end the name its own way. */
  book(blob, name) {
    this.save(new Blob([blob], { type: TYPE }), `${name}.mies`);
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
    // Open to every file: a phone would show an ending it doesn't know as not to be chosen.
    const input = h('input', { type: 'file' });
    input.onchange = () => {
      const file = input.files[0];
      if (file) this.take(file);
    };
    input.click();
  }

  /** The keys of the project that comes with the page. */
  house(shown, away) {
    if (typeof shown === 'function') return [away('Steel house', () => shown()), away('See it built', () => shown(true))];
    if (shown.built) return [];
    const again = () => read(shown).then((bytes) => this.replace(shown.name, () => bytes), (e) => this.toast(e.message));
    return [h('button', { onclick: again }, 'The house as it came')];
  }

  /** A picked file: a DXF drawing goes into the book, a book takes its place. */
  async take(file) {
    if (!/\.dxf$/i.test(file.name)) return this.replace(file.name, () => file.arrayBuffer());
    this.close();
    this.drawing(file);
  }

  /** A file dropped on the page, or opened with it from the desktop: a drawing goes in, a book asks first, as it takes this one's place. */
  given(file) {
    if (/\.dxf$/i.test(file.name)) return this.drawing(file);
    if (!BOOK.test(file.name)) return this.toast('Drop a Ludwig file (.mies) or a DXF drawing here.');
    this.ask(file.name, () => file.arrayBuffer());
  }

  /** Opens the book in `bytes()`; asks first where something is drawn, which it would take the place of. */
  replace(name, bytes) {
    if (this.beside) {
      this.close();
      return this.ask(name, bytes);
    }
    const { sheets } = JSON.parse(this.pad.book());
    if (sheets.length === 1 && !sheets[0].items.length) return Promise.resolve(bytes()).then((b) => this.load(b));
    this.close();
    this.ask(name, bytes);
  }

  ask(name, bytes) {
    if (this.beside) {
      const open = () => {
        this.instead.close();
        if (!this.beside(name, bytes)) this.toast('The browser did not let a window open: allow it for this page');
      };
      return this.instead.show(this.key(), () => name, () => [
        note('It opens in a window of its own. The drawing here stays as it is, and so does its file.'),
        actions([{ text: 'Open', icon: 'open', run: open }, { text: 'Cancel', run: () => this.instead.close() }]),
      ]);
    }
    const open = async () => (await this.load(await bytes())) && this.instead.close();
    this.instead.show(this.key(), () => name, () => [
      note('It takes the place of the drawing that is open here. Undo does not bring that one back.'),
      actions([
        { text: 'Open', icon: 'open', run: open },
        { text: 'Save this one', icon: 'save', title: 'Save the drawing that is open to a file first', run: () => this.download() },
        { text: 'Cancel', run: () => this.instead.close() },
      ]),
    ]);
  }

  paste() {
    const text = this.text.value.trim();
    if (text) this.replace('The pasted book', () => new TextEncoder().encode(text));
  }

  /** Opens the book in a file's bytes in this one's place; says whether it is open. */
  async load(bytes) {
    let file;
    try {
      file = await this.mies.read(new Uint8Array(bytes));
    } catch (e) {
      this.toast(`The file did not open: ${e.message}`);
      return false;
    }
    if (!this.send({ do: 'open', book: file.book })) return false;
    this.mies.keep(file.beside).catch(() => this.toast('What the file holds beside its book is kept only until this page is closed'));
    this.text.value = '';
    this.close();
    return true;
  }
}
