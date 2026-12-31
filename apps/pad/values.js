// The value keys under the tools: what the active tool draws with (the pad lists them in `chrome.controls`). Each
// key shows its current value; a tap or a hold opens the choices beside the rail, and a pick is a style command.
// A size opens a wheel instead (`wheel.js`), and the scroll wheel over its key turns it. While the pad sends
// `values_at` (a secondary click or a two-finger tap), the keys float beside that point instead of in the rail.
// A hatch has two colour keys, its fill and its outline, and a small key under them that trades the two (X).
// The section hatch's material key opens its materials one row a group, each row's name after it.

import { all, more, nameOf, step } from './colours.js';
import { h, esc } from './dom.js';
import { keyIcon } from './icons.js';
import { key, bind } from './keys.js';
import { BY_HAND, called, face, isMade, lineType, made } from './linetype.js';
import { Wheel, isWheel, mm } from './wheel.js';

export const CHOICES = {
  dash: [
    ['solid', 'Solid'],
    ['dashed', 'Dashed'],
    ['dotted', 'Dotted'],
    ['dash_dot', 'Dash dot'],
  ],
  pattern: [
    ['lines45', 'Diagonal lines'],
    ['cross', 'Crossed lines'],
    ['lines0', 'Level lines'],
    ['grid', 'Grid'],
    ['dash45', 'Diagonal dashes'],
    ['dots', 'Dots'],
    ['solid', 'Solid'],
  ],
  opacity: ['1', '0.8', '0.6', '0.4', '0.25', '0.1'].map((v) => [v, `${Math.round(v * 100)} %`]),
};
/** The section hatch's materials by their catalogue names (`material::catalogue`), in groups. */
const MATERIALS = [
  ['Walls', [['LW-MASONRY', 'Masonry'], ['LW-STONE', 'Natural stone']]],
  [
    'Concrete',
    [
      ['LW-CONCRETE', 'Concrete'],
      ['LW-RC', 'Reinforced concrete'],
      ['LW-PRECAST', 'Precast concrete'],
      ['LW-LWC', 'Lightweight concrete'],
    ],
  ],
  ['Joints and finishes', [['LW-PLASTER', 'Mortar and plaster'], ['LW-SEALANT', 'Sealant']]],
  [
    'Metal, wood, glass',
    [
      ['LW-METAL', 'Steel and metals'],
      ['LW-TIMBER', 'Timber'],
      ['LW-PANEL', 'Wood-based panel'],
      ['LW-GLASS', 'Glass'],
    ],
  ],
  ['Ground', [['LW-GROUND', 'Ground'], ['LW-MADEGROUND', 'Fill and made ground'], ['LW-SAND', 'Sand']]],
];
CHOICES.material = MATERIALS.flatMap(([, list]) => list);
const TITLE = {
  size: 'Size',
  radius: 'Circle',
  opacity: 'Opacity',
  dash: 'Line',
  pattern: 'Pattern',
  material: 'Material',
  colour: 'Colour',
  outline: 'Outline',
  paper: 'Note paper',
  craft: 'Paper',
  glow: 'Colour of the light',
};
/** The style command's field for each control. */
const FIELD = {
  size: 'size',
  radius: 'radius',
  opacity: 'opacity',
  dash: 'dash',
  pattern: 'pattern',
  material: 'material',
  colour: 'colour',
  outline: 'outline',
  paper: 'sticky',
  craft: 'craft',
  glow: 'glow',
};
const OWN = 'The instrument’s own colour';
const NONE = 'No outline';
const BARE = 'No colour: what lies under it shows';
const SWAP = 'Swap fill and outline (X)';

/** What an outline says before its colour where the hatch in it has none. */
const ALONE = 'alone ';
const alone = (s) => s.controls.includes('outline') && (s.style.pen.outline?.startsWith(ALONE) ?? false);

function current(c, s) {
  if (c === 'size') return s.style.pen.size;
  if (c === 'dash') return called(s.style.pen.dash, s.line_types);
  if (c === 'pattern' || c === 'material' || c === 'radius' || c === 'craft' || c === 'glow') return s.style[c];
  if (c === 'colour') return alone(s) ? 'none' : s.style.pen.colour || 'medium';
  if (c === 'opacity') return String(s.style.pen.opacity ?? 1);
  if (c === 'outline') return s.style.pen.outline?.replace(ALONE, '') ?? 'none';
  return s.style.sticky;
}

function named(c, v, s) {
  if (isWheel(c, s)) return `${mm(s)} mm`;
  if (c === 'dash' && isMade(v)) return s.line_types?.find((k) => k.dash === v)?.name ?? BY_HAND;
  if (CHOICES[c]) return CHOICES[c].find(([id]) => id === v)?.[1] ?? v;
  if (v === 'none') return c === 'colour' ? BARE : NONE;
  if (c === 'colour' || c === 'outline') return v === 'medium' ? OWN : nameOf(v, s.palette);
  return (v.charAt(0).toUpperCase() + v.slice(1)).replace('_', ' ');
}

const PAPERS = { paper: 'papers', craft: 'crafts', glow: 'glows' };

function iconOf(c, v) {
  if (c === 'opacity') return `<i class="dab" style="opacity:${v}"></i>`;
  if (c === 'dash' && isMade(v)) return face(v);
  if (c === 'material') return keyIcon(`m_${v.slice(3).toLowerCase()}`);
  return keyIcon(c === 'pattern' ? `p_${v}` : v);
}

export class Values {
  /** `tray` holds the value keys; `column` shows a key's choices; `send(cmd)` runs a pad command. */
  constructor(tray, column, send) {
    this.tray = tray;
    this.column = column;
    this.send = send;
    this.keys = new Map(); // control -> key
    this.state = null;
    this.wheel = new Wheel({
      turn: (to, fine) => this.send({ do: 'turn', to, fine }),
      set: (c, v) => this.send({ do: 'style', [FIELD[c]]: v }),
    });
  }

  render(s) {
    this.state = s;
    const list = s.controls.join();
    if (list !== this.list) this.build(s, list);
    this.float(s.values_at);
    const says = s.status.selected ? 'Match: what is selected takes the look of the next thing clicked' : 'Match: this tool takes the look of the next thing clicked';
    this.match.title = says;
    this.match.setAttribute('aria-label', says);
    this.match.setAttribute('aria-pressed', String(s.likes === 'tool' || Boolean(s.status.likens)));
    for (const [c, k] of this.keys) {
      this.face(c, k, s);
      if (!this.column.shows(k)) continue;
      if (isWheel(c, s)) this.wheel.update(s, TITLE[c]);
      else this.column.mark((b) => b.dataset.value === current(c, s));
    }
  }

  build(s, list) {
    this.list = list;
    this.column.close();
    this.keys.clear();
    this.match = key(false, { class: 'key s', 'data-match': 'tool' }, keyIcon('match'));
    this.match.addEventListener('click', () => this.like('tool'));
    this.tray.replaceChildren(
      ...s.controls.flatMap((c) => {
        const k = key(false, { class: c === 'colour' || PAPERS[c] ? 'key s swatch' : 'key s', 'aria-haspopup': 'true' });
        bind(k, this.column, {
          tap: (focus) => (this.column.shows(k) ? this.column.close() : this.open(c, focus)),
          open: (focus) => this.open(c, focus),
        });
        if (isWheel(c, s)) k.addEventListener('wheel', (e) => this.turn(c, e), { passive: false });
        this.keys.set(c, k);
        if (c !== 'outline') return [k];
        k.classList.add('outline');
        const swap = key(false, { class: 'key s swap', title: SWAP, 'aria-label': SWAP }, keyIcon('swap'));
        swap.addEventListener('click', () => this.send({ do: 'run', id: 'swap_colours' }));
        return [k, swap];
      }),
      ...(s.controls.length ? [this.match] : []),
    );
  }

  /** The next thing clicked gives its look (V188): to the tool in hand or what is selected, or only its colour. Once more lets that go. */
  like(of) {
    this.column.close();
    const s = this.state;
    this.send({ do: 'like', on: of === 'tool' && s.status.likens ? false : s.likes !== of, of });
  }

  /** The keys beside `at` (CSS px), kept in the window, or back in the rail. */
  float(at) {
    const where = at ? at.join() : '';
    if (where === this.where) return;
    this.where = where;
    this.column.close();
    this.tray.classList.toggle('near', !!at);
    if (!at) {
      this.tray.style.left = this.tray.style.top = '';
      return;
    }
    const [w, h] = [this.tray.offsetWidth, this.tray.offsetHeight];
    const right = at[0] + 24 + w <= innerWidth - 8;
    this.tray.style.left = `${right ? at[0] + 24 : Math.max(8, at[0] - 24 - w)}px`;
    this.tray.style.top = `${Math.min(Math.max(8, at[1] - h / 2), innerHeight - h - 8)}px`;
  }

  /** The key's face shows the value: an icon, or the colour itself. */
  face(c, k, s) {
    const v = current(c, s);
    const sig = `${v}|${s.ink}|${isWheel(c, s) ? mm(s) : ''}`;
    if (k.dataset.shows === sig) return;
    k.dataset.shows = sig;
    const title = `${TITLE[c]}: ${named(c, v, s)}`;
    k.setAttribute('aria-label', title);
    k.title = title;
    if (c === 'colour') {
      k.style.setProperty('--c', s.ink);
      k.classList.toggle('own', v === 'medium');
      k.classList.toggle('bare', v === 'none');
    } else if (c === 'outline') {
      k.style.setProperty('--c', v === 'medium' ? s.own : v);
      k.classList.toggle('none', v === 'none');
    } else if (PAPERS[c]) {
      k.style.setProperty('--c', s[PAPERS[c]].find((p) => p.id === v)?.colour ?? '#fff');
    } else if (isWheel(c, s)) {
      k.innerHTML = `<span class="read">${mm(s)}</span>`;
    } else if (c === 'opacity') {
      k.style.setProperty('--c', s.ink);
      k.innerHTML = `${iconOf(c, v)}<span class="read">${Math.round(v * 100)}</span>`;
    } else {
      k.innerHTML = iconOf(c, v);
    }
  }

  /** The scroll wheel over a size key turns its wheel, open or not. */
  turn(c, e) {
    this.wheel.update(this.state, TITLE[c]);
    this.wheel.scroll(e);
  }

  open(c, focus) {
    const s = this.state;
    if (isWheel(c, s)) {
      this.wheel.update(s, TITLE[c]);
      this.column.show(this.keys.get(c), [this.wheel.el, this.wheel.key], { focus, label: TITLE[c], wheel: this.wheel });
      return;
    }
    const v = current(c, s);
    const opt = (value, name, html, attrs = {}) =>
      key(
        false,
        {
          'data-value': value,
          'aria-label': name,
          title: name,
          'aria-pressed': String(value === v),
          onclick: () => this.set(c, value),
          ...attrs,
        },
        html,
      );
    const label = (name) => `<span class="name">${esc(name)}</span>`;
    let items;
    if (c === 'material') {
      items = MATERIALS.flatMap(([group, list]) => [
        ...list.map(([id, name], i) => opt(id, name, iconOf(c, id) + label(name), { style: `--col:${i}` })),
        h('span', { class: 'group' }, esc(group)),
      ]);
    } else if (CHOICES[c]) {
      const ink = c === 'opacity' ? { style: `--c:${s.ink}` } : {};
      const own = c === 'dash' ? made(s.line_types, v) : [];
      items = [...CHOICES[c], ...own].map(([id, name]) => opt(id, name, iconOf(c, id) + label(name), ink));
      if (c === 'dash') items.push(this.make(v, label));
    }
    else if (PAPERS[c]) {
      items = s[PAPERS[c]].map((p) =>
        opt(p.id, named(c, p.id, s), label(named(c, p.id, s)), { class: 'key s swatch', style: `--c:${p.colour}` }),
      );
    } else items = this.colours(c, s, opt);
    const grid = (c === 'colour' || c === 'outline') && Math.round(Math.sqrt(items.length));
    this.column.show(this.keys.get(c), items, { grid, rows: c === 'material', focus, label: TITLE[c] });
  }

  /** The key that opens the window where a line type is made, beside the rail's key. */
  make(v, label) {
    const says = 'Make a line type';
    return key(false, {
      class: 'key s any', title: says, 'aria-label': says, 'data-value': 'make',
      onclick: () => {
        this.column.close();
        lineType().open(this.keys.get('dash'), v, this, (dash) => this.send({ do: 'style', dash }));
      },
    }, `<b>+</b>${label(says)}`);
  }

  /** The pen's own colour, the palette, any colour from the system picker, and the key for more; for an outline, none first. */
  colours(c, s, opt) {
    const says = all() ? 'The first colours again' : 'More colours';
    const next = key(false, { class: 'key s any', title: says, 'aria-label': says, 'data-value': 'more' }, `<b>${all() ? '‹' : '›'}</b>`);
    next.addEventListener('click', () => {
      step();
      this.open(c);
      this.column.el.lastElementChild.focus({ focusVisible: false });
    });
    const swatch = (colour) => ({ class: 'key s swatch', style: `--c:${colour}` });
    const any = h('label', { class: 'key s any', title: 'Any colour', 'data-value': 'any' }, '<b>+</b>');
    any.append(
      h('input', {
        type: 'color',
        value: s.ink,
        'aria-label': 'Any colour',
        onchange: (e) => this.set(c, e.target.value),
      }),
    );
    return [
      // A hatch has a fill, an outline or both.
      ...(c === 'colour' && s.controls.includes('outline') ? [opt('none', BARE, '', { class: 'key s swatch bare' })] : []),
      ...(c === 'outline' && !alone(s) ? [opt('none', NONE, '', { class: 'key s outline none', style: `--c:${s.own}` })] : []),
      opt('medium', OWN, '', { class: 'key s swatch own', style: `--c:${s.own}` }),
      ...[...s.palette, ...more()].map((p) => opt(p.colour, p.name, '', swatch(p.colour))),
      any,
      key(false, { class: 'key s any', title: 'Take the colour of a thing you click', 'aria-label': 'Match the colour', 'data-match': c, onclick: () => this.like(c) }, keyIcon('match')),
      next,
    ];
  }

  set(c, value) {
    this.column.close();
    this.send({ do: 'style', [FIELD[c]]: c === 'opacity' ? Number(value) : value });
  }
}
