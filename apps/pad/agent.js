// The AI window (docs/AGENT-MODEL.md "The open drawing"; design system, `AiWindow`): its key stands over the command line's, and
// it stays there until that is pressed. Beside its name it says what answers. With No AI nothing is loaded, asked or sent; MCP is a
// program that is connected; Local model has the talk (chat.js). Three choices say which steps wait for the person. What either
// proposes stands here and on the drawing, in the same colour, with Yes, No and a word back. The pad keeps the list and decides
// what a yes does; this file only shows it. Each part has its place for good, so that what is typed keeps the caret.

import { Chat } from './chat.js';
import { esc, h, word } from './dom.js';
import { PanelFrame } from './panelframe.js';
import { icon, keyIcon } from './icons.js';
import { key } from './keys.js';
import { keys } from './popup.js';

const TITLE = 'AI: none, a model on this computer, or a program that is connected';
/** What may answer, as the window calls it. */
const WHO = [['local', 'Local model'], ['mcp', 'MCP'], ['none', 'No AI']];
/** Its least width, px: a talk needs more than a slim window has. */
const LEAST = 360;

/** The three choices, and what each means: the pad decides by it which steps wait (N3.8b, V256). */
const ASK = [
  ['each', 'Ask each time', 'Every step waits for your yes.'],
  ['matters', 'Ask when it matters', 'A step is drawn at once. One waits for your yes if it deletes, makes a figure, changes a sheet you did not open, or touches more than one storey or 20 things.'],
  ['never', 'Never ask', 'Every step is drawn at once, and Undo takes it back. Only a deletion still waits for your yes.'],
];

/** What the window says for itself. */
const NONE = '<b>No model is chosen.</b>Choose what may answer. Nothing leaves this computer with a local model.';
const ALONE = 'This page cannot reach a model on this computer. The program can: open the drawing with ludwig draft open.';
/** How the program that opened this page stands. */
const LINK = {
  none: 'No program is connected. One on this computer connects when it opens the drawing: ludwig draft open.',
  open: 'Connected: a program can read this drawing and propose changes to it.',
  lost: 'The program does not answer. It is asked again.',
  taken: 'Not connected: this drawing is open in another window.',
  refused: 'Not connected: the program no longer knows this window.',
};

/** With the link so, no program works on this drawing. */
const APART = ['lost', 'taken', 'refused'];

/** How a step ended, before what it was. */
const ENDED = {
  saved: () => 'Done.',
  declined: ({ words }) => (words ? `No: ${words}` : 'No.'),
  gone: () => 'The drawing changed first.',
};

/** A step's words, without what says nothing to a person. */
const plain = (summary) => summary.replace(/; no checks\.$/, '.');

/** The same as `[what, what of it]`: the pad says both in one line. */
function parted(summary) {
  const at = summary.indexOf(': ');
  if (at < 0) return [summary, ''];
  const rest = summary.slice(at + 2);
  return [summary.slice(0, at), rest.charAt(0).toUpperCase() + rest.slice(1)];
}

/** Whether its last line is in sight, but for a few px. */
const talkEnds = (el) => el.scrollHeight - el.scrollTop - el.clientHeight < 8;

export class Agent {
  constructor(el, side, send) {
    Object.assign(this, { send, link: null, tab: null, open: null, changing: false, choosing: false });
    this.shown = '';
    this.key = key(false, { id: 'ai-key', hidden: '', 'aria-controls': el.id, onclick: () => this.toggle() }, keyIcon('ai'));
    // Under the view's name: where the agent is, or that it chose other views, while the person's hand keeps the window as it
    // is. It takes them there.
    this.away = h('button', { type: 'button', id: 'agent-at', class: 'flat', hidden: '', onclick: () => this.along() });
    document.body.append(this.key, this.away);
    this.frame = new PanelFrame(side, el, {
      id: 'agent', name: 'AI', sign: keyIcon('ai'), key: this.key, toggle: () => this.toggle(), own: LEAST,
      at: () => (document.body.classList.contains('has-line') ? 1 : 0),
    });
    this.name = h('button', { type: 'button', class: 'name', title: 'Choose what may answer', onclick: () => this.choose(!this.choosing) });
    this.frame.sub.append(this.name);
    this.permits = h('div', { class: 'ask' });
    this.who = h('div', { class: 'who' });
    this.note = h('p', { class: 'note', role: 'status' });
    this.earlier = h('details', { hidden: '' });
    this.last = h('p', { class: 'step', hidden: '' });
    this.box = h('div', { class: 'proposal', role: 'group', 'aria-label': 'Proposal', hidden: '' });
    this.talk = h('div', { class: 'talk' });
    this.talk.append(this.earlier, this.last, this.box);
    this.ends = true; // the person is at its end
    this.talk.addEventListener('scroll', () => (this.ends = talkEnds(this.talk)));
    this.frame.rows.append(this.permits, this.note, this.who, this.talk);
    this.question = h('div', { class: 'question' });
    this.frame.last.append(this.question, this.line());
  }

  /** The line at the foot: what one says to the model, or to whoever proposes. */
  line() {
    this.field = h('textarea', {
      rows: '1', maxlength: '4000', 'aria-label': 'Ask or tell',
      oninput: () => this.typed(),
      onfocus: () => this.typed(),
      onblur: () => this.typed(),
      onkeydown: (e) => {
        // The keys of the drawing are not for what is typed here.
        e.stopPropagation();
        if (e.key === 'Escape') {
          if (!this.field.value) this.change(false);
          this.frame.sign.focus(); // the next Escape folds the window
        }
        if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
        e.preventDefault();
        this.say();
      },
    });
    this.sends = h('button', { type: 'button', class: 'say', onclick: () => (this.stops ? this.chat.end() : this.say()) });
    const row = h('div', { class: 'write' });
    row.append(this.field, this.sends);
    return row;
  }

  toggle() {
    if (!this.frame.bring()) this.send({ do: 'ai', open: !this.frame.on });
  }

  /** The window goes along with the agent from now on. */
  along() {
    this.send({ do: 'ai', follow: true });
  }

  /** For the page a program opened: `chosen(tab)` hears what may answer, now and at each change, and `call` asks the program. */
  follow(chosen, call) {
    this.chat = new Chat({
      call,
      keep: (model) => this.send({ do: 'ai', model }),
      stop: () => this.waits && this.send({ do: 'answer', proposal: this.open.proposal, yes: false, words: '' }),
      changed: () => (this.choose(this.choosing), this.typed(), this.follows()),
    });
    this.earlier.after(this.chat.log);
    this.chosen = (tab) => {
      chosen(tab);
      if (tab === 'local') this.chat.find(this.state?.prefs.ai?.model);
      else this.chat.end();
    };
    this.chosen(this.tab ?? 'none');
    this.shown = '';
    this.along();
    if (this.state) this.render(this.state);
  }

  /** The link to the program stands so now. */
  stands(link) {
    this.link = link;
    if (this.state) this.render(this.state);
  }

  /** Whether a proposal waits for the person. */
  get waits() {
    return Boolean(this.open && this.state.ai.waits);
  }

  /** Whether the key at the field stops the answer that is on its way. */
  get stops() {
    return this.tab === 'local' && Boolean(this.chat?.busy) && !this.field.value.trim();
  }

  /** Shows the window as the pad has it. */
  render(s) {
    const { ai } = s;
    if (!ai) return; // the pad alone has none
    this.state = s;
    const tab = ai.tab ?? 'none';
    if (tab !== this.tab) {
      this.tab = tab;
      this.chosen?.(tab);
    }
    // In the corner with the line; where a mode has no line it comes only for a reason.
    this.key.hidden = !(s.line || ai.open || ai.waits);
    this.key.classList.toggle('waits', ai.waits);
    this.key.title = ai.waits ? 'AI: a proposal waits for your yes or no' : TITLE;
    this.key.setAttribute('aria-label', this.key.title);
    this.frame.show(ai.open);
    const at = s.sheets.find((sh) => sh.id === ai.away);
    this.away.hidden = APART.includes(this.link) || !(at || ai.views);
    this.away.textContent = at ? `The agent is on ${at.name}` : 'The agent chose other views';
    this.away.title = `${at ? `Go to ${at.name}` : 'See them'}, and go along with the agent until you draw or move the view`;
    if (!ai.open) return;
    const steps = tab === 'none' ? [] : (s.agent ?? []);
    const now = JSON.stringify([tab, this.link, steps, s.sheet, ai.ask, ai.waits]);
    if (now === this.shown) return;
    this.shown = now;
    const row = keys('', ASK.map(([value, text, title]) => ({ value, text, title, pressed: value === ai.ask })), (value) => this.send({ do: 'ai', ask: value }));
    row.setAttribute('aria-label', 'When the agent asks you');
    this.permits.replaceChildren(row);
    this.choose(this.choosing);
    const open = steps.at(-1)?.stand === 'open' ? steps.at(-1) : null;
    const fresh = open?.proposal !== this.open?.proposal;
    this.open = open;
    if (fresh) this.changing = false;
    this.steps(steps.filter((one) => one !== open));
    this.proposes(open, s);
    this.typed();
    if (fresh) this.follows(true);
  }

  /** What may answer: at rest its name alone stands in the head, and a press on that shows the choices. */
  choose(choosing) {
    const { tab, chat } = this;
    this.choosing = choosing;
    const shows = choosing || tab === 'none';
    const model = tab === 'local' && chat?.picker.value;
    this.name.textContent = WHO.find(([id]) => id === (tab ?? 'none'))[1] + (model ? ` · ${model}` : '');
    this.name.setAttribute('aria-expanded', String(shows));
    this.who.hidden = !shows;
    if (!shows) this.who.replaceChildren();
    else {
      const row = keys('', WHO.map(([value, text]) => ({ value, text, pressed: value === tab, cls: 'does' })), (value) => this.send({ do: 'ai', tab: value }));
      row.setAttribute('aria-label', 'What may answer');
      this.who.replaceChildren(row, ...(tab === 'local' && chat ? [chat.picker] : []));
    }
    if (tab === 'none') this.note.innerHTML = NONE;
    else this.note.textContent = tab === 'mcp' ? LINK[this.link] ?? LINK.none : chat ? chat.note : ALONE;
    this.note.hidden = !this.note.textContent;
    if (chat) chat.log.hidden = tab !== 'local';
  }

  /** What became of the steps before: the last one stands in the talk of a program, and those before it are folded. */
  steps(all) {
    const last = this.tab === 'mcp' ? all.at(-1) : null;
    const old = last ? all.slice(0, -1) : all;
    const text = (one) => `<b>${esc(ENDED[one.stand](one))}</b> ${esc(plain(one.summary))}`;
    this.last.hidden = !last;
    if (last) this.last.innerHTML = text(last);
    this.earlier.hidden = !old.length;
    const list = old.map((one) => `<li>${text(one)}</li>`).join('');
    this.earlier.innerHTML = `<summary>Earlier · ${old.length} step${old.length === 1 ? '' : 's'}</summary><ul>${list}</ul>`;
  }

  /** The proposal that waits, in the talk and as a short question in the folded line. */
  proposes(open, { sheet, ai }) {
    this.box.hidden = !open;
    this.question.replaceChildren();
    if (!open) return this.box.replaceChildren();
    const [what, more] = parted(plain(open.summary));
    const said = h('p', { class: 'asks', role: 'status' }, `<b>${ai.waits ? 'Proposal' : 'Working …'}: ${esc(what)}</b>${esc(more)}`);
    // It waits for nobody: its program saves it next.
    if (!ai.waits) return this.box.replaceChildren(said);
    const row = h('div', { class: 'row' });
    const change = h('button', { type: 'button', class: 'change does', onclick: () => this.change(!this.changing) }, word('Change it'));
    row.append(...this.answers(open), change);
    // It may be on a sheet that is not open: the person can go there to look, which is no yes.
    if (open.on !== sheet) {
      const go = () => (open.on === ai.away ? this.along() : this.send({ do: 'select', sheet: open.on }));
      row.append(h('button', { type: 'button', class: 'there does', onclick: go }, word('Go to its sheet')));
    }
    this.box.replaceChildren(said, row);
    this.question.append(h('span', { class: 'f-about', title: open.summary }, `${esc(what.split(' on ')[0])}?`), ...this.answers(open));
  }

  /** Yes and No. One whose checks failed cannot be saved. */
  answers({ proposal, ok }) {
    const key = (yes) => h('button', { type: 'button', class: yes ? 'yes' : 'no does', onclick: () => this.send({ do: 'answer', proposal, yes, words: '' }) }, word(yes ? 'Yes' : 'No'));
    return ok ? [key(true), key(false)] : [key(false)];
  }

  /** The caret goes to the field, for what should change; until that is sent Yes waits. */
  change(changing) {
    this.changing = changing && this.waits;
    this.typed();
    if (this.changing) this.field.focus();
  }

  /** The foot as it stands with what is typed. */
  typed() {
    const { waits, tab, chat, field } = this;
    const talks = tab === 'local' && chat?.models?.length > 0;
    const text = field.value.trim();
    field.disabled = !waits && !talks;
    field.placeholder = this.changing ? 'What should change?'
      : waits || talks ? 'Ask or tell'
      : tab === 'none' ? 'Choose a model first' : tab === 'mcp' ? 'Ask in the program itself' : 'No model yet';
    for (const yes of this.frame.el.querySelectorAll('.yes')) yes.disabled = this.changing;
    this.box.querySelector('.change')?.setAttribute('aria-expanded', String(this.changing));
    const does = this.stops ? 'Stop' : 'Send';
    if (this.sends.title !== does) {
      this.sends.title = does;
      this.sends.setAttribute('aria-label', does);
      this.sends.innerHTML = this.stops ? word('Stop') : icon('send', 18);
    }
    this.sends.disabled = !this.stops && (!text || field.disabled);
    // The line of the folded window has the question, but not in the place of what is being typed there.
    const typing = Boolean(text) || document.activeElement === field;
    this.frame.el.classList.toggle('asks-you', waits && !typing);
    // It stays open over what is not sent yet.
    this.frame.hold(typing && (waits || (Boolean(text) && this.frame.open)));
  }

  /** What is typed goes to whoever proposes, as a no with words, or to the model. */
  say() {
    const text = this.field.value.trim();
    if (!text) return;
    if (this.waits) {
      this.field.value = '';
      this.send({ do: 'answer', proposal: this.open.proposal, yes: false, words: text });
    } else if (this.tab === 'local' && this.chat?.say(text)) {
      this.field.value = '';
      this.choose(false);
    }
    this.typed();
  }

  /** The talk goes on at its end where the person is there, or `always`. */
  follows(always = false) {
    const { talk } = this;
    if (always || this.ends) talk.scrollTop = talk.scrollHeight;
  }
}
