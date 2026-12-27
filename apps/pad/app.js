// Wires the pad module to the canvas, the input and the chrome. The pad says what changed; this file redraws it.

import { instantiate, Analysis, Files, Modules, Pad, FX } from './wasm.js';
import { attach } from './input.js';
import { Painter } from './paint.js';
import { Chrome } from './chrome.js';
import { BookAutosave, BookStore } from './autosave.js';
import { FileBook } from './filebook.js';
import { ScreenLayer, DISPLAY, view as shot } from './screen.js';
import { picture } from './picture3d.js';
import { Pictures } from './pictures.js';
import { front, behind, host } from './front.js';
import { Beside, token } from './beside.js';
import { Solids } from './solid.js';
import { Windows } from './windows.js';
import * as shown from './shown.js';
import { Player } from './play.js';
import { stopped } from './stopped.js';

// One page serves both programs (decision "Ludwig is one program"): Ludwig 2D, where the site's build sets it on the
// page (`data-program`) or on `?program=ludwig`, and the pad on `?program=pad` or by default. Ludwig's 2D drafting
// tools come in a second module: Ludwig 2D loads it from the start; the pad starts on its own module and loads that
// one on the first Design (or at once, when it was left in Design).
const PROGRAM = new URLSearchParams(location.search).get('program') ?? document.documentElement.dataset.program;
const LUDWIG = PROGRAM === 'ludwig';
const PAD_WASM = new URL('./pad.wasm', import.meta.url);
const DRAFTING_WASM = new URL('./drafting.wasm', import.meta.url);
const ANALYSIS_WASM = new URL('./analysis.wasm', import.meta.url);
const FILES_WASM = new URL('./files.wasm', import.meta.url);
/** The project that comes with the page, where the address names it: kept apart from the person's own drawing. */
const SHOWN = LUDWIG && !token() ? shown.named() : null;
const APART = SHOWN ? `:${SHOWN.id}` : '';
// Each program keeps its own book and settings, so the pad never opens on Ludwig's drawing or in its mode.
const STORE = (LUDWIG ? 'ludwig.sketch/1:drafting' : 'ludwig.sketch/1') + APART;
/** What was used last (mode, tool, pen, paper, scale, screen size), handed to the next visit. */
const PREFS = (LUDWIG ? 'ludwig.prefs/1:drafting' : 'ludwig.prefs/1') + APART;
const LETTERS = 'ludwig.letters/1';
const PLOT_INSTRUMENTS = 'ludwig.plot-instruments/1';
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

/** One value in the browser's settings, for the autosave. */
const slot = (name) => ({
  read: () => stored(name),
  write: (text) => localStorage.setItem(name, text),
  clear: () => stored(name) !== null && localStorage.removeItem(name),
});

/** Whether stored settings were left in one of our modes with the exact tools. */
function leftExact(prefs) {
  try {
    return ['design', 'art'].includes(JSON.parse(prefs).mode);
  } catch {
    return false;
  }
}

async function main() {
  if (LUDWIG) document.title = 'Ludwig 2D';
  // The pad says what to keep for next time; it is written when it changes.
  let kept = stored(PREFS) || '';
  let analysis = LUDWIG || leftExact(kept) ? new Analysis() : null;
  let solids = null;
  let windows = null; // the parts of Ludwig's window; the pad has one
  /** What the drafting module may ask: regions, and the sections of the book. */
  const modules = (regions) => new Modules(regions.serve, (book) => solids && solids.cut(book));
  const exports = await instantiate(analysis ? DRAFTING_WASM : PAD_WASM, analysis && modules(analysis));
  const seed = crypto.getRandomValues(new Uint32Array(1))[0];
  const pad = new Pad(exports, seed, Date.now());
  if (LUDWIG) pad.command({ do: 'program', program: 'ludwig' });
  const canvas = document.getElementById('pad');
  const painter = new Painter(canvas);
  const origin = document.getElementById('origin');
  const video = document.getElementById('screen-view');
  painter.pictures = new Pictures(() => {
    windows?.panes.forEach((p) => p.painter.again());
    fx(FX.VIEW);
  });
  // A share's last frame, kept on a sheet of its own where it showed (N6c): its bytes stored, then the pad told.
  const keepFrame = async ({ canvas: frame, at, across }, source) => {
    try {
      const blob = await new Promise((ok) => frame.toBlob(ok, 'image/png'));
      if (!blob) throw new Error('the frame could not be made');
      const { hash, w, h } = await painter.pictures.put(blob);
      const r = canvas.getBoundingClientRect();
      const n = (chrome.state?.sheets ?? []).filter((s) => s.name.startsWith(source)).length + 1;
      const name = `${source} ${n}`;
      send({ do: 'keep', hash, w, h, at: [at[0] - r.left, at[1] - r.top], across, name });
    } catch (e) {
      chrome.toast(`The last frame was not kept: ${e.message}`);
    }
  };
  const ludwig = host();
  const sources = ludwig ? [DISPLAY, shot(ludwig, 'Ludwig')] : [DISPLAY];
  const screen = new ScreenLayer(video, (live) => painter.screen(live), keepFrame, sources);
  const letters = {
    get on() {
      return !document.body.classList.contains('no-letters');
    },
    set(on) {
      document.body.classList.toggle('no-letters', !on);
      try {
        localStorage.setItem(LETTERS, on ? 'on' : 'off');
      } catch {
        // This session still uses the selected setting.
      }
    },
  };
  document.body.classList.toggle('no-letters', stored(LETTERS) === 'off');
  const plot = {
    letters,
    instruments: stored(PLOT_INSTRUMENTS) !== 'off',
    set(instruments) {
      this.instruments = instruments;
      try {
        localStorage.setItem(PLOT_INSTRUMENTS, instruments ? 'on' : 'off');
      } catch {
        // This session still uses the selected setting.
      }
    },
  };

  let pending = 0;
  let scheduled = false;
  let ticking = false;
  let saveTimer = 0;
  let flowTimer = 0; // the next frame of a liquid's moving light
  let asleep = false; // behind the other program: no frames, no timers, no resize work
  let missed = false; // a resize came while asleep
  let link = null; // to the program that opened the page, once it has the drawing
  const report = (message, recovery) => chrome.file.autosaveStatus(message, recovery);
  // The program on this computer that opened the page, if one did: it has the book's file, and asks the pad for an
  // agent. Only Ludwig's module can answer it.
  const program = LUDWIG ? token() : null;
  const page = program && crypto.randomUUID();
  const autosave = program
    ? new FileBook({
        call: (method, body) =>
          fetch(`/page/book?page=${page}`, { method, body, headers: { 'X-Ludwig-Session': program } }),
        pack: () => chrome.file.mies.pack(pad.book()),
        unpack: async (bytes) => {
          const { book, beside } = await chrome.file.mies.read(bytes);
          chrome.file.mies.keep(beside);
          return book;
        },
        report,
      })
    : new BookAutosave({
        store: new BookStore(STORE),
        former: slot(STORE),
        last: slot(`${STORE}:last`),
        snapshot: () => pad.book(),
        report,
      });
  const store = () => {
    clearTimeout(saveTimer);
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
    stopped({ name: LUDWIG ? 'Ludwig' : 'Ludwig Pad', kept, open, copy });
  };

  let keys = []; // the table's keys, as the pad last sent them
  /** The file is behind: the book changed, or what stands beside it. */
  const changed = () => {
    if (autosave.change()) {
      clearTimeout(saveTimer);
      saveTimer = setTimeout(store, 400);
    }
    chrome.file.changed();
  };
  const fx = (bits) => {
    if (pad.over) return;
    if (bits & FX.BOOK) changed();
    if (bits & FX.BOOK) solids.changed();
    if (bits & FX.WAKE) chrome.rest.woke();
    pending |= bits & ~FX.WAKE; // a change of the book may be in another part of the window alone
    if (!scheduled && pending && !asleep) {
      scheduled = true;
      requestAnimationFrame(flush);
    }
  };

  /** Runs a command; says whether the pad took it. */
  const send = (cmd) => {
    if (pad.over) return false;
    try {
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
    store();
    autosave.leave();
  });
  // A book is written in its own time: the browser asks before it drops what is kept nowhere yet.
  window.addEventListener('beforeunload', (e) => {
    store();
    if (!autosave.leave()) e.preventDefault();
  });
  document.addEventListener('visibilitychange', () => document.visibilityState === 'hidden' && store());

  // What the first paint does not need comes after it: the region tools' module (docs/PLANE.md 11.4a), and the one that
  // writes files, so that an export works where the network has gone since.
  const later = (load) => requestAnimationFrame(() => setTimeout(() => load().catch(console.error)));
  const regions = () => later(() => analysis.load(ANALYSIS_WASM));

  // The first Design: the drafting module takes over with the book and the settings. The undo history and the view
  // start afresh there.
  let loading = null;
  const design = async (mode) => {
    const link = new Analysis();
    const x = await instantiate(DRAFTING_WASM, modules(link));
    store();
    const book = pad.book();
    const prefs = { ...pad.chrome().prefs, mode };
    analysis = link;
    pad.swap(x, seed, Date.now());
    let bits = pad.fx | pad.command({ do: 'resize', ...painter.fit() });
    bits |= pad.command({ do: 'load', book }) | pad.command({ do: 'prefs', prefs });
    fx((bits & ~FX.BOOK) | FX.SCENE | FX.VIEW | FX.CHROME);
    regions();
  };
  // A mode, as the pad sent it: take it, or load its module first.
  const mode = (m) => {
    if (m.state === 'ready') send({ do: 'mode', mode: m.id });
    else if (m.state === 'load' && !loading) {
      loading = design(m.id)
        .catch((e) => chrome.toast(`${m.name} did not load: ${e.message}`))
        .finally(() => (loading = null));
    }
  };
  /** Brings the exact tools into the mode it is in, for a mode of one's own to choose from. */
  const exact = () => {
    if (!pad.x.pad_call && !loading) {
      loading = design(pad.chrome().prefs.mode)
        .catch((e) => chrome.toast(`The exact tools did not load: ${e.message}`))
        .finally(() => (loading = null));
    }
    return loading;
  };
  /** Loads the module that draws exactly, by going to Design; whether it is there. */
  const drafting = async () => {
    const m = !pad.x.pad_call && pad.chrome().modes.find((m) => m.id === 'design');
    if (m) mode(m);
    await loading;
    return Boolean(pad.x.pad_call);
  };
  // The one behind sleeps (decision "Ludwig is one program"); back in front, it takes the size it missed and draws.
  const sleep = (on) => {
    if (on === asleep) return;
    asleep = on;
    chrome.rest.sleep(on);
    if (on) {
      store();
      clearTimeout(flowTimer);
      flowTimer = 0;
      return;
    }
    if (missed) resize();
    missed = false;
    fx(FX.VIEW);
  };
  // Ludwig's launch key opens the pad in front of it; a pad in a frame sleeps and wakes as its host says.
  const launch = LUDWIG ? front(sleep) : null;
  behind(sleep);

  /** Runs a command of the table by its id: here where the page has the files or 3D's own view, else in the pad. */
  const local = { save: () => chrome.file.save(), open: () => chrome.file.pick() };
  const act = (id, key, numbers = []) => {
    const here = (solids.near && solids.keys[id]) || local[id];
    if (!here) return send({ do: 'run', id, key });
    here(...numbers);
    if (solids.waits) send({ do: 'cancel' }); // the letter that Zoom waited for in the session
  };
  /** Zooms and pans the view last touched by a drag. */
  const steer = (cmd) => (solids.near ? solids.steer(cmd) : send(cmd));

  const files = new Files(FILES_WASM);
  /** What is worked on, as it is seen, without the keys: the view of 3D last touched, `wide` px or as the screen has it, or the drawing. */
  const view = (wide) => {
    const box = solids?.near ? solids.eye.box : windows?.worked?.box ?? [0, 0, canvas.clientWidth, canvas.clientHeight];
    if (solids?.near && solids.x && solids.gl) {
      const width = wide ?? Math.round(box[2] * (solids.canvas.width / canvas.clientWidth));
      return picture(solids, { view: solids.eye }, width, Math.round((width * box[3]) / box[2]));
    }
    const seen = document.createElement('canvas');
    painter.plot(seen, false, video);
    const k = seen.width / canvas.clientWidth;
    const [x, y, w, tall] = box.map((n) => Math.round(n * k));
    const part = Object.assign(document.createElement('canvas'), { width: w, height: tall });
    const g = part.getContext('2d');
    g.fillStyle = '#FBFCFE';
    g.fillRect(0, 0, w, tall);
    g.drawImage(seen, x, y, w, tall, 0, 0, w, tall);
    return part;
  };
  const chrome = new Chrome(document, send, pad, canvas, screen, plot, {
    ludwig: LUDWIG, solids: () => Boolean(solids?.on), mode, exact, launch, act, steer, files, fx, drafting, beyond: () => changed(), step: LUDWIG && (() => solids.step()), pictures: painter.pictures, book: program ? null : STORE, shown: LUDWIG && (SHOWN && !SHOWN.given ? SHOWN : shown.show), beside: program && shown.beside, view, sized: () => Boolean(solids?.near), slot: STORE,
  });

  solids = new Solids(document, {
    send, space: () => pad.space(), parts: () => pad.parts(), figures: (all) => pad.figures(all), say: (text) => chrome.toast(text), came: () => fx(pad.follow()), named: () => windows.keep(),
    pick: (picked, by) => send({ do: 'part', part: picked?.part, place: picked?.place, ...by }), framed: () => send({ do: 'cancel' }),
  });
  if (LUDWIG) {
    const row = (args) => send({ do: 'row', id: 'view', sheet: pad.chrome().sheet, args });
    solids.sight.confirms = (place) => chrome.confirm.has({ place });
    windows = new Windows(document, { pad, painter, solids, send, fx, row, apart: APART, lines: (lines) => chrome.grid.lit(lines) });
    chrome.grid.points = (...at) => windows.litBy(...at);
  }

  /** The project's steps, played on an empty drawing: 3D above the figure drawn on, or 3D alone in a narrow window. */
  async function build(left) {
    let steps;
    try {
      [steps] = await Promise.all([shown.read(SHOWN), drafting()]);
    } catch (e) {
      return chrome.toast(e.message);
    }
    const whole = () => send({ do: 'run', id: 'zoom_selection' });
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
    const player = new Player(document, { next, again, end: whole, name: SHOWN.name });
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
    if (bits & FX.SCENE) {
      painter.apply(pad.scene());
      solids?.sight.show();
    }
    if (bits & FX.VIEW) {
      const m = pad.view();
      painter.setView(m);
      origin.style.transform = `translate(${m[4]}px,${m[5]}px) rotate(${Math.atan2(m[1], m[0])}rad)`;
      chrome.view(m);
    }
    if (bits & FX.CHROME) {
      const s = pad.chrome();
      keys = s.keys;
      solids.wait(Boolean(s.zooming));
      solids.aim(Boolean(s.aims), s.picks && s.current !== 'select');
      solids.lets(s.solids ?? [], Boolean(s.windows), s.looked);
      windows?.render(s); // before the keys are placed: 3D shows fewer
      chrome.render(s);
      origin.classList.toggle('on', s.sheets.some((sh) => sh.id === s.sheet && sh.figure));
      keep(s.prefs);
    }
    if (bits & FX.TICK && !ticking) {
      ticking = true;
      requestAnimationFrame(tick);
    }
    windows?.frame();
    painter.frame();
    if (!flowTimer && !asleep && painter.flowing()) flowTimer = setTimeout(flow, FLOW_MS);
  }

  // A liquid's light moves while it lies on the desk: the view is drawn again about 15 times a second.
  function flow() {
    flowTimer = 0;
    if (asleep || pad.over) return;
    painter.again();
    if (!scheduled) {
      scheduled = true;
      requestAnimationFrame(flush);
    }
  }

  window.addEventListener('beforeprint', () => {
    if (scheduled) flush();
    painter.plot(document.getElementById('plot'), plot.instruments, video);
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
    if (asleep || pad.over) missed = true;
    else if (windows) windows.layout(true);
    else send({ do: 'resize', ...painter.fit() });
  };
  new ResizeObserver(resize).observe(canvas);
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
      fx(pad.command({ do: 'prefs', prefs }) & ~FX.BOOK);
      // Left in a mode of one's own that has exact tools: it waits for their module.
      const own = pad.chrome().own_modes?.find((m) => m.id === prefs.mode && m.state === 'load');
      if (own) mode(own);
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
  attach(canvas, pad, fx, (e) => chrome.rest.place(e));
  // Keys come from the command table (`chrome.keys`); `act` says which the page runs. While the command line is open a
  // letter typed on the sheet, or on a key just pressed, goes to it.
  // A press on the sheet or a view ends the focus of a key pressed before, or Enter and Space would go to that key.
  window.addEventListener('pointerdown', (e) => {
    const on = document.activeElement;
    if (LUDWIG && e.target instanceof Element && e.target.closest('canvas, .eye') && on?.tagName === 'BUTTON') on.blur();
  }, true);
  window.addEventListener('keydown', (e) => {
    const at = e.target instanceof Element ? e.target : document.body; // a key sent to the window has no element
    const passed = chrome.line.passes(e);
    if (at.closest(TYPED) && !passed) return;
    const onSheet = passed || !at.closest('button, label, select, input');
    const k = chord(e);
    const way = { arrowright: [1, 0], arrowleft: [-1, 0], arrowup: [0, 1], arrowdown: [0, -1] }[k];
    if (LUDWIG && way && onSheet && !passed && !e.altKey && pad.chrome().status.grid_lines?.length) return e.preventDefault(), send({ do: 'arrow', way });
    if (!passed && !at.closest('select') && chrome.line.takes(e, onSheet)) return;
    const letter = /^(shift\+)?[a-z]$/.test(k);
    // A button just pressed keeps the focus, and needs only Enter and the space bar: a letter goes on to its command.
    const free = onSheet || (letter && !at.closest('select'));
    // What the table has no row for: the project under another name, and an empty one.
    const own = { 'primary+shift+s': 'saveAs', 'primary+n': 'fresh' }[k];
    if (own) return e.preventDefault(), chrome.file[own]();
    const bound = keys.find((b) => b.chord === k && (free || !b.canvas));
    // A letter held a little long starts its command once: C would close the line and then start a circle.
    if (bound) (e.repeat && letter) || act(bound.id, k);
    else if (e.key === 'Enter' && onSheet) send({ do: 'finish' });
    else if (LUDWIG && k === ' ' && onSheet) e.repeat || send({ do: 'again' });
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
  if (analysis) regions();
  later(() => files.load());
  const answer = (question) => {
    const asked = JSON.parse(question);
    // What lies where in the window is this page's to say.
    if (asked.ask === 'views') return JSON.stringify(windows?.asked(asked) ?? { refused: { code: 'no_view', message: 'the pad shows one sheet at a time' } });
    const { text, bits } = pad.answer(question);
    fx(bits);
    // What holds for the project stands beside its book, which the pad does not read.
    const { lines } = chrome.agent.rules;
    return asked.ask === 'read' && lines.length && !text.startsWith('{"refused"') ? `${text.slice(0, -1)},"rules":${JSON.stringify(lines)}}` : text;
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
      return said.refused ? text : JSON.stringify({ ...said, ...(await windows.picture(asked.picture, asked.size)) });
    };
    link = new Beside({ token: program, page, answer: tried, save: store, say });
    // The person ran the program that opened this page, so its tab is on until they choose another.
    if (!pad.chrome().ai.tab) send({ do: 'ai', tab: 'mcp' });
    const call = (path, body) => fetch(path, {
      method: body ? 'POST' : 'GET', headers: { 'X-Ludwig-Session': program }, body: body && JSON.stringify({ page, ...body }),
    });
    chrome.agent.follow((tab) => (tab === 'none' ? link.stop() : link.run(tab)), call);
  }
  if (LUDWIG && !program && !SHOWN && !chrome.file.drawn) chrome.file.toggle(); // nothing to look at yet but what there is to open
  window.pad = { pad, painter, chrome, send, solids, windows, answer }; // for the console and checks
}

/** A key press as the command table writes it: `primary+shift+z`. Shift counts only where it is not in the character. */
// The chord string the command table writes (ops `Key::chord`): Shift counts on named keys and letters only.
function chord(e) {
  const key = e.key.toLowerCase();
  const named = key.length > 1 || /^[a-z]$/.test(key);
  return [(e.ctrlKey || e.metaKey) && 'primary', e.shiftKey && named && 'shift', key].filter(Boolean).join('+');
}

main().catch((e) => {
  document.getElementById('toast').textContent = `Ludwig Pad did not start: ${e.message}`;
  document.getElementById('toast').classList.add('on');
});
