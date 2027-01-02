// The file window, opened by the file key top left, the mark (design system, `FileWindow`): save, export and share, and the
// projects saved in this browser as pictures. A project is saved here or as a file; the drawing itself is kept after every
// change apart from that (autosave.js). A drawing copied as text is pasted into the window.

import { h, esc, rename } from './dom.js';
import { Hanging, pictured } from './hanging.js';
import { icon } from './icons.js';
import { TYPE } from './mies.js';
import { PART as TALKS } from './talks.js';
import { INCHES, PLOTTED, atInches, mmOf, pxOf } from './inches.js';
import { Popup, actions, field, note, oneOf } from './popup.js';
import { Projects, since, when } from './projects.js';
import { INCLUDED, read } from './shown.js';

/** A saved book's name ends in `.mies` (O11); one of before, in `.json`. */
const BOOK = /\.(mies|json)$/i;
/** A name as a file can have it. */
const plain = (name) => name.replace(/[\\/:*?"<>|]+/g, ' ').trim();

/** The ways out: what each is called and what it is for. */
const FORMATS = {
  pdf: ['PDF', 'For print, true to scale'], image: ['Image', 'PNG of this view'], svg: ['SVG', 'Lines, for other drawing programs'],
  dxf: ['DXF', 'Lines, for other CAD programs'], step: ['STEP', 'Solids, for other CAD programs'], laser: ['For laser', 'Cutting lines, with the width of the beam'],
  text: ['Text', 'All of the drawing, on the clipboard'], issue: ['Issue', 'All sheets as PDF, checked against the model'],
};
/** Where a copy to hand on goes, in the question of Save as: `File::clean` has what is not in it. */
const CLEAN = 'clean';
/** The same for a packed file. */
const PACKED = 'packed';
/** A picture of a project, px, as sharp as a fine screen shows it. */
const PICTURE = [286, 184];
/** The widest image, px. */
const WIDEST = 16384;

const kept = (slot) => {
  try {
    return JSON.parse(localStorage.getItem(slot));
  } catch {
    return null; // blocked, or not ours
  }
};
const keep = (slot, value) => {
  try {
    localStorage.setItem(slot, JSON.stringify(value));
  } catch {
    // This page still knows it.
  }
};

export class FileWindow extends Hanging {
  /**
   * `pad.saved(true)` gives the book's text as a file keeps it, and `whole()` all of it, with every drawing of the solids cut, for who reads it elsewhere; `files` writes a sheet as a file; `step()` the solids as one, where there are any, and `built()` says how they are now; `send(cmd)` runs a pad command; `toast(text)` tells the user;
   * `view(wide, how)` is a canvas with what is worked on, as the screen has it, or with `how` (`full` in picture3d.js) the promise of one in full, `wide` px or with its longer side
   * `how.long`; `sized()` says whether that is 3D; `settings(anchor)` opens the settings beside the file key; `mies` puts a
   * file together and takes one apart, with the pictures and the other parts it carries; `saved` says
   * where the book is kept without asking; `drawing(file)` draws a DXF file into the book. `shown` opens the project that
   * comes with the page; where that is the one open, it is the project itself, to be opened again as it came. `beside(name, bytes)`,
   * where a program keeps the drawing in its file, opens another book in a window of its own. `key()` is
   * the key that opens this window; `empty` is a book with nothing in it, and `slot` what the browser keeps the open one's name under.
   */
  constructor({ pad, whole, files, step, built, send, toast, view, sized, settings, mies, drawing, shown, beside, key, empty, slot, table }) {
    super('file', 'File');
    Object.assign(this, { pad, whole, files, step, built, send, toast, view, sized, settings, mies, drawing, shown, beside, key, empty });
    this.instead = new Popup('instead', 'Open a drawing');
    this.projects = beside ? null : new Projects(table); // a program has its own files
    this.latest = [];
    this.slots = { project: `${slot}:project`, format: `${slot}:format` };
    // The open one: `{ id, name, at, changed }`; one saved as a file has no `id`, one never saved is null.
    this.project = kept(this.slots.project);
    mies.packed = Boolean(this.project?.packed);
    const { kind, beam = 0.2, wide = 2400, inch = 300, paper = true } = kept(this.slots.format) ?? {};
    this.far = null; // how far the picture in full is that is painted now, 0 to 1 in `share`
    this.plotted = false; // what goes to the printer stands in the page already
    Object.assign(this, { kind, beam, wide, inch, paper, ways: false, asks: null, message: '', recovery: null });
    this.el.addEventListener('paste', (e) => {
      if (e.target.matches('input')) return;
      e.preventDefault();
      this.pasted(e.clipboardData.getData('text'));
    });
  }

  toggle(key = this.key()) {
    if (this.open) return this.close();
    Object.assign(this, { ways: false, asks: null });
    this.hang(key, () => this.parted(), () => (innerWidth > 640 ? [80, 68] : [10, 68]));
    this.gather();
    return true;
  }

  /** Reads the saved projects, whose pictures come at once. */
  async gather() {
    if (!this.projects) return;
    try {
      let names;
      do {
        names = this.names; // a list from before a new name is read again
        this.latest = await this.projects.list();
      } while (names !== this.names);
    } catch {
      this.latest = []; // storage is blocked: the window says that there are none
    }
    this.fill();
  }

  /** Whether anything is drawn. */
  get drawn() {
    const { sheets, parts } = JSON.parse(this.pad.book());
    return sheets.length > 1 || Boolean(sheets[0].items.length || parts?.length);
  }

  /** The book changed: the project it is saved as is behind from now on. */
  changed() {
    if (!this.project || this.project.changed) return;
    this.is({ ...this.project, changed: true });
    this.fill();
  }

  /** What is open is this project from now on. */
  is(project) {
    this.project = project;
    keep(this.slots.project, project);
  }

  /** What stands beside the window's name. */
  says() {
    const { project, beside } = this;
    if (beside) return 'saved to its file as you draw';
    if (project) return `${project.name} · ${project.changed ? 'not saved since' : 'saved'} ${since(project.at)}`;
    return this.drawn ? 'Not saved yet' : 'New drawing';
  }

  parted() {
    const { asks } = this;
    const drawn = this.drawn;
    const wait = drawn ? {} : { disabled: true };
    const five = actions([
      { text: 'Save', title: 'Save this project', run: () => this.save() },
      { text: 'Save as', title: 'Save it under another name, or as a file', run: () => this.saveAs() },
      { text: 'Export', title: this.kind ? `${this.does(this.kind)} again` : 'A file for other programs', run: () => (this.kind ? this.export() : this.out()), ...wait },
      { text: 'Export as', title: 'Choose what for', run: () => this.out(), ...wait },
      { text: 'Share', title: 'Hand the drawing to another program of this device', run: () => this.share(), ...wait },
    ]);
    five.children[3].setAttribute('aria-pressed', String(this.ways));
    const said = [this.far !== null && this.going(), this.message && note(this.message), this.recovery !== null && actions([{ text: 'Download browser copy', run: () => this.book(new Blob([this.recovery]), 'browser-sketch-recovery') }])];
    const middle = asks ? this.asking() : this.ways ? this.formats() : this.pictures();
    const build = document.documentElement.dataset.build;
    return { sub: this.says(), rows: [five, ...said, ...middle, build && note(`Test build ${build}`)], foot: this.last() };
  }

  last() {
    /** A key that closes the window and then does its work. */
    const away = (text, act, more) => h('button', { ...more, onclick: () => (this.close(), act()) }, text);
    const run = (id) => () => this.send({ do: 'run', id });
    return [
      h('button', { class: 'does', title: 'A file of this computer', onclick: () => this.pick() }, 'Open'),
      this.beside ? null : h('button', { class: 'does', title: 'An empty drawing', onclick: () => this.fresh() }, 'New'),
      h('span', { class: 'gap' }),
      away('Present', run('present')),
      away('Full screen', run('full_screen'), { class: 'full' }),
      h('button', { class: 'ib', title: 'Settings', 'aria-label': 'Settings', 'aria-haspopup': 'dialog', onclick: () => (this.close(), this.settings(this.key())) }, icon('settings', 18)),
    ];
  }

  // ---- projects

  pictures() {
    const row = (label, ...of) => {
      const el = h('div', { class: 'pictures', role: 'group', 'aria-label': label });
      el.append(...of);
      return [h('p', { class: 'label' }, label), el];
    };
    const latest = this.latest.map((p) => this.kept(p));
    const none = [h('p', { class: 'label' }, 'Latest'), note('No projects yet.'), note('What you save shows here as a picture.')];
    return [
      ...(!this.projects ? [note('Ludwig saves this drawing to its file as you draw.')] : latest.length ? row('Latest', ...latest) : none),
      ...(this.shown ? row('Included', ...this.included(this.shown)) : []),
    ];
  }

  /** A saved project: its picture opens it, its name is a key that renames it in place, and the last key removes it. */
  kept(p) {
    this.addresses ??= new Map();
    const known = `${p.id} ${p.at}`;
    if (p.picture && !this.addresses.has(known)) this.addresses.set(known, URL.createObjectURL(p.picture));
    const look = pictured({ name: p.name, title: `Open ${p.name}`, look: this.addresses.get(known), run: () => this.leave(() => this.enter(p)) });
    look.querySelector('.of').remove(); // it is a key of its own here
    look.setAttribute('aria-label', look.title);
    const name = h('button', { class: 'named', title: `${p.name}: press to rename`, onclick: () => rename(name, p.name, 'Name of the project', (to) => this.renamed(p, to), back) }, esc(p.name));
    const gone = h('button', { class: 'ib', title: 'Remove it: asks first', 'aria-label': `Remove ${p.name}`, onclick: () => this.doubt(p) }, icon('close', 14));
    const under = h('span', { class: 'says' }, esc(when(p.at)));
    const card = h('div', { class: 'project' });
    card.append(look, name, under, gone);
    // Only this card changes: a press on another key ended the field, and that key has to be there still when the press ends.
    const back = () => {
      const fresh = this.kept(p);
      card.replaceWith(fresh);
      this.sub.textContent = this.says();
      if (document.activeElement === document.body) fresh.querySelector('.named').focus();
    };
    return card;
  }

  renamed(p, name) {
    const was = p.name;
    p.name = name;
    this.names = {};
    if (this.project?.id === p.id) this.is({ ...this.project, name });
    this.projects.rename(p.id, name).catch((e) => {
      p.name = was;
      if (this.project?.id === p.id) this.is({ ...this.project, name: was });
      this.toast(`The project was not renamed: ${e.message}`);
      this.fill();
    });
  }

  /** Asks before a project goes; the key that keeps it has the focus. */
  doubt(p) {
    this.asks = { goes: p };
    this.again();
    this.body.querySelector('.actions:last-child button').focus();
  }

  async remove(p) {
    this.asks = null;
    try {
      await this.projects.remove(p.id);
      if (this.project?.id === p.id) this.is(null);
    } catch (e) {
      this.toast(`The project was not removed: ${e.message}`);
    }
    await this.gather();
  }

  /** The pictures of the projects that come with the page. */
  included(shown) {
    const one = (name, says, look, run) => pictured({ name, says, look, run: () => (this.close(), run()) });
    if (typeof shown === 'function')
      return INCLUDED.flatMap((p) => [
        one(p.name, p.says, p.look, () => shown(p)),
        ...(p.steps ? [one('See it built', 'Step by step', p.look, () => shown(p, true))] : []),
      ]);
    if (shown.built) return [];
    const again = () => read(shown).then((bytes) => this.replace(shown.name, () => bytes), (e) => this.toast(e.message));
    return [one(shown.name, 'As it came', shown.look, again)];
  }

  /** Saves the open project at once; one without a name asks for it first. Says whether it is saved. */
  async save() {
    const { project } = this;
    if (this.beside) return this.download();
    if (!project) return void this.saveAs();
    return this.put(project);
  }

  /** Asks what it is called and where it goes; `then` follows, and `without` goes on unsaved. */
  saveAs(then = null, without = null) {
    const name = this.project?.name ?? this.named ?? (this.shown && typeof this.shown !== 'function' ? this.shown.name : 'New project');
    const asks = { name, file: this.mies.packed ? PACKED : Boolean(this.beside), then, without };
    if (!this.open) this.toggle();
    this.asks = asks;
    this.again();
    const input = this.body.querySelector('input');
    input?.focus();
    input?.select();
  }

  asking() {
    const { asks } = this;
    if (asks.shares) {
      const share = (talks) => ((this.asks = null), this.again(), this.share(talks));
      return [note('The project holds your talks with the agent. Do they go along?'), actions([
        { text: 'Without the talks', cls: 'yes', run: () => share(false) },
        { text: 'With them', run: () => share(true) },
        { text: 'Cancel', run: () => ((this.asks = null), this.again()) },
      ])];
    }
    if (asks.differs) {
      return [note('Not as the model has it:'), h('ul', { class: 'differs' }, asks.differs.map((line) => `<li>${esc(line)}</li>`).join('')), actions([
        { text: 'Cancel', cls: 'yes', run: () => ((this.asks = null), this.again()) },
        { text: 'Issue it as it is', title: 'The receipt names each of these', run: () => ((this.asks = null), this.again(), this.issue(true)) },
      ])];
    }
    if (asks.goes) {
      const { name, id, at } = asks.goes;
      const stays = this.project?.id === id ? ' What is open stays on the screen, not saved any more.' : '';
      return [
        h('p', { class: 'note', role: 'alert' }, esc(`Remove ${name}? The project, saved ${since(at)}, goes from this browser. Undo does not bring it back.${stays}`)),
        actions([
          { text: 'Keep it', run: () => ((this.asks = null), this.again()) },
          { text: 'Yes, remove', cls: 'yes', run: () => this.remove(asks.goes) },
        ]),
      ];
    }
    const named = field('Name', { value: asks.name }, (name) => (asks.name = name || asks.name));
    const place = oneOf('Place', [
      ...(this.beside ? [] : [{ value: false, text: 'In this browser', pressed: !asks.file, title: 'Among your projects, as a picture' }]),
      { value: true, text: 'As a file', pressed: asks.file === true, title: 'A .mies file, among the downloads' },
      { value: PACKED, text: 'Packed', pressed: asks.file === PACKED, title: 'A .mies file much smaller, for a very large project: it takes longer to save and opens as any other' },
      ...(asks.then ? [] : [{ value: CLEAN, text: 'Clean copy', pressed: asks.file === CLEAN, title: 'A .mies file to hand on, without what was deleted and without your talks. The open project stays as it is' }]),
    ], (file) => ((asks.file = file), this.again()));
    const save = async () => {
      this.asks = null;
      if (asks.file === CLEAN) return (await this.clean(asks.name)), this.again();
      this.mies.packed = asks.file === PACKED;
      this.handle = this.project && (this.project.handle = undefined); // a place is asked for anew
      const done = await this.put({ id: asks.file ? undefined : crypto.randomUUID(), name: asks.name });
      if (done && asks.then) return asks.then();
      this.again();
    };
    named.addEventListener('keydown', (e) => e.key === 'Enter' && save());
    return [
      asks.then && note('First the drawing that is open: what is it called?'),
      named, place,
      actions([
        { text: 'Save', cls: 'yes', run: save },
        ...(asks.without ? [{ text: 'Go on without saving', title: 'What is drawn here is lost', run: () => ((this.asks = null), asks.without()) }] : []),
        { text: 'Cancel', run: () => ((this.asks = null), this.again()) },
      ]),
    ];
  }

  /** Writes the project where it goes; says whether it is there. */
  async put({ id, name }) {
    if (!id) {
      if (!(await this.write(name))) return false;
    } else {
      try {
        const [{ blob, missing }, picture] = [await this.mies.write(this.pad.saved(true)), await this.picture()];
        await this.projects.put({ id, name, at: Date.now(), file: blob, picture });
        this.without(missing);
      } catch (e) {
        this.toast(e?.name === 'QuotaExceededError' ? 'This browser has no room for it: use Save as, As a file' : `The project was not saved: ${e.message}`);
        return false;
      }
    }
    this.is({ id, name, at: Date.now(), handle: id ? undefined : this.handle, packed: this.mies.packed });
    await this.gather();
    return true;
  }

  /** Writes it as a file: where the browser can, in the place the person chooses in its own window, and there again (V179). */
  async write(name) {
    if (!window.showSaveFilePicker) return this.download(null, name);
    try {
      const again = this.project?.name === name && this.project.handle;
      const handle = again || (await window.showSaveFilePicker({ suggestedName: `${name}.mies`, types: [{ description: 'Ludwig', accept: { [TYPE]: ['.mies'] } }] }));
      const { blob, missing } = await this.mies.write(this.pad.saved(true));
      const to = await handle.createWritable();
      await to.write(blob);
      await to.close();
      this.without(missing);
      this.handle = handle;
      return true;
    } catch (e) {
      if (e.name !== 'AbortError') this.toast(`The file was not saved: ${e.message}`);
      return false;
    }
  }

  /** What is worked on, as small as its picture. */
  picture() {
    const [w, high] = PICTURE;
    const from = this.view();
    const small = h('canvas', { width: w, height: high });
    const k = Math.max(w / from.width, high / from.height);
    const g = small.getContext('2d');
    g.fillStyle = '#FBFCFE';
    g.fillRect(0, 0, w, high);
    g.imageSmoothingQuality = 'high';
    g.drawImage(from, (w - from.width * k) / 2, (high - from.height * k) / 2, from.width * k, from.height * k);
    return new Promise((ok) => small.toBlob(ok, 'image/webp', 0.8));
  }

  /** Goes on to `then` once what is open is saved: a project that is behind at once, a drawing without a name after the person named it. */
  async leave(then) {
    if (this.project && this.project.changed) return (await this.save()) && then();
    if (!this.project && this.drawn) return this.saveAs(then, then);
    return then();
  }

  async enter(p) {
    const file = await this.projects.list().then((all) => all.find((one) => one.id === p.id)?.file, () => null);
    if (file && (await this.load(await file.arrayBuffer()))) this.is({ id: p.id, name: p.name, at: p.at, packed: this.mies.packed });
  }

  /** An empty drawing. */
  fresh() {
    return this.leave(() => {
      if (!this.send({ do: 'open', book: this.empty })) return;
      this.mies.keep([]).catch(() => {});
      this.is(null);
      this.close();
    });
  }

  // ---- ways out

  does(kind) {
    return { laser: 'Export for laser', text: 'Copy text', issue: 'Issue all sheets' }[kind] ?? `Export ${FORMATS[kind][0]}`;
  }

  /** The formats in place of the projects, or those again. */
  out() {
    Object.assign(this, { ways: !this.ways, asks: null });
    this.again();
  }

  /** The same where the window is closed: it opens for them. */
  shows() {
    if (!this.open) this.toggle();
    if (!this.ways) this.out();
  }

  formats() {
    const chosen = this.kind ?? 'pdf';
    const list = h('div', { class: 'formats', role: 'group', 'aria-label': 'Formats' });
    const pick = (kind) => ((this.kind = kind), keep(this.slots.format, { kind, beam: this.beam, wide: this.wide, inch: this.inch, paper: this.paper }), this.again());
    list.append(...Object.entries(FORMATS).filter(([kind]) => this.step || kind !== 'step').map(([kind, [name, what]]) =>
      h('button', { 'aria-pressed': String(kind === chosen), onclick: () => pick(kind) }, `<b>${name}</b><span>${what}</span>`)));
    const beam = chosen === 'laser' && field('Beam', { value: String(this.beam) }, (text) => {
      const n = Number(text.replace(',', '.'));
      if (n >= 0 && n <= 5) this.beam = n;
      pick('laser');
    });
    beam && beam.append('mm');
    return [list, beam, ...(chosen === 'image' ? this.size(() => pick('image')) : []), actions([
      { text: this.does(chosen), cls: 'yes', run: () => ((this.kind = chosen), this.export()) },
      { text: 'Plot this view', title: 'To the printer, as it is on the screen, with 300 px to the inch', run: () => this.plot() },
    ])];
  }

  /** How large an image is, in px or on paper, how fine, and what lies behind the solids; `kept` after each change. */
  size(kept) {
    const sets = (px) => {
      if (px >= 16 && px <= WIDEST) this.wide = Math.round(px);
      kept();
    };
    const wide = field('Width', { value: String(this.wide) }, (text) => sets(Number(text)));
    const mm = field('On paper', { value: String(mmOf(this.wide, this.inch)) }, (text) => sets(pxOf(Number(text.replace(',', '.')), this.inch)));
    wide.append('px');
    mm.append('mm');
    // It stays as large on paper, and its px grow finer.
    const finer = (inch) => {
      const px = Math.min(WIDEST, Math.round((this.wide * inch) / this.inch));
      this.inch = inch;
      sets(px);
    };
    const inches = oneOf('Px to the inch', INCHES.map((n) => ({ value: n, text: String(n), pressed: n === this.inch, title: `${n} px to the inch` })), finer);
    const ground = [[true, 'Paper', 'White behind the solids'], [false, 'None', 'Nothing behind them, to lay the image on another']];
    return [wide, mm, inches, this.sized?.() && oneOf('Ground', ground.map(([value, text, title]) => ({ value, text, title, pressed: value === this.paper })), (paper) => ((this.paper = paper), kept()))];
  }

  /** How far a picture in full is, and the key that stops it. */
  going() {
    const row = actions([{ text: 'Stop', run: () => ((this.far = null), this.again()) }]);
    row.prepend((this.goes = h('output', { class: 'note' })));
    this.tells();
    return row;
  }

  tells() {
    this.goes.textContent = `Painting the picture: ${Math.round(100 * this.far.share)} %`;
  }

  /** What is worked on, in full; null where it was stopped, or one is on its way already. */
  async inFull(wide, how) {
    if (this.far !== null) return null;
    const far = (this.far = { share: 0 });
    this.fill();
    const told = (share) => {
      if (this.far !== far) return false; // stopped, and another may be on its way
      far.share = share;
      if (this.goes?.isConnected) this.tells();
    };
    try {
      return await this.view(wide, { ...how, told });
    } finally {
      if (this.far === far) this.far = null;
      this.fill();
    }
  }

  /** To the printer: first the picture, as fine as print is, then the browser's own window. */
  async plot() {
    try {
      const seen = await this.inFull(undefined, { long: PLOTTED });
      if (!seen) return;
      seen.id = 'plot';
      document.getElementById('plot').replaceWith(seen);
      this.plotted = true;
      addEventListener('afterprint', () => (this.plotted = false), { once: true });
      // Its memory goes back with the next touch: a phone says that it has printed while it still reads the picture.
      addEventListener('pointerdown', () => (seen.width = seen.height = 0), { once: true, capture: true });
      window.print();
    } catch (e) {
      this.toast(`Not plotted: ${e.message}`);
    }
  }

  /** The last format again. */
  export() {
    const { kind } = this;
    return kind === 'image' ? this.image() : kind === 'step' ? this.solids() : kind === 'text' ? this.copy() : kind === 'issue' ? this.issue() : this.sheet(kind);
  }

  /** What the open one's files are called: as its project, or as the file (`named`) that a program opened here. */
  get called() {
    return plain(this.project?.name ?? this.named ?? '') || 'sketch';
  }

  /** What a file of the open sheet is called: by the project and the sheet, as a folder gets files of many. */
  get page() {
    const { sheet, sheets } = this.pad.chrome();
    return [this.called, plain(sheets.find((s) => s.id === sheet)?.name ?? '')].filter(Boolean).join(', ');
  }

  /** Hands the drawing's file to the device's own window for sharing (V255); a browser without one saves the file, and says so. */
  async share(talks = null) {
    // What was said to an agent is the person's own: whether it goes along is theirs to say (docs/decisions/agent-window.md).
    if (talks === null && (await this.mies.text(TALKS))) {
      Object.assign(this, { ways: false, asks: { shares: true } });
      return this.again();
    }
    try {
      const { blob } = await this.mies.write(this.pad.saved(true), talks ? [] : [TALKS]);
      const file = new File([blob], `${this.called}.mies`, { type: TYPE });
      if (navigator.canShare?.({ files: [file] })) return await navigator.share({ files: [file], title: this.called });
      this.book(blob, this.called);
      this.toast('This browser hands no drawing to other programs. It is saved as a file: send that one.');
    } catch (e) {
      // A browser shares only at a press, and the drawings may have taken longer: by the next one they are there.
      if (e.name === 'NotAllowedError') this.toast('It is ready now: press Share once more.');
      else if (e.name !== 'AbortError') this.toast(`Not shared: ${e.message}`);
    }
  }

  // ---- files

  autosaveStatus(message, recovery) {
    Object.assign(this, { message, recovery });
    this.fill();
    if (message) this.toast(message);
  }

  /** Hands on a copy of what is open: without what was deleted, and without the talks. What is open stays so, and saved where it was. */
  async clean(name) {
    try {
      const { blob, missing, told } = await this.mies.write(await this.whole(), [], { clean: true, packed: false });
      this.book(blob, name);
      this.toast(`${told}.`);
      this.without(missing);
    } catch (e) {
      this.toast(`The copy was not made: ${e.message}`);
    }
  }

  /** Saves the book as a file; `given` is another than the one that is open, or its promise. Says whether it did. */
  async download(given = null, name = this.called) {
    try {
      const { blob, missing } = await this.mies.write((await given) ?? this.pad.saved(true));
      this.book(blob, name);
      this.without(missing);
      return true;
    } catch (e) {
      this.toast(`The file was not saved: ${e.message}`);
      return false;
    }
  }

  without(missing) {
    if (missing) this.toast(`${missing} kept picture${missing > 1 ? 's are' : ' is'} not in this browser: saved without`);
  }

  /** The view worked on, without the keys, as wide as asked. */
  async image() {
    const { inch } = this;
    try {
      const seen = await this.inFull(this.wide, { paper: this.paper });
      if (!seen) return;
      const png = await new Promise((done) => seen.toBlob(done));
      if (!png) throw new Error('this browser has no room for a picture of this size');
      this.hand(await atInches(png, inch), `${this.called}.png`);
    } catch (e) {
      this.toast(`No image: ${e.message}`);
    }
  }

  /** The open sheet at true size as 'svg', 'pdf' or 'dxf', or its 'laser' jobs as DXF, written by the files module; the page hands
   *  the bytes on. */
  async sheet(kind) {
    const type = { svg: 'image/svg+xml', pdf: 'application/pdf' }[kind] ?? 'image/vnd.dxf';
    const [asked, ending] = kind === 'laser' ? [`laser ${this.beam}`, ', laser.dxf'] : [kind, `.${kind}`];
    try {
      const { bytes, told } = await this.files.write(asked, this.pad.chrome().sheet, await this.whole());
      this.hand(new Blob([bytes], { type }), `${this.page}${ending}`);
      if (told) this.toast(told);
    } catch (e) {
      this.toast(`No ${kind === 'laser' ? 'laser file' : kind.toUpperCase()}: ${e.message}`);
    }
  }

  /** All pages as one file. What is not as the model has it is shown first, and goes out only when that is chosen (`partial`). */
  async issue(partial = false) {
    try {
      const book = await this.whole();
      const built = (await this.built?.().catch(() => '')) ?? '';
      const { bytes, told } = await this.files.issue(book, built, partial);
      if (bytes.length) {
        // The question of an earlier try is answered.
        if (this.asks?.differs) (this.asks = null), this.again();
        return this.hand(new Blob([bytes], { type: 'application/zip' }), `${this.called} issue.zip`);
      }
      if (!this.open) this.toggle();
      Object.assign(this, { ways: false, asks: { differs: told.split('\n') } });
      this.again();
    } catch (e) {
      this.toast(`Not issued: ${e.message}`);
    }
  }

  /** Every solid of the book as one STEP file, for other programs. */
  async solids() {
    try {
      const { text, left } = await this.step();
      this.hand(new Blob([text], { type: 'model/step' }), `${this.called}.step`);
      if (left.length) this.toast(`Left out: ${left.join('; ')}`);
    } catch (e) {
      this.toast(`No STEP: ${e.message}`);
    }
  }

  /** A book's file. The type says no more than the name: a browser that knows the type would end the name its own way. */
  book(blob, name) {
    this.hand(new Blob([blob], { type: TYPE }), `${name}.mies`);
  }

  /** Gives a file to the browser, which puts it among the downloads. */
  hand(blob, name) {
    const a = h('a', { download: name });
    a.href = URL.createObjectURL(blob);
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }

  async copy() {
    try {
      const text = await this.whole();
      await navigator.clipboard.writeText(text);
      this.toast('The book is on the clipboard');
    } catch (e) {
      this.toast(`Not copied: ${e.message}`);
    }
  }

  pick() {
    // Open to every file: a phone would show an ending it doesn't know as not to be chosen.
    // It stands in the page until the next one: a phone forgets a field that stands nowhere, and the file with it (V493).
    this.chooser?.remove();
    const input = (this.chooser = h('input', { type: 'file', tabindex: -1, style: 'position:fixed;width:1px;height:1px;opacity:0;pointer-events:none' }));
    document.body.append(input);
    input.onchange = () => {
      const file = input.files[0];
      if (file) this.take(file);
    };
    input.click();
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
    if (!this.beside && !this.drawn) return Promise.resolve(bytes()).then((b) => this.load(b));
    this.ask(name, bytes);
  }

  /** The question stands where this window does, which closes for it. */
  ask(name, bytes) {
    this.close();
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
        { text: 'Save this one', icon: 'save', title: 'Save the drawing that is open first', run: () => (this.project ? this.save() : this.download()) },
        { text: 'Cancel', run: () => this.instead.close() },
      ]),
    ]);
  }

  /** A drawing copied as text. */
  pasted(given) {
    const text = given.trim();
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
    this.mies.keep(file.beside, file.packed).catch(() => this.toast('What the file holds beside its book is kept only until this page is closed'));
    this.is(null); // it came from elsewhere: it is no project of this browser yet
    this.close();
    return true;
  }
}
