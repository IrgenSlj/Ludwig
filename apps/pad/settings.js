// The settings panel, reached from the file key: what holds for the whole pad rather than for one tool (how a
// latched pen lifts, how slow a double tap may be, when the keys rest, the screen's size). Each row sends a
// command; the pad keeps the settings between visits.

import { h, joined } from './dom.js';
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
    latch.append(joined([this.lift.press, this.lift.double_tap]));
    // The longest pause between the two taps, ms; the pad holds it to 250..1200.
    this.gap = [
      [350, 'quick'],
      [500, 'usual'],
      [800, 'slow'],
      [1100, 'slower'],
    ].map(([ms, name]) => [ms, h('button', { onclick: () => send({ do: 'tap_gap', ms }) }, name)]);
    const gap = h('div', { class: 'row', role: 'group', 'aria-label': 'A double tap may be' });
    gap.append(joined(this.gap.map(([, b]) => b)));
    // When the keys rest out of sight: the file key after `idle` s without input, the switch and the
    // tools `group` s and the plain keys `plain` s after the pointer was last near them; 0 never. The display record keeps everything else as it is.
    this.display = null;
    const set = (part, what) => send({ do: 'display', display: { ...this.display, [part]: { ...this.display[part], ...what } } });
    this.rest = [
      [10, 6, 6, 'soon'],
      [20, 12, 10, 'calm'],
      [60, 30, 30, 'late'],
      [0, 0, 0, 'never'],
    ].map(([idle_s, group_s, plain_s, name]) => {
      return [{ idle_s, group_s, plain_s }, h('button', { onclick: () => set('rest', { idle_s, group_s, plain_s }) }, name)];
    });
    const rest = h('div', { class: 'row', role: 'group', 'aria-label': 'Keys rest out of sight' });
    rest.append(joined(this.rest.map(([, b]) => b)));
    const align = h('div', { class: 'row', role: 'group', 'aria-label': 'Ink against instrument edges' });
    this.alignment = [['outer', 'Outer'], ['centerline', 'Centerline'], ['inner', 'Inner']].map(([value, name]) =>
      [value, h('button', { onclick: () => send({ do: 'instrument_edge', alignment: value }) }, name)]);
    align.append(joined(this.alignment.map(([, button]) => button)));
    this.stabilization = h('input', { type: 'range', min: '0', max: '100', 'aria-label': 'Stroke stabilization' });
    this.stabilizationRead = h('output');
    this.mediumResponse = h('button', { onclick: () => send({ do: 'stabilization', percent: null }) }, 'By medium');
    this.raw = h('button', { onclick: () => send({ do: 'stabilization', percent: 0 }) }, 'Raw');
    const smoothing = h('div', { class: 'row' });
    smoothing.append(this.stabilization, this.stabilizationRead);
    const response = h('div', { class: 'row' });
    response.append(joined([this.raw, this.mediumResponse]));
    this.stabilization.addEventListener('input', () => {
      this.stabilizationRead.value = `${this.stabilization.value}%`;
    });
    this.stabilization.addEventListener('change', () =>
      send({ do: 'stabilization', percent: this.stabilization.valueAsNumber }));
    // How far a drag turns 3D, by the percent of the usual (V623).
    this.turn = h('input', { type: 'range', min: '25', max: '300', step: '5', 'aria-label': 'Turning in 3D' });
    this.turnRead = h('output');
    this.turn.addEventListener('input', () => { this.turnRead.value = `${this.turn.value}%`; });
    this.turn.addEventListener('change', () => set('hand', { turn: this.turn.valueAsNumber / 100 }));
    const turn = h('div', { class: 'row' });
    turn.append(this.turn, this.turnRead, h('button', { title: 'As it comes', onclick: () => set('hand', { turn: 1 }) }, 'Usual'));
    this.shown = [['plotted', 'Include instruments when plotting'], ['letters', 'Letters beside the keys'], ['speed', 'Speed readings']].map(([id, name]) => {
      const box = h('input', { type: 'checkbox' });
      box.addEventListener('change', () => set('shown', { [id]: box.checked }));
      const row = h('label', { class: 'row' });
      row.append(box, name);
      return { id, box, row };
    });
    this.painter = h('input', { type: 'checkbox', id: 'painters-keys' });
    this.painter.addEventListener('change', () => send({ do: 'typed', text: `set painters keys ${this.painter.checked ? 'on' : 'off'}` }));
    const painter = h('label', { class: 'row', title: 'Shift and a click: a straight stroke. Alt and a click: the colour there. Two digits: one percent.' });
    painter.append(this.painter, "Painter's keys");
    this.sizes = [['template', 'Shaper'], ['protractor', 'Protractor']].map(([kind, name]) => {
      const input = h('input', { type: 'number', step: 'any', 'aria-label': `${name} scale percent` });
      input.addEventListener('change', () => {
        if (!send({ do: 'instrument_size', kind, percent: input.valueAsNumber })) input.value = input.defaultValue;
      });
      const row = h('label', { class: 'row instrument-size' });
      row.append(name, input, '%');
      return { kind, input, row };
    });
    panel.append(
      h('span', { class: 'label' }, 'A pen latched by a double tap lifts with'),
      latch,
      h('span', { class: 'label' }, 'A double tap may be'),
      gap,
      h('span', { class: 'label' }, 'Mouse, trackpad and finger: a drag turns 3D'),
      turn,
      h('span', { class: 'label' }, 'Keys rest out of sight'),
      rest,
      h('span', { class: 'label' }, 'Ink against instrument edges'),
      align,
      h('span', { class: 'label' }, 'Stroke stabilization'),
      smoothing,
      response,
      painter,
      ...this.sizes.map(({ row }) => row),
      ...this.shown.map(({ row }) => row),
      h('p', { class: 'note' }, 'Double-tap the small cross to reposition a move or rotate handle.'),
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
    for (const [ms, b] of this.gap) b.setAttribute('aria-pressed', String(s.tap_gap_ms === ms));
    this.display = s.display;
    const r = s.display.rest;
    for (const { id, box } of this.shown) box.checked = s.display.shown[id];
    for (const [t, b] of this.rest) b.setAttribute('aria-pressed', String(Object.keys(t).every((k) => t[k] === r[k])));
    for (const [value, b] of this.alignment) b.setAttribute('aria-pressed', String(s.prefs.instrument_edge === value));
    if (document.activeElement !== this.turn) this.turn.value = String(Math.round(s.display.hand.turn * 100));
    this.turnRead.value = `${this.turn.value}%`;
    const strength = s.prefs.stabilization;
    this.mediumResponse.setAttribute('aria-pressed', String(strength == null));
    this.raw.setAttribute('aria-pressed', String(strength === 0));
    this.painter.checked = s.prefs.painter !== false;
    if (document.activeElement !== this.stabilization || strength == null) {
      this.stabilization.value = String(strength ?? 0);
    }
    this.stabilizationRead.value = strength == null ? '' : `${this.stabilization.value}%`;
    for (const { kind, input, row } of this.sizes) {
      const tool = s.prefs.desk.find((d) => d.kind === kind && d.out);
      row.hidden = !tool;
      if (!tool) continue;
      const percent = String(Number(((tool.size ?? 1) * 100).toPrecision(12)));
      const keep = document.activeElement === input && input.value !== input.defaultValue;
      input.defaultValue = percent;
      if (!keep) input.value = percent;
    }
  }
}
