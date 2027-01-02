// A view is moved by its name (V616): the view key is dragged onto another view, and the two change places. The lines between them stay, and
// so do the sizes. Escape, or a drop elsewhere, leaves them where they were.

import { h } from './dom.js';

/** What a hand moves between a press and a tap's end, px, and what a finger does. */
const STILL = 6;
const FINGER = 12;

/** Has `key`, the name at part `i`, carry its view. `begins` is called as it leaves its place; what it returns says once whether the last press carried. */
export function carries(key, i, windows, begins) {
  const onto = h('div', { class: 'view-onto' });
  let from = null; // where it was pressed, and whether it moves yet
  let went = false;
  const over = ({ clientX, clientY }) => windows.parts.findIndex(({ box: [x, y, w, tall] }, n) => n !== i && clientX >= x && clientX < x + w && clientY >= y && clientY < y + tall);
  const ends = () => {
    from = null;
    onto.remove();
    key.classList.remove('carried');
    key.style.translate = '';
    removeEventListener('keydown', escape, true);
  };
  const escape = (e) => e.key === 'Escape' && (e.stopPropagation(), e.preventDefault(), ends());
  key.addEventListener('pointerdown', (e) => {
    went = false;
    if (e.button || !e.isPrimary || windows.parts.length < 2) return;
    from = { x: e.clientX, y: e.clientY, moves: false };
    key.setPointerCapture(e.pointerId);
  });
  key.addEventListener('pointermove', (e) => {
    if (!from) return;
    const [x, y] = [e.clientX - from.x, e.clientY - from.y];
    if (!from.moves) {
      if (Math.hypot(x, y) <= (e.pointerType === 'touch' ? FINGER : STILL)) return;
      from.moves = went = true;
      key.classList.add('carried');
      addEventListener('keydown', escape, true);
      begins();
    }
    key.style.translate = `${x}px ${y}px`;
    const to = windows.parts[over(e)];
    if (!to) return onto.remove();
    const [left, top, width, height] = to.box;
    Object.assign(onto.style, { left: `${left}px`, top: `${top}px`, width: `${width}px`, height: `${height}px` });
    if (!onto.isConnected) key.before(onto);
  });
  key.addEventListener('pointerup', (e) => {
    const to = from?.moves ? over(e) : -1;
    ends();
    if (to >= 0) windows.swap(i, to);
  });
  key.addEventListener('pointercancel', ends);
  return () => [went, (went = false)][0];
}
