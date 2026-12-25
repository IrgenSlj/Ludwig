// The solids in 3D (PLAN L5, W1, W3): the parts of the open book, painted from what the 3D module gives (crates/solid-web),
// in each 3D part of the window. The module has every rule: it builds the solids on Ludwig's own kernel, holds the views
// and says which face lies under the pointer; it also cuts the book's sections, with 3D open or not. This file fetches it
// when 3D is first opened or a section is to be cut, fills the graphics buffers and passes the pointer on. One canvas over
// the whole window paints all the parts, so the solids are uploaded once.

import { instantiate, served } from './wasm.js';
import { Facts } from './facts.js';
import { esc } from './dom.js';
import { MOVE } from './pointer3d.js';
import { Sight } from './sight.js';

const SOLID_WASM = new URL('./solid.wasm', import.meta.url);
/** As many parts as have room for their notes under the model. */
const FEW = 3;
const mm = (n) => String(Number(n.toFixed(3)));
const size = (r) => `${r.size.map(mm).join(' × ')} mm · ${Number((r.volume / 1e9).toPrecision(6))} m³`;
const faulty = (r) => !r.checked || r.apart?.length;
/** So far the key turns the solids, degrees: to the next corner. */
const CORNER = 45;
/** Two of the places, by their order in `view::From::ALL`: what a view is called once it was turned. */
export const [AXONOMETRIC, PERSPECTIVE] = [3, 4];
/** The kept view that Home goes to, where a book has one of this name. */
const HOME = 'Home';
/** A small picture of the solids, device px, four times as fine as it is shown so that the edges are thin; and the module's number for the view it is seen by. */
const PORTRAIT = [276, 188];
const SPARE = 15;
/** How much closer one press of a zoom key comes. */
const CLOSER = 1.25;
const REFUSED = 0x80000000;
/** Floats for each place of a part (`Host::looks`): the matrix to clip space, the way to the eye, the matrix to the ground
 * under it, then red, green, blue, how much there is of it and whether it hides what is behind. */
const [EYE, FOOT, TONE, LOOK] = [16, 19, 35, 40];
/** Floats after them all: the origin's mark, four line ends; the matrix from the model to clip space; how wide the edges are, how strong those behind, and whether the
 * shade on the ground is seen. */
const [CROSS, MODEL, REST] = [12, 16, 3];
const WHOLE = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);

const VERTEX = `#version 300 es
layout(location=0) in vec3 at;
layout(location=1) in vec3 normal;
uniform mat4 clip;
uniform vec3 eye;
out float facing;
void main() { gl_Position = clip * vec4(at, 1.0); facing = dot(normal, eye); }`;
// A face is lit by how far it looks at us; an edge is ink.
const FRAGMENT = `#version 300 es
precision mediump float;
in float facing;
uniform vec4 lit;
uniform vec4 dark;
out vec4 colour;
void main() { colour = mix(dark, lit, clamp(facing, 0.0, 1.0)); }`;
// An edge wider than a px of the screen, which is all a line can be here: a strip between its two ends.
const STRIP = `#version 300 es
layout(location=0) in vec3 from;
layout(location=1) in vec3 to;
uniform mat4 clip;
uniform vec2 size;
uniform float px;
void main() {
  vec4 a = clip * vec4(from, 1.0), b = clip * vec4(to, 1.0);
  // What lies behind an eye in perspective is cut away.
  const float NEAR = 0.001;
  if (a.w < NEAR) a = mix(a, b, (NEAR - a.w) / (b.w - a.w));
  if (b.w < NEAR) b = mix(b, a, (NEAR - b.w) / (a.w - b.w));
  vec2 along = normalize((b.xy / b.w - a.xy / a.w) * size + 1e-6);
  vec2 aside = vec2(-along.y, along.x) * (float(gl_VertexID & 1) * 2.0 - 1.0);
  bool end = gl_VertexID > 1;
  gl_Position = end ? b : a;
  gl_Position.xy += (aside + along * (end ? 0.5 : -0.5)) * px / size * gl_Position.w;
}`;
// A line that is drawn in the model may lie before or behind all of the solids: it stays at the end of their depth then,
// just before where there is nothing, or it would not be nearer than that.
const DRAWN = `#version 300 es
layout(location=0) in vec3 at;
layout(location=1) in vec4 colour;
uniform mat4 clip;
out vec4 ink;
out vec2 deep;
void main() { vec4 p = clip * vec4(at, 1.0); deep = p.zw; ink = colour; gl_Position = vec4(p.xy, 0.0, p.w); }`;
const DEEP = `#version 300 es
precision highp float;
in vec4 ink;
in vec2 deep;
out vec4 colour;
void main() { gl_FragDepth = clamp(deep.x / deep.y * 0.5 + 0.5, 0.0, 0.999999); colour = vec4(ink.rgb * ink.a, ink.a); }`;
const FLAT = `#version 300 es
precision mediump float;
uniform vec4 ink;
out vec4 colour;
void main() { colour = ink; }`;
// The shade the solids cast on the ground (PLAN M2): their feet, painted flat into a texture, laid softly behind them.
const WINDOW = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;
const SHADE = `#version 300 es
precision highp float;
uniform sampler2D feet;
uniform float px;
out vec4 colour;
const int TAPS = 40;
void main() {
  vec2 size = vec2(textureSize(feet, 0));
  vec2 from = gl_FragCoord.xy - vec2(5.0, -4.0) * px;
  float sum = 0.0, all = 0.0;
  for (int i = 0; i < TAPS; i++) {
    float r = sqrt((float(i) + 0.5) / float(TAPS)), turn = float(i) * 2.39996323;
    float share = exp(-2.5 * r * r);
    // A coarser copy of the feet, so that the samples run into each other.
    sum += share * textureLod(feet, (from + 22.0 * px * r * vec2(cos(turn), sin(turn))) / (2.0 * size), 2.0).r;
    all += share;
  }
  float a = 0.45 * sum / all;
  colour = vec4(vec3(0.11, 0.106, 0.098) * a, a);
}`;
const FEET = [[1, 1, 1, 1], [1, 1, 1, 1]];
/** A face that looks away has this share of its colour. */
const AWAY = [0.7308, 0.7175, 0.676];
const PICKED = [[0.663, 0.761, 0.941, 1], [0.361, 0.51, 0.78, 1]];
const INK = [[0.118, 0.125, 0.149, 1], [0.118, 0.125, 0.149, 1]];
/** So much of a colour, as the canvas takes it. */
const thin = ([r, g, b], cover) => [r * cover, g * cover, b * cover, cover];

/**
 * A 3D view of the window (windows.js makes them): `n` is its number in the module, `el` takes its pointer, `box` is
 * `[x, y, width, height]` in px, and it looks from `place`, a number of `view::From::ALL`, or from the kept view of the name
 * `kept`; `dress` is what the solids look like there (`ludwig_book::dress`), paper where it says none. This file adds `key`, the colours of
 * elements, `looks`, what to paint with, and `stood` and `sized`, what the module `by` was last told.
 */
export class Solids {
  /**
   * `parts()` gives the book's parts as the module takes them, `figures(all)` the lines that make no solid, or all that is drawn on its views; `say(text)` tells the person something; `came()` is called
   * when the module has come and a section waits to be cut; `named()` when the kept views or a view's name have changed;
   * `pick(picked, { more, touch })` when a part is picked, `{ part, place }`, or null where nothing lies, with `more` beside the others, and by a finger or not;
   * `framed()` when the window that Zoom waits for is drawn; `send(command)` and `space()` as `Sight` takes them.
   */
  constructor(doc, { parts, figures, say, came, named, pick, framed, send, space }) {
    this.canvas = doc.getElementById('solid');
    this.words = doc.getElementById('solid-facts');
    this.facts = new Facts(this.words, () => this.faults());
    this.body = doc.body;
    Object.assign(this, { parts, figures, say, came, named, pick, framed });
    this.views = []; // those in sight
    this.eye = null; // the one last touched
    this.alone = false; // no 2D view is in sight
    this.touched = false; // the last press on a view was on one of 3D's
    doc.addEventListener('pointerdown', ({ target }) => {
      if (target.closest?.('.eye')) this.touched = true;
      else if (target.closest?.('canvas')) this.touched = false;
    }, true);
    this.aims = false; // a tap is a place for the tool in hand, and picks no solid
    this.sight = new Sight(this, { send, space });
    this.waits = false; // Zoom waits for a window to be drawn, or a letter
    this.framing = false; // a tap beside the solids begins a window that picks
    this.frame = null; // the window of either, being drawn
    this.lit = []; // the solids that are picked, as the session has them: `{ part, place }`, all its places where that is null
    this.looked = []; // those that a step would choose which the pointer is on (sift.js)
    this.names = []; // the kept views, as the module read them from the book
    this.labels = []; // what elements can be coloured by, each with its `id` and `name`
    const fit = () => this.move(MOVE.FIT);
    /** What the zoom keys do in a view of 3D, by the command's id. */
    this.keys = {
      zoom_in: () => this.closer(CLOSER),
      zoom_out: () => this.closer(1 / CLOSER),
      zoom_fit: fit,
      zoom_all: fit,
      zoom_selection: () => {
        const at = this.rows.findIndex((r) => r.id === (this.picked ?? this.lit.at(-1))?.part);
        at < 0 ? fit() : this.move(MOVE.PART, at);
      },
      zoom_home: () => (this.names.includes(HOME) ? this.go(this.eye, HOME) : fit()),
      zoom_previous: () => this.move(MOVE.BACK),
      orbit: (right = CORNER, up = 0) => this.move(MOVE.TURN, right, up),
    };
    this.x = null; // the module's exports, once it was needed
    this.loading = null;
    this.broke = false; // it stopped on the book as it is now
    this.opening = null; // the first opening of 3D, until its painter stands
    this.stale = true; // the book changed since the module read it
    this.anew = false; // a person opened the book, and 3D has not shown it yet
    this.rows = [];
    this.meshes = new Map(); // part id -> its buffers
    [this.portraits, this.sitters] = [new Map(), []]; // the small pictures of the views' menu, and those still to be painted
    this.picked = null;
    this.told = '[]'; // the colours of elements that are told
    this.canvas.addEventListener('webglcontextlost', (e) => e.preventDefault());
    this.canvas.addEventListener('webglcontextrestored', () => {
      this.meshes.clear();
      this.paint();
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
        this.paint(); // where the browser cannot, 3D stays closed and says why
        this.size();
        this.again();
      })
      .catch((e) => {
        this.gl = null;
        this.facts.say('3D did not open.');
        this.say(`3D did not open: ${e.message}`);
      })
      .finally(() => (this.opening = null)); // the next opening tries again
  }

  /** Loads the module, once; after a failure the next call tries again. */
  load() {
    this.loading ??= instantiate(SOLID_WASM)
      .then((x) => (this.x = this.guarded(x)))
      .catch((e) => {
        this.loading = null;
        throw e;
      });
    return this.loading;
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
    this.unpick();
    this.x = this.loading = null;
    this.rows = [];
    for (const id of [...this.meshes.keys()]) this.free(id);
    this.stale = true;
    this.facts.say(again ? '3D stopped on this drawing. It tries again after the next change.' : 'Opening 3D again…');
    this.say(again ? '3D stopped again; it tries again after the next change' : '3D stopped and opens again; the drawing is as it was');
    if (!again) this.fresh();
  }

  /** Has a module again: the sections are asked for anew, and the views in sight are drawn. */
  fresh() {
    this.load().then(
      () => (this.came(), this.again()),
      (e) => this.say(`3D did not open: ${e.message}`),
    );
  }

  /** The sections of the book in `question` (`Pad.parts`), cut; null while the module is on its way (`came`). It is sent
   *  for when a view is to be cut; whether each part has a solid is only answered when the module is here. */
  cut = (question) => {
    if (this.x) {
      try {
        return served(this.x, 'solid_cut', question);
      } catch (e) {
        console.error(e);
        return null;
      }
    }
    if (this.broke) return null; // `fresh` asks again
    const [book, points] = new TextDecoder().decode(question).split('\n'); // the places a call asks for stand on a second line
    if (!points && !JSON.parse(book).sheets.some(({ head }) => head.shows && !head.meta.deleted)) return null;
    this.load().then(this.came, (e) => this.say(`The sections are not cut: ${e.message}`));
    return null;
  };

  /** The book's solids as a STEP file's `text`, and why each part `left` out of it is; throws with the reason for none. */
  async step() {
    await this.load();
    const [when, book] = [new Date().toISOString().slice(0, 19), this.parts()];
    const question = new Uint8Array(when.length + book.length);
    question.set(new TextEncoder().encode(when));
    question.set(book, when.length);
    return JSON.parse(new TextDecoder().decode(served(this.x, 'solid_step', question)));
  }

  /** The book changed. */
  changed() {
    this.stale = true;
    if (this.broke && !this.x && !this.loading) this.fresh();
    this.broke = false;
    this.again();
  }

  /** Draws at the next frame, following the book first where it changed. */
  again() {
    if (this.due || !this.on || !this.gl || !this.x) return;
    this.due = requestAnimationFrame(() => {
      this.due = 0;
      if (!this.on || !this.x) return;
      if (this.stale) this.follow();
      this.draw();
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

  follow() {
    this.stale = false;
    this.portraits.clear();
    this.drawn.ends = this.loose.ends = null;
    const book = this.parts();
    const at = this.x.io_reserve(book.length);
    new Uint8Array(this.x.memory.buffer, at, book.length).set(book);
    const len = this.x.solid_follow(book.length);
    if (len & REFUSED) return this.say(`The solids did not follow: ${new TextDecoder().decode(this.bytes(len & 0x7fffffff))}`);
    const { parts, views, labels } = this.json(len);
    this.labels = labels;
    // A part that has just lost its solid, or never got one: its list says so too, but only when it is open.
    const known = (r) => this.rows.some((was) => was.id === r.id && was.refused);
    const lost = !this.anew && parts.find((r) => r.refused && !known(r));
    if (lost) this.say(`No solid: ${lost.why}`);
    this.rows = parts;
    const names = views.join('\n') !== this.names.join('\n');
    this.names = views;
    this.rows.forEach((row, i) => {
      const old = this.meshes.get(row.id);
      if (old && !row.anew) return;
      this.free(row.id);
      if (row.places?.length) this.meshes.set(row.id, this.upload(this.bytes(this.x.solid_mesh(i)).slice().buffer));
    });
    for (const id of [...this.meshes.keys()]) if (!this.rows.some((r) => r.id === id)) this.free(id);
    // Its triangles are the same while its solid is.
    if (!this.rows.some((r) => r.id === (this.picked ?? this.lit.at(-1))?.part && !r.anew)) this.unpick();
    const home = this.anew && views.find((n) => n.toLowerCase() === 'home');
    this.anew = false;
    if (home) this.go(this.eye, home);
    for (const v of this.views) this.stand(v);
    this.tell(true);
    if (names) this.named();
  }

  /** Moves a view and reads what to paint it with. */
  view(v, kind, a = 0, b = 0, c = 0) {
    this.x.solid_look(v.n);
    const len = this.x.solid_view(kind, a, b, c);
    v.looks = new Float32Array(this.bytes(len).slice().buffer);
  }

  /** Has the module look from where the view says it does, at its size; a view already there keeps how it was moved. */
  stand(v) {
    if (!this.x) return;
    if (v.by !== this.x) v.sized = v.stood = null; // a fresh module was told nothing yet
    v.by = this.x;
    if (v.kept !== undefined && !this.names.includes(v.kept)) this.call(v, PERSPECTIVE);
    const [, , w, h] = v.box;
    if (v.sized !== `${w},${h}`) this.view(v, MOVE.RESIZE, w, h);
    v.sized = `${w},${h}`;
    // Until there is a solid there is nothing to bring into sight: it is looked at again then.
    const at = this.rows.some((r) => r.places?.length) && (v.kept ?? v.place);
    const eye = at !== v.stood && v.kept !== undefined;
    if (eye) this.view(v, MOVE.KEPT, this.names.indexOf(v.kept));
    this.wear(v, !eye);
    if (at === v.stood) return this.view(v, MOVE.PAN);
    v.stood = at;
    this.view(v, v.kept === undefined ? MOVE.STAND : MOVE.PAN, v.kept === undefined ? v.place : 0);
  }

  /** Tells the module what the solids look like in a view; or, not to `tell` it, asks, as a kept view has its own look. */
  wear(v, tell = true) {
    const ask = (dress) => served(this.x, 'solid_dress', new TextEncoder().encode(dress ? JSON.stringify(dress) : ''));
    this.x.solid_look(v.n);
    let said;
    try {
      said = ask(tell && (v.dress ?? { style: 'paper' }));
    } catch (e) {
      if (!this.x) throw e;
      said = ask({ style: 'paper' }); // a set-up kept by another version
    }
    ({ dress: v.dress, key: v.key } = JSON.parse(new TextDecoder().decode(said)));
    if (v === this.eye && JSON.stringify(v.key) !== this.told) this.tell();
  }

  /** The solids look so in one view, for now. */
  wears(v, dress) {
    v.dress = dress;
    if (!this.x || !this.gl) return;
    this.wear(v);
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

  /** Looks from somewhere else in this view: a place's number, or the name of a kept view. */
  go(v, at) {
    if (v.by === this.x && this.x) this.view(v, MOVE.KEEP);
    delete v.kept;
    delete v.place;
    delete v.turned;
    v[typeof at === 'string' ? 'kept' : 'place'] = at;
    v.stood = null;
    this.eye = v;
    if (this.gl && this.views.includes(v)) this.stand(v);
    this.again();
  }

  /** Calls a view by the place at `n` without moving it. */
  call(v, n) {
    if (v.place === n) return;
    delete v.kept;
    v.stood = v.place = n;
    this.named();
  }

  /** Where the view last touched stands, for the book to keep. */
  stands() {
    this.x?.solid_look(this.eye.n);
    return this.json(this.x?.solid_stand() ?? 0);
  }

  /** Moves the view last touched. */
  move(...by) {
    const v = this.eye;
    if (!this.x || !v) return;
    // One that stood a moment, or that a command leaves, is a view to come back to (`pad/been.rs`).
    const now = performance.now();
    const whole = [MOVE.FIT, MOVE.PART, MOVE.TURN].includes(by[0]);
    if (by[0] !== MOVE.BACK && (whole || now - (this.moved ?? 0) > 500)) this.view(v, MOVE.KEEP);
    this.moved = now;
    this.view(v, ...by);
    // Turned, a front is a front no more; and a kept view that was moved is not the kept one.
    const turned = (by[0] === MOVE.ORBIT || by[0] === MOVE.TURN) && v.place !== AXONOMETRIC && v.place !== PERSPECTIVE;
    if (v.kept !== undefined || turned) this.call(v, this.stands().perspective ? PERSPECTIVE : AXONOMETRIC);
    const by_hand = by[0] === MOVE.ORBIT || by[0] === MOVE.TURN;
    if (by_hand && !v.turned) (v.turned = true), this.named();
    this.again();
  }

  /** What a drag of the zoom key asks of a drawing, for a view of 3D. */
  steer({ do: what, k, dx, dy }) {
    what === 'zoom' ? this.closer(k) : this.move(MOVE.PAN, dx, dy);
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

  /** A quick click of the right button, or a tap of two fingers, at `at` of the view on `el`: the session has the keys that fit. */
  aside(el, at) {
    if (!this.x) return;
    this.x.solid_look(this.eye.n);
    const on = this.json(this.x.solid_pick(...at));
    const [r, zero] = [el.getBoundingClientRect(), document.getElementById('pad').getBoundingClientRect()];
    this.sight.send({ do: 'aside', at: [r.left + at[0] - zero.left, r.top + at[1] - zero.top], on: on && { part: on.part, place: on.place } });
  }

  /** The window that picks is drawn: the session takes what lies in it, `by` as `pick` has it. */
  within({ at, end }, by) {
    this.x.solid_look(this.eye.n);
    this.sight.send({ do: 'parts', parts: this.json(this.x.solid_within(...at, ...end)), ...by });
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
    const { clientWidth: w, clientHeight: h } = this.canvas;
    if (!w || !h) return;
    const dpr = devicePixelRatio || 1;
    const [width, height] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (this.canvas.width !== width || this.canvas.height !== height) {
      [this.canvas.width, this.canvas.height] = [width, height];
      this.texture();
    }
    if (!this.stale) for (const v of this.views) this.stand(v);
  }

  // ---- painting

  /** The programs, made once and again when the browser has taken the graphics context away. */
  paint() {
    const gl = (this.gl = this.canvas.getContext('webgl2', { antialias: true, alpha: true }));
    if (!gl) throw new Error('this browser has no WebGL2');
    const made = (vertex, fragment, names) => {
      const program = gl.createProgram();
      for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
        const shader = gl.createShader(type);
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        gl.attachShader(program, shader);
      }
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(gl.getProgramInfoLog(program));
      return { program, ...Object.fromEntries(names.map((n) => [n, gl.getUniformLocation(program, n)])) };
    };
    this.at = made(VERTEX, FRAGMENT, ['clip', 'eye', 'lit', 'dark']);
    this.strip = made(STRIP, FLAT, ['clip', 'size', 'px', 'ink']);
    this.pens = made(DRAWN, DEEP, ['clip']);
    this.shade = made(WINDOW, SHADE, ['feet', 'px']);
    this.feet = { texture: gl.createTexture(), frame: gl.createFramebuffer() };
    this.texture();
    this.cross = { lines: gl.createVertexArray(), ends: gl.createBuffer() };
    gl.bindVertexArray(this.cross.lines);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.cross.ends);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    const pen = () => {
      const pen = { lines: gl.createVertexArray(), held: gl.createBuffer(), ends: null };
      gl.bindVertexArray(pen.lines);
      gl.bindBuffer(gl.ARRAY_BUFFER, pen.held);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 16, 0);
      gl.enableVertexAttribArray(1);
      gl.vertexAttribPointer(1, 4, gl.UNSIGNED_BYTE, true, 16, 12);
      return pen;
    };
    [this.drawn, this.loose, this.draft] = [pen(), pen(), pen()];
    gl.bindVertexArray(null);
    // Faces lie a hair behind their edges, so an edge is never half hidden by its own face.
    gl.polygonOffset(1, 1);
  }

  /** What the feet are painted into: half the window's px, as they are only seen soft. */
  texture() {
    const { gl, canvas: { width, height }, feet: { texture, frame } } = this;
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, Math.max(1, width >> 1), Math.max(1, height >> 1), 0, gl.RED, gl.UNSIGNED_BYTE, null);
    for (const [name, value] of [['MIN_FILTER', 'LINEAR_MIPMAP_LINEAR'], ['MAG_FILTER', 'LINEAR'], ['WRAP_S', 'CLAMP_TO_EDGE'], ['WRAP_T', 'CLAMP_TO_EDGE']]) {
      gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl[value]);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  /** A mesh in the graphics buffers (`Host::mesh`). */
  upload(data) {
    const gl = this.gl;
    const [corners, indices, ends] = new Uint32Array(data, 0, 3);
    const [index, line] = [12 + corners * 24, 12 + corners * 24 + indices * 4];
    const held = [];
    const array = (bytes, target) => {
      const buffer = gl.createBuffer();
      held.push(buffer);
      gl.bindBuffer(target, buffer);
      gl.bufferData(target, bytes, gl.STATIC_DRAW);
    };
    const faces = gl.createVertexArray();
    gl.bindVertexArray(faces);
    array(new Uint8Array(data, 12, corners * 24), gl.ARRAY_BUFFER);
    for (const k of [0, 1]) {
      gl.enableVertexAttribArray(k);
      gl.vertexAttribPointer(k, 3, gl.FLOAT, false, 24, 12 * k);
    }
    array(new Uint8Array(data, index, indices * 4), gl.ELEMENT_ARRAY_BUFFER);
    const edges = gl.createVertexArray();
    gl.bindVertexArray(edges);
    array(new Uint8Array(data, line, ends * 12), gl.ARRAY_BUFFER);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    // The same ends, both of an edge at once.
    const strips = gl.createVertexArray();
    gl.bindVertexArray(strips);
    for (const k of [0, 1]) {
      gl.enableVertexAttribArray(k);
      gl.vertexAttribPointer(k, 3, gl.FLOAT, false, 24, 12 * k);
      gl.vertexAttribDivisor(k, 1);
    }
    gl.bindVertexArray(null);
    return { faces, edges, strips, indices, ends, held };
  }

  free(id) {
    const mesh = this.meshes.get(id);
    if (!mesh) return;
    for (const buffer of mesh.held) this.gl.deleteBuffer(buffer);
    for (const array of [mesh.faces, mesh.edges, mesh.strips]) this.gl.deleteVertexArray(array);
    this.meshes.delete(id);
  }

  /** Each place of each part that has a solid: its mesh and what to paint it with in one view. */
  *placed({ looks }) {
    let look = 0;
    for (const row of this.rows) {
      const mesh = this.meshes.get(row.id);
      for (const place of row.places ?? []) {
        const one = looks.subarray(look, look + LOOK);
        if (mesh && one[TONE + 3] >= 0) yield { row, place, mesh, look: one }; // less than none is on a hidden layer
        look += LOOK;
      }
    }
  }

  draw() {
    const { gl } = this;
    if (gl.isContextLost()) return;
    gl.disable(gl.SCISSOR_TEST);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    for (const v of this.views) if (v.looks) this.part(v);
    gl.bindVertexArray(null);
  }

  /** Paints the solids small into `canvas`, seen from a place in a dress, at the next frame: first where they were not yet so. */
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
    const { gl, eye } = this;
    const dpr = this.canvas.width / this.canvas.clientWidth;
    const [w, h] = PORTRAIT;
    const v = { n: SPARE, box: [0, 0, w / dpr, h / dpr] };
    for (const [canvas, known, place, dress] of sitters) {
      v.dress = dress;
      this.x.solid_look(v.n);
      this.wear(v);
      this.view(v, MOVE.RESIZE, ...v.box.slice(2));
      this.view(v, MOVE.STAND, place);
      gl.disable(gl.SCISSOR_TEST);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      this.part(v);
      const done = Object.assign(document.createElement('canvas'), { width: w, height: h });
      done.getContext('2d').drawImage(this.canvas, 0, 0, w, h, 0, 0, w, h);
      this.portraits.set(known, done);
      canvas.getContext('2d').drawImage(done, 0, 0);
    }
    if (eye) this.x.solid_look(eye.n);
    this.draw();
  }

  /** Paints one view into its part of the canvas. */
  part({ box: [x, y, w, h], looks, dress }) {
    const { gl, at } = this;
    const dpr = this.canvas.width / this.canvas.clientWidth;
    const { width, height } = this.canvas;
    const [left, right] = [x, x + w].map((n) => Math.round(n * dpr));
    const [top, bottom] = [y, y + h].map((n) => Math.round(n * dpr));
    const lies = [left, height - bottom, right - left, bottom - top]; // from the bottom, as the graphics count
    const ink = ([lit, dark]) => (gl.uniform4fv(at.lit, lit), gl.uniform4fv(at.dark, dark));
    const placed = [...this.placed({ looks })];
    gl.disable(gl.DEPTH_TEST);
    const [line, behind, ground] = looks.subarray(-REST);
    if (ground) {
      gl.disable(gl.SCISSOR_TEST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.feet.frame);
      gl.viewport(...lies.map((n) => n / 2));
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.useProgram(at.program);
      ink(FEET);
      for (const { mesh, look } of placed) {
        if (!look[TONE + 4]) continue; // light goes through
        // Flat on the ground, and as deep as nothing: only where it falls counts.
        const foot = look.slice(FOOT, TONE);
        for (const k of [2, 6, 10, 14]) foot[k] = 0;
        gl.uniformMatrix4fv(at.clip, false, foot);
        gl.bindVertexArray(mesh.faces);
        gl.drawElements(gl.TRIANGLES, mesh.indices, gl.UNSIGNED_INT, 0);
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.bindTexture(gl.TEXTURE_2D, this.feet.texture);
      gl.generateMipmap(gl.TEXTURE_2D);
    }
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(...lies);
    if (ground) {
      gl.viewport(0, 0, width, height); // the feet lie in their texture where the part lies in the window
      gl.useProgram(this.shade.program);
      gl.uniform1f(this.shade.px, devicePixelRatio || 1);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    gl.viewport(...lies);
    gl.enable(gl.DEPTH_TEST);
    gl.useProgram(at.program);
    const cover = (p) => p.look[TONE + 3];
    const faces = ({ row, place, mesh, look }) => {
      gl.uniformMatrix4fv(at.clip, false, look.subarray(0, EYE));
      gl.uniform3fv(at.eye, look.subarray(EYE, FOOT));
      gl.bindVertexArray(mesh.faces);
      const triangles = (from, to) => gl.drawElements(gl.TRIANGLES, to - from, gl.UNSIGNED_INT, from * 4);
      const lit = [...this.lit, ...this.looked].some((s) => s.part === row.id && (s.place ?? place) === place);
      const { from, to } = this.picked?.part === row.id && this.picked.place === place ? this.picked : { from: 0, to: lit ? mesh.indices : 0 };
      const [r, g, b, much] = look.subarray(TONE);
      ink([thin([r, g, b], much), thin([r * AWAY[0], g * AWAY[1], b * AWAY[2]], much)]);
      if (from) triangles(0, from);
      if (to < mesh.indices) triangles(to, mesh.indices);
      if (to > from) (ink(PICKED.map((c) => thin(c, Math.max(much, 0.6)))), triangles(from, to));
    };
    // The solid ones, then what is seen through over them, which hides nothing yet; then how deep what hides edges lies.
    const clear = placed.filter((p) => cover(p) < 1);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    placed.filter((p) => cover(p) === 1).forEach(faces);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.depthMask(false);
    clear.forEach(faces);
    gl.depthMask(true);
    gl.colorMask(false, false, false, false);
    clear.filter((p) => p.look[TONE + 4]).forEach(faces);
    gl.colorMask(true, true, true, true);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    if (behind) {
      gl.depthFunc(gl.GREATER);
      gl.depthMask(false);
      this.edges(placed, 0, thin(INK[0], behind), lies);
      gl.depthMask(true);
      gl.depthFunc(gl.LESS);
    }
    const clip = looks.subarray(-MODEL - REST, -REST);
    const all = Boolean(dress?.figures);
    this.lines(all ? this.drawn : this.loose, () => this.figures(all), clip);
    gl.disable(gl.BLEND);
    this.edges(placed, line * dpr, INK[0], lies);
    // What the tool shows is seen through the solids.
    gl.disable(gl.DEPTH_TEST);
    this.lines(this.draft, () => this.sight.lines, clip);
    gl.enable(gl.DEPTH_TEST);
    gl.useProgram(at.program);
    if (looks.length >= CROSS + MODEL + REST) {
      ink(INK);
      gl.uniformMatrix4fv(at.clip, false, WHOLE);
      gl.bindVertexArray(this.cross.lines);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.cross.ends);
      gl.bufferData(gl.ARRAY_BUFFER, looks.subarray(-CROSS - MODEL - REST, -MODEL - REST), gl.DYNAMIC_DRAW);
      gl.drawArrays(gl.LINES, 0, 4);
    }
  }

  /** Whether a click there, px of the view on `el`, picks a solid. */
  takes(el, at) {
    const v = !this.aims && !this.waits && this.views.find((v) => v.el === el);
    if (!v || !this.x) return false;
    this.x.solid_look(v.n);
    return Boolean(this.json(this.x.solid_pick(...at)));
  }

  /** A tap is a place for the tool in hand, or no longer. */
  aim(on) {
    this.aims = on;
  }

  /** The tool in hand shows other lines in the model. */
  drafted() {
    if (this.draft) this.draft.ends = null;
    this.again();
  }

  /** Lines in the model (`figures::bytes`): what is drawn on the views of the building, or what the tool shows. `read` gives them
   * where they changed. */
  lines(drawn, read, clip) {
    const { gl } = this;
    gl.bindVertexArray(drawn.lines);
    if (drawn.ends === null) {
      const ends = read() ?? new Uint8Array();
      gl.bindBuffer(gl.ARRAY_BUFFER, drawn.held);
      gl.bufferData(gl.ARRAY_BUFFER, ends, gl.STATIC_DRAW);
      drawn.ends = ends.length / 16;
    }
    gl.useProgram(this.pens.program);
    gl.uniformMatrix4fv(this.pens.clip, false, clip);
    gl.drawArrays(gl.LINES, 0, drawn.ends);
  }

  /** The edges of each place in one colour, `px` of the screen wide; 0 is as thin as there is. */
  edges(placed, px, ink, [, , width, height]) {
    const { gl, at, strip } = this;
    const { program, clip } = px ? strip : at;
    gl.useProgram(program);
    if (px) {
      gl.uniform2f(strip.size, width, height);
      gl.uniform1f(strip.px, px);
      gl.uniform4fv(strip.ink, ink);
    } else for (const side of [at.lit, at.dark]) gl.uniform4fv(side, ink);
    for (const { mesh, look } of placed) {
      gl.uniformMatrix4fv(clip, false, look.subarray(0, EYE));
      gl.bindVertexArray(px ? mesh.strips : mesh.edges);
      if (px) gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, mesh.ends / 2);
      else gl.drawArrays(gl.LINES, 0, mesh.ends);
    }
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
    const p = this.picked;
    const lit = new Set(p ? [p.part] : this.lit.map((s) => s.part));
    const bad = this.rows.filter(faulty);
    const key = (this.eye?.key ?? []).map(({ name, colour }) => `<span class="tone"><i style="background:${esc(colour)}"></i>${esc(name)}</span>`).join('');
    if (!lit.size && !key) return this.facts.parts(this.rows.length, bad.length, fresh);
    const told = lit.size > FEW ? bad.filter((r) => lit.has(r.id)).slice(0, FEW) : this.rows.filter((r) => lit.has(r.id));
    const several = this.lit.length > 1 ? `<p>${this.lit.length} picked</p>` : '';
    const side = p && { start: 'the figure’s side', end: 'the far side', top: 'the top', bottom: 'the bottom', front: 'the front', back: 'the back', side: `edge ${p.span + 1} of its path`, inside: 'the inside of its shell', rim: 'its rim' }[p.face];
    const picked = p ? `<p>${esc(this.rows.find((r) => r.id === p.part)?.name ?? p.name)}, place ${p.place + 1}: ${side ?? 'a face with no single name'}${p.of ? ` of ${esc(p.of)}` : ''}</p>` : '';
    this.facts.say(`${key && `<p>${key}</p>`}${several}<ul>${told.map((r) => this.row(r)).join('')}</ul>${picked}${this.on && p ? this.beside(p) : ''}`);
  }

  /** The parts that did not pass are picked and shown. */
  faults() {
    this.sight.send({ do: 'parts', parts: this.rows.filter(faulty).map((r) => ({ part: r.id })), more: false });
    this.keys.zoom_selection();
  }

  /** Nothing is picked any more, and whoever works beside the person is told so. */
  unpick() {
    if (!this.picked && !this.lit.length) return;
    this.picked = null;
    this.pick(null);
  }

  /** The session says which solids are picked, for a command that is done lets them go, and whether a window picks now. */
  lets(lit, framing, looked = []) {
    this.framing = framing;
    if (!framing && !this.waits) this.drop();
    const same = JSON.stringify(looked) === JSON.stringify(this.looked);
    this.looked = looked;
    if (JSON.stringify(lit) === JSON.stringify(this.lit)) return void (same || this.again());
    this.lit = lit;
    const { part, place } = this.picked ?? {};
    if (!lit.some((s) => s.part === part && (s.place ?? place) === place)) this.picked = null;
    this.tell();
    this.again();
  }

  /** What the picked part clashes with, and what stands nearest to it. */
  beside({ part, place }) {
    const i = this.rows.findIndex((r) => r.id === part);
    const said = (b) => {
      const name = `${esc(b.name)}${this.rows.find((r) => r.id === b.part)?.places?.length > 1 ? `, place ${b.place + 1}` : ''}`;
      if (b.clash !== undefined) return `<p class="bad">Clashes with ${name}: ${Number((b.clash / 1e9).toPrecision(3))} m³ in both</p>`;
      if (b.unjudged !== undefined) return `<p class="bad">Meets ${name}; how much is in both is not known: ${esc(b.unjudged)}</p>`;
      return `<p>${b.apart > 1e-6 ? `Nearest: ${name}, ${mm(b.apart)} mm away` : `Touches ${name}`}</p>`;
    };
    return i < 0 ? '' : (this.json(this.x.solid_beside(i, place)) ?? []).map(said).join('');
  }
}
