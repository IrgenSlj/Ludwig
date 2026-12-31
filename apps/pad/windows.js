// The parts of Ludwig's window (W3): up to four views of the one book, 2D and 3D, side by side. The drawing worked on
// keeps the whole canvas and is told which part of it is in sight; the other parts lie over it. Another drawing is painted
// on a canvas of its own from the pad's `pane`, which reads the book when it is painted; the 3D views are solid.js's. A press
// on another drawing works on that one. This file holds what lies where, and the view key (viewkey.js) at the top right of
// each part; what each view shows is the module's.

import { picture } from './picture3d.js';
import { TAP, listen } from './pointer3d.js';
import { Cursor } from './cursor.js';
import { Painter } from './paint.js';
import { GridNames, sameLine } from './gridnames.js';
import { GridSpace } from './gridspace.js';
import { scrolls } from './input.js';
import { h } from './dom.js';
import { Live } from './live.js';
import { DISPLAY } from './screen.js';
import { Beneath } from './under3d.js';
import { FREE, PLACES, SHAPES, SHAPE_FOR, besides, boxes, dragged, edges, flat, free, inSpace, mixed, named, plain, read, same, shaped, straightened, titled } from './setup.js';
import { ViewKeys } from './viewkey.js';
import { walkNote } from './walks.js';

const STORE = 'ludwig.window/1';
/** A window narrower than this, px, shows the part worked on alone. */
const NARROW = 700;
/** The number of the view that only makes pictures: the window shows three others at most. */
const SITTER = 3;
const PERSPECTIVE = 4;

function stored(at) {
  try {
    return JSON.parse(localStorage.getItem(at)) ?? {};
  } catch {
    return {}; // blocked, or not ours: one view, as at first
  }
}

const lay = (el, [x, y, width, height]) => Object.assign(el.style, { left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px` });

export class Windows {
  /** `send(cmd)` runs a command, `fx(bits)` takes effects, `row(args)` calls the row that keeps views; `apart` ends the name
   * the set-up is kept under, for a project that is kept apart from the person's own. `lines` is told the lines of the grid that
   * stand out on the drawing. */
  constructor(doc, { pad, painter, solids, send, fx, row, apart, lines }) {
    this.at = STORE + apart;
    Object.assign(this, { pad, painter, solids, send, fx, row, rows: lines });
    this.root = doc.documentElement;
    this.el = doc.getElementById('parts');
    this.free = h('div', { class: 'free-edge' });
    doc.getElementById('solid').after(this.free);
    this.cursor = new Cursor(this.root);
    this.cursor.watch(painter.canvas, (at) => this.over(at));
    // Before the press goes to the pad: a finger comes without having moved there.
    painter.canvas.addEventListener('pointerdown', (e) => {
      const r = painter.canvas.getBoundingClientRect();
      const at = [e.clientX - r.left, e.clientY - r.top];
      if (e.button) return void this.onName(at);
      this.over(at);
      this.press(this.painter.names?.over ?? []);
    }, true);
    for (const end of ['pointerup', 'pointercancel']) painter.canvas.addEventListener(end, (e) => (this.press([]), e.pointerType === 'touch' && this.lit([])));
    painter.canvas.addEventListener('pointerleave', () => this.lit([]));
    this.s = null; // the pad's last chrome
    this.now = null; // the set-up in sight, once the book is there
    this.last = null; // the last one of several parts
    this.wanted = null; // the one a program asked for while the person does not go along: `{ setup, by }`, the AI window's tab it came by
    this.deep = null; // the 3D view last in sight, and the drawing last worked on, for the switch
    this.drawn = null;
    this.panes = []; // the other drawings: `{ canvas, painter, part }`, by the pad's number for each
    this.finger = matchMedia('(pointer: coarse)');
    this.live = new Live(); // what the person shares from elsewhere, in one part
    this.el.append(this.live.el);
    this.stand = []; // the lines of the grid that stand out, under the pointer or by their row
    solids.grid = new GridSpace(doc.getElementById('solid-names'), solids, {
      told: (line) => this.lit([this.onLine(line)].filter(Boolean)),
      chooses: () => this.s?.current === 'select',
    });
    this.eyes = []; // what takes the pointer over each 3D part, by the part's place
    this.own = []; // the set-ups a person made: `{ name, setup }`
    this.hidden = []; // those the view key does not offer: a shape's id, or `own:` and a name
    this.keys = new ViewKeys(doc, this);
    this.turned = false; // a sketch was laid over the model, and is to be painted at once
    this.beneath = new Beneath(solids, {
      read: (all) => [pad.parts(), pad.figures(all)],
      dress: () => [this.deep, ...(this.now?.parts ?? []), ...(this.last?.parts ?? [])].find((p) => p && inSpace(p))?.dress,
      again: () => {
        for (const p of [painter, ...this.panes.map((pane) => pane.painter)]) p.again();
        fx(1);
      },
    });
    this.lines = ['both', 'x', 'y', 'below', 'right'].map((of) => this.line(of)); // the first lies over the others
  }

  /** The book is there: the set-up of last time, or one view. */
  start() {
    const { now, last, own, hidden } = stored(this.at);
    this.own = (Array.isArray(own) ? own : []).map((o) => ({ name: String(o?.name), setup: read(o?.setup) })).filter((o) => o.setup);
    this.hidden = Array.isArray(hidden) ? hidden.map(String) : [];
    const s = (this.s = this.pad.chrome());
    this.last = read(last);
    this.now = read(now) ?? { shape: 'one', parts: [this.solid ? { place: PERSPECTIVE } : { sheet: s.sheet }], worked: this.solid ? -1 : 0 };
    this.tidy();
    if (s.sheets.length === 1 && mixed(this.now)) this.besideSolids(); // a new project, opened as the last one was left
    this.set(this.now);
  }

  /** Whether the pad is in 3D, where no drawing is in sight. */
  get solid() {
    return this.s.modes.some((m) => m.on && m.id === '3d');
  }

  get worked() {
    return this.now.parts[this.now.worked];
  }

  /** What a part shows, by its name. */
  name(part) {
    if (flat(part)) return titled(this.s.sheets.find((sh) => sh.id === part.sheet));
    const cut = part.cut !== undefined && this.s.sheets.find((sh) => sh.id === part.cut);
    return part.live ? 'Live' : part.kept ?? `${cut ? `${titled(cut)} in 3D` : PLACES[part.place]}${part.turned ? (part.turned === true ? ', turned' : `, ${part.turned}`) : ''}`;
  }

  /** A sheet that is gone gives its part to the drawing worked on, and one that cut a view of 3D cuts it no more. */
  tidy() {
    const has = (id) => this.s.sheets.some((sh) => sh.id === id);
    for (const p of [...this.now.parts, ...(this.last?.parts ?? [])]) {
      if (flat(p) && !has(p.sheet)) p.sheet = this.s.sheet;
      if (p.cut !== undefined && !has(p.cut)) delete p.cut;
    }
  }

  /** The pad said how it stands. */
  render(s) {
    this.s = s;
    // Match in the Properties window takes a look: a place is clicked, with that sign.
    this.cursor.show(s.status.likens ? { ...s, current: 'match', picks: false } : s);
    // The 2D mode in hand, one of one's own or not, is the one a drawing comes back in.
    this.flat = [...s.modes, ...(s.own_modes ?? [])].find((m) => m.on && m.id !== '3d')?.id ?? this.flat;
    if (!this.now) return;
    this.tidy();
    if (this.wanted && this.wanted.by !== s.ai.tab) this.wanted = null; // whoever asked is gone
    if (this.wanted && !s.ai.views) return this.take(); // the person goes along again
    const { worked, solid } = this;
    if (this.now.over && !s.modes.some((m) => m.on && m.id === 'sketch') && this.uncovers()) return;
    if (solid === Boolean(worked)) {
      if (!solid && s.modes.some((m) => m.on && m.id === 'sketch') && this.sketch()) return;
      // The switch was pressed. Where a view of that mode is in sight it is the one in hand now, and the others stay.
      const there = this.parts.length > 1 && this.parts.filter(solid ? inSpace : flat);
      if (there?.length) return solid ? this.space() : this.work(this.now.parts.indexOf(there.includes(this.drawn) ? this.drawn : there[0]));
      // Else the window is that mode's alone, and the set-up stays for the view key.
      return this.whole(solid ? this.now.parts.find(inSpace) ?? this.deep ?? { place: PERSPECTIVE } : Object.assign(this.drawn ?? {}, { sheet: s.sheet }));
    }
    if (worked && worked.sheet !== s.sheet) {
      const other = this.now.parts.find((p) => p !== worked && p.sheet === s.sheet);
      // The window went along with an agent: the part that shows its sheet is worked on, and each keeps what it shows.
      if (other && s.ai?.along) return this.work(this.now.parts.indexOf(other));
      // Opened elsewhere, such as in the layers: a part that had it gets what was worked on.
      if (other) other.sheet = worked.sheet;
      worked.sheet = s.sheet;
      this.set(this.now);
    }
    this.keys.render();
    this.named(this.painter, -1, this.worked);
    this.panes.forEach(({ painter, part }, at) => part && this.named(painter, at, part));
    this.ground();
  }

  /** Lays a sketch over the model as the view of 3D last touched shows it, or goes on with the one from there; `anew` lays another.
   * Whether it did: not where no solid is in sight, or a sketch over the model is in hand already. */
  sketch(anew = false) {
    const { solids } = this;
    const { eye } = solids;
    const on = this.pad.chrome();
    if (!eye || !solids.x || !solids.gl || !solids.rows.some((r) => r.places?.length)) return false;
    if (!anew && on.sheets.find((sh) => sh.id === on.sheet)?.under) return false;
    solids.trips.stop(eye);
    const { parts, over = parts.length > 1 ? { at: parts.findIndex(flat), sheet: parts.find(flat)?.sheet } : undefined } = this.now;
    if (!this.send({ do: 'sketch_view', ...solids.from(eye), anew })) return false;
    this.turned = true;
    this.s = this.pad.chrome();
    this.whole(Object.assign(this.drawn ?? {}, { sheet: this.s.sheet }), over);
    return true;
  }

  /** The sketch is left that took the place of several views: they are back, the drawing among them with the sheet it had, and it
   * is worked on unless 3D is. Whether they are: a drawing was not among them, and one is to be worked on. */
  uncovers() {
    const { last, solid } = this;
    const { at, sheet } = this.now.over;
    delete this.now.over;
    const drawing = last?.parts[at];
    if (!last || (!drawing && !solid)) return false;
    if (drawing) drawing.sheet = solid ? sheet : this.s.sheet;
    last.worked = solid ? -1 : at;
    this.tidy();
    this.set(last);
    return true;
  }

  /** The names on the lines of the grid in 3D. */
  ground() {
    const ends = this.solids.on ? this.pad.groundEnds() : { ends: [], shift: null };
    this.solids.grid.set({ ...ends, ...this.about(), finger: this.finger.matches });
  }

  /** What a click at this point of the drawing takes; a line of the grid there answers, and so does its name. */
  over(at) {
    const { names } = this.painter;
    if (!names?.ends.length) return this.pad.takes(at);
    const name = this.onName(at);
    const held = this.pad.takes(at);
    const takes = name && held >= 0 ? 1 : held;
    this.lit([name ?? names.ends[takes - 2]].filter(Boolean));
    return takes;
  }

  /** The line of the grid whose name is there; the pad is told, so that a press takes it. */
  onName(at) {
    return this.onLine(this.s?.current === 'select' ? this.painter.names?.at(at) ?? null : null);
  }

  /** The pad is told once which line the pointer is on. */
  onLine(line) {
    if (!sameLine(line, this.under)) this.send({ do: 'on_name', ...(line && { grid: line.grid, key: line.key }) });
    this.under = line;
    return line;
  }

  /** The names of these lines are pressed, until they are let go. */
  press(lines) {
    const { names } = this.painter;
    if (!names || lines.length + names.pressed.length === 0) return;
    names.pressed = lines;
    this.painter.again();
    this.painter.frame();
  }

  /** Has these lines of the grid stand out on the drawing. */
  lit(lines) {
    if (lines.length === this.stand.length && lines.every((line, i) => sameLine(line, this.stand[i]))) return;
    this.stand = lines;
    this.solids.grid.lit(lines);
    if (this.painter.names) {
      this.painter.names.over = lines;
      this.painter.again();
      this.painter.frame();
    }
    this.rows(lines);
  }

  /** The same for the lines of a grid that are called so. */
  litBy(grid, called) {
    const ends = this.solids.on ? this.solids.grid.now.ends : this.painter.names?.ends ?? [];
    this.lit(ends.filter((end) => end.grid === grid && called.includes(end.name)));
  }

  /** The names on the lines of the grid that a part shows, and the model under a sketch over it: of the drawing worked on, with -1, or
   * of a pane. */
  named(painter, at, part) {
    painter.model = this.beneath.of(part && this.s.sheets.find((sh) => sh.id === part.sheet)?.under);
    const names = (painter.names ??= new GridNames());
    names.next = () => {
      painter.again();
      this.soon ??= requestAnimationFrame(() => {
        this.soon = null;
        this.painter.frame();
        for (const pane of this.panes) if (pane.part) pane.painter.frame();
      });
    };
    Object.assign(names, part ? this.pad.gridEnds(at) : { ends: [], shift: null });
    painter.again();
    if (!names.ends.length) return;
    const { taken, picked } = this.about();
    const [x, y, width, height] = part.box ?? [0, 0, painter.canvas.clientWidth, painter.canvas.clientHeight];
    const [left, top] = at < 0 ? [0, 0] : [x, y]; // a pane has a canvas of its own
    Object.assign(names, {
      room: [x - left, y - top, x - left + width, y - top + height],
      taken: taken.map((b) => [b[0] - left, b[1] - top, b[2] - left, b[3] - top]),
      finger: this.finger.matches,
      picked,
    });
  }

  /** What is chosen of the grid, and the boxes of all keys that lie on the views, in px of the window; a panel hides what is under it. */
  about() {
    const { grid, grid_lines: lines = [] } = this.s.status;
    const keys = [...document.querySelectorAll('button, #bar')].filter((el) => !el.closest('.panel'));
    const over = keys.map((el) => el.getBoundingClientRect()).filter((r) => r.width);
    return {
      taken: over.map((r) => [r.left, r.top, r.right, r.bottom]),
      picked: (end) => end.grid === grid && (!lines.length || lines.includes(end.key)),
    };
  }

  /** Gives a part the whole window; the live one takes the whole screen, for something is always worked in. */
  whole(part, over) {
    if (part.live) return this.live.full();
    if (this.now.parts.length > 1) this.last = this.now;
    this.set({ shape: 'one', parts: [part], worked: flat(part) ? 0 : -1, over });
  }

  /** A double tap on a part's key: the whole window, or again the set-up before; without one, two side by side. */
  toggle(part) {
    if (this.now.parts.length > 1) return this.whole(part);
    if (!this.last) return this.shape('beside');
    const at = this.last.parts.indexOf(part);
    if (at >= 0 && flat(part)) this.last.worked = at;
    this.set(this.last);
  }

  /** For what is built before one's eyes: 3D from the view called Home above the drawing, or 3D alone where there is room for one. */
  stage() {
    const solid = { kept: 'Home' };
    if (this.painter.canvas.clientWidth < NARROW) return this.set({ shape: 'one', parts: [solid], worked: -1 });
    this.set(read({ shape: 'above', parts: [solid, { sheet: this.pad.chrome().sheet }], worked: 1 }));
  }

  /** Has the window take another shape, with what it shows now in it. */
  shape(shape) {
    if (this.now.parts.length > 1 && SHAPES[shape].count === 1) this.last = this.now;
    const next = () => shaped(shape, this.now, this.last, this.s.sheet, this.seen);
    if (mixed(next()) && !mixed(this.now)) this.besideSolids();
    this.set(next());
  }

  /** 3D stands beside the drawing worked on: an empty page gives way to a drawing of the model (V390). */
  besideSolids() {
    this.send({ do: 'beside_solids' });
    this.s = this.pad.chrome();
    if (this.worked) this.worked.sheet = this.s.sheet;
  }

  /**
   * A program asks what is in sight, or for other views (docs/AGENT.md): `shape`, one of SHAPES, and `show`, what its
   * parts show by name; and to have the first view of 3D go round so many degrees (`orbit`), about what is named (`about`, or the box
   * `within`), or come near that, and all of it in so many `seconds`. With a `picture` alone those are of the picture, and the
   * window stays. Answers the same of what is in sight, with a `note` where that is not what it asked for.
   */
  asked({ shape, show, orbit, about, seconds, picture: only, within }) {
    const stays3d = only !== undefined && !show && orbit === undefined;
    const to = stays3d ? undefined : (about ?? within);
    const { now, s } = this;
    const here = [...now.parts, ...(this.last?.parts ?? [])];
    const parts = [];
    const goes = []; // the views of 3D in sight that look from somewhere else, each with where
    const tos = (show ?? []).map((name) => named(name, s.sheets, () => this.keptNames()));
    const spare = now.parts.filter((p) => inSpace(p) && !tos.some((to) => to && same(p, to)));
    for (const [i, name] of (show ?? []).entries()) {
      const to = tos[i];
      if (!to) return { refused: { code: 'no_view', message: `no view is called \`${name}\`: name a sheet by its id, or ${[...PLACES, ...this.keptNames()].join(', ')}` } };
      const there = here.find((p) => same(p, to) && !parts.includes(p)); // it stays as the person turned it
      const moved = !there && inSpace(to) && spare.shift(); // another view of 3D goes there, as by hand
      if (moved) goes.push([moved, to]);
      parts.push(there ?? (moved || to));
    }
    let said = {};
    // The live view is the person's: it stays beside what a program shows, where there is room.
    const live = show && this.live.stream && now.parts.find((p) => p.live);
    if (live && !parts.includes(live) && parts.length < 4) parts.push(live), (shape = undefined);
    if (show && parts.every((p) => p.live)) return { refused: { code: 'no_view', message: 'the live view is never alone: name a drawing or a view of 3D beside it' } };
    if ((orbit !== undefined || to !== undefined) && !(show ? parts : now.parts).some(inSpace)) return { refused: { code: 'no_view', message: `there is no view of 3D to move in: name one in \`show\`, one of ${[...PLACES, ...this.keptNames()].join(', ')}` } };
    if (to !== undefined && this.solids.x && !this.solids.name(to)) return { refused: this.nobody(to) };
    const move = () => {
      const v = this.now.parts.find(inSpace);
      const turns = orbit !== undefined;
      const then = () => v && (turns ? this.solids.round(v, { degrees: orbit, seconds, to: to ?? null }) : to !== undefined && this.solids.comes(v, to, seconds));
      // A walk that is named goes, also where the view is at it already or comes into sight with it.
      for (const p of turns || to !== undefined ? [] : parts) {
        if (p.kept === undefined || goes.some(([part]) => part === p)) continue;
        if (!now.parts.includes(p)) this.solids.walks(p, seconds);
        else if (this.solids.walk(p.kept)) this.solids.go(p, p.kept, seconds);
      }
      for (const [part, at] of goes) this.solids.go(part, at.kept ?? at.place, turns || to !== undefined ? undefined : seconds, part === v ? then : undefined);
      if (!goes.some(([part]) => part === v)) then();
      this.keep();
    };
    // What only moves in a view of 3D that is in sight touches nothing the person draws in: it waits for nobody.
    const stays = (!shape || shape === now.shape) && (!show || (parts.length === now.parts.length && parts.every((p, i) => p === now.parts[i])));
    if (stays) move();
    else if (shape || show) {
      const setup = show ? shaped(shape ?? SHAPE_FOR[parts.length], { parts, worked: -1 }, now, s.sheet, this.seen) : shaped(shape, now, this.last, s.sheet, this.seen);
      if (setup.shape === now.shape) Object.assign(setup, { x: now.x, y: now.y }); // as wide as the person made them
      this.wanted = { setup, by: s.ai.tab, move };
      said = this.take();
      if (said.refused) return said;
    }
    const alone = this.parts.length < this.now.parts.length && 'the window is narrow and shows one view at a time';
    const note = said.waiting ? 'the person is drawing, so the window stays: your views come when they go along with you' : alone || tos.flatMap((to) => walkNote(this.solids, to?.kept) ?? []).join('; ') || undefined;
    return { shape: this.now.shape, show: this.now.parts.map((p) => p.sheet ?? this.name(p)), note };
  }

  /** What a program is told that names no solid. */
  nobody(to) {
    return { code: 'no_part', message: `no solid in sight has the id or the name \`${to}\`, and no layer of that name holds one` };
  }

  /** A clean picture of a view of 3D by its name, `w` by `h` px, in base64: as the person has it where it is in sight, else all of the
   * solids from there, or what is named (`about`, or the box `within`) alone; or of a drawing, all of it or its part `within`.
   * Nothing of the window changes. */
  async picture(name, [w, h], within, about) {
    const { sheets } = this.s;
    const to = named(name, sheets, () => this.keptNames()) ?? sheets.find((sh) => sh.name.toLowerCase() === name.toLowerCase());
    const sheet = to?.sheet ?? to?.id;
    if (sheet && (about !== undefined || within?.length === 6)) return { refused: { code: 'bad_arguments', message: 'a sheet has a part `within` four numbers: the lowest x and y, then the highest' } };
    if (sheet) return (this.sitting = (this.sitting ?? Promise.resolve()).catch(() => {}).then(() => this.pictured(sheet, w, h, within)));
    if (!to || !inSpace(to)) return { refused: { code: 'no_view', message: `a picture is of a sheet, by its id or name, or of a view of 3D: ${[...PLACES, ...this.keptNames()].join(', ')}` } };
    if (within?.length === 4) return { refused: { code: 'bad_arguments', message: 'a view of 3D has a part `within` six numbers: the lowest x, y and z, then the highest' } };
    const near = about ?? within;
    try {
      await this.solids.ready();
      if (near !== undefined && !this.solids.name(near)) return { refused: this.nobody(near) };
      const view = this.now.parts.find((p) => same(p, to) && this.solids.views.includes(p) && p.by === this.solids.x);
      const dress = this.now.parts.find(inSpace)?.dress;
      return { picture: picture(this.solids, { ...(view ? { view } : { place: to.kept ?? to.place, dress }), near }, w, h).toDataURL('image/png').split(',')[1] };
    } catch (e) {
      return { refused: { code: 'no_picture', message: e.message } };
    }
  }

  /** A drawing's picture, painted on a canvas that nobody sees: one at a time. */
  async pictured(sheet, width, height, within) {
    if (!this.sitter) {
      this.sitter = new Painter(h('canvas'));
      this.sitter.pictures = this.painter.pictures;
    }
    const { pad, sitter } = this;
    for (const canvas of [sitter.canvas, sitter.off]) Object.assign(canvas, { width, height });
    if (!pad.paneShow(SITTER, sheet, width, height)) return { refused: { code: 'no_view', message: `no sheet ${sheet}` } };
    pad.paneFrame(SITTER, within);
    sitter.setView(pad.paneView(SITTER));
    const scene = pad.paneScene(SITTER);
    if (scene.byteLength) sitter.apply(scene);
    this.named(sitter, SITTER, { sheet, box: [0, 0, width, height] });
    sitter.frame();
    if (sitter.pictures?.coming.size) {
      await sitter.pictures.here();
      sitter.again();
      sitter.frame();
    }
    // The grain of the paper makes a PNG of it ten times as heavy.
    return { picture: sitter.canvas.toDataURL('image/jpeg', 0.9).split(',')[1] };
  }

  /** Has the window show what a program asked for, once the pad says that the person goes along: it is not their hand that does it. */
  take() {
    const { setup, move } = this.wanted;
    const { parts } = setup;
    const deep = !this.worked && this.now.parts.some(flat) && parts.some(inSpace); // the person has 3D in hand beside a drawing
    const at = deep ? -1 : [parts.indexOf(this.worked), parts.findIndex((p) => p.sheet === this.s.sheet), parts.findIndex(flat)].find((i) => i >= 0);
    setup.worked = at ?? -1;
    const worked = parts[at];
    const mode = this.solid === Boolean(worked) ? (worked ? this.back(worked) : '3d') : null;
    const { text, bits } = this.pad.answer(JSON.stringify({ ask: 'look', mode, sheet: worked?.sheet ?? null }));
    const said = JSON.parse(text);
    if (!said.waiting) this.wanted = null;
    if (said.set) {
      if (this.now.parts.length > 1 && parts.length === 1) this.last = this.now;
      this.s = this.pad.chrome();
      this.set(setup); // before the pad's effects: `render` would take the new mode for a press of its switch
    }
    this.fx(bits);
    if (said.set) move();
    return said;
  }

  /** The building's views, by their ids. */
  get seen() {
    return this.s.sheets.filter((sh) => sh.seen).map((sh) => sh.id);
  }

  /** The kept views of 3D by name: 3D reads them as it follows the book; while it is not in sight the book itself says them. */
  keptNames() {
    return this.solids.on ? this.solids.names : (JSON.parse(this.pad.book()).eyes ?? []).map((e) => e.name);
  }

  /** Takes a set-up a person made. */
  use({ name, setup }) {
    if (this.now.parts.length > 1 && setup.parts.length === 1) this.last = this.now;
    this.now = { ...read(plain(setup)), own: name };
    this.tidy();
    this.set(this.now);
  }

  /** Whether the view key offers a set-up. */
  offer(id, on) {
    this.hidden = this.hidden.filter((o) => o !== id);
    if (!on) this.hidden.push(id);
    this.keep();
  }

  rename(own, name) {
    const [was, id] = [own.name, `own:${name}`];
    this.hidden = this.hidden.map((o) => (o === `own:${was}` ? id : o));
    for (const setup of [this.now, this.last]) if (setup?.own === was) setup.own = name;
    own.name = name;
    this.keep();
  }

  forget(own) {
    this.own = this.own.filter((o) => o !== own);
    this.hidden = this.hidden.filter((o) => o !== `own:${own.name}`);
    for (const setup of [this.now, this.last]) if (setup?.own === own.name) delete setup.own;
    this.keep();
  }

  /** Shows something else in a part: a sheet's id, a 3D place's number or a kept view's name, by its kind. */
  show(part, to) {
    const i = this.now.parts.indexOf(part);
    delete this.now.own; // it is that set-up no more
    delete this.now.over; // nor do the views before a sketch come back by themselves
    if (part.live) this.live.stop();
    if (inSpace(part) && to.sheet === undefined && !to.live) {
      this.solids.go(part, to.kept ?? to.place, undefined, undefined, to.cut);
      return this.keep();
    }
    if (flat(part) && to.sheet !== undefined) part.sheet = to.sheet;
    else this.now = { ...this.now, parts: this.now.parts.with(i, to) };
    // What was drawn in went to 3D: another drawing in sight is drawn in now, from where it lies.
    const next = this.worked && flat(this.worked) ? this.now.worked : this.now.parts.findIndex(flat);
    if (next !== this.now.worked && next >= 0) this.work(next);
    else this.set({ ...this.now, worked: next });
    if (to.kept !== undefined) this.solids.walks(to);
  }

  /** Shows a view that every project has; its sheet is made when it is first asked for. */
  showStanding(part, { stands, seen }) {
    let id = this.s.sheets.find((sh) => sh.stands === stands && sh.seen === seen)?.id;
    if (!id) {
      const made = this.pad.call({ id: 'view', args: { standing: seen === 'section' ? `section_${stands}` : stands } });
      this.fx(this.pad.commit(made));
      ({ id } = made.figures[0]);
    }
    this.show(part, { sheet: id });
  }

  /** Shares a tab or a window in a part, or beside the only one there is; where another part shows it, the two change places. */
  share(part) {
    const { parts, worked } = this.now;
    const at = parts.findIndex((p) => p.live);
    if (parts.length === 1) this.set({ shape: 'beside', x: SHAPES.beside.x, parts: [...parts, { live: true }], worked });
    else if (at < 0) this.show(part, { live: true });
    else if (!part.live) {
      const next = parts.with(parts.indexOf(part), parts[at]).with(at, part);
      this.set({ ...this.now, parts: next, worked: next.indexOf(parts[worked]) });
    }
    this.live.start(DISPLAY);
  }

  /** 3D is in hand beside the drawing worked on, with its keys (V271). The drawing stays as it lies, on a canvas of its own: its view
   * goes there, and comes back when it is touched. */
  space() {
    const was = this.worked;
    const at = this.paneOf(was);
    this.panes[at].part = this.panes[at].was = was;
    this.pad.paneShow(at, was.sheet, was.box[2], was.box[3]);
    const bits = this.pad.paneWork(at);
    this.now.worked = -1;
    this.set(this.now);
    this.fx(bits); // after the mode: `render` would take the part in hand for a press of the switch
    this.frame(); // in the same picture as the pad's own canvas goes
  }

  /** A view is touched, and the mode is that of what it shows: 3D, a sketch or a drawing. Not in 3D while a command has something begun,
   * which a turn of the view leaves in hand and a `click` gives up, or waits for a place or a solid, which that touch may give. */
  touched(part, click = false) {
    const { begun, aims, picks, current } = this.pad.chrome(); // as it is now: a press may come before the page has drawn it
    if (flat(part)) {
      this.work(this.now.parts.indexOf(part));
      if (this.sketched(part) !== this.s.modes.some((m) => m.on && m.id === 'sketch')) this.send({ do: 'mode', mode: this.back(part) });
    } else if (this.worked && (click || !begun) && !aims && !(picks && current !== 'select')) this.space();
  }

  sketched(part) {
    return this.s.sheets.find((sh) => sh.id === part.sheet)?.kind === 'trace';
  }

  /** Works on the drawing in part `i`, and leaves the one before where it is. */
  work(i) {
    const part = this.now.parts[i];
    const was = this.worked;
    const at = this.panes.findIndex((p) => p.part === part);
    let bits = 0;
    this.now.worked = i;
    if (at >= 0) {
      this.panes[at].part = was && flat(was) ? was : null;
      bits = this.pad.paneWork(at);
      this.s = { ...this.s, sheet: part.sheet };
    }
    this.set(this.now);
    this.fx(bits);
  }

  /** Shows a sheet to draw on: in the part that is drawn in, else in one that shows a drawing, else in place of 3D. */
  draw(sheet) {
    const at = this.now.parts.findIndex(flat);
    if (at < 0) return this.show(this.now.parts[0], { sheet });
    if (!this.worked) this.work(at);
    this.send({ do: 'select', sheet });
  }

  /** A solid is opened where its outline lies: in a part that shows a drawing, or else in all of the window. */
  open(part) {
    const at = this.now.parts.findIndex(flat);
    if (at >= 0 && !this.worked) this.work(at);
    this.send({ do: 'outline', part });
  }

  /** The mode a part comes back in from 3D: a sketch in its own, a drawing in the last 2D one, while it is there. */
  back(part = this.worked) {
    if (this.sketched(part)) return 'sketch';
    return this.s.own_modes?.some((m) => m.id === this.flat) ? this.flat : 'design';
  }

  /** Takes a set-up: the pad's mode and sheet follow it, and the parts are laid out. */
  set(now) {
    this.now = now;
    const { worked } = this;
    if (this.solid === Boolean(worked)) this.send({ do: 'mode', mode: worked ? this.back() : '3d' });
    if (worked && worked.sheet !== this.s.sheet) this.send({ do: 'select', sheet: worked.sheet });
    this.s = this.pad.chrome();
    if (worked) (this.drawn = worked).sheet = this.s.sheet;
    this.save();
    this.layout();
  }

  /** Keeps the set-up for the next visit, and names its views again. */
  keep() {
    this.save();
    this.keys.render();
    this.told?.();
  }

  save() {
    try {
      localStorage.setItem(this.at, JSON.stringify({ now: plain(this.now), last: plain(this.last), own: this.own, hidden: this.hidden }));
    } catch {
      // This visit still has it.
    }
  }

  /** Lays the parts out; `fit` says that the window's own size changed. */
  layout(fit = false) {
    const { clientWidth: w, clientHeight: height } = this.painter.canvas;
    const { now } = this;
    const worked = now && this.worked;
    const alone = now && now.parts.length > 1 && w < NARROW ? worked ?? now.parts.find((p) => p === this.solids.eye) ?? now.parts.find((p) => !p.live) : null;
    const setup = alone ? { shape: 'one', parts: [alone] } : now;
    const edge = free(setup);
    const all = setup ? boxes(setup, w - edge, height).map((box) => besides(edge, box)) : [];
    this.free.classList.toggle('on', edge > 0);
    const size = fit ? this.painter.fit() : { width: w, height };
    this.parts = setup?.parts ?? []; // those in sight
    this.parts.forEach((p, i) => (p.box = all[i]));
    const [x, y, across, down] = worked?.box ?? [0, 0, size.width, size.height];
    this.send({ do: 'resize', width: across, height: down, from: [x, y] });
    // What belongs to the drawing worked on, such as its scale bar, lies in its part.
    this.root.style.setProperty('--part-left', `${x}px`);
    this.root.style.setProperty('--part-below', `${height - y - down}px`);
    // The windows at the right open to half the height of the view they lie over (frames.js).
    const under = all.find(([l, t, wide, tall]) => l + wide >= w - 1 && t + tall >= height - 1);
    this.root.style.setProperty('--view-tall', `${under?.[3] ?? height}px`);
    dispatchEvent(new Event('views'));
    if (!now) return;
    this.layPanes(this.parts.filter((p) => flat(p) && p !== worked));
    this.layEyes(this.parts.filter(inSpace));
    this.layLive(this.parts.find((p) => p.live));
    const between = edges(setup, w - edge, height);
    for (const { of, el } of this.lines) {
      el.hidden = !between[of];
      if (between[of]) lay(el, besides(edge, between[of]));
    }
    this.keys.render();
    this.named(this.painter, -1, worked);
    this.fx(1); // each canvas is painted at the next frame
  }

  /** The number of the canvas for a drawing that is not worked on: the one it has or had, else one that is free. */
  paneOf(part) {
    const is = [(p) => p.part === part, (p) => !p.part && p.was === part, (p) => !p.part];
    const at = is.map((one) => this.panes.findIndex(one)).find((i) => i >= 0);
    return at ?? this.panes.push(this.pane(this.panes.length)) - 1;
  }

  /** The other drawings, each on a canvas of its own. */
  layPanes(parts) {
    for (const pane of this.panes) if (!parts.includes(pane.part)) (pane.part = null), (pane.canvas.hidden = true);
    for (const part of parts) {
      const at = this.paneOf(part);
      const pane = this.panes[at];
      pane.part = pane.was = part;
      pane.canvas.hidden = false;
      lay(pane.canvas, part.box);
      pane.painter.fit();
      this.pad.paneShow(at, part.sheet, part.box[2], part.box[3]);
      pane.painter.setView(this.pad.paneView(at));
      this.named(pane.painter, at, part);
    }
  }

  pane(at) {
    const canvas = h('canvas', { 'aria-label': 'Another drawing' });
    this.el.append(canvas);
    const painter = new Painter(canvas);
    painter.pictures = this.painter.pictures;
    const pane = { canvas, painter, part: null };
    canvas.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      this.touched(pane.part);
      // The right button and the wheel go on where they began, as in 3D: this drawing is the one in hand now.
      if (e.button) this.painter.canvas.dispatchEvent(new PointerEvent('pointerdown', e));
    });
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    scrolls(canvas, (...scroll) => {
      this.pad.paneWheel(at, ...scroll);
      painter.setView(this.pad.paneView(at));
      painter.frame();
    });
    return pane;
  }

  /** The live view. While its set-up is only a double tap away it goes on unseen. */
  layLive(part) {
    this.live.el.hidden = !part;
    if (part) lay(this.live.el, part.box);
    else if (this.live.stream && ![...this.now.parts, ...(this.last?.parts ?? [])].some((p) => p.live)) this.live.stop();
  }

  /** The 3D views: one canvas paints them all, and each takes its own pointer. */
  layEyes(parts) {
    if (parts.length) this.deep = this.solids.eye && parts.includes(this.solids.eye) ? this.solids.eye : parts[0];
    const known = [...this.now.parts, ...(this.last?.parts ?? []), this.deep].filter(Boolean);
    this.eyes.forEach((el) => (el.hidden = true));
    parts.forEach((part, i) => {
      if (part.n === undefined) part.n = [...Array(16).keys()].find((n) => !known.some((p) => p.n === n));
      if (!this.eyes[i]) {
        this.eyes[i] = h('div', { class: 'eye' });
        this.el.append(this.eyes[i]);
        listen(this.solids, this.eyes[i]);
        const touched = (click) => this.touched(this.parts.find((p) => p.el === this.eyes[i]), click);
        let at = null;
        this.eyes[i].addEventListener('pointerdown', (e) => ((at = e.isPrimary && e.button === 0 ? [e.clientX, e.clientY] : null), touched(false)));
        this.eyes[i].addEventListener('pointerup', (e) => at && Math.hypot(e.clientX - at[0], e.clientY - at[1]) <= TAP && touched(true));
        this.cursor.watch(this.eyes[i], (at) => this.solids.takes(this.eyes[i], at));
      }
      part.el = this.eyes[i];
      part.el.hidden = false;
      lay(part.el, part.box);
    });
    this.solids.show(parts, !this.worked);
    this.ground();
  }

  /** Paints the other drawings: only what changed in them is read. */
  frame() {
    this.panes.forEach(({ painter, part }, at) => {
      if (!part) return;
      const scene = this.pad.paneScene(at);
      if (scene.byteLength) painter.apply(scene), painter.setView(this.pad.paneView(at)), this.named(painter, at, part);
      painter.frame();
    });
  }

  /** A line between parts, which a drag moves and a double tap puts back. */
  line(of) {
    const way = of === 'both' ? of : of === 'x' || of === 'below' ? 'x' : 'y';
    const title = `Drag to size ${of === 'both' ? 'all four views' : 'the views beside it'} · double tap to put back`;
    const el = h('div', { class: `edge ${way}`, role: 'separator', 'aria-label': 'Line between views', title, hidden: '' });
    const lie = ({ x, y, below, right }) => {
      Object.assign(this.now, { x, y, below, right });
      const own = this.own.find((o) => o.name === this.now.own); // a set-up of one's own keeps its sizes
      if (own) Object.assign(own.setup, { x, y, below, right });
      this.layout();
    };
    let held = null; // the set-up and the pointer as they were when it was taken
    el.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      el.setPointerCapture(e.pointerId);
      held = { setup: { ...this.now }, x: e.clientX, y: e.clientY };
    });
    el.addEventListener('pointermove', (e) => held && lie(dragged(held.setup, of, [e.clientX - held.x, e.clientY - held.y], this.painter.canvas.clientWidth - FREE, this.painter.canvas.clientHeight)));
    for (const end of ['pointerup', 'pointercancel']) el.addEventListener(end, () => ((held = null), this.keep()));
    el.addEventListener('dblclick', () => (lie(straightened(this.now, of)), this.keep()));
    this.el.after(el);
    return { of, el };
  }
}
