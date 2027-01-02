// The pointer over the 3D views. A mouse has a button for each thing (V318): the left one picks or gives the tool in hand its place, and
// dragged it draws the window that picks; the right one held turns the view, and with Shift it
// zooms about where it went down (V518); the wheel moves the view while pressed, and rolled comes closer.
// One finger or a pen turns the view, two fingers move it, and a tap is a click; while a tool asks for a place one finger slides to it.
// On a trackpad two fingers turn the view, with Shift they move it, and a pinch comes closer.
// A click beside all that shows is the first corner of a window that picks, the next one closes it.

import { Frame } from './frame.js';
import { scrolled, turned } from './scroll.js';

/** The moves of the view, by the number the module takes (`Move::of`). */
export const MOVE = { ORBIT: 0, PAN: 1, ZOOM: 2, RESIZE: 3, FIT: 4, STAND: 5, KEPT: 6, TURN: 7, NEXT: 8, KEEP: 9, BACK: 10, LEAVE: 11, ROUND: 12, ALONG: 13, NEAR: 14, ABOUT: 15, WALK: 16, LEND: 17 };
/** Px a press may wander and still be a tap. */
export const TAP = 4;
/** Ms a press of the right button, or of two fingers, may last and still be a quick one. */
export const QUICK = 350;

/** What a press does once it is dragged: it `picks`, `turns` the view, `moves` or `zooms` it. */
const does = ({ pointerType, button, shiftKey }) => {
  if (pointerType !== 'mouse') return button || shiftKey ? 'moves' : 'turns';
  if (!button) return 'picks';
  return button !== 2 ? 'moves' : shiftKey ? 'zooms' : 'turns';
};

/** With Pan in hand the first button and a finger move the view; with Alt a mouse turns the `numbers` of a command that has some. */
const held = (e, { pans, sight, x }) => {
  if (x && sight.turns && e.altKey && e.pointerType === 'mouse' && e.button !== 1) return 'numbers';
  return pans && !e.button ? 'moves' : does(e);
};

/** Takes the pointer on `el` for whichever view of `solids` lies there. */
export function listen(solids, el) {
  const pointers = new Map();
  let press = null;
  /** The view that lies there is the one last touched, and stops where it is; none where `el` holds no view now. */
  const touch = () => {
    const v = solids.views.find((v) => v.el === el);
    if (v && v !== solids.eye) (solids.eye = v), solids.named(), solids.tell();
    if (v) solids.trips.stop(v);
    return v;
  };
  const here = (e) => {
    const r = el.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  /** Between two fingers. */
  const between = () => {
    const [a, b] = [...pointers.values()];
    return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
  };
  /** A drag of a line of the grid ends with nothing: a second finger came, or the system took the first. */
  const leave = () => {
    const { line } = press;
    if (!line) return;
    if (line.held) solids.sight.grid(line.v, press.at, line.touch, 'leave');
    solids.grid.hold(line.v, []);
    press.line = null;
  };
  el.addEventListener('pointerdown', (e) => {
    if (!touch()) return;
    e.preventDefault();
    if (!pointers.size && solids.wakes(e)) return;
    el.setPointerCapture(e.pointerId);
    if (solids.frame?.el !== el) solids.drop();
    if (solids.waits && e.button === 0) {
      solids.frame ??= new Frame(el, here(e));
      return;
    }
    pointers.set(e.pointerId, here(e));
    const right = e.button === 2;
    const moved = e.button !== 0 && !(right && e.pointerType === 'mouse'); // a click of the right button may tremble
    press = pointers.size === 1 ? { at: here(e), does: held(e, solids), more: e.shiftKey, moved, aside: right && here(e) } : { ...press, moved: true, aside: pointers.size === 2 && between() };
    press.since ??= e.timeStamp;
    if (pointers.size > 1) {
      if (press.slides) solids.sight.leave();
      press.slides = false;
      return void leave();
    }
    if (press.does === 'numbers') return solids.sight.turn(solids.eye, press.at, 'down');
    press.slides = solids.aims && press.does === 'turns' && e.pointerType === 'touch';
    if (press.slides) return solids.sight.hover(solids.eye, press.at, true);
    const line = !solids.aims && e.button === 0 && solids.grid?.press(solids.eye, press.at, e.pointerType === 'touch');
    if (line) press.line = { ...line, v: solids.eye, touch: e.pointerType === 'touch' };
  });
  el.addEventListener('pointermove', (e) => {
    const frame = solids.frame?.el === el ? solids.frame : null;
    const was = pointers.get(e.pointerId);
    if (frame && (solids.waits || !was)) return frame.to(here(e));
    if (!was) {
      const v = solids.aims && solids.views.find((v) => v.el === el);
      if (v) solids.sight.hover(v, here(e), e.pointerType === 'touch');
      return;
    }
    const now = here(e);
    const [dx, dy] = [now[0] - was[0], now[1] - was[1]];
    press.went = (press.went ?? 0) + Math.hypot(dx, dy);
    if (press.does === 'numbers') return solids.sight.turn(solids.eye, now, 'move', e.shiftKey);
    const other = [...pointers].find(([id]) => id !== e.pointerId)?.[1];
    if (other) {
      // Two fingers: what is under them stays under them.
      solids.drop();
      const apart = (p) => Math.hypot(p[0] - other[0], p[1] - other[1]) || 1;
      solids.move(MOVE.PAN, dx / 2, dy / 2);
      solids.move(MOVE.ZOOM, (now[0] + other[0]) / 2, (now[1] + other[1]) / 2, apart(now) / apart(was));
    } else {
      if (press.slides) solids.sight.hover(solids.eye, now, true);
      // The finger that is left of two moves nothing: it would turn the view.
      if (solids.aims && e.pointerType === 'touch') return void pointers.set(e.pointerId, now);
      press.moved ||= Math.hypot(now[0] - press.at[0], now[1] - press.at[1]) > TAP;
      if (!press.moved) return;
      const { line } = press;
      if (line?.drags && press.does !== 'moves') {
        if (!line.held) (line.held = true), solids.drop(), solids.sight.grid(line.v, press.at, line.touch, 'hold');
        return solids.sight.grid(line.v, now, line.touch, 'drag');
      }
      if (press.does === 'picks') {
        // A place is taken where the button is let go, so the marks go along; else a window goes with it.
        if (solids.aims && !press.more) return solids.sight.hover(solids.eye, now, false);
        if (!solids.framing) return;
        if (!frame) solids.drop(), (solids.frame = new Frame(el, press.at, { picks: true, more: press.more }));
        return solids.frame.to(now);
      }
      // A finger draws the window that a tap began, since it cannot hover.
      if (frame && e.pointerType === 'touch') frame.to(now);
      else {
        el.classList.add('held');
        solids.drop();
        // A drag is one move, also when the hand rests on the way: only where it began is a view to come back to.
        if (press.drags) solids.moved = performance.now();
        press.drags = true;
        if (press.does === 'zooms') solids.move(MOVE.ZOOM, ...press.at, Math.exp(-dy / 160)); // as fast as the zoom key (`zoom.js`)
        else if (press.does === 'moves') solids.move(MOVE.PAN, dx, dy);
        else solids.move(MOVE.ORBIT, ...turned(e, dx, dy));
      }
    }
    pointers.set(e.pointerId, now);
  });
  const up = (e) => {
    const frame = solids.frame?.el === el ? solids.frame : null;
    if (frame && solids.waits && !pointers.has(e.pointerId)) return frame.to(here(e)), frame.drawn && solids.fill(frame);
    if (!pointers.delete(e.pointerId) || pointers.size) return;
    const [touch, mouse] = [e.pointerType === 'touch', e.pointerType === 'mouse'];
    const { line } = press;
    if (press.does === 'numbers') return solids.sight.turn(solids.eye, here(e), e.type === 'pointerup' ? 'up' : 'cancel');
    if (press.slides) return e.type === 'pointerup' ? solids.sight.lift(solids.eye, here(e)) : solids.sight.leave();
    if (line && e.type === 'pointercancel') return leave();
    if (line) {
      solids.grid.hold(line.v, []);
      if (line.held) return solids.sight.grid(line.v, here(e), touch, 'drop');
      if (!press.moved) return solids.sight.grid(line.v, here(e), touch, press.more ? 'more' : 'tap');
    }
    const still = mouse ? !press.moved : (press.went ?? 0) <= 2 * TAP;
    if (e.type === 'pointerup' && press.aside && still && e.timeStamp - press.since < QUICK) return solids.aside(el, press.aside, touch);
    if (mouse && press.does !== 'picks') return;
    if (frame) {
      frame.to(here(e));
      solids.drop();
      if (e.type === 'pointerup' && frame.drawn) solids.within(frame, { more: frame.more || press.more, touch });
      return;
    }
    // With Shift one more solid is picked, once the tool waits for a place.
    const place = solids.aims && !press.more;
    if (e.type === 'pointerup' && (!press.moved || (mouse && place)) && solids.x) {
      if (place) return solids.sight.take(solids.eye, here(e), touch);
      solids.x.solid_look(solids.eye.n);
      const met = solids.under(here(e), touch);
      const seen = solids.seen(solids.eye, here(e), met);
      const line = solids.meets(seen);
      solids.met = press.met = line ? null : met;
      solids.tell();
      solids.again();
      solids.pick(met, { more: press.more, touch, seen });
      if (!met && !line && solids.framing) solids.frame = new Frame(el, here(e), { picks: true, more: press.more });
    }
  };
  el.addEventListener('pointerup', up);
  el.addEventListener('pointercancel', up);
  el.addEventListener('pointerleave', (e) => e.buttons || solids.grid?.told(null));
  // Two presses open the solid that lies there; beside the solids they bring all in sight, for a mouse two of its wheel.
  el.addEventListener('dblclick', () => {
    if (!touch() || press?.line || press?.slides) return;
    // What the press met, not what is lit: that comes with the next picture, which a busy page paints after the second press.
    if (press?.met && !press.more && !solids.works && !solids.waits) return solids.open(press.met.part);
    if (press?.does !== 'picks') solids.move(MOVE.FIT);
  });
  el.addEventListener('auxclick', (e) => e.button === 1 && e.detail === 2 && touch() && solids.move(MOVE.FIT));
  el.addEventListener('contextmenu', (e) => e.preventDefault());
  el.addEventListener('wheel', (e) => {
    if (!touch()) return;
    e.preventDefault();
    if (e.buttons & 4) return; // it rolls a little under the finger that presses it
    if (press) press.moved = true; // rolled while a button is held, whose release is no click then
    const { dx, dy, notched } = scrolled(e, el.clientHeight);
    if (notched || e.ctrlKey) return solids.move(MOVE.ZOOM, ...here(e), Math.exp(-dy * (e.ctrlKey ? 0.01 : 0.0015)));
    solids.drop();
    if (e.shiftKey) solids.move(MOVE.PAN, -dx, -dy);
    else solids.move(MOVE.ORBIT, ...turned(e, -dx, -dy));
  }, { passive: false });
}
