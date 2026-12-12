// Tool graphics: each instrument drawn tip down-left on a 24-unit grid, in the brand tones.
// The catalogue owns ids and names; this file only knows what each id looks like.

const INK = '#18191D', GRAPHITE = '#4F5358', PAPER = '#FBFCFE', PANEL = '#F0F3F7', RULE = '#CFD3DA';
const CLAY = '#A84A2C', OCHRE = '#8F661A', BLUE = '#2B4C8C', WOOD = '#D9C29A';

const line = `fill="none" stroke="${INK}" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"`;

/** An instrument laid along x (tip at the left), turned so the tip points down-left. */
const along = (body) => `<g transform="rotate(-45 12 12)">${body}</g>`;

function pencil(band) {
  return along(
    `<path d="M1.5 12 6.5 9.2V14.8Z" fill="${WOOD}" stroke="${INK}" stroke-width="1.1" stroke-linejoin="round"/>` +
      `<path d="M1.5 12 3.3 11V13Z" fill="${band === CLAY || band === OCHRE ? band : GRAPHITE}"/>` +
      `<rect x="6.5" y="9.2" width="12.5" height="5.6" fill="${band}" stroke="${INK}" stroke-width="1.1"/>` +
      `<path d="M6.5 12H19" stroke="${PAPER}" stroke-opacity=".35" stroke-width="1.2"/>` +
      `<rect x="19" y="9.2" width="3" height="5.6" rx="1" fill="${PANEL}" stroke="${INK}" stroke-width="1.1"/>`,
  );
}

const ICON = {
  hand:
    `<path ${line} d="M8.2 13.5V6a1.4 1.4 0 0 1 2.8 0v5.5M11 11.2V4.6a1.4 1.4 0 0 1 2.8 0v6.6M13.8 11.4V6a1.4 1.4 ` +
    `0 0 1 2.8 0v5.8M16.6 12V9a1.4 1.4 0 0 1 2.8 0v5.6c0 4.4-2.6 7.4-6.6 7.4h-1.2c-2.4 0-3.9-.9-5.2-2.8l-3-4.5a1.5 ` +
    `1.5 0 0 1 2.4-1.8l2.4 2.6"/>`,
  free:
    `<path ${line} stroke-width="1.6" d="M2.5 17c2-6 4.2-9.6 6-9 2.2.8-1.8 8.4.6 9.2 2.6.9 4.5-9.6 7.2-9 2.4.5.4 ` +
    `6.6 2.6 6.8 1.2.1 2-1.6 2.6-3"/>`,
  pencil: pencil(GRAPHITE),
  red: pencil(CLAY),
  ochre: pencil(OCHRE),
  pen: along(
    `<path d="M1.5 12 4.2 10.8V13.2Z" fill="${INK}"/>` +
      `<path d="M4.2 10.8 7.5 9.3V14.7L4.2 13.2Z" fill="${RULE}" stroke="${INK}" stroke-width="1.1" stroke-linejoin="round"/>` +
      `<rect x="7.5" y="9.3" width="14.5" height="5.4" rx="1.8" fill="${BLUE}" stroke="${INK}" stroke-width="1.1"/>` +
      `<path d="M13 9.3V7.8H20" fill="none" stroke="${INK}" stroke-width="1.1" stroke-linecap="round"/>`,
  ),
  ink: along(
    `<path d="M1 12H4.8" stroke="${INK}" stroke-width="1" stroke-linecap="round"/>` +
      `<path d="M4.8 11.2 8.2 9.6V14.4L4.8 12.8Z" fill="${GRAPHITE}" stroke="${INK}" stroke-width="1" stroke-linejoin="round"/>` +
      `<rect x="8.2" y="9.6" width="2.4" height="4.8" fill="${RULE}" stroke="${INK}" stroke-width="1"/>` +
      `<rect x="10.6" y="9.1" width="11.6" height="5.8" rx=".8" fill="${INK}"/>` +
      `<path d="M12 12H21" stroke="${PAPER}" stroke-opacity=".3"/>`,
  ),
  brush: along(
    `<path d="M1 12C3 10 6 9.5 8.5 10.2V13.8C6 14.5 3 14 1 12Z" fill="${INK}"/>` +
      `<rect x="8.5" y="9.9" width="3.6" height="4.2" fill="${RULE}" stroke="${INK}" stroke-width="1"/>` +
      `<path d="M12.1 10.2 22.5 11.2V12.8L12.1 13.8Z" fill="${WOOD}" stroke="${INK}" stroke-width="1" stroke-linejoin="round"/>`,
  ),
  eraser: along(
    `<rect x="2.5" y="8.6" width="17" height="6.8" rx="1.2" fill="${PAPER}" stroke="${INK}" stroke-width="1.1"/>` +
      `<path d="M9.5 8.6H18.3A1.2 1.2 0 0 1 19.5 9.8V14.2A1.2 1.2 0 0 1 18.3 15.4H9.5Z" fill="${BLUE}" stroke="${INK}" stroke-width="1.1"/>` +
      `<path d="M2.5 17.5H8" stroke="${GRAPHITE}" stroke-width="1" stroke-dasharray="1 1.6" transform="rotate(45 12 12)"/>`,
  ),
  marker: along(
    `<path d="M1.5 10.6 4.8 9.6V14.4L1.5 13Z" fill="${GRAPHITE}" fill-opacity=".55" stroke="${INK}" stroke-width="1" stroke-linejoin="round"/>` +
      `<path d="M4.8 9.6 7.5 8.4V15.6L4.8 14.4Z" fill="${PANEL}" stroke="${INK}" stroke-width="1" stroke-linejoin="round"/>` +
      `<rect x="7.5" y="8.4" width="14.5" height="7.2" rx="1.6" fill="${PANEL}" stroke="${INK}" stroke-width="1.1"/>` +
      `<rect x="15.5" y="8.4" width="6.5" height="7.2" rx="1.6" fill="${GRAPHITE}" fill-opacity=".55"/>`,
  ),
};

const UNKNOWN = `<circle cx="12" cy="12" r="5" ${line}/>`;

/** The icon for a catalogue entry id, as an SVG string. */
export function icon(id, size = 24) {
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true">${ICON[id] || UNKNOWN}</svg>`;
}

/** Small glyphs for the bars. */
export const GLYPH = {
  undo: `<svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path ${line} d="M6.5 4 3 7.5 6.5 11M3 7.5h7.5a4.5 4.5 0 0 1 0 9H8"/></svg>`,
  redo: `<svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path ${line} d="M11.5 4 15 7.5 11.5 11M15 7.5H7.5a4.5 4.5 0 0 0 0 9H10"/></svg>`,
  home: `<svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path ${line} d="M2.5 6.5V2.5h4M11.5 2.5h4v4M15.5 11.5v4h-4M6.5 15.5h-4v-4"/><circle cx="9" cy="9" r="1.6" fill="${INK}"/></svg>`,
  trace: `<svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><rect x="2.5" y="2.5" width="10" height="10" fill="${PAPER}" stroke="${GRAPHITE}"/><rect x="5.5" y="5.5" width="10" height="10" fill="${PANEL}" fill-opacity=".8" stroke="${INK}"/></svg>`,
};
