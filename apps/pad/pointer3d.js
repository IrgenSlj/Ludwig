// The pointer over the 3D views: one finger or the left button turns the view, two or the right button move it, the wheel comes
// closer, and a tap picks a solid or is a place for the tool in hand.

import { Frame } from './frame.js';

/** The moves of the view, by the number the module takes (`Move::of`). */
export const MOVE = { ORBIT: 0, PAN: 1, ZOOM: 2, RESIZE: 3, FIT: 4, STAND: 5, KEPT: 6, TURN: 7, PART: 8 };
/** Px a press may wander and still be a tap. */
const TAP = 4;

/** Takes the pointer on `el` for whichever view of `solids` lies there. */
export function listen(solids, el) {
  solids.taken.push(el);
  const pointers = new Map();
  let press = null;
  /** The view that lies there is the one last touched; none where `el` holds no view now. */
  const touch = () => {
    const v = solids.views.find((v) => v.el === el);
    if (v && v !== solids.eye) (solids.eye = v), solids.named(), solids.tell();
    return v;
  };
  const here = (e) => {
    const r = el.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  el.addEventListener('pointerdown', (e) => {
    if (!touch()) return;
    e.preventDefault();
    el.setPointerCapture(e.pointerId);
    if (solids.waits && e.button === 0) {
      if (solids.frame?.el !== el) solids.wait(true), (solids.frame = new Frame(el, here(e)));
      return;
    }
    pointers.set(e.pointerId, here(e));
    const pan = e.button !== 0 || e.shiftKey;
    press = pointers.size === 1 ? { at: here(e), pan, more: e.shiftKey, moved: e.button !== 0 } : { ...press, moved: true };
  });
  el.addEventListener('pointermove', (e) => {
    if (solids.frame?.el === el) return solids.frame.to(here(e));
    const was = pointers.get(e.pointerId);
    if (!was) {
      const v = solids.aims && solids.views.find((v) => v.el === el);
      if (v) solids.sight.hover(v, here(e), e.pointerType === 'touch');
      return;
    }
    const now = here(e);
    const [dx, dy] = [now[0] - was[0], now[1] - was[1]];
    const other = [...pointers].find(([id]) => id !== e.pointerId)?.[1];
    if (other) {
      // Two fingers: what is under them stays under them.
      const apart = (p) => Math.hypot(p[0] - other[0], p[1] - other[1]) || 1;
      solids.move(MOVE.PAN, dx / 2, dy / 2);
      solids.move(MOVE.ZOOM, (now[0] + other[0]) / 2, (now[1] + other[1]) / 2, apart(now) / apart(was));
    } else {
      press.moved ||= Math.hypot(now[0] - press.at[0], now[1] - press.at[1]) > TAP;
      if (!press.moved) return;
      solids.move(press.pan ? MOVE.PAN : MOVE.ORBIT, dx, dy);
    }
    pointers.set(e.pointerId, now);
  });
  const up = (e) => {
    if (solids.frame?.el === el) return solids.frame.drawn && solids.fill(solids.frame);
    if (!pointers.delete(e.pointerId) || pointers.size) return;
    if (e.type === 'pointerup' && !press.moved && solids.x) {
      // With Shift one more solid is picked, once the tool waits for a place.
      if (solids.aims && !press.more) return solids.sight.take(solids.eye, here(e), e.pointerType === 'touch');
      solids.x.solid_look(solids.eye.n);
      solids.picked = solids.json(solids.x.solid_pick(...here(e)));
      solids.tell();
      solids.again();
      solids.pick(solids.picked);
    }
  };
  el.addEventListener('pointerup', up);
  el.addEventListener('pointercancel', up);
  el.addEventListener('dblclick', () => touch() && solids.move(MOVE.FIT));
  el.addEventListener('contextmenu', (e) => e.preventDefault());
  el.addEventListener('wheel', (e) => {
    if (!touch()) return;
    e.preventDefault();
    const px = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
    solids.move(MOVE.ZOOM, ...here(e), Math.exp(-px * (e.ctrlKey ? 0.01 : 0.0015)));
  }, { passive: false });
}
