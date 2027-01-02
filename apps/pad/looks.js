// The looks of the solids in a view (V164, V620), as its menu, a typed word and a program's call name them: one list for 3D and for each drawing made
// from them, which has its own lines over all (4.12). What each is painted with says `dress::Style`.

/** What X-ray has of its own (`dress::XRAY`), percent, and what each of the three says. */
const XRAY = [5, 0, 50];
export const FACES = [
  ['Faces', 0, 100, 'How much there is of each face: at 0 none, the full wireframe'],
  ['White', 0, 100, 'How white the faces are, from smoke to paper'],
  ['Depth', 0, 100, 'How much thinner and fainter what lies farther off is'],
];
const SHOWS = [['model', 'Model', 'In the colours of its parts and materials'], ['white', 'White', 'White, with thin edges']];
const MODELS = [['x-ray', 'X-ray', 'Seen through, down to the full wireframe: the sliders say how much'], ['element', 'By element', 'Coloured by what each part says']];
/** That of a drawing as it comes: nothing lies under it. */
const DRAWING = ['drawing', 'Drawing', 'The lines of the drawing alone'];
export const looks = (drawing) => [['To show', drawing ? [DRAWING, ...SHOWS] : SHOWS], ['To model', MODELS]];

/** Those that cast a shade. */
export const SHADES = ['model', 'white', 'element'];
/** By the id of the command that takes each. */
const TYPED = { look_drawing: 'drawing', look_paper: 'model', look_white: 'white', look_see_through: 'x-ray', look_lines: 'wireframe', look_element: 'element' };
/** What one was called before V620, in a set-up that is kept and in a call. */
const WAS = { paper: 'model', 'see-through': 'x-ray', lines: 'wireframe' };

/** How wide the lines of a look are where nobody says, px: round the solids and within them (`Dress::drawn`). */
export const wide = ({ style, xray }) => (style === 'x-ray' ? [0, 1.5 - Math.min(faces({ xray })[0] / 5, 1)] : [style === 'white' ? 0 : 2, 0.5]);
/** The three numbers of X-ray in a dress. */
export const faces = ({ xray = XRAY } = {}) => xray;

/** A view that wears `dress` in another look: by its name, by a command's id, or `wireframe`, which is X-ray with no faces. Nothing for the drawing alone. Each look has lines
 * of its own; the light, what the colours go by and the numbers of X-ray stay for when they are seen again. */
export function dressed(look, { style, lines, xray, ...rest } = {}, flat = false) {
  const name = WAS[look] ?? TYPED[look] ?? look;
  if (name === 'drawing') return flat ? undefined : { ...rest, style: 'model' };
  const [much, ...more] = xray ?? XRAY;
  if (name === 'wireframe') return { ...rest, style: 'x-ray', xray: [0, ...more] };
  // X-ray asked for by its name has faces, also where it was a wireframe before.
  const own = name === 'x-ray' && !much ? [XRAY[0], ...more] : xray;
  return { ...rest, style: name, ...(own && { xray: own }) };
}

/** A dress as it was kept, in the words of today. */
export function renewed(dress, flat) {
  if (!dress || !WAS[dress.style]) return dress;
  if (flat && dress.style === 'lines') return undefined;
  const { lines } = dress;
  return { ...dressed(dress.style, dress), ...(lines && { lines }) };
}
