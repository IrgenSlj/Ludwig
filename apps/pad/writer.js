// The note field: a bare text field over the note or the dimension's number being typed, placed and sized from the
// pad's view. The pad owns the text; the field sends it as it changes, with its widest line measured in em, and ends
// it on Escape or Ctrl Enter (Enter alone for one line). A tap on the sheet ends it too, through the pad.

import { NOTE_FAMILY, NOTE_LINE } from './parts.js';

const EM = 100;
/** The font whose cursor stands in a typewriter's cells; the letters themselves are the pad's. */
const CELLS = 'ui-monospace, Menlo, Consolas, monospace';

export class Writer {
  /** `field` is a textarea; `send(cmd)` runs a pad command. */
  constructor(field, send) {
    this.field = field;
    this.send = send;
    this.g = document.createElement('canvas').getContext('2d');
    this.g.font = `${EM}px ${CELLS}`;
    this.cell = this.g.measureText('0').width / EM;
    this.g.font = `${EM}px ${NOTE_FAMILY}`;
    this.editing = null;
    this.m = [1, 0, 0, -1, 0, 0];
    field.addEventListener('input', () => this.typed());
    field.addEventListener('keydown', (e) => {
      const enter = e.key === 'Enter' && (e.ctrlKey || e.metaKey || this.editing?.line);
      if (e.key === 'Escape' || enter) {
        e.preventDefault();
        e.stopPropagation();
        this.send({ do: 'finish' });
      }
    });
  }

  /** The widest line, in em. */
  width(text) {
    return Math.max(0, ...text.split('\n').map((l) => this.g.measureText(l).width)) / EM;
  }

  typed() {
    const text = this.field.value;
    this.send({ do: 'text', text, width: this.width(text) });
    this.place();
  }

  /** Shows the field for the chrome's `status.editing` (or hides it), in `ink`. */
  show(editing, ink) {
    const was = this.editing;
    this.editing = editing;
    if (!editing) {
      this.field.classList.remove('on');
      if (document.activeElement === this.field) this.field.blur();
      return;
    }
    // A dimension's number moves to stay centred as it is typed: only a move to other text is a new field.
    const moved = !was || was.at[0] !== editing.at[0] || was.at[1] !== editing.at[1];
    const fresh = !was || was.em !== editing.em || (moved && editing.text !== this.field.value);
    if (fresh) this.field.value = editing.text;
    const { cell } = editing, s = this.field.style;
    s.color = cell ? 'transparent' : ink;
    s.caretColor = ink;
    s.fontFamily = cell ? CELLS : '';
    s.letterSpacing = cell ? `${cell - this.cell}em` : '';
    this.field.classList.add('on');
    this.place();
    if (fresh) {
      this.field.focus({ preventScroll: true });
      this.field.setSelectionRange(this.field.value.length, this.field.value.length);
    }
  }

  /** The view moved: sheet units to CSS px, `[a, b, c, d, e, f]`. */
  view(m) {
    this.m = m;
    if (this.editing) this.place();
  }

  place() {
    const { at, em, cell } = this.editing;
    const [a, b, c, d, e, f] = this.m;
    const px = em * Math.hypot(a, b);
    const lines = this.field.value.split('\n').length;
    const s = this.field.style;
    s.left = `${a * at[0] + c * at[1] + e}px`;
    s.top = `${b * at[0] + d * at[1] + f}px`;
    s.fontSize = `${px}px`;
    s.lineHeight = String(NOTE_LINE);
    const cells = cell && cell * Math.max(...this.field.value.split('\n').map((l) => [...l].length));
    s.width = `${((cell ? cells : this.width(this.field.value)) + 1) * px}px`;
    s.height = `${lines * NOTE_LINE * px}px`;
  }
}
