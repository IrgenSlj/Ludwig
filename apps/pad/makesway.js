// What lies over the drawing and can be pressed makes way for it (V440). A mouse or a pen that moves over one of its keys or fields goes
// through to the place under it, and `el` shows faintly; so a click while drawing is a place, wherever it falls. Where the pointer rests
// the key under it lights and is pressed as any other, until the pointer leaves `el`. A finger does not hover: what it taps it means.
// This file only says what the pointer meets; the looks are in over.css, by the class `through`.

const REST_MS = 350;
const PRESSED = 'button, input, select';

export function makesWay(el) {
  let lit = false; // it takes what the pointer does
  let at = null; // where the pointer goes through it
  let timer = 0;
  const through = (is) => el.classList.toggle('through', is);
  const inside = ([x, y]) => {
    const r = el.getBoundingClientRect();
    return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
  };
  const rests = () => {
    through(false);
    lit = Boolean(at && document.elementFromPoint(...at)?.closest(PRESSED));
    if (!lit) through(true); // beside its keys
  };
  const opt = { capture: true, passive: true };
  addEventListener('pointermove', (e) => {
    const on = e.target instanceof Node && el.contains(e.target); // the window itself can be the target
    if (e.pointerType === 'touch' || !(on || lit || at)) return;
    const now = [e.clientX, e.clientY];
    if (at && now[0] === at[0] && now[1] === at[1]) return; // the page moved, not the hand
    clearTimeout(timer);
    if (!inside(now)) {
      lit = false;
      at = null;
      return void through(false);
    }
    at = now;
    if (lit) return;
    through(true);
    if (!e.buttons) timer = setTimeout(rests, REST_MS);
  }, opt);
  // A place was taken here: the next click at it is one more, however long the hand waits.
  addEventListener('pointerdown', () => clearTimeout(timer), opt);
}
