// The gzip size the module budgets are measured in: level 9 through the system zlib, read by Python.
// Node's bundled zlib differs by build: on the Pages runner it made the drafting module 1,585 B larger
// than standard zlib, so a check that passed on one machine failed on the other.

import { spawnSync } from 'node:child_process';

const SIZE = 'import sys,zlib;c=zlib.compressobj(9,zlib.DEFLATED,31);d=sys.stdin.buffer.read();'
  + 'print(len(c.compress(d)+c.flush()),zlib.ZLIB_RUNTIME_VERSION)';

// Returns the gzip size in bytes and the zlib version that measured it.
export function gzipSize(bytes) {
  const run = spawnSync('python3', ['-I', '-c', SIZE], { input: bytes, encoding: 'utf8' });
  if (run.status !== 0) throw new Error(`python3 could not measure gzip: ${run.stderr || run.error}`);
  const [size, zlib] = run.stdout.trim().split(' ');
  return { size: Number(size), zlib };
}
