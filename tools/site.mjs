// Builds the public test site into target/site: a landing page, Ludwig, Ludwig Pad and Ludwig's 2D tools in the pad. Run tools/pad.sh and
// tools/web.sh first.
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
app('apps/pad', 'pad', (f) => /\.(js|html|wasm)$/.test(f));
// Ludwig with its engine in the page, on the test kernel.
app('apps/web', 'ludwig', (f) => /^(index\.html|engine(?:-worker)?\.js|ludwig\.wasm)$/.test(f), ` data-engine="ludwig.wasm${v}"`);

// The landing page: the badge on the left with the name to its right, then one key per program.
const icon = readFileSync(`${root}apps/pad/index.html`, 'utf8').match(/<link rel="icon"[^>]*>/)[0];
const badge = decodeURIComponent(icon.match(/href="data:image\/svg\+xml,([^"]*)"/)[1]);
writeFileSync(
  `${out}/index.html`,
  `<!DOCTYPE html>
<html lang="en" data-build="${build}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Ludwig · test build</title>
${icon}
<style>
body{margin:0;min-height:100vh;display:grid;place-content:center;gap:28px;background:#F4F0E8;color:#1C1B19;
font:16px/1.4 ui-sans-serif,system-ui,sans-serif}
h1{display:flex;align-items:center;gap:16px;margin:0;font-weight:600;font-size:40px;letter-spacing:.01em}
h1 svg{width:56px;height:56px}
nav{display:flex;flex-direction:column;gap:12px}
a{display:block;padding:14px 20px;border:2.5px solid #1C1B19;border-radius:28px;color:inherit;text-decoration:none;
background:#fff}
a:hover,a:focus-visible{background:#EFE6D4}
a b{display:block}
p{margin:0;font-size:13px;color:#6B665E}
</style>
</head>
<body>
<h1>${badge}Ludwig</h1>
<nav>
<a href="ludwig/"><b>Ludwig</b>Model a frame and edit it; runs on the test kernel</a>
<a href="pad/"><b>Ludwig Pad</b>Sketch, trace and draw with instruments</a>
<a href="pad/?tools=drafting"><b>Ludwig 2D</b>Exact drafting, snaps and transforms in the pad</a>
</nav>
<p>Test build ${build}. Not ready: things change with every push and may break. Your sketches stay in this browser.</p>
</body>
</html>
`,
);
console.log(`target/site: build ${build}`);
