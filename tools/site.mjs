// Builds the public test site into target/site: Ludwig, opening in 2D.
// Run tools/pad.sh first.
//   node tools/site.mjs [build]       build defaults to the short commit id
// Every file a page loads carries ?v=, so a device never mixes files of two builds: the build for one that names others, and for a module,
// a project or a picture what is in it, so that one that is still the same is not fetched again.
// Serve the result with: python3 -m http.server -d target/site

import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { scripts } from './scripts.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const out = `${root}target/site`;
const build =
  process.argv.slice(2).find((a) => !a.startsWith('--')) || execFileSync('git', ['rev-parse', '--short', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim();
const v = `?v=${build}`;
const TEXT = new TextDecoder('utf-8', { fatal: true });
/** The files that name others. */
const NAMES = /\.(js|css|html|json)$/;

/** The name of a file of the page as the page asks for it. */
const stamped = (from, f) => `${f}${NAMES.test(f) ? v : `?v=${createHash('sha256').update(readFileSync(`${root}${from}/${f}`)).digest('hex').slice(0, 12)}`}`;

/** A script without the lines that are only a comment, which are a fifth of what the scripts weigh on the way. They stay as empty lines, so that an
 * error names the line it has in our files. */
const light = (script) => script.replace(/^[ \t]*\/\*\*[^]*?\*\/[ \t]*$/gm, (all) => all.replace(/[^\n]+/g, '')).replace(/^[ \t]*\/\/.*$/gm, '');

/**
 * Copies an app's page, scripts and module, each reference to a sibling file stamped with the build.
 */
function app(from, to, files) {
  mkdirSync(`${out}/${to}`, { recursive: true });
  const named = new Set();
  for (const f of readdirSync(`${root}${from}`).filter(files)) {
    const src = `${root}${from}/${f}`;
    if (!NAMES.test(f)) {
      cpSync(src, `${out}/${to}/${f}`);
      continue;
    }
    let text = TEXT.decode(readFileSync(src)); // throws at what is no text: a picture went through here and came out broken (2026-12-27)
    text = text.replace(/(['"])(\.\/[\w-]+\.(?:js|wasm|json|mies))\1/g, (_, quote, file) => {
      named.add(file.slice(2));
      return existsSync(`${root}${from}/${file}`) ? `${quote}./${stamped(from, file.slice(2))}${quote}` : _;
    });
    if (f.endsWith('.js')) text = light(text);
    if (f.endsWith('.html')) {
      text = text.replace(/src="([\w-]+\.js)"/g, `src="$1${v}"`).replace(/href="([\w-]+\.css)"/g, `href="$1${v}"`).replace('<html', `<html data-build="${build}"`);
    }
    writeFileSync(`${out}/${to}/${f}`, text);
  }
  const missing = [...named].filter((f) => !existsSync(`${out}/${to}/${f}`));
  if (missing.length) throw new Error(`the page names files the site leaves out: ${missing.join(', ')}`);
  return [...named];
}

rmSync(out, { recursive: true, force: true });
const named = app('apps/pad', '.', (f) => /\.(js|css|html|wasm|mies|webp)$|-steps\.json$/.test(f));

// The page can be installed as a program, and then a `.mies` file opens in it with a double click (O11), in the window that is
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
// What the page needs is named at its head: a browser finds the scripts only as it reads those that import them, five deep, and the
// module after all of them. Named here they come at once.
const needs = scripts((f) => readFileSync(`${root}apps/pad/${f}`, 'utf8'), 'app.js');
const first = needs.map((f) => `<link rel="modulepreload" href="${f}${v}">`);
first.push(`<link rel="preload" as="fetch" crossorigin href="${stamped('apps/pad', 'drafting.wasm')}">`);
const entry = page.replace(mark[0], `${mark[0]}\n<link rel="manifest" href="./ludwig.webmanifest${v}">`).replace('</head>', `${first.join('\n')}\n</head>`);
writeFileSync(`${out}/index.html`, entry);

// What the browser keeps of it for the next visit, and for one without a network.
const styles = [...entry.matchAll(/href="([\w-]+\.css\?[^"]*)"/g)].map(([, f]) => f);
const files = [...needs.map((f) => `${f}${v}`), ...styles, ...named.filter((f) => f.endsWith('.wasm')).map((f) => stamped('apps/pad', f))];
const filled = readFileSync(`${root}tools/keep.js`, 'utf8').replace("BUILD = ''", `BUILD = '${build}'`).replace('FILES = []', `FILES = ${JSON.stringify(files)}`);
if (!filled.includes(`'${build}'`) || filled.includes('FILES = []')) throw new Error('tools/keep.js has no place for the build and its files');
writeFileSync(`${out}/keep.js`, filled);

// Earlier addresses lead to the same place.
for (const at of ['pad', 'ludwig']) {
  mkdirSync(`${out}/${at}`, { recursive: true });
  writeFileSync(
    `${out}/${at}/index.html`,
    `<!DOCTYPE html><meta charset="utf-8"><title>Ludwig</title><script>location.replace('../')</script>
<noscript><meta http-equiv="refresh" content="0; url=../"></noscript>\n`,
  );
}
console.log(`target/site: Ludwig, build ${build}`);
