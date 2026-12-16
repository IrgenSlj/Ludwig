// The pad in front of Ludwig (decision "Ludwig is one program"). Ludwig's launch key opens the pad in a
// same-origin frame over the whole window, and Ludwig sleeps behind it. Close in the pad gives Ludwig back,
// and the pad then sleeps behind, keeping its state for the next launch. The host starts and ends both sleeps.
// The messages carry no data.

const ours = (e, from) => e.origin === location.origin && e.source === from;

/**
 * Ludwig's side: returns the launch. `sleep(on)` puts this page to sleep or wakes it.
 */
export function front(sleep) {
  let frame = null;
  const tell = (event) => frame.contentWindow.postMessage({ ludwig: 'host', event }, location.origin);
  addEventListener('message', (e) => {
    if (!frame || !ours(e, frame.contentWindow) || e.data?.ludwig !== 'pad' || e.data.event !== 'close') return;
    frame.classList.remove('on');
    tell('sleep');
    sleep(false);
    window.focus();
  });
  return () => {
    if (!frame) {
      frame = document.createElement('iframe');
      frame.id = 'front';
      frame.title = 'Ludwig Pad';
      frame.src = `./?program=pad&host=${encodeURIComponent(document.title)}`;
      document.body.append(frame);
    } else tell('wake');
    frame.classList.add('on');
    sleep(true);
    frame.focus();
    frame.contentWindow.focus();
  };
}

/** The pad's side, when a host holds it in a frame: sleeps and wakes as the host says. */
export function behind(sleep) {
  if (window.parent === window) return;
  addEventListener('message', (e) => {
    if (!ours(e, window.parent) || e.data?.ludwig !== 'host') return;
    sleep(e.data.event === 'sleep');
    if (e.data.event === 'wake') window.focus();
  });
}

/** The drawing of the program behind, when this page is its pad in front: Ludwig's canvas, or null. */
export function host() {
  if (window.parent === window) return null;
  try {
    return window.parent.document.getElementById('pad');
  } catch {
    return null; // not the same origin
  }
}
