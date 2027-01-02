// The pad module and its exports, wrapped. Every rule runs in the module; this file only moves bytes.

/** Effect bits returned by every call (crates/sketchbook/src/pad/mod.rs, Effects::bits). */
export const FX = { SCENE: 1, CHROME: 2, VIEW: 4, TICK: 8, BOOK: 16, WAKE: 32, MORE: 64 };
const REFUSED = 0x80000000;

const enc = new TextEncoder();
const dec = new TextDecoder();

/** Instantiates a module from bytes or a URL. The drafting module takes `modules`, the link to those it asks. */
export async function instantiate(source, modules = null) {
  let exports;
  const imports = modules ? { modules: modules.link(() => exports.memory) } : {};
  let bytes = source;
  if (!(source instanceof ArrayBuffer || ArrayBuffer.isView(source))) {
    const res = await fetch(source);
    if (!res.ok) throw new Error(`${source}: ${res.status}`);
    bytes = await res.arrayBuffer();
  }
  exports = (await WebAssembly.instantiate(bytes, imports)).instance.exports;
  return exports;
}

/**
 * A module's exports, watched. A fault inside a module leaves it unusable: `stopped` hears of the first one, and every call
 * from then on fails with the same words.
 */
function watched(exports, stopped) {
  let over = null;
  const call = (f) => (...args) => {
    if (over) throw over;
    try {
      return f(...args);
    } catch (cause) {
      over = new Error('that part of the program stopped; try again', { cause });
      stopped(over);
      throw over;
    }
  };
  return Object.fromEntries(Object.entries(exports).map(([name, f]) => [name, typeof f === 'function' ? call(f) : f]));
}

/** Hands a module `bytes` through its buffer and copies the answer out; `run` is the export that answers. */
export function served(x, run, bytes) {
  const at = x.io_reserve(bytes.length);
  new Uint8Array(x.memory.buffer, at, bytes.length).set(bytes);
  const n = x[run](bytes.length);
  const answer = new Uint8Array(x.memory.buffer, x.io_ptr(), n & 0x7fffffff).slice();
  if (n & REFUSED) throw new Error(dec.decode(answer));
  return answer;
}

/**
 * The modules the drafting module asks through its two imports: the region work it does not link
 * and the cut of the solids. Each is a function from a question's bytes to the answer's, or to null while its module has
 * not loaded; its place is the number it is asked by. This class only copies the bytes.
 */
export class Modules {
  answer = null;

  constructor(...serve) {
    this.serve = serve;
  }

  /** The imports; `memory()` is the asking module's memory once it exists. */
  link(memory) {
    return {
      ask: (of, ptr, len) => {
        this.answer = this.serve[of]?.(new Uint8Array(memory().buffer, ptr, len)) ?? null;
        return this.answer ? this.answer.length : -1;
      },
      take: (ptr) => new Uint8Array(memory().buffer, ptr, this.answer.length).set(this.answer),
    };
  }
}

/** The analysis module: regions and offsets. Until `load` has finished the tools say it has not loaded yet; `wanted` hears of the first that asks. */
export class Analysis {
  x = null;
  wanted = () => {};

  /** Loads the module from bytes or a URL. */
  async load(source) {
    this.x = await instantiate(source);
  }

  serve = (question) => {
    if (!this.x) {
      this.wanted();
      return null;
    }
    try {
      return served(this.x, 'analysis_serve', question);
    } catch (e) {
      // A trap leaves the module unusable: drop it, so the tools refuse rather than the page stopping.
      this.x = null;
      console.error(e);
      return null;
    }
  };
}

/**
 * The files module (crates/files-web): a sheet as a file for another program, written from the book's text, and the
 * drawing in a file to import.
 */
export class Files {
  /** `source` is the module's bytes or URL. */
  constructor(source) {
    this.source = source;
    this.loading = null;
  }

  /** Loads the module once; one that did not come, or that stopped, is asked for again next time. */
  load() {
    const again = () => (this.loading = null);
    this.loading ??= instantiate(this.source).then(
      (x) => watched(x, again),
      (e) => {
        again();
        throw e;
      },
    );
    return this.loading;
  }

  /** The sheet as 'svg', 'pdf' or 'dxf' bytes, and what was left out in words; throws with the reason for none. */
  async write(kind, sheet, book) {
    const request = enc.encode(`${kind}\n${sheet}\n${book}`);
    return this.ask(request, (x, read) => written(x, x.files_write(request.length), read));
  }

  /** All pages of the book as one file, and what of them is not as the model has it, a line each; no bytes where that is to be
   *  chosen first (`partial`). `built` is what the 3D module says of the book, empty where it cannot. Throws as `write`. */
  issue(book, built, partial) {
    return this.write('issue', `${partial ? 'partial' : ''}\n${built}`, book);
  }

  /**
   * The drawing a DXF file's bytes hold, for a call of `import_dxf`; `answers` is what the file does not say itself, a
   * `unit` and the `weights` of its colours. Throws as `write`.
   */
  async read(bytes, answers = {}) {
    const head = enc.encode(`${JSON.stringify(answers)}\n`);
    const request = new Uint8Array(head.length + bytes.length);
    request.set(head);
    request.set(bytes, head.length);
    const [out, text] = await this.ask(request, (x, read) => answered(x.files_read(request.length), read));
    const answer = dec.decode(text);
    if (out & REFUSED) throw new Error(answer);
    return JSON.parse(answer);
  }

  /** Takes a saved file's bytes apart, as the pad does ([`Pad.apart`]), for one so large that the pad would hold its room for good. */
  async open(bytes) {
    const [out, answer] = await this.ask(bytes, (x, read) => answered(x.files_open(bytes.length), read));
    if (out & REFUSED) throw new Error(dec.decode(answer));
    return taken(answer);
  }

  /** The `.mies` file that holds `book` and `parts`, `{ name, blob }` each: its bytes, and in words what is not in it where it is `clean`,
   *  without what was deleted and without the talks. A `packed` one is smaller and takes longer. */
  async save(book, parts, { clean = false, packed = false } = {}) {
    const text = enc.encode(book);
    const all = await Promise.all(parts.map(({ blob }) => blob.arrayBuffer()));
    const rows = parts.map(({ name, blob }) => ({ name, type: blob.type, size: blob.size }));
    const head = enc.encode(`${JSON.stringify({ book: text.length, parts: rows, packed, clean })}\n`);
    const message = new Uint8Array(await new Blob([head, text, ...all]).arrayBuffer());
    return this.ask(message, (x, read) => written(x, x.files_save(message.length), read));
  }

  /** Puts a request into the module's buffer and gives what `call` makes of the module and of `read`, which copies an answer of `len`
   *  bytes out. All in one go: the buffer is one, so nothing may wait between the request and its answer. */
  async ask(bytes, call) {
    const x = await this.load();
    const ptr = x.io_reserve(bytes.length);
    new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
    return call(x, (len) => new Uint8Array(x.memory.buffer, x.io_ptr(), len).slice());
  }
}

/** The file that a call wrote, and in words what is not in it; throws with the reason for none. */
function written(x, out, read) {
  if (out & REFUSED) throw new Error(dec.decode(read(out & 0x7fffffff)));
  return { bytes: read(out), told: dec.decode(read(x.files_told())) };
}

/** The book in the message of a file, as text, and its other parts, `{ name, blob }` each. */
function taken(message) {
  let at = message.indexOf(10) + 1;
  const head = JSON.parse(dec.decode(message.subarray(0, at)));
  const next = (size) => message.subarray(at, (at += size));
  const book = dec.decode(next(head.book));
  return { book, packed: Boolean(head.packed), parts: head.parts.map(({ name, type, size }) => ({ name, blob: new Blob([next(size)], { type }) })) };
}

/** What a call answered, and the bytes of it. */
const answered = (out, read) => [out, read(out & 0x7fffffff)];

export class Pad {
  /** Whether the module has stopped: it answers nothing more, and what it held is lost. `stopped` hears of it. */
  over = false;
  stopped = null;
  /** Hears that a drawing has come in sight that is behind the solids, and takes more than one go. */
  more = () => {};
  /** What the time is, for a change that no hand makes; the page sets it. Without one the last input tells it. */
  clock = null;

  /** `seed` keeps item ids distinct between devices; `epoch` is the wall clock in ms. */
  constructor(exports, seed, epoch) {
    this.x = watched(exports, (e) => {
      this.over = true;
      this.stopped?.(e);
    });
    this.fx = this.x.pad_new(seed >>> 0, epoch);
  }

  /** Takes a saved file's bytes apart: the text of its book, whether it is `packed`, and its other parts, `{ name, blob }` each; throws with the reason. The open book stays. */
  apart(file) {
    return taken(served(this.x, 'pad_apart', file));
  }

  /** The exchange buffer's bytes `[0, len)`, valid until the next call into the module. */
  bytes(len) {
    return new Uint8Array(this.x.memory.buffer, this.x.io_ptr(), len);
  }

  input(phase, pointer, id, button, x, y, pressure, tilt, t, mods, clicks = 0, resting = 0, toward = 0) {
    return this.x.pad_input(phase, pointer, id, button, x, y, pressure, tilt, t, mods, clicks, resting, toward);
  }
  wheel(x, y, dx, dy, mods, t) {
    return this.x.pad_wheel(x, y, dx, dy, mods, t);
  }
  tick(t) {
    return this.x.pad_tick(t);
  }

  /** Sends an object as JSON to an export; returns what it answers, or throws with the pad's reason. */
  send(f, obj) {
    const bytes = enc.encode(JSON.stringify(obj));
    const ptr = this.x.io_reserve(bytes.length);
    new Uint8Array(this.x.memory.buffer, ptr, bytes.length).set(bytes);
    const out = f(bytes.length);
    if (out & REFUSED) throw new Error(dec.decode(this.bytes(out & ~REFUSED & 0x7fffffff)));
    return out;
  }

  now() {
    if (this.clock) this.x.pad_now(this.clock());
  }

  /** Runs a command object; returns effect bits. */
  command(cmd) {
    this.now();
    return this.send(this.x.pad_command, cmd);
  }

  /** The drafting module only: a row called dry with `{id, args, checks}`; returns its proposal. */
  call(req) {
    return JSON.parse(dec.decode(this.bytes(this.send(this.x.pad_call, req))));
  }

  /** The drafting module only: the parts and the paths they are made from, as the 3D module takes them, where they are other than in the book with
   * the sign `had`; all of them for an empty one. */
  partsSince(had) {
    return served(this.x, 'pad_parts_since', had).slice();
  }

  /** The drafting module only: the sign of what the solids are made from, another once that has changed. */
  madeFrom() {
    return this.bytes(this.x.pad_made_from()).slice();
  }

  /** The drafting module only: what is drawn on the views of the building, in the model (`figures::Painted::bytes`). */
  figures(all) {
    return this.bytes(this.x.pad_figures(all ? 1 : 0)).slice();
  }

  /** The drafting module only: the boxes of those lines, for the 3D module (`figures::reach`). */
  reach(all) {
    return this.bytes(this.x.pad_reach(all ? 1 : 0)).slice();
  }

  /** The drafting module only: where the section of this id cuts the solids, in the model (`figures::section`); nothing where it is none. */
  section(id) {
    const cut = this.bytes(this.x.pad_section(this.put(id))).slice();
    if (this.x.pad_more()) this.more();
    return cut;
  }

  /** The drafting module only: whether a click in a 3D view picks a line there (`Solids.seen`, `pad/lined.rs`). */
  meets(seen) {
    return Boolean(this.x.pad_meets?.(this.put(JSON.stringify(seen))));
  }

  /** Text for the module to read; returns how long it is. */
  put(text) {
    const said = enc.encode(text);
    this.bytes(said.length, this.x.io_reserve(said.length)).set(said);
    return said.length;
  }

  /** The drafting module only: what the tool in hand shows in the model (`tool/space.rs`), or null. */
  space() {
    const long = this.x.pad_space?.();
    return long ? JSON.parse(dec.decode(this.bytes(long))) : null;
  }

  /** The drafting module only: what a click at this point of the drawing's canvas selects there: 0 for nothing, 1 for things, and
   * from 2 on a line of the grid, by its place among `gridEnds()`; below 0 an instrument, which a press there moves (-1), turns (-2) or
   * sizes (-3), or its centre mark (-4). */
  takes(at) {
    return this.x.pad_takes_at?.(...at) ?? 0;
  }

  /** The drafting module only: what the chosen things have in common, and the calls that set it; null where nothing is chosen.
   * `seen`: whether 3D is in sight; `alone`: of a solid in several places, the one picked. */
  chosen(seen, alone) {
    return JSON.parse(dec.decode(this.bytes(this.x.pad_chosen(seen ? 1 : 0, alone ? 1 : 0))));
  }

  /** The drafting module only: the building's grid as its window lists it, with the floors: the one at hand, or the `which`th from 1. */
  grid(which = 0) {
    return JSON.parse(dec.decode(this.bytes(this.x.pad_grid(which))));
  }

  /** The drafting module only: the lines of the grid that the drawing in hand shows, or that of the `pane`th from 0: each with where it ends; `shift` is how far one that is being moved has gone, and what goes along. */
  gridEnds(pane = -1) {
    return JSON.parse(dec.decode(this.bytes(this.x.pad_grid_ends(pane + 1))));
  }

  /** The same as they lie on the ground, for the views in 3D. */
  groundEnds() {
    return JSON.parse(dec.decode(this.bytes(this.x.pad_ground_ends())));
  }

  /** The drafting module only: how much lies on each layer, and last on none. */
  onLayers() {
    return JSON.parse(dec.decode(this.bytes(this.x.pad_on_layers())));
  }

  /** The drafting module only: cuts the sections again, now that the 3D module has come; returns effect bits. */
  follow(all) {
    return this.x.pad_follow(Number(all));
  }

  // The drafting module only: the other 2D views of the window, by number (crates/sketchbook/src/pad/pane.rs).
  /** Has one show a sheet at this size, px. */
  paneShow(i, sheet, width, height) {
    const bytes = enc.encode(sheet);
    new Uint8Array(this.x.memory.buffer, this.x.io_reserve(bytes.length), bytes.length).set(bytes);
    const shows = Boolean(this.x.pane_show(i, bytes.length, width, height));
    if (this.x.pad_more()) this.more();
    return shows;
  }
  /** Has one show the part `[x0, y0, x1, y1]` of its sheet to its edges, or all that is on it. */
  paneFrame(i, part) {
    this.x.pane_frame(i, ...(part ?? [NaN, NaN, NaN, NaN]));
  }
  /** Its scene changes, as `scene`; empty when nothing changed. */
  paneScene(i) {
    const n = this.x.pane_scene(i);
    return new DataView(this.x.memory.buffer, this.x.io_ptr(), n);
  }
  paneView(i) {
    this.x.pane_view(i);
    return this.matrix();
  }
  paneWheel(i, x, y, dx, dy, mods) {
    this.x.pane_wheel(i, x, y, dx, dy, mods);
  }
  /** Goes a way of Zoom, by its command's id, in every 2D view; returns effect bits. */
  zoomEach(id) {
    const bytes = enc.encode(id);
    new Uint8Array(this.x.memory.buffer, this.x.io_reserve(bytes.length), bytes.length).set(bytes);
    return this.x.zoom_each(bytes.length);
  }
  /** Works on what it shows, and it shows what was worked on; returns effect bits. */
  paneWork(i) {
    return this.x.pane_work(i);
  }

  /** The drafting module only: commits the identified proposal; returns effect bits. */
  commit({ base, proposal }) {
    this.now();
    return this.send(this.x.pad_commit, { base, proposal });
  }

  /** The drafting module only: what the pad says to a program's question, and the effect bits it had. */
  answer(question) {
    this.now();
    const bytes = enc.encode(question);
    const ptr = this.x.io_reserve(bytes.length);
    new Uint8Array(this.x.memory.buffer, ptr, bytes.length).set(bytes);
    const len = this.x.pad_answer(bytes.length);
    const bits = new DataView(this.x.memory.buffer, this.x.io_ptr(), len).getUint32(0, true);
    return { text: dec.decode(this.bytes(len).subarray(4)), bits };
  }

  /** The drafting module only: opens an empty drawing for a script of chapters, to be played from its first step; returns
   *  effect bits. */
  script(text) {
    const bytes = enc.encode(text);
    new Uint8Array(this.x.memory.buffer, this.x.io_reserve(bytes.length), bytes.length).set(bytes);
    const out = this.x.pad_script(bytes.length);
    if (out & REFUSED) throw new Error(dec.decode(this.bytes(out & 0x7fffffff)));
    return out;
  }

  /** Plays its next step: `{ bits, chapter, title, step, of, said, quiet }`, or null once all are played. */
  play() {
    const out = this.x.pad_play();
    const len = out & 0x7fffffff;
    if (out & REFUSED) throw new Error(dec.decode(this.bytes(len)));
    if (!len) return null;
    const bits = new DataView(this.x.memory.buffer, this.x.io_ptr(), len).getUint32(0, true);
    return { bits, ...JSON.parse(dec.decode(this.bytes(len).subarray(4))) };
  }

  /** The heights of a paper's relief, a byte a cell, as many across as up. */
  relief(code) {
    return this.bytes(this.x.pad_relief(code)).slice();
  }

  /** Scene records since the last call, as a DataView valid until the next call. */
  scene() {
    const len = this.x.pad_scene();
    return new DataView(this.x.memory.buffer, this.x.io_ptr(), len);
  }
  chrome() {
    return JSON.parse(dec.decode(this.bytes(this.x.pad_chrome())));
  }
  /** What stands beside the pointer. */
  values() {
    return dec.decode(this.bytes(this.x.pad_values()));
  }
  book() {
    return dec.decode(this.bytes(this.x.pad_book()));
  }
  /** The book as its file keeps it: without what a cut of the solids makes again. While a hand draws only the sheets that changed are written
   * anew; `whole` writes them all, for a file that a person saves. */
  saved(whole = false) {
    return dec.decode(this.bytes(this.x.pad_saved(Number(whole))));
  }
  matrix() {
    return Array.from(new Float64Array(this.x.memory.buffer.slice(this.x.io_ptr(), this.x.io_ptr() + 48)));
  }
  /** The view transform `[a, b, c, d, e, f]`: sheet units to CSS px. */
  view() {
    this.x.pad_view();
    return this.matrix();
  }
}
