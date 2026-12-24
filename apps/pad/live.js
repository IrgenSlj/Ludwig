// The live view (PLAN OC16a, V208): a part of the window that shows what runs in another tab or window, a call or a film,
// while the others are worked in. The browser asks which one, at each start: a page can't begin by itself. The picture
// alone is taken, for the sound goes on where it runs, and nothing of it goes into the book.

import { h } from './dom.js';
import { DISPLAY, Share } from './screen.js';

const ABOUT = 'A call or a video from another tab or window shows here while you draw. Its sound stays where it runs.';
const NONE = 'This browser cannot show another tab or window here.';

export class Live extends Share {
  constructor() {
    const video = h('video', { autoplay: '', playsinline: '', 'aria-label': 'What is shared', hidden: '' });
    video.muted = true;
    super(video);
    this.el = h('div', { class: 'live', role: 'region', 'aria-label': 'Live', hidden: '' });
    this.note = h('p', { role: 'status' });
    this.choose = h('button', { onclick: () => this.start(DISPLAY) });
    this.end = h('button', { onclick: () => this.stop() }, 'Stop');
    this.large = h('button', { onclick: () => this.full(), title: 'The whole screen; Escape comes back' }, 'Full screen');
    const keys = h('div', { class: 'live-keys' });
    keys.append(this.choose, this.large, this.end);
    this.el.append(video, this.note, keys);
    video.addEventListener('dblclick', () => this.full());
    this.render();
  }

  /** The whole screen, and back. */
  full() {
    if (document.fullscreenElement === this.el) document.exitFullscreen();
    else this.el.requestFullscreen?.().catch(() => {}); // refused: it stays in its part
  }

  render(message = '') {
    const [can, sharing] = [DISPLAY.available(), Boolean(this.stream)];
    this.el.classList.toggle('on', this.live);
    this.note.hidden = this.live;
    this.note.textContent = can ? `${message && `${message}. `}${ABOUT}` : NONE;
    this.choose.textContent = this.live ? 'Another' : 'Tab or window';
    this.choose.disabled = !can || (this.request !== null && !sharing);
    this.large.hidden = !this.live;
    this.end.hidden = !sharing;
  }

  present(live, message = '') {
    this.live = live;
    this.video.hidden = !live;
    this.render(message);
  }

  stop(message = '') {
    this.release();
    this.render(message);
  }
}
