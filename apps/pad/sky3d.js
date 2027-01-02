// The shade that the solids give each other, in the picture that moves: what is seen of them from spots of the whole sky, made once for a model and
// read by each face that is painted. So the picture that grows finer (settle3d.js) has the same shade, and nothing grows darker once the view stands.

import { FALLEN, TONE } from './batch3d.js';

/** Spots of the sky over the model, and as many straight opposite them: of each two a face sees one, so no step of a px is lost on one that it does not
 * see. With 8 pairs single spots were seen as faint wedges on a slab's front; 32 look the same as 16. */
const PAIRS = 16;
/** What is seen from each, texels each way, and how many lie side by side in the one map of all: first those above, then those opposite. */
const [WIDE, ACROSS] = [512, 8];
const DOWN = (2 * PAIRS) / ACROSS;
/** Floats for each: the way there, and the matrix from the model to what is seen from it (`Host::skies`). */
const SPOT = 3 + 16;

/** What a program declares that gives its faces this shade: in its corners, and in its px. */
export const CORNERS = 'uniform mat4 home;\nout highp vec3 stands;\nout highp vec3 upright;';
export const PX = `uniform highp sampler2DShadow heights;
uniform highp mat4x3 skies[${PAIRS}];
uniform highp vec4 ways[${PAIRS}];
in highp vec3 stands;
in highp vec3 upright;`;
/** Where a corner stands in the model, mm, and the way off its face there: `lies` is where the sun has it, and `own` the matrix of its place to there. */
export const STANDS = (lies, own) => `
    stands = (home * vec4(${lies}, 1.0)).xyz;
    upright = mat3(home) * (mat3(${own}) * normal);`;
/** In soft light: how light a face is that looks aside, and one that looks down, where one that looks up has all of its colour; how much a wall gains
 * that looks to the south-west, so two that meet are told apart; and how much darker it is where nothing of the sky is seen. */
const [SIDE, UNDER, TURN, CORNER] = ['0.86', '0.64', '0.05', '0.32'];
/** In soft light nothing else hides where one spot's shade ends, so sixteen px next to each other look up sixteen places round their own, as far off as so many
 * texels: wider, and a step of a stair is dotted; narrower, and a wall has wedges. */
const SPREAD = '6.0';
/** Soft light comes from above, as in a room with a window in its roof: what lies flat is lightest. With `whole` a px is in the shade of the sky too. */
export const SOFTLY = (whole, shut) => `#version 300 es
precision mediump float;
${whole ? PX : 'in highp vec3 upright;'}
uniform vec3 takes;
flat in vec4 lit;
out vec4 colour;
void main() {
  highp vec3 up = normalize(upright);
  float light = (up.z < 0.0 ? mix(${SIDE}, ${UNDER}, -up.z) : mix(${SIDE}, 1.0, smoothstep(0.0, 1.0, up.z))) - ${TURN} * dot(up.xy, vec2(0.447, 0.894));
  ${whole ? shut : 'float shut = 0.0;'}
  colour = vec4(lit.rgb * min(light, 1.0) * (1.0 - ${CORNER} * takes * shut), lit.a);
}`;
/** How much of the sky a px does not see, as `shut`: four times the mean, as a face sees any spot of the whole ball with a quarter of its strength. Where it is
 * looked up lies off its face by `near` of a texel, and by `aside` more where the spot grazes it; `soft` has its edges spread. */
export const SHUT = (near, aside, soft = false) => `float shut = 0.0;
  highp vec3 off = normalize(upright);${soft ? `
  highp vec3 along = normalize(abs(off.z) < 0.9 ? cross(off, vec3(0.0, 0.0, 1.0)) : cross(off, vec3(1.0, 0.0, 0.0))), across = cross(off, along);
  ivec2 cell = ivec2(gl_FragCoord.xy) & 3;
  int order = int[](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5)[cell.y * 4 + cell.x];` : ''}
  for (int i = 0; i < ${PAIRS}; i++) {
    highp float open = dot(off, ways[i].xyz);${soft ? `
    float one = float((order + i * 5) & 15), turn = one * 2.39996, wide = sqrt((one + 0.5) / 16.0) * ${SPREAD} * ways[i].w;
    highp vec3 stands = stands + (along * cos(turn) + across * sin(turn)) * wide;` : ''}
    highp vec3 at = skies[i] * vec4(stands + off * ways[i].w * (${near} + ${aside} * sqrt(max(0.0, 1.0 - open * open))), 1.0);
    bool under = open < 0.0; // the one opposite sees the same from behind
    if (under) at.xz = 1.0 - at.xz;
    at.xy = (clamp(at.xy, ${0.5 / WIDE}, ${1 - 0.5 / WIDE}) + vec2(i % ${ACROSS}, i / ${ACROSS} + (under ? ${DOWN / 2} : 0))) / vec2(${ACROSS}.0, ${DOWN}.0);
    shut += abs(open) * (1.0 - textureLod(heights, at, 0.0));
  }
  shut *= ${2 / PAIRS};`;

/** One matrix after another, each by columns. */
export const after = (a, b) => Array.from({ length: 16 }, (_, i) => [0, 1, 2, 3].reduce((sum, k) => sum + a[k * 4 + (i % 4)] * b[(i >> 2) * 4 + k], 0));
/** The way back of a matrix that keeps what is parallel. */
export function back(m) {
  const [a, b, c, d] = [0, 4, 8, 12].map((k) => [m[k] / m[15], m[k + 1] / m[15], m[k + 2] / m[15]]);
  const cross = ([x, y, z], [u, v, w]) => [y * w - z * v, z * u - x * w, x * v - y * u];
  const dot = (p, q) => p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
  const rows = [cross(b, c), cross(c, a), cross(a, b)];
  const all = dot(a, rows[0]);
  const at = rows.map((row) => -dot(row, d) / all);
  return [...[0, 1, 2].flatMap((k) => [...rows.map((row) => row[k] / all), 0]), ...at, 1];
}

export class Skies {
  constructor(brush) {
    this.brush = brush;
  }

  /** The map of a view, made again where the solids it shows changed (`stale`): without those that `went`, as they stand elsewhere in each picture,
   * but with what only a copy is made of. */
  made(v, solids, went) {
    const skies = (v.skies ??= {});
    const gone = new Set(went.filter((s) => !s.copy).map((s) => `${s.part} ${s.place}`));
    const without = [...gone].join();
    if (skies.by === this && skies.without === without) return skies;
    const { brush } = this;
    const { gl, batch } = brush;
    solids.x.solid_look(v.n);
    const all = new Float32Array(solids.bytes(solids.x.solid_skies(PAIRS)).slice().buffer);
    const from = all.length - PAIRS * SPOT;
    const looks = all.subarray(0, from);
    const spots = Array.from({ length: PAIRS }, (_, i) => all.subarray(from + i * SPOT, from + (i + 1) * SPOT));
    if (skies.by !== this) Object.assign(skies, brush.deep(WIDE * ACROSS, WIDE * DOWN, gl.DEPTH_COMPONENT16), { by: this });
    const model = back(brush.seen({ looks }));
    batch.stand([...brush.placed(solids.rows, looks)].filter((p) => !gone.has(`${p.row.id} ${p.place}`)));
    const falls = spots.map((s) => after(s.subarray(3), model));
    const opposite = falls.map((m) => m.map((n, i) => (i % 4 === 0 || i % 4 === 2 ? -n : n)));
    brush.casting(skies, batch.runs('indices', (p) => p.look[TONE + 4], (_, n) => [[0, n, FALLEN]]), [...falls, ...opposite], WIDE, ACROSS);
    const to = spots.map((s) => s.subarray(3));
    // Of each the rows across, up and deep, from mm of the model to shares of its map.
    skies.to = new Float32Array(to.flatMap((m) => [0, 4, 8, 12].flatMap((k) => [0, 1, 2].map((row) => (m[k + row] + (k === 12 ? 1 : 0)) / 2))));
    skies.ways = new Float32Array(to.flatMap((m, i) => [...spots[i].subarray(0, 3), 2 / (WIDE * Math.min(...[0, 1].map((row) => Math.hypot(m[row], m[4 + row], m[8 + row]))))]));
    return Object.assign(skies, { without });
  }

  /** The map of these goes: the next picture makes another. */
  free(skies) {
    if (skies.by === this) this.brush.gl.deleteTexture(skies.texture), this.brush.gl.deleteFramebuffer(skies.frame);
    for (const name of Object.keys(skies)) delete skies[name];
  }

  /** The program `lit`, in hand, reads the map in `unit`: `falls` takes what `clip` shows to where the sun has it. */
  reads(lit, skies, falls, clip, unit) {
    const { gl } = this.brush;
    gl.uniformMatrix4fv(lit.home, false, back(after(falls, clip)));
    gl.uniformMatrix4x3fv(lit.skies, false, skies.to);
    gl.uniform4fv(lit.ways, skies.ways);
    gl.uniform1i(lit.heights, unit);
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, skies.texture);
    gl.activeTexture(gl.TEXTURE0);
  }
}
