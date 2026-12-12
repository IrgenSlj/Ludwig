// Wires the pad module to the canvas, the input and the chrome. The pad says what changed; this file redraws it.

import { instantiate, Pad, FX } from './wasm.js';
import { attach } from './input.js';
import { Painter } from './paint.js';
import { Chrome } from './chrome.js';

const STORE = 'ludwig.sketch/1';
/** What was used last (tool, pen, paper, scale, screen size), handed to the next visit. */
const PREFS = 'ludwig.prefs/1';

function stored(name) {
  try {
    return localStorage.getItem(name);
  } catch {
    return null; // storage blocked: start from the defaults
  }
}

async function main() {
  const exports = await instantiate(new URL('./pad.wasm', import.meta.url));
  const seed = crypto.getRandomValues(new Uint32Array(1))[0];
  const pad = new Pad(exports, seed, Date.now());
  const canvas = document.getElementById('pad');
  const painter = new Painter(canvas);

  let pending = 0;
  let scheduled = false;
  let ticking = false;
  let saveTimer = 0;

  const fx = (bits) => {
    pending |= bits;
    if (!scheduled && pending) {
      scheduled = true;
      requestAnimationFrame(flush);
    }
  };

  /** Runs a command; says whether the pad took it. */
  const send = (cmd) => {
    try {
      fx(pad.command(cmd));
      return true;
    } catch (e) {
      chrome.toast(e.message);
      return false;
    }
  };

  // The book is kept in the browser between visits: shortly after each change, and when the page hides.
  let unsaved = false;
  const store = () => {
    clearTimeout(saveTimer);
    if (!unsaved) return;
    unsaved = false;
    try {
      localStorage.setItem(STORE, pad.book());
    } catch {
      // Storage full or blocked: the file save still works.
    }
  };
  const save = () => {
    unsaved = true;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(store, 400);
  };
  window.addEventListener('pagehide', store);
  document.addEventListener('visibilitychange', () => document.visibilityState === 'hidden' && store());

  const chrome = new Chrome(document, send, pad);

  // The pad says what to keep for next time; it is written when it changes.
  let kept = stored(PREFS) || '';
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
    if (bits & FX.SCENE) {
      painter.apply(pad.scene());
      save();
    }
    if (bits & FX.VIEW) {
      const m = pad.view();
      painter.setView(m);
      chrome.view(m);
    }
    if (bits & FX.CHROME) {
      const s = pad.chrome();
      chrome.render(s);
      keep(s.prefs);
    }
    if (bits & FX.TICK && !ticking) {
      ticking = true;
      requestAnimationFrame(tick);
    }
    painter.frame();
  }

  // While a tap series is open, the pad needs the time to settle it.
  function tick() {
    const bits = pad.tick(performance.now());
    ticking = false;
    fx(bits);
  }

  const resize = () => send({ do: 'resize', ...painter.fit() });
  new ResizeObserver(resize).observe(canvas);
  resize();

  const saved = stored(STORE);
  if (saved) send({ do: 'load', book: saved });
  if (kept) {
    try {
      fx(pad.command({ do: 'prefs', prefs: JSON.parse(kept) }));
    } catch {
      kept = ''; // from an older pad: the defaults stand, and the next change writes them anew
    }
  }

  attach(canvas, pad, fx);
  window.addEventListener('keydown', (e) => {
    if (e.target.closest('input, textarea')) return;
    const mod = e.ctrlKey || e.metaKey;
    const onSheet = !e.target.closest('button, label, select');
    if (mod && e.key.toLowerCase() === 'z') send({ do: e.shiftKey ? 'redo' : 'undo' });
    else if (mod && e.key.toLowerCase() === 'y') send({ do: 'redo' });
    else if (mod && e.key.toLowerCase() === 's') chrome.book.download();
    else if (mod && e.key === '0') send({ do: 'home' });
    else if (!mod && (e.key === '=' || e.key === '+') && onSheet) send({ do: 'step', by: 1 });
    else if (!mod && e.key === '-' && onSheet) send({ do: 'step', by: -1 });
    else if (e.key === 'Enter' && onSheet) send({ do: 'finish' });
    else if (e.key === 'Tab' && onSheet && !mod) send({ do: 'cycle' });
    else if (!mod && e.key.toLowerCase() === 'r' && onSheet) send({ do: 'pick', tool: 'straight' });
    else if ((e.key === 'Delete' || e.key === 'Backspace') && onSheet) send({ do: 'delete' });
    else if (e.key === 'Escape') chrome.dismiss() || send({ do: 'cancel' });
    else return;
    e.preventDefault();
  });
  fx(pad.fx | FX.SCENE | FX.VIEW | FX.CHROME);
  window.pad = { pad, painter, send }; // for the console and checks
}

main().catch((e) => {
  document.getElementById('toast').textContent = `Ludwig Pad did not start: ${e.message}`;
  document.getElementById('toast').classList.add('on');
});
