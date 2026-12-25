// The talk with a model on this computer (docs/AGENT-MODEL.md "Hosts"), in the AI window (agent.js). The program that opened this
// page (`ludwig draft open`) finds the models and runs the talk; what the model proposes comes over the same link as any
// program's. What was said is kept here, for as long as the page is open.

import { esc, h } from './dom.js';

/** What stands in the talk for an answer that did not come to an end. */
const ENDS = {
  cancelled: () => 'Stopped.',
  budget: (text) => `Stopped: it used up its ${text.replace('_', ' ')}.`,
  failed: (text) => `No answer: ${text}.`,
};

export class Chat {
  /** `call(path, body)` asks the program, as `fetch` answers; `keep(name)` has the pad keep the choice; `stop()` turns down what
   * waits; `changed()` hears each time that something here did. */
  constructor({ call, keep, stop, changed }) {
    Object.assign(this, { call, stop, changed });
    this.busy = false;
    this.models = null;
    this.note = '';
    this.picker = h('select', { 'aria-label': 'The model on this computer', hidden: '', onchange: () => keep(this.picker.value) });
    this.log = h('div', { class: 'log', role: 'log', 'aria-label': 'Said and answered' });
  }

  /** Asks which models there are; `last` is the one talked to before. */
  async find(last) {
    if (this.finding) return;
    this.finding = true;
    this.says('Looking for models on this computer…');
    try {
      const reply = await this.call('/page/models');
      const said = await reply.json();
      if (!reply.ok) throw new Error(said.error?.detail ?? `status ${reply.status}`);
      this.models = said.models;
      this.note = this.models.length ? '' : 'The model server on this computer has no model yet.';
    } catch (e) {
      this.models = [];
      this.note = `No model found on this computer: ${e.message}. Start the model server, then choose Local model again.`;
    }
    this.finding = false;
    this.picker.replaceChildren(...this.models.map((name) => h('option', { value: name }, esc(name))));
    this.picker.hidden = !this.models.length;
    if (this.models.includes(last)) this.picker.value = last;
    this.changed();
  }

  says(note) {
    this.note = note;
    this.changed();
  }

  line(who, text) {
    const p = h('p', { class: who }, esc(text));
    this.log.append(p);
    return p;
  }

  /** Whether the model takes it: one answer at a time. */
  say(text) {
    if (this.busy || !this.models?.length) return false;
    this.answer(text);
    return true;
  }

  async answer(text) {
    this.busy = true;
    this.line('typed', text);
    const answer = this.line('waits', 'Working …');
    this.changed();
    let end = null;
    try {
      const reply = await this.call('/page/chat', { model: this.picker.value, text });
      const said = await reply.json();
      if (!reply.ok) throw new Error(said.error?.detail || said.error?.code);
      end = ENDS[said.outcome]?.(said.text) ?? said.text;
    } catch (e) {
      end = `No answer: ${e.message}.`;
    }
    answer.className = 'said';
    answer.textContent = end;
    this.busy = false;
    this.changed();
  }

  /** Ends the answer that is on its way. */
  end() {
    if (!this.busy) return;
    // The program first, or the model would hear a no and go on. When the program is gone, so is the answer.
    this.call('/page/stop', {}).catch(() => {}).then(() => this.stop());
  }
}
