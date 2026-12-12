// The settings panel, reached from the file key: what holds for the whole pad rather than for one tool (how a
// latched pen lifts, the screen's size). Each row sends a command; the pad keeps the settings between visits.

import { h } from './dom.js';
import { icon } from './icons.js';
import { Panel } from './panel.js';

export class Settings extends Panel {
  /** `send(cmd)` runs a pad command; `screen(anchor)` opens the screen size panel. */
  constructor(panel, send, screen) {
    super(panel);
    this.lift = {
      press: h('button', { onclick: () => send({ do: 'lift', on: 'press' }) }, 'one tap'),
      double_tap: h('button', { onclick: () => send({ do: 'lift', on: 'double_tap' }) }, 'double tap'),
    };
    const latch = h('div', { class: 'row', role: 'group', 'aria-label': 'A latched pen lifts with' });
    latch.append(this.lift.press, this.lift.double_tap);
    panel.append(
      h('span', { class: 'label' }, 'A pen latched by a double tap lifts with'),
      latch,
      h(
        'button',
        {
          'aria-haspopup': 'dialog',
          onclick: () => {
            const at = this.anchor;
            this.close();
            screen(at);
          },
        },
        `${icon('calibrate', 20)}Screen size`,
      ),
    );
  }

  render(s) {
    for (const [on, b] of Object.entries(this.lift)) b.setAttribute('aria-pressed', String(s.lift === on));
  }
}
