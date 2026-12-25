// The AI window (docs/AGENT-MODEL.md "The open drawing"): its key stands over the command line's, and it stays open until
// that is pressed. A tab says who it is for. With No AI nothing is loaded, asked or sent. Under MCP it shows whether a program
// is connected; under Local model is the chat (chat.js). Three keys say which steps wait for the person. What either proposes stands here and on the drawing, in the same
// colour, with the person's yes or no and a word back, over what became of the ones before. The pad keeps the list and
// decides what a yes does; this file only shows it.

import { Chat } from './chat.js';
import { esc, h, word } from './dom.js';
import { PanelFrame } from './panelframe.js';
import { ABOVE } from './tiles.js';
import { keyIcon } from './icons.js';
import { key } from './keys.js';
import { keys } from './popup.js';

const TITLE = 'AI: none, a model on this computer, or a program that is connected';
const TABS = [['none', 'No AI'], ['local', 'Local model'], ['mcp', 'MCP']];

/** The keys under a tab that has an agent, and what each means: the pad decides by it which steps wait (N3.8b). */
const ASK = [
  ['each', 'Ask each time', 'Every step waits for your yes.'],
  ['matters', 'Ask when it matters', 'A step is drawn at once. One that deletes, makes a figure or changes a sheet you did not open waits for your yes.'],
  ['never', 'Never ask', 'Every step is drawn at once, and Undo takes it back. Only a deletion still waits for your yes.'],
];

/** What a tab says for itself. */
const SAYS = {
  none: () => 'Nothing is loaded, asked or sent.',
  local: () => 'This page cannot reach a model on this computer. The program can: open the drawing with ludwig draft open.',
  mcp: (link) => LINK[link] ?? LINK.none,
};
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

/** How one before ended, as the list says it. */
const ENDED = {
  saved: () => 'Saved',
  declined: (s) => (s.words ? `No: ${esc(s.words)}` : 'No'),
  gone: () => 'The drawing changed first',
};

export class Agent {
  constructor(el, side, send) {
    Object.assign(this, { send, link: null });
    this.shown = '';
    this.tabs = h('div', { class: 'tabs' });
    this.list = h('div', { class: 'proposed' });
    this.key = key(false, { id: 'ai-key', hidden: '', 'aria-controls': el.id, onclick: () => this.toggle() }, keyIcon('ai'));
    // Under the view's name: where the agent is, or that it chose other views, while the person's hand keeps the window as it
    // is. It takes them there.
    this.away = h('button', { type: 'button', id: 'agent-at', class: 'flat', hidden: '', onclick: () => this.along() });
    document.body.append(this.key, this.away);
    this.frame = new PanelFrame(side, el, {
      id: 'agent', name: 'AI', sign: keyIcon('ai'), key: this.key, toggle: () => this.toggle(),
      at: () => (document.body.classList.contains('has-line') ? 1 : 0), most: (below) => innerHeight - ABOVE - below,
    });
    this.frame.rows.append(this.tabs, this.list);
  }

  toggle() {
    if (!this.frame.bring()) this.send({ do: 'ai', open: !this.frame.on });
  }

  /** The window goes along with the agent from now on. */
  along() {
    this.send({ do: 'ai', follow: true });
  }

  /** For the page a program opened: `chosen(tab)` hears which tab is on, now and at each change, and `call` asks the program. */
  follow(chosen, call) {
    const model = (model) => this.send({ do: 'ai', model });
    this.chat = new Chat({ call, model, stop: () => this.state?.ai.waits && this.send({ do: 'answer', proposal: this.asked, yes: false, words: '' }) });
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

  /** Shows the window as the pad has it; what is being typed stays while the proposal does. */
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
    document.body.style.setProperty('--agent', s.accent ?? 'var(--pad-ink)');
    const at = s.sheets.find((sh) => sh.id === ai.away);
    this.away.hidden = APART.includes(this.link) || !(at || ai.views);
    this.away.textContent = at ? `The agent is on ${at.name}` : 'The agent chose other views';
    this.away.title = `${at ? `Go to ${at.name}` : 'See them'}, and go along with the agent until you draw or move the view`;
    if (!ai.open) return;
    const chat = tab === 'local' ? this.chat : null;
    const all = tab === 'none' ? [] : (s.agent ?? []);
    const now = JSON.stringify([tab, this.link, all, s.sheet, ai.ask, ai.waits]);
    if (now === this.shown) return;
    this.shown = now;
    const last = all.at(-1);
    const open = last?.stand === 'open' ? last : null;
    const before = all.filter((one) => one !== open).reverse();
    const kept = this.list.querySelector('details')?.open;
    const words = open?.proposal === this.asked ? this.list.querySelector('input') : null;
    this.asked = open?.proposal;
    const who = keys('', TABS.map(([value, text]) => ({ value, text, pressed: value === tab })), (value) => this.send({ do: 'ai', tab: value }));
    // The line at the foot: the answer that is waited for, but not in the place of what is being typed there; else what one
    // says to the model, else who it is for.
    const answers = open && ai.waits ? this.answers(open) : null;
    const typing = chat && (chat.foot.contains(document.activeElement) || chat.foot.querySelector('textarea').value);
    const line = answers && !typing ? answers : chat ? [chat.foot] : [who];
    this.tabs.replaceChildren(
      ...(line[0] === who ? [] : [who]),
      ...(chat ? [] : [h('p', { class: 'note', role: 'status' }, esc(SAYS[tab](this.link)))]),
      ...(chat || tab === 'mcp' ? this.permits(ai.ask) : []),
    );
    // The chat keeps its place, or what is typed in it would lose the caret.
    if (this.chatOn !== chat) {
      this.chatOn = chat;
      this.frame.rows.replaceChildren(this.tabs, ...(chat?.head ?? []), this.list);
    }
    if (line.length !== 1 || line[0] !== this.frame.last.firstChild) this.frame.last.replaceChildren(...line);
    this.list.replaceChildren(...(open ? this.asks(open, s, words?.value ?? '') : []), ...(typing && answers ? [answers[0]] : []));
    if (words) this.list.querySelector('input').focus();
    if (before.length) {
      const list = before.map((one) => `<li>${esc(one.summary)}<small>${ENDED[one.stand](one)}</small></li>`).join('');
      const old = h('details', {}, `<summary>${open ? 'Before' : ENDED[before[0].stand](before[0])}</summary><ul>${list}</ul>`);
      old.open = !!kept;
      this.list.append(old);
    }
  }

  /** The keys that say when a step waits for a yes, and what the pressed one means. */
  permits(ask) {
    const row = keys('', ASK.map(([value, text]) => ({ value, text, pressed: value === ask })), (value) => this.send({ do: 'ai', ask: value }));
    row.classList.add('ask');
    row.setAttribute('aria-label', 'When the agent asks you');
    return [row, h('p', { class: 'note' }, esc(ASK.find(([value]) => value === ask)[2]))];
  }

  /** Yes and No, and what they are about. */
  answers({ proposal, summary, ok }) {
    const answer = (yes) => this.send({ do: 'answer', proposal, yes, words: yes ? '' : this.list.querySelector('input')?.value ?? '' });
    const row = h('div', { class: 'row' });
    // One whose checks failed cannot be saved.
    if (ok) row.append(h('button', { type: 'button', class: 'yes', onclick: () => answer(true) }, word('Yes')));
    row.append(h('button', { type: 'button', class: 'no does', onclick: () => answer(false) }, word('No')));
    return [row, h('span', { class: 'f-about', title: summary }, esc(summary))];
  }

  asks({ proposal, summary, on }, { sheet, ai }, typed) {
    const said = h('p', { class: 'asks', role: 'status' }, esc(summary));
    // It waits for nobody: its program saves it next.
    if (!ai.waits) return [h('span', { class: 'label' }, 'The agent draws'), said];
    const words = h('input', {
      type: 'text', maxlength: '500', placeholder: 'What should change?', 'aria-label': 'What should change, for the agent',
      onkeydown: (e) => {
        // The keys of the drawing are not for what is typed here.
        e.stopPropagation();
        if (e.key === 'Escape') words.blur();
        if (e.key === 'Enter' && words.value.trim()) this.send({ do: 'answer', proposal, yes: false, words: words.value });
      },
    });
    words.value = typed;
    const row = h('div', { class: 'row' });
    row.append(words);
    // It may be on a sheet that is not open: the person can go there to look, which is no yes.
    if (on !== sheet) {
      const go = () => (on === ai.away ? this.along() : this.send({ do: 'select', sheet: on }));
      row.append(h('button', { type: 'button', class: 'there does', onclick: go }, word('Go to its sheet')));
    }
    return [h('span', { class: 'label' }, 'The agent proposes'), said, row];
  }
}
