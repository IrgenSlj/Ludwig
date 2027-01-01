// The files and links that hang on a sketch (2.7, V284), in its settings: each by its name, which opens the link in a tab of its own or
// gives the file back, with a key that takes it off; and under them the keys that hang another. The bytes of a file are kept as those of
// a picture are, and go along in the saved file.

import { h, esc } from './dom.js';
import { icon } from './icons.js';
import { actions, field, note } from './popup.js';

/** The most bytes of one file: a project is opened whole, on a phone too. */
const MOST = 25e6;
const size = (n) => (n < 1e6 ? `${Math.max(1, Math.round(n / 1e3))} KB` : `${(n / 1e6).toFixed(1)} MB`);
/** A link as typed: without a beginning it is a page. */
const whole = (text) => (/^[a-z][a-z0-9+.-]*:/i.test(text) ? text : `https://${text}`);

export class Hung {
  /** `send(cmd)` runs a pad command; `pictures` keeps the bytes, `hand(blob, name)` gives a file to the browser, `say(text)` tells. */
  constructor(send, { pictures, hand, say }) {
    Object.assign(this, { send, pictures, hand, say });
  }

  /** The file as it came, but for its type: nothing of it is to be opened as a page of ours. */
  async give({ name, file }) {
    const blob = await this.pictures.blob(file).catch(() => null);
    if (!blob) return this.say(`${name} is not in this browser: open the project from its file`);
    return this.hand(new Blob([blob], { type: 'application/octet-stream' }), name);
  }

  /** The rows for the sheet `sh`. */
  rows(sh) {
    const all = (sh.hung ?? []).map((thing, at) => this.row(sh, thing, at));
    if (sh.kind !== 'trace') return all;
    const link = field('Link', { value: '', hint: 'https://…' }, (text) => {
      if (text) this.hang(sh.id, { name: text.replace(/^(https?:\/\/|mailto:)/i, ''), link: whole(text) });
    });
    link.querySelector('input').maxLength = 2000;
    return [
      ...(all.length ? all : [note('No files or links yet')]),
      link,
      actions([{ text: 'Add file', icon: 'picture', title: 'It is kept inside the project', run: () => this.pick(sh.id) }]),
    ];
  }

  row(sh, thing, at) {
    const row = h('div', { class: 'hung' });
    const name = thing.link
      ? h('a', { href: thing.link, target: '_blank', rel: 'noopener noreferrer', title: thing.link }, esc(thing.name))
      : h('button', { type: 'button', title: `Download, ${size(thing.bytes)}`, onclick: () => this.give(thing) }, esc(thing.name));
    const label = `Take off ${thing.name}`;
    row.append(name, h('button', { type: 'button', class: 'ib', title: label, 'aria-label': label, onclick: () => this.send({ do: 'unhang', sheet: sh.id, at }) }, icon('remove', 18)));
    return row;
  }

  hang(sheet, thing) {
    return this.send({ do: 'hang', sheet, thing: { ...thing, name: thing.name.slice(0, 200) } });
  }

  /** Hangs a file on the sketch `sheet`. */
  async file(sheet, file) {
    if (file.size > MOST) return this.say(`${file.name} is ${size(file.size)}: a sketch takes files up to ${size(MOST)}`);
    try {
      return this.hang(sheet, { name: file.name, file: await this.pictures.store(file), bytes: file.size });
    } catch (e) {
      return this.say(`${file.name} was not kept: ${e.message}`);
    }
  }

  /** It stands in the page until the next one: a phone forgets a field that stands nowhere, and the file with it (V493). */
  pick(sheet) {
    this.chooser?.remove();
    this.chooser = h('input', { type: 'file', multiple: '', tabindex: -1, 'aria-label': 'Files for the sketch', style: 'position:fixed;width:1px;height:1px;opacity:0;pointer-events:none' });
    document.body.append(this.chooser);
    this.chooser.onchange = async (e) => {
      for (const file of e.target.files) await this.file(sheet, file);
    };
    this.chooser.click();
  }
}
