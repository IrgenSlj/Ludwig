// The chrome, drawn from the pad's chrome state: one rail of rounded-square keys on the left (the file key with the mark at
// its head, the tools and what they draw with) over the foot (undo, redo, the layers and the zoom, one block that
// never wraps, and the close key under it when a host opened the pad), the column and panels they open, the scale
// bar, the hint beside the active tool, the note field and the toast; the keys rest and wake by the display
// settings, and presenting hides them all. Every key sends a command; nothing here decides.

import { Agent } from './agent.js';
import { esc, railEdge } from './dom.js';
import { CopyFields } from './family.js';
import { keyIcon } from './icons.js';
import { key, Column } from './keys.js';
import { Tools } from './tools.js';
import { Modes } from './modes.js';
import { ModeSets } from './modesets.js';
import { Values } from './values.js';
import { Import } from './import.js';
import { Layers } from './layers.js';
import { CommandLine } from './line.js';
import { FileMenu } from './file.js';
import { Settings } from './settings.js';
import { host, close } from './host.js';
import { Calibrate } from './calibrate.js';
import { Writer } from './writer.js';
import { Rest } from './rest.js';
import { Full } from './full.js';
import { bindZoom } from './zoom.js';

/** The zoom key's choices: on a page to scale a step is the next standard scale, else the next zoom. */
const ZOOM = [
  ['zoom_in', 'Closer (=)', { do: 'step', by: 1 }],
  ['zoom_out', 'Farther (-)', { do: 'step', by: -1 }],
  ['fit', 'Show selection or all', { do: 'run', id: 'zoom_selection' }],
  ['home', 'Home framing', { do: 'home' }],
  ['calibrate', 'Screen size', null],
];

/** The array's two ways, in the tool's order: what the mode key says, its two fields and the numbers they start at. */
const COMBINE = {
  union: 'Pick each part to join to it · Esc ends',
  subtract: 'Pick each part to take out of it · Esc ends',
  intersect: 'Pick the part whose common piece stays · Esc ends',
  split: 'Pick one straight line across it · Esc ends',
};
/** Shell's and Rim's ways, in the order Tab goes through them. */
const FINISH = {
  shell: ['Open at the front', 'Open at the back', 'Open at both ends', 'Closed all round'],
  rim: ['Front, rounded', 'Front, cut off', 'Back, rounded', 'Back, cut off'],
};
const NO_FIGURE = 'A part is made from a figure: open one in the sheets, or make one there with New figure';
/** Break's two ways, by what is picked already. */
const BREAK = [
  ['Pick the path to break · Tab takes a piece out', 'Pick where it breaks'],
  ['Pick the path to take a piece out of · Tab for one point', 'Pick where the piece starts', 'Pick where it ends'],
];
/** Stretch's steps, by what is picked already. */
const STRETCH = ['Drag a window over the corners to move', 'Pick the window\'s other corner', 'Pick where from', 'Pick where to'];
/** The hints of the paper tools, the screen print, the lights and the typewriter, and what Tab changes. */
const CRAFT = {
  cut_paper: 'Draw round a piece, or click in a closed shape · Tab tears',
  scissors: 'Cut right across the paper, or round for a window · Tab tears',
  screen_print: 'Pull the squeegee across a closed shape, or draw round one · Tab for dots',
  laser: 'Tap a line, a label or, to engrave, in a closed shape; or draw · Tab for the next job',
  neon: 'Draw a tube, or click a line or a label to light it',
  leds: 'Draw a strip, or click a line or a label to light it',
  typewriter: 'Click where the line starts, then type · click beside it to finish',
};
/** What Combine makes, in the order Tab goes through them. */
const SHAPES = ['Together', 'Without the others', 'What they share'];
const ARRAYS = [
  {
    name: 'Columns × rows', hint: 'Pick a base point, then the place of the next copy across and up',
    labels: ['Columns, the original included', 'Rows, the original included'], least: [1, 1], numbers: [3, 2],
  },
  {
    name: 'Round a centre · places, degrees', hint: 'Pick the centre',
    labels: ['Places, the original included', 'Degrees from the original to the last copy; 360 shares a full turn'],
    least: [2, -360], numbers: [6, 360],
  },
];

export class Chrome {
  /**
   * `send(cmd)` runs a pad command and says whether the pad took it; `pad.book()` gives the book's text;
   * `canvas` is the drawn sheet; `on.mode(m)` acts on a mode the pad sent, `on.launch(key)` on the launch key;
   * `on.pictures` holds the kept pictures' bytes, which a saved file carries.
   */
  constructor(root, send, pad, canvas, screen, plot, on) {
    const $ = (sel) => root.querySelector(sel);
    this.send = send;
    this.on = on;
    this.modeSets = new ModeSets(pad, send, on.mode, on.exact);
    this.modes = new Modes($('#modes'), on.mode, (el) => this.modeSets.show(el));
    this.el = { rail: $('#rail'), foot: $('#foot'), hint: $('#hint'), toastBox: $('#toast'), bar: $('#bar') };
    this.toolMode = $('#tool-mode');
    this.toolMode.addEventListener('click', () => send({ do: 'cycle' }));
    this.tangentRadius = $('#tangent-radius');
    this.polygonSides = $('#polygon-sides');
    this.cornerLength = $('#corner-length');
    this.copyFields = new CopyFields($('#copy-fields'), send);
    this.arrayFields = [$('#array-first'), $('#array-second')];
    this.arrayNumbers = ARRAYS.map((a) => [...a.numbers]);
    for (const field of [this.tangentRadius, this.polygonSides, this.cornerLength, ...this.arrayFields]) {
      field.addEventListener('input', () => {
        const place = this.arrayFields.indexOf(field);
        if (place >= 0) {
          const numbers = this.arrayNumbers[this.arrayMode];
          numbers[place] = field.value === '' ? null : field.valueAsNumber;
          send({ do: 'text', text: JSON.stringify(numbers) });
          return;
        }
        const text = field.validity.badInput ? '-' : field.value === '' ? '' : String(field.valueAsNumber);
        send({ do: 'text', text });
      });
      field.addEventListener('keydown', (event) => {
        if (event.key !== 'Enter' && event.key !== 'Escape') return;
        field.blur();
        if (event.key === 'Escape') send({ do: 'cancel' });
        event.preventDefault();
        event.stopPropagation();
      });
    }
    this.column = new Column($('#column'));
    this.tools = new Tools($('#tools'), this.column, send);
    this.values = new Values($('#values'), this.column, send);
    this.layers = new Layers($('#layers'), send, screen, on.ludwig);
    this.calibrate = new Calibrate($('#calibrate'), send);
    this.settings = new Settings($('#settings'), send, (at) => this.calibrate.toggle(at), plot);
    const toast = (t) => this.toast(t);
    this.file = new FileMenu($('#file'), {
      pad, files: on.files, step: on.step, send, toast, canvas, settings: (at) => this.settings.toggle(at),
      drawing: (file) => this.import.open(file), pictures: on.pictures, named: () => this.state?.pictures ?? [], saved: on.saved,
    });
    this.import = new Import({ pad, files: on.files, fx: on.fx, send, toast, drafting: on.drafting, anchor: () => this.el.rail.querySelector('.mark') });
    this.writer = new Writer($('#note'), send);
    this.agent = new Agent($('#agent'), send);
    this.line = new CommandLine($('#line'), send, on.act);
    this.rest = new Rest();
    this.state = null;
    this.head();
    this.foot();
  }

  /** The file key at the rail's head: the mark, opening save, open, export and the settings; held, full screen; tapped three times, presenting. */
  head() {
    const title = 'File: save, open, export, settings · hold for full screen (F) · three taps to present (Shift F)';
    const file = key(true, { title, 'aria-label': title, 'aria-haspopup': 'dialog' });
    file.classList.add('mark');
    file.innerHTML = document.getElementById('mark').innerHTML;
    this.full = new Full(file, this.send, (t) => this.toast(t));
    file.onclick = () => this.full.took() || this.file.toggle(file);
    this.el.rail.prepend(file, Object.assign(document.createElement('span'), { className: 'gap' }));
  }

  /** The keys of the foot, under the rail. */
  foot() {
    const plain = (id, title, onclick) => key(false, { title, 'aria-label': title, onclick }, keyIcon(id));
    this.undo = plain('undo', 'Undo (Ctrl Z)', () => this.send({ do: 'undo' }));
    this.redo = plain('redo', 'Redo (Ctrl Shift Z)', () => this.send({ do: 'redo' }));
    const layers = plain('layers', 'Layers: paper, trace and Screen', () => this.layers.toggle(layers));
    layers.setAttribute('aria-haspopup', 'dialog');
    this.zoom = key(false, { 'aria-haspopup': 'true', title: 'Drag up or down to zoom, left or right to pan · double-tap to fit' });
    const act = (cmd) => () => {
      if (cmd) return this.send(cmd);
      this.column.close();
      this.calibrate.toggle(this.zoom);
    };
    const zoomTo = (focus) =>
      this.column.shows(this.zoom)
        ? this.column.close()
        : this.column.show(
            this.zoom,
            ZOOM.map(([id, name, cmd]) =>
              key(false, {
                'aria-label': name,
                disabled: id === 'fit' && !this.state?.status.selected ? '' : null,
                onclick: act(cmd),
              }, `${keyIcon(id)}<span class="name">${esc(name)}</span>`),
            ),
            { focus, label: 'Zoom' },
          );
    bindZoom(this.zoom, { tap: zoomTo, close: () => this.column.close(), send: this.send,
      gap: () => this.state?.tap_gap_ms ?? 500 });
    for (const k of [layers, this.zoom]) k.classList.add('flat'); // they work on the drawing, which 3D does not show
    this.el.foot.append(this.redo, this.undo, layers, this.zoom);
    if (!host) return;
    // The close key keeps the very bottom, under the rail, however the rail wraps.
    const shut = plain('close', `Close: back to ${host}`, close);
    shut.id = 'close';
    document.body.classList.add('hosted');
    document.body.append(shut);
  }

  /** The program's launch key, at the very bottom left as a host's close key: Ludwig's opens the pad. */
  launcher(entry) {
    const title = `${entry.name}: opens in front`;
    this.launchKey = key(false, { title, 'aria-label': title, onclick: () => this.on.launch(entry) }, keyIcon('free'));
    this.launchKey.id = 'launch';
    document.body.classList.add('hosted');
    document.body.append(this.launchKey);
  }

  /** Closes whatever is open over the sheet; says whether anything was. */
  dismiss() {
    return this.import.close() || this.column.close() || this.layers.settings.close() || this.layers.close() || this.file.close() || this.settings.close() || this.calibrate.close();
  }

  render(s) {
    this.state = s;
    // Undo and redo show only when there is something to take back or bring back.
    this.undo.hidden = !s.can_undo;
    this.redo.hidden = !s.can_redo;
    this.tools.render(s);
    this.modes.render([...s.modes, ...(s.own_modes ?? [])]);
    this.modeSets.render();
    if (s.launch && !this.launchKey) this.launcher(s.launch);
    this.values.render(s);
    // After the value keys, which may wrap the rail into a second column.
    this.modes.place(railEdge() + 12);
    this.layers.render(s);
    this.settings.render(s);
    this.agent.render(s);
    this.line.render(s);
    this.calibrate.render(s);
    const zoom = s.scale ? `1:${fmt(s.scale)}` : `${Math.round(s.zoom * 100)}%`;
    if (this.zoom.dataset.shows !== zoom) {
      this.zoom.dataset.shows = zoom;
      this.zoom.innerHTML = `<span class="read">${zoom}</span>`;
      this.zoom.setAttribute('aria-label', s.scale ? `Scale ${zoom}` : `Zoom ${zoom}`);
    }
    this.bar(s.bar);
    this.hint(s);
    this.full.render(s);
    if (s.presenting) this.dismiss();
    this.rest.render(s.display, s.presenting);
    if (s.values_at) this.rest.stay('values'); // afloat at the pointer: awake, and held so (rest.js)
    this.writer.show(s.status.editing, s.ink_shown);
    if (s.notice && s.notice.seq !== this.noticeSeq) {
      this.noticeSeq = s.notice.seq;
      this.toast(s.notice.text);
    }
  }

  /** The view moved. */
  view(m) {
    this.writer.view(m);
  }

  /** A scale bar at the foot beside the rail, where the sheet is to scale: equal parts of a round length. */
  bar(b) {
    const el = this.el.bar;
    const sig = b ? `${b.px.toFixed(1)}|${b.parts}|${b.label}` : '';
    if (el.dataset.shows === sig) return;
    el.dataset.shows = sig;
    el.classList.toggle('on', Boolean(b));
    if (!b) return;
    const part = b.px / b.parts;
    let cells = '';
    for (let i = 0; i < b.parts; i++) cells += `<rect x="${(0.5 + i * part).toFixed(2)}" y=".5" width="${part.toFixed(2)}" height="5"${i % 2 ? '' : ' class="dark"'}/>`;
    el.innerHTML = `<svg width="${Math.ceil(b.px + 1)}" height="6" aria-hidden="true">${cells}</svg><span>${esc(b.label)}</span>`;
    el.setAttribute('aria-label', `Scale bar ${b.label}`);
    el.style.left = `max(${railEdge() + 14}px, calc(var(--part-left, 0px) + 14px))`;
  }

  /** What the tool holds, beside its key: a latched pen, a selection, which of several candidates shows. */
  hint(s) {
    const st = s.status;
    // The figure Place view shows next, by its place among the book's.
    const figure = s.tool === 'place_view' && s.sheets.filter((sh) => sh.figure)[st.choice?.[0] ?? 0];
    const block = s.tool === 'place_block' && s.sheets.filter((sh) => sh.block)[st.choice?.[0] ?? 0];
    const in3d = s.modes.some((m) => m.on && m.id === '3d');
    const say = [];
    if (s.latched) say.push(s.lift === 'press' ? 'Pen down · tap to lift' : 'Pen down · double tap to lift');
    if (s.tool === 'rotate') say.push('Pick a pivot, then an angle from sheet +X · Esc cancels');
    else if (s.tool === 'mirror') say.push('Pick two points on the mirror axis');
    else if (s.tool === 'align') say.push('Pick a point, where it goes, a second point, then the way it turns');
    else if (s.tool === 'scale') say.push('Pick a pivot, then points at the original and desired distances');
    else if (s.tool === 'line' && [...s.modes, ...(s.own_modes ?? [])].some((m) => m.on && ['design', 'art'].includes(m.from ?? m.id))) say.push('Pick two points · right click finishes · C closes');
    else if (s.tool === 'circle') say.push([
      'Pick a centre, then a point on the circle',
      'Pick both ends of a diameter',
      'Pick three points on the circle',
      'Pick both edges on the desired sides. Move or type the radius, then tap to place.',
      'Pick three edges on the desired sides near the contacts.',
    ][st.choice?.[0] ?? 0]);
    else if (s.tool === 'arc') say.push([
      'Pick the start, a point on the arc, then the end',
      'Pick the start, centre, then end direction',
      'Pick the start, centre, then end direction',
      'Pick both ends, then the side and height of the bow',
    ][st.choice?.[0] ?? 0]);
    else if (s.tool === 'ellipse') say.push(st.choice?.[0]
      ? 'Pick both ends of an axis, then how wide it is'
      : 'Pick the centre, the end of an axis, then how wide it is');
    else if (s.tool === 'smooth_curve') say.push('Pick the points it goes through · Enter ends · the first point closes it');
    else if (s.tool === 'rectangle') say.push(st.choice?.[0]
      ? 'Pick a side, then its height'
      : 'Pick opposite corners');
    else if (s.tool === 'polygon') say.push(st.choice?.[0]
      ? 'Pick the centre, then a side midpoint'
      : 'Pick the centre, then a vertex');
    else if (s.tool === 'trim') say.push('Pick the portion to remove');
    else if (s.tool === 'extend') say.push('Pick near the end to extend');
    else if (s.tool === 'break') say.push(BREAK[st.choice?.[0] ? 1 : 0][st.selected] ?? '');
    else if (s.tool === 'equal_parts') say.push('Type how many parts, then pick the path');
    else if (s.tool === 'fillet' || s.tool === 'chamfer') say.push(st.selected
      ? 'Pick the second side to keep'
      : 'Pick the first side to keep');
    else if (s.tool === 'offset') say.push(st.selected ? 'Pick the side to offset to' : 'Pick the path to offset, or inside a region');
    else if (s.tool === 'stretch') say.push(STRETCH[st.choice?.[0] ?? 0]);
    // Once it is being typed, what to do is known and the hint would lie on the words.
    else if (CRAFT[s.tool]) say.push(...st.editing ? [] : [CRAFT[s.tool]]);
    else if (s.tool === 'combine') say.push(st.selected ? 'Pick each other shape · Enter ends' : 'Pick the closed shape to keep · Tab for the way');
    // Two hints of about one length, so the button and the field stay where they are between the picks.
    else if (s.tool === 'move_edge') say.push(st.selected ? 'Pick where it goes to' : 'Pick the edge to move');
    else if (s.tool === 'place_view') say.push(figure
      ? 'Pick where the middle of the figure goes · the number is the N of 1:N · drag a box over a placed one to show only that part'
      : 'No figure to show yet: New figure, in the sheets, makes one');
    else if (s.tool === 'make_block') say.push('Pick the base: the point the block is placed by');
    else if (s.tool === 'place_block') say.push(block
      ? 'Pick where the base of the block goes · the number turns it, in degrees'
      : 'No block yet: select some lines, then Make block');
    else if (s.tool === 'named_value') say.push(st.selected
      ? 'Pick the edge that goes, parallel to it'
      : 'Pick the edge that stays, or an arc for its radius');
    else if (s.tool === 'take_apart') say.push('Pick a copy of a block: its lines become the sheet’s own');
    else if (s.tool === 'construction_line') say.push(st.choice?.[0] ? 'Pick where it starts, then its direction · Tab for both ways' : 'Pick a point, then the direction · Tab for one way');
    else if (s.tool === 'leader') say.push('Pick what it is about, then where the words stand');
    else if (s.tool === 'level_mark') say.push(st.choice?.[0] ? 'Pick what counts as zero, the point, then where the mark stands' : 'Pick the point, then where the mark stands');
    else if (s.tool === 'part_list') say.push('Pick where the list’s top left corner goes · Tab for one kind of part');
    else if (s.tool === 'section' || s.tool === 'elevation') say.push([
      s.tool === 'section' ? 'Pick where the section line starts' : 'Pick where the line starts that you look from',
      'Pick where it ends',
      'Pick the side to look at',
    ][st.choice?.[0] ?? 0]);
    else if (s.tool === 'extrude') say.push(s.sheets.some((sh) => sh.id === s.sheet && sh.figure)
      ? 'Type the depth, then pick the outline'
      : NO_FIGURE);
    else if (s.tool === 'revolve') say.push(!s.sheets.some((sh) => sh.id === s.sheet && sh.figure)
      ? NO_FIGURE
      : st.choice?.[0] ? 'Pick the straight line it turns about, or a side of it · Esc ends' : 'Pick the outline, then the line it turns about');
    else if (FINISH[s.tool]) say.push(`Type the ${s.tool === 'shell' ? 'wall' : 'size'}, then pick ${in3d ? 'the part' : 'the outline of the part'} · 0 takes it away`);
    else if (COMBINE[s.tool]) say.push(st.choice?.[0] ? COMBINE[s.tool] : in3d ? 'Pick the part to change' : 'Pick the outline of the part to change');
    else if (s.tool === 'array') say.push(ARRAYS[st.choice?.[0] ?? 0].hint);
    else if (s.tool === 'move' || s.tool === 'copy') say.push('Pick a base point, then a destination · Esc cancels');
    else if (st.selected) say.push(`${st.selected} selected · Delete removes · Alt drag copies`);
    const polylineMode = s.tool === 'polyline' && st.choice;
    if (s.tool === 'polyline' && !polylineMode) say.push('Pick the start, then the next vertex');
    if (polylineMode) say.push('Pick the next vertex · right click finishes · C closes · Tab changes segment type');
    const hasMode = ['mirror', 'circle', 'arc', 'ellipse', 'rectangle', 'polygon', 'offset', 'combine', 'align', 'move_edge', 'named_value', 'array', 'shell', 'rim'].includes(s.tool) || (s.tool === 'level_mark' && st.choice) || (CRAFT[s.tool] && st.choice) || polylineMode || figure || block;
    if (st.choice && !hasMode && !COMBINE[s.tool] && !['break', 'stretch', 'place_view', 'construction_line', 'part_list', 'place_block', 'section', 'elevation', 'revolve'].includes(s.tool)) say.push(`${st.choice[0] + 1} of ${st.choice[1]} · Tab for the next`);
    if (s.tool === 'edit_paper') say.push('Edit paper · drag a corner, an edge or the sheet · Esc ends');
    const box = this.el.hint;
    // Seen in 3D too, but only beside its key: Split is the drawing's and waits there.
    box.classList.toggle('solids', Boolean((COMBINE[s.tool] || FINISH[s.tool]) && this.tools.active()));
    const tangent = s.tool === 'circle' && st.choice?.[0] === 3;
    const polygon = s.tool === 'polygon';
    const corner = ['equal_parts', 'fillet', 'chamfer', 'offset', 'move_edge', 'place_view', 'place_block', 'extrude', 'revolve', 'shell', 'rim'].includes(s.tool);
    const array = s.tool === 'array';
    const copies = this.copyFields.render(s);
    box.classList.toggle('numeric-tool', tangent || polygon || corner || array || copies);
    this.arrayMode = st.choice?.[0] ?? 0;
    // The tool in hand keeps both ways' numbers; a new one starts from the usual ones, and so do the fields.
    if (!array) this.arrayNumbers = ARRAYS.map((a) => [...a.numbers]);
    this.arrayFields.forEach((field, i) => {
      field.hidden = !array;
      if (!array) return;
      const { labels, least } = ARRAYS[this.arrayMode];
      field.title = labels[i];
      field.setAttribute('aria-label', labels[i]);
      field.min = least[i];
      if (field !== document.activeElement) field.value = this.arrayNumbers[this.arrayMode][i] ?? '';
    });
    this.cornerLength.hidden = !corner;
    if (st.limited_length != null) say.push(`Radius limited to ${Number(st.limited_length.toPrecision(10))}`);
    if (corner) {
      const label = { equal_parts: 'Parts', fillet: 'Fillet radius', chamfer: 'Setback on each side', offset: 'Offset distance', move_edge: 'Distance', place_view: 'N of 1:N', place_block: 'Turned, degrees', extrude: 'Depth', revolve: 'Turned, degrees', shell: 'Wall', rim: 'Size' }[s.tool];
      this.cornerLength.title = ['place_view', 'place_block', 'equal_parts', 'revolve'].includes(s.tool) ? label : `${label} in sheet units`;
      this.cornerLength.setAttribute('aria-label', this.cornerLength.title);
      this.cornerLength.placeholder = label;
      this.cornerLength.min = { place_block: '', equal_parts: '2', revolve: '-360' }[s.tool] ?? '0';
      this.cornerLength.required = !['move_edge', 'place_block', 'revolve'].includes(s.tool);
    }
    // Move edge follows the pointer until a number is typed; the others start from their usual one.
    if (!corner || this.cornerTool !== s.tool) this.cornerLength.value = { equal_parts: '2', move_edge: '', place_view: '50', place_block: '', extrude: '', revolve: '360', shell: '20', rim: '5' }[s.tool] ?? this.cornerLength.defaultValue;
    this.cornerTool = s.tool;
    this.polygonSides.hidden = !polygon;
    if (!polygon) this.polygonSides.value = this.polygonSides.defaultValue;
    this.tangentRadius.hidden = !tangent;
    if (!tangent) this.tangentRadius.value = '';
    this.toolMode.hidden = !hasMode;
    if (s.tool === 'mirror') {
      this.toolMode.textContent = 'Keep originals';
      this.toolMode.setAttribute('aria-pressed', String(st.choice?.[0] === 1));
    } else if (s.tool === 'circle') {
      this.toolMode.textContent = ['Centre and radius', 'Diameter', 'Three points', 'Two tangents and radius', 'Three tangents'][st.choice?.[0] ?? 0];
      this.toolMode.removeAttribute('aria-pressed');
    } else if (s.tool === 'arc') {
      this.toolMode.textContent = ['Three points', 'Centre · CCW', 'Centre · CW', 'Chord and bow'][st.choice?.[0] ?? 0];
      this.toolMode.removeAttribute('aria-pressed');
    } else if (s.tool === 'rectangle' || s.tool === 'ellipse' || polygon) {
      const modes = polygon ? ['Vertex radius', 'Side radius'] : s.tool === 'ellipse' ? ['From its centre', 'From an axis'] : ['Opposite corners', 'Side and height'];
      this.toolMode.textContent = modes[st.choice?.[0] ?? 0];
      this.toolMode.removeAttribute('aria-pressed');
    } else if (s.tool === 'offset') {
      this.toolMode.textContent = ['Sharp corners', 'Round corners', 'Bevelled corners'][st.choice?.[0] ?? 0];
      this.toolMode.removeAttribute('aria-pressed');
    } else if (s.tool === 'align') {
      this.toolMode.textContent = 'To size';
      this.toolMode.setAttribute('aria-pressed', String(st.choice?.[0] === 1));
    } else if (FINISH[s.tool]) {
      this.toolMode.textContent = FINISH[s.tool][st.choice?.[0] ?? 0];
      this.toolMode.removeAttribute('aria-pressed');
    } else if (s.tool === 'laser') {
      this.toolMode.textContent = ['Cut', 'Score', 'Engrave'][st.choice?.[0] ?? 0];
      this.toolMode.removeAttribute('aria-pressed');
    } else if (CRAFT[s.tool]) {
      this.toolMode.textContent = { leds: 'Lamps apart', screen_print: 'In dots' }[s.tool] ?? 'Torn by hand';
      this.toolMode.setAttribute('aria-pressed', String(st.choice?.[0] === 1));
    } else if (s.tool === 'combine') {
      this.toolMode.textContent = SHAPES[st.choice?.[0] ?? 0];
      this.toolMode.removeAttribute('aria-pressed');
    } else if (figure || block) {
      this.toolMode.textContent = (figure || block).name;
      this.toolMode.removeAttribute('aria-pressed');
    } else if (s.tool === 'level_mark') {
      this.toolMode.textContent = 'From a zero I pick';
      this.toolMode.setAttribute('aria-pressed', String(st.choice?.[0] === 1));
    } else if (s.tool === 'move_edge') {
      this.toolMode.textContent = 'Opposite edge too';
      this.toolMode.setAttribute('aria-pressed', String(st.choice?.[0] === 1));
    } else if (s.tool === 'named_value') {
      this.toolMode.textContent = 'About the middle';
      this.toolMode.setAttribute('aria-pressed', String(st.choice?.[0] === 1));
    } else if (array) {
      this.toolMode.textContent = ARRAYS[this.arrayMode].name;
      this.toolMode.removeAttribute('aria-pressed');
    } else if (polylineMode) {
      this.toolMode.textContent = 'Tangent arc';
      this.toolMode.setAttribute('aria-pressed', String(st.choice[0] === 1));
    }
    const on = say.length > 0;
    box.classList.toggle('on', on);
    box.classList.toggle('latched', s.latched);
    if (!on) return;
    box.firstElementChild.textContent = say.join(' · ');
    const k = this.tools.active()?.getBoundingClientRect();
    if (!k) {
      box.style.left = `${railEdge() + 12}px`;
      box.style.top = '12px';
      return;
    }
    box.style.left = `${k.right + 12}px`;
    box.style.top = `${k.top + k.height / 2 - box.offsetHeight / 2}px`;
  }

  toast(text) {
    const t = this.el.toastBox;
    t.textContent = text;
    t.classList.add('on');
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => t.classList.remove('on'), 2400);
  }
}

function fmt(n) {
  return n >= 10 ? String(Math.round(n)) : n.toFixed(1);
}
