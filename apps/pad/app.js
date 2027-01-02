// Wires the pad module to the canvas, the input and the chrome. The pad says what changed; this file redraws it.

import { instantiate, Analysis, Files, Modules, Pad, FX } from './wasm.js';
import { attach } from './input.js';
import { Painter, cutOut } from './paint.js';
import { Palette } from './palette.js';
import { Chrome } from './chrome.js';
import { BookAutosave, BookStore, late, saveIn } from './autosave.js';
import { FileBook } from './filebook.js';
import { ScreenLayer, DISPLAY } from './screen.js';
import { full, picture } from './picture3d.js';
import { Pictures, png, small } from './pictures.js';
import { Beside, token } from './beside.js';
import { wheelClicks } from './fits.js';
import { Solids } from './solid.js';
import { flat } from './setup.js';
import { Windows } from './windows.js';
import * as shown from './shown.js';
import { Player } from './play.js';
import { stopped } from './stopped.js';
import { AtPointer } from './atpointer.js';
import { reliefFrom } from './ground.js';
import { turning } from './scroll.js';
import { clockFrom, loadPaint, paintWanted } from './dry.js';

const DRAFTING_WASM = new URL('./drafting.wasm', import.meta.url);
const ANALYSIS_WASM = new URL('./analysis.wasm', import.meta.url);
const PAINT_WASM = new URL('./paint.wasm', import.meta.url);
const FILES_WASM = new URL('./files.wasm', import.meta.url);
/** The project that comes with the page, where the address names it: kept apart from the person's own drawing. */
const SHOWN = token() ? null : shown.named();
const APART = SHOWN ? `:${SHOWN.id}` : '';
const STORE = `ludwig.sketch/1:drafting${APART}`;
/** What was used last (mode, tool, pen, paper, scale, screen size), handed to the next visit. */
const PREFS = `ludwig.prefs/1:drafting${APART}`;
/** What takes every key pressed in it: a field that is typed in. A slider, a tick box and a colour are pressed like a button. */
const TYPED = 'textarea, input:not([type="range"], [type="checkbox"], [type="radio"], [type="color"])';
/** Ms between frames of a liquid's moving light. */
const FLOW_MS = 66;

/** What the person is told when the link to the program that opened the page changes. */
const LINK = {
  lost: 'The program that opened this drawing does not answer. You can go on drawing.',
  taken: 'This drawing is now open in another window.',
  refused: 'The program that opened this drawing no longer knows this window.',
};

function stored(name) {
  try {
    return localStorage.getItem(name);
  } catch {
    return null; // storage blocked: start from the defaults
  }
}

/** What the browser kept apart until the settings had one record (2.9): it goes into that record once. */
function keptApart() {
  const { look = 'blocks', long } = JSON.parse(stored('ludwig.scalebar/1')) ?? {};
  return {
    letters: stored('ludwig.letters/1') !== 'off', plotted: stored('ludwig.plot-instruments/1') !== 'off',
    bar: look, bar_length: { 0.5: 'short', 2: 'long' }[long] ?? 'medium',
  };
}

/** One value in the browser's settings, for the autosave. */
const slot = (name) => ({
  read: () => stored(name),
  write: (text) => localStorage.setItem(name, text),
  clear: () => stored(name) !== null && localStorage.removeItem(name),
});

/** Whether the speed readings show, null until the page asks the first time: only then its opening can be timed. `away` takes them away. */
let shows = null, away = null;
/** By the setting, or by `numbers` in the address. Their part is loaded when they first show. */
function readings(set) {
  const on = Boolean(set) || new URLSearchParams(location.search).has('numbers');
  if (on === shows) return;
  const opening = shows === null;
  shows = on;
  if (on) import('./numbers.js').then(({ numbers }) => shows && (away ??= numbers(opening)));
  else away = void away?.();
}

async function main() {
  // The pad says what to keep for next time; it is written when it changes.
  let kept = stored(PREFS) || '';
  readings(kept.includes('"speed":true'));
  const analysis = new Analysis();
  let solids = null;
  let windows = null; // the parts of the window
  /** What the drafting module may ask: regions, and the sections of the book. */
  const exports = await instantiate(DRAFTING_WASM, new Modules(analysis.serve, (book) => solids && solids.cut(book)));
  performance.mark('program'); // these marks are the parts of the opening in the speed readings (numbers.js)
  const seed = crypto.getRandomValues(new Uint32Array(1))[0];
  const epoch = Date.now();
  clockFrom(epoch);
  const pad = new Pad(exports, seed, epoch);
  pad.clock = () => performance.now();
  pad.command({ do: 'program', program: 'ludwig' });
  const canvas = document.getElementById('pad');
  reliefFrom((code) => pad.relief(code));
  const painter = new Painter(canvas);
  const atPointer = new AtPointer(pad);
  const palette = new Palette((cmd) => send(cmd));
  const video = document.getElementById('screen-view');
  const repaint = () => {
    windows?.panes.forEach((p) => p.painter.again());
    painter.again();
    fx(FX.VIEW);
  };
  painter.pictures = new Pictures(repaint);
  painter.runs.more = () => queueMicrotask(repaint);
  /** Stores a picture's bytes, then has the pad keep it where it showed, if `cmd` still has a place for it. */
  const keepPicture = async (what, frame, cmd, packed = png) => {
    try {
      const blob = await packed(frame);
      if (!blob) throw new Error('the picture could not be made');
      const { hash, w, h } = await painter.pictures.put(blob);
      const to = cmd(w);
      return Boolean(to) && send({ ...to, hash, w, h });
    } catch (e) {
      chrome.toast(`${what} was not kept: ${e.message}`);
      return false;
    }
  };
  /** What one saw behind the sketch in hand, as the window shows it still, stays with it as its background (V274, V284). */
  const keepBehind = async (told) => {
    const { sheet } = chrome.state;
    const seen = painter.behind(windows?.worked?.box ?? [0, 0, canvas.clientWidth, canvas.clientHeight], video);
    if (!seen) return told && chrome.toast('Nothing of the sketch is in sight');
    const there = () => pad.chrome().sheets.some((s) => s.id === sheet);
    const kept = await keepPicture('What is behind', seen.canvas, (w) => there() && { do: 'keep_behind', sheet, place: seen.place(w) }, small);
    if (kept && told) chrome.toast('Kept with the sketch: it stays as it is now');
  };
  // A share's last frame is the background of the sketch in hand, if it has none, or of a sketch of its own where it showed (N6c).
  const keepFrame = ({ canvas: frame, at, across }, source) => {
    const { sheet, sheets } = chrome.state;
    const on = sheets.find((s) => s.id === sheet);
    if (on?.kind === 'trace') return on.behind || keepBehind();
    return keepPicture('The last frame', frame, () => {
      const r = canvas.getBoundingClientRect();
      const n = sheets.filter((s) => s.name.startsWith(source)).length + 1;
      return { do: 'keep', at: [at[0] - r.left, at[1] - r.top], across, name: `${source} ${n}` };
    });
  };
  /** A sketch over the model, or over another window, keeps what it was drawn over as one turns from it (V284, V402). */
  const parting = () => {
    const was = chrome.state?.sheet;
    const { sheet, sheets } = pad.chrome();
    const on = sheets.find((s) => s.id === was);
    if (on?.kind === 'trace' && !on.behind && (on.hidden || sheet !== was)) keepBehind();
  };
  const screen = new ScreenLayer(video, (live) => painter.screen(live), keepFrame, [DISPLAY]);

  let pending = 0;
  let scheduled = false;
  let ticking = false;
  let saveTimer = 0;
  let behind = null; // when the first change came that is not saved
  let flowTimer = 0; // the next frame of a liquid's moving light
  let link = null; // to the program that opened the page, once it has the drawing
  const report = (message, recovery) => chrome.file.autosaveStatus(message, recovery);
  // The program on this computer that opened the page, if one did: it has the book's file, and asks the pad for an
  // agent.
  const program = token();
  const page = program && crypto.randomUUID();
  const autosave = program
    ? new FileBook({
        call: (method, body) =>
          fetch(`/page/book?page=${page}`, { method, body, headers: { 'X-Ludwig-Session': program } }).then((reply) => {
            const name = decodeURIComponent(reply.headers.get('X-Ludwig-Name') ?? '');
            if (name) (chrome.file.named = name), (document.title = `${name} · Ludwig`);
            return reply;
          }),
        pack: () => chrome.file.mies.pack(pad.saved()),
        unpack: async (bytes) => {
          const { book, beside, packed } = await chrome.file.mies.read(bytes);
          chrome.file.mies.keep(beside, packed);
          return book;
        },
        report,
      })
    : new BookAutosave({
        store: new BookStore(STORE),
        former: slot(STORE),
        last: slot(`${STORE}:last`),
        snapshot: () => pad.saved(),
        report,
      });
  const store = () => {
    clearTimeout(saveTimer);
    behind = null;
    return autosave.flush();
  };

  // The module stopped: the page draws and saves no more, and offers to open what is saved.
  pad.stopped = (e) => {
    console.error(e.cause);
    clearTimeout(saveTimer);
    const kept = autosave.halt();
    link?.stop();
    const open = () => store().finally(() => location.reload());
    const copy = !program && (() => chrome.file.download(autosave.copy()));
    stopped({ name: 'Ludwig', kept, open, copy });
  };

  let keys = []; // the table's keys, as the pad last sent them
  /** The file is behind: the book changed, or what stands beside it. */
  const changed = () => {
    if (autosave.change()) {
      behind ??= performance.now();
      const wait = saveIn(performance.now() - behind, document.hidden);
      clearTimeout(saveTimer);
      if (wait) saveTimer = setTimeout(store, wait);
      else store();
    }
    chrome.file.changed();
  };
  /** What a call says it did. `drawn` is false for what the page works out by itself, as the lines of a project that was only
   *  opened: nobody changed it, so nothing is saved, and the next look is at the newest file. */
  const fx = (bits, drawn = true) => {
    if (pad.over) return;
    if (bits & FX.BOOK && drawn) changed();
    if (bits & FX.BOOK) solids.changed();
    if (bits & FX.BOOK) windows?.beneath.changed();
    if (bits & FX.WAKE) chrome.rest.woke();
    if (bits & FX.MORE) pad.more();
    pending |= bits & ~(FX.WAKE | FX.MORE); // a change of the book may be in another part of the window alone
    if (!scheduled && pending) {
      scheduled = true;
      requestAnimationFrame(flush);
    }
  };

  /** Runs a command; says whether the pad took it. */
  const send = (cmd) => {
    if (pad.over) return false;
    try {
      if (cmd.do === 'answer') tick();
      fx(pad.command(cmd));
      if (cmd.do === 'open') solids.opened();
      if (cmd.do === 'cancel') solids?.drop();
      return true;
    } catch (e) {
      chrome.toast(e.message);
      return false;
    }
  };

  window.addEventListener('pagehide', () => {
    if (pending & FX.CHROME && !pad.over) keep(pad.chrome().prefs); // a choice of this moment: its frame no longer comes
    store();
    autosave.leave();
  });
  // A book is written in its own time: the browser asks before it drops what is kept nowhere yet.
  window.addEventListener('beforeunload', (e) => {
    store();
    if (!autosave.leave()) e.preventDefault();
  });
  document.addEventListener('visibilitychange', () => document.visibilityState === 'hidden' && store());

  // What the first look does not need comes when something uses it, or else once all in sight stands, so that it works where the network has gone since (10.9).
  const once = (load) => {
    let coming = null;
    return () => (coming ??= load().catch(console.error));
  };
  const mixes = once(() => loadPaint(PAINT_WASM).then(() => (palette.render(chrome.state), repaint())));
  const regions = once(() => analysis.load(ANALYSIS_WASM));
  paintWanted(mixes);
  analysis.wanted = regions;
  const keeps = async () => {
    const before = navigator.serviceWorker?.controller;
    await navigator.serviceWorker?.register('keep.js', { updateViaCache: 'none' });
    const had = performance.getEntriesByType('resource').map((e) => e.name).filter((url) => url.includes('?v='));
    if (!before) (await navigator.serviceWorker?.ready)?.active.postMessage({ had });
  };
  const rest = async () => {
    await new Promise((painted) => requestAnimationFrame(() => setTimeout(painted)));
    performance.mark('painted');
    await solids.inSight();
    for (const load of [mixes, regions, () => files.load()]) await load()?.catch(console.error);
    // The public page then keeps itself in the browser's store (tools/keep.js); one that a program opened has that program.
    if (document.documentElement.dataset.build) await keeps().catch(console.error);
  };

  /** Runs a command of the table by its id: here where the page has the files or 3D's own view, else in the pad. */
  const local = { save: () => chrome.file.save(), open: () => chrome.file.pick(), export: () => chrome.file.shows(), layers: () => chrome.lists.toggle() };
  const act = (id, key, numbers = []) => {
    if (id.startsWith('look_')) return windows.keys.typed(id) || chrome.toast('No solid is seen here: a look is for 3D and the drawings of it');
    const here = (solids.near && solids.keys[id]) || local[id];
    if (!here) return send({ do: 'run', id, key });
    here(...numbers);
    if (solids.waits) send({ do: 'cancel' }); // the letter that Zoom waited for in the session
  };
  /** A way of Zoom in every view in sight (V437). */
  const zoomEach = (id) => fx(windows.zoomEach(id));
  /** Zooms and pans the view last touched by a drag. */
  const steer = (cmd) => (solids.near ? solids.steer(cmd) : send(cmd));

  const files = new Files(FILES_WASM);
  /** What is worked on, as it is seen, without the keys: the view of 3D last touched, `wide` px or as the screen has it, or the drawing. */
  const view = (wide, how) => {
    const box = solids?.near ? solids.eye.box : windows?.worked?.box ?? [0, 0, canvas.clientWidth, canvas.clientHeight];
    const across = how?.long ? Math.round(how.long * Math.min(1, box[2] / box[3])) : wide;
    if (solids?.near && solids.x && solids.gl) {
      const width = across ?? Math.round(box[2] * (solids.canvas.width / canvas.clientWidth));
      return (how ? full : picture)(solids, { view: solids.eye }, width, Math.round((width * box[3]) / box[2]), how);
    }
    if (how) return painter.full(box, across, video, how);
    const seen = document.createElement('canvas');
    painter.plot(seen, false, video);
    return cutOut(seen, box, seen.width / canvas.clientWidth);
  };
  /** The view of 3D last touched, its scene if it stands in one, and the layers it is without, which `change` sets; null while a drawing was touched last. */
  const space = (change) => {
    const has = solids?.near && solids.eye && solids.camera(solids.eye, change);
    if (!has) return null;
    const scene = (solids.eye.kept ?? solids.eye.scene) !== undefined || has.without.length > 0;
    return { name: windows.name(solids.eye), scene, without: has.without };
  };
  /** Has the next drawing behind the solids cut, of those in sight or of `all`; whether more are left. */
  const follow = (all) => {
    const bits = pad.follow(all);
    fx(bits & ~FX.MORE, false); // who asked goes on by itself
    return Boolean(bits & FX.MORE);
  };
  /** The book with every drawing of the solids cut, also what nobody has opened: for who reads it elsewhere. */
  const whole = async () => {
    follow(true); // it sends for the module of 3D where one is to be cut
    await solids.loading?.catch(() => null);
    while (follow(true)) if (!document.hidden) await new Promise((done) => setTimeout(done));
    return pad.book();
  };
  const chrome = new Chrome(document, send, pad, canvas, screen, {
    solids: () => Boolean(solids?.on), views: () => windows, act, zoomEach, steer, files, fx, beyond: () => changed(), step: () => solids.step(), whole, built: () => solids.built(), pictures: painter.pictures, book: program ? null : STORE, shown: SHOWN && !SHOWN.given ? SHOWN : shown.show, beside: program && shown.beside, view, draw: (sheet) => windows.draw(sheet), over: () => windows.solid && windows.sketch(true), behind: keepBehind, space, sized: () => Boolean(solids?.near), slot: STORE,
  });

  solids = new Solids(document, {
    send, space: () => pad.space(), partsSince: (had) => pad.partsSince(had), madeFrom: () => pad.madeFrom(), figures: (all) => pad.figures(all), reach: (all) => pad.reach(all), section: (id) => pad.section(id), meets: (seen) => pad.meets(seen), say: (text) => chrome.toast(text), wakes: (e) => chrome.rest.wakes(e), came: follow, named: () => windows.keep(),
    pick: (picked, by) => send({ do: 'part', part: picked?.part, place: picked?.place, ...by }), open: (part) => windows.open(part), framed: () => send({ do: 'cancel' }),
  });
  const row = (args) => send({ do: 'row', id: 'view', sheet: pad.chrome().sheet, args });
  solids.sight.confirms = (place) => chrome.confirm.has({ place });
  windows = new Windows(document, { pad, painter, solids, send, fx, row, apart: APART, lines: (lines) => chrome.grid.lit(lines) });
  chrome.grid.points = (...at) => windows.litBy(...at);
  windows.told = () => (chrome.scenes.fill(), chrome.lists.again());
  solids.followed = () => chrome.scenes.came();
  pad.more = () => solids.behind.come();

  /** The project's steps, played on an empty drawing: 3D above the figure drawn on, or 3D alone in a narrow window. */
  async function build(left) {
    let steps;
    try {
      steps = await shown.read(SHOWN);
    } catch (e) {
      return chrome.toast(e.message);
    }
    const whole = () => send({ do: 'run', id: 'zoom_all' });
    const next = () => {
      const played = pad.play();
      if (played) fx(played.bits);
      if (played && !played.quiet) whole();
      return played;
    };
    const again = () => {
      fx(pad.script(steps));
      solids.opened();
      next(); // where it is looked at from
      windows.stage();
    };
    const page = () => (whole(), flat(windows.worked) && ['z', 'page'].forEach((text) => send({ do: 'typed', text }))); // a sheet with its paper
    const player = new Player(document, { next, again, end: page, name: SHOWN.name });
    canvas.addEventListener('pointerdown', () => player.pause());
    if (left) return player.rest();
    again();
    player.play();
  }

  const keep = (prefs) => {
    const text = JSON.stringify(prefs);
    if (text === kept) return;
    kept = text;
    try {
      localStorage.setItem(PREFS, text);
    } catch {
      // Storage full or blocked: the next visit starts from the defaults.
    }
  };

  // One flush per animation frame: read only what changed.
  function flush() {
    const bits = pending;
    pending = 0;
    scheduled = false;
    if (pad.over) return;
    if (bits & (FX.SCENE | FX.VIEW | FX.CHROME)) atPointer.show();
    if (bits & FX.SCENE) {
      const hand = bits & FX.CHROME ? chrome.state?.sheets.find((s) => s.id === chrome.state.sheet) : null;
      const over = hand?.under && !hand.behind && windows.beneath.sees(hand.under);
      if (over || (screen.live && screen.visible)) parting(); // while the painter has it as it was
      painter.apply(pad.scene());
      solids?.sight.show();
    }
    if (bits & FX.VIEW) {
      const m = pad.view();
      painter.setView(m);
      chrome.view(m);
    }
    if (bits & FX.CHROME) {
      const s = pad.chrome();
      keys = s.keys;
      solids.wait(Boolean(s.zooming));
      solids.aim(Boolean(s.aims), s.picks && s.current !== 'select');
      solids.sight.reference = s.reference;
      solids.sight.seeks = s.seeks;
      solids.pans = s.current === 'pan';
      solids.sight.turns = s.line.turns;
      solids.sight.out = s.assist.out ?? 0;
      solids.lets(s.solids ?? [], Boolean(s.windows), s.looked, s.covered);
      const { picked, space } = s.points;
      solids.sight.pointed(picked === 'always' || (picked === 'view' && space));
      windows?.render(s); // before the keys are placed: 3D shows fewer
      if (windows?.turned) {
        // A sketch lies over the model now: it is painted in this frame, and not the drawing from before.
        windows.turned = false;
        pending |= bits & FX.TICK;
        return flush();
      }
      chrome.render(s);
      palette.render(s);
      readings(s.display.shown.speed);
      turning.by = s.display.hand.turn;
      const zero = s.sheets.find((sh) => sh.id === s.sheet)?.zero;
      if (JSON.stringify(zero) !== JSON.stringify(painter.zero)) (painter.zero = zero), painter.again();
      keep(s.prefs);
    }
    if (bits & FX.TICK && !ticking) {
      ticking = true;
      requestAnimationFrame(tick);
    }
    windows?.frame();
    painter.frame();
    if (!flowTimer && painter.flowing()) flowTimer = setTimeout(flow, FLOW_MS);
  }

  // A liquid's light moves while it lies on the desk: the view is drawn again about 15 times a second.
  function flow() {
    flowTimer = 0;
    if (pad.over) return;
    painter.again();
    if (!scheduled) {
      scheduled = true;
      requestAnimationFrame(flush);
    }
  }

  window.addEventListener('beforeprint', () => {
    if (chrome.file.plotted) return;
    if (scheduled) flush();
    painter.plot(document.getElementById('plot'), chrome.state.display.shown.plotted, video);
  });
  window.addEventListener('afterprint', () => {
    const snapshot = document.getElementById('plot');
    snapshot.width = snapshot.height = 0;
  });

  // While a tap series is open, the pad needs the time to settle it.
  function tick() {
    if (pad.over) return;
    const bits = pad.tick(performance.now());
    ticking = false;
    fx(bits);
  }

  const resize = () => {
    if (pad.over) return;
    if (windows) windows.layout(true);
    else send({ do: 'resize', ...painter.fit() });
  };
  new ResizeObserver(resize).observe(canvas);
  const enlarged = () => document.documentElement.classList.toggle('enlarged', visualViewport.scale > 1.01);
  visualViewport?.addEventListener('resize', enlarged);
  if (window.visualViewport) enlarged(); // a phone keeps it over a reload
  resize();

  // Loading the browser copy or the file and applying startup preferences do not schedule a write back.
  let left = false; // whether there was a copy
  const restored = await autosave.restore((book) => {
    left = true;
    try {
      fx(pad.command({ do: program ? 'open' : 'load', book }) & ~FX.BOOK); // a drawing's file is looked at: all of it is in sight
      return true;
    } catch {
      return false;
    }
  });
  if (kept) {
    try {
      const prefs = JSON.parse(kept);
      if (prefs.display && !prefs.display.shown) prefs.display.shown = keptApart();
      fx(pad.command({ do: 'prefs', prefs }) & ~FX.BOOK);
    } catch {
      kept = ''; // from an older pad: the defaults stand, and the next change writes them anew
    }
  }

  windows?.start();
  if (SHOWN) document.title = `${SHOWN.name} · ${document.title}`;
  if (SHOWN?.built) await build(left);
  else if (SHOWN?.given) {
    if (!left) await shown.read(SHOWN).then((bytes) => chrome.file.load(bytes), (e) => chrome.toast(e.message));
  } else if (SHOWN && !left) {
    try {
      const { book } = await chrome.file.mies.read(await shown.read(SHOWN));
      fx(pad.command({ do: 'open', book }) & ~FX.BOOK); // kept once it is drawn on
      solids.opened();
    } catch (e) {
      chrome.toast(e.message);
    }
  }
  performance.mark('project');
  attach(canvas, pad, fx, (e) => chrome.rest.place(e));
  // A phone is in a hand before its first touch: its hints name keys to tap from the start, and no mouse.
  if (matchMedia('(pointer: coarse)').matches) fx(pad.input(1, 2, 0, 0, 0, 0, 0, 0, performance.now(), 0, 0, 0) & ~FX.BOOK);
  wheelClicks(document.body, (e) => {
    if (!e.target.closest('canvas, .eye')) return;
    const zero = canvas.getBoundingClientRect();
    send({ do: 'aside', at: [e.clientX - zero.left, e.clientY - zero.top], wheel: true });
  }, () => send({ do: 'aside' }));
  canvas.addEventListener('auxclick', (e) => e.button === 1 && e.detail === 2 && send({ do: 'run', id: 'zoom_all' })); // the wheel pressed twice
  // Keys come from the command table (`chrome.keys`); `act` says which the page runs. While the command line is open a
  // letter typed on the sheet, or on a key just pressed, goes to it.
  // A press on the sheet or a view ends the focus of a key pressed before, or Enter and Space would go to that key.
  window.addEventListener('pointerdown', (e) => {
    const on = document.activeElement;
    if (e.target instanceof Element && e.target.closest('canvas, .eye') && on?.tagName === 'BUTTON') on.blur();
  }, true);
  window.addEventListener('keydown', (e) => {
    const at = e.target instanceof Element ? e.target : document.body; // a key sent to the window has no element
    const passed = chrome.line.passes(e);
    if (at.closest(TYPED) && !passed) return;
    if (pending & FX.CHROME) keys = pad.chrome().keys; // a key right after a click comes before the frame that brings its commands
    const onSheet = passed || !at.closest('button, label, select, input');
    const k = chord(e);
    if (chrome.scenes.steps(k)) return e.preventDefault();
    const way = { arrowright: [1, 0], arrowleft: [-1, 0], arrowup: [0, 1], arrowdown: [0, -1] }[k];
    if (way && onSheet && !passed && !e.altKey && pad.chrome().status.grid_lines?.length) return e.preventDefault(), send({ do: 'arrow', way });
    if (!passed && !at.closest('select') && chrome.line.takes(e, onSheet)) return;
    const letter = /^(shift\+)?[a-z]$/.test(k);
    // A button just pressed keeps the focus, and needs only Enter and the space bar: a letter or a sign, as `=`, goes on to its command.
    const free = onSheet || ((letter || /^\S$/.test(k)) && !at.closest('select'));
    // What the table has no row for: the project under another name, and an empty one.
    const own = { 'primary+shift+s': 'saveAs', 'primary+n': 'fresh' }[k];
    if (own) return e.preventDefault(), chrome.file[own]();
    // The windows that are no command: Properties and Choose by are, with 1 and 2 (V289).
    const beside = { 'primary+3': chrome.lists, 'primary+8': chrome.agent, 'primary+9': chrome.line }[k];
    if (beside) return e.preventDefault(), beside.toggle();
    const bound = keys.find((b) => b.chord === k && (free || !b.canvas));
    if (/\d$/.test(k)) tick(); // the pad tells by its clock whether two digits are one number
    // A letter held a little long starts its command once: C would close the line and then start a circle.
    if (bound) (e.repeat && letter) || act(bound.id, k);
    else if (e.key === 'Enter' && onSheet) send({ do: 'finish' });
    else if (k === ' ' && onSheet) e.repeat || send({ do: 'again' });
    else if (e.key === 'Escape') solids?.trips.stop() || windows?.keys.close() || chrome.dismiss() || send({ do: 'cancel' });
    else return;
    e.preventDefault();
  });
  // A file dropped anywhere on the page: without this the browser would leave the drawing for it.
  window.addEventListener('dragover', (e) => e.dataTransfer.types.includes('Files') && e.preventDefault());
  window.addEventListener('drop', (e) => {
    const [file] = e.dataTransfer.files;
    if (!file) return;
    e.preventDefault();
    chrome.file.given(file);
  });
  // One opened from the desktop, where the page is installed as a program (tools/site.mjs).
  window.launchQueue?.setConsumer(({ files: [one] }) => one?.getFile().then((file) => chrome.file.given(file)));
  fx(pad.fx | FX.SCENE | FX.VIEW | FX.CHROME);
  rest();
  const answer = (question) => {
    const asked = JSON.parse(question);
    // What lies where in the window is this page's to say.
    if (asked.ask === 'views') return JSON.stringify(windows?.asked(asked) ?? { refused: { code: 'no_view', message: 'one drawing shows at a time' } });
    // No hand may have moved for long: what a program draws has the time of now.
    if (asked.ask !== 'read') tick();
    const { text, bits } = pad.answer(asked.ask === 'propose' ? JSON.stringify({ ...asked, in_sight: windows?.worn() }) : question);
    fx(bits);
    // What holds for the project stands beside its book, which the pad does not read; which solids did not pass only the kernel knows.
    const { lines } = chrome.agent.rules;
    if (asked.ask !== 'read' || text.startsWith('{"refused"')) return text;
    const beside = { ...(lines.length && { rules: lines }), ...(solids?.failed.length && { faults: solids.failed }) };
    return Object.keys(beside).length ? `${text.slice(0, -1)},${JSON.stringify(beside).slice(1)}` : text;
  };
  if (program && restored) {
    const say = (state) => (chrome.agent.stands(state), LINK[state] && chrome.toast(LINK[state]));
    // Each step of a program is tried as solids before it is kept, from the first one on.
    const tried = async (question) => {
      const asked = JSON.parse(question);
      if (asked.ask === 'propose') await solids?.load().catch(() => {});
      const text = answer(question);
      if (asked.ask !== 'views' || !asked.picture || !windows) return text;
      const said = JSON.parse(text);
      return said.refused ? text : JSON.stringify({ ...said, ...(await windows.picture(asked.picture, asked.size, asked.within, asked.about)) });
    };
    const beat = () => behind !== null && late(performance.now() - behind) && store();
    link = new Beside({ token: program, page, answer: tried, save: store, say, beat });
    // The person ran the program that opened this page, so its tab is on until they choose another.
    if (!pad.chrome().ai.tab) send({ do: 'ai', tab: 'mcp' });
    const call = (path, body) => fetch(path, {
      method: body ? 'POST' : 'GET', headers: { 'X-Ludwig-Session': program }, body: body && JSON.stringify({ page, ...body }),
    });
    chrome.agent.follow((tab) => (tab === 'none' ? link.stop() : link.run(tab)), call);
  }
  if (!program && !SHOWN && !chrome.file.drawn) chrome.file.toggle(); // nothing to look at yet but what there is to open
  window.pad = { pad, painter, chrome, send, solids, windows, answer }; // for the console and checks
}

/** A key press as the command table writes it: `primary+shift+z`. Shift counts only where it is not in the character. */
// The chord string the command table writes (ops `Key::chord`): Shift counts on named keys and letters only.
function chord(e) {
  // With Alt a digit types another character on a Mac, so the key itself is asked (V624).
  const digit = e.altKey && !e.ctrlKey && !e.metaKey && /^(?:Digit|Numpad)(\d)$/.exec(e.code)?.[1];
  if (digit) return `alt+${digit}`;
  const key = e.key.toLowerCase();
  const named = key.length > 1 || /^[a-z]$/.test(key);
  return [(e.ctrlKey || e.metaKey) && 'primary', e.shiftKey && named && 'shift', key].filter(Boolean).join('+');
}

main().catch((e) => {
  document.getElementById('toast').textContent = `Ludwig did not start: ${e.message}`;
  document.getElementById('toast').classList.add('on');
});
