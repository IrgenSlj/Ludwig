// The note field: a bare text field over the note or the dimension's number being typed, placed and sized from the
// pad's view. The pad owns the text; the field sends it as it changes, with its widest line measured in em, and ends
// it on Escape or Ctrl Enter (Enter alone for one line). A tap on the sheet ends it too, through the pad. A line that
// grows wider than the pad lets it (`editing.wrap`) is broken between two words, or anywhere where there is no space.

import { NOTE_FAMILY, NOTE_LINE } from './parts.js';

const EM = 100;
/** Under this the browser of a phone enlarges the whole page for a field, and leaves it so, px (V493). */
const LEAST = 16;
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
    field.addEventListener('input', (e) => this.typed(e.isComposing));
    field.addEventListener('keydown', (e) => {
      const enter = e.key === 'Enter' && (e.ctrlKey || e.metaKey || this.editing?.line);
      if (e.key === 'Escape' || enter) {
        e.preventDefault();
        e.stopPropagation();
        // A number is let go by Escape as it was; a note keeps what was written.
        this.send({ do: e.key === 'Escape' && this.editing?.line ? 'cancel' : 'finish' });
      }
    });
  }

  /** The widest line, in em. */
  width(text) {
    return Math.max(0, ...text.split('\n').map((l) => this.g.measureText(l).width)) / EM;
  }

  /** What each letter lacks, in em, to stand in the field as it is measured and painted: a system's font is spaced wider
   *  the smaller it is shown. */
  spacing(px) {
    const probe = 'nnnnnnnnnn', font = this.g.font, wide = this.width(probe);
    this.g.font = `${px}px ${NOTE_FAMILY}`;
    const shown = this.g.measureText(probe).width / px;
    this.g.font = font;
    return (wide - shown) / probe.length;
  }

  /** The line the cursor is in, broken where it is wider than `most` em. */
  wrap(most) {
    const at = this.field.selectionStart;
    let text = this.field.value, caret = at;
    let from = at && text.lastIndexOf('\n', at - 1) + 1;
    for (;;) {
      const end = (text + '\n').indexOf('\n', from), line = text.slice(from, end);
      if (this.width(line.trimEnd()) <= most) break;
      const letters = [...line];
      let fits = letters.length - 1;
      while (fits > 1 && this.width(letters.slice(0, fits).join('').trimEnd()) > most) fits--;
      const room = letters.slice(0, fits).join(''), space = line.lastIndexOf(' ', room.length);
      const cut = from + (space > 0 ? space : room.length);
      const skip = text[cut] === ' ' ? 1 : 0;
      text = `${text.slice(0, cut)}\n${text.slice(cut + skip)}`;
      if (caret > cut) caret += 1 - skip;
      from = cut + 1;
    }
    if (text === this.field.value) return;
    this.field.value = text;
    this.field.setSelectionRange(caret, caret);
  }

  typed(composing) {
    if (!this.editing) return; // what was put together from two keys may arrive once the field is shut
    if (this.editing.wrap && !composing) this.wrap(this.editing.wrap);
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
    if (cell) s.letterSpacing = `${cell - this.cell}em`;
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
    const shown = em * Math.hypot(a, b);
    // There small letters are set larger and the field is made smaller as a whole.
    const px = matchMedia('(pointer:coarse)').matches ? Math.max(shown, LEAST) : shown;
    const lines = this.field.value.split('\n').length;
    const s = this.field.style;
    s.left = `${a * at[0] + c * at[1] + e}px`;
    s.top = `${b * at[0] + d * at[1] + f}px`;
    s.fontSize = `${px}px`;
    s.transform = px === shown ? '' : `scale(${shown / px})`;
    if (!cell) s.letterSpacing = `${this.spacing(px)}em`;
    s.lineHeight = String(NOTE_LINE);
    const cells = cell && cell * Math.max(...this.field.value.split('\n').map((l) => [...l].length));
    s.width = `${((cell ? cells : this.width(this.field.value)) + 1) * px}px`;
    s.height = `${lines * NOTE_LINE * px}px`;
  }
}
