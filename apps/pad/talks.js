// The talks of a project (docs/decisions/agent-window.md): what the person wrote, what was answered, and how each proposed step ended.
// They are a part of the project's own file, beside the book, and nothing here touches the page: a test can ask it all
// (tools/pad-check/talks.mjs).

/** The part of the file. */
export const PART = 'talks.json';
const KIND = 'ludwig.talks';
const VERSION = 1;
/** How many stand as tabs; the others are in the list alone. */
export const TABS = 4;
/** How long a name made from the first words may be, and how much of a line stands around what was found, in characters. */
const NAME = 28;
const AROUND = 24;
/** How many answers go along with the next text, and how much of each, in characters. */
const ALONG = 8;
const LONG = 2000;

/** The first words of a text, for a name. */
export function short(text) {
  const words = text.trim().replace(/\s+/g, ' ');
  if (words.length <= NAME) return words.replace(/[.!?,;:]+$/, '');
  const cut = words.slice(0, NAME + 1);
  return `${cut.slice(0, Math.max(cut.lastIndexOf(' '), 0) || NAME).replace(/[.!?,;:]+$/, '')}…`;
}

/** As letters are compared: without case and accents, each still one character, so that places in both are the same. */
const bare = (text) => [...text].map((c) => c.normalize('NFD')[0].toLowerCase().padEnd(c.length, ' ').slice(0, c.length)).join('');

const isLine = (l) => l && typeof l.text === 'string' && ['person', 'answer', 'step'].includes(l.who);
const isTalk = (t) => t && typeof t.id === 'string' && Number.isFinite(t.at) && Array.isArray(t.lines) && t.lines.every(isLine);

export class Talks {
  /** `keep(text)` is given what the file should have, after each change; `now()` is the time. */
  constructor({ keep, now = Date.now }) {
    Object.assign(this, { keep, now });
    this.read(null);
  }

  /** Takes up the talks in the text of a file's part, or none. False when a newer Ludwig wrote them, or they are damaged: they
   * stay in the file as they are, and what is said now is not kept. */
  read(text) {
    Object.assign(this, { all: [], tabs: [], own: new WeakSet(), keeps: true });
    try {
      if (text !== null) {
        const { kind, version, talks, tabs } = JSON.parse(text);
        if (kind !== KIND || version !== VERSION || !talks.every(isTalk)) throw new Error('not of this version');
        this.all = talks;
        this.tabs = (tabs ?? []).map((id) => this.find(id)).filter(Boolean).slice(0, TABS);
      }
    } catch {
      this.all = [];
      this.keeps = false;
    }
    this.on = this.latest(this.tabs) ?? this.fresh();
    return this.keeps;
  }

  find(id) {
    return this.all.find((t) => t.id === id);
  }

  latest(some) {
    return some.reduce((a, b) => (a && a.at >= b.at ? a : b), undefined);
  }

  /** A new talk; it is one of the project's with its first line. */
  fresh() {
    return { id: crypto.randomUUID(), name: '', at: this.now(), lines: [] };
  }

  save() {
    if (!this.keeps) return;
    const { all, tabs } = this;
    this.keep(all.length ? JSON.stringify({ kind: KIND, version: VERSION, tabs: tabs.map((t) => t.id), talks: all }) : null);
  }

  /** The open one is `talk`, a new one where none is given. It has a tab; the one left alone for longest gives up its own. */
  open(talk = null) {
    if (!talk && !this.on.lines.length) return; // that is a new one
    this.on = talk ?? this.fresh();
    this.tabbed(this.on);
    if (talk) this.save();
  }

  tabbed(talk) {
    if (!talk.lines.length || this.tabs.includes(talk)) return;
    if (this.tabs.length === TABS) {
      const oldest = this.tabs.reduce((a, b) => (a.at <= b.at ? a : b));
      this.tabs = this.tabs.filter((t) => t !== oldest);
    }
    this.tabs.push(talk);
  }

  /** One more line of a talk: `{ who, text }`, for a step how it `stand`s, and `unread` while the program it is for has not read it. */
  add(talk, line) {
    const one = { ...line, at: this.now() };
    talk.lines.push(one);
    this.own.add(one);
    talk.at = one.at;
    // What a plan is started with names no talk (plan.js).
    if (!talk.name && !/^Start[.,]/.test(line.text)) talk.name = short(line.who === 'step' ? line.text.split(': ')[0] : line.text);
    if (!this.find(talk.id)) this.all.push(talk);
    this.tabbed(talk);
    this.save();
    return one;
  }

  /** The program it was written to has read this line. */
  heard(line) {
    delete line.unread;
    this.save();
  }

  rename(talk, name) {
    const words = name.trim().replace(/\s+/g, ' ');
    if (!words || words === talk.name) return;
    talk.name = words.slice(0, 80);
    if (this.find(talk.id)) this.save();
  }

  /** Forgets a talk with all that was said in it. */
  forget(talk) {
    this.all = this.all.filter((t) => t !== talk);
    this.tabs = this.tabs.filter((t) => t !== talk);
    if (this.on === talk) this.on = this.latest(this.tabs) ?? this.fresh();
    this.save();
  }

  /** What goes along with the next text of a talk: each text that was answered. What was read from the file is marked, for that may
   * be a stranger's. */
  before(talk) {
    const pairs = [];
    let asked = null;
    for (const line of talk.lines) {
      if (line.who === 'person') asked = line;
      if (line.who !== 'answer' || !asked) continue;
      const read = !(this.own.has(asked) && this.own.has(line));
      pairs.push({ text: asked.text.slice(0, LONG), answer: line.text.slice(0, LONG), read });
      asked = null;
    }
    return pairs.slice(-ALONG);
  }

  /** The talks from the latest on, or those that have all of the words in one line or their name, as `{ talk, found }`: `found` is
   * `[text, marked]` pieces of the latest such line, none where the name alone has them. */
  list(words = '') {
    const sorted = [...this.all].sort((a, b) => b.at - a.at);
    const wanted = bare(words).split(/\s+/).filter(Boolean);
    if (!wanted.length) return sorted.map((talk) => ({ talk, found: null }));
    const has = (text) => ((b) => wanted.every((w) => b.includes(w)))(bare(text));
    return sorted.flatMap((talk) => {
      const line = talk.lines.findLast((l) => has(l.text));
      if (line) return [{ talk, found: pieces(line.text.replace(/\s/g, ' '), wanted) }];
      return has(talk.name) ? [{ talk, found: null }] : [];
    });
  }
}

/** What stands around the first word that was found, all of them marked. */
function pieces(text, wanted) {
  const low = bare(text);
  const first = Math.min(...wanted.map((w) => low.indexOf(w)).filter((at) => at >= 0));
  let from = Math.max(0, first - AROUND);
  if (from) from = low.lastIndexOf(' ', from + 8) > from ? low.lastIndexOf(' ', from + 8) + 1 : from;
  const till = Math.min(text.length, first + 2 * AROUND);
  const out = [];
  const put = (piece, marked) => piece && out.push([piece, marked]);
  if (from) put('… ', false);
  let at = from;
  while (at < till) {
    const next = wanted.map((w) => [low.indexOf(w, at), w.length]).filter(([i]) => i >= 0 && i < till).sort((a, b) => a[0] - b[0] || b[1] - a[1])[0];
    if (!next) break;
    put(text.slice(at, next[0]), false);
    put(text.slice(next[0], next[0] + next[1]), true);
    at = next[0] + next[1];
  }
  const more = Math.max(at, till) < text.length;
  const rest = text.slice(at, Math.max(at, till));
  put(more ? `${rest.trimEnd()} …` : rest, false);
  return out;
}

/** When a talk was last used, as the list says it: the time today, `yesterday`, else the day. */
export function when(at, now = Date.now()) {
  const day = (t) => new Date(t).setHours(0, 0, 0, 0);
  const days = Math.round((day(now) - day(at)) / 864e5);
  const d = new Date(at);
  if (days <= 0) return d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
  if (days === 1) return 'yesterday';
  const year = d.getFullYear() === new Date(now).getFullYear() ? {} : { year: 'numeric' };
  return d.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', ...year });
}
