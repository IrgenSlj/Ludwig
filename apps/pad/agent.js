// The AI window (docs/AGENT-MODEL.md "The open drawing"): its key stands over the command line's, and it stays open until
// that is pressed. A tab says who it is for. With No AI nothing is loaded, asked or sent. Under MCP it shows whether a program
// is connected, and what it proposes: that is on the drawing too, in the same colour, with the person's yes or no and a word
// back to it, over what became of the ones before. The pad keeps the list and decides what a yes does; this file only shows it.

import { esc, h } from './dom.js';
import { keyIcon } from './icons.js';
import { key } from './keys.js';
import { keys } from './popup.js';

const TITLE = 'AI: none, a model on this computer, or a program that is connected';
const TABS = [['none', 'No AI'], ['local', 'Local model'], ['mcp', 'MCP']];

/** What a tab says for itself. */
const SAYS = {
  none: () => 'Nothing is loaded, asked or sent.',
  local: () => 'To talk to a model on this computer. This is not built yet.',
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

/** How one before ended, as the list says it. */
const ENDED = {
  saved: () => 'Saved',
  declined: (s) => (s.words ? `No: ${esc(s.words)}` : 'No'),
  gone: () => 'The drawing changed first',
};

export class Agent {
  constructor(el, send) {
    Object.assign(this, { el, send, link: null });
    this.shown = '';
    this.key = key(false, { id: 'ai-key', hidden: '', 'aria-controls': el.id, onclick: () => this.toggle() }, keyIcon('ai'));
    document.body.append(this.key);
  }

  toggle() {
    this.send({ do: 'ai', open: !this.el.classList.contains('on') });
  }

  /** `chosen(tab)` hears which tab is on, now and at each change: only the program's own page has a link to make. */
  follow(chosen) {
    this.chosen = chosen;
    chosen(this.tab);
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
    this.key.setAttribute('aria-expanded', String(ai.open));
    this.key.setAttribute('aria-pressed', String(ai.open));
    this.el.classList.toggle('on', ai.open);
    document.body.style.setProperty('--agent', s.accent ?? 'var(--ink)');
    if (!ai.open) return;
    const all = tab === 'mcp' ? (s.agent ?? []) : [];
    const now = JSON.stringify([tab, this.link, all, s.sheet]);
    if (now === this.shown) return;
    this.shown = now;
    const last = all.at(-1);
    const open = last?.stand === 'open' ? last : null;
    const before = all.filter((one) => one !== open).reverse();
    const kept = this.el.querySelector('details')?.open;
    const words = open?.proposal === this.asked ? this.el.querySelector('input') : null;
    this.asked = open?.proposal;
    this.el.replaceChildren(
      keys('', TABS.map(([value, text]) => ({ value, text, pressed: value === tab })), (value) => this.send({ do: 'ai', tab: value })),
      h('p', { class: 'note', role: 'status' }, esc(SAYS[tab](this.link))),
    );
    if (open) this.el.append(...this.asks(open, s.sheet, words?.value ?? ''));
    if (words) this.el.querySelector('input').focus();
    if (before.length) {
      const list = before.map((one) => `<li>${esc(one.summary)}<small>${ENDED[one.stand](one)}</small></li>`).join('');
      const old = h('details', {}, `<summary>${open ? 'Before' : ENDED[before[0].stand](before[0])}</summary><ul>${list}</ul>`);
      old.open = !!kept;
      this.el.append(old);
    }
  }

  asks({ proposal, summary, ok, on }, sheet, typed) {
    const words = h('input', {
      type: 'text', maxlength: '500', placeholder: 'What should change?', 'aria-label': 'What should change, for the agent',
      onkeydown: (e) => {
        // The keys of the drawing are not for what is typed here.
        e.stopPropagation();
        if (e.key === 'Escape') words.blur();
        if (e.key === 'Enter' && words.value.trim()) answer(false);
      },
    });
    words.value = typed;
    const answer = (yes) => this.send({ do: 'answer', proposal, yes, words: yes ? '' : words.value });
    const row = h('div', { class: 'row' });
    // One whose checks failed cannot be saved.
    if (ok) row.append(h('button', { type: 'button', class: 'yes', onclick: () => answer(true) }, 'Yes'));
    row.append(h('button', { type: 'button', class: 'no', onclick: () => answer(false) }, 'No'), words);
    // It may be on a sheet that is not open: the person can go there to look, which is no yes.
    if (on !== sheet) {
      const go = () => this.send({ do: 'select', sheet: on });
      row.append(h('button', { type: 'button', class: 'there', onclick: go }, 'Go to its sheet'));
    }
    return [h('span', { class: 'label' }, 'The agent proposes'), h('p', { class: 'asks', role: 'status' }, esc(summary)), row];
  }
}
