// Builds the public test site into target/site: Ludwig, opening in 2D, with the pad in front of it from its launch key.
// Run tools/pad.sh first.
//   node tools/site.mjs [build]       build defaults to the short commit id
// Every file a page loads carries ?v=<build>, so a device never mixes files of two builds from its cache.
// Serve the result with: python3 -m http.server -d target/site

import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const out = `${root}target/site`;
const build =
  process.argv[2] || execFileSync('git', ['rev-parse', '--short', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim();
const v = `?v=${build}`;

/**
 * Copies an app's page, scripts and module, each reference to a sibling file stamped with the build; `attrs` go on
 * the page's root element.
 */
function app(from, to, files, attrs = '') {
  mkdirSync(`${out}/${to}`, { recursive: true });
  for (const f of readdirSync(`${root}${from}`).filter(files)) {
    const src = `${root}${from}/${f}`;
    if (f.endsWith('.wasm')) {
      cpSync(src, `${out}/${to}/${f}`);
      continue;
    }
    let text = readFileSync(src, 'utf8');
    text = text.replace(/(['"])(\.\/[\w-]+\.(?:js|wasm))\1/g, `$1$2${v}$1`);
    if (f.endsWith('.html')) {
      text = text.replace(/src="([\w-]+\.js)"/g, `src="$1${v}"`).replace('<html', `<html data-build="${build}"${attrs}`);
    }
    writeFileSync(`${out}/${to}/${f}`, text);
  }
}

rmSync(out, { recursive: true, force: true });
// One Ludwig (decision "Ludwig is one program"): the root is Ludwig 2D, and the same page gives the pad on
// `?program=pad`. The 3D test page stays off the site until 3D is a mode; tools/web-check.mjs still checks it.
app('apps/pad', '.', (f) => /\.(js|html|wasm)$/.test(f), ' data-program="ludwig"');

// Earlier addresses lead to the same place: pad/ to the pad, pad/?tools=drafting and ludwig/ to the root.
function moved(at, script) {
  mkdirSync(`${out}/${at}`, { recursive: true });
  writeFileSync(
    `${out}/${at}/index.html`,
    `<!DOCTYPE html><meta charset="utf-8"><title>Ludwig</title><script>${script}</script>
<noscript><meta http-equiv="refresh" content="0; url=../"></noscript>\n`,
  );
}
moved('pad', "location.replace(new URLSearchParams(location.search).get('tools') === 'drafting' ? '../' : '../?program=pad');");
moved('ludwig', "location.replace('../');");
console.log(`target/site: build ${build}`);
