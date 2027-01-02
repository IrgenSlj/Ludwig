// How a face looks in a light: one text for the solids in 3D (brush3d.js) and for the small picture of a material (swatch.js), so
// that both show the same.

/** A face that looks away has this share of its colour. */
export const AWAY = 'vec3(0.7308, 0.7175, 0.676)';
/** How much darker what lies in shadow is. */
export const SHADED = 0.3;

/** `in_light`: the face's colour lit and away (each times its cover), how straight it looks at us and at the light, how much of the light reaches it, how much
 * of its shadows a look shows, what it mirrors (how near to the light, how high, how straight it looks at us), and how glossy it is and whether a metal. */
export const IN_LIGHT = `
vec4 in_light(vec4 lit, vec4 dark, float facing, float sunny, float reached, vec3 takes, vec3 mirrors, vec2 shine) {
  reached *= smoothstep(0.0, 0.15, sunny);
  // A face that the light reaches aslant is darker, whatever a look says of its shadows.
  float aslant = mix(0.6, 1.0, clamp(sunny, 0.0, 1.0));
  vec3 left = 1.0 - ${SHADED} * (1.0 - aslant + takes * aslant * (1.0 - reached));
  reached *= aslant;
  vec4 colour = mix(dark, lit, mix(0.6, 1.0, clamp(facing, 0.0, 1.0)));
  colour.rgb *= left;
  if (shine.x + shine.y > 0.0) {
    // Of what is matt nothing is mirrored. A metal mirrors all in its own colour; another thing a little of the white light, and more where it is seen aslant.
    float wide = mix(0.7, 0.08, shine.x), slant = 1.0 - clamp(mirrors.z, 0.0, 1.0);
    float around = mix(0.72, 1.1, smoothstep(-wide, wide, mirrors.y)); // the ground is as light as paper
    float spark = pow(clamp(mirrors.x, 0.0, 1.0), exp2(1.0 + 7.0 * shine.x)) * shine.x * reached;
    float much = shine.x * mix(0.05, 1.0, slant * slant * slant * slant * slant);
    vec3 metal = lit.rgb * (around * mix(vec3(1.0), left, 0.667) + spark) + 0.3 * spark * lit.a;
    vec3 other = mix(colour.rgb, vec3(around * lit.a), 0.6 * much) + 0.5 * spark * lit.a;
    colour.rgb = min(mix(other, mix(colour.rgb, metal, 0.35 + 0.65 * shine.x), shine.y), vec3(lit.a));
  }
  return colour;
}`;
