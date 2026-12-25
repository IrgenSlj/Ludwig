// The settings panel, reached from the file key: what holds for the whole pad rather than for one tool (how a
// latched pen lifts, how slow a double tap may be, when the keys rest, the screen's size). Each row sends a
// command; the pad keeps the settings between visits.

import { h } from './dom.js';
import { icon } from './icons.js';
import { Panel } from './panel.js';

export class Settings extends Panel {
  /** `send(cmd)` runs a pad command; `screen(anchor)` opens the screen size panel. */
  constructor(panel, send, screen, plot) {
    super(panel);
    this.lift = {
      press: h('button', { onclick: () => send({ do: 'lift', on: 'press' }) }, 'one tap'),
      double_tap: h('button', { onclick: () => send({ do: 'lift', on: 'double_tap' }) }, 'double tap'),
    };
    const latch = h('div', { class: 'row', role: 'group', 'aria-label': 'A latched pen lifts with' });
    latch.append(this.lift.press, this.lift.double_tap);
    // The longest pause between the two taps, ms; the pad holds it to 250..1200.
    this.gap = [
      [350, 'quick'],
      [500, 'usual'],
      [800, 'slow'],
      [1100, 'slower'],
    ].map(([ms, name]) => [ms, h('button', { onclick: () => send({ do: 'tap_gap', ms }) }, name)]);
    const gap = h('div', { class: 'row', role: 'group', 'aria-label': 'A double tap may be' });
    gap.append(...this.gap.map(([, b]) => b));
    // When the keys rest out of sight: the file key after `idle` s without input, the switch and the
    // tools `group` s and the plain keys `plain` s after the pointer was last near them; 0 never. The display record keeps everything else as it is.
    this.display = null;
    this.rest = [
      [10, 6, 6, 'soon'],
      [20, 12, 10, 'calm'],
      [60, 30, 30, 'late'],
      [0, 0, 0, 'never'],
    ].map(([idle_s, group_s, plain_s, name]) => {
      const set = () => {
        const d = this.display;
        send({ do: 'display', display: { ...d, rest: { ...d.rest, idle_s, group_s, plain_s } } });
      };
      return [{ idle_s, group_s, plain_s }, h('button', { onclick: set }, name)];
    });
    const rest = h('div', { class: 'row', role: 'group', 'aria-label': 'Keys rest out of sight' });
    rest.append(...this.rest.map(([, b]) => b));
    const align = h('div', { class: 'row', role: 'group', 'aria-label': 'Ink against instrument edges' });
    this.alignment = [['outer', 'Outer'], ['centerline', 'Centerline'], ['inner', 'Inner']].map(([value, name]) =>
      [value, h('button', { onclick: () => send({ do: 'instrument_edge', alignment: value }) }, name)]);
    align.append(...this.alignment.map(([, button]) => button));
    this.stabilization = h('input', { type: 'range', min: '0', max: '100', 'aria-label': 'Stroke stabilization' });
    this.stabilizationRead = h('output');
    this.mediumResponse = h('button', { onclick: () => send({ do: 'stabilization', percent: null }) }, 'By medium');
    this.raw = h('button', { onclick: () => send({ do: 'stabilization', percent: 0 }) }, 'Raw');
    const smoothing = h('div', { class: 'row' });
    smoothing.append(this.stabilization, this.stabilizationRead);
    const response = h('div', { class: 'row' });
    response.append(this.raw, this.mediumResponse);
    this.stabilization.addEventListener('input', () => {
      this.stabilizationRead.value = `${this.stabilization.value}%`;
    });
    this.stabilization.addEventListener('change', () =>
      send({ do: 'stabilization', percent: this.stabilization.valueAsNumber }));
    const instruments = h('input', { type: 'checkbox' });
    instruments.checked = plot.instruments;
    instruments.addEventListener('change', () => plot.set(instruments.checked));
    const plotOptions = h('label', { class: 'row' });
    plotOptions.append(instruments, 'Include instruments when plotting');
    const beside = h('input', { type: 'checkbox' });
    beside.checked = plot.letters.on;
    beside.addEventListener('change', () => plot.letters.set(beside.checked));
    const lettersRow = h('label', { class: 'row' });
    lettersRow.append(beside, 'Letters beside the keys');
    // Sketch and Art are drawn in by hand, often on a small screen: there the command line waits to be asked for.
    this.line = h('input', { type: 'checkbox' });
    this.line.addEventListener('change', () => send({ do: 'line', everywhere: this.line.checked }));
    this.lineRow = h('label', { class: 'row' });
    this.lineRow.append(this.line, 'Command line in Sketch and Art');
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
      h('span', { class: 'label' }, 'Keys rest out of sight'),
      rest,
      h('span', { class: 'label' }, 'Ink against instrument edges'),
      align,
      h('span', { class: 'label' }, 'Stroke stabilization'),
      smoothing,
      response,
      ...this.sizes.map(({ row }) => row),
      plotOptions,
      this.lineRow,
      lettersRow,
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
    this.lineRow.hidden = !s.modes.some((m) => m.id === 'sketch');
    this.line.checked = Boolean(s.prefs.line?.everywhere);
    const r = s.display.rest;
    for (const [t, b] of this.rest) b.setAttribute('aria-pressed', String(Object.keys(t).every((k) => t[k] === r[k])));
    for (const [value, b] of this.alignment) b.setAttribute('aria-pressed', String(s.prefs.instrument_edge === value));
    const strength = s.prefs.stabilization;
    this.mediumResponse.setAttribute('aria-pressed', String(strength == null));
    this.raw.setAttribute('aria-pressed', String(strength === 0));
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
