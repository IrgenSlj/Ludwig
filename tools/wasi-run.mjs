#!/usr/bin/env -S node --no-warnings
// Cargo runner for wasm32-wasip1: runs a test binary under Node's WASI, so
// `cargo test --target wasm32-wasip1` checks the same bits as native builds.
import { readFile } from 'node:fs/promises';
import { WASI } from 'node:wasi';

// A panic ends a wasm program at once, and with it what the test harness kept of its output: so nothing is kept back, and
// the panic's words reach the log.
const [file, ...args] = process.argv.slice(2);
const wasi = new WASI({ version: 'preview1', args: [file, ...args], env: { RUST_TEST_NOCAPTURE: '1' }, returnOnExit: true });
const module = await WebAssembly.compile(await readFile(file));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
process.exitCode = wasi.start(instance);
