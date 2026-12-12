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
