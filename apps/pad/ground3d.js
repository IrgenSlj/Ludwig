// The shade that the solids leave on the ground because they take a part of the sky from it. It is made once for a model, in a square of the
// ground seen from straight above (`Host::over`), and each view lays that square where it sees it: the shade is the same from wherever one
// looks, however near, in the picture that moves and in the one that grows finer.

import { FALLEN, TONE, UP } from './batch3d.js';

/** The whole window in one triangle. */
export const WINDOW = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;
/** The colour of a shade on the ground, as a rule and at both ends of its warmth. */
const [GROUND, WARM, COOL] = [[0.11, 0.106, 0.098], [0.38, 0.21, 0.1], [0.08, 0.17, 0.36]];
/** What a look says of its shadows (`Shine::shadows`): `much` of the usual, in which `tone` on the ground, and how much more than usual they take
 * of each colour of a face. */
export function shadows(dress) {
  const [strength, warmth] = dress?.shadows ?? [100, 0];
  const [much, end, far] = [strength / 100, warmth < 0 ? COOL : WARM, Math.abs(warmth) / 100];
  const tone = GROUND.map((c, i) => c + (end[i] - c) * far);
  return { much, tone, takes: tone.map((c, i) => (much * (1 - c)) / (1 - GROUND[i])) };
}
/** Texels each way of the square. */
const WIDE = 1024;
/** Spots of the whole ball round the model, of which the upper half is the sky: as many hard shades run into a soft one. With 64 in the sky the
 * edges of single ones were seen. */
const SPOTS = 512;
/** They are added up in so many sums side by side, one for each colour of a texel, as one of 8 bits is too coarse for all. */
const SUMS = 4;
/** While something is on its way so many spots stand for all, where the machine can count as many. */
const FEW = 32;
/** How many further from one spot to the next that is counted: so the first few lie all over the sky. */
const FURTHER = 75;
/** Texels to each side over which the edges of single shades are smoothed. */
const SMOOTH = 10;
/** Single shades that make a difference which is still smoothed; what differs by more is the shade itself, and stays. */
const SINGLE = 6;
/** Texels that the shade beside a solid goes on under it, so that the dark there does not reach out from under its foot. */
const UNDER = 2;

// The places flat on the ground, each point aside by its height the way a spot throws it, `lean` for each mm. What is below the ground is cut off.
const THROWN = `
uniform vec4 lean;
layout(location=0) in vec3 at;
void main() {
  mat4 foot;
  for (int c = 0; c < 4; c++) foot[c] = vec4(texel(4 + c).w, texel(5 + c).xyz);
  gl_Position = foot * vec4(at, 1.0);
  gl_Position.xyw -= lean.xyw * (gl_Position.z / ${UP});
  gl_Position.z -= gl_Position.w;
}`;
const COUNTS = `#version 300 es
precision lowp float;
out vec4 colour;
void main() { colour = vec4(1.0); }`;
/** The square where a view sees it. No depth: the ground lies behind all that is painted after it. */
const LIES = `#version 300 es
uniform vec4 square;
uniform mat4 clip;
out vec2 at;
void main() {
  at = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  gl_Position = clip * vec4(mix(square.xy, square.zw, at), 0.0, 1.0);
  gl_Position.z = 0.0;
}`;
// Eased to the sides, `way` by `way`: the four sums as one, so much of each. What sees nothing of the sky lies under a solid, and is left out.
const EASES = `#version 300 es
precision highp float;
uniform sampler2D shade;
uniform vec4 of;
uniform ivec2 way;
uniform float single;
const float SHUT = 0.997;
out vec4 colour;
void main() {
  ivec2 here = ivec2(gl_FragCoord.xy);
  float own = dot(texelFetch(shade, here, 0), of);
  int most = own > SHUT ? ${UNDER} : ${SMOOTH};
  float sum = 0.0, all = 0.0;
  for (int i = -most; i <= most; i++) {
    float dark = dot(texelFetch(shade, clamp(here + i * way, ivec2(0), ivec2(${WIDE - 1})), 0), of);
    if (dark > SHUT) continue;
    float far = float(i) / ${SMOOTH}.0, off = own > SHUT ? 0.0 : (dark - own) / single, share = exp(-3.0 * far * far - off * off);
    sum += share * dark;
    all += share;
  }
  colour = vec4(all > 0.0 ? sum / all : 1.0, 0.0, 0.0, 1.0);
}`;
// It ends softly where the square does.
const LAYS = `#version 300 es
precision highp float;
uniform sampler2D shade;
uniform float most;
uniform vec3 tone;
in vec2 at;
out vec4 colour;
void main() {
  vec2 out2 = abs(at * 2.0 - 1.0);
  float a = most * texture(shade, at).r * (1.0 - smoothstep(0.7, 1.0, max(out2.x, out2.y)));
  colour = vec4(tone * a, a);
}`;

/** What each spot of the sky counts, in whole 255ths that are 255 together: the higher it stands, the more it lights the ground. */
export function shares(ways) {
  const all = ways.reduce((sum, [, , z]) => sum + z, 0);
  let [sum, given] = [0, 0];
  return ways.map(([, , z]) => {
    sum += z;
    const now = Math.round((255 * sum) / all) - given;
    given += now;
    return now;
  });
}

export class Ground {
  constructor(brush) {
    this.brush = brush;
    const { gl } = brush;
    this.thrown = brush.made(brush.batch.head() + THROWN, COUNTS, ['looks', 'calls', 'call', 'lean']);
    this.lays = brush.made(LIES, LAYS, ['square', 'clip', 'shade', 'most', 'tone']);
    this.eases = brush.made(WINDOW, EASES, ['shade', 'of', 'way', 'single']);
    this.deep = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, this.deep);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, WIDE, WIDE);
    [this.sums, this.half] = [this.square(gl.RGBA8), this.square(gl.R8)]; // on the way to every view's
  }

  /** A texture for a square, and the frame it is painted in. */
  square(kept) {
    const { gl } = this.brush;
    const [texture, frame] = [gl.createTexture(), gl.createFramebuffer()];
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 1, kept, WIDE, WIDE);
    for (const [name, value] of [['MIN_FILTER', 'LINEAR'], ['MAG_FILTER', 'LINEAR'], ['WRAP_S', 'CLAMP_TO_EDGE'], ['WRAP_T', 'CLAMP_TO_EDGE']]) {
      gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl[value]);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    if (kept === gl.RGBA8) gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, this.deep);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.brush.onto ?? null);
    return { texture, frame };
  }

  /** The spots of the sky: the `way` there, the `sum` each is added to, and its `count` in that. */
  spots(solids, read) {
    const told = read(solids.x.solid_ways(SPOTS));
    const ways = Array.from({ length: SPOTS }, (_, i) => [...told.subarray(3 * i, 3 * i + 3)]).filter(([, , z]) => z > 0);
    const sums = Array.from({ length: SUMS }, (_, sum) => ways.filter((_, i) => i % SUMS === sum));
    const all = sums.flatMap((of, sum) => shares(of).map((count, i) => ({ way: of[i], sum, count })));
    return all.map((_, i) => all[(i * FURTHER) % all.length]);
  }

  /** Smooths the sums of so many `spots`, `of` each so much, into the square of a view. */
  eased(spots, of, { frame }) {
    const { gl, batch } = this.brush;
    const { program, shade, way, of: much, single } = this.eases;
    gl.useProgram(program);
    gl.uniform1f(single, SINGLE / spots);
    gl.uniform1i(shade, 0);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindVertexArray(batch.none);
    for (const [from, to, share, by] of [[this.sums, this.half.frame, of, [1, 0]], [this.half, frame, [1, 0, 0, 0], [0, 1]]]) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, to);
      gl.bindTexture(gl.TEXTURE_2D, from.texture);
      gl.uniform4fv(much, share);
      gl.uniform2iv(way, by);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.brush.onto);
  }

  /** The square of a view with its shade, made again where the solids it shows changed (`stale`) or some `went`; none where nothing stands
   * on the ground. A view keeps its own, and hands it on to the copies that are made of it. It has as many spots of the sky as the machine can count
   * in a frame (pace3d.js), all with `whole`; `more` counts the others. Where not even a few fit there is none until all are counted. */
  made(v, solids, went, whole) {
    const shade = (v.shade ??= {});
    const read = (len) => new Float32Array(solids.bytes(len).slice().buffer);
    const known = shade.over && shade.by === this;
    if (!known) {
      solids.x.solid_look(v.n);
      shade.over = read(solids.x.solid_over());
    }
    if (!shade.over.length) return null;
    if (shade.by !== this) Object.assign(shade, this.square(this.brush.gl.R8), { by: this });
    if (!known || shade.went || went.length) Object.assign(shade, { spots: 0, laid: false });
    shade.went = went.length > 0;
    if (shade.laid && !(whole && this.lacks(shade))) return shade;
    this.sky ??= this.spots(solids, read);
    if (whole || !this.slow) this.begin(shade, solids, went, whole);
    return shade.laid ? shade : null;
  }

  /** Counts from the first spot. */
  begin(shade, solids, went, whole) {
    const { gl, pace } = this.brush;
    shade.spots = 0;
    this.of = shade;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.sums.frame);
    gl.disable(gl.SCISSOR_TEST);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const clip = this.counted(shade, solids, went, whole, (count) => {
      if (!went.length && !whole) pace.tries(count, solids.rows.length);
      count(Math.min(went.length ? FEW : this.sky.length, whole ? Infinity : pace.fits(true)) - shade.spots);
    });
    const [low, high] = [-1, 1].map((n) => [0, 1].map((k) => (n - clip[12 + k]) / clip[5 * k]));
    shade.square = [...low, ...high];
  }

  /** Whether the machine does not count and smooth even a few spots in a frame. */
  get slow() {
    return this.brush.pace.fits(true) < FEW;
  }

  /** Whether the machine counts the whole sky in one frame. */
  get swift() {
    return !this.sky || this.brush.pace.fits(true) >= this.sky.length;
  }

  /** Whether a shade lacks spots that a view at rest has. */
  lacks(shade) {
    return Boolean(shade?.over?.length) && shade.by === this && !shade.went && shade.spots < this.sky.length;
  }

  /** Counts as many more spots for a view as fit into a frame, and says whether there is more to see. Another view may have taken the sums since:
   * then it begins again. */
  more({ shade }, solids) {
    this.brush.onto = null; // what was painted last may have gone into a frame that is no more
    if (this.of !== shade || !shade.spots) this.begin(shade, solids, [], false);
    else this.counted(shade, solids, [], false, (count) => count(this.brush.pace.fits(!this.slow)));
    this.brush.gl.bindVertexArray(null); // or a mesh that comes now is written into it
    return shade.laid;
  }

  /** Has `counts` add spots to the sums, by a function that takes how many, and smooths them into the square: a picture is not waited for to time it. The matrix from the model to it. */
  counted(shade, solids, went, whole, counts) {
    const { gl, batch } = this.brush;
    const { placed, clip } = this.brush.going(solids.rows, shade.over, went, [0, 0], 0);
    const casts = (p) => p.look[TONE + 4]; // through the others light goes
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.sums.frame);
    gl.disable(gl.SCISSOR_TEST);
    gl.viewport(0, 0, WIDE, WIDE);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.CONSTANT_COLOR, gl.ONE);
    batch.stand(placed);
    const paint = batch.ready(this.thrown, batch.runs('indices', casts, (_, all) => [[0, all, FALLEN]]), gl.TRIANGLES);
    const { sky } = this;
    counts((many) => {
      for (const { way: [x, y, z], sum, count } of sky.slice(shade.spots, shade.spots + Math.max(0, many))) {
        gl.uniform4fv(this.thrown.lean, [0, 1, 2, 3].map((k) => (clip[k] * x + clip[4 + k] * y) / z));
        // All that one spot sees lies at one depth, nearer than for the last: the first there keeps the others out, so two solids over each other are as dark as one.
        const deep = 1 - ++shade.spots / (sky.length + 1);
        gl.depthRange(deep, deep);
        gl.blendColor(...Array.from({ length: SUMS }, (_, k) => (k === sum ? count / 255 : 0)));
        paint();
      }
    });
    gl.disable(gl.BLEND);
    gl.disable(gl.DEPTH_TEST);
    gl.depthRange(0, 1);
    if (!this.slow || shade.spots === sky.length) {
      const all = sky.slice(0, shade.spots).reduce((sum, { count }) => sum + count, 0) / 255;
      const ease = () => this.eased(shade.spots, Array(SUMS).fill(1 / all), shade);
      if (went.length || whole || this.brush.pace.whole) ease();
      else this.brush.pace.eases(ease);
      shade.laid = true;
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.brush.onto);
    return clip;
  }

  /** Lays it on the ground that `clip` shows, added to what lies there: `most` is how dark it is where nothing of the sky is seen, in this `tone`. */
  lay({ texture, square }, clip, most, tone) {
    const { gl, batch } = this.brush;
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    gl.useProgram(this.lays.program);
    gl.uniform4fv(this.lays.square, square);
    gl.uniformMatrix4fv(this.lays.clip, false, clip);
    gl.uniform1i(this.lays.shade, 0);
    gl.uniform1f(this.lays.most, Math.min(1, most));
    gl.uniform3fv(this.lays.tone, tone);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.bindVertexArray(batch.none);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.disable(gl.BLEND);
  }
}

/** The solids that a view shows changed, so its square is made again, and its map of the sky; `of` was what the two are of, where a picture says it. */
export function stale({ shade, skies }) {
  if (shade) shade.over = shade.of = null;
  if (skies) skies.without = null;
}
