// The command line (V150): a key at the bottom right and the small window it opens, which stays until the key is pressed
// again. What a word means, what is answered and which keys rest meanwhile is the pad's (`pad/line.rs`); here a letter
// typed on the sheet goes into the field, and Enter or a space sends what stands in it.

import { h } from './dom.js';
import { keyIcon } from './icons.js';
import { key } from './keys.js';

const TITLE = 'Command line: type a command, then Enter or space';

export class CommandLine {
  /** `send(cmd)` runs a pad command; `act(id)` runs one by its id as its key does, for what only the page can do. */
  constructor(el, send, act) {
    this.el = el;
    this.send = send;
    this.act = act;
    this.asked = 0; // the last thing the page was asked to do
    this.typing = false; // whether letters go to the line
    this.log = h('div', { class: 'log', role: 'log', 'aria-label': 'Typed and answered' });
    this.now = h('span', { class: 'now' });
    this.field = h('input', {
      type: 'text', 'aria-label': 'Command', spellcheck: 'false', autocomplete: 'off', autocapitalize: 'off', enterkeyhint: 'go',
    });
    const row = h('label', { class: 'ask' });
    row.append(this.now, this.field);
    el.append(this.log, row);
    // A space ends a word as Enter does; read here, as a phone's keyboard names no key.
    this.field.addEventListener('input', () => this.field.value.includes(' ') && this.enter());
    this.field.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') this.enter();
      else if (e.key === 'Escape' && this.field.value) this.field.value = '';
      else return;
      e.preventDefault();
      e.stopPropagation();
    });
    this.key = key(false, { id: 'line-key', hidden: '', title: TITLE, 'aria-label': TITLE, 'aria-controls': el.id, onclick: () => this.toggle() }, keyIcon('command_line'));
    document.body.append(this.key);
  }

  toggle() {
    const open = !this.el.classList.contains('on');
    this.send({ do: 'line', open });
    this.el.classList.toggle('on', open); // now, as the field of a window out of sight takes no caret
    if (open) this.field.focus();
  }

  enter() {
    const text = this.field.value;
    this.field.value = '';
    this.send({ do: 'typed', text });
  }

  /** Takes a key pressed outside the field, if it is the line's: a character goes into the field, and Enter is sent from
   * it. On a button Enter and the space bar are the button's. */
  takes(e, onSheet) {
    if (!this.typing || e.ctrlKey || e.metaKey || e.altKey) return false;
    if (!onSheet && (e.key === 'Enter' || e.key === ' ')) return false;
    if (e.key === 'Enter') {
      e.preventDefault();
      this.enter();
      return true;
    }
    if (e.key.length !== 1) return false;
    this.field.focus(); // the browser then puts the character where the caret is
    return true;
  }

  /** Whether a key pressed in the field is meant for the sheet: with nothing typed yet, a chord, Esc, Tab or Delete. Not
   * Backspace, which is held to clear a word and would go on to what is selected. */
  passes(e) {
    if (e.target !== this.field || this.field.value) return false;
    return e.ctrlKey || e.metaKey || ['Escape', 'Tab', 'Delete'].includes(e.key);
  }

  render(s) {
    const { line } = s;
    const open = Boolean(line?.open);
    this.typing = open && !s.presenting;
    this.key.hidden = !line;
    this.key.setAttribute('aria-expanded', String(open));
    this.key.setAttribute('aria-pressed', String(open));
    this.el.classList.toggle('on', open);
    document.body.classList.toggle('has-line', Boolean(line));
    document.body.classList.toggle('line-open', open);
    if (!line) return;
    this.now.textContent = line.command ? `${line.command}:` : '›';
    this.field.placeholder = line.command ? '' : 'Type a command';
    const said = line.said.map((l) => l.text).join('\n');
    if (said !== this.said) {
      this.said = said;
      this.log.replaceChildren(...line.said.map((l) => {
        const p = h('p', { class: l.typed ? 'typed' : '' });
        p.textContent = l.text;
        return p;
      }));
      this.log.scrollTop = this.log.scrollHeight;
    }
    const asked = line.asked ?? 0;
    if (asked === this.asked) return;
    this.asked = asked;
    if (asked) this.act(line.ask);
  }
}
