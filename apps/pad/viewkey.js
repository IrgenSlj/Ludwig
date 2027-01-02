// The view key (W3b, V133): at the top right of each part of the window, the name of the view it shows. A tap opens the menu
// of that view (design system, `ViewMenu`): how the window is split, what the solids look like and from where they are seen, as
// small pictures of the person's own model, and the project's drawings by their kinds; at its foot the scene that stands. Two taps give
// the part the whole window, and two more bring back the set-up before. Dragged onto another view, the two change places (viewdrag.js).

import { FINGER } from './brush3d.js';
import { h, esc, joined, word } from './dom.js';
import { Hanging, atOnce, pictured } from './hanging.js';
import { icon } from './icons.js';
import { FACES, SHADES, dressed, faces, looks, wide } from './looks.js';
import { askName, beside, keepScene } from './scenes.js';
import { DISPLAY } from './screen.js';
import { PERSPECTIVE, SHAPES, drawings, flat, inSpace, places, standing } from './setup.js';
import { carries } from './viewdrag.js';
import { ViewSets, picture } from './viewsets.js';

const KINDS = [['plan', 'Plans'], ['section', 'Sections'], ['elevation', 'Elevations'], [undefined, 'Other']];
/** The light of those that cast a shade, by `shine::Kind`; and the sun's two numbers, degrees. */
const LIGHTS = [['soft', 'Soft', 'Light from everywhere, a shade on the ground'], ['drawing', 'Drawing', 'From the upper left, as shadows are drawn'], ['sun', 'Sun', 'From where you put the sun']];
const SUN = [['Round', 0, 360, 'Where the sun stands, round the model'], ['Height', 1, 90, 'How high it stands: low, and shadows are long']];
/** How wide the lines of a look are, px. */
const LINES = [['Outline', 0, 8, 'How wide the line round the solids is: 0 is no wider than the edges within', 0.5], ['Edges', 0, 8, 'How wide the edges within the solids are: 0.5 is the thinnest, 0 is none', 0.5]];
/** And of the shadows in any light, percent. */
const SHADOWS = [['Shadows', 0, 200, 'How strong shadows are: 100 is the usual'], ['Warmth', -100, 100, 'The colour of shadows: below 0 blue, above it brown']];
/** Lenses in mm, from a whole room to a far detail; and formats, how wide to how high. */
const LENSES = [18, 24, 28, 35, 50, 85];
const FORMATS = [['Window', undefined], ['3:2', [3, 2]], ['16:9', [16, 9]], ['Square', [1, 1]]];
/** Ms between the two taps of a double one, and for how long the pointer rests on a look before the view shows it: one that only crosses it on the way asks for nothing. */
const [TWICE, RESTS] = [400, 120];
/** From the right and the top of its view, px. */
const [RIGHT, DOWN] = [14, 66];

/** A row of the menu: its name at the left, or `over` its keys. */
const row = (label, keys, over = false) => {
  const el = h('div', { role: 'group', 'aria-label': label, class: over ? 'over' : null }, `<span class="label">${esc(label)}</span>`);
  const box = h('div', { class: 'keys' });
  box.append(...keys);
  el.append(box);
  return el;
};
const key = (text, does, attrs = {}) => h('button', { onclick: does, ...attrs }, word(text));

export class ViewKeys {
  constructor(doc, windows) {
    this.windows = windows;
    this.doc = doc;
    this.keys = [];
    this.at = null; // the part whose menu is open
    this.tapped = [null, 0]; // the last tap: its part and its time
    this.tried = null; // a look the pointer only points at: what the view wore before
    this.unfolded = new Set(); // the rows that stand open: `light`, `camera`
    this.menu = new Hanging('views', 'View');
    this.menu.closed = () => {
      this.leave();
      this.at = null;
      // What its small pictures took of the sky is a sixth of all that the graphics hold on a phone.
      const { brush, spare } = windows.solids;
      brush.skies?.free(spare.skies);
    };
    this.sets = new ViewSets(windows);
    // A press elsewhere between two taps makes them two single ones.
    doc.addEventListener('pointerdown', (e) => this.keys.includes(e.target) || (this.tapped = [null, 0]), true);
  }

  key(i) {
    const key = h('button', { class: 'view-key', 'aria-haspopup': 'dialog', 'aria-expanded': 'false' });
    const part = () => this.windows.parts[i];
    const carried = carries(key, i, this.windows, () => this.close());
    key.addEventListener('click', (e) => carried() || this.tap(part(), e));
    this.doc.body.append(key);
    return key;
  }

  /** One tap opens the part's menu or closes it; two give the part the whole window. */
  tap(part, e) {
    const [was, when] = this.tapped;
    this.tapped = [part, e.timeStamp];
    if (was === part && e.timeStamp - when < TWICE) {
      this.tapped = [null, 0];
      this.close();
      return this.windows.toggle(part);
    }
    const again = this.at === part;
    this.close();
    if (!again) this.open(part);
  }

  /** Writes the keys again, and the menu where it is open. */
  render() {
    const { parts = [], worked, solids } = this.windows;
    parts.forEach((part, i) => {
      const key = (this.keys[i] ??= this.key(i));
      const [x, y, w] = part.box;
      const name = this.windows.name(part);
      if (key.textContent !== name) key.textContent = name;
      key.title = `${name}: tap for the views · double tap ${this.windows.now.parts.length > 1 ? 'for the whole window · drag onto another view to change places' : 'for several views'}`;
      key.classList.toggle('worked', parts.length > 1 && part === (worked ?? solids.eye));
      Object.assign(key.style, { top: `${y}px`, right: `${innerWidth - x - w}px`, maxWidth: `${w - 24}px` });
      key.hidden = false;
    });
    this.keys.forEach((key, i) => (key.hidden = i >= parts.length));
    // The view may lie in another place now, or its part show another kind of view.
    if (this.at && parts.includes(this.at)) this.menu.follow(this.keys[(this.i = parts.indexOf(this.at))]);
    else if (this.at) this.at = parts[this.i] ?? (this.close(), null);
    if (this.at) this.menu.fill();
  }

  open(part) {
    const { windows } = this;
    this.i = windows.parts.indexOf(part);
    if (flat(part) && windows.worked !== part) windows.work(this.i);
    this.at = windows.parts[this.i];
    if (inSpace(this.at)) windows.solids.eye = this.at;
    this.kept = windows.keptNames();
    this.kind = null; // the drawings listed: those of the kind in sight
    this.menu.hang(this.keys[this.i], () => this.parted(), (width) => {
      const [x, y, w] = this.at.box;
      return innerWidth > 640 ? [x + w - RIGHT - width, y + DOWN] : [10, y + DOWN];
    });
  }

  close() {
    return this.menu.close();
  }

  /** Closes and then does something with the part. */
  away(act) {
    const { at } = this;
    return () => (this.close(), act(at));
  }

  parted() {
    const { at, windows } = this;
    const seen = inSpace(at);
    return {
      sub: windows.name(at),
      rows: [this.split(), ...(windows.looks(at) ? [...this.looks(seen), this.colours(), ...this.xray(), ...this.lights()] : []), ...(seen ? [this.places(), ...this.camera()] : []), ...this.drawn(), this.shows(), this.picked()],
      foot: this.foot(seen),
    };
  }

  /** How the window is split; on a phone the drawn figures too, which have no room at the foot there. */
  split() {
    const { windows } = this;
    const { now } = windows;
    const shapes = Object.entries(SHAPES).filter(([shape]) => !windows.hidden.includes(shape)).map(([shape, { name, x, y }]) =>
      h('button', { class: 'shape', 'data-shape': shape, 'aria-label': name, title: name, 'aria-pressed': String(!now.own && now.shape === shape), onclick: () => windows.shape(shape) }, picture({ shape, x, y })));
    const own = windows.own.filter((o) => !windows.hidden.includes(`own:${o.name}`)).map((o) =>
      key(o.name, () => windows.use(o), { title: o.name, 'aria-pressed': String(now.own === o.name) }));
    const more = key('Own …', () => {
      const anchor = this.keys[this.i];
      this.close();
      this.sets.show(anchor);
    }, { title: 'Set-ups of your own, and which ones are offered here' });
    return row('Window', [joined(shapes, true), ...own, more, ...(inSpace(this.at) ? [this.figures('small')] : [])]);
  }

  /** Whether the view still wears the look that is pointed at, and got no other in another way since, as from a kept view. */
  tries() {
    const { tried } = this;
    return Boolean(tried) && JSON.stringify(tried.at.dress) === tried.wears;
  }

  /** What the view wears; while a look is only pointed at, what it wore before. As it comes 3D shows the model, and a drawing has its lines alone. */
  get dress() {
    return (this.tries() ? this.tried.was : this.at.dress) ?? { style: flat(this.at) ? 'drawing' : 'model' };
  }

  wear(dress) {
    const { at, windows } = this;
    this.leave();
    windows.wears(at, dress, true);
    windows.keep();
    this.render();
  }

  /** The view shows a look while it is pointed at. */
  point(dress) {
    this.leave();
    if (!this.at) return;
    this.tried = { at: this.at, was: this.at.dress };
    this.windows.wears(this.at, dress);
    this.tried.wears = JSON.stringify(this.at.dress);
  }

  leave() {
    const { tried } = this;
    const still = this.tries();
    this.tried = null;
    clearTimeout(this.rests);
    if (still) this.windows.wears(tried.at, tried.was);
  }

  /** The view in hand in another look of the list, as it is typed: `look_see_through`, by its command's id (looks.js). */
  typed(id) {
    const at = this.windows.worked;
    if (!at || !this.windows.looks(at)) return false;
    this.leave();
    this.windows.wears(at, dressed(id, at.dress, flat(at)), true);
    this.render();
    return true;
  }

  /** A small picture of the model. */
  look(place, dress, { run, ...attrs }) {
    if (this.shown(dress) !== dress.light) dress = { ...dress, light: this.shown(dress) };
    const el = atOnce(pictured({ ...attrs, look: h('canvas') }), run);
    this.windows.solids.portrait(el.querySelector('canvas'), place, dress);
    return el;
  }

  looks(seen) {
    const { style } = this.dress;
    const pictures = inSpace(this.at); // only 3D on the screen has the small ones
    const one = ([id, name, title]) => {
      const dress = id === style ? this.dress : dressed(id, this.dress, flat(this.at));
      const point = () => id !== style && this.point(dress);
      const rest = (e) => e.pointerType === 'mouse' && !e.buttons && (this.leave(), (this.rests = setTimeout(point, RESTS)));
      const [run, more] = [() => this.wear(dress), { onpointerenter: rest, onpointerleave: () => this.leave(), onblur: () => this.leave() }];
      const el = pictures ? this.look(PERSPECTIVE, dress, { name, title, on: id === style, run, more }) : atOnce(key(name, null, { title, 'aria-pressed': String(id === style), ...more }), run);
      // The keyboard's focus does as the pointer does; the focus that a press gives does not.
      el.addEventListener('focus', () => el.matches(':focus-visible') && point());
      return el;
    };
    const all = row('Look', looks(flat(this.at)).map(([what, all]) => {
      const group = h('div', { class: 'looks', role: 'group', 'aria-label': what }, `<small>${what}</small>`);
      group.append(...all.map(one));
      return group;
    }), pictures);
    if (!seen) return [all];
    const [told, ...rows] = this.widths();
    all.append(told); // in the line of the word, as a row of its own made the window longer than a phone
    return [all, ...rows];
  }

  /** What the colours go by, where the solids have some. */
  colours() {
    const { style, by = 'role', ...rest } = this.dress;
    if (style !== 'element') return null;
    // A drawing may be the first to need the solids: what they can go by is known when those are there.
    if (!this.windows.solids.labels.length) this.windows.solids.ready().then(() => this.render(), () => {});
    return row('Colours', this.windows.solids.labels.map(({ id, name }) => key(name, () => this.wear({ ...rest, style, by: id }), { 'aria-pressed': String(by === id), title: `Coloured by ${name}` })));
  }

  /** How much of the faces X-ray has, how white they are, and how what lies farther off fades. */
  xray() {
    const { style } = this.dress;
    if (style !== 'x-ray') return [];
    return this.pair('xray', FACES, faces(this.dress), (more) => ({ ...this.dress, ...more }), '%', (name) => ({ Faces: 'How much there is of the faces', White: 'How white the faces are', Depth: 'How much what lies farther off fades' })[name]);
  }

  /** How wide the lines of its look are, round the solids and within them. */
  widths() {
    const { style = 'model', lines = wide(this.dress), ...rest } = this.dress;
    const told = this.fold('lines', `Lines ${lines[0] ? `${lines[0]} · ` : ''}${Math.round(lines[1] * 10) / 10} px`, 'How wide the lines are, round the solids and within them');
    told.classList.add('told');
    if (!this.unfolded.has('lines')) return [told];
    const rows = SHADES.includes(style) ? LINES : LINES.map((of) => of.with(1, of[0] === 'Edges' ? 0.5 : 0)); // without a shade the edges are all there is to see
    return [told, ...this.pair('lines', rows, lines, (more) => ({ style, lines, ...rest, ...more }), 'px', (name) => (name === 'Outline' ? 'How wide the outline is' : 'How wide the edges are'))];
  }

  /** A slider for each of the two numbers of `name` in a look, with the number beside it to type: the view follows while one is drawn. */
  pair(name, rows, now, lit, unit, says) {
    return rows.map(([label, min, max, title, step = 1], i) => {
      const to = (e) => lit({ [name]: now.with(i, Math.min(max, Math.max(min, Number(e.target.value)))) });
      const own = { min, max, step, value: String(Math.round(now[i] / step) * step), title, onchange: (e) => this.wear(to(e)) };
      const typed = h('input', { type: 'number', ...own, 'aria-label': `${says(label)}, ${unit}` });
      const oninput = (e) => ((typed.value = e.target.value), this.windows.wears(this.at, to(e)));
      return row(label, [h('input', { type: 'range', ...own, 'aria-label': says(label), oninput }), typed, h('span', { class: 'unit' }, unit)]);
    });
  }

  /** The light that a look has on this screen: on a phone or tablet the sun waits for a press on it (V586). */
  shown({ light }) {
    return light === 'sun' && !this.windows.solids.sunny ? 'soft' : light;
  }

  /** Another light. Where the view has the sun already, Sun and Soft only show it on this screen or not: the view stays as its file has it. */
  light(id, lit) {
    const { at, windows } = this;
    const { solids } = windows;
    const was = solids.sunny;
    if (id !== 'drawing') solids.sunny = id === 'sun' || !FINGER;
    if (solids.sunny !== was) for (const part of windows.now.parts) if (part !== at && part.dress?.light === 'sun') windows.wears(part, part.dress);
    if (this.dress.light !== 'sun' || id === 'drawing' || (id === 'soft' && !FINGER)) return this.wear(lit({ light: id }));
    windows.wears(at, this.dress);
    this.render();
  }

  /** Where the light comes from, for the sun which way it stands, and how its shadows are. */
  lights() {
    const { style = 'model', light = 'soft', sun = [200, 45], shadows = [100, 0], ...rest } = this.dress;
    if (!SHADES.includes(style)) return [];
    const lit = (more) => ({ style, light, sun, shadows, ...rest, ...more });
    const shown = this.shown({ light });
    const keys = LIGHTS.map(([id, name, title]) => key(name, () => this.light(id, lit), { 'aria-pressed': String(id === shown), title }));
    // How far the picture is that grows finer in a light, and how long it took.
    const fine = h('output', { class: 'finer' });
    const { settle } = this.windows.solids;
    settle.tells = (says) => (fine.textContent = says);
    settle.tells(settle.says);
    const sky = shown === 'sun' ? this.pair('sun', SUN, sun, lit, '°', (name) => `The sun: ${name.toLowerCase()}`) : [];
    const more = [...sky, ...this.pair('shadows', SHADOWS, shadows, lit, '%', (name) => (name === 'Shadows' ? 'How strong shadows are' : 'How warm shadows are')), fine];
    const open = this.unfolded.has('light');
    return [row('Light', [joined(keys), this.fold('light', 'Adjust', shown === 'sun' ? 'The way of the sun, and how strong and warm shadows are' : 'How strong and warm shadows are')]), ...(open ? more : [])];
  }

  places() {
    const { at, windows } = this;
    const from = row('From', places(windows.s.views).map(({ name, place, says }) =>
      this.look(place, this.dress, { name, title: says, on: at.place === place && !at.turned && !at.cut, run: () => windows.show(at, { place }) })), true);
    from.append(this.round());
    return from;
  }

  /** The camera the view looks through: one key tells it, and opens what sets it. Which layers the view leaves out is the Layers window's. */
  camera() {
    const { at, windows } = this;
    const has = windows.solids.camera(at);
    if (!has) return [];
    const { lens, upright, format } = has;
    const set = (change) => () => (windows.solids.camera(at, change), windows.keep(), this.menu.again());
    const shape = FORMATS.find(([, to]) => String(format) === String(to))?.[0];
    const says = [lens === undefined ? 'Parallel' : `${lens} mm`, ...(upright && lens !== undefined ? ['upright'] : []), ...(format ? [shape] : [])].join(' · ');
    const told = row('Camera', [this.fold('camera', says, 'Its lens, and the shape of the picture')]);
    if (!this.unfolded.has('camera')) return [told];
    return [
      told,
      row('Lens', [
        joined(LENSES.map((mm) => key(String(mm), set({ lens: mm }), { 'aria-pressed': String(lens === mm), title: `A lens of ${mm} mm: ${mm < 35 ? 'wide' : mm < 70 ? 'as the eye sees' : 'a detail from afar'}` }))),
        key('Upright', set({ upright: !upright }), { 'aria-pressed': String(upright && lens !== undefined), disabled: lens === undefined || null, title: 'Upright lines stay upright, looking up or down' }),
      ]),
      row('Format', [joined(FORMATS.map(([name, to]) => key(name, set({ format: to }), { 'aria-pressed': String(String(format) === String(to)), title: to ? `A picture ${name === 'Square' ? 'as wide as it is high' : name}` : 'As wide as the window' })))]),
    ];
  }

  /** A key that opens the rows `id` under its own, and closes them; they stay so for the next view too. */
  fold(id, says, title) {
    const open = this.unfolded.has(id);
    const turn = () => (this.unfolded[open ? 'delete' : 'add'](id), this.menu.again());
    return key(says, turn, { class: 'fold', 'aria-expanded': String(open), title });
  }

  /** Goes round slowly, until the view is touched or the key is pressed again. */
  round() {
    const { solids } = this.windows;
    const on = solids.trips.rounds(this.at);
    return key('Go round', this.away((at) => (on ? solids.trips.stop(at) : solids.round(at, { forever: true }))), {
      class: 'round', 'aria-pressed': String(on), title: 'Once round in 24 seconds, about what is picked or the whole model, on and on; a touch or Escape stops it',
    });
  }

  /** The project's drawings: their kinds with how many there are, and under them the names of the kind chosen. */
  drawn() {
    const { at, windows } = this;
    const held = drawings(windows.s.sheets);
    const kinds = KINDS.map(([kind, label]) => [label, [...standing(windows.s.views, held, kind), ...held.filter((sh) => sh.seen === kind && !sh.stands)]]).filter(([, of]) => of.length);
    const shows = (sh) => this.away((at) => (sh.id ? windows.show(at, { sheet: sh.id }) : windows.showStanding(at, sh)));
    const live = DISPLAY.available();
    const here = (sh) => sh.id !== undefined && sh.id === (at.cut ?? at.sheet); // one that is not made yet has none
    const own = at.live ? 'Live' : kinds.find(([, of]) => of.some(here))?.[0];
    const chosen = this.kind ?? own ?? kinds.find(([, of]) => of.length > 1)?.[0];
    const keys = kinds.map(([label, of]) => {
      const pick = of.length === 1 ? shows(of[0]) : () => ((this.kind = label), this.menu.again());
      return h('button', { title: of.length === 1 ? of[0].name : label, 'aria-pressed': String(label === chosen), onclick: pick }, `${word(label)} <small>${of.length}</small>`);
    });
    // A view without solids has no places to look from, so this is its way to them.
    if (!inSpace(at)) keys.push(key('3D', () => windows.show(this.at, windows.left()), { title: 'The solids, as you left them' }));
    if (live) keys.push(key('Live', () => ((this.kind = 'Live'), this.menu.again()), { 'aria-pressed': String(chosen === 'Live'), title: 'A call or a video that runs in another tab or window, shown here while you draw' }));
    const of = kinds.find(([label]) => label === chosen)?.[1] ?? [];
    const names = chosen === 'Live'
      ? [key('A tab or window of this computer', this.away((at) => windows.share(at)), { class: 'does' })]
      : of.map((sh) => key(sh.name, shows(sh), { 'aria-pressed': String(here(sh)), title: sh.name }));
    const list = h('div', { role: 'group', 'aria-label': chosen, class: 'names' });
    list.append(...names);
    return [kinds.length ? row('Drawing', keys) : row('Drawing', [h('span', { class: 'none' }, 'No drawings yet.'), ...keys]), names.length ? list : null];
  }

  /** What a drawing made from the solids shows of them, each switched by a tap. */
  shows() {
    const { at, windows } = this;
    const shows = windows.s.sheets.find((sh) => sh.id === at.sheet)?.shows;
    if (!shows) return null;
    const one = (text, is, field, title) => is === undefined ? [] : [key(text, () => windows.row({ [field]: !is }), { 'aria-pressed': String(is), title })];
    const cuts = ['section', 'plan'].includes(windows.s.sheets.find((sh) => sh.id === at.sheet).seen);
    return row('Shows', [
      ...one('Beyond the cut', shows.beyond, 'beyond', 'What lies behind the cut, in fine lines'),
      ...one('Hidden lines', shows.hidden, 'hidden_lines', 'What lies hidden behind other parts, dashed'),
      ...(cuts ? [key('In 3D', this.away((at) => windows.show(at, { place: PERSPECTIVE, cut: at.sheet })), { title: 'The solids cut open there, in perspective' })] : [])]);
  }

  /** What a view shows of the one thing that is picked; the menu of a drawing takes it in hand. */
  picked() {
    const { at, windows } = this;
    if (!flat(at) && !inSpace(at)) return null;
    const here = windows.s.points[flat(at) ? 'drawing' : 'space'];
    return row('Picked', [key('Points', () => windows.send({ do: 'points', here: !here, space: !flat(at) }), { 'aria-pressed': String(here), title: 'Its ends, corners, middles and centre (F9 in all views)' })]);
  }

  figures(cls) {
    const { figures, ...dress } = this.dress;
    return key('Drawings', () => this.wear({ style: 'model', ...dress, figures: !figures }), {
      class: cls, 'aria-pressed': String(!!figures), 'aria-label': 'Show the drawings', title: 'What is drawn on the plans, sections and elevations, in its place',
    });
  }

  /** The scene that stands, with the one before and the next, and the key that keeps the view as one. All of them by name are in their
   * window (scenes.js), which the name opens. */
  foot(seen) {
    const { at, windows } = this;
    const { solids } = windows;
    const names = solids.on ? solids.names : this.kept;
    const now = at.kept ?? at.scene;
    const go = (by, sign, says) => {
      const to = beside(names, now, by);
      return h('button', { class: `step ${sign}`, 'aria-label': says, title: to ? `${says}: ${to}` : says, disabled: to === undefined || to === at.kept || null, onclick: () => windows.show(at, { kept: to }) }, icon('down', 18));
    };
    const all = this.away(() => windows.s.scenes || windows.send({ do: 'run', id: 'view' }));
    const scene = h('div', { role: 'group', 'aria-label': 'Scene', class: 'kept' });
    if (names.length) scene.append(go(-1, 'left', 'The scene before'), key(now ?? `${names.length} ${names.length === 1 ? 'scene' : 'scenes'}`, all, { class: 'all', title: 'All scenes, in their window' }), go(1, 'right', 'The next scene'));
    const as = (name) => keepScene(windows, at, name) && windows.keep();
    const asks = (e) => askName(e.currentTarget, names, as, () => this.menu.fill());
    const keep = seen && h('button', { class: 'does keep', title: 'Keep this view as a scene', onclick: asks }, `Keep this<span class="wide"> view</span>`);
    return [scene, keep, h('span', { class: 'gap' }), seen && this.figures('wide')];
  }
}
