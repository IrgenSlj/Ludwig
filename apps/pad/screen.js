// A live share beneath the drawing canvas, from one source at a time: the browser's screen picker (Share screen) or,
// in the pad in front of Ludwig, Ludwig's own view (Share Ludwig, V42). Either plays in one video the browser
// composites under the canvas. Stopping a share keeps its last frame (N6c, V43): `keep(frame, name)` gets the frame
// on a canvas of its own, where its top left showed in client px and how wide.

/** The browser's picker: a tab, a window or a display. */
export const DISPLAY = {
  name: 'Screen',
  label: 'Share screen',
  hint: 'Choose a tab, window, or display',
  available: () => Boolean(navigator.mediaDevices?.getDisplayMedia),
  open() {
    const options = { video: true, audio: false, selfBrowserSurface: 'exclude' };
    if (typeof CaptureController === 'function') {
      const controller = new CaptureController();
      if (typeof controller.setFocusBehavior === 'function') {
        controller.setFocusBehavior('no-focus-change');
        options.controller = controller;
      }
    }
    return navigator.mediaDevices.getDisplayMedia(options);
  },
};

/** What a canvas of the program behind shows: a copy, streamed. That program sleeps while the pad is in front, so
 * its view holds still; the copy is drawn as the share starts and once more on the next frame. It takes the shape
 * the canvas shows at, at the canvas's resolution: a sleeping program may keep a backing size from before a resize. */
export function view(canvas, name) {
  return {
    name,
    label: `Share ${name}`,
    hint: `${name}'s drawing as it shows`,
    available: () => typeof HTMLCanvasElement.prototype.captureStream === 'function',
    async open() {
      const { width, height } = canvas.getBoundingClientRect();
      const k = canvas.width / width || 1;
      const copy = document.createElement('canvas');
      copy.width = Math.max(1, Math.round(width * k));
      copy.height = Math.max(1, Math.round(height * k));
      const stream = copy.captureStream();
      const g = copy.getContext('2d');
      const draw = () => g.drawImage(canvas, 0, 0, copy.width, copy.height);
      draw();
      requestAnimationFrame(draw);
      return stream;
    },
  };
}

/** One share at a time, played in `video`: asked for, shown, paused by its source and let go. The class that shows it has
 * `render(message)`, `present(live, message)` and `stop(message, keep)`. */
export class Share {
  constructor(video) {
    this.video = video;
    this.stream = null;
    this.source = null; // the source sharing, or being asked
    this.request = null;
    this.visible = true;
    this.live = false;
    window.addEventListener('pagehide', () => this.stop('', false));
  }

  async start(source) {
    if (this.request) return;
    if (this.stream) this.stop(); // one share at a time; the one stopped keeps its frame
    const request = {};
    this.request = request;
    this.source = source;
    this.render(source === DISPLAY ? 'Choose the source in your browser' : '');
    try {
      const stream = await source.open();
      if (this.request !== request) {
        stream.getTracks().forEach((track) => track.stop());
        return;
      }
      this.stream = stream;
      this.visible = true;
      const [track] = stream.getVideoTracks();
      track.addEventListener('ended', () => this.stream === stream && this.stop('Sharing ended'), { once: true });
      track.addEventListener('mute', () =>
        this.stream === stream && !this.request && this.present(false, 'Shared view paused'));
      track.addEventListener('unmute', () => this.stream === stream && !this.request && this.present(true));
      // Lay out the video while waiting for its first frame. The opaque desk covers it until playback starts.
      this.video.hidden = false;
      this.video.srcObject = stream;
      this.render('Connecting to the shared view');
      await this.video.play();
      if (this.stream !== stream) return;
      this.request = null;
      this.present(!track.muted, track.muted ? 'Shared view paused' : '');
    } catch (e) {
      if (this.request !== request) return;
      this.stop(e.name === 'NotAllowedError' ? 'Nothing was chosen, or sharing is blocked' : 'Could not show the shared view');
    }
  }

  /** Lets the share go, or what is being asked for. */
  release() {
    const { stream } = this;
    this.request = this.stream = this.source = null;
    this.live = false;
    stream?.getTracks().forEach((track) => track.stop());
    this.video.srcObject = null;
    this.video.hidden = true;
  }
}

/** The share beneath the drawing canvas, with its keys in the layers. */
export class ScreenLayer extends Share {
  /** `sources` are the shares the layers offer, a button each. */
  constructor(video, show, keep, sources) {
    super(video);
    this.show = show;
    this.keep = keep;
    this.sources = sources;
    this.keys = []; // [button, source], set on mount
  }

  /** `keys` pairs each share button with its source. */
  mount({ keys, status, row, name, visibility, stop }) {
    Object.assign(this, { keys, status, row, name, visibility, stopButton: stop });
    for (const [button, source] of keys) {
      button.addEventListener('click', () => (this.source === source && this.stream ? this.stop() : this.start(source)));
    }
    stop.addEventListener('click', () => this.stop());
    visibility.addEventListener('click', () => {
      this.visible = !this.visible;
      this.present(this.live);
    });
    this.render();
  }

  render(message = '') {
    if (!this.status) return;
    const sharing = Boolean(this.stream);
    for (const [button, source] of this.keys) {
      const on = sharing && this.source === source;
      button.disabled = !source.available() || (this.request !== null && !this.stream);
      button.textContent = on ? 'Stop sharing' : source.label;
      button.classList.toggle('sharing', on);
    }
    this.stopButton.hidden = !sharing;
    this.row.hidden = !sharing;
    this.name.textContent = this.source?.name ?? '';
    this.visibility.disabled = this.request !== null;
    this.visibility.textContent = this.visible ? 'Hide' : 'Show';
    const first = this.keys[0]?.[1];
    const hint = this.source?.hint ?? (first?.available() ? first.hint : 'Screen sharing is unavailable here');
    this.status.textContent = message || hint;
  }

  present(live, message = '') {
    this.live = live;
    const showing = live && this.visible;
    this.video.hidden = !showing;
    this.show(showing);
    this.render(message || (showing ? 'Live · fade opaque paper to see through' : live ? 'Live · hidden' : 'Shared view paused'));
  }

  /** The frame showing now, as the video fits the window without stretching it, or null before the first. */
  grab() {
    const v = this.video, w = v.videoWidth, h = v.videoHeight;
    if (!this.stream || !w || !h || v.readyState < 2) return null;
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    canvas.getContext('2d').drawImage(v, 0, 0);
    const k = Math.min(innerWidth / w, innerHeight / h); // #screen-view fills the window, contained
    return { canvas, at: [(innerWidth - w * k) / 2, (innerHeight - h * k) / 2], across: w * k };
  }

  stop(message = '', keep = true) {
    const frame = keep ? this.grab() : null;
    const name = this.source?.name;
    this.release();
    this.show(false);
    this.render(message);
    if (frame) this.keep(frame, name);
  }
}
