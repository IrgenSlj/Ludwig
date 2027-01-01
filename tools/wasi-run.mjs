#!/usr/bin/env -S node --no-warnings
// Cargo runner for wasm32-wasip1: runs a test binary under Node's WASI, so
// `cargo test --target wasm32-wasip1` checks the same bits as native builds.
// A wasm program has one thread. So one with many tests runs as several programs side by side, each with its share of the
// names, and the shares must add up to the list: a test that no share ran fails the run.
import { spawn } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { availableParallelism } from 'node:os';
import { WASI } from 'node:wasi';

const [file, ...args] = process.argv.slice(2);
const AT_ONCE = Number(process.env.RUST_TEST_THREADS) || Math.min(4, availableParallelism());
/** Fewer tests than this are not worth several starts. */
const MANY = 40;

/** The program in a process of its own: its exit code and all it said. */
const apart = (...args) =>
  new Promise((ok, fail) => {
    const child = spawn(process.argv[0], ['--no-warnings', process.argv[1], file, ...args], { env: { ...process.env, WASI_SHARE: '1' } });
    let said = '';
    for (const out of [child.stdout, child.stderr]) out.setEncoding('utf8').on('data', (text) => (said += text));
    child.once('error', fail).once('close', (code) => ok({ code: code ?? 1, said }));
  });

// Only the plain run of all tests is shared out; one with a name or a flag of its own is somebody looking at a test.
const plain = !process.env.WASI_SHARE && AT_ONCE > 1 && args.every((a) => a === '--quiet' || a === '-q');
const names = plain ? (await apart('--list', '--format', 'terse')).said.split('\n').filter((l) => l.endsWith(': test')).map((l) => l.slice(0, -6)) : [];

if (names.length >= MANY) {
  const shares = Array.from({ length: AT_ONCE }, (_, nth) => names.filter((_, at) => at % AT_ONCE === nth));
  const done = await Promise.all(shares.map((share) => apart(...args, '--exact', ...share)));
  let ran = 0;
  for (const { code, said } of done) {
    process.stdout.write(said);
    const [, ...counts] = said.match(/(\d+) passed; (\d+) failed; (\d+) ignored/) ?? [];
    ran += counts.reduce((sum, n) => sum + Number(n), 0);
    process.exitCode ||= code;
  }
  if (ran !== names.length) {
    console.error(`error: ${names.length} tests are listed and ${ran} were run`);
    process.exitCode ||= 1;
  }
} else {
  // A panic ends a wasm program at once, and with it what the test harness kept of its output: so nothing is kept back, and
  // the panic's words reach the log.
  const wasi = new WASI({ version: 'preview1', args: [file, ...args], env: { RUST_TEST_NOCAPTURE: '1' }, returnOnExit: true });
  const module = await WebAssembly.compile(await readFile(file));
  const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
  process.exitCode = wasi.start(instance);
}
