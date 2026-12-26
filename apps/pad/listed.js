// A field that is typed in, with a list under it of what is usual (design system, `Properties`): typing shortens the list,
// the arrows go through it, Enter or a press takes one. Anything else that is typed goes to `set` as it is.

import { h, esc } from './dom.js';
import { typed } from './popup.js';

let made = 0;

/**
 * `texts` are on offer; `unit` stands after the field. `set` gets the text each time the field is left, unless it is empty.
 * `names`: they are words, so that Enter takes the only one that is left; `sign(text)` is what stands before one, such as its colour.
 */
export function listed(label, { value, hint, unit, texts, names, sign }, set) {
  const id = `list-${(made += 1)}`;
  const input = typed({ value, hint, label }, (text) => text && set(text));
  for (const [name, says] of Object.entries({ role: 'combobox', 'aria-expanded': 'false', 'aria-controls': id, 'aria-autocomplete': 'list' })) {
    input.setAttribute(name, says);
  }
  const box = h('label', { class: 'field listed' }, `<span>${esc(label)}</span>`);
  if (sign && value) box.append(h('i', { class: 'before' }, sign(value)));
  box.append(input);
  if (unit) box.append(h('small', {}, esc(unit)));
  const list = h('ul', { id, class: 'list', role: 'listbox', 'aria-label': label });
  let at = -1;

  const point = (to) => {
    at = to;
    [...list.children].forEach((li, i) => li.classList.toggle('at', i === at));
    const li = list.children[at];
    if (li) list.scrollTop = li.offsetTop - (list.clientHeight - li.offsetHeight) / 2;
    input.setAttribute('aria-activedescendant', li?.id ?? '');
  };
  const take = (text) => {
    input.value = text;
    input.blur();
  };
  const fill = (part) => {
    const [asked, held] = [part.toLowerCase(), (text) => text.toLowerCase()];
    list.replaceChildren(...texts.filter((t) => held(t).includes(asked)).map((text, i) =>
      h('li', { id: `${id}-${i}`, role: 'option', 'aria-selected': String(text === value), onclick: () => take(text) }, `${sign ? sign(text) : ''}${esc(text)}`)));
    point(-1);
  };
  const show = (on) => {
    // The row at the foot of a window has its list over it, with the other rows.
    if (on) (box.closest('.f-last') ? box.closest('.framed').querySelector('.f-rows').append(list) : box.after(list));
    else list.remove();
    input.setAttribute('aria-expanded', String(on));
    box.dispatchEvent(new CustomEvent('lists', { bubbles: true, detail: on }));
  };
  // The press keeps the focus in the field, which would take the list away before its release.
  list.addEventListener('animationend', () => list.scrollIntoView({ block: 'nearest' }));
  list.addEventListener('mousedown', (e) => e.preventDefault());
  input.addEventListener('focus', () => {
    input.select();
    fill('');
    show(true);
    const now = list.querySelector('[aria-selected=true]');
    if (now) list.scrollTop = now.offsetTop - (list.clientHeight - now.offsetHeight) / 2;
  });
  input.addEventListener('blur', () => document.activeElement !== input && show(false));
  input.addEventListener('input', () => fill(input.value.trim()));
  input.addEventListener('keydown', (e) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    const count = list.children.length;
    if (step && count) {
      e.preventDefault();
      point(at < 0 && step < 0 ? count - 1 : (at + step + count) % count);
    }
    if (names && at < 0 && count === 1 && input.value.trim()) at = 0;
    if (e.key === 'Enter' && at >= 0) input.value = list.children[at].textContent;
    if (e.key === 'Escape') {
      e.preventDefault();
      input.value = value ?? '';
      input.blur();
    }
  }, true); // before the field's own Enter
  return box;
}

/** Hundredths of a mm as a line's thickness reads, and back: what is no number stays as it was typed. */
export const thickness = (hundredths) => (hundredths / 100).toFixed(2);
export const hundredths = (text) => {
  const mm = Number(text.replace(/\s*mm$/, '').replace(',', '.'));
  return Number.isFinite(mm) ? Math.round(mm * 100) : text;
};
