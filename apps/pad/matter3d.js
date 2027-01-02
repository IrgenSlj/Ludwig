// What a material is like at a point in space (4.20), asked at each px and no picture kept: the recipe of crates/material/src/recipe.rs in the
// graphics' language. `tools/pad-check/matter.mjs` holds the two together by the points in fixtures/matter.

/** Concrete of which no more is said: how wide the boards of its mould were, mm, then from 0 to 1 how uneven its colour is, how many holes it has and how clearly
 * its stones stand out where it is cut. */
export const POURED = [0, 0.6, 0.5, 1];

/** `concrete_face(at, high, normal, px, recipe)` and `concrete_inside(at, px, recipe)`: what to multiply the material's own colour by, and how deep under the face
 * it lies. `at` is in the part's own space, `high` over the ground, `px` how wide a px is there, all in mm. They need `precision highp` for floats and whole numbers. */
export const MATTER = `
uint stir(ivec3 cell) {
  uvec3 v = uvec3(cell) * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> 16u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return v.x ^ (v.y >> 3u) ^ (v.z << 5u);
}
float chance(ivec3 cell) { return float(stir(cell) >> 8u) / 16777216.0; }
vec4 chances(ivec3 cell) { uint n = stir(cell); return vec4(uvec4(n, n >> 8u, n >> 16u, n >> 24u) & 255u) / 255.0; }
// Turned so that no wall and no floor lies along the cells: their rows would be seen on it.
vec3 askew(vec3 p) { return vec3(2.0 * p.x - p.y + 2.0 * p.z, 2.0 * p.x + 2.0 * p.y - p.z, 2.0 * p.y - p.x + 2.0 * p.z) / 3.0; }
float cloud(vec3 p) {
  ivec3 c = ivec3(floor(p)); vec3 f = fract(p); f = f * f * (3.0 - 2.0 * f);
  vec4 low = vec4(chance(c), chance(c + ivec3(1, 0, 0)), chance(c + ivec3(0, 1, 0)), chance(c + ivec3(1, 1, 0)));
  vec4 top = vec4(chance(c + ivec3(0, 0, 1)), chance(c + ivec3(1, 0, 1)), chance(c + ivec3(0, 1, 1)), chance(c + ivec3(1, 1, 1)));
  vec4 z = mix(low, top, f.z); vec2 y = mix(z.xy, z.zw, f.y);
  return mix(y.x, y.y, f.x) * 2.0 - 1.0;
}
// How much is still told of a thing so large where a px is so wide.
float told(float size, float px) { return 1.0 - smoothstep(0.25 * size, size, px); }
// How much of a ball is at p that lies whole in its cell.
float ball(vec3 p, float cell, vec4 n, float r, float px) {
  vec3 middle = (floor(p / cell) + 0.3 + 0.4 * n.xyz) * cell;
  return (1.0 - smoothstep(r - px, r + px, distance(p, middle))) * told(2.0 * r, px);
}
float pores(vec3 p, float cell, float share, float px) {
  vec4 n = chances(ivec3(floor(p / cell)));
  return n.w > share ? 0.0 : ball(p, cell, n, cell * mix(0.06, 0.24, n.x * n.x * n.x), px);
}
vec3 warmed(vec3 at, float shade) { return shade * (1.0 + vec3(0.012, 0.0, -0.02) * cloud(at / 900.0 + 1.7)); }
float clouded(vec3 at, float px, float clouds) {
  float shade = clouds * (0.055 * cloud(at / 1900.0) + 0.045 * cloud(at / 430.0 + 7.3));
  if (px < 110.0) shade += 0.035 * clouds * cloud(at / 110.0 + 3.1) * told(110.0, px);
  if (px < 9.0) shade += 0.05 * cloud(at / 9.0) * told(9.0, px);
  if (px < 2.3) shade += 0.05 * cloud(at / 2.3) * told(2.3, px);
  return shade;
}
float line(float off, float wide, float px) { return 1.0 - smoothstep(wide, wide + max(px, 0.8), off); }
// What the boards of the mould left on an upright face: each with its own tone and grain, and a line between two.
vec2 boarded(vec3 at, float high, vec3 normal, float px, float boards) {
  if (boards <= 0.0 || abs(normal.z) >= 0.5) return vec2(0.0);
  float row = floor(high / boards), over = high - row * boards, run = at.y * normal.x - at.x * normal.y;
  float own = chance(ivec3(int(row), 17, 5)), along = run + own * 2400.0, board = floor(along / 2400.0), past = along - board * 2400.0;
  float shade = 0.07 * (chance(ivec3(int(row), int(board), 3)) - 0.5) + 0.05 * cloud(vec3(run / 190.0 + 31.0 * own, high / 5.0, 1.0)) * told(5.0, px);
  float joint = max(line(min(over, boards - over), 1.2, px), line(min(past, 2400.0 - past), 0.8, px));
  return vec2(shade - 0.3 * joint * min(3.0 / max(px, 0.01), 1.0), joint);
}
vec4 concrete_face(vec3 at, float high, vec3 normal, float px, vec4 recipe) {
  vec2 marks = boarded(at, high, normal, px, recipe.x);
  at = askew(at);
  float shade = clouded(at, px, recipe.y) + marks.x, hole = 0.0;
  if (px < 20.0) hole = max(pores(at, 46.0, 0.5 * recipe.z, px), pores(at + 19.0, 21.0, 0.35 * recipe.z, px));
  return vec4(warmed(at, 1.0 + shade - 0.5 * hole), marks.y + 2.0 * hole);
}
vec4 concrete_inside(vec3 at, float px, vec4 recipe) {
  at = askew(at);
  float shade = clouded(at, px, recipe.y), free = 1.0;
  vec3 p = at + 2.4 * vec3(cloud(at / 7.0), cloud((at + 40.0) / 7.0), cloud((at + 80.0) / 7.0)); // the edge of a stone is no circle
  const vec2 SIZES[5] = vec2[](vec2(34.0, 0.0), vec2(27.0, 11.0), vec2(19.0, 5.0), vec2(12.0, 3.0), vec2(8.0, 1.0));
  for (int i = 0; i < 5; i++) { // the large ones first: a small one is seen only where none of those is
    vec3 own = p + SIZES[i].y; float cell = SIZES[i].x;
    vec4 n = chances(ivec3(floor(own / cell)));
    float much = ball(own, cell, n, cell * mix(0.3, 0.46, n.w), px);
    shade += free * much * recipe.w * (0.34 * n.y - 0.16);
    free *= 1.0 - much;
  }
  return vec4(warmed(at, 1.0 + shade), 0.0);
}`;
