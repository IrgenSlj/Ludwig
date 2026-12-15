import { engine } from './engine.js';

let host;
self.onmessage = async ({ data: { id, source, method, path, body } }) => {
  try {
    if (source) {
      host = await engine(source);
      self.postMessage({ id });
      return;
    }
    const response = await host.fetch(method, path, body);
    const bytes = await response.arrayBuffer();
    self.postMessage({ id, status: response.status, bytes }, [bytes]);
  } catch (e) {
    self.postMessage({ id, error: { code: e.code || 'engine_worker', detail: e.detail || e.message || String(e) } });
  }
};
