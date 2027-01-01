// What a program means to do, step by step (2.8 c, V525): a person who works together with it moves a step up, takes one over or leaves
// one out, and presses Start, once for the whole plan; nothing is drawn before. After that the list says where the program is. The pad
// keeps the plan; this shows it.

import { esc, h, word } from './dom.js';
import { icon } from './icons.js';

const SAYS = { person: 'you do this', nobody: 'left out' };

export class PlanView {
  constructor(send) {
    Object.assign(this, { send, shown: '', plan: null });
    this.el = h('div', { class: 'plan', role: 'group', 'aria-label': 'Plan', hidden: '' });
  }

  /** Whether the plan waits for the person's Start. */
  get waits() {
    return Boolean(this.plan && !this.plan.started);
  }

  /** The plan as the pad has it, or null. One whose program waits for a word again has come to its end. */
  render(plan, program) {
    this.plan = plan;
    const over = Boolean(plan?.started && program?.waits);
    const now = JSON.stringify([plan, over]);
    if (now === this.shown) return false;
    this.shown = now;
    this.el.hidden = !plan || over;
    if (this.el.hidden) return true;
    const list = h('ol');
    list.append(...plan.steps.map((step, i) => this.step(step, i)));
    const head = h('p', { role: 'status' }, `<b>${this.waits ? 'The plan' : 'Started'}</b>${this.waits ? 'Nothing is drawn before you start it.' : ''}`);
    this.el.replaceChildren(head, list);
    if (this.waits) {
      const row = h('div', { class: 'row' });
      row.append(this.start());
      this.el.append(row);
    }
    this.el.querySelector(`[data-key="${this.held}"]`)?.focus(); // the key that was pressed, on its step
    this.held = null;
    return true;
  }

  start() {
    const key = h('button', { type: 'button', class: 'yes', onclick: () => this.send({ do: 'plan', start: true }) }, word('Start'));
    key.disabled = this.plan.steps.every((s) => s.does !== 'program');
    return key;
  }

  step({ text, does }, i) {
    const { at } = this.plan;
    const li = h('li', { class: does, ...(i === at && { 'aria-current': 'step' }) });
    const said = SAYS[does] ? ` <small>${SAYS[does]}</small>` : '';
    li.append(h('span', {}, `${esc(text)}${said}`));
    if (!this.waits) {
      if (does === 'program' && i < (at ?? 0)) li.classList.add('done');
      return li;
    }
    const key = (name, title, html, goes, attrs = {}) => h('button', {
      type: 'button', class: 'does', title, 'aria-label': `${title}: ${text}`, 'data-key': `${name}${i}`, ...attrs,
      onclick: () => {
        this.held = `${name}${goes.to ?? i}`;
        this.send({ do: 'plan', step: i, ...goes });
      },
    }, html);
    const turns = (name, title, html) => key(name, title, html, { does: does === name ? 'program' : name }, { 'aria-pressed': String(does === name) });
    if (i > 0) li.append(key('up', 'Move it up', icon('up', 14), { to: i - 1 }));
    li.append(turns('person', 'I do this', word('I do this')), turns('nobody', 'Leave it out', word('Skip')));
    return li;
  }
}
