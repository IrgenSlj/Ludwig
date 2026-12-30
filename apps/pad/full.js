// Full screen (B21) and presenting (V130). Holding the mark key, or F, takes the whole screen and leaves it, the keys as
// they are in the window. Three quick taps on the mark, or Shift F, present: the sheet alone, no key in sight; Escape,
// Shift F, or three taps or a hold where the mark was (it stays there unseen) bring the keys back. The pad keeps both
// (`chrome.full`, `chrome.presenting`); this shows them, asks the browser for its own full screen where the browser
// allows (a touch hold is allowed only once it is let go, so the ask comes again then), and leaves when the browser leaves.

import { HOLD_MS } from './keys.js';

export class Full {
  /** `mark` is the file key; `send(cmd)` runs a pad command; `toast(text)` says something briefly; `scenes()`: there are some to go through. */
  constructor(mark, send, toast, scenes) {
    Object.assign(this, { send, toast, scenes });
    this.full = false; // both as the pad last said
    this.presenting = false;
    this.mine = false; // the browser's full screen is ours to leave
    this.held = false; // a hold on the mark just acted: its click is no tap
    this.told = false; // the way back is told once a session
    this.gap = 500; // the longest pause between two taps of one series, ms
    this.taps = 0;
    this.last = -Infinity;
    let timer = 0;
    const stop = () => clearTimeout(timer);
    mark.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      stop();
      this.held = false;
      timer = setTimeout(() => {
        this.held = true;
        this.run(this.presenting ? 'present' : 'full_screen');
      }, HOLD_MS);
    });
    for (const t of ['pointerup', 'pointercancel', 'pointerleave']) mark.addEventListener(t, stop);
    mark.addEventListener('contextmenu', (e) => e.preventDefault());
    addEventListener('pointerup', () => this.ask(), { capture: true, passive: true });
    document.addEventListener('fullscreenchange', () => {
      if (document.fullscreenElement) return;
      this.mine = false;
      // The browser left: so does the pad.
      if (this.presenting) this.run('present');
      if (this.full) this.run('full_screen');
    });
  }

  run(id) {
    this.send({ do: 'run', id });
  }

  /** Whether a click on the mark key is no tap: a hold acted, it is the third of a series, or the keys are out of sight. */
  took() {
    const held = this.held;
    this.held = false;
    if (held) {
      this.taps = 0;
      return true;
    }
    const now = performance.now();
    this.taps = now - this.last <= this.gap ? this.taps + 1 : 1;
    this.last = now;
    const unseen = this.presenting;
    if (this.taps < 3) return unseen;
    this.taps = 0;
    this.run('present');
    return true;
  }

  /** Shows the pad's full screen and presenting, as its chrome `s` says. */
  render(s) {
    this.gap = s.tap_gap_ms;
    const was = this.full || this.presenting;
    const hid = this.presenting;
    this.full = s.full;
    this.presenting = s.presenting;
    document.body.classList.toggle('presenting', s.presenting);
    if (s.presenting && !hid) {
      document.activeElement?.blur?.(); // a hidden key keeps no focus: the keyboard reaches the sheet
      if (!this.told) this.toast(`Presenting: ${this.scenes() ? 'the arrow keys go through the scenes; ' : ''}Esc, Shift F or three taps where the mark was bring the keys back`);
      this.told = true;
    }
    if (s.full || s.presenting) {
      if (!was) this.ask();
    } else if (this.mine && document.fullscreenElement) {
      this.mine = false;
      document.exitFullscreen().catch(() => {});
    }
  }

  /** Asks the browser for its full screen while the pad wants it; it may refuse until the next press is let go. */
  ask() {
    const root = document.documentElement;
    if (!(this.full || this.presenting) || document.fullscreenElement || !root.requestFullscreen) return;
    root.requestFullscreen({ navigationUI: 'hide' }).then(
      () => (this.mine = true),
      () => {}, // refused (no press yet, or a frame not allowed it): what the keys do holds all the same
    );
  }
}
