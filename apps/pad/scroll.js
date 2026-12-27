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

let [last, notched] = [-Infinity, false];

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
