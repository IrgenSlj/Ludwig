// The window of the project's lists (design system, `Layers`; V267, V276) and its key: three signs at its foot, for the sketches,
// the drawings and the layers, and over them the list of the one that is outlined (sheetlist.js, layerlist.js). A mode has the one
// it was left with: at first Sketch shows the sketches, 2D the drawings and 3D the layers.

import { h, joined } from './dom.js';
import { keyIcon } from './icons.js';
import { key } from './keys.js';
import { LayerList } from './layerlist.js';
import { PanelFrame } from './panelframe.js';
import { SheetList } from './sheetlist.js';

const TITLE = 'Layers, drawings and sketches (Ctrl 3)';
/** Each list by its sign and its name, and the least width it needs, px: a sketch has all its settings in its row. */
const LISTS = { sketches: ['trace', 'Sketches', 372], drawings: ['figure', 'Drawings', 0], layers: ['layers', 'Layers', 316] };
const FIRST = { sketch: 'sketches', design: 'drawings', '3d': 'layers' };

export class Lists {
  /** `side` holds the window; `send(cmd)` runs a pad command; `held()` tells how much lies on each layer; `grid()` opens the
   * window of the grid; `space(change)` is the view of 3D last touched (layerlist.js); `draw(sheet)` shows a sheet to draw on, also from 3D;
   * `over()` lays a sketch over the model, if it is what one sees; `behind()` keeps what shows behind the sketch
   * in hand as a picture on it; `screen` is what is shared under the drawing; `hung` is what keeps the files of a sketch (hung.js). */
  constructor(side, send, { held, grid, space, draw, over, behind, screen, hung }) {
    Object.assign(this, { draw, over, behind, on: false, state: null, mode: 'design', last: { ...FIRST }, told: null });
    const toggle = () => this.toggle();
    this.key = key(false, { id: 'layers-key', title: TITLE, 'aria-label': TITLE, 'aria-controls': 'layers', onclick: toggle }, keyIcon('layers'));
    this.el = h('div', { id: 'layers', class: 'popup', role: 'group', 'aria-label': 'Lists' });
    document.body.append(this.el);
    this.frame = new PanelFrame(side, this.el, { id: 'layers', name: 'Layers', sign: keyIcon('layers'), key: this.key, toggle, way: 'left', thirds: 2, busy: () => this.of.layers.drag?.moves });
    this.signs = joined(Object.entries(LISTS).map(([id, [sign, name]]) =>
      h('button', { 'data-list': id, title: name, 'aria-label': name, onclick: () => this.pick(id) }, keyIcon(sign, true))), true);
    this.signs.role = 'group';
    this.signs.ariaLabel = 'Lists';
    this.frame.rows.after(this.signs); // at the foot, where they stay as the lists grow
    const sheets = new SheetList(this, send, screen, hung);
    this.of = { sketches: sheets, drawings: sheets, layers: new LayerList(this, send, held, grid, space) };
    this.el.addEventListener('keydown', (e) => e.stopPropagation()); // a key typed here is not a tool's
  }

  /** The list that shows. */
  get now() {
    return this.last[this.mode];
  }

  toggle() {
    if (this.frame.bring()) return;
    this.on = !this.on;
    this.close();
    if (this.state) this.render(this.state);
  }

  /** Shows a list, and opens the window for it. */
  pick(id) {
    this.last[this.mode] = id;
    this.on = true;
    this.close();
    if (this.state) this.render(this.state);
  }

  render(s) {
    this.state = s;
    this.mode = s.prefs.mode in FIRST ? s.prefs.mode : 'design';
    for (const list of new Set(Object.values(this.of))) list.render(s);
    if (this.on) this.fill();
    else this.told = null;
    this.frame.show(this.on);
  }

  /** Another view was touched, or is called otherwise. */
  again() {
    if (this.on && this.state) this.render(this.state);
  }

  fill() {
    const { now } = this;
    const [, name, own] = LISTS[now];
    const anew = this.told !== now;
    this.told = now;
    if (anew) {
      this.frame.title.textContent = name;
      this.frame.own = own;
      this.el.dataset.list = now;
      for (const b of this.signs.children) b.setAttribute('aria-pressed', String(b.dataset.list === now));
    }
    this.of[now].fill(anew);
  }

  /** Closes the settings that stand beside it; says whether any were open. */
  close() {
    return this.of.layers.close() || this.of.drawings.close();
  }
}
