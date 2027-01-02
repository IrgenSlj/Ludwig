// The chrome, drawn from the pad's chrome state: one rail of rounded-square keys on the left (the file key with the mark at
// its head, the tools and what they draw with) over the foot (undo, redo, the layers and the zoom, one block that
// never wraps, and the close key under it when a host opened the pad), the column and panels they open, the scale
// bar, the hint beside the active tool, the note field and the toast; the keys rest and wake by the display
// settings, and presenting hides them all. Every key sends a command; nothing here decides.

import { Agent } from './agent.js';
import { PART as TALKS } from './talks.js';
import { PART as RULES } from './rules.js';
import { Properties } from './properties.js';
import { Ask } from './ask.js';
import { Fits } from './fits.js';
import { GridWindow } from './gridwindow.js';
import { Assist } from './assist.js';
import { Materials } from './materials.js';
import { Sift } from './sift.js';
import { esc, h, railEdge, tapped } from './dom.js';
import { CopyFields } from './family.js';
import { RunFields } from './madeby.js';
import { keyIcon } from './icons.js';
import { key, Column } from './keys.js';
import { Tools } from './tools.js';
import { Modes } from './modes.js';
import { ModeSets } from './modesets.js';
import { Values } from './values.js';
import { Import } from './import.js';
import { Lists } from './lists.js';
import { Confirm } from './confirm.js';
import { makesWay } from './makesway.js';
import { CommandLine } from './line.js';
import { Frames } from './frames.js';
import { PHONE } from './tiles.js';
import { FileWindow } from './file.js';
import { ScaleBar } from './scalebar.js';
import { Scenes } from './scenes.js';
import { Settings } from './settings.js';
import { Calibrate } from './calibrate.js';
import { Writer } from './writer.js';
import { Rest } from './rest.js';
import { JSON_PART, Mies } from './mies.js';
import { Full } from './full.js';
import { bindZoom } from './zoom.js';

/** The zoom key's choices, each its command, whose sign it shows, and its name: on a page to scale a step is the next standard scale, else
 * the next zoom. In brackets what is typed for the same (`pad/zooming.rs`). A right click does it in every view (V437). */
const ZOOMS = [
  ['zoom_in', 'Closer (=)'],
  ['zoom_out', 'Farther (-)'],
  ['zoom_all', 'All (ZA, ZE)'],
  ['zoom_selection', 'Selection (ZS)'],
  ['zoom_window', 'Window (ZW)'],
  ['zoom_home', 'Home (ZH)'],
  ['zoom_previous', 'Previous (ZP)'],
  ['zoom_next', 'Next (ZN)'],
  ['calibrate', 'Screen size'],
];

/** A window is drawn on one view, and the size of the screen is no view's. */
const ONE_VIEW = ['zoom_window', 'calibrate'];

/** A number as it stands in a field; nothing where there is none. */
const shown = (n) => (n == null ? '' : String(Number(n.toPrecision(10))));

/** What stands beside the key in hand: the pen that stays down, what the tool wants, and what held a length back. */
const words = ({ latched, lift, talk, status }) => [
  latched && (lift === 'press' ? 'Pen down · tap to lift' : 'Pen down · double tap to lift'),
  talk.wants,
  status.limited_length != null && `Radius limited to ${shown(status.limited_length)}`,
].filter(Boolean).join(' · ');

export class Chrome {
  /**
   * `send(cmd)` runs a pad command and says whether the pad took it; `pad.book()` gives the book's text;
   * `canvas` is the drawn sheet;
   * `on.pictures` holds the kept pictures' bytes, which a saved file carries, and `on.book` is what the browser keeps the book under.
   */
  constructor(root, send, pad, canvas, screen, on) {
    const $ = (sel) => root.querySelector(sel);
    this.send = send;
    this.on = on;
    const take = (m) => send({ do: 'mode', mode: m.id });
    this.modeSets = new ModeSets(pad, send, take);
    this.modes = new Modes($('#modes'), take, (el) => this.modeSets.show(el));
    this.el = { rail: $('#rail'), foot: $('#foot'), hint: $('#hint'), values: $('#values'), toastBox: $('#toast') };
    this.toolMode = $('#tool-mode');
    this.toolMode.addEventListener('click', () => send({ do: 'cycle' }));
    this.taps = $('#taps');
    this.el.hint.addEventListener('scroll', () => this.further(), { passive: true });
    makesWay(this.el.hint);
    this.confirm = new Confirm();
    this.copyFields = new CopyFields($('#copy-fields'), send);
    this.runFields = new RunFields($('#run-fields'), send);
    // The numbers the tool takes, each by its name; several go together, in the tool's order.
    this.numbers = [$('#corner-length'), $('#second-number')];
    for (const field of this.numbers) this.listen(field);
    this.column = new Column($('#column'));
    this.tools = new Tools($('#tools'), this.column, send);
    this.values = new Values($('#values'), this.column, send);
    this.calibrate = new Calibrate($('#calibrate'), send);
    this.settings = new Settings($('#settings'), send, (at) => this.calibrate.toggle(at));
    const toast = (t) => this.toast(t);
    const mark = () => this.el.rail.querySelector('.mark');
    this.file = new FileWindow({
      pad, whole: on.whole, files: on.files, step: on.step, built: on.built, send, toast, view: on.view, sized: on.sized, empty: pad.book(), slot: on.slot, table: 'ludwig.projects', settings: (at) => this.settings.toggle(at),
      drawing: (file) => this.import.open(file), mies: new Mies({ pad, files: on.files, pictures: on.pictures, named: () => pad.chrome().pictures, name: on.book }), shown: on.shown, beside: on.beside, key: mark,
    });
    this.import = new Import({ pad, files: on.files, fx: on.fx, send, toast, anchor: mark });
    this.writer = new Writer($('#note'), send);
    const side = new Frames(() => this.folded());
    const { mies } = this.file;
    const keep = (name, text) => {
      mies.put(name, JSON_PART, text).catch(() => toast('This browser does not keep it: save the project as a file'));
      on.beyond();
    };
    this.agent = new Agent($('#agent'), side, send, { talks: (text) => keep(TALKS, text), rules: (text) => keep(RULES, text) });
    // The talks of a book come with it, and what holds for it.
    mies.came = async () => {
      const { beside } = mies;
      const both = await Promise.all([mies.text(TALKS), mies.text(RULES)]);
      if (mies.beside === beside) this.agent.reads(...both);
    };
    mies.came();
    this.properties = new Properties(side, send, (...asked) => pad.chosen(...asked), on.solids, () => this.el.toastBox.textContent);
    this.assist = new Assist(side, send);
    this.materials = new Materials(side, send, on.solids, () => this.properties.alone);
    this.scenes = new Scenes(side, send, on.views);
    this.sift = new Sift(side, send);
    this.grid = new GridWindow(side, send, (which) => pad.grid(which), () => this.el.toastBox.textContent);
    this.lists = new Lists(side, send, { held: () => pad.onLayers(), grid: () => this.grid.toggle(), space: on.space, draw: on.draw, over: on.over, behind: on.behind, screen, hung: { pictures: on.pictures, hand: (blob, name) => this.file.hand(blob, name), say: (text) => this.toast(text) } });
    this.grid.frame.by = this.lists.key;
    this.scale = new ScaleBar($('#bar'), side, this.lists.key, (shown) => this.shows(shown));
    this.fits = new Fits(send, on.act, () => canvas.getBoundingClientRect());
    this.ask = new Ask(() => canvas.getBoundingClientRect());
    this.line = new CommandLine($('#line'), side, send, on.act, () => pad.chrome().line);
    this.rest = new Rest();
    this.state = null;
    this.head();
    this.foot();
  }

  /** The file key at the rail's head: the mark, opening save, open, export and the settings; held, full screen; tapped three times, presenting. */
  head() {
    const title = 'File: save, open, export, settings · hold for full screen (F) · three taps to present (Shift F)';
    const file = key(true, { title, 'aria-label': title, 'aria-haspopup': 'dialog' });
    file.classList.add('mark');
    file.innerHTML = document.getElementById('mark').innerHTML;
    this.full = new Full(file, this.send, (t) => this.toast(t), () => this.scenes.names?.length);
    file.onclick = () => this.full.took() || this.file.toggle(file);
    this.el.rail.prepend(file, Object.assign(document.createElement('span'), { className: 'gap' }));
  }

  /** The keys of the foot, under the rail, the same in every mode (V273): from the edge up zoom, layers, undo, redo. */
  foot() {
    const plain = (id, title, onclick) => key(false, { title, 'aria-label': title, onclick }, keyIcon(id));
    this.undo = plain('undo', 'Undo (Ctrl Z)', () => this.send({ do: 'undo' }));
    this.redo = plain('redo', 'Redo (Ctrl Shift Z)', () => this.send({ do: 'redo' }));
    this.zoom = key(false, { 'aria-haspopup': 'true', title: 'Drag up or down to zoom, left or right to pan · double-tap to fit · right click: all in every view' });
    const each = (id) => (e) => (e.preventDefault(), this.on.zoomEach(id));
    this.zoom.oncontextmenu = each('zoom_extents');
    const act = (id) => () => {
      if (ONE_VIEW.includes(id)) this.column.close(); // it is in the way
      id === 'calibrate' ? this.calibrate.toggle(this.zoom) : this.on.act(id);
    };
    const sign = (id, name) => `${keyIcon(id)}<span class="name">${esc(name)}</span>`;
    const zoomTo = (focus) =>
      this.column.shows(this.zoom)
        ? this.column.close()
        : this.column.show(
            this.zoom,
            ZOOMS.map(([id, name]) =>
              ONE_VIEW.includes(id)
                ? key(false, { 'aria-label': name, onclick: act(id) }, sign(id, name))
                : key(false, { 'aria-label': name, title: 'Right click: in every view', onclick: act(id), oncontextmenu: each(id) }, sign(id, name)),
            ),
            { named: true, focus, label: 'Zoom' },
          );
    bindZoom(this.zoom, { tap: zoomTo, close: () => this.column.close(), fit: () => this.on.act('zoom_fit'), send: this.on.steer,
      gap: () => this.state?.tap_gap_ms ?? 500 });
    this.el.foot.append(this.redo, this.undo, this.lists.key, this.zoom);
  }

  /** Closes whatever is open over the sheet; says whether anything was. */
  dismiss() {
    return this.fits.close() || this.import.close() || this.column.close() || this.lists.close() || this.file.close() || this.settings.close() || this.calibrate.close();
  }

  /** The switch of the modes stands beside the tools, and stays there as the value keys come and go: where a short window
   * gives those a column of their own, it begins under the switch. */
  besides() {
    const { tray } = this.values;
    const tools = railEdge('#rail .key.mark, #tools .key, #foot .key');
    tray.classList.remove('under');
    tray.classList.toggle('under', !tray.classList.contains('near') && tray.getBoundingClientRect().left >= tools);
    this.modes.place(tools + 12);
  }

  render(s) {
    this.state = s;
    this.undo.disabled = !s.can_undo;
    this.redo.disabled = !s.can_redo;
    this.tools.render(s);
    this.modes.render([...s.modes, ...(s.own_modes ?? [])]);
    this.modeSets.render();
    // The windows and the switch are dark on a dark sheet, light over 3D.
    const sheet = s.sheets.find((sh) => sh.id === s.sheet);
    const paper = sheet?.paper, stock = s.stocks.find((st) => st.id === paper);
    document.body.style.setProperty('--sheet', stock?.tone ?? '');
    // Dark paper that ends: keys at the window's edge may lie beside it.
    document.body.classList.toggle('dark-ends', Boolean(!s.in_space && stock?.dark && sheet.format !== 'endless'));
    document.body.dataset.ground = s.in_space ? '' : paper ?? '';
    this.values.render(s);
    this.besides();
    this.lists.render(s);
    this.settings.render(s);
    this.agent.render(s);
    const say = words(s);
    this.line.render(s, say);
    this.properties.render(s); // over the keys of the line and the AI window
    this.grid.render(s);
    this.sift.render(s);
    this.assist.render(s);
    this.materials.render(s);
    this.scenes.render(s);
    this.fits.render(s);
    this.ask.render(s);
    this.calibrate.render(s);
    // The scale is the drawing's: 3D has none.
    const zoom = document.body.dataset.ground === '' ? '' : s.scale ? `1:${fmt(s.scale)}` : `${Math.round(s.zoom * 100)}%`;
    if (this.zoom.dataset.shows !== zoom) {
      this.zoom.dataset.shows = zoom;
      this.zoom.innerHTML = zoom ? `<span class="read">${zoom}</span>` : keyIcon('zoom_in');
      this.zoom.setAttribute('aria-label', `${s.scale && zoom ? 'Scale' : 'Zoom'} ${zoom}`.trim());
    }
    document.body.classList.toggle('no-letters', !s.display.shown.letters);
    this.scale.render(s.bar, s.display.shown);
    this.hint(s, say);
    this.full.render(s);
    if (s.presenting) this.dismiss();
    this.rest.render(s.display, s.presenting);
    if (s.values_at) this.rest.stay('values'); // afloat at the pointer: awake, and held so (rest.js)
    this.writer.show(s.status.editing, s.ink_shown);
    if (s.notice && s.notice.seq !== this.noticeSeq) {
      this.noticeSeq = s.notice.seq;
      this.toast(s.notice.text);
    }
  }

  /** Changes what the page shows beside the drawing; the rest of the record stays. */
  shows(what) {
    const { display } = this.state;
    this.send({ do: 'display', display: { ...display, shown: { ...display.shown, ...what } } });
  }

  /** A window at the right opened or folded: what the tool wants stands in the command line only while that is open. */
  folded() {
    if (!this.state) return;
    this.hint(this.state, words(this.state));
  }

  /** The view moved. */
  view(m) {
    this.writer.view(m);
  }

  /** A field for a number of the tool in hand. */
  listen(field) {
    field.addEventListener('input', () => {
      const typed = this.numbers.filter((f) => !f.hidden);
      const [one] = typed;
      const text = typed.length > 1
        ? JSON.stringify(typed.map((f) => (Number.isNaN(f.valueAsNumber) ? null : f.valueAsNumber)))
        : one.validity.badInput ? '-' : one.value === '' ? '' : String(one.valueAsNumber);
      this.send({ do: 'text', text });
    });
    field.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter' && event.key !== 'Escape') return;
      field.blur();
      if (event.key === 'Escape') this.send({ do: 'cancel' });
      else if (this.own && field.value !== '' && this.numbers.filter((f) => !f.hidden).length === 1) this.send({ do: 'typed', text: field.value });
      event.preventDefault();
      event.stopPropagation();
    });
  }

  /** What the tool in hand says of itself (`talk`), beside its key: what it wants next, the way Tab changes and the
   * numbers it takes. While the command line is open, not folded, it is said there. */
  hint(s, say) {
    const { settings } = s.talk;
    const box = this.el.hint;
    const run = this.runFields.render(s);
    const fields = this.copyFields.render(s) || run;
    const here = !(this.line.frame.open && !s.latched);
    const way = here && settings.find((t) => t.ways || 'is' in t);
    this.toolMode.hidden = !way;
    if (way) {
      this.toolMode.textContent = way.ways ? way.ways[way.on].name : `${way.name}: ${way.is ? 'yes' : 'no'}`;
      if (way.ways) this.toolMode.removeAttribute('aria-pressed');
      else this.toolMode.setAttribute('aria-pressed', String(way.is));
    }
    // Under a finger: what a keyboard would press, each a key.
    const taps = here ? (s.talk.taps ?? []).filter((t) => t.name !== 'Confirm') : [];
    const things = s.talk.taps?.find((t) => t.name === 'Confirm');
    this.confirm.has({ things: things ? { words: s.talk.wants.split(' · ')[0], does: () => this.send(things.sends) } : null });
    const names = taps.map((t) => t.name + (t.is ?? '')).join();
    if (this.taps.dataset.shows !== names) {
      this.taps.dataset.shows = names;
      this.taps.replaceChildren(...taps.map((t) => tapped(t, this.send)));
    }
    const numbers = here ? settings.filter((t) => t.unit) : [];
    // As many fields as the tool that asks for the most.
    while (this.numbers.length < numbers.length) {
      const last = this.numbers.at(-1).parentElement;
      const label = last.cloneNode(true);
      last.after(label);
      const field = label.querySelector('input');
      field.removeAttribute('id');
      this.listen(field);
      this.numbers.push(field);
    }
    this.numbers.forEach((field, i) => {
      const n = numbers[i];
      field.hidden = field.parentElement.hidden = !n;
      if (!n) return;
      const label = n.name + ({ length: ', mm', angle: ', °', scale: ' 1:' }[n.unit] ?? '');
      field.previousElementSibling.textContent = label;
      field.title = label;
      field.setAttribute('aria-label', field.title);
      field.min = n.least ?? '';
      field.step = n.unit === 'count' ? '1' : 'any';
      field.required = !n.pointer; // with nothing typed the pointer says
      // Not under the hand that types in it, unless another command has come.
      if (field !== document.activeElement || this.numbersOf !== s.tool) field.value = shown(n.number);
    });
    this.numbersOf = s.tool;
    this.own = here && s.talk.own; // a number alone is the tool's next step
    box.classList.toggle('numeric-tool', numbers.length > 0 || fields);
    // Where no home is kept, Home in the zoom key's menu asks for a window: the menu makes way.
    if (s.zooming && !this.zooming && this.column.shows(this.zoom)) this.column.close();
    this.zooming = s.zooming;
    // Seen in 3D too, but only beside its key: a command of the drawing waits there.
    box.classList.toggle('solids', Boolean(s.zooming || run || (s.talk.wants && this.tools.active())));
    const on = fields || here && (say !== '' || taps.length > 0);
    box.classList.toggle('on', on);
    box.classList.toggle('latched', s.latched);
    if (!on) return;
    box.firstElementChild.textContent = here ? say : '';
    // On a phone it is a row at the foot (over.css), at its start again for another tool.
    const strip = innerWidth <= PHONE;
    if (strip) {
      box.style.left = box.style.top = box.style.maxWidth = '';
      if (this.stripOf !== s.tool) box.scrollLeft = 0;
    }
    this.stripOf = s.tool;
    this.further();
    if (strip) return;
    const k = this.tools.active()?.getBoundingClientRect();
    if (!k) {
      box.style.left = `${railEdge() + 12}px`;
      box.style.top = '12px';
      return;
    }
    const top = k.top + k.height / 2 - box.offsetHeight / 2;
    // Where what one draws with stands beside the tools, the words begin after it, not over it.
    const own = this.el.values.getBoundingClientRect();
    const right = own.width && own.top < top + box.offsetHeight && own.bottom > top ? Math.max(k.right, own.right) : k.right;
    box.style.left = `${right + 12}px`;
    box.style.maxWidth = `${innerWidth - right - 24}px`;
    box.style.top = `${top}px`;
  }

  /** Whether the row of a phone goes on past its end. */
  further() {
    const box = this.el.hint;
    box.classList.toggle('more', innerWidth <= PHONE && box.scrollLeft + box.clientWidth < box.scrollWidth - 2);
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
