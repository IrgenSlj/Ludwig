// The solids beside the sheet (PLAN L5): the parts of the open book, painted from what the 3D module gives
// (crates/solid-web). The module has every rule: it builds the solids on Ludwig's own kernel, holds the view and says
// which face lies under the pointer. This file fetches it when 3D is first opened, fills the graphics buffers and
// passes the pointer on.

import { instantiate } from './wasm.js';
import { esc } from './dom.js';

const SOLID_WASM = new URL('./solid.wasm', import.meta.url);
/** The moves of the view, by the number the module takes (`Move::of`). */
const MOVE = { ORBIT: 0, PAN: 1, ZOOM: 2, RESIZE: 3, FIT: 4 };
const REFUSED = 0x80000000;
/** Floats for each place of a part: the matrix to clip space, then the way to the eye. */
const LOOK = 19;
/** Px a press may wander and still be a tap. */
const TAP = 4;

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
const PAPER = [[0.988, 0.984, 0.969, 1], [0.722, 0.706, 0.655, 1]];
const PICKED = [[0.663, 0.761, 0.941, 1], [0.361, 0.51, 0.78, 1]];
const INK = [[0.118, 0.125, 0.149, 1], [0.118, 0.125, 0.149, 1]];

export class Solids {
  /** `parts()` gives the book's parts as the module takes them; `say(text)` tells the person something. */
  constructor(doc, parts, say) {
    this.canvas = doc.getElementById('solid');
    this.facts = doc.getElementById('solid-facts');
    this.body = doc.body;
    this.parts = parts;
    this.say = say;
    this.on = false;
    this.x = null; // the module's exports, once 3D was opened
    this.loading = null;
    this.stale = true; // the book changed since the module read it
    this.rows = [];
    this.meshes = new Map(); // part id -> its buffers
    this.looks = new Float32Array();
    this.picked = null;
    this.fitted = false;
    this.pointers = new Map();
    this.listen();
  }

  /** Opens or closes the view; the module comes the first time. */
  show(on) {
    if (on === this.on) return;
    this.on = on;
    this.body.classList.toggle('solid', on);
    this.canvas.hidden = this.facts.hidden = !on;
    if (!on) return;
    if (this.x) return this.again();
    this.facts.textContent = 'Opening 3D…';
    this.loading ??= instantiate(SOLID_WASM)
      .then((x) => {
        this.paint(); // where the browser cannot, 3D stays closed and says why
        this.x = x;
        this.size();
        this.again();
      })
      .catch((e) => {
        this.loading = null; // the next opening tries again
        this.facts.textContent = '3D did not open.';
        this.say(`3D did not open: ${e.message}`);
      });
  }

  /** The book changed. */
  changed() {
    this.stale = true;
    this.again();
  }

  /** Draws at the next frame, following the book first where it changed. */
  again() {
    if (this.due || !this.on || !this.x) return;
    this.due = requestAnimationFrame(() => {
      this.due = 0;
      if (!this.on) return;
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

  follow() {
    this.stale = false;
    const book = this.parts();
    const at = this.x.io_reserve(book.length);
    new Uint8Array(this.x.memory.buffer, at, book.length).set(book);
    const len = this.x.solid_follow(book.length);
    if (len & REFUSED) return this.say(`The solids did not follow: ${new TextDecoder().decode(this.bytes(len & 0x7fffffff))}`);
    this.rows = this.json(len).parts;
    this.rows.forEach((row, i) => {
      const old = this.meshes.get(row.id);
      if (old && !row.anew) return;
      this.free(row.id);
      if (row.places) this.meshes.set(row.id, this.upload(this.bytes(this.x.solid_mesh(i)).slice().buffer));
    });
    for (const id of [...this.meshes.keys()]) if (!this.rows.some((r) => r.id === id)) this.free(id);
    this.picked = null;
    // The first solid is brought into view; after that the view is the person's.
    const solid = this.rows.some((r) => r.places);
    this.view(solid && !this.fitted ? MOVE.FIT : MOVE.PAN);
    this.fitted = solid && (this.fitted || this.canvas.clientWidth > 0);
    this.tell();
  }

  /** Moves the view and reads what to paint with. */
  view(kind, a = 0, b = 0, c = 0) {
    const len = this.x.solid_view(kind, a, b, c);
    this.looks = new Float32Array(this.bytes(len).slice().buffer);
  }

  move(...by) {
    if (!this.x) return;
    this.view(...by);
    this.again();
  }

  size() {
    const { clientWidth: w, clientHeight: h } = this.canvas;
    if (!w || !h) return;
    const dpr = devicePixelRatio || 1;
    [this.canvas.width, this.canvas.height] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (this.x) this.move(MOVE.RESIZE, w, h);
  }

  // ---- painting

  /** The programs, made once and again when the browser has taken the graphics context away. */
  paint() {
    const gl = (this.gl = this.canvas.getContext('webgl2', { antialias: true, alpha: true }));
    if (!gl) throw new Error('this browser has no WebGL2');
    const program = gl.createProgram();
    for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(gl.getProgramInfoLog(program));
    gl.useProgram(program);
    this.at = Object.fromEntries(['clip', 'eye', 'lit', 'dark'].map((n) => [n, gl.getUniformLocation(program, n)]));
    gl.enable(gl.DEPTH_TEST);
    // Faces lie a hair behind their edges, so an edge is never half hidden by its own face.
    gl.polygonOffset(1, 1);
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
    gl.bindVertexArray(null);
    return { faces, edges, indices, ends, held };
  }

  free(id) {
    const mesh = this.meshes.get(id);
    if (!mesh) return;
    for (const buffer of mesh.held) this.gl.deleteBuffer(buffer);
    this.gl.deleteVertexArray(mesh.faces);
    this.gl.deleteVertexArray(mesh.edges);
    this.meshes.delete(id);
  }

  draw() {
    const { gl, at } = this;
    if (gl.isContextLost()) return;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const ink = ([lit, dark]) => (gl.uniform4fv(at.lit, lit), gl.uniform4fv(at.dark, dark));
    let look = 0;
    for (const row of this.rows) {
      const mesh = this.meshes.get(row.id);
      for (let place = 0; place < (row.places ?? 0); place++, look += LOOK) {
        if (!mesh || look + LOOK > this.looks.length) continue;
        gl.uniformMatrix4fv(at.clip, false, this.looks.subarray(look, look + 16));
        gl.uniform3fv(at.eye, this.looks.subarray(look + 16, look + LOOK));
        gl.bindVertexArray(mesh.faces);
        gl.enable(gl.POLYGON_OFFSET_FILL);
        const triangles = (from, to) => gl.drawElements(gl.TRIANGLES, to - from, gl.UNSIGNED_INT, from * 4);
        const { from, to } = this.picked?.part === row.id && this.picked.place === place ? this.picked : { from: 0, to: 0 };
        ink(PAPER);
        if (from) triangles(0, from);
        if (to < mesh.indices) triangles(to, mesh.indices);
        if (to > from) (ink(PICKED), triangles(from, to));
        gl.disable(gl.POLYGON_OFFSET_FILL);
        ink(INK);
        gl.bindVertexArray(mesh.edges);
        gl.drawArrays(gl.LINES, 0, mesh.ends);
      }
    }
    gl.bindVertexArray(null);
  }

  // ---- what is said

  /** Each part with its size and volume, how they were measured, and apart from that whether the solid was checked. */
  tell() {
    if (!this.rows.length) {
      this.facts.textContent = 'No solids yet. Open a figure, type a depth and pick a closed path.';
      return;
    }
    const mm = (n) => String(Number(n.toFixed(3)));
    const row = (r) => {
      if (!r.places && r.refused) return `<li><b>${esc(r.name)}</b><span class="bad">Not built: ${esc(r.why)}</span></li>`;
      const how = { brep: 'measured on the exact surfaces', tessellation: 'measured on triangles, about right' }[r.measured] ?? 'measured in an unknown way';
      const times = r.places === 1 ? 'one place' : `${r.places} places`;
      return `<li><b>${esc(r.name)}</b> in ${times}<span>${r.size.map(mm).join(' × ')} mm · ${Number((r.volume / 1e9).toPrecision(6))} m³${r.places > 1 ? ' each' : ''}, ${how}</span>
        <span${r.checked ? '' : ' class="bad"'}>${r.checked ? 'The solid passed its checks' : 'The solid is not checked'}</span></li>`;
    };
    const p = this.picked;
    const side = p && { start: 'the figure’s side', end: 'the far side', side: `edge ${p.span + 1} of its path` }[p.face];
    const picked = p ? `<p>${esc(p.name)}, place ${p.place + 1}: ${side ?? 'a face with no single name'}</p>` : '';
    this.facts.innerHTML = `<ul>${this.rows.map(row).join('')}</ul>${picked}`;
  }

  // ---- the pointer

  listen() {
    const el = this.canvas;
    const here = (e) => {
      const r = el.getBoundingClientRect();
      return [e.clientX - r.left, e.clientY - r.top];
    };
    el.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      el.setPointerCapture(e.pointerId);
      this.pointers.set(e.pointerId, here(e));
      const pan = e.button !== 0 || e.shiftKey;
      this.press = this.pointers.size === 1 ? { at: here(e), pan, moved: pan } : { ...this.press, moved: true };
    });
    el.addEventListener('pointermove', (e) => {
      const was = this.pointers.get(e.pointerId);
      if (!was) return;
      const now = here(e);
      const [dx, dy] = [now[0] - was[0], now[1] - was[1]];
      const other = [...this.pointers].find(([id]) => id !== e.pointerId)?.[1];
      if (other) {
        // Two fingers: what is under them stays under them.
        const apart = (p) => Math.hypot(p[0] - other[0], p[1] - other[1]) || 1;
        this.move(MOVE.PAN, dx / 2, dy / 2);
        this.move(MOVE.ZOOM, (now[0] + other[0]) / 2, (now[1] + other[1]) / 2, apart(now) / apart(was));
      } else {
        const p = this.press;
        p.moved ||= Math.hypot(now[0] - p.at[0], now[1] - p.at[1]) > TAP;
        if (!p.moved) return;
        this.move(p.pan ? MOVE.PAN : MOVE.ORBIT, dx, dy);
      }
      this.pointers.set(e.pointerId, now);
    });
    const up = (e) => {
      if (!this.pointers.delete(e.pointerId) || this.pointers.size) return;
      if (e.type === 'pointerup' && !this.press.moved && this.x) {
        this.picked = this.json(this.x.solid_pick(...here(e)));
        this.tell();
        this.again();
      }
    };
    el.addEventListener('pointerup', up);
    el.addEventListener('pointercancel', up);
    el.addEventListener('dblclick', () => this.move(MOVE.FIT));
    el.addEventListener('contextmenu', (e) => e.preventDefault());
    el.addEventListener('wheel', (e) => {
      e.preventDefault();
      const px = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
      this.move(MOVE.ZOOM, ...here(e), Math.exp(-px * (e.ctrlKey ? 0.01 : 0.0015)));
    }, { passive: false });
    el.addEventListener('webglcontextlost', (e) => e.preventDefault());
    el.addEventListener('webglcontextrestored', () => {
      this.meshes.clear();
      this.paint();
      this.changed();
    });
    new ResizeObserver(() => this.size()).observe(el);
  }
}
