// A scroll is a mouse's wheel, which turns by notches, or a trackpad, which slides. The browser gives both as one event and does not
// say which, and over a drawing they differ: a wheel zooms, a slide moves the sheet (V287). This file tells them apart by two numbers
// in it, how far in px (`delta`) and how far in 120ths of a notch (`wheelDelta`). Of a slide the second is made up from the first: three
// times it on a Mac, as much elsewhere. A wheel has both from the device, and they do not fit together.

/** Px of the slowest notch on a Mac: a tenth of a line, as near as the system's numbers come. Faster ones are whole multiples of it. */
const SLOW = 4.000244140625;
/** Px that a notch counts at the least, so that a slow one on a Mac moves as much as one sees. */
const NOTCH = 60;
/** Ms without a scroll, and the next is told anew: nobody changes from the one to the other within a movement. */
const PAUSE = 400;

/** Px a ms of a slide that turns half as far as a slow one: a Mac makes a quick one up to ten times as long as the fingers went, and lets it run on. */
const BRISK = 1.5;
/** How far each hand turns 3D, as a share of the quarter of a degree a px that the engine takes: a mouse goes across two screens, a finger over a phone. */
const HANDS = { mouse: 0.5, slide: 0.5, touch: 0.8, pen: 0.8 };
/** So many times the usual, as set by the person (V623). */
export const turning = { by: 1 };

let [last, notched] = [-Infinity, false];
let [pace, then] = [0, -Infinity];

/** Whether a wheel went this `far`, px, and `turned` as much, 120ths of a notch. Where the two are one number, a wheel's is whole notches. */
const byWheel = (far, turned) =>
  far % SLOW === 0 || (far === turned && far % 120 === 0) || [1, 3].every((k) => Math.abs(turned - k * far) >= 1);

/** The scroll `e` in px, and whether a mouse's wheel made it: `{ dx, dy, notched }`. One by pages goes `page` px for each. A pinch,
 * which comes as a scroll with Ctrl, and a wheel turned with Ctrl are left as they are. */
export function scrolled(e, page) {
  const unit = [1, 16, page][e.deltaMode]; // asked for first: one browser speaks of lines only to those who ask
  const [dx, dy] = [e.deltaX * unit, e.deltaY * unit];
  const [far, turned] = (dy ? [e.deltaY, e.wheelDeltaY] : [e.deltaX, e.wheelDeltaX]).map(Math.abs);
  if (e.ctrlKey || !far) return { dx, dy, notched: false };
  if (e.timeStamp - last > PAUSE) notched = unit !== 1 || (!(dx && dy) && byWheel(far, turned));
  last = e.timeStamp;
  if (!notched) return { dx, dy, notched };
  const notches = Math.max(turned / 120 || 1, far % SLOW ? 0 : 1);
  const more = Math.max(1, (NOTCH * notches) / (far * unit));
  return { dx: dx * more, dy: dy * more, notched };
}

/** What the drag or the slide `e` of this many px is to a turn of 3D. A drag goes as far as the hand, there and back; a slide, whose px the
 * system has quickened, goes the less the faster it is, so a flick is no spin. */
export function turned(e, dx, dy) {
  let by = turning.by * (HANDS[e.type === 'wheel' ? 'slide' : e.pointerType] ?? HANDS.mouse);
  if (e.type === 'wheel') {
    const ms = e.timeStamp - then;
    then = e.timeStamp;
    const begins = ms > PAUSE;
    const now = Math.hypot(dx, dy) / (begins ? 16 : Math.min(Math.max(ms, 8), 50));
    pace = begins ? now : pace * 0.6 + now * 0.4;
    by /= 1 + pace / BRISK;
  }
  return [dx * by, dy * by];
}
