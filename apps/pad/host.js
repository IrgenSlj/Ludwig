// The program that opened the pad, if any. A host names itself in the pad's address (`?host=Ludwig`); a pad
// opened on its own has none and shows no close key. Closing asks the host to take the pad away: a page holding
// the pad in a frame gets a message, and a pad the host navigated to goes back to it.

/** The host's name, or null when the pad stands alone. */
export const host = new URLSearchParams(location.search).get('host');

/** Hands the pad back to its host. The message carries no data, so it may go to any frame holding the pad. */
export function close() {
  if (window.parent !== window) window.parent.postMessage({ ludwig: 'pad', event: 'close' }, '*');
  else if (history.length > 1) history.back();
  else window.close();
}
