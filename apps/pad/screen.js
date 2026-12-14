// Display capture stays in the browser compositor beneath the drawing canvas.
export class ScreenLayer {
  constructor(video, show) {
    this.video = video;
    this.show = show;
    this.stream = null;
    this.request = null;
    window.addEventListener('pagehide', () => this.stop());
  }

  mount(button, status) {
    this.button = button;
    this.status = status;
    button.addEventListener('click', () => this.stream ? this.stop() : this.start());
    this.render();
  }

  render(message = '') {
    if (!this.button) return;
    const available = Boolean(navigator.mediaDevices?.getDisplayMedia);
    this.button.disabled = !available || this.request !== null;
    this.button.textContent = this.stream ? 'Stop sharing' : 'Share a view';
    this.status.textContent = message || (available ? 'Choose a tab, window, or display' : 'Screen sharing is unavailable here');
  }

  async start() {
    if (this.request || this.stream) return;
    const request = {};
    this.request = request;
    this.render('Choose the source in your browser');
    try {
      const stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: false, selfBrowserSurface: 'exclude' });
      if (this.request !== request) {
        stream.getTracks().forEach((track) => track.stop());
        return;
      }
      this.stream = stream;
      const [track] = stream.getVideoTracks();
      track.addEventListener('ended', () => this.stream === stream && this.stop('Sharing ended'), { once: true });
      track.addEventListener('mute', () => this.stream === stream && this.present(false, 'Shared view paused'));
      track.addEventListener('unmute', () => this.stream === stream && this.present(true));
      this.video.srcObject = stream;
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
    this.video.hidden = !live;
    this.show(live);
    this.render(message || 'Live · hide or fade opaque paper to see through');
  }

  stop(message = '') {
    this.request = null;
    const stream = this.stream;
    this.stream = null;
    stream?.getTracks().forEach((track) => track.stop());
    this.video.srcObject = null;
    this.video.hidden = true;
    this.show(false);
    this.render(message);
  }
}
