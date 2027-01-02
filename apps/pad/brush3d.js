// Paints the solids of the 3D views (solid.js): the programs, the buffers of each part's mesh and one view at a time on the
// canvas that all of them share. The module says what each place of a part looks like (`Host::looks`).

import { PICKED } from './blue.js';
import { Batch, CHOSEN, FALLEN, FOOT, LOOK, OWN, TINTED, TONE, UP } from './batch3d.js';
import { Ground, shadows } from './ground3d.js';
import { AWAY, IN_LIGHT, SHADED } from './lit3d.js';
import { Pace } from './pace3d.js';
import { CORNERS, PX, SHUT, SOFTLY, STANDS, Skies, after, back } from './sky3d.js';
import { standing } from './zerocross.js';

/** Floats after them all: the matrix from the model to clip space, and from there to the light's (`View::falls`); whether a section cuts the view open; how far aside a
 * shade falls for each mm of height, and whether there is a light; how wide and high the picture is, px; how wide the edges are, how strong those behind, and whether
 * the shade on the ground is seen; how much of the farthest is gone, and the three numbers that tell how far off a point is (`View::distance`). */
export const [MODEL, LIGHT, REST] = [16, 16, 15];
export const TAIL = MODEL + LIGHT + REST;
/** Where among the rest it stands how far aside a shade falls. */
export const ASIDE = 3;
/** The rest by name. */
export function says(looks) {
  const [above, outline, open, east, north, light, wide, high, line, behind, ground, fades, ...off] = looks.subarray(-REST);
  return { above, outline, open, east, north, light, wide, high, line, behind, ground, fades, off };
}
/** Whether a finger is the hand here: a phone or a tablet, which has little memory, a battery, and no fan. */
export const FINGER = globalThis.matchMedia?.('(pointer: coarse)').matches ?? false;
/** The longest side of a phone's screen, in points. */
const PHONE = 1024;
/** Texels each way of what the sun sees at its finest, and of what one spot of the sky sees; then of what it sees on this screen. With 2,048 for the sun a slanting edge was a stair of 1.5 px on a screen; on
 * a phone that is less than an eye tells, and a quarter of the memory. */
export const FINEST = 4096;
const SKY = 1024;
export const SEES = FINGER && Math.max(screen.width, screen.height) <= PHONE ? FINEST / 2 : FINEST;

/** A line of this width, px, or less is as thin as the screen has (`dress.rs`). */
const THIN = 0.5;

/** How much of a point in clip space is gone for how far off it is (`View::distance`): none at the solids' nearest corner. */
const OFF = `
uniform vec4 off;
out float keeps;
float gone(vec4 p) { return off.w * clamp(dot(vec3(p.zw, 1.0), off.xyz), 0.0, 1.0); }`;

/** What a command has in hand, towards us and away. */
const HELD = 'vec3(0.663, 0.761, 0.941), vec3(0.361, 0.51, 0.78)';
/** What is picked at rest: blue edges, so many px wide, and this much blue over its own colour, which is still told (V408). */
const [WIDE, TINT] = [2.5, 0.22];
/** How far what is seen through lies behind its plane, by its slope and in the graphics' steps of depth, where a solid face has 1 and 1: in one plane
 * with a solid one, as water let into a slab, the solid one shows, and not the two in turn. */
const FLUSH = [2, 2];
/** An edge is of the outline where a solid lies this much further away, of half the depth of all, or nothing: so far back a wide line is painted there,
 * and whatever lies near before it hides it. */
const FAR = 0.02;
/** How much darker a face is that sees nothing of the sky. */
const CLOSED = 0.25;
/** The same of the ground in soft light, where nothing else says how a solid stands on it. */
const SOFT = 0.45;
/** Spots of the sky in one picture: what is seen from each fills a quarter of one map. */
export const SPOTS = 4;
// A face is lit by how far it looks at us; where there is a light, of which `sees` is how fine, it is in shadow too, and in the shade of
// the whole sky (sky3d.js) or, with `sky`, of a few spots of it.
// `Batch.head` goes before it.
const faces = (sees, sky, whole, soft) => `
${sees || soft ? '' : OFF}${soft ? 'uniform mat4 falls;' : ''}${sees ? 'uniform mat4 falls;\nout vec3 inlight;\nout float sunny;\nout vec3 mirrors;\nflat out vec2 shine;' : ''}
${sky ? `uniform mat4 skies[${SPOTS}];\nout vec3 insky[${SPOTS}];\nout vec4 open;` : whole || soft ? CORNERS : ''}
uniform vec3 tone;
uniform float much;
layout(location=0) in vec3 at;
layout(location=1) in vec3 normal;
out float facing;
flat out vec4 lit;
flat out vec4 dark;
void main() {
  int colour = int(texelFetch(calls, spot(CALL), 0).y);
  vec4 more = texel(9);
  vec3 own = vec3(texel(8).w, more.xy);
  float cover = more.z;
  vec3 two[2] = vec3[](own, own * ${AWAY});
  if (colour == ${CHOSEN}) {
    two = vec3[](${HELD});
    cover = max(cover, 0.6);
  } else if (colour == ${TINTED}) {
    for (int i = 0; i < 2; i++) two[i] = mix(two[i], vec3(${PICKED.slice(0, 3)}), ${TINT});
    cover = max(cover, 0.3);
  } else if (colour == ${FALLEN}) {
    two = vec3[](tone, tone);
    cover = much;
  }
  lit = vec4(two[0] * cover, cover);
  dark = vec4(two[1] * cover, cover);
  facing = dot(normal, texel(4).xyz);
  if (colour < ${FALLEN}) {
    gl_Position = seen(at);
    ${sees || soft ? '' : 'keeps = 1.0 - gone(gl_Position);'}
    ${soft ? 'mat4 own = falls * mat4(texel(0), texel(1), texel(2), texel(3));\n    vec4 ownFar = falls * gl_Position;' : ''}
    ${sees ? LIT('own', 'falls', 'sunny', 'inlight', sees) + MIRRORS : ''}
    ${sky ? each((i) => LIT(`over${i}`, `skies[${i}]`, `open[${i}]`, `insky[${i}]`, SKY)) : whole || soft ? STANDS('ownFar.xyz / ownFar.w', 'own') : ''}
    return;
  }
  // Flat on the ground. Its depth is the point's height, and what is less than none is cut off: nothing below the ground leaves a shade on it.
  mat4 foot;
  for (int c = 0; c < 4; c++) foot[c] = vec4(texel(4 + c).w, texel(5 + c).xyz);
  gl_Position = foot * vec4(at, 1.0);
  gl_Position.z -= gl_Position.w;
  ${sees || soft ? '' : 'keeps = 1.0;'}
}`;
// The way to the light, in the part's own coordinates, stands in the matrix that takes them to what the light sees.
const each = (of) => Array.from({ length: SPOTS }, (_, i) => of(i)).join('\n    ');
// Where a point is looked up lies off its face by as many px of what the light sees, `wide` in all, as the filter reaches: more where the light grazes it.
const [NEAR, GRAZED] = ['0.25', '2.0'];
const LIT = (own, falls, faces, lies, wide) => `mat4 ${own} = ${falls} * mat4(texel(0), texel(1), texel(2), texel(3));
    ${faces} = -dot(normal, normalize(vec3(${own}[0].z, ${own}[1].z, ${own}[2].z)));
    vec4 ${own}Far = ${falls} * gl_Position;
    mat3 ${own}Way = mat3(${own});
    mat3 ${own}Row = transpose(${own}Way);
    float ${own}Off = 2.0 / (${wide}.0 * min(length(${own}Row[0]), length(${own}Row[1]))) * (${NEAR} + ${GRAZED} * sqrt(max(0.0, 1.0 - ${faces} * ${faces})));
    ${lies} = (${own}Far.xyz / ${own}Far.w + ${own}Way * normal * ${own}Off) * 0.5 + 0.5;`;
// What a face mirrors: how near to the light and how high the way goes there, and how straight it looks at us. The way up stands in the matrix to the ground.
const MIRRORS = `
    vec3 to = texel(4).xyz, up = normalize(vec3(texel(5).y, texel(6).y, texel(7).y)), back = reflect(-to, normal);
    mirrors = vec3(-dot(back, normalize(vec3(own[0].z, own[1].z, own[2].z))), dot(back, up), dot(to, normal));
    shine = colour == ${OWN} ? texel(10).xy : vec2(0.0);`;
/** What the light sees: how deep the nearest lies. What was moved past the ends of its depth stays at them. */
const CASTS = `
uniform mat4 falls;
layout(location=0) in vec3 at;
void main() {
  gl_Position = falls * seen(at);
  gl_Position.z = clamp(gl_Position.z, -gl_Position.w, gl_Position.w);
}`;
const NOTHING = `#version 300 es
void main() {}`;
const FRAGMENT = `#version 300 es
precision mediump float;
in float facing;
in float keeps;
flat in vec4 lit;
flat in vec4 dark;
out vec4 colour;
void main() { colour = mix(dark, lit, clamp(facing, 0.0, 1.0)) * keeps; }`;
// Four times the mean, as a face sees any spot of the whole ball with a quarter of its strength.
const CLOSES = `float shut = 0.0;
  ${each((i) => `shut += max(open[${i}], 0.0) * (1.0 - texture(heights, vec3((clamp(insky[${i}].xy, 0.001, 0.999) + vec2(${i % 2}, ${i >> 1})) * 0.5, insky[${i}].z)));`)}
  shut *= ${(4 / SPOTS).toFixed(4)};`;
// The same in a light: what it does not reach, or only grazes, has a share of its colour.
const SUNLIT = (sees, sky, whole) => `#version 300 es
precision mediump float;
uniform highp sampler2DShadow shadows;
uniform vec3 takes;
${sky ? 'uniform highp sampler2DShadow heights;\nin highp vec3 insky[4];\nin vec4 open;' : whole ? PX : ''}
in float facing;
in highp vec3 inlight;
in float sunny;
in vec3 mirrors;
flat in vec2 shine;
flat in vec4 lit;
flat in vec4 dark;
out vec4 colour;
${IN_LIGHT}
void main() {
  float reached = 0.0;
  // Sixteen px weighted as a smooth curve has them, so an edge is no stair. The graphics mix each two by two, so four looks do.
  vec2 px = inlight.xy * ${sees}.0 - 0.5, part = fract(px), rest = 1.0 - part;
  vec2 low = (rest * rest * rest + 4.0 + 3.0 * part * part * (part - 2.0)) / 6.0, high = 1.0 - low;
  vec2 first = floor(px) + 0.5 - 1.0 + (4.0 + 3.0 * part * part * (part - 2.0)) / (6.0 * low);
  vec2 last = floor(px) + 0.5 + 1.0 + part * part * part / (6.0 * high);
  for (int i = 0; i < 4; i++) {
    bvec2 far = bvec2(i & 1, i >> 1);
    vec2 much = mix(low, high, vec2(far));
    reached += much.x * much.y * texture(shadows, vec3(mix(first, last, vec2(far)) / ${sees}.0, inlight.z));
  }
  colour = in_light(lit, dark, facing, sunny, reached, takes, mirrors, shine);
  ${sky ? CLOSES : whole ? SHUT(NEAR, GRAZED) : 'float shut = 0.0;'}
  colour.rgb *= 1.0 - ${CLOSED} * takes * shut;
}`;
// An edge as thin as there is: its ends are read from the list of them all.
const EDGES = `
uniform highp sampler2D ends;${OFF}
void main() {
  gl_Position = seen(texelFetch(ends, spot(gl_VertexID), 0).xyz);
  keeps = 1.0 - gone(gl_Position);
}`;
// Lines that lie in the view already.
const PLAIN = `#version 300 es
layout(location=0) in vec3 at;
void main() { gl_Position = vec4(at, 1.0); }`;
// A face that lies in the model, as deep as its matrix says.
const LEVEL = `#version 300 es
layout(location=0) in vec3 at;
uniform mat4 clip;
void main() { gl_Position = clip * vec4(at, 1.0); }`;
// An edge wider than a px of the screen, which is all a line can be here: a strip between its two ends.
const strip = (more, first, [a, b], last, wide = 'px') => `${more}
uniform vec2 size;
uniform float px;
void main() {${first}
  vec4 a = ${a}, b = ${b};
  // What lies behind an eye in perspective is cut away.
  const float NEAR = 0.001;
  if (a.w < NEAR) a = mix(a, b, (NEAR - a.w) / (b.w - a.w));
  if (b.w < NEAR) b = mix(b, a, (NEAR - b.w) / (a.w - b.w));
  vec2 along = normalize((b.xy / b.w - a.xy / a.w) * size + 1e-6);
  vec2 aside = vec2(-along.y, along.x) * (float(corner & 1) * 2.0 - 1.0);
  bool end = corner > 1;
  gl_Position = end ? b : a;
  gl_Position.xy += (aside + along * (end ? 0.5 : -0.5)) * ${wide} / size * gl_Position.w;${last}
}`;
// That of a place, in two triangles.
const STRIP = strip(
  `\nuniform highp sampler2D ends;\nuniform float far;${OFF}`,
  `
  int corner = int[](0, 1, 2, 2, 1, 3)[gl_VertexID % 6], edge = gl_VertexID / 6 * 2;
  float away;
  vec3 from = texelFetch(ends, spot(edge), 0).xyz, to = texelFetch(ends, spot(edge + 1), 0).xyz;`,
  ['seen(from)', 'seen(to)'],
  '\n  keeps = 1.0 - away;\n  gl_Position.z = min(gl_Position.z + far * gl_Position.w, max(gl_Position.z, gl_Position.w));',
  '(px * (1.0 - 0.6 * (away = gone(end ? b : a))))',
);
// One that lies in the model as `DRAWN` does.
const LAID = strip(
  `#version 300 es
layout(location=0) in vec3 from;
layout(location=1) in vec3 to;
uniform mat4 clip;
uniform vec4 colour;
out vec4 ink;
out vec2 deep;`,
  '\n  int corner = gl_VertexID;',
  ['clip * vec4(from, 1.0)', 'clip * vec4(to, 1.0)'],
  '\n  deep = gl_Position.zw;\n  ink = colour;\n  gl_Position.z = 0.0;',
);
// A line that is drawn in the model may lie before or behind all of the solids: it stays at the end of their depth then,
// just before where there is nothing, or it would not be nearer than that. Where a section cuts the view `open`, what is before it is cut away.
const DRAWN = `#version 300 es
layout(location=0) in vec3 at;
layout(location=1) in vec4 colour;
uniform mat4 clip;
out vec4 ink;
out vec2 deep;
void main() { vec4 p = clip * vec4(at, 1.0); deep = p.zw; ink = colour; gl_Position = vec4(p.xy, 0.0, p.w); }`;
const DEEP = `#version 300 es
precision highp float;
uniform float open;
in vec4 ink;
in vec2 deep;
out vec4 colour;
void main() { float at = deep.x / deep.y * 0.5 + 0.5; if (at < -0.00001 && open > 0.0) discard; gl_FragDepth = clamp(at, 0.0, 0.999999); colour = vec4(ink.rgb * ink.a, ink.a); }`;
const FLAT = `#version 300 es
precision mediump float;
uniform vec4 ink;
out vec4 colour;
void main() { colour = ink; }`;
// The ink of an edge, the less of it the farther off it is.
const FADED = `#version 300 es
precision mediump float;
uniform vec4 ink;
in float keeps;
out vec4 colour;
void main() { colour = ink * keeps; }`;
const INK = [0.118, 0.125, 0.149, 1];
/** Of the cross at 0,0,0 (`--mark-red`). */
const RED = [0.769, 0.251, 0.122, 1];
/** The line round a picture of its own format: ink, half seen through. */
const FRAME = [0.059, 0.0625, 0.0745, 0.5];
/** Two triangles over all of the ground, 1 km each way. */
const PLAIN_GROUND = new Float32Array([[-1, -1], [1, -1], [-1, 1], [-1, 1], [1, -1], [1, 1]].flatMap(([x, y]) => [x * 1e6, y * 1e6, 0]));
/** So much of a colour, as the canvas takes it. */
const thin = ([r, g, b], cover) => [r * cover, g * cover, b * cover, cover];

/** Has a place (`looks`) stand `by` further in the model, which `clip` shows; its shade falls so far `aside` for each mm up. */
function move(look, clip, by, [east, north]) {
  const high = look[FOOT + 14];
  const ways = [[0, by], [FOOT, [by[0] - by[2] * east, by[1] - by[2] * north, 0]]];
  for (const [at, [x, y, z]] of ways) for (let i = 0; i < 4; i++) look[at + 12 + i] += clip[i] * x + clip[4 + i] * y + clip[8 + i] * z;
  look[FOOT + 14] = high + by[2] * UP;
}

/** Gives a matrix another depth: so much of its own, and so much of what all else is divided by. */
function deepen(matrix, own, all) {
  for (let k = 2; k < 16; k += 4) matrix[k] = own * matrix[k] + all * matrix[k + 1];
  return matrix;
}
/** The same matrix with another depth. */
const deeper = (matrix, own, all) => deepen(matrix.slice(), own, all);

/** Gives a matrix room before and behind: the depths of a view end where the solids do that stand in it, and what is moved
 * beyond them would be cut off. Where a section cuts it `open` it begins there all the same. */
function roomy(matrix, open) {
  return deepen(matrix, 0.1, -0.9 * open);
}

export class Brush {
  constructor(canvas) {
    this.canvas = canvas;
    this.gl = null; // once 3D was opened
    this.batch = null; // the meshes of the parts, and the calls that paint them
    this.sees = {}; // what the light and a spot of the sky see
    this.onto = null; // the frame that a view is painted into: the canvas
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
    this.made = made;
    this.batch = new Batch(gl);
    this.sees = {};
    this.casts = null;
    const lists = ['looks', 'calls', 'call'];
    this.at = made(this.batch.head() + faces(0), FRAGMENT, [...lists, 'tone', 'much', 'off']);
    this.softer = this.shaded = this.adding = null;
    this.lights = new Map(); // made with the first light, and with the first picture that grows finer
    this.thin = made(this.batch.head() + EDGES, FADED, [...lists, 'ends', 'ink', 'off']);
    this.strip = made(this.batch.head() + STRIP, FADED, [...lists, 'ends', 'size', 'px', 'far', 'ink', 'off']);
    this.plain = made(PLAIN, FLAT, ['ink']);
    this.flat = made(LEVEL, FLAT, ['clip', 'ink']);
    this.pens = made(DRAWN, DEEP, ['clip', 'open']);
    this.laid = made(LAID, DEEP, ['clip', 'open', 'size', 'px', 'colour']);
    this.strewn = { strips: gl.createVertexArray(), ends: gl.createBuffer() };
    gl.bindVertexArray(this.strewn.strips);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.strewn.ends);
    this.pairs();
    this.pace = new Pace(gl, FINGER);
    this.ground = new Ground(this);
    this.skies = new Skies(this);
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
    this.plot = this.corners(PLAIN_GROUND);
    this.cuts = new Map(); // where each section in sight cuts the solids: its faces and what is drawn on them
    this.cutting = () => ({ faces: this.corners(), count: 0, pen: pen() });
    gl.bindVertexArray(null);
    // Faces lie a hair behind their edges, so an edge is never half hidden by its own face.
    gl.polygonOffset(1, 1);
  }

  /** The places as they stand in `looks`, with those that `went` where they are on their way to, and `clip`, what shows the model there. */
  going(rows, looks, went, aside, open) {
    const clip = this.seen({ looks });
    if (!went.length) return { placed: [...this.placed(rows, looks)], clip };
    const placed = [...this.placed(rows, looks.slice())]; // one copy of them all, changed where they lie
    const goes = Map.groupBy(went, (s) => `${s.part} ${s.place}`);
    for (const p of [...placed]) {
      for (const s of goes.get(`${p.row.id} ${p.place}`) ?? []) {
        if (s.copy) placed.push({ ...p, look: p.look.slice(), went: s });
        else p.went = s;
      }
    }
    for (const p of placed) {
      if (p.went) move(p.look, clip, p.went.by, aside);
      roomy(p.look, open);
    }
    return { placed, clip: roomy(clip.slice(), open) };
  }

  /** The program for soft light, which comes from above, in the shade of `skies` where there is one. */
  softly(skies, falls, clip) {
    const { gl, batch } = this;
    const lists = ['looks', 'calls', 'call', 'falls', 'skies', 'heights', 'home', 'ways', 'takes'];
    const lit = (this[skies ? 'shaded' : 'softer'] ??= this.made(batch.head() + faces(0, null, false, true), SOFTLY(skies, SHUT(NEAR, GRAZED, true)), lists));
    gl.useProgram(lit.program);
    gl.uniformMatrix4fv(lit.falls, false, falls);
    if (skies) this.skies.reads(lit, skies, falls, clip, 6);
    else gl.uniformMatrix4fv(lit.home, false, back(after(falls, clip)));
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.onto); // that shade was made elsewhere
    return lit;
  }

  /** What the light sees of the places in hand, `falls` the matrix to it: the faces painted after it are in its shadow; and with a `sky`, spots of it, in
   * the shade of those too, else in that of `skies`, all of it, where there is one. The program for them; `sees` is how many texels each way the light's map has. */
  shadows(falls, runs, sky, skies, clip, sees) {
    const { gl, batch } = this;
    const lists = ['looks', 'calls', 'call', 'falls', 'shadows', 'skies', 'heights'];
    const kind = `${sky ? 'fine' : skies ? 'sunlit' : 'plainly'} ${sees}`;
    if (!this.lights.has(kind)) this.lights.set(kind, this.made(batch.head() + faces(sees, sky, skies), SUNLIT(sees, sky, skies), [...lists, 'home', 'ways', 'takes']));
    const lit = this.lights.get(kind);
    const see = (map, unit, name, falls, wide) => {
      const across = falls.length > 1 ? 2 : 1;
      const seen = (this.sees[`${map} ${wide}`] ??= this.deep(across * wide, across * wide, gl.DEPTH_COMPONENT16));
      this.casting(seen, runs, falls, wide, across);
      gl.useProgram(lit.program);
      gl.uniformMatrix4fv(lit[name], false, falls.flatMap((matrix) => [...matrix]));
      gl.uniform1i(lit[map], unit);
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, seen.texture);
      gl.activeTexture(gl.TEXTURE0);
    };
    see('shadows', 4, 'falls', [falls], sees);
    if (sky) see('heights', 6, 'skies', sky.map((spot) => spot.falls), SKY);
    else if (skies) this.skies.reads(lit, skies, falls, clip, 6);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.onto);
    return lit;
  }

  /** Frees what a light and the sky see but for these, by their names, and what the window's own views read. */
  forgets(but) {
    for (const [name, map] of Object.entries(this.sees)) {
      if (but.includes(name) || name === `shadows ${SEES}`) continue;
      this.gl.deleteTexture(map.texture);
      this.gl.deleteFramebuffer(map.frame);
      delete this.sees[name];
    }
  }

  /** Paints how deep the nearest of `runs` lies into the map of `frame`, once for each matrix of `falls`: squares of `wide` texels, so many `across`. */
  casting({ frame }, runs, falls, wide, across) {
    const { gl, batch } = this;
    this.casts ??= this.made(batch.head() + CASTS, NOTHING, ['looks', 'calls', 'call', 'falls']);
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
    gl.disable(gl.SCISSOR_TEST);
    gl.enable(gl.DEPTH_TEST);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(2, 2);
    const paint = batch.ready(this.casts, runs, gl.TRIANGLES);
    falls.forEach((matrix, i) => {
      gl.viewport((i % across) * wide, Math.floor(i / across) * wide, wide, wide);
      gl.uniformMatrix4fv(this.casts.falls, false, matrix);
      paint();
    });
    gl.polygonOffset(1, 1);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    gl.disable(gl.DEPTH_TEST);
  }

  /** What a light sees: how deep the nearest lies. */
  deep(wide, high, kept) {
    const { gl } = this;
    const [texture, frame] = [gl.createTexture(), gl.createFramebuffer()];
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 1, kept, wide, high);
    for (const [name, value] of [['MIN_FILTER', 'LINEAR'], ['MAG_FILTER', 'LINEAR'], ['WRAP_S', 'CLAMP_TO_EDGE'], ['WRAP_T', 'CLAMP_TO_EDGE'], ['COMPARE_MODE', 'COMPARE_REF_TO_TEXTURE'], ['COMPARE_FUNC', 'LEQUAL']]) {
      gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl[value]);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, texture, 0);
    return { texture, frame };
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
    return looks.length ? looks.subarray(-MODEL - LIGHT - REST, -LIGHT - REST) : null;
  }

  /** Each place of each part that has a solid: its mesh and what to paint it with in one view. */
  *placed(rows, looks) {
    let look = 0;
    for (const row of rows) {
      const mesh = this.batch.meshes.get(row.id);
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

  /** What is drawn on the views of the building changed, or the solids: for the `nth` time. */
  redrawn() {
    this.nth = (this.nth ?? 0) + 1;
    if (!this.drawn) return;
    for (const { pen } of this.cuts.values()) pen.ends = null;
    this.drawn.ends = this.loose.ends = null;
  }

  /** Where the box of a view lies on the canvas, px of it from the left and the bottom, as the graphics count, then how wide and high. */
  lies([x, y, w, h], dpr = this.canvas.width / this.canvas.clientWidth) {
    const [left, right] = [x, x + w].map((n) => Math.round(n * dpr));
    const [top, bottom] = [y, y + h].map((n) => Math.round(n * dpr));
    return [left, this.canvas.height - bottom, right - left, bottom - top];
  }

  /** Paints one view of `Solids` into its part of the canvas: its `rows`, with those marked that are picked. `dpr` is how many px of the
   * canvas one px of the box has; `bare`, for a picture, leaves the origin's mark out. With `into`, a view with a light goes to the part `lies` of a `frame`,
   * in the shade of spots of the `sky` (`skiesOf`), where the light's map has `sees` texels each way. */
  view(v, solids, dpr = this.canvas.width / this.canvas.clientWidth, into = null) {
    const { gl, at, batch } = this;
    const { box, looks, dress, cut, inked } = v; // `inked`: its drawing lies over the picture and has the lines
    const { rows, lit: chosen, looked, picked, works, figures, section, sight, grid, bare, covered } = solids;
    const [, , w, h] = box;
    const lies = into?.lies ?? this.lies(box, dpr);
    this.onto = into?.frame ?? null;
    const went = [...(grid?.went() ?? []), ...sight.marks.went()];
    const { above, outline, open, east, north, light, wide, high, line, behind, ground, fades, off: [deep, far, more] } = says(looks);
    let falls = looks.subarray(-LIGHT - REST, -REST);
    const { placed, clip } = this.going(rows, looks, went, [east, north], open);
    // Where something is on its way the depths have room before and behind (`roomy`).
    const off = went.length ? [10 * deep, far + 9 * open * deep, more, fades] : [deep, far, more, fades];
    const wires = behind === 1; // no face hides an edge, so all are as strong
    const whole = bare || this.pace.whole;
    const shade = ground && this.ground.made(v, solids, went, whole);
    // A machine that is too slow to look this shade up in every frame paints it only for a picture that is kept.
    const skies = (light || above) && !into?.sky && (whole || this.pace.reads) && this.skies.made(v, solids, went);
    if (went.length) {
      falls = falls.map((n, i) => (i >> 2 === 2 ? n * 10 : i >> 2 === 3 ? n + 9 * open * falls[i - 4] : n)); // from those depths
    }
    batch.stand(placed);
    gl.disable(gl.DEPTH_TEST);
    const casts = batch.runs('indices', (p) => p.look[TONE + 4], (_, all) => [[0, all, FALLEN]]); // through the others light goes
    const { much, tone, takes } = shadows(dress);
    const lit = light ? this.shadows(falls, casts, into?.sky, skies, clip, into?.sees ?? SEES) : above ? this.softly(skies, falls, clip) : at;
    if (light || above) {
      gl.useProgram(lit.program);
      gl.uniform3fv(lit.takes, takes);
    }
    for (const one of [at, this.thin, this.strip]) {
      gl.useProgram(one.program);
      gl.uniform4f(one.off, ...off);
    }
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(...lies);
    gl.viewport(...lies);
    // Laid on nothing, one shadow over another is as dark as one.
    if (light && ground) {
      gl.useProgram(at.program);
      gl.uniform3fv(at.tone, tone);
      gl.uniform1f(at.much, SHADED * much);
      batch.paint(at, casts, gl.TRIANGLES);
    }
    if (shade) this.ground.lay(shade, clip, much * (light ? CLOSED : SOFT), tone);
    // The ground before a section is cut away as all else there: what would lie before the picture is all that is kept of it here, and wiped out.
    if (open && ground) this.level(this.plot, 6, deeper(clip, -1e-4, -1 - 1e-4), [0, 0, 0, 0]);
    gl.enable(gl.DEPTH_TEST);
    const cover = (p) => p.look[TONE + 3];
    // The whole solid is marked, not the face that was pressed (V408); a click at once, before the session has it.
    const marks = [...chosen, ...looked, ...(works || !picked ? [] : [picked])];
    const marked = ({ row, place }) => marks.some((s) => s.part === row.id && (s.place ?? place) === place);
    const cuts = (p, all) => [[0, all, p.went || (works && marked(p)) ? CHOSEN : marked(p) ? TINTED : OWN]];
    const faces = (takes) => batch.paint(lit, batch.runs('indices', takes, cuts), gl.TRIANGLES);
    // The solid ones, then what is seen through over them, which hides nothing yet; then how deep what hides edges lies.
    gl.enable(gl.POLYGON_OFFSET_FILL);
    faces((p) => cover(p) === 1);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.depthMask(false);
    gl.polygonOffset(...FLUSH);
    faces((p) => cover(p) < 1 && (cover(p) || !wires || marked(p) || p.went));
    gl.polygonOffset(1, 1);
    gl.depthMask(true);
    gl.colorMask(false, false, false, false);
    if (!wires || outline) faces((p) => cover(p) < 1 && p.look[TONE + 4]);
    gl.colorMask(true, true, true, true);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    if (behind && !wires) {
      gl.depthFunc(gl.GREATER);
      gl.depthMask(false);
      this.edges(0, thin(INK, behind), lies);
      gl.depthMask(true);
      gl.depthFunc(gl.LESS);
    }
    const all = Boolean(dress?.figures);
    if (!inked) this.lines(all ? this.drawn : this.loose, () => figures(all), clip, open);
    this.laying(grid?.lines() ?? [], clip, dpr, lies, open);
    if (!fades) gl.disable(gl.BLEND);
    if (wires) gl.disable(gl.DEPTH_TEST);
    if (line) this.edges(line > THIN || (bare && dpr > 1) ? line * dpr : 0, INK, lies); // in a large picture the thinnest is as thin as on a fine screen
    gl.enable(gl.DEPTH_TEST);
    if (outline && !inked) this.edges(Math.max(1, outline * dpr), INK, lies, () => true, FAR);
    gl.disable(gl.BLEND);
    if (covered || wires) gl.disable(gl.DEPTH_TEST); // what Tab took behind a face is seen all the same
    gl.useProgram(this.strip.program);
    gl.uniform4f(this.strip.off, 0, 0, 0, 0); // a mark is as strong wherever it is
    if (marks.length && !works) this.edges(WIDE * dpr, PICKED, lies, (p) => !p.went && marked(p));
    gl.enable(gl.DEPTH_TEST);
    const cross = clip && !bare && standing(clip, [w, h], open);
    if (cross) {
      gl.useProgram(this.plain.program);
      gl.uniform4fv(this.plain.ink, RED);
      gl.bindVertexArray(this.cross.lines);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.cross.ends);
      gl.bufferData(gl.ARRAY_BUFFER, cross, gl.DYNAMIC_DRAW);
      gl.drawArrays(gl.TRIANGLES, 0, cross.length / 3);
    }
    if (open && cut) this.opened(cut, section, clip, inked);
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

  /** A list of corners in the model, x, y and z each, of triangles that `level` paints. */
  corners(data = null) {
    const { gl } = this;
    const faces = { list: gl.createVertexArray(), data: gl.createBuffer() };
    gl.bindVertexArray(faces.list);
    gl.bindBuffer(gl.ARRAY_BUFFER, faces.data);
    if (data) gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    return faces;
  }

  /** Paints so many of them in one colour, over all that is there. */
  level(faces, count, clip, ink) {
    const { gl, flat } = this;
    gl.disable(gl.DEPTH_TEST);
    gl.useProgram(flat.program);
    gl.uniformMatrix4fv(flat.clip, false, clip);
    gl.uniform4fv(flat.ink, ink);
    gl.bindVertexArray(faces.list);
    gl.drawArrays(gl.TRIANGLES, 0, count);
  }

  /** Where a section cuts the view open: its faces, as white as its drawing, and on them what is drawn there, unless the drawing itself has it
   * `inked` over the picture. All that is left lies behind them. */
  opened(id, section, clip, inked) {
    const { gl } = this;
    let cut = this.cuts.get(id);
    if (!cut) this.cuts.set(id, (cut = this.cutting()));
    if (cut.pen.ends === null) {
      const data = section(id);
      const count = data.length ? new DataView(data.buffer).getUint32(0, true) : 0;
      cut.count = count;
      cut.lines = data.subarray(4 + count * 12);
      gl.bindBuffer(gl.ARRAY_BUFFER, cut.faces.data);
      gl.bufferData(gl.ARRAY_BUFFER, data.subarray(4, 4 + count * 12), gl.STATIC_DRAW);
    }
    this.level(cut.faces, cut.count, deeper(clip, 0, 0), [1, 1, 1, 1]);
    if (!inked) {
      gl.enable(gl.BLEND);
      this.lines(cut.pen, () => cut.lines, clip, 0);
      gl.disable(gl.BLEND);
    }
    gl.enable(gl.DEPTH_TEST);
  }

  /** Areas and lines in the model (`figures::Painted::bytes`): what is drawn on the views of the building, or what makes no solid. `read`
   * gives them where they changed. */
  lines(drawn, read, clip, open) {
    const { gl } = this;
    gl.bindVertexArray(drawn.lines);
    if (drawn.ends === null) {
      const all = read();
      const number = (i) => new DataView(all.buffer, all.byteOffset).getUint32(4 * i, true);
      drawn.areas = all?.length ? Array.from({ length: number(0) }, (_, i) => number(1 + i)) : [];
      const ends = all?.subarray(4 * (1 + drawn.areas.length)) ?? new Uint8Array();
      gl.bindBuffer(gl.ARRAY_BUFFER, drawn.held);
      gl.bufferData(gl.ARRAY_BUFFER, ends, gl.STATIC_DRAW);
      drawn.ends = ends.length / 16 - drawn.areas.reduce((sum, n) => sum + n, 0);
    }
    gl.useProgram(this.pens.program);
    gl.uniformMatrix4fv(this.pens.clip, false, clip);
    gl.uniform1f(this.pens.open, open);
    let from = 0;
    // The areas of one plane lie on each other as they are drawn. Then they are as deep as a hair behind it, so that they hide what is
    // farther and no line that lies on them.
    for (const count of drawn.areas) {
      gl.depthMask(false);
      gl.drawArrays(gl.TRIANGLES, from, count);
      gl.depthMask(true);
      gl.colorMask(false, false, false, false);
      gl.uniformMatrix4fv(this.pens.clip, false, deeper(clip, 1, 2e-6));
      gl.drawArrays(gl.TRIANGLES, from, count);
      gl.uniformMatrix4fv(this.pens.clip, false, clip);
      gl.colorMask(true, true, true, true);
      from += count;
    }
    gl.drawArrays(gl.LINES, from, drawn.ends);
  }

  /** Lines on the ground that stand out: `ends`, x, y, z each, `px` wide in the colour `ink`. The solids hide what is behind them. */
  laying(lines, clip, dpr, [, , width, height], open) {
    const { gl, laid, strewn } = this;
    if (!lines.length) return;
    gl.useProgram(laid.program);
    gl.uniformMatrix4fv(laid.clip, false, clip);
    gl.uniform1f(laid.open, open);
    gl.uniform2f(laid.size, width, height);
    gl.bindVertexArray(strewn.strips);
    gl.bindBuffer(gl.ARRAY_BUFFER, strewn.ends);
    for (const { ends, px, ink } of lines) {
      gl.uniform1f(laid.px, px * dpr);
      gl.uniform4fv(laid.colour, ink);
      gl.bufferData(gl.ARRAY_BUFFER, ends, gl.DYNAMIC_DRAW);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, ends.length / 6);
    }
  }

  /** The edges of each place that `takes` names, in one colour, `px` of the screen wide; 0 is as thin as there is. */
  edges(px, ink, [, , width, height], takes = () => true, far = 0) {
    const { gl, batch, strip } = this;
    const at = px ? strip : this.thin;
    gl.useProgram(at.program);
    gl.uniform4fv(at.ink, ink);
    if (px) {
      gl.uniform2f(strip.size, width, height);
      gl.uniform1f(strip.px, px);
      gl.uniform1f(strip.far, far);
    }
    const runs = batch.runs('ends', takes, (_, all) => [[0, all, OWN]]);
    batch.paint(at, runs, px ? gl.TRIANGLES : gl.LINES, px ? 3 : 1);
  }
}
