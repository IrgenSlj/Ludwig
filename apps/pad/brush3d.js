// Paints the solids of the 3D views (solid.js): the programs, the buffers of each part's mesh and one view at a time on the
// canvas that all of them share. The module says what each place of a part looks like (`Host::looks`).

/** Floats for each place of a part (`Host::looks`): the matrix to clip space, the way to the eye, the matrix to the ground
 * under it, then red, green, blue, how much there is of it and whether it hides what is behind. */
const [EYE, FOOT, TONE, LOOK] = [16, 19, 35, 40];
/** Floats after them all: the origin's mark, four line ends; the matrix from the model to clip space; how wide and high the picture is, px; how wide the edges are, how
 * strong those behind, and whether the shade on the ground is seen. */
const [CROSS, MODEL, REST] = [12, 16, 5];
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
const strip = (more, last) => `#version 300 es
layout(location=0) in vec3 from;
layout(location=1) in vec3 to;
uniform mat4 clip;
uniform vec2 size;
uniform float px;${more}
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
  gl_Position.xy += (aside + along * (end ? 0.5 : -0.5)) * px / size * gl_Position.w;${last}
}`;
const STRIP = strip('', '');
// One that lies in the model as `DRAWN` does.
const LAID = strip('\nuniform vec4 colour;\nout vec4 ink;\nout vec2 deep;', '\n  deep = gl_Position.zw;\n  ink = colour;\n  gl_Position.z = 0.0;');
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
// The shade the solids cast on the ground (M2): their feet, painted flat into a texture, then softly into another one, which is
// laid behind them. Both have half the window's px: the forty looks at the feet for every whole px were most of a picture's time.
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
  vec2 from = gl_FragCoord.xy * 2.0 - vec2(5.0, -4.0) * px;
  float sum = 0.0, all = 0.0;
  for (int i = 0; i < TAPS; i++) {
    float r = sqrt((float(i) + 0.5) / float(TAPS)), turn = float(i) * 2.39996323;
    float share = exp(-2.5 * r * r);
    // A coarser copy of the feet, so that the samples run into each other.
    sum += share * textureLod(feet, (from + 22.0 * px * r * vec2(cos(turn), sin(turn))) / (2.0 * size), 2.0).r;
    all += share;
  }
  colour = vec4(0.45 * sum / all, 0.0, 0.0, 1.0);
}`;
const LAYS = `#version 300 es
precision highp float;
uniform sampler2D soft;
out vec4 colour;
void main() {
  float a = texture(soft, gl_FragCoord.xy / (2.0 * vec2(textureSize(soft, 0)))).r;
  colour = vec4(vec3(0.11, 0.106, 0.098) * a, a);
}`;
const FEET = [[1, 1, 1, 1], [1, 1, 1, 1]];
/** A face that looks away has this share of its colour. */
const AWAY = [0.7308, 0.7175, 0.676];
const PICKED = [[0.663, 0.761, 0.941, 1], [0.361, 0.51, 0.78, 1]];
const INK = [[0.118, 0.125, 0.149, 1], [0.118, 0.125, 0.149, 1]];
/** The line round a picture of its own format: ink, half seen through. */
const FRAME = [0.059, 0.0625, 0.0745, 0.5];
/** So much of a colour, as the canvas takes it. */
const thin = ([r, g, b], cover) => [r * cover, g * cover, b * cover, cover];

/** What to paint a place with (`looks`) when it stands `by` further in the model, which `clip` shows. */
function moved(look, clip, by) {
  const now = look.slice();
  for (const at of [0, FOOT]) for (let i = 0; i < 4; i++) now[at + 12 + i] += clip[i] * by[0] + clip[4 + i] * by[1] + clip[8 + i] * by[2];
  return now;
}

/** The same matrix with room before and behind: the depths of a view end where the solids do that stand in it, and what is moved
 * beyond them would be cut off. */
function roomy(matrix) {
  const now = matrix.slice();
  for (const k of [2, 6, 10, 14]) now[k] /= 10;
  return now;
}

export class Brush {
  constructor(canvas) {
    this.canvas = canvas;
    this.gl = null; // once 3D was opened
    this.meshes = new Map(); // part id -> its buffers
  }

  /** The programs, made once and again when the browser has taken the graphics context away. */
  start() {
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
    this.laid = made(LAID, DEEP, ['clip', 'size', 'px', 'colour']);
    this.ground = { strips: gl.createVertexArray(), ends: gl.createBuffer() };
    gl.bindVertexArray(this.ground.strips);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.ground.ends);
    this.pairs();
    this.shade = made(WINDOW, SHADE, ['feet', 'px']);
    this.lays = made(WINDOW, LAYS, ['soft']);
    this.feet = { texture: gl.createTexture(), frame: gl.createFramebuffer(), far: 'LINEAR_MIPMAP_LINEAR' };
    this.soft = { texture: gl.createTexture(), frame: gl.createFramebuffer(), far: 'LINEAR' };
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
    [this.drawn, this.loose] = [pen(), pen()];
    gl.bindVertexArray(null);
    // Faces lie a hair behind their edges, so an edge is never half hidden by its own face.
    gl.polygonOffset(1, 1);
  }

  /** What the feet and their shade are painted into: half the window's px, as they are only seen soft. */
  texture() {
    const { gl, canvas: { width, height } } = this;
    for (const { texture, frame, far } of [this.soft, this.feet]) {
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, Math.max(1, width >> 1), Math.max(1, height >> 1), 0, gl.RED, gl.UNSIGNED_BYTE, null);
      for (const [name, value] of [['MIN_FILTER', far], ['MAG_FILTER', 'LINEAR'], ['WRAP_S', 'CLAMP_TO_EDGE'], ['WRAP_T', 'CLAMP_TO_EDGE']]) {
        gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl[value]);
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  /** The mesh of a part in the graphics buffers (`Host::mesh`). */
  upload(id, data) {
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
    this.pairs();
    gl.bindVertexArray(null);
    this.meshes.set(id, { faces, edges, strips, indices, ends, held });
  }

  /** The buffer in hand has two ends, x, y, z each, for one strip. */
  pairs() {
    const { gl } = this;
    for (const k of [0, 1]) {
      gl.enableVertexAttribArray(k);
      gl.vertexAttribPointer(k, 3, gl.FLOAT, false, 24, 12 * k);
      gl.vertexAttribDivisor(k, 1);
    }
  }

  /** The matrix from the model to the clip space of a view, by columns. */
  seen({ looks }) {
    return looks.length ? looks.subarray(-MODEL - REST, -REST) : null;
  }

  /** A part has no mesh any more. */
  free(id) {
    const mesh = this.meshes.get(id);
    if (!mesh) return;
    for (const buffer of mesh.held) this.gl.deleteBuffer(buffer);
    for (const array of [mesh.faces, mesh.edges, mesh.strips]) this.gl.deleteVertexArray(array);
    this.meshes.delete(id);
  }

  /** Each place of each part that has a solid: its mesh and what to paint it with in one view. */
  *placed(rows, looks) {
    let look = 0;
    for (const row of rows) {
      const mesh = this.meshes.get(row.id);
      for (const place of row.places ?? []) {
        const one = looks.subarray(look, look + LOOK);
        if (mesh && one[TONE + 3] >= 0) yield { row, place, mesh, look: one }; // less than none is on a hidden layer
        look += LOOK;
      }
    }
  }

  /** An empty canvas, before the views. */
  clear() {
    const { gl } = this;
    gl.disable(gl.SCISSOR_TEST);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }

  /** What is drawn on the views of the building changed. */
  redrawn() {
    if (this.drawn) this.drawn.ends = this.loose.ends = null;
  }

  /** Paints one view of `Solids` into its part of the canvas: its `rows`, with those marked that are picked. `dpr` is how many px of the
   * canvas one px of the box has; `bare`, for a picture, leaves the origin's mark out. */
  view({ box: [x, y, w, h], looks, dress }, { rows, lit: chosen, looked, picked, works, figures, sight, grid, bare }, dpr = this.canvas.width / this.canvas.clientWidth) {
    const { gl, at } = this;
    const { width, height } = this.canvas;
    const [left, right] = [x, x + w].map((n) => Math.round(n * dpr));
    const [top, bottom] = [y, y + h].map((n) => Math.round(n * dpr));
    const lies = [left, height - bottom, right - left, bottom - top]; // from the bottom, as the graphics count
    const ink = ([lit, dark]) => (gl.uniform4fv(at.lit, lit), gl.uniform4fv(at.dark, dark));
    const placed = [...this.placed(rows, looks)];
    const went = [...(grid?.went() ?? []), ...sight.marks.went()];
    let clip = this.seen({ looks });
    if (went.length) {
      const goes = Map.groupBy(went, (s) => `${s.part} ${s.place}`);
      for (const p of [...placed]) {
        for (const s of goes.get(`${p.row.id} ${p.place}`) ?? []) {
          if (s.copy) placed.push({ ...p, went: s });
          else p.went = s;
        }
      }
      for (const p of placed) p.look = roomy(moved(p.look, clip, p.went?.by ?? [0, 0, 0]));
      clip = roomy(clip);
    }
    gl.disable(gl.DEPTH_TEST);
    const [wide, high, line, behind, ground] = looks.subarray(-REST);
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
      gl.bindTexture(gl.TEXTURE_2D, this.feet.texture);
      gl.generateMipmap(gl.TEXTURE_2D);
      // The feet and their shade lie in their textures where the part lies in the window, with a px more round it for the last look.
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.soft.frame);
      gl.viewport(0, 0, width >> 1, height >> 1);
      gl.enable(gl.SCISSOR_TEST);
      gl.scissor(...lies.map((n, i) => Math.round(n / 2) + (i < 2 ? -1 : 2)));
      gl.useProgram(this.shade.program);
      gl.uniform1f(this.shade.px, dpr);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.bindTexture(gl.TEXTURE_2D, this.soft.texture);
    }
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(...lies);
    if (ground) {
      gl.viewport(0, 0, width, height);
      gl.useProgram(this.lays.program);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    gl.viewport(...lies);
    gl.enable(gl.DEPTH_TEST);
    gl.useProgram(at.program);
    const cover = (p) => p.look[TONE + 3];
    const faces = ({ row, place, mesh, look, went }) => {
      gl.uniformMatrix4fv(at.clip, false, look.subarray(0, EYE));
      gl.uniform3fv(at.eye, look.subarray(EYE, FOOT));
      gl.bindVertexArray(mesh.faces);
      const triangles = (from, to) => gl.drawElements(gl.TRIANGLES, to - from, gl.UNSIGNED_INT, from * 4);
      const lit = went || [...chosen, ...looked].some((s) => s.part === row.id && (s.place ?? place) === place);
      // What a command has in hand is lit all over; else the face that is picked.
      const { from, to } = !(lit && (went || works)) && picked?.part === row.id && picked.place === place ? picked : { from: 0, to: lit ? mesh.indices : 0 };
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
    const all = Boolean(dress?.figures);
    this.lines(all ? this.drawn : this.loose, () => figures(all), clip);
    this.laying(grid?.lines() ?? [], clip, dpr, lies);
    gl.disable(gl.BLEND);
    this.edges(placed, line * dpr || (bare && dpr > 1 ? dpr / 2 : 0), INK[0], lies); // in a large picture the thinnest is as thin as on a fine screen
    gl.useProgram(at.program);
    if (looks.length >= CROSS + MODEL + REST && !bare) {
      ink(INK);
      gl.uniformMatrix4fv(at.clip, false, WHOLE);
      gl.bindVertexArray(this.cross.lines);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.cross.ends);
      gl.bufferData(gl.ARRAY_BUFFER, looks.subarray(-CROSS - MODEL - REST, -MODEL - REST), gl.DYNAMIC_DRAW);
      gl.drawArrays(gl.LINES, 0, 4);
    }
    if (!bare && (wide < w - 1 || high < h - 1)) this.frames(lies, wide * dpr, high * dpr, Math.max(1, Math.round(dpr)));
  }

  /** The frame of a picture that has a format of its own, in the middle of its view: four thin boxes, each a part of the canvas filled. */
  frames([x, y, w, h], wide, high, thick) {
    const { gl } = this;
    const [left, low] = [x + (w - wide) / 2, y + (h - high) / 2].map(Math.round);
    const [right, top] = [left + Math.round(wide) - thick, low + Math.round(high) - thick];
    gl.clearColor(...FRAME);
    for (const box of [[left, low, wide, thick], [left, top, wide, thick], [left, low, thick, high], [right, low, thick, high]]) {
      gl.scissor(...box.map(Math.round));
      gl.clear(gl.COLOR_BUFFER_BIT);
    }
    gl.clearColor(0, 0, 0, 0);
    gl.scissor(x, y, w, h);
  }

  /** Lines in the model (`figures::bytes`): what is drawn on the views of the building, or those that make no solid. `read` gives them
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

  /** Lines on the ground that stand out: `ends`, x, y, z each, `px` wide in the colour `ink`. The solids hide what is behind them. */
  laying(lines, clip, dpr, [, , width, height]) {
    const { gl, laid, ground } = this;
    if (!lines.length) return;
    gl.useProgram(laid.program);
    gl.uniformMatrix4fv(laid.clip, false, clip);
    gl.uniform2f(laid.size, width, height);
    gl.bindVertexArray(ground.strips);
    gl.bindBuffer(gl.ARRAY_BUFFER, ground.ends);
    for (const { ends, px, ink } of lines) {
      gl.uniform1f(laid.px, px * dpr);
      gl.uniform4fv(laid.colour, ink);
      gl.bufferData(gl.ARRAY_BUFFER, ends, gl.DYNAMIC_DRAW);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, ends.length / 6);
    }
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
}
