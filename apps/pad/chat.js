// The talk with a model on this computer (docs/AGENT.md "The hosts"), in the AI window (agent.js). The program that opened this
// page (`ludwig draft open`) finds the models and runs the talk; what the model proposes comes over the same link as any
// program's. What is said goes into the talks (talks.js).

import { esc, h } from './dom.js';

/** What stands in a talk for an answer that did not come to an end. */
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
    this.talk = null; // the one that is being answered
    this.offered = new WeakMap(); // the answers to press under the last line of a talk
    this.models = null;
    this.note = '';
    this.picker = h('select', { 'aria-label': 'The model on this computer', hidden: '', onchange: () => keep(this.picker.value) });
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

  /** Whether the model takes a text now: one answer at a time. */
  get ready() {
    return !this.talk && Boolean(this.models?.length);
  }

  /** The answers to press in `talk`: none while another text is being answered. */
  offers(talk) {
    return (this.ready && this.offered.get(talk)) || [];
  }

  /** Asks for the answers to press after what was `said` last in `talk`. They come later than the answer, or not at all. */
  async asks(talk, said) {
    const asked = (this.asked = this.call('/page/choices', { model: this.picker.value, ...said }).then((reply) => (reply.ok ? reply.json() : {})).catch(() => ({})));
    const { choices } = await asked;
    if (this.asked !== asked) return; // the person went on meanwhile
    this.asked = null;
    this.offered.set(talk, choices ?? []);
    this.changed();
  }

  /** The answer to `text` in `talk`, where `before` was said. */
  async answer(talk, text, before) {
    this.talk = talk;
    this.offered.delete(talk);
    this.changed();
    let end = null;
    try {
      if (this.asked) {
        this.asked = null;
        await this.call('/page/stop', {}); // what it was thinking of comes too late
      }
      const reply = await this.call('/page/chat', { model: this.picker.value, text, before });
      const said = await reply.json();
      if (!reply.ok) throw new Error(said.error?.detail || said.error?.code);
      end = ENDS[said.outcome]?.(said.text) ?? said.text;
      if (said.outcome === 'answered') this.asks(talk, { text, answer: end });
    } catch (e) {
      end = `No answer: ${e.message}.`;
    }
    this.talk = null;
    this.changed();
    return end;
  }

  /** Ends the answer that is on its way. */
  end() {
    if (!this.talk) return;
    // The program first, or the model would hear a no and go on. When the program is gone, so is the answer.
    this.call('/page/stop', {}).catch(() => {}).then(() => this.stop());
  }
}
