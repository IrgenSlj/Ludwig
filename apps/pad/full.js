// Full screen (B21): the sheet alone, no key in sight. Holding the mark key, or F, goes full screen; Escape, F, or a
// hold on the mark key's place (it stays there unseen) brings the keys back. The pad keeps whether it is on
// (`chrome.full`); this shows it, asks the browser for its own full screen where the browser allows (a touch hold
// is allowed only once it is let go, so the ask comes again then), and leaves when the browser leaves.

import { HOLD_MS } from './keys.js';

export class Full {
  /** `mark` is the file key; `send(cmd)` runs a pad command; `toast(text)` says something briefly. */
  constructor(mark, send, toast) {
    this.send = send;
    this.toast = toast;
    this.on = false; // as the pad last said
    this.mine = false; // the browser's full screen is ours to leave
    this.held = false; // a hold on the mark just went full screen or left it: its click is no tap
    this.told = false; // the way back is told once a session
    let timer = 0;
    const stop = () => clearTimeout(timer);
    mark.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      stop();
      this.held = false;
      timer = setTimeout(() => {
        this.held = true;
        this.toggle();
      }, HOLD_MS);
    });
    for (const t of ['pointerup', 'pointercancel', 'pointerleave']) mark.addEventListener(t, stop);
    mark.addEventListener('contextmenu', (e) => e.preventDefault());
    addEventListener('pointerup', () => this.ask(), { capture: true, passive: true });
    document.addEventListener('fullscreenchange', () => {
      if (document.fullscreenElement) return;
      this.mine = false;
      if (this.on) this.toggle(); // the browser left: so does the pad
    });
  }

  toggle() {
    this.send({ do: 'run', id: 'full_screen' });
  }

  /** Whether a press on the mark key is no tap: a hold went full screen or left it, or the keys are out of sight. */
  took() {
    const was = this.held || this.on;
    this.held = false;
    return was;
  }

  /** Shows the pad's full screen, `full` as the pad said. */
  render(full) {
    if (full === this.on) return;
    this.on = full;
    document.body.classList.toggle('full', full);
    if (full) {
      document.activeElement?.blur?.(); // a hidden key keeps no focus: F reaches the sheet
      this.ask();
      if (!this.told) this.toast('Full screen: Esc, F or a hold where the mark was brings the keys back');
      this.told = true;
    } else if (this.mine && document.fullscreenElement) {
      this.mine = false;
      document.exitFullscreen().catch(() => {});
    }
  }

  /** Asks the browser for its full screen while the pad's is on; it may refuse until the next press is let go. */
  ask() {
    const root = document.documentElement;
    if (!this.on || document.fullscreenElement || !root.requestFullscreen) return;
    root.requestFullscreen({ navigationUI: 'hide' }).then(
      () => (this.mine = true),
      () => {}, // refused (no press yet, or a frame not allowed it): the keys stay hidden all the same
    );
  }
}
