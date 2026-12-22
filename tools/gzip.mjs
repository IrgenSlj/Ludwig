// The gzip size the module budgets are measured in: level 9 through the system zlib, read by Python.
// Node's bundled zlib differs by build: on the Pages runner it made the drafting module 1,585 B larger
// than standard zlib, so a check that passed on one machine failed on the other.

import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const SIZE = 'import sys,zlib;c=zlib.compressobj(9,zlib.DEFLATED,31);d=open(sys.argv[1],"rb").read();'
  + 'print(len(c.compress(d)+c.flush()),zlib.ZLIB_RUNTIME_VERSION)';

// Returns the gzip size in bytes and the zlib version that measured it. The bytes go by a file: through a pipe, Node once
// never closed its end, and the check waited for ever (2026-12-22).
export function gzipSize(bytes) {
  const folder = mkdtempSync(join(tmpdir(), 'ludwig-gzip-'));
  const file = join(folder, 'bytes');
  writeFileSync(file, bytes);
  const run = spawnSync('python3', ['-I', '-c', SIZE, file], { encoding: 'utf8' });
  rmSync(folder, { recursive: true });
  if (run.status !== 0) throw new Error(`python3 could not measure gzip: ${run.stderr || run.error}`);
  const [size, zlib] = run.stdout.trim().split(' ');
  return { size: Number(size), zlib };
}
