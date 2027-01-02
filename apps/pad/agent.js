// The AI window (docs/AGENT.md "The hosts"; design system, `AiWindow`): its key stands over the command line's, and
// it stays there until that is pressed. Beside its name it says what answers. With No AI nothing is loaded, asked or sent; MCP is a
// program that is connected; Local model has the talk (chat.js). Three choices say which steps wait for the person. What either
// proposes stands here and on the drawing, in the same colour, with Yes, No and a word back; over it the plan of one that works together with the person (plan.js). The pad keeps the list and decides
// what a yes does; this file only shows it. Each part has its place for good, so that what is typed keeps the caret.

import { Chat } from './chat.js';
import { esc, h, word } from './dom.js';
import { PanelFrame } from './panelframe.js';
import { icon, keyIcon } from './icons.js';
import { GoesOn } from './goeson.js';
import { key } from './keys.js';
import { ChoicesView } from './choices.js';
import { PlanView } from './plan.js';
import { oneOf } from './popup.js';
import { Rules } from './rules.js';
import { Talks } from './talks.js';
import { TalkView, parted } from './talkview.js';

const TITLE = 'AI: none, a model on this computer, or a program that is connected (Ctrl 8)';
/** What may answer, as the window calls it. */
const WHO = [['local', 'Local model'], ['mcp', 'MCP'], ['none', 'No AI']];
/** Its least width, px: a talk needs more than a slim window has. */
const LEAST = 360;

/** The three choices, and what each means: the pad decides by it which steps wait (N3.8b, V256). */
const ASK = [
  ['each', 'Ask each time', 'Every step waits for your yes.'],
  ['matters', 'Ask when it matters', 'A step is drawn at once. One waits for your yes if it deletes, makes a drawing, changes one you did not open, or touches more than one storey or 20 things.'],
  ['never', 'Never ask', 'Every step is drawn at once, a deletion too, and one Undo takes it back.'],
];

/** How the program works beside the person (V510); it is told with its next step. */
const PACE = [
  ['together', 'Together', 'The agent says its steps first and draws one thing at a time, so that you can follow and help.'],
  ['fast', 'Fast', 'The agent finishes as soon as it can, in steps as large as it likes.'],
];

/** What the window says for itself. */
const NONE = '<b>No model is chosen.</b>Choose what may answer. Nothing leaves this computer with a local model.';
const ALONE = 'A model on this computer answers when Ludwig.app opens the drawing: save it as a file, then double-click that.';
const UNREAD = 'This Ludwig cannot read the talks in this file. They stay in it; what is said now is not kept.';
/** How the program that opened this page stands. */
const LINK = {
  none: 'No program is connected. One on this computer connects when it opens the drawing: ludwig draft open.',
  open: 'No program is connected yet. One on this computer may read this drawing and propose changes to it.',
  lost: 'The program does not answer. It is asked again.',
  taken: 'Not connected: this drawing is open in another window.',
  refused: 'Not connected: the program no longer knows this window.',
};

/** With the link so, no program works on this drawing. */
const APART = ['lost', 'taken', 'refused'];

/** A step's words, without what says nothing to a person. */
const plain = (summary) => summary.replace(/; no checks\.$/, '.');

/** Whether its last line is in sight, but for a few px. */
const talkEnds = (el) => el.scrollHeight - el.scrollTop - el.clientHeight < 8;

export class Agent {
  /** `keeps.talks(text)` puts the talks into the project's file, `keeps.rules(text)` what holds for it. */
  constructor(el, side, send, keeps) {
    Object.assign(this, { send, link: null, tab: null, open: null, changing: false, choosing: false, kept: true });
    this.shown = '';
    this.ended = new Set(); // the proposals whose end is in a talk
    this.last = 0; // the last line between the person and the program that is in one
    this.talks = new Talks({ keep: keeps.talks });
    this.rules = new Rules(keeps.rules);
    this.key = key(false, { id: 'ai-key', 'aria-controls': el.id, onclick: () => this.toggle() }, keyIcon('ai'));
    // Under the view's name: where the agent is, or that it chose other views, while the person's hand keeps the window as it
    // is. It takes them there.
    this.away = h('button', { type: 'button', id: 'agent-at', class: 'flat', hidden: '', onclick: () => this.along() });
    document.body.append(this.key, this.away);
    this.frame = new PanelFrame(side, el, {
      id: 'agent', name: 'AI', sign: keyIcon('ai'), key: this.key, toggle: () => this.toggle(), own: LEAST,
      at: () => 1,
    });
    this.name = h('button', { type: 'button', class: 'name', title: 'Choose what may answer', onclick: () => this.choose(!this.choosing) });
    this.frame.sub.append(this.name);
    this.permits = h('div', { class: 'ask' });
    this.who = h('div', { class: 'who' });
    this.note = h('p', { class: 'note', role: 'status' });
    this.view = new TalkView(this.talks, () => this.turned(), (proposal) => this.send({ do: 'answer', proposal, yes: false, words: '' }));
    const { view } = this;
    this.works = h('p', { class: 'waits', hidden: '' }, 'Working …');
    this.goesOn = new GoesOn();
    this.plan = new PlanView(send);
    this.choices = new ChoicesView((words) => this.takes(words));
    this.box = h('div', { class: 'proposal', role: 'group', 'aria-label': 'Proposal', hidden: '' });
    this.talk = h('div', { class: 'talk' });
    this.talk.append(view.earlier, view.log, this.works, this.goesOn.el, this.plan.el, this.choices.el, this.box);
    this.ends = true; // the person is at its end
    this.talk.addEventListener('scroll', () => (this.ends = talkEnds(this.talk)));
    this.frame.rows.append(this.permits, this.note, this.who, view.tabs, this.rules.el, this.talk, view.list);
    this.question = h('div', { class: 'question' });
    this.frame.last.append(this.question, this.line());
    this.turned();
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
    row.append(this.field, this.sends, this.view.key);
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
      changed: () => (this.choose(this.choosing), this.turned()),
    });
    this.chosen = (tab) => {
      chosen(tab);
      if (tab === 'local') this.chat.find(this.state?.prefs.ai?.model);
      else this.chat.end();
    };
    this.chosen(this.tab ?? 'none');
    this.shown = '';
    if (this.state) this.render(this.state);
  }

  /** The link to the program stands so now. */
  stands(link) {
    this.link = link;
    if (this.state) this.render(this.state);
  }

  /** The talks of the open project and what holds for it, as its file has them. */
  reads(talks, rules) {
    this.kept = this.talks.read(talks);
    this.rules.read(rules);
    this.view.show();
    if (this.state) this.choose(this.choosing);
  }

  /** Another talk is open, or what stands in it changed. */
  turned() {
    if (!this.view || !this.field) return; // not built yet
    const answers = (this.tab ?? 'none') !== 'none';
    const { listing } = this.view;
    this.view.tabs.hidden = this.view.key.hidden = !answers;
    this.view.list.hidden = !(listing && answers);
    this.rules.el.hidden = !answers || listing;
    // What waits stands over the list too.
    this.talk.hidden = !answers || (listing && !this.open);
    for (const el of [this.view.log, this.view.earlier]) el.classList.toggle('off', listing);
    this.works.hidden = listing || !this.chat?.talk || this.chat.talk !== this.talks.on || Boolean(this.open);
    this.typed();
    this.follows();
    if (this.tab === 'local') this.offers();
  }

  /** The answers to press under the last line: a program's from the pad, those of a model on this computer from its talk. */
  offers() {
    const all = { mcp: () => this.state?.ai.choices, local: () => this.chat?.offers(this.talks.on) }[this.tab]?.() ?? [];
    if (this.choices.render(all)) this.follows(false, this.choices.el);
  }

  /** Whether a proposal waits for the person. */
  get waits() {
    return Boolean(this.open && this.state.ai.waits);
  }

  /** Whether the key at the field stops the answer that is on its way. */
  get stops() {
    return this.tab === 'local' && Boolean(this.chat?.talk) && !this.field.value.trim();
  }

  /** Shows the window as the pad has it. */
  render(s) {
    const { ai } = s;
    this.state = s;
    const tab = ai.tab ?? 'none';
    if (tab !== this.tab) {
      this.tab = tab;
      this.chosen?.(tab);
    }
    const waited = this.plan.waits;
    const planned = this.plan.render(tab === 'mcp' ? (ai.plan ?? null) : null, ai.program);
    this.key.classList.toggle('waits', ai.waits || this.plan.waits);
    this.key.title = ai.waits ? 'AI: a proposal waits for your yes or no' : this.plan.waits ? 'AI: a plan waits for your Start' : TITLE;
    this.key.setAttribute('aria-label', this.key.title);
    this.frame.show(ai.open);
    const at = s.sheets.find((sh) => sh.id === ai.away);
    this.away.hidden = APART.includes(this.link) || !(at || ai.views);
    this.away.textContent = at ? `The agent is on ${at.name}` : 'The agent chose other views';
    this.away.title = `${at ? `Go to ${at.name}` : 'See them'}, and go along with the agent until you draw or move the view`;
    const steps = tab === 'none' ? [] : (s.agent ?? []);
    this.steps(steps);
    this.writes(ai.talk ?? []);
    this.offers();
    this.goesOn.hears(ai.open ? this.program : null);
    if (!ai.open) return;
    const now = JSON.stringify([tab, this.link, steps, s.sheet, ai.ask, ai.pace, ai.waits, ai.program?.name, ai.program?.waits, this.plan.waits && ai.plan.steps.length]);
    const asks = planned && !waited && this.plan.waits;
    if (asks) this.choose(false); // the plan has the room
    if (planned) this.follows(false, asks && this.plan.el);
    if (now === this.shown) return;
    this.shown = now;
    const keys = (all, is, label) => {
      const row = oneOf('', all.map(([value, text, title]) => ({ value, text, title, pressed: value === ai[is] })), (value) => this.send({ do: 'ai', [is]: value }));
      row.setAttribute('aria-label', label);
      return row;
    };
    this.permits.replaceChildren(keys(ASK, 'ask', 'When the agent asks you'), ...(tab === 'mcp' ? [keys(PACE, 'pace', 'How the agent works with you')] : []));
    this.choose(this.choosing);
    const open = steps.at(-1)?.stand === 'open' ? steps.at(-1) : null;
    const fresh = open?.proposal !== this.open?.proposal;
    this.open = open;
    if (fresh) this.changing = false;
    this.proposes(open, s);
    this.turned();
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
      const row = oneOf('', WHO.map(([value, text]) => ({ value, text, pressed: value === tab })), (value) => this.send({ do: 'ai', tab: value }));
      row.setAttribute('aria-label', 'What may answer');
      this.who.replaceChildren(row, ...(tab === 'local' && chat ? [chat.picker] : []));
    }
    if (tab === 'none') this.note.innerHTML = NONE;
    else this.note.textContent = [tab === 'mcp' ? this.reader() : chat ? chat.note : ALONE, !this.kept && UNREAD].filter(Boolean).join(' ');
    this.note.hidden = !this.note.textContent;
  }

  /** The program that reads what is written here, if one is connected. */
  get program() {
    const program = this.state?.ai.program;
    return this.tab === 'mcp' && this.link === 'open' && program ? { ...program, name: program.name || 'The program' } : null;
  }

  /** Who reads what is written here, and when. */
  reader() {
    const { program } = this;
    if (!program) return LINK[this.link] ?? (this.chat ? LINK.open : LINK.none); // a program that opened the page is there from the start
    return program.waits ? `${program.name} waits for your word.` : `${program.name} reads what you write here with its next step.`;
  }

  /** What the person and the program wrote to each other stands in the open talk; what it has not read yet says so. */
  writes(lines) {
    for (const { n, who, text, read } of lines) {
      if (n > this.last) {
        this.last = n;
        this.view.add(this.talks.on, who === 'person' ? { who, text, ...(!read && { unread: true }) } : { who: 'answer', text }, n);
        this.follows(who === 'person');
      } else if (read) this.view.reads(n);
    }
  }

  /** Each step that ended is a line of the talk it came from; of the person's own ways back only those that were gone. */
  steps(all) {
    for (const { proposal, stand, words, summary, yours } of all) {
      if (stand === 'open' || this.ended.has(proposal)) continue;
      this.ended.add(proposal);
      if (yours && stand !== 'saved') continue;
      this.view.add(this.chat?.talk ?? this.talks.on, { who: 'step', stand, ...(words && { words }), text: plain(summary) }, proposal);
    }
    // One question at a time.
    this.view.backs(all.at(-1)?.stand === 'open' ? [] : all.filter((s) => s.back).map((s) => s.proposal));
  }

  /** The proposal that waits, in the talk and as a short question in the folded line. */
  proposes(open, { sheet, ai }) {
    this.box.hidden = !open;
    this.question.replaceChildren();
    if (!open && this.plan.waits) {
      const { length } = ai.plan.steps;
      this.question.append(h('span', { class: 'f-about' }, `Start ${length === 1 ? 'this step' : `these ${length} steps`}?`), this.plan.start());
    }
    if (!open) return this.box.replaceChildren();
    const [what, more] = parted(plain(open.summary));
    const said = h('p', { class: 'asks', role: 'status' }, `<b>${open.yours ? '' : ai.waits ? 'Proposal: ' : 'Working …: '}${esc(what)}</b>${esc(more)}`);
    // It waits for nobody: its program saves it next.
    if (!ai.waits) return this.box.replaceChildren(said);
    const row = h('div', { class: 'row' });
    const change = h('button', { type: 'button', class: 'change does', onclick: () => this.change(!this.changing) }, word('Change it'));
    row.append(...this.answers(open), ...(open.yours ? [] : [change]));
    // It may be on a sheet that is not open: the person can go there to look, which is no yes.
    if (open.on !== sheet) {
      const go = () => (open.on === ai.away ? this.along() : this.send({ do: 'select', sheet: open.on }));
      row.append(h('button', { type: 'button', class: 'there does', onclick: go }, word('Go to its drawing')));
    }
    this.box.replaceChildren(said, row);
    this.question.append(h('span', { class: 'f-about', title: open.summary }, `${esc([what.split(' on ')[0], /\S+ × \S+ mm/.exec(more)?.[0]].filter(Boolean).join(' '))}?`), ...this.answers(open));
  }

  /** Yes and No, of a way back in its own words. One whose checks failed cannot be saved. */
  answers({ proposal, ok, yours }) {
    const answer = (yes) => h('button', { type: 'button', class: yes ? 'yes' : 'no does', onclick: () => this.send({ do: 'answer', proposal, yes, words: '' }) }, word(yours ? (yes ? 'Go back' : 'Leave it') : yes ? 'Yes' : 'No'));
    return ok ? [answer(true), answer(false)] : [answer(false)];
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
    const talks = this.program || (tab === 'local' && chat?.models?.length > 0);
    const text = field.value.trim();
    // To go back or not is a yes or a no: there is nobody to tell more.
    const back = waits && this.open?.yours;
    field.disabled = back || (!waits && !talks);
    field.placeholder = this.changing ? 'What should change?'
      : back ? 'Go back, or leave it?'
      : this.program && !waits ? `Write to ${this.program.name}`
      : waits || talks ? 'Ask or tell'
      : tab === 'none' ? 'Choose a model first' : tab === 'mcp' ? 'No program is connected' : 'No model yet';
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
    this.frame.el.classList.toggle('asks-you', (waits || this.plan.waits) && !typing);
    // It stays open over what is not sent yet.
    this.frame.hold(typing && (waits || (Boolean(text) && this.frame.open)));
  }

  /** What is typed goes to whoever proposes, as a no with words, to the program or to the model. */
  say() {
    const text = this.field.value.trim();
    if (!text) return;
    if (this.waits) {
      this.field.value = '';
      this.send({ do: 'answer', proposal: this.open.proposal, yes: false, words: text });
    } else if (this.tells(text)) this.field.value = '';
    this.typed();
  }

  /** One of the answers is pressed. The pad keeps it for a program that is away. */
  takes(words) {
    if (this.tab === 'mcp') this.send({ do: 'tell', words });
    else this.tells(words);
    this.typed();
  }

  /** What the person says goes to the program or to the model. False when nobody takes it now. */
  tells(text) {
    if (this.program) {
      this.choose(false);
      if (this.view.listing) this.view.lists(false);
      this.send({ do: 'tell', words: text });
      return true;
    }
    if (this.tab === 'local' && this.chat?.ready) {
      this.choose(false);
      if (this.view.listing) this.view.lists(false);
      const talk = this.talks.on;
      const before = this.talks.before(talk);
      this.view.add(talk, { who: 'person', text });
      this.follows(true);
      this.chat.answer(talk, text, before).then((end) => this.view.add(talk, { who: 'answer', text: end }));
      return true;
    }
    return false;
  }

  /** The talk goes on at its end where the person is there, or `always`; what is `fresh` and has to be read shows from its top. */
  follows(always = false, fresh = null) {
    const { talk } = this;
    if (fresh) {
      talk.scrollTop += fresh.getBoundingClientRect().top - talk.getBoundingClientRect().top;
      this.ends = talkEnds(talk);
    }
    else if (always || this.ends) talk.scrollTop = talk.scrollHeight;
  }
}
