// A view of 3D with a light grows finer while it stands (4.11): the same picture is painted again and again, each time moved by a share of a px
// and lit from another spot of the sun's disc and of the sky, and all of them are added up in whole numbers. So edges and the ends of shadows grow
// smooth, a corner is darker than what lies open, the same view twice is the same to the bit, and after the last pass nothing runs. Any change of
// what is shown drops it.

import { ASIDE, FINGER, LIGHT, MODEL, REST, SPOTS, TAIL, says } from './brush3d.js';
import { WINDOW } from './ground3d.js';
import { FOOT, LOOK, leaned } from './batch3d.js';

/** Pictures that are added up; 8 bits each, so their sum stays within 16. Under a finger a quarter: on a small screen nobody tells them apart, and the machine stays cool. */
const PASSES = FINGER ? 16 : 64;
/** As many until it stands for the picture there was. */
const OVER = PASSES / 2;
/** So long nothing changes and no hand moves before a pass, ms: whoever draws or moves the view has the computer for themselves. */
export const QUIET = 200;
/** How far the edge of the sun's disc stands from its middle, as a tangent. */
const DISC = 0.00465;
/** A turn that never comes back to the same place, radians. */
const GOLDEN = 2.399963229728653;
/** The spots of the sky in all, and how many further from one to the next: no part of it comes late. */
const [SKY, FURTHER] = [PASSES * SPOTS, 75];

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

/** Where pass `k` stands: within the px, from its middle in shares of it, and on the disc, in shares of its half width. */
export function spot(k) {
  const within = (n) => ((n % 1) + 1) % 1;
  // Two steps that fill a square evenly, however many are taken.
  const px = [within(0.5 + (k + 1) * 0.7548776662466927) - 0.5, within(0.5 + (k + 1) * 0.5698402909980532) - 0.5];
  const far = Math.sqrt((k + 0.5) / PASSES);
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

export class Settle {
  constructor(solids) {
    this.solids = solids;
    this.count = 0; // passes that are added up
    this.view = null; // the one they are of
    this.waits = this.due = 0;
    this.held = null; // what they are painted into, while the view stands
    this.tells = () => {}; // the window that shows how far it is
    this.began = this.took = 0;
    this.hand = -QUIET; // when one last moved or pressed
    for (const kind of ['pointerdown', 'pointermove', 'keydown', 'wheel']) addEventListener(kind, () => (this.hand = performance.now()), { capture: true, passive: true });
  }

  /** The graphics were lost, and all that was made with them. */
  lost() {
    this.drop();
    this.adds = this.shows = null;
  }

  /** How far it is, in a few words; none where there is no light. */
  get says() {
    if (!this.count) return '';
    return this.count < PASSES ? `Growing finer: ${this.count} of ${PASSES}` : `Fine after ${(this.took / 1000).toFixed(1)} s`;
  }

  /** What is shown changed: the sum is of something else. It begins again once all is quiet, where there is a light or a shade on the ground. */
  again() {
    this.drop();
    const v = this.solids.eye;
    const { light, ground } = v?.looks ? says(v.looks) : {};
    if (light || ground) this.waits = setTimeout(() => this.next(v), QUIET);
  }

  /** Nothing is added up, and the memory is free. */
  drop() {
    clearTimeout(this.waits);
    cancelAnimationFrame(this.due);
    this.waits = this.due = this.count = 0;
    this.view = null;
    this.tells('');
    const { held, solids: { gl } } = this;
    this.held = null;
    if (!held) return;
    for (const { texture, frame } of [held.pass, ...held.sums]) {
      gl.deleteTexture(texture);
      gl.deleteFramebuffer(frame);
    }
    gl.deleteRenderbuffer(held.deep);
  }

  next(v) {
    this.waits = 0;
    this.due = requestAnimationFrame(() => {
      this.due = 0;
      const { solids } = this;
      if (!solids.views.includes(v) || solids.gl.isContextLost()) return this.drop();
      if (performance.now() - this.hand < QUIET) return void (this.waits = setTimeout(() => this.next(v), QUIET));
      const { ground } = solids.brush;
      if (ground.lacks(v.shade)) {
        if (ground.more(v, solids)) solids.paint();
        return this.next(v);
      }
      if (!says(v.looks).light) return;
      if (!this.count) this.began = performance.now();
      this.pass(v);
      this.took = performance.now() - this.began;
      this.tells(this.says);
      solids.paint();
      if (this.count < PASSES) this.next(v);
    });
  }

  /** What a view of `width` by `height` px is painted into, and the two sums that take turns. */
  room(width, height) {
    const { gl, brush } = this.solids;
    this.adds ??= brush.made(WINDOW, ADDS, ['pass', 'before']);
    this.shows ??= brush.made(WINDOW, SHOWS, ['before', 'from', 'all']);
    const sheet = (format) => {
      const [texture, frame] = [gl.createTexture(), gl.createFramebuffer()];
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texStorage2D(gl.TEXTURE_2D, 1, format, width, height);
      for (const name of ['MIN_FILTER', 'MAG_FILTER']) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
      return { texture, frame };
    };
    const sums = [sheet(gl.RGBA16UI), sheet(gl.RGBA16UI)];
    const pass = sheet(gl.RGBA8);
    const deep = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, deep);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, width, height);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, deep);
    this.held = { width, height, sums, pass, deep };
  }

  /** Paints the view once more and adds it. */
  pass(v) {
    const { solids } = this;
    const { gl, brush } = solids;
    const [, , width, height] = brush.lies(v.box);
    if (!this.held) this.room(width, height);
    this.view = v;
    const { sums, pass } = this.held;
    const { px, disc } = spot(this.count);
    solids.x.solid_look(v.n);
    const sky = Array.from({ length: SPOTS }, (_, i) => {
      const seen = new Float32Array(solids.bytes(solids.x.solid_sky(((this.count * SPOTS + i) * FURTHER) % SKY, SKY)).slice().buffer);
      return { way: seen.subarray(0, 3), falls: seen.subarray(3) };
    });
    gl.bindFramebuffer(gl.FRAMEBUFFER, pass.frame);
    brush.clear();
    brush.view({ ...v, looks: nudged(v.looks, (2 * px[0]) / width, (2 * px[1]) / height, disc) }, solids, undefined, { frame: pass.frame, lies: [0, 0, width, height], sky });
    const [before, after] = this.count % 2 ? [sums[1], sums[0]] : sums;
    gl.disable(gl.SCISSOR_TEST);
    gl.disable(gl.DEPTH_TEST);
    gl.bindFramebuffer(gl.FRAMEBUFFER, after.frame);
    gl.viewport(0, 0, width, height);
    gl.useProgram(this.adds.program);
    gl.uniform1i(this.adds.before, 5);
    gl.bindTexture(gl.TEXTURE_2D, pass.texture);
    this.reads(before);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.count++;
  }

  reads({ texture }) {
    const { gl } = this.solids;
    gl.activeTexture(gl.TEXTURE5);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.activeTexture(gl.TEXTURE0);
  }

  /** How much of a view's picture the sum has, 0 to 1. */
  share(v) {
    return v === this.view ? Math.min(1, this.count / OVER) : 0;
  }

  /** Lays the sum over its view's part of the canvas, as much of it as its share. */
  lay(v) {
    const share = this.share(v);
    if (!share) return;
    const { gl, brush } = this.solids;
    const lies = brush.lies(v.box);
    gl.disable(gl.DEPTH_TEST);
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(...lies);
    gl.viewport(...lies);
    gl.enable(gl.BLEND);
    gl.blendColor(0, 0, 0, share);
    gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE_MINUS_CONSTANT_ALPHA);
    gl.useProgram(this.shows.program);
    gl.uniform1i(this.shows.before, 5);
    gl.uniform2i(this.shows.from, lies[0], lies[1]);
    gl.uniform1f(this.shows.all, 255 * this.count);
    this.reads(this.held.sums[this.count % 2]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.disable(gl.BLEND);
  }
}
