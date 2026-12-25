// What the page says when the module that holds the drawing has stopped (LC9). After a fault inside it a module answers
// nothing any more, so the page stands still; what was drawn is safe where it was saved, and a page opened anew reads it.
// The window is the browser's own modal dialog: nothing behind it takes a press or a key.

import { h, word } from './dom.js';

/** What is still there of the drawing, by what the one who saves it answered (`halt`). */
const KEPT = {
  all: 'Your drawing is saved.',
  most: 'Your drawing is saved, but not what you drew last.',
  none: 'What you drew since the last save is lost.',
};

/**
 * Shows the window. `name` is the program, `kept` a key of `KEPT`, `open()` opens the page anew; `copy()`, where the browser
 * keeps the drawing, saves it as a file.
 */
export function stopped({ name, kept, open, copy }) {
  const key = (text, act) => h('button', { type: 'button', onclick: act }, word(text));
  const row = h('div', { class: 'row actions' });
  row.append(key('Open it again', open), ...(copy ? [key('Save a copy', copy)] : []));
  const el = h('dialog', { id: 'stopped', class: 'panel on', role: 'alertdialog', 'aria-label': `${name} stopped`, closedby: 'none' });
  el.append(h('p', {}, `<b>${name} stopped.</b> ${KEPT[kept]}`), row);
  // Its keys are its own: Escape does not close it, and no letter goes on to a command.
  el.addEventListener('keydown', (e) => {
    e.stopPropagation();
    if (e.key === 'Escape') e.preventDefault();
  });
  document.body.append(el);
  el.showModal();
}
