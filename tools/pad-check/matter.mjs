// The recipe of a material (4.20): the graphics find at each point what crates/material finds, which wrote those points down. `SHOT=` keeps a picture of a wall,
// of one from boards and of a cut, the walls 1.2 m wide and the cut 0.6.

import { readFileSync, writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served } from './page.mjs';

const kept = readFileSync(new URL('../../fixtures/matter/concrete.txt', import.meta.url), 'utf8').trim().split('\n').slice(1);
const points = kept.map((line) => line.split('|').map((part) => part.trim().split(' ').map(Number)));
const { url, browser, close } = await served();

/** In the page: what its text gives for each of `points`, by painting one px for each, its face in one row and its inside in the next; and with `shot` a picture of a
 * wall, one from boards and a cut, side by side. */
const painted = async ({ points, shot }) => {
  const { MATTER, POURED } = await import('./matter3d.js');
  const canvas = Object.assign(document.createElement('canvas'), { width: 1800, height: 600 });
  const gl = canvas.getContext('webgl2', { preserveDrawingBuffer: true });
  if (!gl?.getExtension('EXT_color_buffer_float')) return { without: true };
  const faults = [];
  const paints = (main) => {
    const program = gl.createProgram();
    const corner = '#version 300 es\nvoid main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }';
    const head = '#version 300 es\nprecision highp float;\nprecision highp int;\nuniform highp sampler2D points;\nuniform vec4 made;\nout vec4 found;\n';
    for (const [kind, text] of [[gl.VERTEX_SHADER, corner], [gl.FRAGMENT_SHADER, `${head}${MATTER}\nvoid main() {${main}}`]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) faults.push(gl.getShaderInfoLog(shader));
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    gl.useProgram(program);
    gl.uniform4fv(gl.getUniformLocation(program, 'made'), POURED);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  const list = (rows, data) => {
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, points.length, rows, 0, gl.RGBA, gl.FLOAT, data);
    for (const name of ['MIN_FILTER', 'MAG_FILTER']) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl.NEAREST);
    return texture;
  };
  const into = list(2, null);
  gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, into, 0);
  list(3, new Float32Array([...points.flatMap(([recipe]) => recipe), ...points.flatMap(([, at]) => at.slice(0, 4)), ...points.flatMap(([, at]) => at.slice(4))]));
  gl.viewport(0, 0, points.length, 2);
  paints(`
  int i = int(gl_FragCoord.x);
  vec4 recipe = texelFetch(points, ivec2(i, 0), 0), a = texelFetch(points, ivec2(i, 1), 0), b = texelFetch(points, ivec2(i, 2), 0);
  found = gl_FragCoord.y < 1.0 ? concrete_face(a.xyz, a.w, b.xyz, b.w, recipe) : concrete_inside(a.xyz, b.w, recipe);`);
  const found = new Float32Array(points.length * 8);
  gl.readPixels(0, 0, points.length, 2, gl.RGBA, gl.FLOAT, found);
  const told = { found: [...found], poured: POURED, error: gl.getError(), fault: faults.join() };
  if (!shot) return told;
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  gl.viewport(0, 0, canvas.width, canvas.height);
  paints(`
  vec3 at = vec3(gl_FragCoord.x * 2.0, 0.0, gl_FragCoord.y * 2.0), north = vec3(0.0, 1.0, 0.0);
  vec4 here = at.x >= 2400.0 ? concrete_inside(at * 0.5, 1.0, made) : concrete_face(at, at.z, north, 2.0, at.x < 1200.0 ? made : vec4(120.0, made.yzw));
  found = vec4(vec3(0.76, 0.75, 0.72) * here.rgb, 1.0);`);
  return { ...told, shot: canvas.toDataURL().split(',')[1] };
};

try {
  const tab = await browser.tab();
  await tab.open(url());
  await ready(tab);
  const { found, poured, error, fault, without, shot } = await on(tab, painted, { points, shot: Boolean(process.env.SHOT) });
  check(!fault, `the recipe is not read by the graphics: ${fault}`);
  if (without) console.log('matter: these graphics paint no numbers, so nothing was compared');
  if (found) {
    check(!error, `the graphics had a fault: ${error}`);
    check(points.length === 400, `${points.length} points are kept, not 400`);
    check(poured.join() === points[0][0].join(), `concrete of which no more is said is ${poured} in the page and ${points[0][0]} in the crate`);
    for (const [row, name] of [[0, 'face'], [1, 'inside']]) {
      const apart = points.map((p, i) => Math.max(...p[2 + row].map((n, k) => Math.abs(n - found[(row * points.length + i) * 4 + k]))));
      const worst = apart.indexOf(Math.max(...apart));
      // Half of what a screen can tell of a colour.
      const off = apart.filter((n) => !(n < 0.002)).length;
      check(!off, `${name}: ${off} of 400 points are another colour or depth, the worst by ${apart[worst]}: ${kept[worst]}`);
    }
  }
  if (shot) writeFileSync(process.env.SHOT, Buffer.from(shot, 'base64'));
} finally {
  await close();
}
