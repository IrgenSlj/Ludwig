// The chrome, drawn from the pad's chrome state: one rail of rounded-square keys on the left (the file key with the mark at
// its head, the tools and what they draw with) over the foot (undo, redo, the layers and the zoom, one block that
// never wraps, and the close key under it when a host opened the pad), the column and panels they open, the scale
// bar, the hint beside the active tool, the note field and the toast; the keys rest and wake by the display
// settings, and presenting hides them all. Every key sends a command; nothing here decides.

import { Agent } from './agent.js';
import { PART as TALKS } from './talks.js';
import { PART as RULES } from './rules.js';
import { Properties } from './properties.js';
import { Fits } from './fits.js';
import { GridWindow } from './gridwindow.js';
import { Sift } from './sift.js';
import { esc, h, railEdge, tapped } from './dom.js';
import { CopyFields } from './family.js';
import { keyIcon } from './icons.js';
import { key, Column } from './keys.js';
import { Tools } from './tools.js';
import { Modes } from './modes.js';
import { ModeSets } from './modesets.js';
import { Values } from './values.js';
import { Import } from './import.js';
import { Drawings } from './drawings.js';
import { LayerWindow } from './layerwindow.js';
import { Confirm } from './confirm.js';
import { CommandLine } from './line.js';
import { Frames } from './frames.js';
import { FileWindow } from './file.js';
import { Settings } from './settings.js';
import { host, close } from './host.js';
import { Calibrate } from './calibrate.js';
import { Writer } from './writer.js';
import { Rest } from './rest.js';
import { JSON_PART, Mies } from './mies.js';
import { Full } from './full.js';
import { bindZoom } from './zoom.js';

/** The zoom key's choices, each its icon, its name and its command: on a page to scale a step is the next standard scale, else
 * the next zoom. In Ludwig Z and a letter do the same (`pad/zooming.rs`). */
const zooms = (ludwig) => [
  ['zoom_in', 'Closer (=)', 'zoom_in'],
  ['zoom_out', 'Farther (-)', 'zoom_out'],
  ...(ludwig ? [
    ['fit', 'All (Z A)', 'zoom_all'],
    ['select', 'Selection (Z S)', 'zoom_selection'],
    ['rectangle', 'Window (Z W)', 'zoom_window'],
    ['home', 'Home (Z H)', 'zoom_home'],
    ['undo', 'Previous (Z P)', 'zoom_previous'],
  ] : [
    ['fit', 'Show selection or all', 'zoom_selection'],
    ['home', 'Home framing', null],
  ]),
  ['calibrate', 'Screen size', null],
];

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
   * `canvas` is the drawn sheet; `on.mode(m)` acts on a mode the pad sent, `on.launch(key)` on the launch key;
   * `on.pictures` holds the kept pictures' bytes, which a saved file carries, and `on.book` is what the browser keeps the book under.
   */
  constructor(root, send, pad, canvas, screen, plot, on) {
    const $ = (sel) => root.querySelector(sel);
    this.send = send;
    this.on = on;
    this.modeSets = new ModeSets(pad, send, on.mode, on.exact);
    this.modes = new Modes($('#modes'), on.mode, (el) => this.modeSets.show(el));
    this.el = { rail: $('#rail'), foot: $('#foot'), hint: $('#hint'), toastBox: $('#toast'), bar: $('#bar') };
    this.toolMode = $('#tool-mode');
    this.toolMode.addEventListener('click', () => send({ do: 'cycle' }));
    this.taps = $('#taps');
    this.confirm = new Confirm();
    this.copyFields = new CopyFields($('#copy-fields'), send);
    // The numbers the tool takes, each by its name; several go together, in the tool's order.
    this.numbers = [$('#corner-length'), $('#second-number')];
    for (const field of this.numbers) this.listen(field);
    this.column = new Column($('#column'));
    this.tools = new Tools($('#tools'), this.column, send);
    this.values = new Values($('#values'), this.column, send);
    this.drawings = new Drawings($('#drawings'), send, screen, on.ludwig);
    this.calibrate = new Calibrate($('#calibrate'), send);
    this.settings = new Settings($('#settings'), send, (at) => this.calibrate.toggle(at), plot);
    const toast = (t) => this.toast(t);
    const mark = () => this.el.rail.querySelector('.mark');
    this.file = new FileWindow({
      pad, files: on.files, step: on.step, send, toast, view: on.view, sized: on.sized, empty: pad.book(), slot: on.slot, table: on.ludwig ? 'ludwig.projects' : 'ludwig.projects/pad', settings: (at) => this.settings.toggle(at),
      drawing: (file) => this.import.open(file), mies: new Mies({ files: on.files, pictures: on.pictures, named: () => pad.chrome().pictures, name: on.book }), shown: on.shown, beside: on.beside, key: mark,
    });
    this.import = new Import({ pad, files: on.files, fx: on.fx, send, toast, drafting: on.drafting, anchor: mark });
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
    if (on.ludwig) {
      this.sift = new Sift(side, send);
      document.body.style.setProperty('--more-keys', '2'); // the grid's and the layers', at the foot
      this.grid = new GridWindow(side, send, (which) => pad.grid(which), () => this.el.toastBox.textContent);
      this.layers = new LayerWindow(side, send, () => pad.onLayers());
    }
    this.fits = new Fits(send, on.act, () => canvas.getBoundingClientRect());
    this.line = new CommandLine($('#line'), side, send, on.act);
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
    this.full = new Full(file, this.send, (t) => this.toast(t));
    file.onclick = () => this.full.took() || this.file.toggle(file);
    this.el.rail.prepend(file, Object.assign(document.createElement('span'), { className: 'gap' }));
  }

  /** The keys of the foot, under the rail. */
  foot() {
    const plain = (id, title, onclick) => key(false, { title, 'aria-label': title, onclick }, keyIcon(id));
    this.undo = plain('undo', 'Undo (Ctrl Z)', () => this.send({ do: 'undo' }));
    this.redo = plain('redo', 'Redo (Ctrl Shift Z)', () => this.send({ do: 'redo' }));
    const title = this.layers ? 'Drawings: plans, sheets, blocks and traces' : 'Layers: paper, trace and Screen';
    const drawings = plain(this.layers ? 'figure' : 'layers', title, () => this.drawings.toggle(drawings));
    drawings.id = 'drawings-key';
    drawings.setAttribute('aria-haspopup', 'dialog');
    this.zoom = key(false, { 'aria-haspopup': 'true', title: 'Drag up or down to zoom, left or right to pan · double-tap to fit' });
    const act = (id, cmd) => () => {
      if (cmd && cmd !== 'zoom_window') return this.on.act(cmd);
      if (id === 'home') return this.send({ do: 'home' });
      this.column.close(); // for a window it is in the way
      cmd ? this.on.act(cmd) : this.calibrate.toggle(this.zoom);
    };
    const zoomTo = (focus) =>
      this.column.shows(this.zoom)
        ? this.column.close()
        : this.column.show(
            this.zoom,
            zooms(this.on.ludwig).map(([id, name, cmd]) =>
              key(false, { 'aria-label': name, onclick: act(id, cmd) }, `${keyIcon(id)}<span class="name">${esc(name)}</span>`),
            ),
            { named: true, focus, label: 'Zoom' },
          );
    bindZoom(this.zoom, { tap: zoomTo, close: () => this.column.close(), fit: () => this.on.act('zoom_fit'), send: this.on.steer,
      gap: () => this.state?.tap_gap_ms ?? 500 });
    for (const k of [drawings, this.zoom]) k.classList.add('flat'); // they show the drawing's own state, which 3D has none of
    this.el.foot.append(this.redo, this.undo, ...(this.layers ? [this.grid.key, this.layers.key] : []), drawings, this.zoom);
    if (!host) return;
    // The close key keeps the very bottom, under the rail, however the rail wraps.
    const shut = plain('close', `Close: back to ${host}`, close);
    shut.id = 'close';
    document.body.classList.add('hosted');
    document.body.append(shut);
  }

  /** The program's launch key, at the very bottom left as a host's close key: Ludwig's opens the pad. */
  launcher(entry) {
    const title = `${entry.name}: opens in front`;
    this.launchKey = key(false, { title, 'aria-label': title, onclick: () => this.on.launch(entry) }, keyIcon('free'));
    this.launchKey.id = 'launch';
    document.body.classList.add('hosted');
    document.body.append(this.launchKey);
  }

  /** Closes whatever is open over the sheet; says whether anything was. */
  dismiss() {
    return this.fits.close() || this.import.close() || this.column.close() || this.layers?.close() || this.drawings.settings.close() || this.drawings.close() || this.file.close() || this.settings.close() || this.calibrate.close();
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
    // Undo and redo show only when there is something to take back or bring back.
    this.undo.hidden = !s.can_undo;
    this.redo.hidden = !s.can_redo;
    this.tools.render(s);
    this.modes.render([...s.modes, ...(s.own_modes ?? [])]);
    this.modeSets.render();
    // The windows and the switch are dark on a dark sheet, light over 3D.
    const paper = s.sheets.find((sh) => sh.id === s.sheet)?.paper;
    document.body.style.setProperty('--sheet', s.stocks.find((st) => st.id === paper)?.tone ?? '');
    document.body.dataset.ground = s.modes.some((m) => m.on && m.id === '3d') ? '' : paper ?? '';
    if (s.launch && !this.launchKey) this.launcher(s.launch);
    this.values.render(s);
    this.besides();
    this.drawings.render(s);
    this.layers?.render(s);
    this.settings.render(s);
    this.agent.render(s);
    const say = words(s);
    this.line.render(s, say);
    this.properties.render(s); // over the keys of the line and the AI window
    this.grid?.render(s);
    this.sift?.render(s, this.tools.keys.get('select'), this.selects());
    this.fits.render(s);
    this.calibrate.render(s);
    const zoom = s.scale ? `1:${fmt(s.scale)}` : `${Math.round(s.zoom * 100)}%`;
    if (this.zoom.dataset.shows !== zoom) {
      this.zoom.dataset.shows = zoom;
      this.zoom.innerHTML = `<span class="read">${zoom}</span>`;
      this.zoom.setAttribute('aria-label', s.scale ? `Scale ${zoom}` : `Zoom ${zoom}`);
    }
    this.bar(s.bar);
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

  /** Whether Select is in hand. */
  selects() {
    const k = this.tools.active();
    return Boolean(k) && k === this.tools.keys.get('select');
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

  /** A scale bar at the foot beside the rail, where the sheet is to scale: equal parts of a round length. */
  bar(b) {
    const el = this.el.bar;
    const sig = b ? `${b.px.toFixed(1)}|${b.parts}|${b.label}` : '';
    if (el.dataset.shows === sig) return;
    el.dataset.shows = sig;
    el.classList.toggle('on', Boolean(b));
    if (!b) return;
    const part = b.px / b.parts;
    let cells = '';
    for (let i = 0; i < b.parts; i++) cells += `<rect x="${(0.5 + i * part).toFixed(2)}" y=".5" width="${part.toFixed(2)}" height="5"${i % 2 ? '' : ' class="dark"'}/>`;
    el.innerHTML = `<svg width="${Math.ceil(b.px + 1)}" height="6" aria-hidden="true">${cells}</svg><span>${esc(b.label)}</span>`;
    el.setAttribute('aria-label', `Scale bar ${b.label}`);
    el.style.left = `max(${railEdge() + 14}px, calc(var(--part-left, 0px) + 14px))`;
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
    const copies = this.copyFields.render(s);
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
    box.classList.toggle('numeric-tool', numbers.length > 0 || copies);
    // Where no home is kept, Home in the zoom key's menu asks for a window: the menu makes way.
    if (s.zooming && !this.zooming && this.column.shows(this.zoom)) this.column.close();
    this.zooming = s.zooming;
    // Seen in 3D too, but only beside its key: a command of the drawing waits there.
    box.classList.toggle('solids', Boolean(s.zooming || (s.talk.wants && this.tools.active())));
    const on = copies || here && (say !== '' || taps.length > 0);
    box.classList.toggle('on', on);
    box.classList.toggle('latched', s.latched);
    if (!on) return;
    box.firstElementChild.textContent = here ? say : '';
    const k = this.tools.active()?.getBoundingClientRect();
    if (!k) {
      box.style.left = `${railEdge() + 12}px`;
      box.style.top = '12px';
      return;
    }
    // Beside Select stands the key of Choose by.
    const beside = this.sift && !this.sift.key.hidden && this.selects() ? this.sift.key.getBoundingClientRect().right : k.right;
    box.style.left = `${beside + 12}px`;
    box.style.maxWidth = `${innerWidth - beside - 24}px`;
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
