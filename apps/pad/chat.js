// The chat with a model on this computer (docs/AGENT-MODEL.md "Hosts"), under the AI window's own tab. The program that opened
// this page (`ludwig draft open`) finds the models and runs the talk; what the model proposes comes over the same link as
// any program's and waits for the person's yes. What was said is kept here, for as long as the page is open.

import { esc, h } from './dom.js';

/** What stands in the log for an answer that did not come to an end. */
const ENDS = {
  cancelled: () => 'Stopped.',
  budget: (text) => `Stopped: it used up its ${text.replace('_', ' ')}.`,
  failed: (text) => `No answer: ${text}.`,
};

export class Chat {
  /** `call(path, body)` asks the program, as `fetch` answers; `model(name)` has the pad keep the choice; `stop()` turns down what waits. */
  constructor({ call, model, stop }) {
    Object.assign(this, { call, stop });
    this.busy = false;
    this.models = null;
    this.picker = h('select', { 'aria-label': 'The model on this computer', onchange: () => model(this.picker.value) });
    this.note = h('p', { class: 'note', role: 'status' });
    this.log = h('div', { class: 'talk', role: 'log', 'aria-label': 'Said and answered' });
    this.field = h('textarea', {
      rows: '1', maxlength: '4000', placeholder: 'What should be drawn or changed?', 'aria-label': 'To the model',
      onkeydown: (e) => {
        // The keys of the drawing are not for what is typed here.
        e.stopPropagation();
        if (e.key === 'Escape') this.field.blur();
        if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
        e.preventDefault();
        this.say();
      },
    });
    this.key = h('button', { type: 'button', class: 'say does', onclick: () => (this.busy ? this.end() : this.say()) });
    this.head = [this.picker, this.note, this.log];
    this.foot = h('div', { class: 'row write' });
    this.foot.append(this.field, this.key);
    this.shows();
  }

  /** Asks which models there are; `last` is the one talked to before. */
  async find(last) {
    if (this.finding) return;
    this.finding = true;
    this.note.textContent = 'Looking for models on this computer…';
    try {
      const reply = await this.call('/page/models');
      const said = await reply.json();
      if (!reply.ok) throw new Error(said.error?.detail ?? `status ${reply.status}`);
      this.models = said.models;
      this.note.textContent = this.models.length ? '' : 'The model server on this computer has no model yet.';
    } catch (e) {
      this.models = [];
      this.note.textContent = `No model found on this computer: ${e.message}. Start the model server, then choose this tab again.`;
    }
    this.finding = false;
    this.picker.replaceChildren(...this.models.map((name) => h('option', { value: name }, esc(name))));
    if (this.models.includes(last)) this.picker.value = last;
    this.shows();
  }

  shows() {
    this.picker.hidden = this.field.disabled = !this.models?.length;
    this.note.hidden = !this.note.textContent;
    this.key.textContent = this.busy ? 'Stop' : 'Send';
    this.key.disabled = !this.models?.length;
  }

  line(who, text) {
    const p = h('p', { class: who }, esc(text));
    this.log.append(p);
    this.log.scrollTop = this.log.scrollHeight;
    return p;
  }

  async say() {
    const text = this.field.value.trim();
    if (!text || this.busy || !this.models?.length) return;
    this.field.value = '';
    this.busy = true;
    this.line('typed', text);
    const answer = this.line('waits', 'It reads the drawing…');
    this.shows();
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
    this.shows();
  }

  /** Ends the answer that is on its way. */
  end() {
    if (!this.busy) return;
    // The program first, or the model would hear a no and go on. When the program is gone, so is the answer.
    this.call('/page/stop', {}).catch(() => {}).then(() => this.stop());
  }
}
