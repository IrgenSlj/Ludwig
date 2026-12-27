// Builds the public test site into target/site: Ludwig, opening in 2D.
// Run tools/pad.sh first.
//   node tools/site.mjs [build]       build defaults to the short commit id
//   node tools/site.mjs --trial       a trial, for a folder of its own beside the site: another name, and what it keeps kept apart
// Every file a page loads carries ?v=<build>, so a device never mixes files of two builds from its cache.
// Serve the result with: python3 -m http.server -d target/site

import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { scripts } from './scripts.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const out = `${root}target/site`;
const TRIAL = process.argv.includes('--trial');
const name = TRIAL ? 'Ludwig Trial' : 'Ludwig';
const build =
  process.argv.slice(2).find((a) => !a.startsWith('--')) || execFileSync('git', ['rev-parse', '--short', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim();
const v = `?v=${build}`;
const TEXT = new TextDecoder('utf-8', { fatal: true });

/**
 * Copies an app's page, scripts and module, each reference to a sibling file stamped with the build.
 */
function app(from, to, files) {
  mkdirSync(`${out}/${to}`, { recursive: true });
  const named = new Set();
  for (const f of readdirSync(`${root}${from}`).filter(files)) {
    const src = `${root}${from}/${f}`;
    if (!/\.(js|css|html|json)$/.test(f)) {
      cpSync(src, `${out}/${to}/${f}`);
      continue;
    }
    let text = TEXT.decode(readFileSync(src)); // throws at what is no text: a picture went through here and came out broken (2026-12-27)
    text = text.replace(/(['"])(\.\/[\w-]+\.(?:js|wasm|json|mies))\1/g, (_, quote, file) => {
      named.add(file.slice(2));
      return `${quote}${file}${v}${quote}`;
    });
    if (f.endsWith('.html')) {
      text = text.replace(/src="([\w-]+\.js)"/g, `src="$1${v}"`).replace(/href="([\w-]+\.css)"/g, `href="$1${v}"`).replace('<html', `<html data-build="${build}"`);
    }
    writeFileSync(`${out}/${to}/${f}`, text);
  }
  const missing = [...named].filter((f) => !existsSync(`${out}/${to}/${f}`));
  if (missing.length) throw new Error(`the page names files the site leaves out: ${missing.join(', ')}`);
}

rmSync(out, { recursive: true, force: true });
app('apps/pad', '.', (f) => /\.(js|css|html|wasm|mies|webp)$|-steps\.json$/.test(f));

// The page can be installed as a program, and then a `.mies` file opens in it with a double click (PLAN O11), in the window that is
// open. Only the site says so: a page opened by `ludwig draft open` belongs to one file.
const page = readFileSync(`${out}/index.html`, 'utf8');
const mark = page.match(/<link rel="icon" href="data:image\/svg\+xml,([^"]*)">/);
if (!mark) throw new Error('the page has no mark to install it with');
writeFileSync(`${out}/mark.svg`, decodeURIComponent(mark[1]));
const program = {
  id: './',
  name,
  start_url: './',
  scope: './',
  display: 'standalone',
  background_color: '#F6F5F1',
  theme_color: '#F6F5F1',
  icons: [{ src: `./mark.svg${v}`, sizes: 'any', type: 'image/svg+xml' }],
  ...(TRIAL ? {} : { file_handlers: [{ action: './', accept: { 'application/x-mies': ['.mies'] } }] }), // the files stay the site's
  launch_handler: { client_mode: 'focus-existing' },
};
writeFileSync(`${out}/ludwig.webmanifest`, JSON.stringify(program));
// What the page needs is named at its head: a browser finds the scripts only as it reads those that import them, five deep, and the
// module after all of them. Named here they come at once.
const first = scripts((f) => readFileSync(`${root}apps/pad/${f}`, 'utf8'), 'app.js').map((f) => `<link rel="modulepreload" href="${f}${v}">`);
first.push(`<link rel="preload" as="fetch" crossorigin href="drafting.wasm${v}">`);
let entry = page.replace(mark[0], `${mark[0]}\n<link rel="manifest" href="./ludwig.webmanifest${v}">`).replace('</head>', `${first.join('\n')}\n</head>`);
if (TRIAL) {
  // `apps/pad/own.js` reads the first; search engines the last.
  entry = entry.replace('<html', '<html data-apart="trial"').replace('<title>Ludwig</title>', `<title>${name}</title>\n<meta name="robots" content="noindex">`);
  if (!entry.includes('data-apart') || !entry.includes(name)) throw new Error('the trial does not say that it is one');
}
writeFileSync(`${out}/index.html`, entry);

// Earlier addresses lead to the same place.
for (const at of TRIAL ? [] : ['pad', 'ludwig']) {
  mkdirSync(`${out}/${at}`, { recursive: true });
  writeFileSync(
    `${out}/${at}/index.html`,
    `<!DOCTYPE html><meta charset="utf-8"><title>Ludwig</title><script>location.replace('../')</script>
<noscript><meta http-equiv="refresh" content="0; url=../"></noscript>\n`,
  );
}
console.log(`target/site: ${name}, build ${build}`);
