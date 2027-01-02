// What the public page keeps in the browser's own store (10.9), so that a second visit asks the network for little more than the page itself,
// and opens where there is none. tools/site.mjs puts it beside the page, which starts it once all in sight stands.
// The page comes from the network where that answers in time, so that a new build is seen at once. Every other file is named with its
// build or its content: one that is here is never asked for again.

const BUILD = '';
/** What the page needs, whatever one does in it; a project and its picture are kept when they are first opened. */
const FILES = [];

const OURS = 'ludwig-';
const STORE = `${OURS}${BUILD}`;
const PAGE = new URL('./', location).href;
/** How long the network may take to answer for the page, in ms, before the one that is here is shown. */
const PATIENCE = 3000;

const here = async (request) => (await caches.open(STORE)).match(request);

/** Takes in all files of this build; those of the build before that are still the same are not asked for. */
async function fill() {
  const store = await caches.open(STORE);
  await Promise.all([new Request(PAGE, { cache: 'no-cache' }), ...FILES.map((f) => new Request(f))].map(async (request) => {
    const kept = request.url !== PAGE && (await caches.match(request));
    if (kept) return store.put(request, kept);
    return store.add(request);
  }));
}

/** This build and the one before it stay: a page of that one may still be open. */
async function tidy() {
  const all = (await caches.keys()).filter((name) => name.startsWith(OURS) && name !== STORE);
  await Promise.all(all.slice(0, -1).map((name) => caches.delete(name)));
}

/** The page, whatever its address asks it to open. */
async function page() {
  const fresh = fetch(PAGE, { cache: 'no-cache' });
  const late = new Promise((done) => setTimeout(done, PATIENCE)).then(() => here(PAGE)).then((kept) => kept ?? fresh);
  try {
    return await Promise.race([fresh, late]);
  } catch {
    return (await here(PAGE)) ?? Response.error();
  }
}

async function file(event) {
  const kept = await caches.match(event.request);
  if (kept) return kept;
  const came = await fetch(event.request);
  if (came.ok) {
    const copy = came.clone();
    event.waitUntil(caches.open(STORE).then((store) => store.put(event.request, copy)).catch(() => null)); // a full store holds nothing up
  }
  return came;
}

/** What the page had already when it was first kept: the project it shows, and its picture. */
self.addEventListener('message', (e) => e.waitUntil(caches.open(STORE).then((store) =>
  Promise.all(e.data.had.map(async (url) => (await caches.match(url)) ?? store.add(url).catch(() => null))))));
self.addEventListener('install', (e) => e.waitUntil(fill().then(() => self.skipWaiting())));
self.addEventListener('activate', (e) => e.waitUntil(tidy().then(() => self.clients.claim())));
self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.origin !== location.origin) return;
  if (e.request.mode === 'navigate') {
    if (url.origin + url.pathname === PAGE) e.respondWith(page());
  } else if (url.searchParams.has('v')) e.respondWith(file(e));
});
