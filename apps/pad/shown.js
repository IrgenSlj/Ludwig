// The project that comes with the page (PLAN FH1): the Farnsworth House, built through the command table by the tests in
// `crates/cli/tests/house`. It has an address of its own, so it opens beside the drawing a person works on and is kept
// apart from it: only a copy that was drawn on is kept, and until then the newest house opens.

const HOUSE = { id: 'farnsworth-house', name: 'Farnsworth House', file: new URL('./farnsworth-house.json', import.meta.url) };

/** The project the page's address names, or null. */
export const named = (search = location.search) => (new URLSearchParams(search).get('book') === HOUSE.id ? HOUSE : null);

/** Its book, as text. */
export async function read({ name, file }) {
  const reply = await fetch(file);
  if (!reply.ok) throw new Error(`${name} did not load (${reply.status})`);
  return reply.text();
}

/** Opens it in a tab of its own. */
export function show() {
  const at = new URL(location.href);
  at.searchParams.set('book', HOUSE.id);
  at.hash = '';
  window.open(at, '_blank', 'noopener');
}
