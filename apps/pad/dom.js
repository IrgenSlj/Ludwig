// Small DOM helpers shared by the chrome parts.

/** An element with attributes (`on*` keys become listeners) and inner HTML. */
export function h(tag, attrs = {}, html = '') {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else el.setAttribute(k, v);
  }
  if (html) el.innerHTML = html;
  return el;
}

export function esc(s) {
  return String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
}

/** Calls `close()` on a press outside every element in `inside`. Returns the remover. */
export function onPressOutside(inside, close) {
  const f = (e) => inside.some((el) => el && el.contains(e.target)) || close();
  document.addEventListener('pointerdown', f, true);
  return () => document.removeEventListener('pointerdown', f, true);
}

/** The right edge of the rail's and the foot's keys, in px; the rail may wrap into a second column on a short window. */
export function railEdge() {
  let right = 0;
  for (const k of document.querySelectorAll('#rail .key, #foot .key')) {
    if (!k.closest('#values.near')) right = Math.max(right, k.getBoundingClientRect().right); // not the keys afloat
  }
  return right;
}

/** Places a panel beside the rail, its foot level with the anchor's, inside the window. */
export function beside(panel, anchor) {
  const a = anchor.getBoundingClientRect();
  const p = panel.getBoundingClientRect();
  panel.style.left = `${railEdge() + 14}px`;
  panel.style.top = `${Math.max(8, Math.min(a.bottom - p.height, innerHeight - p.height - 8))}px`;
}
