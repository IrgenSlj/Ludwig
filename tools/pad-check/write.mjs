// Writing to a program in the AI window: what is typed reaches it with its next question, once; its answer stands under it, and the
// window says who reads and what has not been read yet.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const TOKEN = '0123456789abcdef0123456789abcdef';
/** The page's waiting request, and what the pad said to each question, by its number. */
let waiting = null;
const answers = new Map();
let book = null;
const host = (name, q, a) => {
  if (name === 'page/book') return a.writeHead(200).end(q.method === 'GET' ? book : '{}'), true;
  if (name === 'page/models') return a.writeHead(200).end('{"models":[]}'), true;
  if (name !== 'page/next') return false;
  let body = '';
  q.on('data', (part) => (body += part)).on('end', () => {
    const { id, answer } = JSON.parse(body);
    if (id) answers.set(id, JSON.parse(answer));
    waiting = a;
  });
  return true;
};
const { url, browser, close } = await served(host);
let asked = 0;
let heard = null;
/** The program asks the page, as `ludwig draft open` does for it. */
async function ask(question) {
  for (let i = 0; i < 200 && !waiting; i++) await wait(20);
  if (!waiting) throw new Error('the page asks for no question');
  const id = ++asked;
  const out = waiting;
  waiting = null;
  out.writeHead(200).end(JSON.stringify({ id, question: JSON.stringify({ ...question, program: { name: 'Draughty <b>', heard } }) }));
  for (let i = 0; i < 200 && !answers.has(id); i++) await wait(20);
  const answer = answers.get(id);
  heard = answer?.words?.heard ?? heard;
  return answer;
}
const look = () => {
  const p = document.querySelector('#agent');
  const field = p.querySelector('textarea');
  return {
    note: p.querySelector('.note').textContent, field: field.placeholder, off: field.disabled, typed: field.value, tab: p.querySelector('.name').textContent,
    said: [...p.querySelectorAll('.log p')].map((l) => `${l.className}: ${l.firstChild.textContent}`), unread: [...p.querySelectorAll('.log small')].map((s) => s.textContent),
  };
};
const enter = () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  book = await on(tab, () => window.pad.pad.book());
  // Another name for this computer: a page of its own, as a program opens it with its file.
  await tab.open(`${url().replace('127.0.0.1', 'localhost')}#${TOKEN}`);
  await ready(tab);
  await on(tab, () => document.querySelector('#ai-key').click());
  let got = await until(tab, look, (g) => g.tab === 'MCP' && /yet/.test(g.note), 'the window of a page that a program opened');
  check(got.off && got.field === 'No program is connected' && /^No program is connected/.test(got.note), `with none connected the field says so: ${got.field}, ${got.note}`);

  await ask({ ask: 'read' });
  got = await until(tab, look, (g) => !g.off, 'once one has asked, it can be written to');
  check(got.field === 'Write to Draughty <b>' && got.note === 'Draughty <b> reads what you write here with its next step.', `by its name, as text: ${got.field}, ${got.note}`);
  const write = async (words) => {
    await on(tab, () => document.querySelector('#agent textarea').focus());
    await tab.type(words);
    await on(tab, enter);
  };
  await write('make the patio round');
  await write('and deeper');
  got = await until(tab, look, (g) => g.said.length === 2, 'what was typed stands');
  check(got.said.join() === 'typed: make the patio round,typed: and deeper' && got.unread.length === 2 && !got.typed, `not read yet, and the field is free: ${JSON.stringify(got)}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-write.png`, Buffer.from(await tab.shot(), 'base64'));

  const first = await ask({ ask: 'settings' });
  check(first?.words?.said.join() === 'make the patio round,and deeper', `the program reads it with the answer to what it asks: ${JSON.stringify(first?.words)}`);
  const next = await ask({ ask: 'talk', say: 'Round, 4 m wide.', waits: true });
  check(next?.waiting === true && !next.words, `and once: ${JSON.stringify(next)}`);
  got = await until(tab, look, (g) => g.said.length === 3, 'its answer stands under it');
  check(got.said[2] === 'said: Round, 4 m wide.' && !got.unread.length, `and the words as read: ${JSON.stringify(got)}`);
  check(got.note === 'Draughty <b> waits for your word.', `it says who waits: ${got.note}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-read.png`, Buffer.from(await tab.shot(), 'base64'));
  await write('good');
  const last = await ask({ ask: 'talk', waits: true });
  check(last?.words?.said.join() === 'good' && last.waiting === false, `a program that waits has the next word: ${JSON.stringify(last)}`);
} finally {
  await close();
}
