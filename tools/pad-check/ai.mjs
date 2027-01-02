// The AI window (T5): its key and tabs, and what the page asks for. With No AI that is nothing.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const TOKEN = '0123456789abcdef0123456789abcdef';
let book = '';
const waiting = [];
const talks = [];
const offering = []; // the page's questions for answers to press
let stops = 0;
let saved = null; // the file as the page wrote it last
const json = (a, body) => a.writeHead(200).end(JSON.stringify(body));
/** A program on this computer that opened the page: it gives the drawing, takes it back, and has no question. */
const host = (name, q, a) => {
  if (name === 'page/book') {
    const sent = [];
    q.on('data', (part) => sent.push(part)).on('end', () => (q.method === 'POST' && (saved = Buffer.concat(sent)), a.writeHead(200).end(q.method === 'GET' ? book : '{}')));
    return true;
  }
  if (name === 'page/next') return waiting.push(a), true;
  if (name === 'page/models') return json(a, { models: ['small', 'large'] }), true;
  if (name === 'page/stop') return stops++, json(a, {}), true;
  if (name === 'page/choices') return offering.push(a), true;
  if (name !== 'page/chat') return false;
  let body = '';
  q.on('data', (part) => (body += part)).on('end', () => talks.push({ ...JSON.parse(body), a }));
  return true;
};
const { url, browser, asked, close } = await served(host);
const look = () => {
  const [p, key, line] = ['#agent', '#ai-key', '#line-key'].map((q) => document.querySelector(q));
  const box = (el) => (({ left, right, top, bottom, width }) => ({ left, right, top, bottom, width }))(el.getBoundingClientRect());
  const tabs = [...p.querySelectorAll('[aria-label="What may answer"] button')];
  return {
    shown: getComputedStyle(p).display !== 'none', key: !key.hidden && box(key), line: box(line), at: box(p), wide: innerWidth, high: innerHeight,
    tabs: tabs.map((b) => b.textContent).join(), tab: p.querySelector('.name').textContent.split(' · ')[0],
    on: tabs.find((b) => b.ariaPressed === 'true')?.textContent, asks: p.querySelector('[aria-label="When the agent asks you"]')?.textContent, field: p.querySelector('textarea').placeholder,
    says: p.querySelector('.note')?.textContent ?? '', waits: key.classList.contains('waits'),
  };
};
const press = (tab) => on(tab, () => document.querySelector('#ai-key').click());
/** What may answer: the name in the head shows the choices. */
const choose = (tab, name) => on(tab, (name) => {
  if (document.querySelector('#agent .who').hidden) document.querySelector('#agent .name').click();
  [...document.querySelectorAll('#agent .who button')].find((b) => b.textContent === name).click();
}, name);
const apart = (a, b) => a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
const shoot = async (tab, name) => {
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  let got = await until(tab, look, (g) => g.key, 'its key is there');
  check(!got.shown && got.key.bottom <= got.line.top && Math.abs(got.key.right - got.line.right) < 1, 'closed at first, its key over the line\'s');

  // What the page loads of itself after its start comes first; then every request counts.
  const loaded = () => ['analysis.wasm', 'files.wasm'].every((own) => asked.some((name) => name.endsWith(own)));
  for (let n = -1, i = 0; i < 80 && (n !== asked.length || !loaded()); i++, await wait(700)) n = asked.length;
  check(loaded(), `its own modules are loaded: ${asked}`);
  const before = asked.length;
  await press(tab);
  got = await until(tab, look, (g) => g.shown && g.tab, 'the key opens it');
  check(got.tabs === 'Local model,MCP,No AI' && got.tab === 'No AI' && got.on === 'No AI', `with No AI on: ${got.tabs}, ${got.tab}`);
  check(got.asks === 'Ask each timeAsk when it mattersNever ask' && got.field === 'Choose a model first', `it asks for a model: ${got.asks}, ${got.field}`);
  got = await until(tab, look, (g) => g.at.width === 483, 'open it is two thirds wide (V620)');
  check(got.at.top >= 64 && Math.abs(got.at.bottom - got.key.bottom) < 1, `a line beside its key, and open upwards from it: ${got.at.top} to ${got.at.bottom}`);
  check(apart(got.at, got.key) && apart(got.at, got.line), 'the keys stay free');
  await shoot(tab, 'none');
  await on(tab, () => window.pad.send({ do: 'line', open: true }));
  const line = await until(tab, () => document.querySelector('#line').getBoundingClientRect().top, Boolean, 'the line is open');
  got = await until(tab, look, (g) => g.at.bottom <= line, 'it makes room for the line');
  check(got.shown && got.at.bottom <= line, `it ends over the line: ${got.at.bottom}, ${line}`);
  await wait(1500);
  await press(tab);
  await until(tab, look, (g) => !g.shown, 'the key shuts it');
  check(asked.length === before, `with No AI nothing is asked: ${asked.slice(before)}`);

  await press(tab);
  await choose(tab, 'MCP');
  got = await until(tab, look, (g) => g.tab === 'MCP', 'the tab of a program');
  check(/^No program is connected/.test(got.says), `it says that none is there: ${got.says}`);
  await choose(tab, 'Local model');
  await until(tab, look, (g) => g.tab === 'Local model', 'the tab of a model');
  await wait(500);
  check(asked.length === before, `a page nobody serves a program from asks nothing either: ${asked.slice(before)}`);

  // On a phone: the whole width, and both keys to be pressed.
  await tab.size(390, 780);
  await wait(300);
  got = await on(tab, look);
  check(got.at.left <= 12 && got.key.left - got.at.right <= 12, `a phone's whole width beside the keys: ${got.at.left} to ${got.at.right} of ${got.wide}`);
  check(apart(got.key, got.line) && apart(got.at, got.key) && apart(got.at, got.line), 'its keys stay free there too');
  await shoot(tab, 'phone');

  // Where the agent is while the window stays on another sheet: under the view's name and over the AI window, at every size.
  await on(tab, () => {
    const { pad, send } = window.pad;
    send({ do: 'ai', tab: 'mcp' });
    send({ do: 'new_figure', name: 'The ground floor with its garden and the street before it' });
    const { sheets, sheet } = pad.chrome();
    pad.answer(JSON.stringify({ ask: 'read', known: null, on: sheet }));
    send({ do: 'select', sheet: sheets.find((s) => s.id !== sheet).id });
  });
  const where = () => {
    const box = (q) => (({ left, right, top, bottom }) => ({ left, right, top, bottom }))(document.querySelector(q).getBoundingClientRect());
    return { says: document.querySelector('#agent-at').textContent, at: box('#agent-at'), name: box('.view-key'), window: box('#agent'), rail: box('#rail'), wide: innerWidth };
  };
  for (const [name, w, h] of [['phone', 390, 844], ['tablet', 912, 1368], ['mac', 1440, 900]]) {
    await tab.size(w, h);
    const g = await until(tab, where, (g) => g.wide === w && g.at.right > 0, `where the agent is, on a ${name}`);
    check(g.says.startsWith('The agent is on The ground floor'), `it names the sheet: ${g.says}`);
    check(apart(g.at, g.name) && apart(g.at, g.window) && g.at.left > g.rail.right && g.at.right <= w, `and covers nothing on a ${name}: ${JSON.stringify(g)}`);
    await shoot(tab, `at-${name}`);
  }
  await choose(tab, 'No AI');
  await until(tab, () => document.querySelector('#agent-at').hidden, (gone) => gone, 'with No AI nobody is anywhere');
  await tab.size(1200, 800);

  // Opened by a program: the link stands from the start, stops with No AI and comes back with MCP.
  book = await on(tab, () => window.pad.pad.book());
  const other = await browser.tab();
  await other.size(1200, 800);
  // Another name for this computer: a page of its own, where no tab was chosen yet.
  await other.open(`${url().replace('127.0.0.1', 'localhost')}#${TOKEN}`);
  await ready(other);
  const next = () => asked.filter((n) => n === 'page/next').length;
  const patient = async (n) => { for (let i = 0; i < 100 && next() < n; i++) await wait(20); };
  await patient(1);
  check(next() === 1, 'its page asks the program for a question');
  waiting.shift()?.writeHead(204).end();
  await patient(2);
  got = await on(other, look);
  if (!got.shown) await press(other);
  got = await until(other, look, (g) => g.shown && g.tab === 'MCP' && /^No program is connected yet/.test(g.says), 'and says that none has asked yet');
  await shoot(other, 'program');
  const dropped = new Promise((r) => waiting[0].on('close', () => r(true)));
  await choose(other, 'No AI');
  check(await Promise.race([dropped, wait(3000)]), 'No AI drops the request that waits');
  await wait(1000);
  check(next() === 2, `and none follows: ${next()}`);
  await choose(other, 'MCP');
  await patient(3);
  check(next() === 3, 'MCP asks again');

  // What a program draws is tried as solids before it is kept: its first step waits for the 3D module.
  check(!asked.includes('solid.wasm'), 'no 3D module before a program draws');
  waiting.at(-1).writeHead(200).end(JSON.stringify({ id: 1, question: JSON.stringify({ ask: 'propose' }) }));
  await patient(4);
  check(asked.includes('solid.wasm') && asked.indexOf('solid.wasm') < asked.lastIndexOf('page/next'), 'its first step is answered when that is here');

  // What the program does, as a line of the talk, and the pace the person chooses for it (V510).
  const signs = () => {
    const p = document.querySelector('#agent');
    const pace = [...p.querySelectorAll('[aria-label="How the agent works with you"] button')];
    return { says: p.querySelector('.talk > [role=status]:not([hidden])')?.textContent ?? '', pace: pace.find((b) => b.ariaPressed === 'true')?.textContent };
  };
  const reads = () => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'read', program: { name: 'Helper' } }))).pace ?? 'fast';
  check((await on(other, signs)).pace === 'Fast' && (await on(other, reads)) === 'fast', 'a program is as fast as it can be at first');
  await until(other, signs, (g) => g.says === 'Helper looked at the drawing', 'what it did stands in the talk');
  await on(other, () => [...document.querySelectorAll('#agent button')].find((b) => b.textContent === 'Together').click());
  await until(other, signs, (g) => g.pace === 'Together', 'Together is a press');
  check((await on(other, reads)) === 'together', 'and the program is told');
  await shoot(other, 'together');
  const begun = () => {
    window.pad.send({ do: 'typed', text: 'line' });
    window.pad.send({ do: 'typed', text: '0,0' });
  };
  const hand = () => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'hand', program: { name: 'Helper' } }))).waiting;
  check(!(await on(other, hand)), 'a free hand holds no step back');
  await on(other, begun);
  check(await on(other, hand), 'a line begun does');
  await until(other, signs, (g) => g.says === 'Helper has a step ready for when your hand is free', 'and the talk says so');
  await on(other, () => window.pad.send({ do: 'cancel' }));
  await until(other, hand, (h) => !h, 'with the line away it goes on');
  const clock = () => import('./goeson.js').then(({ GoesOn }) => {
    let now = 0;
    const line = new GoesOn(() => now);
    const at = (s, program) => (now = s * 1000, program === undefined ? line.says() : line.hears(program), line.el.hidden ? '' : line.el.textContent);
    const one = { name: 'Helper', waits: false, did: 'proposed', n: 1 };
    return [at(0, null), at(5, one), at(14), at(16), at(125), at(126, { ...one, n: 2 }), at(127, { ...one, n: 2, waits: true }), at(128, { ...one, n: 2 }), at(500)];
  });
  const told = await on(other, clock);
  check(told.join('|') === '|Helper sent a step|Helper sent a step|Helper sent a step · 11 s ago|Helper sent a step · 2 min ago|Helper sent a step||Helper sent a step|', `after ten seconds it says how long ago, and ends: ${told.join('|')}`);

  // The chat with a model on this computer.
  const talk = () => {
    const p = document.querySelector('#agent');
    return {
      models: [...p.querySelectorAll('option')].map((o) => o.value).join(), model: p.querySelector('select')?.value, key: p.querySelector('.say').title,
      works: !p.querySelector('.waits').hidden, said: [...p.querySelectorAll('.log > *')].map((l) => `${l.className}: ${(l.querySelector('summary') ?? l).textContent}`), caret: document.activeElement?.tagName, yes: !!p.querySelector('.proposal .yes'),
    };
  };
  await choose(other, 'Local model');
  await until(other, talk, (t) => t.models === 'small,large' && t.key === 'Send', 'the models on this computer');
  await on(other, () => {
    const s = document.querySelector('#agent select');
    s.value = 'large';
    s.dispatchEvent(new Event('change'));
    document.querySelector('#agent textarea').focus();
  });
  await other.type('a wall');
  await until(other, () => window.pad.pad.chrome().prefs.ai.model, (m) => m === 'large', 'the choice is kept');
  const enter = () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  await on(other, enter);
  let t = await until(other, talk, (t) => t.key === 'Stop', 'sent, it can be stopped');
  check(t.said.join() === 'typed: a wall' && t.works, `what was typed stands: ${t.said}`);
  for (let i = 0; i < 100 && !talks.length; i++) await wait(20);
  check(talks[0]?.model === 'large' && talks[0].text === 'a wall' && talks[0].page && !talks[0].before.length, `the program hears it: ${talks[0]?.text}`);
  // Its proposal stands under what was said, and the caret stays.
  await on(other, () => {
    const ask = (q) => JSON.parse(window.pad.answer(JSON.stringify(q)));
    const { session, revision, sheet } = ask({ ask: 'read' });
    ask({ ask: 'propose', at: { session, revision, sheet }, request: { id: 'line', args: { refs: [[0, 0], [60, 40]] } } });
  });
  t = await until(other, talk, (t) => t.yes, 'its proposal stands in the chat');
  check(t.caret === 'TEXTAREA' && (await on(other, look)).tab === 'Local model', `the caret and the tab stay: ${t.caret}`);
  await shoot(other, 'chat');
  await on(other, () => document.querySelector('#agent .proposal .yes').click());
  await until(other, talk, (t) => t.said.length === 2, 'the step stands in the talk');
  json(talks[0].a, { outcome: 'answered', text: 'Drawn <b>.' });
  t = await until(other, talk, (t) => t.key === 'Send', 'its answer comes');
  check(/^step: Done\. Line on /.test(t.said[1]) && t.said[2] === 'said: Drawn <b>.' && !t.works, `after its step, as text: ${t.said}`);
  for (let i = 0; i < 100 && !offering.length; i++) await wait(20);
  await other.type('and');
  await on(other, enter);
  await until(other, talk, (t) => t.key === 'Stop', 'another');
  for (let i = 0; i < 100 && talks.length < 2; i++) await wait(20);
  check(stops === 1, 'who writes on does not wait for the answers to press');
  json(offering[0], { choices: ['Too late', 'And this'] });
  check(JSON.stringify(talks[1]?.before) === '[{"text":"a wall","answer":"Drawn <b>.","read":false}]', `what was said goes along: ${JSON.stringify(talks[1]?.before)}`);
  await on(other, () => document.querySelector('#agent .say').click());
  for (let i = 0; i < 100 && stops < 2; i++) await wait(20);
  check(stops === 2, 'Stop tells the program');
  json(talks[1].a, { outcome: 'cancelled', text: '' });
  t = await until(other, talk, (t) => t.key === 'Send', 'and it ends');
  check(t.said.at(-1) === 'said: Stopped.', `the log says so: ${t.said.at(-1)}`);

  // Each talk has a tab; all of them are in the project's file, and there again when it is opened.
  const shows = () => {
    const p = document.querySelector('#agent');
    const all = (q) => [...p.querySelectorAll(q)].filter((el) => el.checkVisibility()).map((el) => el.textContent);
    return { tabs: all('.tab'), on: all('.tab[aria-selected=true]').join(), said: all('.log > *').length, rows: all('.goes'), marked: all('mark').join(), asks: all('.asks-first').length, name: all('.name').join() };
  };
  const click = (q) => on(other, (q) => document.querySelector(q).click(), q);
  await click('#agent .plus');
  let s = await until(other, shows, (s) => s.on === 'New talk', 'plus begins a new talk');
  check(s.tabs.join() === 'a wall,New talk' && s.said === 0, `beside the first: ${s.tabs}, ${s.said}`);
  await on(other, () => document.querySelector('#agent textarea').focus());
  await other.type('The stairs, wider');
  await on(other, enter);
  for (let i = 0; i < 100 && talks.length < 3; i++) await wait(20);
  check(talks[2]?.before.length === 0, 'it begins with nothing');
  // Its answer goes to it, also while another is open.
  await on(other, () => document.querySelector('#agent .tab').click());
  json(talks[2].a, { outcome: 'answered', text: 'Two steps more.' });
  await until(other, talk, (t) => t.key === 'Send', 'answered meanwhile');
  s = await on(other, shows);
  check(s.on === 'a wall' && s.said === 5, `the open talk stays as it is: ${s.on}, ${s.said}`);
  await shoot(other, 'tabs');
  await click('#agent .talks-key');
  s = await until(other, shows, (s) => s.rows.length === 2 && !s.said, 'the list of all stands in place of the talk');
  check(/^The stairs, wider/.test(s.rows[0]), `the latest first: ${s.rows}`);
  await shoot(other, 'list');
  await other.type('STEPS');
  s = await until(other, shows, (s) => s.marked === 'steps', 'a search marks what it found');
  check(s.rows.join() === 'The stairs, wider“Two steps more.”', `and where: ${s.rows}`);
  await shoot(other, 'search');
  const escape = () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  await on(other, escape);
  await until(other, shows, (s) => s.rows.length === 2, 'Escape empties it');
  await on(other, escape);
  await until(other, shows, (s) => s.said === 5, 'and the next one leaves the list');
  await on(other, () => document.querySelector('#agent .tab').dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  await other.type('Walls');
  await on(other, enter);
  await until(other, shows, (s) => s.on === 'Walls', 'a double press renames it');
  // A model's answers to press: under its talk alone, and what is being typed stays (V529).
  const offers = () => [...document.querySelectorAll('#agent .choices:not([hidden]) button')].map((b) => b.textContent).join('|');
  check(offering.length === 2, `each answer that came to an end asks for some: ${offering.length}`);
  json(offering[1], { choices: ['Make them oak', 'Add a rail'] });
  await wait(300);
  check((await on(other, offers)) === '', `the answers in the other talk, and those too late, are not for this one: ${await on(other, offers)}`);
  await on(other, () => document.querySelectorAll('#agent .tab')[1].click());
  await until(other, offers, (g) => g === 'Make them oak|Add a rail', 'they stand under their talk');
  await shoot(other, 'model-choices');
  await on(other, () => (document.querySelector('#agent textarea').value = 'half a wo'));
  await on(other, () => document.querySelectorAll('#agent .choices button')[1].click());
  await until(other, offers, (g) => g === '', 'a press takes them away');
  for (let i = 0; i < 100 && talks.length < 4; i++) await wait(20);
  check(talks[3]?.text === 'Add a rail' && talks[3].before.length === 1, `and is the person's line: ${talks[3]?.text}`);
  json(talks[3].a, { outcome: 'answered', text: 'A rail stands.' });
  await until(other, shows, (s) => s.said === 4, 'answered');
  check((await on(other, () => document.querySelector('#agent textarea').value)) === 'half a wo', 'what was being typed stays');
  await on(other, () => (document.querySelector('#agent textarea').value = ''));
  await click('#agent .tab');

  const file = () => String(saved ?? '');
  for (let i = 0; i < 200 && !file().includes('"Walls"'); i++) await wait(20);
  check(file().includes('talks.json') && file().includes('Two steps more.'), 'the file of the project has them');
  book = saved;
  const again = await browser.tab();
  await again.size(1200, 800);
  await again.open(`${url().replace('127.0.0.1', 'localhost')}#${TOKEN}`);
  await ready(again);
  s = await until(again, shows, (s) => s.tabs.length === 2, 'opened again, it has its talks');
  check(s.tabs.sort().join() === 'The stairs, wider,Walls' && s.said > 0, `as they were: ${JSON.stringify(s)}`);
  await on(again, () => [...document.querySelectorAll('#agent .tab')].find((b) => b.textContent === 'Walls').click());
  const count = talks.length;
  await until(again, () => !document.querySelector('#agent textarea').disabled, Boolean, 'it can be gone on with');
  await on(again, () => document.querySelector('#agent textarea').focus());
  await again.type('and a door');
  await on(again, enter);
  for (let i = 0; i < 100 && talks.length === count; i++) await wait(20);
  check(talks.at(-1).before.length === 2 && talks.at(-1).before.every((b) => b.read), `what the file told is marked: ${JSON.stringify(talks.at(-1).before)}`);
  json(talks.at(-1).a, { outcome: 'answered', text: 'A door.' });

  // What holds for the project: written in the window, told to an agent that looks, kept in the file.
  const holds = () => ({ sum: document.querySelector('#agent .holds summary').textContent, rules: [...document.querySelectorAll('#agent .rule span')].map((el) => el.textContent), caret: document.activeElement.getAttribute('aria-label') });
  const read = () => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'read' }))).rules;
  check((await on(again, read)) === undefined, 'without a rule an agent is told of none');
  await on(again, () => {
    document.querySelector('#agent .holds').open = true;
    [...document.querySelectorAll('#agent .holds button')].find((b) => b.textContent === 'Add a rule').click();
  });
  for (const rule of ['Posts stand on the grid', 'Steel is white']) {
    await until(again, holds, (r) => r.caret === 'A rule for this project', 'the caret is in a new line');
    await again.type(rule);
    await on(again, enter);
  }
  await on(again, escape);
  let r = await until(again, holds, (r) => r.rules.length === 2 && r.caret === null, 'two rules, and Escape ends it');
  check(r.sum === 'Holds for this project · 2', `it counts them: ${r.sum}`);
  check((await on(again, read))?.join() === 'Posts stand on the grid,Steel is white', 'an agent that looks is told them');
  await shoot(again, 'rules');
  await on(again, () => document.querySelector('#agent [aria-label="Forget “Posts stand on the grid”"]').click());
  await until(again, holds, (r) => r.rules.join() === 'Steel is white', 'the cross forgets one');
  for (let i = 0; i < 200 && !(file().includes('Steel is white') && !file().includes('Posts stand')); i++) await wait(20);
  check(file().includes('rules.json') && !file().includes('Posts stand'), 'the file has what is left');

  // Share asks whether they go along: what one says to an agent is one's own.
  const shared = async (which) => {
    await on(again, () => {
      navigator.canShare = () => true;
      navigator.share = async ({ files }) => (window.shared = new TextDecoder('latin1').decode(await files[0].arrayBuffer()));
      window.shared = null;
      const { file } = window.pad.chrome;
      if (!file.open) file.toggle();
      [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Share').click();
    });
    const key = (which) => ((b) => (b?.click(), Boolean(b)))([...document.querySelectorAll('#file button')].find((b) => b.textContent === which));
    await until(again, key, Boolean, 'Share asks first', which);
    return (await until(again, () => window.shared, Boolean, 'and shares')).includes('talks.json');
  };
  check(!(await shared('Without the talks')) && (await shared('With them')), 'the talks go along only when one says so');

  // One that is deleted is gone from the file too, after a question.
  await on(again, () => document.querySelector('#agent .talks-key').click());
  await on(again, () => document.querySelector('#agent [aria-label="Delete the talk The stairs, wider"]').click());
  await until(again, shows, (s) => s.asks === 1 && s.rows.length === 1, 'it asks first');
  await on(again, () => [...document.querySelectorAll('#agent .asks-first button')].find((b) => b.textContent === 'Yes, delete').click());
  await until(again, shows, (s) => s.rows.length === 1 && !s.asks, 'then it is gone');
  for (let i = 0; i < 200 && file().includes('Two steps more.'); i++) await wait(20);
  check(!file().includes('Two steps more.') && file().includes('Walls'), 'and gone from the file');

  // The plan of a program in Together: nothing is drawn before Start, and the person changes it first (V525).
  const plans = (steps) => window.pad.answer(JSON.stringify({ ask: 'talk', steps, program: { name: 'Helper' } }));
  const draws = (step) => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'hand', step, program: { name: 'Helper' } }))).plan ?? 'free';
  const plan = () => {
    const el = document.querySelector('#agent .plan');
    const steps = [...el.querySelectorAll('li')].map((li) => `${li.querySelector('span').textContent}${li.ariaCurrent ? ' *' : ''}`);
    return el.hidden ? null : { steps: steps.join('|'), start: !!el.querySelector('.yes'), keys: el.querySelectorAll('li button').length, at: document.activeElement.ariaLabel };
  };
  const pushes = (label) => on(again, `() => document.querySelector('#agent .plan [aria-label="${label}"]').click()`);
  await choose(again, 'MCP');
  await on(again, () => document.querySelector('#agent .plus').click());
  check((await on(again, draws)) === 'none', 'without a plan it draws nothing');
  await on(again, plans, ['Slab', 'Columns', 'Stairs', 'Garden']);
  let p = await until(again, plan, (g) => g?.start, 'its plan stands in the talk');
  check(p.steps === 'Slab|Columns|Stairs|Garden' && p.keys === 11, `a line each: ${JSON.stringify(p)}`);
  check(await on(again, () => document.querySelector('#agent .plan li').getBoundingClientRect().top > document.querySelector('#agent .talk').getBoundingClientRect().top), 'from its first step on');
  await shoot(again, 'plan');
  await pushes('Move it up: Stairs');
  p = await until(again, plan, (g) => g.steps.startsWith('Slab|Stairs'), 'a step goes up');
  check(p.at === 'Move it up: Stairs', `and its key keeps the caret: ${p.at}`);
  await pushes('I do this: Stairs');
  await pushes('Leave it out: Garden');
  await until(again, plan, (g) => g.steps === 'Slab|Stairs you do this|Columns|Garden left out', 'one is the person\'s, one is left out');
  await shoot(again, 'plan-changed');
  check((await on(again, draws, 1)) === 'waits', 'still nothing is drawn');
  await on(again, () => document.querySelector('#agent .plan .yes').click());
  await until(again, plan, (g) => !g.start && g.keys === 0, 'Start is pressed once');
  const may = [];
  for (const n of [1, 2, 3, 4]) may.push(await on(again, draws, n));
  check(may.join() === 'free,person,free,nobody', `it draws what is its own: ${may}`);
  await until(again, plan, (g) => g.steps === 'Slab|Stairs you do this|Columns *|Garden left out', 'and the list says where it is');
  check((await on(again, shows)).on === 'New talk', 'what it is started with gives the talk no name');
  await shoot(again, 'plan-started');

  // Answers to press: under the program's last line, and a press is the person's own line (V529).
  await on(again, () => window.pad.answer(JSON.stringify({ ask: 'talk', say: 'Where shall the block stand?', choices: ['North of the patio, its hearth to the south.', 'In the east wing.', 'I sketch it, you build it.'], waits: true, program: { name: 'Helper' } })));
  await until(again, offers, (g) => g === 'North of the patio, its hearth to the south.|In the east wing.|I sketch it, you build it.', 'its answers stand under its line');
  const sight = () => {
    const [talk, first] = ['.talk', '.choices button'].map((s) => document.querySelector(`#agent ${s}`).getBoundingClientRect());
    return first.top >= talk.top - 1 && first.bottom <= talk.bottom + 1;
  };
  await until(again, sight, (g) => g, 'the first is in sight, past the plan');
  await shoot(again, 'choices');
  await on(again, () => document.querySelectorAll('#agent .choices button')[1].click());
  await until(again, offers, (g) => g === '', 'a press takes them away');
  const pressed = await on(again, () => window.pad.answer(JSON.stringify({ ask: 'talk', program: { name: 'Helper' } })));
  check(pressed.includes('"In the east wing."'), `and is the person's line: ${pressed}`);
} finally {
  waiting.forEach((a) => a.end());
  await close();
}
