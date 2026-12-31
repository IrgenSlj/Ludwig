// Paints the solids of the 3D views (solid.js): the programs, the buffers of each part's mesh and one view at a time on the
// canvas that all of them share. The module says what each place of a part looks like (`Host::looks`).

import { Batch, CHOSEN, FALLEN, FEET, LOOK, OWN, SHADE as SHADED, TINTED, TONE } from './batch3d.js';
import { standing } from './zerocross.js';

export const FOOT = 19;
/** Floats after them all: the matrix from the model to clip space, and from there to the light's (`View::falls`); whether a section cuts the view open; how far aside a
 * shade falls for each mm of height, and whether there is a light; how wide and high the picture is, px; how wide the edges are, how strong those behind, and whether
 * the shade on the ground is seen. */
export const [MODEL, LIGHT, REST] = [16, 16, 9];
export const TAIL = MODEL + LIGHT + REST;
/** What a mm of height counts in the depth of a shade on the ground (`view::UP`). */
export const UP = 1e-6;
/** Texels each way of what the light sees. */
const SEES = 2048;

/** The colour of a shade on the ground. */
const GROUND = 'vec3(0.11, 0.106, 0.098)';
/** A face that looks away has this share of its colour. */
const AWAY = 'vec3(0.7308, 0.7175, 0.676)';
/** What a command has in hand, towards us and away. */
const HELD = 'vec3(0.663, 0.761, 0.941), vec3(0.361, 0.51, 0.78)';
/** What is picked at rest: blue edges, so many px wide, and this much blue over its own colour, which is still told (V408). */
const [PICKED, WIDE, TINT] = [[0.12, 0.36, 0.86, 1], 2.5, 0.22];
/** How much darker a face is that sees nothing of the sky. */
const CLOSED = 0.25;
/** Spots of the sky in one picture: what is seen from each fills a quarter of one map. */
export const SPOTS = 4;
// A face is lit by how far it looks at us; where there is a light, `lights` has it in shadow too, and `sky` in the shade of a spot of the sky.
// `Batch.head` goes before it.
const faces = (lights, sky) => `
${lights ? 'uniform mat4 falls;\nout vec3 inlight;\nout float sunny;\nout vec3 mirrors;\nflat out vec2 shine;' : ''}
${sky ? `uniform mat4 skies[${SPOTS}];\nout vec3 insky[${SPOTS}];\nout vec4 open;` : ''}
layout(location=0) in vec3 at;
layout(location=1) in vec3 normal;
out float facing;
flat out vec4 lit;
flat out vec4 dark;
void main() {
  int colour = int(texelFetch(calls, spot(CALL), 0).y);
  vec4 more = texel(9);
  vec3 tone = vec3(texel(8).w, more.xy);
  float much = more.z;
  vec3 two[2] = vec3[](tone, tone * ${AWAY});
  if (colour == ${CHOSEN}) {
    two = vec3[](${HELD});
    much = max(much, 0.6);
  } else if (colour == ${TINTED}) {
    for (int i = 0; i < 2; i++) two[i] = mix(two[i], vec3(${PICKED.slice(0, 3)}), ${TINT});
    much = max(much, 0.3);
  } else if (colour == ${FEET}) {
    two = vec3[](vec3(1.0), vec3(1.0));
    much = 1.0;
  } else if (colour >= ${FALLEN}) {
    two = vec3[](${GROUND}, ${GROUND});
    if (colour == ${FALLEN}) much = 0.3;
  }
  lit = vec4(two[0] * much, much);
  dark = vec4(two[1] * much, much);
  facing = dot(normal, texel(4).xyz);
  if (colour < ${FEET}) {
    gl_Position = seen(at);
    ${lights ? LIT('own', 'falls', 'sunny', 'inlight') + MIRRORS : ''}
    ${sky ? each((i) => LIT(`over${i}`, `skies[${i}]`, `open[${i}]`, `insky[${i}]`)) : ''}
    return;
  }
  // Flat on the ground, and as deep as nothing: only where it falls counts.
  mat4 foot;
  for (int c = 0; c < 4; c++) foot[c] = vec4(texel(4 + c).w, texel(5 + c).xyz);
  gl_Position = foot * vec4(at, 1.0);
  // A light throws no shadow of what lies below the ground.
  gl_Position.z = colour == ${FEET} ? 0.0 : gl_Position.z - gl_Position.w;
}`;
// The way to the light, in the part's own coordinates, stands in the matrix that takes them to what the light sees.
const each = (of) => Array.from({ length: SPOTS }, (_, i) => of(i)).join('\n    ');
const LIT = (own, falls, faces, lies) => `mat4 ${own} = ${falls} * mat4(texel(0), texel(1), texel(2), texel(3));
    ${faces} = -dot(normal, normalize(vec3(${own}[0].z, ${own}[1].z, ${own}[2].z)));
    vec4 ${own}Far = ${falls} * gl_Position;
    ${lies} = ${own}Far.xyz / ${own}Far.w * 0.5 + 0.5;`;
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
flat in vec4 lit;
flat in vec4 dark;
out vec4 colour;
void main() { colour = mix(dark, lit, clamp(facing, 0.0, 1.0)); }`;
// Four times the mean, as a face sees any spot of the whole ball with a quarter of its strength.
const CLOSES = `float shut = 0.0;
  ${each((i) => `shut += max(open[${i}], 0.0) * (1.0 - texture(heights, vec3((clamp(insky[${i}].xy, 0.001, 0.999) + vec2(${i % 2}, ${i >> 1})) * 0.5, insky[${i}].z - 0.0008)));`)}
  colour.rgb *= 1.0 - ${((4 * CLOSED) / SPOTS).toFixed(4)} * shut;`;
// The same in a light: what it does not reach, or only grazes, has a share of its colour.
const SUNLIT = (sky) => `#version 300 es
precision mediump float;
uniform highp sampler2DShadow shadows;
${sky ? 'uniform highp sampler2DShadow heights;\nin highp vec3 insky[4];\nin vec4 open;' : ''}
in float facing;
in highp vec3 inlight;
in float sunny;
in vec3 mirrors;
flat in vec2 shine;
flat in vec4 lit;
flat in vec4 dark;
out vec4 colour;
void main() {
  float reached = 0.0;
  for (int i = 0; i < 4; i++) reached += texture(shadows, inlight + vec3(vec2(i & 1, i >> 1) - 0.5, 0.0) * vec3(${1 / SEES}, ${1 / SEES}, 0.0) - vec3(0.0, 0.0, 0.0004)) * 0.25;
  reached *= smoothstep(0.0, 0.15, sunny) * mix(0.6, 1.0, clamp(sunny, 0.0, 1.0));
  colour = mix(dark, lit, mix(0.6, 1.0, clamp(facing, 0.0, 1.0)));
  colour.rgb *= mix(0.7, 1.0, reached);
  if (shine.x + shine.y > 0.0) {
    // Of what is matt nothing is mirrored. A metal mirrors all in its own colour; another thing a little of the white light, and more where it is seen aslant.
    float wide = mix(0.7, 0.08, shine.x), slant = 1.0 - clamp(mirrors.z, 0.0, 1.0);
    float around = mix(0.72, 1.1, smoothstep(-wide, wide, mirrors.y)); // the ground is as light as paper
    float spark = pow(clamp(mirrors.x, 0.0, 1.0), exp2(1.0 + 7.0 * shine.x)) * shine.x * reached;
    float much = shine.x * mix(0.05, 1.0, slant * slant * slant * slant * slant);
    vec3 metal = lit.rgb * (around * mix(0.8, 1.0, reached) + spark) + 0.3 * spark * lit.a;
    vec3 other = mix(colour.rgb, vec3(around * lit.a), 0.6 * much) + 0.5 * spark * lit.a;
    colour.rgb = min(mix(other, mix(colour.rgb, metal, 0.35 + 0.65 * shine.x), shine.y), vec3(lit.a));
  }
  ${sky ? CLOSES : ''}
}`;
// An edge as thin as there is: its ends are read from the list of them all.
const EDGES = `
uniform highp sampler2D ends;
void main() { gl_Position = seen(texelFetch(ends, spot(gl_VertexID), 0).xyz); }`;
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
const strip = (more, first, [a, b], last) => `${more}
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
  gl_Position.xy += (aside + along * (end ? 0.5 : -0.5)) * px / size * gl_Position.w;${last}
}`;
// That of a place, in two triangles.
const STRIP = strip(
  '\nuniform highp sampler2D ends;',
  `
  int corner = int[](0, 1, 2, 2, 1, 3)[gl_VertexID % 6], edge = gl_VertexID / 6 * 2;
  vec3 from = texelFetch(ends, spot(edge), 0).xyz, to = texelFetch(ends, spot(edge + 1), 0).xyz;`,
  ['seen(from)', 'seen(to)'],
  '',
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
// The shade the solids cast on the ground (M2): their feet, painted flat into a texture, then softly into another one, which is
// laid behind them. Both have half the window's px: the forty looks at the feet for every whole px were most of a picture's time.
export const WINDOW = `#version 300 es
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
  colour = vec4(${GROUND} * a, a);
}`;
const INK = [0.118, 0.125, 0.149, 1];
/** Of the cross at 0,0,0 (`--mark-red`). */
const RED = [0.769, 0.251, 0.122, 1];
/** The line round a picture of its own format: ink, half seen through. */
const FRAME = [0.059, 0.0625, 0.0745, 0.5];
/** Two triangles over all of the ground, 1 km each way. */
const PLAIN_GROUND = new Float32Array([[-1, -1], [1, -1], [-1, 1], [-1, 1], [1, -1], [1, 1]].flatMap(([x, y]) => [x * 1e6, y * 1e6, 0]));
/** So much of a colour, as the canvas takes it. */
const thin = ([r, g, b], cover) => [r * cover, g * cover, b * cover, cover];

/** What to paint a place with (`looks`) when it stands `by` further in the model, which `clip` shows; its shade falls so far `aside` for each mm up. */
function moved(look, clip, by, [east, north]) {
  const now = look.slice();
  const ways = [[0, by], [FOOT, [by[0] - by[2] * east, by[1] - by[2] * north, 0]]];
  for (const [at, [x, y, z]] of ways) for (let i = 0; i < 4; i++) now[at + 12 + i] += clip[i] * x + clip[4 + i] * y + clip[8 + i] * z;
  now[FOOT + 14] = look[FOOT + 14] + by[2] * UP; // read in a light alone
  return now;
}

/** Has the ground under a place, in its `look`, lie `by` further aside for each mm of its height, east and north, as `clip` shows it. */
export function leaned(look, clip, by, at = 0) {
  for (let c = at + FOOT; c < at + FOOT + 16; c += 4) {
    const high = look[c + 2] / UP;
    for (const i of [0, 1, 3]) look[c + i] -= (clip[i] * by[0] + clip[4 + i] * by[1]) * high;
  }
}

/** The same matrix with another depth: so much of its own, and so much of what all else is divided by. */
function deeper(matrix, own, all) {
  const now = matrix.slice();
  for (const k of [2, 6, 10, 14]) now[k] = own * now[k] + all * now[k + 1];
  return now;
}

/** The same matrix with room before and behind: the depths of a view end where the solids do that stand in it, and what is moved
 * beyond them would be cut off. Where a section cuts it `open` it begins there all the same. */
function roomy(matrix, open) {
  return deeper(matrix, 0.1, -0.9 * open);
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
    this.at = made(this.batch.head() + faces(false), FRAGMENT, lists);
    this.sunlit = this.fine = null; // made with the first light, and with the first picture that grows finer
    this.thin = made(this.batch.head() + EDGES, FLAT, [...lists, 'ends', 'ink']);
    this.strip = made(this.batch.head() + STRIP, FLAT, [...lists, 'ends', 'size', 'px', 'ink']);
    this.plain = made(PLAIN, FLAT, ['ink']);
    this.flat = made(LEVEL, FLAT, ['clip', 'ink']);
    this.pens = made(DRAWN, DEEP, ['clip', 'open']);
    this.laid = made(LAID, DEEP, ['clip', 'open', 'size', 'px', 'colour']);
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
    this.plot = this.corners(PLAIN_GROUND);
    this.cuts = new Map(); // where each section in sight cuts the solids: its faces and what is drawn on them
    this.cutting = () => ({ faces: this.corners(), count: 0, pen: pen() });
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

  /** What the light sees of the places in hand, `falls` the matrix to it: the faces painted after it are in its shadow; and with a `sky`, spots of it, in
   * the shade of those too. The program for them. */
  shadows(falls, runs, sky) {
    const { gl, batch } = this;
    const lists = ['looks', 'calls', 'call', 'falls'];
    this.casts ??= this.made(batch.head() + CASTS, NOTHING, lists);
    this.sunlit ??= this.made(batch.head() + faces(true), SUNLIT(false), [...lists, 'shadows']);
    if (sky) this.fine ??= this.made(batch.head() + faces(true, true), SUNLIT(true), [...lists, 'shadows', 'skies', 'heights']);
    const lit = sky ? this.fine : this.sunlit;
    gl.disable(gl.SCISSOR_TEST);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(2, 2);
    const see = (map, unit, name, falls, wide) => {
      const { texture, frame } = (this.sees[map] ??= this.deep());
      gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
      gl.clear(gl.DEPTH_BUFFER_BIT);
      falls.forEach((matrix, i) => {
        gl.viewport((i % 2) * wide, (i >> 1) * wide, wide, wide);
        gl.useProgram(this.casts.program);
        gl.uniformMatrix4fv(this.casts.falls, false, matrix);
        batch.paint(this.casts, runs, gl.TRIANGLES);
      });
      gl.useProgram(lit.program);
      gl.uniformMatrix4fv(lit[name], false, falls.flatMap((matrix) => [...matrix]));
      gl.uniform1i(lit[map], unit);
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.activeTexture(gl.TEXTURE0);
    };
    see('shadows', 4, 'falls', [falls], SEES);
    if (sky) see('heights', 6, 'skies', sky.map((spot) => spot.falls), SEES / 2);
    gl.polygonOffset(1, 1);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.onto);
    gl.disable(gl.DEPTH_TEST);
    return lit;
  }

  /** What a light sees: how deep the nearest lies. */
  deep() {
    const { gl } = this;
    const [texture, frame] = [gl.createTexture(), gl.createFramebuffer()];
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, SEES, SEES);
    for (const [name, value] of [['MIN_FILTER', 'LINEAR'], ['MAG_FILTER', 'LINEAR'], ['WRAP_S', 'CLAMP_TO_EDGE'], ['WRAP_T', 'CLAMP_TO_EDGE'], ['COMPARE_MODE', 'COMPARE_REF_TO_TEXTURE'], ['COMPARE_FUNC', 'LEQUAL']]) {
      gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl[value]);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, texture, 0);
    return { texture, frame };
  }

  /** The shade on the ground from spots of the sky, added to what lies there; in each, one part over another is as dark as one. */
  overhead(placed, clip, [east, north], sky) {
    const { gl, batch } = this;
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    sky.forEach(({ way: [x, y, z] }, i) => {
      if (z <= 0) return;
      batch.stand(placed.map((p) => {
        const look = p.look.slice();
        leaned(look, clip, [x / z - east, y / z - north]);
        look[TONE + 3] = ((4 * CLOSED) / SPOTS) * z;
        return { ...p, look };
      }));
      // All of it at one depth, nearer than the last: the first there keeps the others out.
      const deep = 0.9 - 0.1 * i;
      gl.depthRange(deep, deep);
      batch.paint(this.at, batch.runs('indices', (p) => p.look[TONE + 4], (_, all) => [[0, all, SHADED]]), gl.TRIANGLES);
    });
    gl.disable(gl.BLEND);
    gl.depthRange(0, 1);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    batch.stand(placed);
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

  /** What is drawn on the views of the building changed. */
  redrawn() {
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
   * in the shade of spots of the `sky`: for each the `way` there, and `falls`, the matrix to what is seen from it. */
  view({ box, looks, dress, cut }, { rows, lit: chosen, looked, picked, works, figures, section, sight, grid, bare }, dpr = this.canvas.width / this.canvas.clientWidth, into = null) {
    const { gl, at, batch } = this;
    const [, , w, h] = box;
    const { width, height } = this.canvas;
    const lies = into?.lies ?? this.lies(box, dpr);
    this.onto = into?.frame ?? null;
    const placed = [...this.placed(rows, looks)];
    const went = [...(grid?.went() ?? []), ...sight.marks.went()];
    let clip = this.seen({ looks });
    const [open, east, north, light, wide, high, line, behind, ground] = looks.subarray(-REST);
    let falls = looks.subarray(-LIGHT - REST, -REST);
    if (went.length) {
      const goes = Map.groupBy(went, (s) => `${s.part} ${s.place}`);
      for (const p of [...placed]) {
        for (const s of goes.get(`${p.row.id} ${p.place}`) ?? []) {
          if (s.copy) placed.push({ ...p, went: s });
          else p.went = s;
        }
      }
      for (const p of placed) p.look = roomy(moved(p.look, clip, p.went?.by ?? [0, 0, 0], [east, north]), open);
      clip = roomy(clip, open);
      falls = falls.map((n, i) => (i >> 2 === 2 ? n * 10 : i >> 2 === 3 ? n + 9 * open * falls[i - 4] : n)); // from those depths
    }
    batch.stand(placed);
    gl.disable(gl.DEPTH_TEST);
    const casts = batch.runs('indices', (p) => p.look[TONE + 4], (_, all) => [[0, all, light ? FALLEN : FEET]]); // through the others light goes
    const lit = light ? this.shadows(falls, casts, into?.sky) : at;
    const soft = ground && !light;
    if (soft) {
      gl.disable(gl.SCISSOR_TEST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.feet.frame);
      gl.viewport(...lies.map((n) => n / 2));
      gl.clear(gl.COLOR_BUFFER_BIT);
      batch.paint(at, casts, gl.TRIANGLES);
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
    if (soft) {
      gl.viewport(0, 0, width, height);
      gl.useProgram(this.lays.program);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    gl.viewport(...lies);
    // Laid on nothing, one shadow over another is as dark as one.
    if (light && ground) batch.paint(at, casts, gl.TRIANGLES);
    if (into?.sky && ground) this.overhead(placed, clip, [east, north], into.sky);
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
    faces((p) => cover(p) < 1);
    gl.depthMask(true);
    gl.colorMask(false, false, false, false);
    faces((p) => cover(p) < 1 && p.look[TONE + 4]);
    gl.colorMask(true, true, true, true);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    if (behind) {
      gl.depthFunc(gl.GREATER);
      gl.depthMask(false);
      this.edges(0, thin(INK, behind), lies);
      gl.depthMask(true);
      gl.depthFunc(gl.LESS);
    }
    const all = Boolean(dress?.figures);
    this.lines(all ? this.drawn : this.loose, () => figures(all), clip, open);
    this.laying(grid?.lines() ?? [], clip, dpr, lies, open);
    gl.disable(gl.BLEND);
    this.edges(line * dpr || (bare && dpr > 1 ? dpr / 2 : 0), INK, lies); // in a large picture the thinnest is as thin as on a fine screen
    if (marks.length && !works) this.edges(WIDE * dpr, PICKED, lies, (p) => !p.went && marked(p));
    const cross = clip && !bare && standing(clip, [w, h], open);
    if (cross) {
      gl.useProgram(this.plain.program);
      gl.uniform4fv(this.plain.ink, RED);
      gl.bindVertexArray(this.cross.lines);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.cross.ends);
      gl.bufferData(gl.ARRAY_BUFFER, cross, gl.DYNAMIC_DRAW);
      gl.drawArrays(gl.TRIANGLES, 0, cross.length / 3);
    }
    if (open && cut) this.opened(cut, section, clip);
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

  /** Where a section cuts the view open: its faces, as white as its drawing, and on them what is drawn there. All that is left lies behind them. */
  opened(id, section, clip) {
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
    gl.enable(gl.BLEND);
    this.lines(cut.pen, () => cut.lines, clip, 0);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
  }

  /** Lines in the model (`figures::bytes`): what is drawn on the views of the building, or those that make no solid. `read` gives them
   * where they changed. */
  lines(drawn, read, clip, open) {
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
    gl.uniform1f(this.pens.open, open);
    gl.drawArrays(gl.LINES, 0, drawn.ends);
  }

  /** Lines on the ground that stand out: `ends`, x, y, z each, `px` wide in the colour `ink`. The solids hide what is behind them. */
  laying(lines, clip, dpr, [, , width, height], open) {
    const { gl, laid, ground } = this;
    if (!lines.length) return;
    gl.useProgram(laid.program);
    gl.uniformMatrix4fv(laid.clip, false, clip);
    gl.uniform1f(laid.open, open);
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

  /** The edges of each place that `takes` names, in one colour, `px` of the screen wide; 0 is as thin as there is. */
  edges(px, ink, [, , width, height], takes = () => true) {
    const { gl, batch, strip } = this;
    const at = px ? strip : this.thin;
    gl.useProgram(at.program);
    gl.uniform4fv(at.ink, ink);
    if (px) {
      gl.uniform2f(strip.size, width, height);
      gl.uniform1f(strip.px, px);
    }
    const runs = batch.runs('ends', takes, (_, all) => [[0, all, OWN]]);
    batch.paint(at, runs, px ? gl.TRIANGLES : gl.LINES, px ? 3 : 1);
  }
}
