// A drawing made before one's eyes (PLAN FH6): the house's chapters, a command at a time. What a step does and says is the
// session's (`pad/play.rs`); here is the beat, and the bar that stops it. The drawing is an ordinary one throughout, so whoever
// stops the play draws on in it.

import { h } from './dom.js';

/** Between two steps that show, ms: long enough to see what was drawn before it becomes a solid. */
const BEAT = 320;

export class Player {
  /** `next()` plays a step, `again()` starts from an empty drawing, `end()` shows what was made at last. */
  constructor(doc, { next, again, end, name }) {
    Object.assign(this, { next, again, end, name });
    this.timer = 0;
    this.over = false;
    const key = (text, onclick) => h('button', { type: 'button', onclick }, text);
    this.go = key('Pause', () => (this.over ? this.ask() : this.timer ? this.pause() : this.play()));
    this.one = key('Next step', () => (this.pause(), this.step()));
    this.leave = key('Draw on', () => this.close());
    this.title = h('strong');
    this.count = h('span', { class: 'count' });
    this.said = h('span', { class: 'said' });
    this.done = h('progress', { max: '1', value: '0', 'aria-label': 'How much is built' });
    this.el = h('section', { id: 'play', class: 'panel on', 'aria-label': `${name} being built` });
    const [line, row] = [h('div', { class: 'line' }), h('div', { class: 'row' })];
    line.append(this.title, this.count);
    row.append(this.go, this.one, this.leave);
    this.el.append(line, this.said, this.done, row);
    doc.body.append(this.el);
  }

  play() {
    this.go.textContent = 'Pause';
    const beat = () => {
      this.timer = 0;
      if (this.step()) this.timer = setTimeout(beat, BEAT);
    };
    this.timer = setTimeout(beat, BEAT);
  }

  pause() {
    clearTimeout(this.timer);
    this.timer = 0;
    if (!this.over) this.go.textContent = 'Go on';
  }

  /** Plays up to the next step that shows; says whether there is more. */
  step() {
    let played;
    try {
      do played = this.next();
      while (played?.quiet);
    } catch (e) {
      this.pause();
      this.said.textContent = `This step no longer fits the drawing: ${e.message}`;
      return false;
    }
    if (!played) return this.finish();
    this.title.textContent = `${played.chapter}. ${played.title}`;
    this.count.textContent = `${played.step} of ${played.of}`;
    this.said.textContent = played.said;
    this.said.title = played.said;
    this.done.value = played.step / played.of;
    return true;
  }

  finish() {
    this.over = true;
    this.one.hidden = true;
    this.go.textContent = 'Build it again';
    this.title.textContent = `${this.name} is built`;
    this.said.textContent = 'Every step was a command that a person or a program can give.';
    this.done.value = 1;
    this.end();
    return false;
  }

  /** The drawing of an earlier visit is there: nothing is played until it is asked for. */
  rest() {
    this.over = true;
    this.one.hidden = true;
    this.go.textContent = 'Build it again';
    this.title.textContent = `${this.name}, as you left it`;
  }

  /** Built again it takes the place of this drawing and what was drawn on it, so that takes a second press. */
  ask() {
    if (this.asked) return this.restart();
    this.asked = true;
    this.go.textContent = 'Replace this drawing';
  }

  restart() {
    this.asked = false;
    this.over = false;
    this.one.hidden = false;
    this.again();
    this.play();
  }

  close() {
    this.pause();
    this.el.remove();
  }
}
