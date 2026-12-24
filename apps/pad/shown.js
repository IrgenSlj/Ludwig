// The project that comes with the page (PLAN FH1): the Farnsworth House, built through the command table by the tests in
// `crates/cli/tests/house`. It has an address of its own, so it opens beside the drawing a person works on and is kept
// apart from it: only a copy that was drawn on is kept, and until then the newest house opens.

const HOUSE = {
  id: 'farnsworth-house', name: 'Farnsworth House',
  file: new URL('./farnsworth-house.json', import.meta.url), steps: new URL('./farnsworth-house-steps.json', import.meta.url),
};

/** The project the page's address names, or null; `built` where it is to be built before one's eyes, and kept apart once more. */
export function named(search = location.search) {
  const asked = new URLSearchParams(search);
  if (asked.get('book') !== HOUSE.id) return null;
  return asked.has('build') ? { ...HOUSE, id: `${HOUSE.id}:built`, built: true } : HOUSE;
}

/** Its book as text, or its steps. */
export async function read({ name, file, steps, built }) {
  const reply = await fetch(built ? steps : file);
  if (!reply.ok) throw new Error(`${name} did not load (${reply.status})`);
  return reply.text();
}

/** Opens it in a tab of its own; `build` has it built there. */
export function show(build = false) {
  const at = new URL(location.href);
  at.searchParams.set('book', HOUSE.id);
  if (build) at.searchParams.set('build', '');
  at.hash = '';
  window.open(at, '_blank', 'noopener');
}
