// The window that chooses by what things are (G7b, V234), beside Select's key: chips for what is there, each with its count.
// One press keeps those that say it, the next narrows what is left, and a step pressed again is taken away. The pad says what
// there is (crates/sketchbook/src/pad/choose.rs); this file paints it.

import { h, esc } from './dom.js';
import { icon } from './icons.js';
import { choose, note, Popup } from './popup.js';

const MOST = 7; // chips in a row; the rest wait in a list

export class Sift extends Popup {
  constructor(send) {
    super('sift', 'Choose by what things are');
    this.send = send;
  }

  /** Open while the pad says so, beside `anchor`. */
  render(s, anchor) {
    this.state = s;
    if (!s.choose) return void super.close();
    if (this.open) this.fill();
    else this.show(anchor, () => 'Choose by', () => this.chips());
  }

  /** Closed here, the pad is told; what is chosen stays. */
  close() {
    const was = super.close();
    if (was && this.state?.choose) this.send({ do: 'run', id: 'choose' });
    return was;
  }

  chips() {
    const { choose: c, sheet, palette, own } = this.state;
    if (!c) return null;
    const steps = Object.fromEntries(c.steps.map((s) => [s.by, s.is]));
    const go = (steps, sheet) => this.send({ do: 'sift', sheet, steps });
    const tone = (by, is) => (by !== 'colour' ? null : is === 'medium' ? own : is);
    const chip = (by, is, said, of, on, run) => {
      const name = by === 'colour' ? (palette.find((p) => p.colour === is)?.name ?? said) : said;
      const dot = tone(by, is) ? `<span class="ink" style="--c:${esc(tone(by, is))}"></span>` : '';
      const title = on ? `${name}: ${of} left · press to take it away` : `Keep only: ${name}, ${of}`;
      return h('button', { class: 'chip', title, 'aria-pressed': on ? 'true' : null, 'data-by': by, onclick: run }, `${dot}${esc(name)} <small>${of}</small>${on ? icon('close', 12) : ''}`);
    };
    const row = (label, ...of) => {
      const el = h('div', { class: 'row', role: 'group', 'aria-label': label }, `<span class="label">${esc(label)}</span>`);
      el.append(...of.filter(Boolean));
      return el;
    };

    const what = c.solids ? 'solid' : 'thing';
    const from = c.chosen ? `Of the ${c.whole} chosen` : `Of ${c.whole} ${what}${c.whole === 1 ? '' : 's'} ${c.solids ? 'in the model' : 'on the sheet'}`;
    const where = c.sheets.length > 1 && row('Where', choose('Where', c.sheets.map((s) => [s.id, `${s.name} (${s.of})`]), sheet, (to) => go(steps, to)));
    const trail = c.steps.length > 0 && row(
      'Kept',
      ...c.steps.flatMap((s, i) => {
        const { [s.by]: _, ...rest } = steps;
        return [i > 0 && h('span', { class: 'then' }, '›'), chip(s.by, s.is, s.said, s.left, true, () => go(rest))];
      }),
    );
    const offers = c.offers.map((o) => {
      const more = o.choices.length > MOST ? o.choices.slice(MOST - 1) : [];
      const shown = o.choices.slice(0, o.choices.length - more.length);
      const list = more.length > 0 && choose(`${o.label}, more`, [['', `${more.length} more`, true], ...more.map((m, i) => [String(i), `${m.said} (${m.of})`])], '', (i) => go({ ...steps, [o.by]: more[i].is }));
      return row(o.label, ...shown.map((m) => chip(o.by, m.is, m.said, m.of, false, () => go({ ...steps, [o.by]: m.is }))), list);
    });
    return [where, h('p', { class: 'note', role: 'status' }, esc(from)), trail, ...offers, c.offers.length === 0 && c.steps.length === 0 && note('Nothing here to tell them apart')];
  }
}
