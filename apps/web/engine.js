// Ludwig's engine in the page, for the public test site: the preview's routes answered by a WebAssembly module
// instead of the loopback server (DECISIONS "Ludwig on the test site runs on the test kernel"). `fetch` answers
// with a Response, so the client reads both hosts the same way.
//
// The module imports the JS bindings of the test kernel's clock and random source (STEP headers, test helpers);
// no route reaches them, and each one here fails loudly if one ever does. A kernel failure stops the module: the
// page starts a new one from the last document that built, so a failure costs one edit, not the session.

const enc = new TextEncoder();
const dec = new TextDecoder();

/** The module's imports, each a stub that throws. */
function stubs(module) {
  const imports = {};
  for (const i of WebAssembly.Module.imports(module)) {
    imports[i.module] ??= {};
    imports[i.module][i.name] = () => {
      throw new Error(`${i.name} is not in the browser build`);
    };
  }
  return imports;
}

/**
 * Starts the engine from `source` (a URL, bytes or a compiled module) with the document `text`
 * (`ludwig.document/1`; empty: the frame detail). Rejects with the engine's error if it does not open.
 */
export async function engine(source, text = '') {
  const module =
    source instanceof WebAssembly.Module
      ? source
      : typeof source === 'string'
        ? await WebAssembly.compileStreaming(fetch(source))
        : await WebAssembly.compile(source);
  let x = null;
  let last = text; // the last document that built

  /** Calls `fn` with `input` in the exchange buffer; returns the status and the reply's bytes. */
  const call = (fn, input) => {
    const bytes = enc.encode(input);
    const at = x.io_reserve(bytes.length); // may grow memory: read the buffer after it
    new Uint8Array(x.memory.buffer, at, bytes.length).set(bytes);
    const status = x[fn](bytes.length);
    return { status, body: new Uint8Array(x.memory.buffer, x.io_ptr(), x.io_len()).slice() };
  };
  const start = () => {
    x = new WebAssembly.Instance(module, stubs(module)).exports;
    return call('ludwig_open', last);
  };
  const opened = start();
  if (opened.status !== 200) throw JSON.parse(dec.decode(opened.body)).error;

  const reply = (status, body) => new Response(body, { status, headers: { 'Content-Type': 'application/json' } });
  return {
    /** Answers one API request as the loopback server would. */
    async fetch(method, path, body = '') {
      let r;
      try {
        r = call('ludwig_request', `${method} ${path}\n${body}`);
      } catch (e) {
        start();
        const detail = `the test kernel failed (${e.message}); the document is back as it was before this edit`;
        return reply(503, JSON.stringify({ error: { code: 'engine_restarted', detail } }));
      }
      if (r.status === 200 && method === 'POST' && path !== '/api/save'
        && (path !== '/api/command' || !JSON.parse(body).dry_run)) {
        last = JSON.parse(dec.decode(call('ludwig_request', 'POST /api/save\n').body)).file;
      }
      return reply(r.status, r.body);
    },
  };
}

/** Hosts one engine session in a dedicated worker so kernel work leaves the viewport responsive. */
export async function browserEngine(source) {
  const worker = new Worker(new URL('./engine-worker.js', import.meta.url), { type: 'module' });
  const pending = new Map();
  let next = 0, failure;
  worker.onmessage = ({ data: { id, status, bytes, error } }) => {
    const request = pending.get(id);
    if (!request) return;
    pending.delete(id);
    if (error) request.reject(error);
    else request.resolve(status === undefined ? undefined : new Response(bytes, {
      status, headers: { 'Content-Type': 'application/json' },
    }));
  };
  worker.onerror = (e) => {
    failure = { code: 'engine_worker', detail: e.message || 'The engine worker stopped.' };
    for (const { reject } of pending.values()) reject(failure);
    pending.clear();
    worker.terminate();
  };
  const request = (params) => new Promise((resolve, reject) => {
    if (failure) { reject(failure); return; }
    const id = ++next;
    pending.set(id, { resolve, reject });
    worker.postMessage({ id, ...params });
  });
  try { await request({ source }); }
  catch (error) { worker.terminate(); throw error; }
  return { fetch: (method, path, body) => request({ method, path, body }) };
}
