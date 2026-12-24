// The command line (V150): a key at the bottom right and the small window it opens, which stays until the key is pressed
// again. What a word means, what is answered and which keys rest meanwhile is the pad's (`pad/line.rs`); here a letter
// typed on the sheet goes into the field, and Enter or a space sends what stands in it.

import { esc, h } from './dom.js';
import { keyIcon } from './icons.js';
import { key } from './keys.js';

const TITLE = 'Command line: type a command, then Enter or space';

/** The signs of a place that many keyboards type with Alt, which is then no chord. */
const sign = (e) => e.altKey && ['@', '<'].includes(e.key);

/** A name with the letters it is typed by underlined: `short` counts only letters and digits, as a typed word does. */
function underlined(name, short) {
  let [left, at] = [[...short].length, 0];
  for (const c of name) {
    if (!left) break;
    if (/[a-z0-9]/i.test(c) || c > '\x7f') left--;
    at += c.length;
  }
  return `<u>${esc(name.slice(0, at))}</u>${esc(name.slice(at))}`;
}

export class CommandLine {
  /** `send(cmd)` runs a pad command; `act(id)` runs one by its id as its key does, for what only the page can do. */
  constructor(el, send, act) {
    this.el = el;
    this.send = send;
    this.act = act;
    this.asked = 0; // the last thing the page was asked to do
    this.typing = false; // whether letters go to the line
    this.log = h('div', { class: 'log', role: 'log', 'aria-label': 'Typed and answered' });
    this.wants = h('div', { class: 'wants' });
    this.options = h('div', { class: 'options', role: 'group', 'aria-label': 'What can be set' });
    this.now = h('span', { class: 'now' });
    this.field = h('input', {
      type: 'text', 'aria-label': 'Command', spellcheck: 'false', autocomplete: 'off', autocapitalize: 'off', enterkeyhint: 'go',
    });
    const row = h('label', { class: 'ask' });
    row.append(this.now, this.field);
    el.append(this.log, this.wants, this.options, row);
    // A space ends a word as Enter does; read here, as a phone's keyboard names no key.
    this.field.addEventListener('input', () => (this.field.value.includes(' ') ? this.enter() : this.letters()));
    this.field.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') this.enter();
      else if (e.key === 'Escape' && this.field.value) this.letters('');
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

  /** Tells what is typed so far, for what it may become; with `text`, that stands in the field. */
  letters(text = this.field.value) {
    this.field.value = text;
    this.send({ do: 'typing', text });
  }

  /** Takes a key pressed outside the field, if it is the line's: a character goes into the field, and Enter is sent from
   * it. On a button Enter and the space bar are the button's. */
  takes(e, onSheet) {
    if (!this.typing || (e.ctrlKey || e.metaKey || e.altKey) && !sign(e)) return false;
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
    if (e.target !== this.field || this.field.value || sign(e)) return false;
    return e.ctrlKey || e.metaKey || ['Escape', 'Tab', 'Delete'].includes(e.key);
  }

  /** What the tool in hand wants, and what can be set of it, or while a word is typed the commands it may become: each a
   * key that types its name, the letters that are enough underlined. */
  offer(say, settings, offers) {
    const now = JSON.stringify([say, settings, offers]);
    if (now === this.offered) return;
    this.offered = now;
    this.wants.textContent = say;
    const option = (name, short, pressed, value = '') => {
      const b = h('button', { type: 'button', onclick: () => this.send({ do: 'typed', text: name }) });
      if (pressed != null) b.setAttribute('aria-pressed', String(pressed));
      b.innerHTML = `${underlined(name, short)}${esc(value)}`;
      return b;
    };
    const commands = offers.map((o) => {
      const b = option(o.name, '', null, o.short && ` ${o.short}`);
      b.addEventListener('click', () => { this.field.value = ''; });
      return b;
    });
    this.options.replaceChildren(...commands.length ? commands : settings.flatMap((t) => {
      if (t.ways) return t.ways.map((w, i) => option(w.name, w.short, i === t.on));
      if (!t.unit) return option(t.name, t.short, t.is);
      const n = t.number == null ? '…' : Number(t.number.toPrecision(10));
      const b = option(t.name, t.short, null, { length: ` ${n} mm`, angle: ` ${n}°`, scale: ` 1:${n}` }[t.unit] ?? ` ${n}`);
      b.addEventListener('click', () => this.field.focus()); // for the number it asks for then
      return b;
    }));
    document.body.style.setProperty('--line', `${this.el.offsetHeight || 172}px`); // for what stands over it
    this.log.scrollTop = this.log.scrollHeight;
  }

  /** `say`: what stands beside the key while the line is closed. */
  render(s, say) {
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
    this.offer(say, s.talk.settings, line.offers);
    this.now.textContent = line.asks || line.command ? `${line.asks ?? line.command}:` : '›';
    this.field.placeholder = line.takes;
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
    if (asked) this.act(line.ask, undefined, line.with);
  }
}
