// Pointer and wheel events to pad inputs. No rule here: every sample goes to the pad, which decides.
//
// A mouse press waits for its mouse event, which follows at once, to carry the system's click count with it (the
// pad's second opinion on a double click); anything else that comes first sends the press without it.

import { scrolled } from './scroll.js';

const PHASE = { pointerdown: 0, pointermove: 1, pointerup: 2, pointercancel: 3 };
const POINTER = { mouse: 0, pen: 1, touch: 2 };

function button(e) {
  if (e.pointerType === 'pen' && (e.button === 5 || e.buttons & 32)) return 3; // the eraser end
  if (e.button === 1 || (e.type === 'pointermove' && e.buttons === 4)) return 1;
  if (e.button === 2 || (e.type === 'pointermove' && e.buttons === 2)) return 2;
  return 0;
}

export function mods(e) {
  return (e.shiftKey ? 1 : 0) | (e.altKey ? 2 : 0) | (e.ctrlKey || e.metaKey ? 4 : 0);
}

/** Passes `el`'s scrolls on: `to(x, y, dx, dy, mods, t)`, px from its corner, with 8 among the keys where a mouse's wheel made it. */
export function scrolls(el, to) {
  el.addEventListener('wheel', (e) => {
    e.preventDefault();
    if (e.buttons & 4) return; // it rolls a little under the finger that presses it
    const r = el.getBoundingClientRect();
    const { dx, dy, notched } = scrolled(e, el.clientHeight);
    to(e.clientX - r.left, e.clientY - r.top, dx, dy, mods(e) | (notched ? 8 : 0), e.timeStamp);
  }, { passive: false });
}

/** Degrees from vertical. */
function tilt(e) {
  if (typeof e.altitudeAngle === 'number' && e.pointerType === 'pen') return 90 - (e.altitudeAngle * 180) / Math.PI;
  return Math.max(Math.abs(e.tiltX || 0), Math.abs(e.tiltY || 0));
}

/** Which way a pen's upper end leans, degrees clockwise from the right. */
function toward(e) {
  if (e.pointerType !== 'pen') return 0;
  const tan = (degrees) => Math.tan(((degrees || 0) * Math.PI) / 180);
  return ((e.azimuthAngle ?? Math.atan2(tan(e.tiltY), tan(e.tiltX))) * 180) / Math.PI;
}

/** Keeps a pointer's moves on `el` after it leaves; a pointer that is already gone needs nothing. */
function capture(el, id) {
  try {
    el.setPointerCapture(id);
  } catch {
    // released before the press arrived
  }
}

/** Feeds `el`'s pointer and wheel events to `pad`, each press with where it lands among the resting keys
 * (`resting(e)`); calls `fx(bits)` with what changed. */
export function attach(el, pad, fx, resting) {
  const send = (e, phase, src, clicks = 0) => {
    const r = el.getBoundingClientRect();
    const pressure = e.pointerType === 'mouse' ? (e.buttons ? 0.5 : 0) : src.pressure;
    fx(
      pad.input(
        phase,
        POINTER[e.pointerType] ?? 0,
        e.pointerId >>> 0,
        button(e),
        src.clientX - r.left,
        src.clientY - r.top,
        pressure,
        tilt(src),
        src.timeStamp || e.timeStamp,
        mods(e),
        clicks,
        phase === 0 ? resting(e) : 0,
        toward(src),
      ),
    );
  };
  let held = null; // a mouse press waiting for its click count
  const flush = (clicks = 0) => {
    if (!held) return;
    const e = held;
    held = null;
    send(e, 0, e, clicks);
  };
  el.addEventListener('mousedown', (e) => flush(e.detail));
  const on = (e) => {
    flush();
    const phase = PHASE[e.type];
    if (phase === 0) capture(el, e.pointerId);
    if (phase === 0 && e.pointerType === 'mouse') {
      held = e;
      setTimeout(flush, 0);
      return;
    }
    if (phase === 1 && e.getCoalescedEvents) {
      const all = e.getCoalescedEvents();
      if (all.length) {
        for (const c of all) send(e, 1, c);
        return;
      }
    }
    send(e, phase, e);
  };
  for (const t of Object.keys(PHASE)) el.addEventListener(t, on);
  el.addEventListener('contextmenu', (e) => e.preventDefault());
  scrolls(el, (...scroll) => {
    flush();
    fx(pad.wheel(...scroll));
  });
}
