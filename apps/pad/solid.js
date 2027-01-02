// The solids in 3D (L5, W1, W3): the parts of the open book, painted from what the 3D module gives (crates/solid-web),
// in each 3D part of the window. The module has every rule: it builds the solids on Ludwig's own kernel, holds the views
// and says which face lies under the pointer; it also cuts the book's sections, with 3D open or not. This file fetches it
// when 3D is first opened or a section is to be cut, and passes the pointer on. One canvas over the whole window has all the
// parts, so the solids are uploaded once (brush3d.js).

import { instantiate, served } from './wasm.js';
import { Behind, pause } from './behind.js';
import { Brush, FINGER } from './brush3d.js';
import { Facts } from './facts.js';
import { esc } from './dom.js';
import { MOVE } from './pointer3d.js';
import { Sight } from './sight.js';
import { ROUND, Trips } from './trip.js';
import { stale } from './ground3d.js';
import { SPARE } from './picture3d.js';
import { AXONOMETRIC, PERSPECTIVE } from './setup.js';
import { QUIET, Settle } from './settle3d.js';


const SOLID_WASM = new URL('./solid.wasm', import.meta.url);
/** As many parts as have room for their notes under the model. */
const FEW = 3;
/** How far from the pointer a line is still under it, px: as on a drawing (`sketchbook/src/taps.rs`). */
const REACH = { touch: 20, other: 6 };
const mm = (n) => String(Number(n.toFixed(1)));
const size = (r) => `${r.size.map(mm).join(' × ')} mm · ${Number((r.volume / 1e9).toPrecision(6))} m³`;
const faulty = (r) => !r.checked || r.apart?.length;
/** So far the key turns the solids, degrees: to the next corner. */
const CORNER = 45;
/** The kept view that Home goes to, where a book has one of this name. */
const HOME = 'Home';
/** So much larger than the window the canvas may stay (`Solids.room`). */
const BEYOND = 1.3;
/** A small picture of the solids, device px, four times as fine as it is shown so that the edges are thin. */
const PORTRAIT = [276, 188];
/** How much closer one press of a zoom key comes. */
const CLOSER = 1.25;
/** As many px to a point of the screen as the solids are painted with. A phone has three: that is more than twice the work of two, held in its
 *  memory and painted in every frame, for edges that are smooth already (V576). */
const FINEST = 2;
const REFUSED = 0x80000000;
const NONE = new Uint8Array();
/**
 * A 3D view of the window (windows.js makes them): `n` is its number in the module, `el` takes its pointer, `box` is
 * `[x, y, width, height]` in px, and it looks from `place`, a number of the table of views (setup.js), or from the kept view of the name
 * `kept`; `dress` is what the solids look like there (`ludwig_book::dress`), the model where it says none. This file adds `key`, the colours of
 * elements, `looks`, what to paint with, and `stood` and `sized`, what the module `by` was last told.
 */
export class Solids {
  /**
   * `partsSince(had)` gives what changed of the book's parts since the one with the sign `had`, as the module takes it, `madeFrom()` a sign that stays while those do, `figures(all)` the lines that make no solid, or all that is drawn on its views, `reach(all)` their boxes, `section(id)` where that section cuts them; `say(text)` tells the person something; `came(all)` has
   * the next drawing cut that is behind, of those in sight or of all, and says whether more are left; `named()` when the kept views or a view's name have changed;
   * `pick(picked, { more, touch, seen })` at a click: the part that lies there, `{ part, place }`, or null, with `more` beside the others, by a finger or not, and the point itself, as a line may lie before the part;
   * `meets(seen)` whether a line lies there;
   * `open(part)` when it is pressed twice;
   * `framed()` when the window that Zoom waits for is drawn; `send(command)` and `space()` as `Sight` takes them.
   */
  constructor(doc, { partsSince, madeFrom, figures, reach, section, meets, say, wakes, came, named, pick, open, framed, send, space }) {
    this.canvas = doc.getElementById('solid');
    this.words = doc.getElementById('solid-facts');
    this.facts = new Facts(this.words, () => this.faults());
    this.body = doc.body;
    Object.assign(this, { partsSince, madeFrom, figures, reach, section, meets, say, wakes, named, pick, open, framed });
    this.views = []; // those in sight
    this.eye = null; // the one last touched
    this.alone = false; // no 2D view is in sight
    this.touched = false; // the last press on a view was on one of 3D's
    doc.addEventListener('pointerdown', ({ target }) => {
      const was = this.touched;
      if (target.closest?.('.eye')) this.touched = true;
      else if (target.closest?.('canvas')) this.touched = false;
      if (this.touched !== was && this.on) this.named();
    }, true);
    this.aims = false; // a tap is a place for the tool in hand, and picks no solid
    this.works = false; // a command is in hand: what it takes is lit all over, not by its face
    this.sight = new Sight(this, { send, space });
    this.trips = new Trips(this, (v, whole) => (whole || this.strayed(v, true), this.named()));
    this.waits = false; // Zoom waits for a window to be drawn, or a letter
    this.framing = false; // a tap beside the solids begins a window that picks
    this.frame = null; // the window of either, being drawn
    this.grid = null; // the names of the building's grid (gridspace.js), set by the page
    this.lit = []; // the solids that are picked, as the session has them: `{ part, place }`, all its places where that is null
    this.looked = []; // those that a step would choose which the pointer is on (sift.js)
    this.covered = false; // the one that is picked lies behind a face, and shows through it
    this.names = []; // the kept views, as the module read them from the book
    this.labels = []; // what elements can be coloured by, each with its `id` and `name`
    const fit = () => this.move(MOVE.FIT);
    /** What the zoom keys do in a view of 3D, by the command's id. */
    this.keys = {
      zoom_in: () => this.closer(CLOSER),
      zoom_out: () => this.closer(1 / CLOSER),
      zoom_fit: fit,
      zoom_all: fit,
      zoom_extents: fit,
      zoom_selection: () => this.move(this.x && this.name({ solids: this.lit, lines: this.sight.space()?.edges ?? [] }) ? MOVE.NEAR : MOVE.FIT),
      zoom_home: () => (this.names.includes(HOME) ? this.go(this.eye, HOME) : fit()),
      zoom_previous: () => this.move(MOVE.BACK),
      zoom_next: () => this.move(MOVE.NEXT),
      orbit: (right = CORNER, up = 0) => this.move(MOVE.TURN, right, up),
    };
    this.x = null; // the module's exports, once it was needed
    this.loading = null;
    this.broke = false; // it stopped on the book as it is now
    this.opening = null; // the first opening of 3D, until its painter stands
    this.stale = true; // the book changed since the module read it
    this.anew = false; // a person opened the book, and 3D has not shown it yet
    this.rows = [];
    this.brush = new Brush(this.canvas);
    this.settle = new Settle(this);
    this.behind = new Behind(this.settle, came, () => this.on && (this.opening || (this.stale && this.gl)));
    this.sunny = !FINGER; // whether a view in the sun shows it: a phone or tablet waits for the press on Sun (V586)
    [this.portraits, this.sitters] = [new Map(), []]; // the small pictures of the views' menu, and those still to be painted
    this.spare = { shade: {}, skies: {} }; // the shades of the view that takes them
    this.met = null; // the face that a click met last, for the words about it: what is picked is the session's alone ([`lit`])
    this.found = null; // what was measured beside the picked one: `{ of, words }`
    this.told = '[]'; // the colours of elements that are told
    this.canvas.addEventListener('webglcontextlost', (e) => e.preventDefault());
    this.canvas.addEventListener('webglcontextrestored', () => {
      this.settle.lost();
      this.brush.start();
      this.changed();
    });
  }

  /** Whether the zoom keys are for a view of 3D: the one last touched, or none of 2D is in sight. */
  get near() {
    return this.alone || (this.on && this.touched);
  }

  get on() {
    return this.views.length > 0;
  }

  /** What the view last touched is painted with. */
  get looks() {
    return this.eye?.looks ?? new Float32Array();
  }

  /** Shows these views, or none; `alone` when no 2D view is in sight. The module comes the first time. */
  show(views, alone) {
    this.views = views;
    this.alone = alone;
    if (!views.includes(this.eye)) this.eye = views[0] ?? null;
    this.body.classList.toggle('solid', alone);
    this.canvas.hidden = this.words.hidden = !this.on;
    if (this.grid) this.grid.canvas.hidden = !this.on;
    this.facts.room();
    if (!this.on) return;
    const [x, y, w, h] = views[0].box;
    for (const [name, px] of Object.entries({ left: x, right: innerWidth - x - w, below: innerHeight - y - h })) this.words.style.setProperty(`--${name}`, `${px}px`);
    if (this.gl) {
      this.size();
      return this.again();
    }
    this.facts.say('Opening 3D…');
    this.opening ??= this.load()
      .then(() => {
        this.paints();
        this.size();
        this.again();
      })
      .catch((e) => {
        this.facts.say('3D did not open.');
        this.say(`3D did not open: ${e.message}`);
      })
      .finally(() => (this.opening = null)); // the next opening tries again
  }

  /** Has the painter's programs, made once; throws where the browser cannot. */
  paints() {
    if (this.gl) return;
    try {
      this.brush.start();
    } catch (e) {
      this.brush.gl = null;
      throw e;
    }
  }

  /** The solids as the book is now, and what paints them, for a picture while no view may be in sight. */
  async ready() {
    await this.load();
    this.paints();
    if (this.stale) this.follow();
  }

  /** Once the solids in sight and the drawings that go with them are there; at once where none is, or where they cannot be. */
  async inSight() {
    await this.loading?.catch(() => null);
    while (this.on && this.behind.first() && !document.hidden) await pause(50);
    await this.behind.coming;
  }

  /** Loads the module, once; after a failure the next call tries again. */
  load() {
    this.loading ??= instantiate(SOLID_WASM)
      .then((x) => (performance.mark('module'), x)) // for the speed readings (numbers.js)
      .then((x) => this.grown(x).catch(() => instantiate(SOLID_WASM))) // one that stops on this book is opened anew, and says so at the next reading
      .then((x) => {
        this.x = this.guarded(x);
        this.arriving = this.behind.come();
        return this.x;
      })
      .catch((e) => {
        this.loading = null;
        throw e;
      });
    return this.loading;
  }

  /** The module `x` once it has made the book's solids, a few at a time: a large project has seconds of them, and until then
   * the module is on its way, and the hand draws. */
  async grown(x) {
    const book = this.partsSince(NONE);
    const at = x.io_reserve(book.length);
    new Uint8Array(x.memory.buffer, at, book.length).set(book);
    // Each time a few, as they differ a hundredfold in what they take, and as many times as fit in a hold that no hand feels.
    for (let more = x.solid_begin(book.length), from = 0; more; ) {
      const began = performance.now();
      for (; more && performance.now() - began < 12; from += 2) more = x.solid_grow(from, 2);
      if (!document.hidden) await pause(0);
    }
    return x;
  }

  /** The module's exports, where a fault in one drops them all: after a trap its memory holds nothing to go by. */
  guarded(x) {
    const guard = (run) => (...given) => {
      try {
        return run(...given);
      } catch (e) {
        if (this.x === own) this.stopped();
        throw e;
      }
    };
    const own = Object.fromEntries(Object.entries(x).map(([name, it]) => [name, typeof it === 'function' ? guard(it) : it]));
    return own;
  }

  /** The module stopped: a fresh one takes its place, once for the same book, as it may stop on it again. */
  stopped() {
    const again = this.broke;
    this.broke = true;
    this.met = null;
    this.x = this.loading = null;
    this.rows = [];
    this.meshes.clear();
    this.stale = true;
    this.facts.say(again ? '3D stopped on this drawing. It tries again after the next change.' : 'Opening 3D again…');
    this.say(again ? '3D stopped again; it tries again after the next change' : '3D stopped and opens again; the drawing is as it was');
    if (!again) this.fresh();
  }

  /** Has a module again: the sections are asked for anew, and the views in sight are drawn. */
  fresh() {
    this.load().then(
      () => this.again(),
      (e) => this.say(`3D did not open: ${e.message}`),
    );
  }

  /** The sections of the book in `question`, cut, or to none the sign of the book it has (`Bridge::cut_by`); null while the module is on its way
   *  (`came`). It is sent for when a view is to be cut; whether each part has a solid is only answered when the module is here. */
  cut = (question) => {
    if (this.x) {
      try {
        return served(this.x, 'solid_cut', question);
      } catch (e) {
        console.error(e);
        return null;
      }
    }
    if (this.broke || !question.length) return null; // `fresh` asks again
    const [book, points, more] = new TextDecoder().decode(question).split('\n'); // what else is asked stands on lines of its own
    if (more && JSON.parse(more).views?.length === 0) return null; // no view is in sight
    const { sheets, parts } = JSON.parse(book);
    const live = ({ meta }) => !meta.deleted;
    // Top stands in every new project, and has nothing to show before the first solid.
    if (!JSON.parse(points ?? '[]').length && !(parts?.some(live) && sheets.some(({ head }) => head.shows && live(head)))) return null;
    this.load().catch((e) => this.say(`The sections are not cut: ${e.message}`));
    return null;
  };

  /** The book's solids as a STEP file's `text`, and why each part `left` out of it is; throws with the reason for none. */
  async step() {
    await this.load();
    const [when, book] = [new Date().toISOString().slice(0, 19), this.since()];
    const question = new Uint8Array(when.length + book.length);
    question.set(new TextEncoder().encode(when));
    question.set(book, when.length);
    return JSON.parse(new TextDecoder().decode(served(this.x, 'solid_step', question)));
  }

  /** What the engine says of the whole book now, its views too, as text; it waits for the module. */
  async built() {
    await this.load();
    return new TextDecoder().decode(served(this.x, 'solid_cut', this.since()));
  }

  /** The book changed. */
  changed() {
    this.stale = true;
    if (this.broke && !this.x && !this.loading) this.fresh();
    this.broke = false;
    this.again();
    this.behind.changed();
  }

  /** Draws at the next frame, following the book first where it changed. */
  again() {
    if (this.due || !this.on || !this.gl || !this.x) return;
    this.due = requestAnimationFrame(() => {
      this.due = 0;
      if (!this.on || !this.x) return;
      const began = performance.now();
      if (this.stale) this.follow();
      if (performance.now() - began > 30) return this.again(); // the picture is the next frame's: the two together would hold the hand
      this.draw();
      this.later?.();
    });
  }

  bytes(len) {
    return new Uint8Array(this.x.memory.buffer, this.x.io_ptr(), len);
  }

  json(len) {
    return len ? JSON.parse(new TextDecoder().decode(this.bytes(len))) : null;
  }

  /** A person opened a book: it is first seen from its view called Home, if it keeps one. 3D may have read the one before. */
  opened() {
    this.anew = true;
    this.changed();
  }

  /** What changed since the book that the module has; of one just opened all of it. */
  since() {
    return this.partsSince(this.anew ? NONE : served(this.x, 'solid_cut', NONE));
  }

  /** Has the module read the book in a message (`Bridge::parts_since`); what `solid_follow` answers. */
  reading(message) {
    const at = this.x.io_reserve(message.length);
    new Uint8Array(this.x.memory.buffer, at, message.length).set(message);
    return this.x.solid_follow(message.length);
  }

  follow() {
    this.stale = false;
    this.portraits.clear();
    this.brush.redrawn();
    // A line on a drawing makes no solid: they stand as they are, with their shade, and only the lines are others. Unless the module has read
    // another book since, as it does for a call that is only tried.
    const from = this.madeFrom();
    const { read } = this;
    if (!this.anew && read?.by === this.x && read.nth === this.x.solid_reads() && from.length === read.from.length && from.every((byte, i) => byte === read.from[i])) {
      for (const v of this.views) this.stand(v);
      return this.followed?.();
    }
    this.read = null;
    let len = this.reading(this.since());
    if (len & REFUSED) len = this.reading(this.partsSince(NONE));
    if (len & REFUSED) return this.say(`The solids did not follow: ${new TextDecoder().decode(this.bytes(len & 0x7fffffff))}`);
    const { parts, views, labels } = this.json(len);
    this.read = { from, by: this.x, nth: this.x.solid_reads() };
    this.labels = labels;
    // A part that has just lost its solid, or never got one: its list says so too, but only when it is open.
    const known = (r) => this.rows.some((was) => was.id === r.id && was.refused);
    const lost = !this.anew && parts.find((r) => r.refused && !known(r));
    if (lost) this.say(`No solid: ${lost.why}`);
    this.rows = parts;
    this.found = null;
    if (this.sight.points) this.sight.show(); // they lie elsewhere now
    const names = views.join('\n') !== this.names.join('\n');
    this.names = views;
    const gone = new Set(this.meshes.keys());
    this.rows.forEach((row, i) => {
      const kept = gone.delete(row.id);
      if (kept && !row.anew) return;
      this.meshes.delete(row.id);
      if (row.places?.length) this.brush.batch.set(row.id, this.bytes(this.x.solid_mesh(i)).slice().buffer);
    });
    for (const id of gone) this.meshes.delete(id);
    // A face is known by its triangles, which are the same while its solid is: one that is made anew stays picked without it.
    if (this.rows.find((r) => r.id === this.met?.part)?.anew) this.met = null;
    const home = this.anew && this.eye && views.find((n) => n.toLowerCase() === 'home');
    if (this.eye) this.anew = false;
    if (home) this.go(this.eye, home);
    for (const v of this.views) stale(v), this.stand(v);
    stale(this.spare);
    this.tell(true);
    if (names) this.named();
    this.followed?.();
  }

  /** Moves a view. What it is painted with is worked out where that is read: of several moves one after the other, once. */
  view(v, kind, a = 0, b = 0, c = 0) {
    const { x } = this;
    x.solid_look(v.n);
    // Everything it is to show is the lines too, which the session has.
    if (kind === MOVE.FIT || kind === MOVE.STAND) this.lines(v);
    x.solid_view(kind, a, b, c);
    const is = (what) => Object.defineProperty(v, 'looks', { configurable: true, enumerable: true, ...what });
    const set = (value) => is({ value, writable: true });
    // Nothing of a module that stopped since.
    const get = () => set(this.x === x ? new Float32Array(this.bytes(x.solid_looks(v.n)).slice().buffer) : undefined).looks;
    is({ get, set });
  }

  /** Tells the module how far the lines go that the view paints. */
  lines(v) {
    const boxes = this.reach(this.drawings(v));
    new Uint8Array(this.x.memory.buffer, this.x.io_reserve(boxes.length), boxes.length).set(boxes);
    this.x.solid_lines(boxes.length);
  }

  /** Where a view looks from, for a sketch to lie over it: `{ frame, half }`. */
  from(v = this.eye) {
    this.x?.solid_look(v.n);
    return this.json(this.x?.solid_frame() ?? 0);
  }

  /** Has a view look from where a sketch over the model lies, its `frame`; or straight at a drawing of it, `sheet`, with its point `middle` in the midst. */
  through(v, { frame, sheet, middle, half }) {
    this.x.solid_look(v.n);
    v.looks = new Float32Array(served(this.x, 'solid_through', new TextEncoder().encode(JSON.stringify({ frame, sheet, middle, half: half[1] }))).buffer);
  }

  /** Has the view's section cut it open, and with `before` the view look straight at it; one that is gone cuts nothing more. */
  opens(v, before) {
    this.x.solid_look(v.n);
    const id = new TextEncoder().encode(v.cut);
    new Uint8Array(this.x.memory.buffer, this.x.io_reserve(id.length), id.length).set(id);
    const len = this.x.solid_section(id.length, before ? 1 : 0);
    if (!len) return delete v.cut, this.view(v, before ? MOVE.STAND : MOVE.PAN, v.place);
    v.looks = new Float32Array(this.bytes(len).slice().buffer);
  }

  /** Has the module look from where the view says it does, at its size; a view already there keeps how it was moved. */
  stand(v) {
    if (!this.x) return;
    if (v.by !== this.x) v.sized = v.stood = null, v.held = false; // a fresh module was told nothing yet
    v.by = this.x;
    if (v.kept !== undefined && !this.names.includes(v.kept)) this.call(v, PERSPECTIVE);
    const [, , w, h] = v.box;
    if (v.sized !== `${w},${h}`) this.view(v, MOVE.RESIZE, w, h);
    v.sized = `${w},${h}`;
    // Until there is a solid there is nothing to bring into sight: it is looked at again then. A view that a hand is at work in stays,
    // whether the first solid comes or the last one goes.
    const there = this.rows.some((r) => r.places?.length);
    const at = (v.held || !there) && (v.stood ?? null) !== null ? v.stood : there && (v.kept ?? v.place);
    const eye = at !== v.stood && v.kept !== undefined;
    if (v.kept !== undefined) v.scene = v.kept; // the one it came from, once it is moved
    if (eye) this.view(v, MOVE.KEPT, this.names.indexOf(v.kept));
    this.wear(v, !eye);
    if (at === v.stood) return this.view(v, MOVE.PAN);
    v.stood = at;
    if (v.cut !== undefined) return this.opens(v, v.kept === undefined);
    this.view(v, v.kept === undefined ? MOVE.STAND : MOVE.PAN, v.kept === undefined ? v.place : 0);
  }

  /** Tells the module what the solids look like in a view; or, not to `tell` it, asks, as a kept view has its own look. With `only` its light
   * changed what was counted of the sky holds. */
  wear(v, tell = true, only = false) {
    if (!only) stale(v);
    const ask = (dress) => served(this.x, 'solid_dress', new TextEncoder().encode(dress ? JSON.stringify(dress) : ''));
    this.x.solid_look(v.n);
    let said;
    try {
      said = ask(tell && (v.dress ?? { style: 'model' }));
    } catch (e) {
      if (!this.x) throw e;
      said = ask({ style: 'model' }); // a set-up kept by another version
    }
    ({ dress: v.dress, key: v.key } = JSON.parse(new TextDecoder().decode(said)));
    if (!this.sunny && v.dress?.light === 'sun') ask({ ...v.dress, light: 'soft' }); // the view keeps what the file says
    if (v === this.eye && JSON.stringify(v.key) !== this.told) this.tell();
  }

  /** The solids look so in one view, for now. */
  wears(v, dress) {
    const only = ['style', 'by'].every((one) => v.dress?.[one] === dress?.[one]);
    v.dress = dress;
    if (!this.x || !this.gl) return;
    this.brush.pace.held = undefined;
    this.wear(v, true, only);
    this.view(v, MOVE.PAN);
    this.again();
  }

  /** Dresses the solids in one view otherwise. A kept view is not the kept one then. */
  dress(v, dress) {
    this.eye = v;
    this.wears(v, dress);
    if (!this.x || !this.gl) return;
    if (v.kept !== undefined) this.call(v, this.stands().perspective ? PERSPECTIVE : AXONOMETRIC);
    this.again();
  }

  /** The camera that a view looks through (`Host::camera`): its lens in mm, or none in a parallel view, `upright`, `format`, the layers `without`, and those that could be.
   * With a `change` it is set, the eye staying where it is; the view is not the kept one then. */
  camera(v, change) {
    if (!this.x || v.by !== this.x) return null;
    const ask = (to) => JSON.parse(new TextDecoder().decode(served(this.x, 'solid_camera', new TextEncoder().encode(to ? JSON.stringify(to) : ''))));
    if (change) this.trips.stop(v), this.view(v, MOVE.KEEP);
    this.x.solid_look(v.n);
    const has = ask();
    if (!change) return has;
    const now = ask({ ...has, ...change });
    stale(v);
    this.view(v, MOVE.PAN);
    const { perspective } = this.stands(v);
    if (v.kept !== undefined || perspective !== v.place >= PERSPECTIVE) this.call(v, perspective ? PERSPECTIVE : AXONOMETRIC);
    v.turned ||= 'changed';
    this.named();
    this.again();
    return now;
  }

  /** Reads the book as it is now, where the next frame is too late: which views are kept, and where they stand. */
  reads() {
    if (this.stale && this.x && this.gl) this.follow();
  }

  /** Looks from somewhere else in this view: a place's number, or the name of a kept view. It goes there softly, in `seconds` where
   *  they are given, and `then()` is called there; with `cut` it is the plane of that section, which cuts the view open. A scene that is a walk goes on from there, in those seconds. */
  go(v, at, seconds, then, cut) {
    this.reads();
    const walks = typeof at === 'string' && Boolean(this.walk(at)?.seconds);
    if (v.by === this.x && this.x) this.view(v, MOVE.KEEP);
    delete v.kept;
    delete v.place;
    delete v.turned;
    delete v.scene;
    v[typeof at === 'string' ? 'kept' : 'place'] = at;
    v.cut = cut;
    v.held = false;
    const seen = v.stood !== null && v.stood !== undefined && v.by === this.x; // else there is nothing to set out from
    v.stood = null;
    this.eye = v;
    if (this.gl && this.x && this.views.includes(v)) this.trips.go(v, () => this.stand(v), !seen ? 0 : walks ? undefined : seconds, walks ? () => this.walks(v, seconds, then) : then);
    else then?.();
    this.again();
  }

  /** What there is to say of the scene of a name that is a walk (`Host::walk`): how many `seconds` it takes, how `far` it goes and what it
   * `meets`; nothing in it where what it goes along is gone. Null for one that stands still. */
  walk(name) {
    const i = this.x ? this.names.indexOf(name) : -1;
    return i < 0 ? null : this.json(this.x.solid_walk(i));
  }

  /** Has a view that is at a walk go along, in its own time or in `seconds`; `then()` comes after it, or at once where it stands still. */
  walks(v, seconds, then) {
    if (this.waiting(v, () => this.walks(v, seconds, then))) return;
    const { kept } = v;
    const told = this.walk(kept);
    if (!told?.seconds) return then?.();
    this.trips.walk(v, () => this.view(v, MOVE.WALK, this.names.indexOf(kept)), seconds ?? told.seconds, then);
    this.again();
  }

  /** Goes round what is picked, or what `to` names ([`Solid.name`]), or all of them, as with null; `forever` until it is stopped. */
  round(v, { degrees = 360, seconds = (ROUND * Math.abs(degrees)) / 360, to, forever } = {}) {
    if (this.waiting(v, () => this.round(v, { degrees, seconds, to, forever }))) return;
    const id = to === undefined ? this.lit.at(-1)?.part : null;
    const about = to ? () => (this.name(to), this.view(v, MOVE.ABOUT, degrees)) : () => this.view(v, MOVE.ROUND, this.rows.findIndex((r) => r.id === id), degrees);
    this.view(v, MOVE.KEEP);
    this.trips.round(v, about, degrees, seconds, forever);
    this.again();
  }

  /** Comes near what `to` names, in `seconds` where they are given. */
  comes(v, to, seconds) {
    if (this.waiting(v, () => this.comes(v, to, seconds))) return;
    this.view(v, MOVE.KEEP);
    this.trips.go(v, () => (this.name(to), this.view(v, MOVE.NEAR)), seconds);
    this.strayed(v, false);
    this.again();
  }

  /** Names what a program means: a solid's id, a name that solids or a layer have, or a box, `[x, y, z, x, y, z]` in mm from its
   * lowest corner to its highest; or what is picked, `{ solids, lines }`. How many solids in sight it is, each piece of a line counted
   * too, or 1 for a box. */
  name(to) {
    if (this.stale) this.paints(), this.follow();
    return Number(new TextDecoder().decode(served(this.x, 'solid_name', new TextEncoder().encode(JSON.stringify(to)))));
  }

  /** Whether a view that nothing was painted in yet has `act` wait until it is there. */
  waiting(v, act) {
    const there = this.x && !this.stale && v.by === this.x;
    this.later = there ? null : act;
    if (!there) this.again();
    return !there;
  }

  /** Calls a view by the place at `n` without moving it. */
  call(v, n) {
    if (v.place === n) return;
    delete v.kept;
    v.stood = v.place = n;
    this.named();
  }

  /** Where the view last touched stands, for the book to keep. */
  stands(v = this.eye) {
    this.x?.solid_look(v.n);
    return this.json(this.x?.solid_stand() ?? 0);
  }

  /** Moves the view last touched. */
  move(...by) {
    const v = this.eye;
    if (!this.x || !v) return;
    const whole = [MOVE.FIT, MOVE.NEAR, MOVE.TURN].includes(by[0]);
    const again = [MOVE.BACK, MOVE.NEXT].includes(by[0]);
    const softly = whole || again;
    v.held ||= by[0] !== MOVE.FIT;
    if (!softly || this.trips.rounds(v)) this.trips.stop(v);
    // One that stood a moment, or that a command leaves, is a view to come back to (`pad/been.rs`).
    const now = performance.now();
    if (!again && (whole || now - (this.moved ?? -Infinity) > 500)) this.view(v, MOVE.KEEP);
    this.moved = again ? null : now; // what the hand does next goes on from here
    softly ? this.trips.go(v, () => this.view(v, ...by)) : this.view(v, ...by);
    this.strayed(v, by[0] === MOVE.ORBIT || by[0] === MOVE.TURN);
    this.again();
  }

  /** It is not where its name says any more: turned, a front is a front no more; and a kept view that was moved is not the kept one. */
  strayed(v, turned) {
    const from = turned && v.place !== AXONOMETRIC && v.place !== PERSPECTIVE;
    if (v.kept !== undefined || from) this.call(v, this.stands(v).perspective ? PERSPECTIVE : AXONOMETRIC);
    if (turned && !v.turned) (v.turned = true), this.named();
  }

  /** What a drag of the zoom key asks of a drawing, for a view of 3D. */
  steer({ do: what, k, dx, dy }) {
    what === 'zoom' ? this.closer(k) : this.move(MOVE.PAN, dx, dy);
  }

  /** What a zoom key does, in every view of 3D; each keeps how it stood, to go back to. */
  everywhere(id) {
    const was = this.eye;
    for (const v of this.views) (this.eye = v), (this.moved = null), this.keys[id]?.();
    this.eye = was;
  }

  /** Zoom waits in the session for a window (`pad/zooming.rs`), or it does no more. */
  wait(on) {
    if (this.waits !== on) this.drop();
    this.waits = on;
  }

  /** The window that is being drawn goes. */
  drop() {
    this.frame?.remove();
    this.frame = null;
  }

  /** A quick click of the right button, or a tap of two `fingers`, at `at` of the view on `el`: the session has the last command for the
   * one, and the window of commands for the other. */
  aside(el, at, fingers) {
    if (!this.x) return;
    this.x.solid_look(this.eye.n);
    const on = this.under(at, Boolean(fingers));
    const [r, zero] = [el.getBoundingClientRect(), document.getElementById('pad').getBoundingClientRect()];
    this.sight.send({ do: 'aside', at: [r.left + at[0] - zero.left, r.top + at[1] - zero.top], on: on && { part: on.part, place: on.place }, fingers });
  }

  /** The window that picks is drawn: the session takes what lies in it, `by` as `pick` has it. */
  within({ at, end }, by) {
    this.x.solid_look(this.eye.n);
    const corners = [at, [end[0], at[1]], end, [at[0], end[1]]].map((p) => this.json(this.x.solid_sight(...p, 0, 0)));
    const window = { from: at, to: end, corners, all: this.drawings(this.eye) };
    this.sight.send({ do: 'parts', parts: this.json(this.x.solid_within(...at, ...end)), window, ...by });
  }

  /** The window is drawn: what is in it fills the view. */
  fill({ size, middle }) {
    const [, , w, h] = this.eye.box;
    this.move(MOVE.PAN, w / 2 - middle[0], h / 2 - middle[1]);
    this.closer(Math.min(w / Math.max(size[0], 1), h / Math.max(size[1], 1)));
    this.framed();
  }

  /** Zooms on the middle of the view. */
  closer(by) {
    const [, , w, h] = this.eye.box;
    this.move(MOVE.ZOOM, w / 2, h / 2, by);
  }

  size() {
    if (!this.room(0, 0)) return;
    if (!this.stale) for (const v of this.views) this.stand(v);
  }

  /** Has the canvas be as large as the window, and as `w` by `h` px where that is a little more: what a picture under a drawing once
   * took stays, beyond the edge of the window, as a canvas made smaller waits for all that the graphics still do. Whether there is a window. */
  room(w, h) {
    const { canvas } = this;
    const { style, width, height } = canvas;
    [style.width, style.height] = ['', ''];
    const window = [canvas.clientWidth, canvas.clientHeight];
    if (window.includes(0)) return false;
    const dpr = Math.min(devicePixelRatio || 1, FINEST);
    // In whole px of the page, or the two sizes are not to each other as `dpr`.
    const sides = window.map((has, i) => Math.max(has, ...[[w, h], [width, height]].map((of) => Math.ceil(of[i] / dpr)).filter((n) => n <= has * BEYOND)));
    const [wide, high] = sides.map((n) => Math.round(n * dpr));
    if (width !== wide) canvas.width = wide;
    if (height !== high) canvas.height = high;
    [style.width, style.height] = sides.map((n) => `${n}px`);
    return true;
  }

  // ---- painting

  get gl() {
    return this.brush.gl;
  }

  get meshes() {
    return this.brush.batch.meshes;
  }

  /** What is shown changed. */
  draw() {
    this.settle.again();
    this.paint();
  }

  /** Paints all views; the one that stands as fine as it is by now. */
  paint() {
    const { gl } = this;
    if (gl.isContextLost()) return;
    this.brush.clear();
    for (const v of this.views) {
      if (v.looks && this.settle.share(v) < 1) this.brush.view(v, this);
      this.settle.lay(v);
    }
    gl.bindVertexArray(null);
    this.grid?.draw(this.views);
  }

  /** Paints the solids small into `canvas`, seen from a place in a dress or as the scene of a name, at the next frame: first where they were not yet so. */
  portrait(canvas, place, dress) {
    const [w, h] = PORTRAIT;
    Object.assign(canvas, { width: w, height: h });
    const known = `${place} ${JSON.stringify(dress ?? {})}`;
    const done = this.portraits.get(known);
    if (done) return void canvas.getContext('2d').drawImage(done, 0, 0);
    this.sitters.push([canvas, known, place, dress]);
    this.sitting ||= requestAnimationFrame(() => this.sit());
  }

  /** Paints those that wait, on the canvas of all views, before what belongs there. */
  sit() {
    const sitters = this.sitters.splice(0);
    this.sitting = 0;
    if (!this.x || !this.gl || !this.on || this.gl.isContextLost()) return;
    const { eye } = this;
    const dpr = this.canvas.width / this.canvas.clientWidth;
    const [w, h] = PORTRAIT;
    const v = { n: SPARE, box: [0, 0, w / dpr, h / dpr], ...this.spare };
    for (const [canvas, known, place, dress] of sitters) {
      const scene = typeof place === 'string';
      if (scene && !this.names.includes(place)) continue;
      v.dress = dress;
      this.x.solid_look(v.n);
      this.view(v, MOVE.RESIZE, ...v.box.slice(2));
      if (scene) this.view(v, MOVE.KEPT, this.names.indexOf(place));
      this.wear(v, !scene);
      scene ? this.view(v, MOVE.PAN) : this.view(v, MOVE.STAND, place);
      this.brush.clear();
      this.brush.view(v, Object.create(this, { grid: { value: null } })); // nothing of the grid stands out in it
      const done = Object.assign(document.createElement('canvas'), { width: w, height: h });
      done.getContext('2d').drawImage(this.canvas, 0, 0, w, h, 0, 0, w, h);
      this.portraits.set(known, done);
      canvas.getContext('2d').drawImage(done, 0, 0);
    }
    if (eye) this.x.solid_look(eye.n);
    this.paint();
  }

  /** Whether a click there, px of the view on `el`, picks a solid. */
  takes(el, at) {
    const v = !this.aims && !this.waits && this.views.find((v) => v.el === el);
    if (!v || !this.x) return false;
    return Boolean(this.grid?.hover(v, at)) || this.pointed(v, at) || this.meets(this.seen(v, at));
  }

  /** Whether the view shows all that is drawn, and not only the lines that make no solid. */
  drawings(v) {
    return Boolean(v.dress?.figures);
  }

  /** The solid that a click takes there, and those behind it (`Host::pick` in `solid-web`), in the view that is looked at. */
  under(at, touch) {
    return this.json(this.x.solid_pick(...at, touch ? REACH.touch : REACH.other));
  }

  /** A point of the view as the session finds its lines by it (`pad/lined.rs`): the line of sight, and the face it meets first. */
  seen(v, at, met) {
    this.x.solid_look(v.n);
    met ??= this.under(at);
    return { ...this.json(this.x.solid_sight(...at, 0, 0)), at: met?.at ?? null, out: met?.out ?? null, behind: met?.behind ?? [], hidden: met?.hidden ?? [], all: this.drawings(v) };
  }

  /** What a tool that looks for a line has to know of a point of the view: the face that hides what lies behind it. */
  lies(v, at) {
    const met = this.under(at);
    return { face: met?.out ? { at: met.at, out: met.out } : null, all: this.drawings(v) };
  }

  /** Whether a solid lies there. */
  pointed(v, at) {
    this.x.solid_look(v.n);
    return Boolean(this.under(at));
  }

  /** A tap is a place for the tool in hand, or no longer; `picks` while it asks for its things. */
  aim(on, picks) {
    this.aims = on;
    this.works = on || picks;
    document.body.classList.toggle('at-work', this.works);
    this.facts.room();
  }

  // ---- what is said

  /** One part with its size and volume, how they were measured, and apart from that whether the solid was checked. */
  row(r) {
    if (r.refused) return `<li><b>${esc(r.name)}</b><span class="bad">Not built: ${esc(r.why)}</span></li>`;
    const withs = (r.with ?? []).map((w) => {
      const how = { join: 'Joined with', cut: 'Cut by', common: 'What it has in common with' }[w.by];
      const apart = r.apart?.includes(w.name);
      return `<span${apart ? ' class="bad"' : ''}>${how} ${esc(w.name)}${apart ? ', which does not touch it' : ''}</span>`;
    }).join('');
    const how = { brep: 'measured on the exact surfaces', tessellation: 'measured on triangles, about right' }[r.measured] ?? 'measured in an unknown way';
    const times = r.places.length === 1 ? 'one place' : `${r.places.length} places`;
    return `<li><b>${esc(r.name)}</b>${r.role ? `, ${esc(r.role)},` : ''} in ${times}<span>${size(r)}${r.places.length > 1 ? ' each' : ''}, ${how}</span>
        ${withs}<span${r.checked ? '' : ' class="bad"'}>${r.checked ? 'The solid passed its checks' : 'The solid is not checked'}</span></li>`;
  }

  /** The part that is picked, or the few that are; with none picked one line, how many there are and whether they passed, which
   * comes anew when they were checked just now (`fresh`). */
  tell(fresh = false) {
    this.told = JSON.stringify(this.eye?.key ?? []);
    const p = this.face;
    const lit = new Set(this.lit.map((s) => s.part));
    const bad = this.rows.filter(faulty);
    const key = (this.eye?.key ?? []).map(({ name, colour }) => `<span class="element"><i style="background:${esc(colour)}"></i>${esc(name)}</span>`).join('');
    if (!lit.size && !key) return this.facts.parts(this.rows.length, bad.length, fresh);
    const told = lit.size > FEW ? bad.filter((r) => lit.has(r.id)).slice(0, FEW) : this.rows.filter((r) => lit.has(r.id));
    const several = this.lit.length > 1 ? `<p>${this.lit.length} picked</p>` : '';
    const side = p && { start: 'the figure’s side', end: 'the far side', top: 'the top', bottom: 'the bottom', front: 'the front', back: 'the back', side: `edge ${p.span + 1} of its path`, inside: 'the inside of its shell', rim: 'its rim' }[p.face];
    const picked = p ? `<p>${esc(this.rows.find((r) => r.id === p.part)?.name ?? p.name)}, place ${p.place + 1}: ${side ?? 'a face with no single name'}${p.of ? ` of ${esc(p.of)}` : ''}</p>` : '';
    this.facts.say(`${key && `<p>${key}</p>`}${several}<ul>${told.map((r) => this.row(r)).join('')}</ul>${picked}${this.on && p ? this.nearby(p) : ''}`);
  }

  /** The same in words, for a program beside the hand. */
  get failed() {
    const why = (r) => (r.refused ? `not built, so it does not show: ${r.why}` : r.apart?.length ? `it shows, but without ${r.apart.join(', ')}, which does not touch it` : 'it shows, but its check failed');
    return this.rows.filter(faulty).map((r) => ({ part: r.id, why: why(r) }));
  }

  /** The parts that did not pass are picked and shown. */
  faults() {
    this.sight.send({ do: 'parts', parts: this.rows.filter(faulty).map((r) => ({ part: r.id })), more: false });
    this.keys.zoom_selection();
  }

  /** The face that the last click met, while its solid is picked. */
  get face() {
    const { part, place } = this.met ?? {};
    return this.lit.some((s) => s.part === part && (s.place ?? place) === place) ? this.met : null;
  }

  /** The session says which solids are picked, for a command that is done lets them go, and whether a window picks now; `covered`, that the one
   * picked lies behind a face and shows through it. */
  lets(lit, framing, looked = [], covered = false) {
    this.framing = framing;
    if (!framing && !this.waits) this.drop();
    const same = JSON.stringify(looked) === JSON.stringify(this.looked) && covered === this.covered;
    Object.assign(this, { looked, covered });
    if (JSON.stringify(lit) === JSON.stringify(this.lit)) return void (same || this.again());
    this.lit = lit;
    this.tell();
    this.again();
  }

  /** What is beside the picked part, once it is measured: that can take half a second, so it waits until the hand rests. */
  nearby(p) {
    const of = `${p.part} ${p.place}`;
    if (this.found?.of === of) return this.found.words;
    clearTimeout(this.measures);
    this.measures = setTimeout(() => {
      if (!this.on || this.face?.part !== p.part || this.face.place !== p.place) return;
      if (performance.now() - this.settle.hand >= QUIET) this.found = { of, words: this.beside(p) };
      this.tell();
    }, QUIET);
    return '';
  }

  /** The corners of the one solid that is picked, in each of its places where it is picked in all. */
  corners() {
    const [one, more] = this.lit;
    const i = this.rows.findIndex((r) => r.id === one?.part);
    if (more || i < 0) return [];
    const places = one.place == null ? this.rows[i].places ?? [] : [one.place];
    return places.flatMap((place) => this.json(this.x.solid_corners(i, place)) ?? []);
  }

  /** What the picked part clashes with, and what stands nearest to it. */
  beside({ part, place }) {
    const i = this.rows.findIndex((r) => r.id === part);
    const said = (b) => {
      const name = `${esc(b.name)}${this.rows.find((r) => r.id === b.part)?.places?.length > 1 ? `, place ${b.place + 1}` : ''}`;
      if (b.clash !== undefined) return `<p class="bad">Clashes with ${name}: ${Number((b.clash / 1e9).toPrecision(3))} m³ in both</p>`;
      if (b.unjudged !== undefined) return `<p class="bad">Meets ${name}; how much is in both is not known: ${esc(b.unjudged)}</p>`;
      return `<p>${b.apart > 1e-6 ? `Nearest: ${name}, ${b.apart < 0.1 ? 'less than 0.1' : mm(b.apart)} mm away` : `Touches ${name}`}</p>`;
    };
    return i < 0 ? '' : (this.json(this.x.solid_beside(i, place)) ?? []).map(said).join('');
  }
}
