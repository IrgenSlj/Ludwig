// The same view of 3D painted many times and added up in whole numbers, each time moved by a share of a px and lit from another spot of the sun's disc and
// of the sky: for the view that stands (settle3d.js), and for a picture of it at any size (picture3d.js), which is painted part by part.

import { ASIDE, LIGHT, MODEL, REST, SPOTS, TAIL, says } from './brush3d.js';
import { WINDOW } from './ground3d.js';
import { FOOT, LOOK, leaned } from './batch3d.js';

/** How far the edge of the sun's disc stands from its middle, as a tangent. */
const DISC = 0.00465;
/** A turn that never comes back to the same place, radians. */
const GOLDEN = 2.399963229728653;
/** How many further from one spot of the sky to the next: no part of it comes late. */
const FURTHER = 75;

const ADDS = `#version 300 es
precision highp float;
precision highp int;
precision highp usampler2D;
uniform sampler2D pass;
uniform usampler2D before;
out uvec4 sum;
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy);
  sum = texelFetch(before, at, 0) + uvec4(texelFetch(pass, at, 0) * 255.0 + 0.5);
}`;
const SHOWS = `#version 300 es
precision highp float;
precision highp int;
precision highp usampler2D;
uniform usampler2D before;
uniform ivec2 from;
uniform float all;
out vec4 colour;
void main() { colour = vec4(texelFetch(before, ivec2(gl_FragCoord.xy) - from, 0)) / all; }`;

// A part of the sum as a file has it: over `under`, the first row on top, and no colour taken with how much there is of it.
const GIVES = `#version 300 es
precision highp float;
precision highp int;
precision highp usampler2D;
uniform usampler2D before;
uniform int tall;
uniform float all;
uniform vec4 under;
out vec4 colour;
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy);
  vec4 sum = vec4(texelFetch(before, ivec2(at.x, tall - 1 - at.y), 0)) / all;
  sum += under * (1.0 - sum.a);
  colour = vec4(sum.rgb / max(sum.a, 0.001), sum.a);
}`;

/** Where pass `k` of so many (`of`) stands: within the px, from its middle in shares of it, and on the disc, in shares of its half width. */
export function spot(k, of) {
  const within = (n) => ((n % 1) + 1) % 1;
  // Two steps that fill a square evenly, however many are taken.
  const px = [within(0.5 + (k + 1) * 0.7548776662466927) - 0.5, within(0.5 + (k + 1) * 0.5698402909980532) - 0.5];
  const far = Math.sqrt((k + 0.5) / of);
  return { px, disc: [far * Math.cos(k * GOLDEN), far * Math.sin(k * GOLDEN)] };
}

/** The way a shade falls for each mm of height, `[east, north]`, from a spot of the disc round the light. */
function leaning([east, north], [a, b]) {
  const long = Math.hypot(east, north, 1);
  const flat = Math.hypot(east, north);
  const way = [east / long, north / long, 1 / long]; // to the light
  const side = flat ? [-north / flat, east / flat, 0] : [1, 0, 0];
  const up = [way[1] * side[2] - way[2] * side[1], way[2] * side[0] - way[0] * side[2], way[0] * side[1] - way[1] * side[0]];
  const [x, y, z] = way.map((n, i) => n + DISC * (a * side[i] + b * up[i]));
  return z > 0 && long < 1e6 ? [x / z, y / z] : [east, north]; // a light that goes along the ground has no end there
}

/** What a view is painted with (`Host::looks`), all of it moved by `x` and `y` of the clip space, in the light of a spot of the disc. */
function nudged(looks, x, y, disc) {
  const now = looks.slice();
  const end = looks.length;
  const model = looks.subarray(end - MODEL - LIGHT - REST, end - LIGHT - REST);
  const rest = now.subarray(end - REST + ASIDE);
  const was = [rest[0], rest[1]];
  const to = leaning(was, disc);
  const by = [to[0] - was[0], to[1] - was[1]];
  rest.set(to);
  const move = (at) => {
    for (let c = at; c < at + 16; c += 4) {
      now[c] += x * now[c + 3];
      now[c + 1] += y * now[c + 3];
    }
  };
  for (let place = 0; place < end - TAIL; place += LOOK) {
    move(place);
    leaned(now, model, by, place);
    move(place + FOOT);
  }
  move(end - MODEL - LIGHT - REST);
  // The light sees the model along its new way: what it sees is pushed aside by its depth.
  // That the view was moved needs nothing here: it is drawn and read through the same numbers.
  const falls = now.subarray(end - LIGHT - REST, end - REST);
  const way = [-to[0], -to[1], -1];
  const along = (row) => way.reduce((sum, n, axis) => sum + n * [0, 1, 2, 3].reduce((all, i) => all + falls[i * 4 + row] * model[axis * 4 + i], 0), 0);
  const deep = along(2);
  const push = [along(0) / deep, along(1) / deep].map((n) => (Number.isFinite(n) ? n : 0));
  for (let c = 0; c < 16; c += 4) for (const i of [0, 1]) falls[c + i] = (falls[c + i] - push[i] * falls[c + 2]) / (1 + Math.abs(push[i]));
  return now;
}

/** What each of `many` passes of so many sees of the sky over the view, from pass `k`: for each spot the `way` there, and `falls`, the matrix to what is
 * seen from it. Asked for at once, as the solids are then walked once. */
export function skiesOf(solids, { n }, k, many, of) {
  solids.x.solid_look(n);
  const seen = new Float32Array(solids.bytes(solids.x.solid_sky(k * SPOTS, many * SPOTS, FURTHER, of * SPOTS)).slice().buffer);
  const spot = (i) => ({ way: seen.subarray(19 * i, 19 * i + 3), falls: seen.subarray(19 * i + 3, 19 * i + 19) });
  return Array.from({ length: many }, (_, pass) => Array.from({ length: SPOTS }, (_, i) => spot(pass * SPOTS + i)));
}

export class Sum {
  /** Of so many `passes`, `wide` by `high` px, in which what the sun sees has `sees` texels each way. */
  constructor(brush, { passes, wide, high, sees }) {
    Object.assign(this, { brush, passes, width: wide, height: high, sees, count: 0 });
    const { gl } = brush;
    const sheet = (format) => {
      const [texture, frame] = [gl.createTexture(), gl.createFramebuffer()];
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texStorage2D(gl.TEXTURE_2D, 1, format, wide, high);
      for (const name of ['MIN_FILTER', 'MAG_FILTER']) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
      return { texture, frame };
    };
    this.sums = [sheet(gl.RGBA16UI), sheet(gl.RGBA16UI)]; // they take turns
    this.painted = sheet(gl.RGBA8);
    this.deep = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, this.deep);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, wide, high);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, this.deep);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    const made = (fragment, names) => brush.made(WINDOW, fragment, names);
    this.by = brush.adding ??= { adds: made(ADDS, ['pass', 'before']), shows: made(SHOWS, ['before', 'from', 'all']), gives: made(GIVES, ['before', 'tall', 'all', 'under']) };
  }

  /** The memory is free. */
  free() {
    const { gl } = this.brush;
    for (const { texture, frame } of [this.painted, ...this.sums]) {
      gl.deleteTexture(texture);
      gl.deleteFramebuffer(frame);
    }
    gl.deleteRenderbuffer(this.deep);
    this.brush.forgets(this.sees);
  }

  /** From nothing again, for another part. */
  empty() {
    const { gl } = this.brush;
    this.count = 0;
    gl.disable(gl.SCISSOR_TEST);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.sums[0].frame);
    gl.clearBufferuiv(gl.COLOR, 0, [0, 0, 0, 0]);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  /** Paints the view of `solids` once more and adds it, under the spots of `sky` where it has a light. The view is `all` px wide and high, and this its part from
   * `from` on, from the left and the bottom; `dpr` is how many px one of its box has. */
  add(v, solids, { sky, all = [this.width, this.height], from = [0, 0], dpr }) {
    const { brush, painted, sums, by: { adds } } = this;
    const { gl } = brush;
    const { px, disc } = spot(this.count, this.passes);
    gl.bindFramebuffer(gl.FRAMEBUFFER, painted.frame);
    brush.clear();
    const looks = nudged(v.looks, (2 * px[0]) / all[0], (2 * px[1]) / all[1], sky ? disc : [0, 0]);
    brush.view({ ...v, looks }, solids, dpr, { frame: painted.frame, lies: [-from[0], -from[1], ...all], sky, sees: this.sees });
    gl.disable(gl.SCISSOR_TEST);
    gl.disable(gl.DEPTH_TEST);
    gl.bindFramebuffer(gl.FRAMEBUFFER, sums[(this.count + 1) % 2].frame);
    gl.viewport(0, 0, this.width, this.height);
    gl.useProgram(adds.program);
    gl.uniform1i(adds.before, 5);
    gl.bindTexture(gl.TEXTURE_2D, painted.texture);
    this.reads();
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.count++;
  }

  /** The program in hand reads the sum. */
  reads() {
    const { gl } = this.brush;
    gl.activeTexture(gl.TEXTURE5);
    gl.bindTexture(gl.TEXTURE_2D, this.sums[this.count % 2].texture);
    gl.activeTexture(gl.TEXTURE0);
  }

  /** Lays it over the part `lies` of the canvas, as much of it as `share`. */
  lay(lies, share) {
    const { brush: { gl }, by: { shows } } = this;
    gl.disable(gl.DEPTH_TEST);
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(...lies);
    gl.viewport(...lies);
    gl.enable(gl.BLEND);
    gl.blendColor(0, 0, 0, share);
    gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE_MINUS_CONSTANT_ALPHA);
    gl.useProgram(shows.program);
    gl.uniform1i(shows.before, 5);
    gl.uniform2i(shows.from, lies[0], lies[1]);
    gl.uniform1f(shows.all, 255 * this.count);
    this.reads();
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.disable(gl.BLEND);
  }

  /** Its px as a file has them, over a colour `under`, red, green, blue and 1, or over nothing. */
  gives(under = [0, 0, 0, 0]) {
    const { brush: { gl }, width, height, by: { gives } } = this;
    gl.disable(gl.SCISSOR_TEST);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.painted.frame);
    gl.viewport(0, 0, width, height);
    gl.useProgram(gives.program);
    gl.uniform1i(gives.before, 5);
    gl.uniform1i(gives.tall, height);
    gl.uniform1f(gives.all, 255 * this.count);
    gl.uniform4fv(gives.under, under);
    this.reads();
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    const px = new Uint8ClampedArray(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, px);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return new ImageData(px, width, height);
  }
}
