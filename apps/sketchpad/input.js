// Pointer and wheel events to pad inputs. No rule here: every sample goes to the pad, which decides.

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

/** Degrees from vertical. */
function tilt(e) {
  if (typeof e.altitudeAngle === 'number' && e.pointerType === 'pen') return 90 - (e.altitudeAngle * 180) / Math.PI;
  return Math.max(Math.abs(e.tiltX || 0), Math.abs(e.tiltY || 0));
}

/** Keeps a pointer's moves on `el` after it leaves; a pointer that is already gone needs nothing. */
function capture(el, id) {
  try {
    el.setPointerCapture(id);
  } catch {
    // released before the press arrived
  }
}

/** Feeds `el`'s pointer and wheel events to `pad`; calls `fx(bits)` with what changed. */
export function attach(el, pad, fx) {
  const send = (e, phase, src) => {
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
      ),
    );
  };
  const on = (e) => {
    const phase = PHASE[e.type];
    if (phase === 0) capture(el, e.pointerId);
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
  el.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      const k = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? el.clientHeight : 1;
      const r = el.getBoundingClientRect();
      fx(pad.wheel(e.clientX - r.left, e.clientY - r.top, e.deltaX * k, e.deltaY * k, mods(e), e.timeStamp));
    },
    { passive: false },
  );
}
