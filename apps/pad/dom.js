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

/** What a keyboard would press, as a key for a finger (`talk.taps`); `is` where it holds one down. */
export function tapped({ name, sends, is }, send) {
  return h('button', { type: 'button', 'aria-pressed': is, onclick: () => send(sends) }, word(name));
}

/** Buttons of which one is chosen, joined to one switch as the modes are (V279). Signs without words have the outline of a key. */
export function joined(buttons, signs = false) {
  const el = h('div', { class: `switch${signs ? ' signs' : ''}` });
  el.append(...buttons);
  return el;
}

/** A word of a button: as wide as it is in bold, so that nothing moves when it is chosen. */
export function word(text) {
  return `<span class="w" data-w="${esc(text)}">${esc(text)}</span>`;
}

export function esc(s) {
  return String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
}

/** What starts a command, beside its name (V247): underlined, the letter that does alone while the command line is closed. */
export function letters({ by, alone }) {
  if (!by) return '';
  return `<kbd>${alone ? `<u>${esc(by[0])}</u>${esc(by.slice(1))}` : esc(by)}</kbd>`;
}

/** Puts a field in place of a row's name: `set` gets another name when it is kept, `done` runs after either way. */
export function rename(button, was, label, set, done) {
  const input = h('input', { type: 'text', value: was, 'aria-label': label, maxlength: '60' });
  let over = false;
  const end = (keep) => {
    if (over) return;
    over = true;
    const name = input.value.trim();
    if (keep && name && name !== was) set(name);
    input.remove();
    done();
  };
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' || e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      end(e.key === 'Enter');
    }
  });
  input.addEventListener('blur', () => end(true));
  button.replaceWith(input);
  input.focus();
  input.select();
}

/** Calls `close()` on a press outside every element in `inside`. Returns the remover. */
export function onPressOutside(inside, close) {
  const f = (e) => inside.some((el) => el && el.contains(e.target)) || close();
  document.addEventListener('pointerdown', f, true);
  return () => document.removeEventListener('pointerdown', f, true);
}

/** The right edge of the rail's and the foot's keys, or of `these`, in px; the rail may wrap into a second column on a short
 * window. */
export function railEdge(these = '#rail .key, #foot .key') {
  let right = 0;
  for (const k of document.querySelectorAll(these)) {
    if (!k.closest('#values.near')) right = Math.max(right, k.getBoundingClientRect().right); // not the keys afloat
  }
  return right;
}

/** Places a panel beside the rail, its foot level with the anchor's, inside the window: on a phone it lies over the rail. */
export function beside(panel, anchor) {
  const a = anchor.getBoundingClientRect();
  const p = panel.getBoundingClientRect();
  panel.style.left = `${Math.max(8, Math.min(railEdge() + 14, innerWidth - p.width - 8))}px`;
  panel.style.top = `${Math.max(8, Math.min(a.bottom - p.height, innerHeight - p.height - 8))}px`;
}
