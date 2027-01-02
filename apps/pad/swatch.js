// The small picture of a material (4.22): a ball, a cube or a slab of it in a light, painted as 3D paints a solid (lit3d.js). One canvas
// of its own paints them all, so a picture needs no view of 3D.

import { h } from './dom.js';
import { AWAY, IN_LIGHT } from './lit3d.js';

/** The shapes, and how far each reaches from its middle; a ball has one reach. */
export const SHAPES = { ball: [0.94, 0, 0], cube: [0.56, 0.56, 0.56], slab: [0.74, 0.74, 0.12] };
/** How many pictures are kept to be shown again. */
const KEPT = 120;

const CORNER = `#version 300 es
out vec2 at;
void main() {
  at = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0;
  gl_Position = vec4(at, 0.0, 1.0);
}`;
// Each px looks along one line at the shape: the near face, and behind it the far one where the material is clear.
const SEEN = `#version 300 es
precision highp float;
in vec2 at;
uniform vec3 own, reach;
uniform float cover, px;
uniform vec2 shine;
out vec4 colour;
${IN_LIGHT}
const vec3 TO = vec3(-0.5, -0.7071, 0.5), LIGHT = vec3(-0.728, -0.243, 0.641);
vec4 face(vec3 normal) {
  vec3 back = reflect(-TO, normal);
  return in_light(vec4(own, 1.0) * cover, vec4(own * ${AWAY}, 1.0) * cover, dot(normal, TO), dot(normal, LIGHT), 1.0, vec3(1.0), vec3(dot(back, LIGHT), back.z, dot(TO, normal)), shine);
}
vec4 through(vec2 p) {
  vec3 right = normalize(vec3(-TO.y, TO.x, 0.0)), up = cross(TO, right);
  vec3 from = right * p.x + up * p.y, near, far;
  if (reach.y == 0.0) {
    float deep = reach.x * reach.x - dot(p, p);
    if (deep < 0.0) return vec4(0.0);
    near = (from + TO * sqrt(deep)) / reach.x;
    far = (from - TO * sqrt(deep)) / reach.x;
  } else {
    vec3 a = (reach * sign(TO) - from) / TO, b = (-reach * sign(TO) - from) / TO;
    float first = min(a.x, min(a.y, a.z)), last = max(b.x, max(b.y, b.z));
    if (first < last) return vec4(0.0);
    near = vec3(equal(a, vec3(first))) * sign(TO);
    far = -vec3(equal(b, vec3(last))) * sign(TO);
  }
  vec4 front = face(near);
  return front + (1.0 - front.a) * face(far);
}
void main() {
  colour = vec4(0.0);
  for (int i = 0; i < 4; i++) colour += 0.25 * through(at + px * (vec2(i & 1, i >> 1) - 0.5));
}`;

/** What paints them: made for the first, and anew when the graphics were lost. */
let painter;
function made() {
  if (painter && !painter.gl.isContextLost()) return painter;
  const canvas = h('canvas');
  const gl = canvas.getContext('webgl2', { preserveDrawingBuffer: true });
  if (!gl) return null;
  const program = gl.createProgram();
  for (const [kind, text] of [[gl.VERTEX_SHADER, CORNER], [gl.FRAGMENT_SHADER, SEEN]]) {
    const shader = gl.createShader(kind);
    gl.shaderSource(shader, text);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  const at = (name) => gl.getUniformLocation(program, name);
  painter = { canvas, gl, at: Object.fromEntries(['own', 'reach', 'cover', 'px', 'shine'].map((name) => [name, at(name)])), kept: new Map() };
  return painter;
}

/** `#rrggbb` in shares of one. */
const parts = (colour) => [1, 3, 5].map((i) => parseInt(colour.slice(i, i + 2), 16) / 255);

/** A picture of `{ colour, clear, gloss, metal }` as a shape, `size` px wide, or null where there are no graphics for it. */
export function swatch({ colour, clear, gloss, metal }, shape, size) {
  const { kept, canvas, gl, at } = made() ?? {};
  if (!gl) return null;
  const wide = Math.round(size * devicePixelRatio);
  const picture = h('canvas', { width: wide, height: wide, style: `width:${size}px;height:${size}px`, 'aria-hidden': 'true' });
  const known = [colour, clear, gloss, metal, shape, wide].join();
  if (!kept.has(known)) {
    Object.assign(canvas, { width: wide, height: wide });
    gl.viewport(0, 0, wide, wide);
    gl.uniform3fv(at.own, parts(colour));
    gl.uniform3fv(at.reach, SHAPES[shape]);
    gl.uniform1f(at.cover, 1 - clear);
    gl.uniform1f(at.px, 1 / wide);
    gl.uniform2f(at.shine, gloss, Number(metal));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    const done = h('canvas', { width: wide, height: wide });
    done.getContext('2d').drawImage(canvas, 0, 0);
    if (kept.size >= KEPT) kept.delete(kept.keys().next().value);
    kept.set(known, done);
  }
  picture.getContext('2d').drawImage(kept.get(known), 0, 0);
  return picture;
}
