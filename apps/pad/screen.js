// Display capture stays in the browser compositor beneath the drawing canvas.
export class ScreenLayer {
  constructor(video, show) {
    this.video = video;
    this.show = show;
    this.stream = null;
    this.request = null;
    this.visible = true;
    this.live = false;
    window.addEventListener('pagehide', () => this.stop());
  }

  mount({ button, status, row, visibility, stop }) {
    Object.assign(this, { button, status, row, visibility, stopButton: stop });
    button.addEventListener('click', () => this.stream ? this.stop() : this.start());
    stop.addEventListener('click', () => this.stop());
    visibility.addEventListener('click', () => {
      this.visible = !this.visible;
      this.present(this.live);
    });
    this.render();
  }

  render(message = '') {
    if (!this.button) return;
    const available = Boolean(navigator.mediaDevices?.getDisplayMedia);
    this.button.disabled = !available || (this.request !== null && !this.stream);
    const sharing = Boolean(this.stream);
    this.button.textContent = sharing ? 'Stop sharing' : 'Share screen';
    this.button.classList.toggle('sharing', sharing);
    this.stopButton.hidden = !sharing;
    this.row.hidden = !sharing;
    this.visibility.disabled = this.request !== null;
    this.visibility.textContent = this.visible ? 'Hide' : 'Show';
    this.status.textContent = message || (available ? 'Choose a tab, window, or display' : 'Screen sharing is unavailable here');
  }

  async start() {
    if (this.request || this.stream) return;
    const request = {};
    this.request = request;
    this.render('Choose the source in your browser');
    try {
      const options = { video: true, audio: false, selfBrowserSurface: 'exclude' };
      if (typeof CaptureController === 'function') {
        const controller = new CaptureController();
        if (typeof controller.setFocusBehavior === 'function') {
          controller.setFocusBehavior('no-focus-change');
          options.controller = controller;
        }
      }
      const stream = await navigator.mediaDevices.getDisplayMedia(options);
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
      this.stop(e.name === 'NotAllowedError' ? 'Sharing was cancelled or blocked' : 'Could not show the shared view');
    }
  }

  present(live, message = '') {
    this.live = live;
    const showing = live && this.visible;
    this.video.hidden = !showing;
    this.show(showing);
    this.render(message || (showing ? 'Live · fade opaque paper to see through' : live ? 'Live · hidden' : 'Shared view paused'));
  }

  stop(message = '') {
    this.request = null;
    const stream = this.stream;
    this.stream = null;
    this.live = false;
    stream?.getTracks().forEach((track) => track.stop());
    this.video.srcObject = null;
    this.video.hidden = true;
    this.show(false);
    this.render(message);
  }
}
