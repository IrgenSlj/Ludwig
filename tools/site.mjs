// Builds the public test site into target/site: Ludwig, opening in 2D, with the pad in front of it from its launch key.
// Run tools/pad.sh first.
//   node tools/site.mjs [build]       build defaults to the short commit id
// Every file a page loads carries ?v=<build>, so a device never mixes files of two builds from its cache.
// Serve the result with: python3 -m http.server -d target/site

import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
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
  const named = new Set();
  for (const f of readdirSync(`${root}${from}`).filter(files)) {
    const src = `${root}${from}/${f}`;
    if (/\.(wasm|mies)$/.test(f)) {
      cpSync(src, `${out}/${to}/${f}`);
      continue;
    }
    let text = readFileSync(src, 'utf8');
    text = text.replace(/(['"])(\.\/[\w-]+\.(?:js|wasm|json|mies))\1/g, (_, quote, file) => {
      named.add(file.slice(2));
      return `${quote}${file}${v}${quote}`;
    });
    if (f.endsWith('.html')) {
      text = text.replace(/src="([\w-]+\.js)"/g, `src="$1${v}"`).replace(/href="([\w-]+\.css)"/g, `href="$1${v}"`).replace('<html', `<html data-build="${build}"${attrs}`);
    }
    writeFileSync(`${out}/${to}/${f}`, text);
  }
  const missing = [...named].filter((f) => !existsSync(`${out}/${to}/${f}`));
  if (missing.length) throw new Error(`the page names files the site leaves out: ${missing.join(', ')}`);
}

rmSync(out, { recursive: true, force: true });
// One Ludwig (decision "Ludwig is one program"): the root is Ludwig 2D, and the same page gives the pad on
// `?program=pad`.
app('apps/pad', '.', (f) => /\.(js|css|html|wasm|mies|webp)$|-steps\.json$/.test(f), ' data-program="ludwig"');

// The page can be installed as a program, and then a `.mies` file opens in it with a double click (PLAN O11), in the window that is
// open. Only the site says so: a page opened by `ludwig draft open` belongs to one file.
const page = readFileSync(`${out}/index.html`, 'utf8');
const mark = page.match(/<link rel="icon" href="data:image\/svg\+xml,([^"]*)">/);
if (!mark) throw new Error('the page has no mark to install it with');
writeFileSync(`${out}/mark.svg`, decodeURIComponent(mark[1]));
const program = {
  id: './',
  name: 'Ludwig',
  start_url: './',
  scope: './',
  display: 'standalone',
  background_color: '#F6F5F1',
  theme_color: '#F6F5F1',
  icons: [{ src: `./mark.svg${v}`, sizes: 'any', type: 'image/svg+xml' }],
  file_handlers: [{ action: './', accept: { 'application/x-mies': ['.mies'] } }],
  launch_handler: { client_mode: 'focus-existing' },
};
writeFileSync(`${out}/ludwig.webmanifest`, JSON.stringify(program));
writeFileSync(`${out}/index.html`, page.replace(mark[0], `${mark[0]}\n<link rel="manifest" href="./ludwig.webmanifest${v}">`));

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
