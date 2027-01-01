// The meshes of all parts in one buffer, and many places painted by one call (V291): a building repeats few parts at many places, and a call
// costs more than what it paints. The graphics read from a texture where each place stands and what colour it has.

/** Floats for each place of a part (`Host::looks`): the matrix to clip space, the way to the eye, the matrix to the ground
 * under it, then red, green, blue, how much there is of it and whether it hides what is behind, its gloss, 1 for a metal, and two more. */
export const [FOOT, TONE, LOOK] = [19, 35, 44];
/** What a mm of height counts in the depth of a shade on the ground (`view::UP`). */
export const UP = 1e-6;
/** Texels in a row of a texture that is read as a list. */
const ROW = 2048;
/** What a call's faces are painted in: the colour of their place, that of what a command has in hand, their own with a tint where they are picked, or the shadow that a light throws on the ground. */
export const [OWN, CHOSEN, TINTED, FALLEN] = [0, 1, 2, 3];

/** Has the ground under a place, in its `look`, lie `by` further aside for each mm of its height, east and north, as `clip` shows it. */
export function leaned(look, clip, by, at = 0) {
  for (let c = at + FOOT; c < at + FOOT + 16; c += 4) {
    const high = look[c + 2] / UP;
    for (const i of [0, 1, 3]) look[c + i] -= (clip[i] * by[0] + clip[4 + i] * by[1]) * high;
  }
}

/** Read by every program that paints places: `texel(k)` is one of the eleven of the place in hand, and `seen` a
 * corner in its view. The sum stands written out: as a product of a matrix, the last bit fell otherwise in another program, and px of an edge with it. */
const places = (many) => `
precision highp float;
precision highp int;
uniform highp sampler2D looks;
uniform highp sampler2D calls;
${many ? '#define CALL gl_DrawID' : 'uniform int call;\n#define CALL call'}
ivec2 spot(int i) { return ivec2(i % ${ROW}, i / ${ROW}); }
vec4 texel(int k) {
  int first = int(texelFetch(calls, spot(CALL), 0).x);
  return texelFetch(looks, spot((first + gl_InstanceID) * ${LOOK / 4} + k), 0);
}
vec4 seen(vec3 at) { return texel(0) * at.x + texel(1) * at.y + texel(2) * at.z + texel(3); }
`;
const HEAD = '#version 300 es\n';

export class Batch {
  constructor(gl) {
    this.gl = gl;
    this.meshes = new Map(); // part id -> its mesh, and where it lies in the buffers
    this.many = gl.getExtension('WEBGL_multi_draw');
    [this.looks, this.calls, this.ends] = [0, 0, 0].map(() => ({ texture: gl.createTexture(), rows: 0 }));
    [this.corners, this.indices] = [gl.createBuffer(), gl.createBuffer()];
    this.faces = gl.createVertexArray();
    this.none = gl.createVertexArray();
    this.room = this.used = { corners: 0, indices: 0, ends: 0 };
  }

  /** The start of a program that paints places. */
  head() {
    return HEAD + (this.many ? '#extension GL_ANGLE_multi_draw : require' : '') + places(this.many);
  }

  // ---- what is painted

  /** The mesh of a part (`Host::mesh`), instead of the one it had. */
  set(id, data) {
    const [corners, indices, ends] = new Uint32Array(data, 0, 3);
    const [index, line] = [12 + corners * 24, 12 + corners * 24 + indices * 4];
    const mesh = { corners: new Float32Array(data, 12, corners * 6), indices: new Uint32Array(data, index, indices), ends: new Float32Array(data, line, ends * 3), at: null };
    this.meshes.set(id, mesh);
  }

  /** Puts the meshes that are new into the buffers: behind the others while there is room, else all of them again without what is gone. */
  settle() {
    const { gl } = this;
    const fresh = [...this.meshes.values()].filter((m) => !m.at);
    if (!fresh.length) return;
    const need = (meshes, from) => meshes.reduce((n, m) => ({ corners: n.corners + m.corners.length / 6, indices: n.indices + m.indices.length, ends: n.ends + m.ends.length / 3 }), from);
    const kinds = ['corners', 'indices', 'ends'];
    const after = need(fresh, this.used);
    let lay = fresh;
    if (kinds.some((k) => after[k] > this.room[k])) {
      lay = [...this.meshes.values()];
      const all = need(lay, { corners: 0, indices: 0, ends: 0 });
      this.room = Object.fromEntries(kinds.map((k) => [k, Math.ceil(all[k] * 1.5) + 1024]));
      this.used = { corners: 0, indices: 0, ends: 0 };
      gl.bindVertexArray(this.faces);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.corners);
      gl.bufferData(gl.ARRAY_BUFFER, this.room.corners * 24, gl.STATIC_DRAW);
      for (const k of [0, 1]) {
        gl.enableVertexAttribArray(k);
        gl.vertexAttribPointer(k, 3, gl.FLOAT, false, 24, 12 * k);
      }
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.indices);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, this.room.indices * 4, gl.STATIC_DRAW);
      this.list(this.ends, this.room.ends, gl.RGB32F);
    }
    gl.bindVertexArray(this.faces);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.corners);
    gl.bindTexture(gl.TEXTURE_2D, this.ends.texture);
    for (const mesh of lay) {
      const at = (mesh.at = this.used);
      gl.bufferSubData(gl.ARRAY_BUFFER, at.corners * 24, mesh.corners);
      gl.bufferSubData(gl.ELEMENT_ARRAY_BUFFER, at.indices * 4, mesh.indices.map((i) => i + at.corners));
      this.write(at.ends, mesh.ends, 3, gl.RGB);
      this.used = need([mesh], at);
    }
    gl.bindVertexArray(null);
  }

  /** Room for `most` texels in a texture that is read as a list. */
  list(held, most, format) {
    const { gl } = this;
    gl.bindTexture(gl.TEXTURE_2D, held.texture);
    held.rows = Math.ceil(most / ROW);
    gl.texImage2D(gl.TEXTURE_2D, 0, format, ROW, held.rows, 0, format === gl.RGB32F ? gl.RGB : gl.RGBA, gl.FLOAT, null);
    for (const name of ['MIN_FILTER', 'MAG_FILTER']) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl.NEAREST);
  }

  /** `data` into the list in hand from its texel `from` on, row by row. */
  write(from, data, size, format) {
    const { gl } = this;
    for (let done = 0, all = data.length / size; done < all; ) {
      const [x, y] = [(from + done) % ROW, Math.floor((from + done) / ROW)];
      const rows = x ? 0 : Math.floor((all - done) / ROW);
      const [w, h] = rows ? [ROW, rows] : [Math.min(ROW - x, all - done), 1];
      gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, format, gl.FLOAT, data, done * size);
      done += w * h;
    }
  }

  /** `data`, four floats a texel, as the whole of a list. */
  fill(held, data) {
    const { gl } = this;
    if (data.length / 4 > held.rows * ROW) this.list(held, (data.length / 4) * 1.5, gl.RGBA32F);
    gl.bindTexture(gl.TEXTURE_2D, held.texture);
    this.write(0, data, 4, gl.RGBA);
  }

  // ---- painting

  /** The places of one view, each with its `mesh` and `look`: what the calls after it paint. */
  stand(placed) {
    this.settle();
    const looks = new Float32Array(placed.length * LOOK);
    placed.forEach(({ look }, i) => looks.set(look, i * LOOK));
    this.fill(this.looks, looks);
    this.placed = placed;
  }

  /** The calls for those places that `takes` lets through, in their order: `[from, to, colour]` for each run of the mesh's `kind` that `cuts` gives. Places
   * side by side that show the whole of one mesh in one colour are one call. */
  runs(kind, takes, cuts) {
    const runs = [];
    this.placed.forEach((place, i) => {
      if (!takes(place)) return;
      const { mesh } = place;
      const all = mesh[kind].length / (kind === 'ends' ? 3 : 1);
      for (const [from, to, colour] of cuts(place, all)) {
        const last = runs.at(-1);
        const whole = from === 0 && to === all;
        if (whole && last?.whole && last.mesh === mesh && last.colour === colour && last.first + last.places === i) last.places++;
        else if (to > from) runs.push({ mesh, first: i, places: 1, from: mesh.at[kind] + from, count: to - from, colour, whole });
      }
    });
    return runs;
  }

  /** The program in hand reads its lists here. */
  use({ program, looks, calls, ends }) {
    const { gl } = this;
    gl.useProgram(program);
    [[looks, this.looks], [calls, this.calls], [ends, this.ends]].forEach(([name, held], i) => {
      if (!name) return;
      gl.uniform1i(name, i + 1);
      gl.activeTexture(gl.TEXTURE1 + i);
      gl.bindTexture(gl.TEXTURE_2D, held.texture);
    });
    gl.activeTexture(gl.TEXTURE0);
  }

  /** Paints `runs` of triangles with their corners, or, `per` vertices for each end of an edge, of edges as `mode`. */
  paint(at, runs, mode, per) {
    this.ready(at, runs, mode, per)();
  }

  /** The same made ready: each call of what it gives paints them, so what is painted many times over is sent once. */
  ready(at, runs, mode, per) {
    const { gl, many } = this;
    this.use(at); // also for none, as whoever asks sets its numbers next
    if (!runs.length) return () => {};
    this.fill(this.calls, new Float32Array(runs.flatMap((r) => [r.first, r.colour, 0, 0])));
    gl.bindVertexArray(per ? this.none : this.faces);
    const [starts, counts, places] = [runs.map((r) => r.from * (per || 4)), runs.map((r) => r.count * (per || 1)), runs.map((r) => r.places)];
    if (many) {
      const [s, c, p] = [starts, counts, places].map((all) => new Int32Array(all));
      if (per) return () => many.multiDrawArraysInstancedWEBGL(mode, s, 0, c, 0, p, 0, runs.length);
      return () => many.multiDrawElementsInstancedWEBGL(mode, c, 0, gl.UNSIGNED_INT, s, 0, p, 0, runs.length);
    }
    return () => runs.forEach((_, i) => {
      gl.uniform1i(at.call, i);
      if (per) gl.drawArraysInstanced(mode, starts[i], counts[i], places[i]);
      else gl.drawElementsInstanced(mode, counts[i], gl.UNSIGNED_INT, starts[i], places[i]);
    });
  }
}
