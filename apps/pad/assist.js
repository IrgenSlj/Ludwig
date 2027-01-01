// What helps the hand to be exact (V297), in one window over the AI's: ortho, the angle steps and what a place
// snaps to. The pad holds the settings and draws the signs (crates/sketchbook/src/pad/assist.rs); this file paints them.

import { h, esc } from './dom.js';
import { keyIcon } from './icons.js';
import { key } from './keys.js';
import { PanelFrame } from './panelframe.js';
import { keys, oneOf } from './popup.js';

const TITLE = 'Assist: ortho, angle steps and snap (Ctrl 4)';
const SIGN = 7; // px from the middle of a kind's sign to its side

/** A kind's sign as it shows at the point. */
export const sign = (lines) => `<svg width="18" height="18" viewBox="-9 -9 18 18" aria-hidden="true"><path d="${lines.map(([a, b]) => [a, b].map(([x, y], i) => `${'ML'[i]}${(x * SIGN).toFixed(2)} ${(-y * SIGN).toFixed(2)}`).join('')).join('')}"/></svg>`;

export class Assist {
  /** `side` holds the window; `send(cmd)` runs a pad command. */
  constructor(side, send) {
    this.send = send;
    this.key = key(false, { id: 'assist-key', title: TITLE, 'aria-label': TITLE, 'aria-controls': 'assist', onclick: () => this.toggle() }, keyIcon('assist'));
    const el = h('div', { id: 'assist', class: 'panel', role: 'dialog', 'aria-label': 'Assist' });
    document.body.append(this.key, el);
    this.frame = new PanelFrame(side, el, {
      id: 'assist', name: 'Assist', sign: keyIcon('assist'), key: this.key, toggle: () => this.toggle(),
      at: () => 2, // over the AI window's
    });
    this.now = h('span', { class: 'f-about', role: 'status' });
    this.frame.last.append(this.now);
  }

  toggle() {
    if (!this.frame.bring()) this.send({ do: 'run', id: 'assist' });
  }

  render({ assist }) {
    this.key.classList.toggle('holds', assist.ortho);
    this.now.textContent = [assist.ortho && 'Ortho', assist.polar && `${assist.step}°`, assist.osnap && 'Snap'].filter(Boolean).join(' · ') || 'All off';
    if (assist.open) this.fill(assist);
    this.frame.show(assist.open);
  }

  fill(a) {
    const run = (id) => this.send({ do: 'run', id });
    const set = (what) => this.send({ do: 'assist', ...what });
    const held = document.activeElement?.closest?.('#assist .f-rows button')?.title;
    const head = (id, text, title, pressed) => keys('', [{ value: id, text, title, pressed }], run);
    const both = keys('', [
      { value: { lines: !a.lines }, text: 'Lines', title: 'Lines go to the angle steps', pressed: a.lines },
      { value: { instruments: !a.instruments }, text: 'Instruments', title: 'Instruments turn by the angle steps', pressed: a.instruments },
    ], set);
    const kinds = h('div', { class: 'snaps', role: 'group', 'aria-label': 'What a place snaps to' });
    for (const { id, name, lines } of a.signs) {
      const on = !a.off.includes(id);
      kinds.append(h('button', { title: `Snap: ${name}`, 'aria-pressed': String(on), onclick: () => set({ kind: id, on: !on }) }, `${sign(lines)}<span>${esc(name)}</span>`));
    }
    const steps = oneOf('', a.steps.map((n) => ({ value: { step: n }, text: `${n}°`, title: `Steps of ${n} degrees`, pressed: a.step === n })), set);
    steps.classList.toggle('rests', !a.polar);
    both.classList.toggle('rests', !a.polar);
    kinds.classList.toggle('rests', !a.osnap);
    this.frame.rows.replaceChildren(
      head('ortho', 'Ortho', 'Ortho: level or upright from the last place (F8)', a.ortho),
      h('hr'),
      head('polar', 'Angle steps', 'Angle steps (F10)', a.polar), steps, both,
      h('hr'),
      head('osnap', 'Snap', 'Snap to exact points (F3)', a.osnap), kinds,
      h('hr'),
      head('line_weights', 'Line weights', 'Line weights: a drawing shows how thick its lines print', a.weights),
      head('at_pointer', 'Values at pointer', 'Values at pointer: length and angle while one draws, and what is typed', a.values),
      head('points', 'Points', 'Points: the ends, corners and centres of the one thing that is picked (F9)', a.points !== 'off'),
    );
    if (held) this.frame.rows.querySelector(`button[title="${CSS.escape(held)}"]`)?.focus();
  }
}
