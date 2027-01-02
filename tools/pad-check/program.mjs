// The whole of it together: the program opens a drawing in a window, and an agent works on it beside a person. Every other
// part plays one of the three; here the program, the page and the agent's own messages are real. What the two cannot do in
// one another's place shows only here: the page's module once read no DXF file, and no check knew (2026-12-24).

import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { launch } from '../browser.mjs';
import { check } from './common.mjs';
import { on, ready, until, wait } from './page.mjs';

const root = new URL('../../', import.meta.url).pathname;
const PROGRAM = process.env.LUDWIG ?? join(root, 'target/debug/ludwig');
if (!process.env.LUDWIG) {
  // Keep serving the other browsers while the command line builds.
  const build = spawn('cargo', ['build', '-q', '--locked', '-p', 'ludwig-cli'], { cwd: root, stdio: 'inherit' });
  const [status] = await once(build, 'close');
  if (status !== 0) throw new Error('program: the command line did not build');
}

const folder = mkdtempSync(join(tmpdir(), 'ludwig-program-'));
const drawing = join(folder, 'Küche 2.mies');
// A home of its own: the check neither reads nor writes the settings of who runs it.
const env = { ...process.env, HOME: folder, XDG_CONFIG_HOME: '' };
check(spawnSync(PROGRAM, ['draft', 'new', drawing], { env }).status === 0, 'program: a new drawing');
const program = spawn(PROGRAM, ['draft', 'open', drawing, '--page', join(root, 'apps/pad'), '--until', 'stdin-closes'], {
  env, stdio: ['pipe', 'ignore', 'pipe'],
});
const said = await new Promise((told, fail) => {
  createInterface({ input: program.stderr }).once('line', told);
  program.once('exit', (code) => fail(new Error(`the program ended with ${code}`)));
});
const link = said.replace(/^drawing: /, '');
const [address, token] = [new URL(link).origin, link.split('#')[1]];

let session;
/** What an agent sends, and the program's answer to it. */
const message = async (method, params, id = 1) => {
  const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json', ...(session && { 'Mcp-Session-Id': session }) };
  const got = await fetch(`${address}/mcp`, { method: 'POST', headers, body: JSON.stringify({ jsonrpc: '2.0', id, method, params }) });
  session = got.headers.get('mcp-session-id') ?? session;
  return got.status === 202 ? null : (await got.json()).result;
};
/** Calls a tool: what it says, or the refusal. */
const call = async (name, args) => {
  const { structuredContent, content, isError } = await message('tools/call', { name, arguments: args });
  return isError ? { refused: JSON.parse(content[0].text) } : structuredContent;
};
const inspect = (args) => call('inspect', { what: 'items', ...args });
const draw = async (sheet, row, args) => {
  const { revision } = await inspect({ sheet });
  return call('draw', { revision, sheet, row, args });
};

const [browser, other] = [launch(), launch()];
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(link);
  await ready(tab);
  // Read once the page has painted: before that the pad has the new state and the window still shows the old one.
  const window_ = async () => {
    for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame);
    const { sheet, sheets, ai } = window.pad.pad.chrome();
    const at = document.querySelector('#agent-at');
    return { on: sheets.find((s) => s.id === sheet).name, tab: ai.tab, yes: !!document.querySelector('#agent .proposal .yes'), at: at.hidden ? null : at.textContent };
  };
  const press = (selector) => on(tab, (selector) => document.querySelector(selector).click(), selector);
  const seen = await until(tab, window_, (w) => w.tab === 'mcp', 'program: its page is open to agents');
  await message('initialize', { protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'check', version: '1' } });
  await message('notifications/initialized', undefined, undefined);
  const first = await inspect({});
  check(first.revision !== undefined && !first.refused, `program: the agent reads the drawing: ${JSON.stringify(first).slice(0, 200)}`);

  /** The agent draws a step, the person says yes in the window, and the agent hears it. */
  const agreed = async (sheet, row, args, what) => {
    const saved = draw(sheet, row, args);
    await until(tab, window_, (w) => w.yes, `program: ${what} waits for a yes`);
    await press('#agent .proposal .yes');
    const { revision, refused } = await saved;
    check(revision !== undefined, `program: ${what} is saved: ${JSON.stringify(refused)}`);
  };
  const id = async (name) => (await call('inspect', { what: 'sheets' })).record.rows.find((s) => s.name === name)?.id;

  // A DXF file goes in as a figure. The window stays where it is as the agent opens one, until the person asks to go along (V463).
  const file = readFileSync(join(root, 'crates/book/tests/golden/figure.dxf'), 'utf8');
  await agreed(first.sheet, 'import_dxf', { dxf: file, name: 'Survey', unit: 'mm' }, 'a DXF file');
  await agreed(first.sheet, 'new_figure', { name: 'Plan' }, 'a new figure');
  const [survey, plan] = [await id('Survey'), await id('Plan')];
  check(survey && plan, `program: both are in the drawing: ${survey}, ${plan}`);
  check((await on(tab, window_)).on === seen.on, 'program: the window is where it was');
  await inspect({ sheet: survey });
  await until(tab, window_, (w) => w.on === seen.on && w.at === 'The agent is on Survey', 'program: it stays, and says which sheet the agent opened');
  await press('#agent-at');
  await until(tab, window_, (w) => w.on === 'Survey' && !w.at, 'program: one press goes along');
  await inspect({ sheet: plan });
  await until(tab, window_, (w) => w.on === 'Plan' && !w.at, 'program: and to the next');

  // The person moves the view: the window stays, says where the agent is, and one press takes it there.
  await tab.mouse('mouseWheel', 600, 400, { deltaX: 0, deltaY: 60 });
  await inspect({ sheet: survey });
  await until(tab, window_, (w) => w.on === 'Plan' && w.at === 'The agent is on Survey', 'program: the hand on the drawing keeps the window');
  await press('#agent-at');
  await until(tab, window_, (w) => w.on === 'Survey' && !w.at, 'program: one press goes there');
  await inspect({ sheet: plan });
  await until(tab, window_, (w) => w.on === 'Plan', 'program: and along again from then on');

  // The agent has the window show four views, and works in the one that shows its sheet. They wait for no hand, but while the person
  // is in the middle of a line, and come when it ends.
  const views = () => window.pad.windows.parts.map((p) => window.pad.windows.name(p)).join();
  const four = await call('views', { shape: 'four', show: [plan, 'Perspective', survey, 'Top'] });
  check(four.shape === 'four' && !four.note, `program: the agent sets the views: ${JSON.stringify(four)}`);
  await until(tab, views, (v) => v === 'Plan,Perspective,Survey,Top', 'program: the window shows the four it named');
  await inspect({ sheet: survey });
  await until(tab, window_, (w) => w.on === 'Survey' && !w.at, 'program: it works in the part that shows its sheet');
  check((await on(tab, views)) === 'Plan,Perspective,Survey,Top', 'program: and no two parts swap places');
  await tab.mouse('mouseWheel', 300, 600, { deltaX: 0, deltaY: 60 });
  await on(tab, () => window.pad.pad.chrome().current === 'line' || window.pad.send({ do: 'pick', tool: 'line' })); // a second pick puts it down
  await tab.click(300, 600);
  const waits = await call('views', { show: ['Top'] });
  check(waits.note && waits.shape === 'four', `program: its views wait for the end of the line: ${JSON.stringify(waits)}`);
  await until(tab, window_, (w) => w.at === 'The agent chose other views', 'program: and the window says so');
  await on(tab, () => window.pad.send({ do: 'cancel' }));
  await on(tab, () => window.pad.send({ do: 'cancel' }));
  await until(tab, views, (v) => v === 'Top', 'program: and come when it has ended');
  const answer3d = await message('tools/call', { name: 'views', arguments: { picture: 'Top', size: [400, 300] } });
  const image = answer3d.content.find((c) => c.type === 'image');
  check(image?.mimeType === 'image/png' && atob(image.data).startsWith('\x89PNG') && !JSON.stringify(answer3d.structuredContent).includes('picture'), `program: the agent gets a picture of a view as a picture: ${JSON.stringify(answer3d).slice(0, 200)}`);
  const flat = await message('tools/call', { name: 'views', arguments: { picture: survey, size: [400, 300], within: [0, 0, 3000, 2000] } });
  const seen2d = flat.content.find((c) => c.type === 'image');
  check(seen2d?.mimeType === 'image/jpeg' && atob(seen2d.data).startsWith('\xff\xd8'), `program: and of a drawing, part of it: ${JSON.stringify(flat).slice(0, 200)}`);
  check((await call('views', { show: ['Left'] })).refused?.code === 'no_view', 'program: a view there is none of is refused by name');
  await call('views', { show: [plan] });
  await until(tab, window_, (w) => w.on === 'Plan' && !w.at, 'program: and one drawing again');

  // The person's own key says which steps wait, over what the program was started with.
  const ask = (text) => on(tab, (text) => [...document.querySelectorAll('#agent .ask button')].find((b) => b.textContent === text).click(), text);
  const pressed = () => document.querySelector('#agent .ask [aria-pressed=true]').textContent;
  check((await on(tab, pressed)) === 'Ask each time', 'program: it asks each time until the person says otherwise');
  await ask('Never ask');
  await until(tab, pressed, (text) => text === 'Never ask', 'program: the key is pressed');
  await opening((row, args) => draw(plan, row, args));
  const drawn = await draw(plan, 'line', { refs: [[0, 0], [3000, 0]] });
  check(drawn.revision > 0, `program: with Never ask a step is drawn at once: ${JSON.stringify(drawn)}`);
  // With the time of now, though no hand moved.
  const stamped = () => Math.max(...JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).map((i) => i.meta.at_ms));
  const one = await on(tab, stamped);
  await wait(900);
  const later = await draw(plan, 'line', { refs: [[0, 500], [3000, 500]] });
  const two = await on(tab, stamped);
  check(two - one >= 900, `program: and stamped with its own time: ${two - one} ms after the one before`);
  await draw(plan, 'delete', { items: [later.made[0].id] });
  const gone = await draw(plan, 'delete', { items: [drawn.made[0].id] });
  check(gone.revision > 0, `program: and so is a deletion, which one Undo brings back: ${JSON.stringify(gone)}`);
  await ask('Ask each time');
  await until(tab, pressed, (text) => text === 'Ask each time', 'program: and back');

  // Another browser, which was never there, looks at the drawing: what lies far from zero is in sight, and fills the window.
  const [low, high] = [[3000000, 3300000], [3020000, 3315000]];
  const fresh = await other.tab();
  await fresh.size(1200, 800);
  await agreed(plan, 'polyline', { closed: true, refs: [low, [high[0], low[1]], high, [low[0], high[1]]] }, 'a plan far from zero');
  await fresh.open(link);
  await ready(fresh);
  await until(fresh, window_, (w) => w.on === 'Plan', 'program: a window opens on the sheet on top');
  const called = await on(fresh, () => [document.title, window.pad.chrome.file.called].join());
  check(called === 'Küche 2 · Ludwig,Küche 2', `program: the tab and what goes out are called as the file: ${called}`);
  const [[left, bottom], [right, top]] = await on(fresh, (...points) => {
    const [a, b, c, d, e, f] = window.pad.pad.view();
    return points.map(([x, y]) => [a * x + c * y + e, b * x + d * y + f]);
  }, low, high);
  const share = Math.max((right - left) / 1200, (bottom - top) / 800);
  check(left >= 0 && right <= 1200 && top >= 0 && bottom <= 800 && share > 0.5, `program: all of it is in sight when it opens: ${JSON.stringify({ left, right, top, bottom })}`);

  // The page writes the file a moment after a step. Whoever asks for the drawing before that still gets the step.
  await until(fresh, window_, (w) => w.tab === 'mcp', 'program: the second window listens');
  await wait(600);
  const made = await on(fresh, () => window.pad.send({ do: 'run', id: 'new_sheet' }) && window.pad.pad.chrome().sheet);
  const next = await fetch(`${address}/page/book?page=next`, { headers: { 'X-Ludwig-Session': token } });
  check(Buffer.from(await next.arrayBuffer()).includes(`"${made}"`), 'program: a step just made is handed over with the drawing');

  // Another file, or the house that comes with the page, opens in a window of its own: the drawing stays, in the window and
  // in its file.
  const names = () => spawnSync(PROGRAM, ['draft', 'sheets', drawing], { env, encoding: 'utf8' }).stdout;
  const sheets = () => JSON.parse(window.pad.pad.book()).sheets.map((s) => s.head.name).join();
  await fresh.open('about:blank'); // the same address again would load nothing
  await fresh.open(link);
  await ready(fresh);
  await wait(600);
  const [mine, before] = [await on(fresh, sheets), names()];
  const beside = async (what) => {
    const known = (await other.tabs()).map((t) => t.targetId);
    await what();
    let came;
    for (let i = 0; i < 100 && !came; i++, await wait(50)) came = (await other.tabs()).find((t) => !known.includes(t.targetId));
    if (!came) throw new Error('program: no window of its own opened');
    const tab = await other.tab(came);
    await ready(tab);
    return tab;
  };
  /** A real press: the browser opens a window for nothing less. */
  const tap = async (box, text) => {
    const [x, y] = await on(fresh, (box, text) => {
      const b = [...document.querySelectorAll(`${box} button`)].find((b) => b.textContent === text).getBoundingClientRect();
      return [b.x + b.width / 2, b.y + b.height / 2];
    }, box, text);
    await fresh.click(x, y);
  };
  const given = await beside(async () => {
    await on(fresh, () => {
      const book = JSON.parse(window.pad.pad.book());
      book.sheets = book.sheets.slice(0, 1);
      book.sheets[0].head.name = 'Theirs';
      window.pad.chrome.file.given(new File([JSON.stringify(book)], 'theirs.mies'));
    });
    await until(fresh, () => document.querySelector('#instead.on .title')?.textContent, (t) => t === 'theirs.mies', 'program: it asks first');
    await tap('#instead.on', 'Open');
  });
  await until(given, sheets, (s) => s === 'Theirs', 'program: the file is open there');
  check((await on(given, () => document.title)).startsWith('theirs.mies'), 'program: and the window has its name');
  await on(given, () => window.pad.send({ do: 'run', id: 'new_sheet' }));
  await wait(600);
  const at = await given.run('location.href');
  await given.open('about:blank');
  await given.open(at);
  await ready(given);
  await until(given, sheets, (s) => s.startsWith('Theirs,'), 'program: what is drawn there is kept');
  await given.close(); // a window that lies behind another takes a press only after ten seconds
  const house = await beside(async () => {
    await on(fresh, () => window.pad.chrome.file.key().click());
    await tap('#file', 'Villa VergonModel, plans and sketches');
  });
  await until(house, () => JSON.parse(window.pad.pad.book()).parts?.length, (n) => n >= 349, 'program: the house opens beside the drawing');
  check((await on(fresh, sheets)) === mine && names() === before, `program: the drawing is as it was, here and in its file: ${await on(fresh, sheets)}`);

  // All of it is in the file, and a program that is gone leaves the window saying so.
  for (let i = 0; i < 100 && !(names().includes('Survey') && names().includes('Plan')); i++) await wait(50);
  check(names().includes('Survey') && names().includes('Plan'), `program: the file has both: ${names()}`);
} finally {
  await Promise.all([browser.close(), other.close()]);
  program.removeAllListeners('exit');
  program.stdin.end();
  rmSync(folder, { recursive: true, force: true });
}
for (const error of [...browser.thrown, ...other.thrown]) check(false, `program: the page threw: ${error}`);

/** In the open drawing the same warning has to make it through the solid and drawing modules. */
async function opening(draw) {
  const block = async (name, corners, depth, z) => {
    const outline = (await draw('rectangle', { corners })).made[0].id;
    const made = await draw('extrude', { outline, holes: [], name, depth, origins: [[0, 0, z]] });
    return [outline, made.parts[0].id];
  };
  const [outline, part] = await block('Wall', [[0, 0], [4000, 200]], 3000, 0);
  const [opened, tool] = await block('Window', [[1000, -50], [2000, 250]], 1200, 900);
  const cut = await draw('subtract', { part, with: [tool] });
  check(cut.solids?.[0].volume === 2160000000, 'program: the window is cut');
  const undo = () => draw('undo', {});
  const by = (y) => ({ base: [0, 0], target: [0, y] });
  const shift = (y) => draw('move', { items: [opened], ...by(y) });
  const whole = await draw('move', { parts: [part], ...by(1000) });
  check(whole.solids?.[0].volume === 2160000000 && whole.notes?.length === 1, 'program: a solid takes its opening with it');
  await undo();
  const lost = (row, answer) => {
    const notes = answer.notes ?? [];
    check(notes.length === 1 && ['Wall', 'Window', 'no longer touches'].every((s) => notes[0].includes(s)),
      `program: ${row} names the lost contact once, got ${JSON.stringify(notes)}`);
    check(Buffer.byteLength(JSON.stringify(answer)) < 20000, 'program: a short answer');
  };
  for (const [row, args] of [
    ['extrude', { part, depth: 800 }],
    ['stretch', { corners: [[3900, -10], [4100, 210]], base: [4000, 0], target: [800, 0] }],
    ['move_edge', { edges: [{ item: outline, span: 1 }], by: -3200 }],
  ]) {
    lost(row, await draw(row, args));
    await undo();
  }
  // The wall's outline alone takes its window along (V358); the window alone leaves the wall.
  const along = await draw('move', { items: [outline], ...by(1000) });
  check(along.solids?.[0].volume === 2160000000 && along.notes?.join() === 'takes along Window', `program: the outline takes the window along: ${JSON.stringify(along.notes)}`);
  await undo();
  const moved = await shift(1000);
  check(moved.solids?.[0].volume === 2400000000, 'program: a window moved by itself leaves the wall whole');
  lost('move', moved);
  check(!(await shift(10)).notes && !(await shift(-1010)).notes, 'program: no repeat and none on return');
  lost('undo', await undo());
  // Leave the plan empty for the opening view check.
  for (let i = 0; i < 7; i++) check((await undo()).drawn, 'program: undo the test wall');
}
