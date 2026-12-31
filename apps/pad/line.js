// The command line (V150): a key at the bottom right and the small window it opens, which stays until the key is pressed
// again. What a word means, what is answered and which keys rest meanwhile is the pad's (`pad/line.rs`); here a letter
// typed on the sheet goes into the field, and Enter or a space sends what stands in it.

import { esc, h, tapped } from './dom.js';
import { PanelFrame } from './panelframe.js';
import { keyIcon } from './icons.js';
import { key } from './keys.js';

/** Where what was typed is kept for the next visit, how much of it, and how many lines can be read back. */
const [TYPED, MOST, LINES] = ['ludwig.line/1', 200, 1000];

const TITLE = 'Command line: type a command, then Enter or space (Ctrl 9)';
/** What the window says before anything was typed. */
const FIRST = 'Type a command, such as line or move.';

/** The least width of its window, px, so that what can be typed next stands in it whole. */
const ROOM = 340;
/** What is pasted in several lines, as it would be typed: an empty line is Enter alone, and two columns of a table are places. */
const lines = (text) => text.replace(/\r\n?/g, '\n').replace(/^(-?[\d.]+)\t(-?[\d.]+)$/gm, '$1,$2').trimStart().split(/\n[ \t]*\n/)
  .map((part) => part.trim().replace(/\s+/g, ' ')).flatMap((part, i) => [...i ? [''] : [], ...part ? [part] : []]);
/** A number that a second one may follow: a length and its angle, one side of a box and the other. */
const FIRST_OF_TWO = /^[@\d.(+-][^<,]*$/;

/** The signs of a place that many keyboards type with Alt, which is then no chord. */
const sign = (e) => e.altKey && ['@', '<'].includes(e.key);

/** What was typed on earlier visits, the oldest first; nothing where the browser keeps none. */
function before() {
  try {
    const kept = JSON.parse(localStorage.getItem(TYPED));
    return Array.isArray(kept) ? kept.filter((text) => typeof text === 'string').slice(-MOST) : [];
  } catch {
    return [];
  }
}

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
  /** `side` holds the window; `send(cmd)` runs a pad command; `act(id)` runs one by its id as its key does, for what only the
   * page can do; `now()` is the line as it stands, before the next picture shows it. */
  constructor(el, side, send, act, now) {
    this.el = el;
    this.send = send;
    this.act = act;
    this.latest = now;
    this.asked = 0; // the last thing the page was asked to do
    this.typing = false; // whether letters go to the line
    this.typed = before();
    this.at = this.typed.length; // where the arrows stand in it; at its end what is being typed
    this.draft = '';
    this.offers = []; // the commands that the letters may become
    this.mark = null; // the one of them that Tab or the arrows went to, for Enter; none: the one it takes by itself
    this.told = 0; // the number of the last line in the log
    this.end = true; // the log shows its last line, and goes on with the next
    this.log = h('div', { class: 'log', role: 'log', 'aria-label': 'Typed and answered' });
    this.log.addEventListener('scroll', () => { this.end = this.log.scrollHeight - this.log.scrollTop - this.log.clientHeight < 4; });
    this.wants = h('div', { class: 'wants' });
    this.options = h('div', { class: 'options', role: 'group', 'aria-label': 'What can be set' });
    this.now = h('span', { class: 'now' });
    this.field = h('input', {
      type: 'text', 'aria-label': 'Command', spellcheck: 'false', autocomplete: 'off', autocapitalize: 'off', enterkeyhint: 'go',
    });
    // A space ends a word as Enter does, but in a name of several words (New figure, Opposite corners); read here, as a phone's keyboard names no key.
    // What the arrows brought back may have one in it, which ends nothing.
    this.field.addEventListener('input', (e) => {
      const ends = !e.inputType?.startsWith('delete') && (e.data ?? this.field.value).includes(' ') && !(e.data === ' ' && this.latest().goesOn);
      ends ? this.enter() : this.letters();
    });
    this.field.addEventListener('paste', (e) => {
      const text = e.clipboardData?.getData('text') ?? '';
      if (!/[\r\n]/.test(text)) return;
      e.preventDefault(); // a field of one line would run its lines together
      this.letters('');
      lines(text).forEach((words) => this.run(words));
    });
    this.field.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') this.enter();
      else if (e.key === 'Escape' && this.field.value) this.letters('');
      else if (e.key === 'Tab' && this.field.value && !this.passes(e)) this.tab(e.shiftKey ? -1 : 1); // it does not leave a word half typed
      else if (!this.moves(e)) return;
      e.preventDefault();
      e.stopPropagation();
    });
    this.key = key(false, { id: 'line-key', title: TITLE, 'aria-label': TITLE, 'aria-controls': el.id, onclick: () => this.toggle() }, keyIcon('command_line'));
    document.body.append(this.key);
    this.frame = new PanelFrame(side, el, { id: 'line', name: 'Command line', sign: '', key: this.key, toggle: () => this.toggle(), at: () => 0, busy: () => this.inHand, own: ROOM, steady: true });
    el.addEventListener('pointerenter', () => el.classList.remove('typed'));
    this.frame.sign.append(this.now);
    this.frame.last.append(this.field);
    this.frame.rows.append(this.log, this.wants, this.options);
  }

  toggle() {
    if (this.frame.bring()) return this.field.focus();
    const open = !this.frame.on;
    this.el.classList.remove('typed');
    this.send({ do: 'line', open });
    this.frame.show(open); // now, as the field of a window out of sight takes no caret
    if (open) this.field.focus();
  }

  enter() {
    const text = this.offers[this.mark]?.name ?? this.field.value;
    this.field.value = '';
    this.mark = null;
    this.frame.hold(false, true); // for what the command says, till the sheet is pressed
    this.run(text);
  }

  /** Goes on to the next of the commands offered, which Enter then takes; `round` from the last to the first. Whether it did. */
  turns(by, round = false) {
    if (!this.field.value || this.at !== this.typed.length) return false;
    this.has(this.latest().offers); // one types faster than the page draws
    const n = this.offers.length;
    if (!n) return false;
    const from = this.mark ?? this.offers.findIndex((o) => o.taken);
    const to = round ? (from + by + n) % n : Math.min(from + by, n - 1);
    if (to < 0) return false;
    this.mark = to;
    this.marked();
    return true;
  }

  /** What is offered now; the mark stays where that is the same. */
  has(offers) {
    if (JSON.stringify(offers) !== JSON.stringify(this.offers)) [this.offers, this.mark] = [offers, null];
  }

  /** The one that Enter takes is black. */
  marked() {
    this.offers.forEach((o, i) => this.options.children[i]?.classList.toggle('taken', this.mark == null ? Boolean(o.taken) : i === this.mark));
  }

  /** Tab, with something typed: the next command offered, or on from a length to its angle and from one side of a box to the other. */
  tab(by) {
    const text = this.field.value;
    if (this.turns(by, true) || !FIRST_OF_TWO.test(text)) return;
    const { tab } = this.latest();
    if (tab) this.letters(`${tab === ',' && !text.startsWith('@') ? '@' : ''}${text}${tab}`);
  }

  /** Sends what was typed, or pressed instead, and keeps it for the arrows. */
  run(text) {
    const kept = text.trim();
    if (kept && kept !== this.typed.at(-1)) {
      this.typed = [...this.typed, kept].slice(-MOST);
      try {
        localStorage.setItem(TYPED, JSON.stringify(this.typed));
      } catch { /* a browser that keeps nothing still has it until the page is left */ }
    }
    this.at = this.typed.length;
    this.end = true;
    this.send({ do: 'typed', text });
  }

  /** The arrows bring back what was typed, the newest first, and then what was being typed; the page keys turn the log.
   * Whether the key was one of them. */
  moves(e) {
    if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return false;
    const page = { PageUp: -1, PageDown: 1 }[e.key];
    const step = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (page) this.log.scrollBy(0, page * this.log.clientHeight);
    if (!step) return Boolean(page);
    if (this.turns(step)) return true;
    const to = Math.min(Math.max(this.at + step, 0), this.typed.length);
    if (to === this.at) return true;
    if (this.at === this.typed.length) this.draft = this.field.value;
    this.at = to;
    this.letters(this.typed[to] ?? this.draft);
    this.field.setSelectionRange(this.field.value.length, this.field.value.length);
    return true;
  }

  /** Tells what is typed so far, for what it may become; with `text`, that stands in the field. */
  letters(text = this.field.value) {
    this.field.value = text;
    this.mark = null;
    if (text) this.el.classList.add('typed');
    this.frame.hold(text !== ''); // open for what it may become
    this.send({ do: 'typing', text });
  }

  /** Takes a key pressed outside the field, if it is the line's: a character goes into the field, and Enter is sent from
   * it. On a button Enter and the space bar are the button's. */
  takes(e, onSheet) {
    if ((e.ctrlKey || e.metaKey || e.altKey) && !sign(e)) return false;
    // Shut, it opens for a number or a place typed for the command in hand, and goes with that command.
    if (!this.typing && this.lends && onSheet && /^[\d@.+(-]$/.test(e.key)) {
      this.send({ do: 'line', open: true, lent: true });
      this.frame.show((this.typing = true)); // now: the field takes this very character
    }
    if (!this.typing) return false;
    if (!onSheet && (e.key === 'Enter' || e.key === ' ')) return false;
    if (e.key === 'Enter') {
      e.preventDefault();
      this.enter();
      return true;
    }
    if (onSheet && ['ArrowUp', 'ArrowDown'].includes(e.key) && this.moves(e)) {
      e.preventDefault();
      this.field.focus();
      return true;
    }
    if (e.key.length !== 1) return false;
    this.field.focus(); // the browser then puts the character where the caret is
    return true;
  }

  /** Whether a key pressed in the field is meant for the sheet: with nothing typed yet, or only what was not understood, a chord,
   * Esc, Tab or Delete. Not Backspace, which is held to clear a word and would go on to what is selected. */
  passes(e) {
    if (e.target !== this.field || (this.field.value && this.field.value !== this.wrong) || sign(e)) return false;
    return e.ctrlKey || e.metaKey || ['Escape', 'Tab', 'Delete'].includes(e.key);
  }

  /** What the tool in hand wants, and what can be set of it, or while a word is typed the commands it may become: each a
   * key that types its name, the letters that are enough underlined. Under a finger, what a keyboard would press besides. */
  offer(say, { settings, taps = [] }, offers) {
    const now = JSON.stringify([say, settings, taps, offers]);
    if (now === this.offered) return;
    this.offered = now;
    this.has(offers);
    this.wants.textContent = offers.length ? '' : say; // while one types only the commands that fit
    const option = (name, short, pressed, value = '') => {
      const b = h('button', { type: 'button', onclick: () => this.run(name) });
      if (pressed != null) b.setAttribute('aria-pressed', String(pressed));
      b.innerHTML = `<span class="w" data-w="${esc(name + value)}"><span>${underlined(name, short)}${esc(value)}</span></span>`;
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
    }), ...commands.length ? [] : taps.filter((t) => !settings.some((s) => s.name === t.name)).map((t) => tapped(t, this.send)));
    this.marked();
    this.follow();
  }

  /** Shows the last line again, unless the person reads further up. */
  follow() {
    this.log.style.setProperty('--last', `${this.log.lastElementChild?.offsetHeight ?? 0}px`);
    if (this.end) this.log.scrollTop = this.log.scrollHeight;
  }

  /** Adds the lines that are new to the log. */
  add({ said, told }) {
    if (told === this.told) return;
    if (told < this.told) this.log.replaceChildren(); // another session's
    const fresh = told < this.told ? said : said.slice(-(told - this.told));
    this.told = told;
    this.log.append(...fresh.map((l) => {
      const p = h('p', { class: l.typed ? 'typed' : '' });
      p.textContent = l.text;
      return p;
    }));
    while (this.log.childElementCount > LINES) this.log.firstChild.remove();
    this.follow();
  }

  /** `say`: what stands beside the key while the line is closed. */
  render(s, say) {
    const { line } = s;
    this.typing = line.open && !s.presenting;
    this.lends = line.lends;
    this.frame.show(line.open);
    this.offer(line.told || line.command ? say : FIRST, s.talk, line.offers);
    this.inHand = Boolean(line.command); // Esc is the command's first
    this.now.textContent = line.asks ?? line.command ?? 'Command';
    this.field.placeholder = line.takes;
    // What was not understood stays, marked as a whole: it can be put right, and what is typed next takes its place.
    if (line.wrong && line.told !== this.told && !this.field.value) {
      this.field.value = this.wrong = line.wrong;
      this.field.select();
    }
    this.add(line);
    const asked = line.asked ?? 0;
    if (asked === this.asked) return;
    this.asked = asked;
    if (asked) this.act(line.ask, undefined, line.with);
  }
}
