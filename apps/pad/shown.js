// What opens at an address of its own, beside the drawing a person works on: a file they opened there (OC1), and the projects
// that come with the page (FH1). Each has an address of its own, so it opens beside the drawing a person works on and is kept
// apart from it: only a copy that was drawn on is kept, and until then the newest one opens.

/** The first is the one that Ludwig shows itself with (V549). The steel house is built by the tests in `crates/cli/tests/house`. */
export const INCLUDED = [
  { id: 'villa-vergon', name: 'Villa Vergon', says: 'Model, plans and sketches', file: new URL('./villa-vergon.mies', import.meta.url), look: 'villa-vergon.webp' },
  {
    id: 'steel-house', name: 'Steel house', says: 'Model and plans', file: new URL('./steel-house.mies', import.meta.url), look: 'steel-house.webp',
    steps: new URL('./steel-house-steps.json', import.meta.url),
  },
];

/** What the page's address names, or null: the project, `built` where it is to be built before one's eyes and kept apart once
 *  more, or a file `given` by the window that opened this one. */
export function named(search = location.search) {
  const asked = new URLSearchParams(search);
  const id = asked.get('book');
  if (/^file-[0-9a-f]{8}$/.test(id)) return { id, name: asked.get('name') || 'A file', given: true };
  const one = INCLUDED.find((p) => p.id === id);
  return one?.steps && asked.has('build') ? { ...one, id: `${id}:built`, built: true } : (one ?? null);
}

/** Its file's bytes, or its steps as text. */
export async function read({ name, file, steps, built, given }) {
  if (given) return handed(name);
  const reply = await fetch(built ? steps : file);
  if (!reply.ok) throw new Error(`${name} did not load (${reply.status})`);
  return built ? reply.text() : new Uint8Array(await reply.arrayBuffer());
}

/** This page's address for the book `id`. A program's token is left out: what opens there is never written to the program's file. */
function address(id, more = {}) {
  const at = new URL(location.href);
  at.searchParams.delete('build');
  for (const [name, value] of Object.entries({ book: id, ...more })) at.searchParams.set(name, value);
  at.hash = '';
  return at;
}

/** Opens one of them in a tab of its own; `build` has it built there. */
export function show({ id }, build = false) {
  window.open(address(id, build ? { build: '' } : {}), '_blank', 'noopener');
}

/** Ms a new window waits for its file. */
const LATE = 20000;

/** Opens a file in a window of its own, which asks this one for the bytes. False where the browser opens none. */
export function beside(name, bytes) {
  const id = `file-${crypto.randomUUID().slice(0, 8)}`;
  const tab = window.open(address(id, { name }), '_blank');
  if (!tab) return false;
  const give = async ({ source, origin }) => {
    if (source !== tab || origin !== location.origin) return;
    window.removeEventListener('message', give);
    tab.postMessage(await bytes(), location.origin);
  };
  window.addEventListener('message', give);
  return true;
}

/** The bytes of the file this window was opened for. */
function handed(name) {
  return new Promise((ok, fail) => {
    setTimeout(() => fail(new Error(`${name} did not arrive here: open it again`)), window.opener ? LATE : 0);
    window.addEventListener('message', ({ source, origin, data }) => {
      if (source === window.opener && origin === location.origin) ok(new Uint8Array(data));
    });
    window.opener?.postMessage('ready', location.origin);
  });
}
