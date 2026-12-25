// Cold arrangement and repeated picks on separate analytic circles in the optimized analysis module.
import { Buffer } from 'node:buffer';
import { performance } from 'node:perf_hooks';
import { instantiate } from '../../apps/pad/wasm.js';
import { BUDGET, check } from './common.mjs';

const counts = [64, 256, 1024];
const question = (count) => {
  const bytes = new Uint8Array(29 + count * 25);
  const view = new DataView(bytes.buffer);
  bytes[0] = 5; // `VERSION` in crates/plane/src/region.rs
  view.setFloat64(1, 1e-6, true);
  view.setUint32(25, count, true);
  for (let i = 0; i < count; i++) {
    const at = 29 + i * 25;
    bytes[at] = 2;
    view.setFloat64(at + 1, (i % 32) * 3, true);
    view.setFloat64(at + 9, Math.floor(i / 32) * 3, true);
    view.setFloat64(at + 17, 1, true);
  }
  return view;
};

const ask = (module, view, x, y) => {
  view.setFloat64(9, x, true);
  view.setFloat64(17, y, true);
  const n = view.byteLength;
  const ptr = module.io_reserve(n);
  new Uint8Array(module.memory.buffer, ptr, n).set(new Uint8Array(view.buffer));
  const size = module.analysis_serve(n);
  return Buffer.from(new Uint8Array(module.memory.buffer, module.io_ptr(), size));
};

async function checkEdits(bytes) {
  const cached = await instantiate(bytes);
  const view = question(counts.at(-1));
  const radius = 29 + 17;
  for (const [phase, r] of [['original', 1], ['edited', 1.25], ['restored', 1]]) {
    view.setFloat64(radius, r, true);
    const fresh = await instantiate(bytes);
    const reply = ask(cached, view, 1.1, 0);
    check(reply[1] === (phase === 'edited' ? 0 : 2), `regions: ${phase} first circle at its changed rim`);
    check(reply.equals(ask(fresh, view, 1.1, 0)), `regions: ${phase} pick agrees with a clean build`);
    check(ask(cached, view, 93, 93).equals(ask(fresh, view, 93, 93)), `regions: ${phase} distant circle is exact`);
  }
}

export async function regionBench(bytes) {
  const results = [];
  for (const count of counts) {
    const view = question(count);
    const trials = [];
    for (let round = 0; round < 3; round++) {
      const module = await instantiate(bytes);
      let start = performance.now();
      const first = ask(module, view, 0, 0);
      const coldMs = performance.now() - start;
      check(first[1] === 0, `regions: cold pick inside a circle among ${count}`);
      const warm = Array.from({ length: 20 }, (_, i) => {
        start = performance.now();
        const reply = ask(module, view, ((i + 1) % 32) * 3, 0);
        const ms = performance.now() - start;
        check(reply[1] === 0 && !reply.equals(first), `regions: repeated pick ${i} among ${count}`);
        return ms;
      }).sort((a, b) => a - b);
      trials.push({ coldMs, warmP99Ms: warm.at(-1), peakWasmBytes: module.memory.buffer.byteLength });
    }
    const coldMs = trials.map(t => t.coldMs).sort((a, b) => a - b)[1];
    const warmP99Ms = Math.min(...trials.map(t => t.warmP99Ms));
    const peakWasmBytes = Math.max(...trials.map(t => t.peakWasmBytes));
    results.push({ circles: count, coldMs: +coldMs.toFixed(4), warmP99Ms: +warmP99Ms.toFixed(4), peakWasmBytes });
    check(warmP99Ms <= BUDGET.inputP99Ms, `regions: repeated pick p99 among ${count} is ${warmP99Ms.toFixed(3)} ms`);
  }
  await checkEdits(bytes);
  return results;
}
