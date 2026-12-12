// Wires the pad module to the canvas, the input and the chrome. The pad says what changed; this file redraws it.

import { instantiate, Pad, FX } from './wasm.js';
import { attach } from './input.js';
import { Painter } from './paint.js';
import { Chrome } from './chrome.js';

const STORE = 'ludwig.sketch/1';

async function main() {
  const exports = await instantiate(new URL('./sketchpad.wasm', import.meta.url));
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

  const send = (cmd) => {
    try {
      fx(pad.command(cmd));
    } catch (e) {
      chrome.toast(e.message);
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

  const io = {
    save() {
      const blob = new Blob([pad.book()], { type: 'application/json' });
      const a = document.createElement('a');
      a.href = URL.createObjectURL(blob);
      a.download = 'sketch.json';
      a.click();
      URL.revokeObjectURL(a.href);
    },
    open() {
      const input = document.createElement('input');
      input.type = 'file';
      input.accept = '.json,application/json';
      input.onchange = async () => {
        const file = input.files[0];
        if (file) send({ do: 'load', book: await file.text() });
      };
      input.click();
    },
  };

  const chrome = new Chrome(document, send, io);

  // One flush per animation frame: read only what changed.
  function flush() {
    const bits = pending;
    pending = 0;
    scheduled = false;
    if (bits & FX.SCENE) {
      painter.apply(pad.scene());
      save();
    }
    if (bits & FX.VIEW) painter.setView(pad.view());
    if (bits & FX.CHROME) chrome.render(pad.chrome());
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

  let saved = null;
  try {
    saved = localStorage.getItem(STORE);
  } catch {
    // Storage blocked: start with an empty book.
  }
  if (saved) send({ do: 'load', book: saved });

  attach(canvas, pad, fx);
  window.addEventListener('keydown', (e) => {
    if (e.target.closest('input, textarea')) return;
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === 'z') send({ do: e.shiftKey ? 'redo' : 'undo' });
    else if (mod && e.key.toLowerCase() === 'y') send({ do: 'redo' });
    else if (mod && e.key.toLowerCase() === 's') io.save();
    else if (mod && e.key === '0') send({ do: 'home' });
    else return;
    e.preventDefault();
  });
  fx(pad.fx | FX.SCENE | FX.VIEW | FX.CHROME);
  window.sketchpad = { pad, painter }; // for the console and checks
}

main().catch((e) => {
  document.getElementById('toast').textContent = `The sketchpad did not start: ${e.message}`;
  document.getElementById('toast').classList.add('on');
});
