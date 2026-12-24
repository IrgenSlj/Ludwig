// The AI window (T5): its key and tabs, and what the page asks for. With No AI that is nothing.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const TOKEN = '0123456789abcdef0123456789abcdef';
let book = '';
const waiting = [];
/** A program on this computer that opened the page: it gives the drawing, takes it back, and has no question. */
const host = (name, q, a) => {
  if (name === 'page/book') return a.writeHead(200).end(q.method === 'GET' ? book : '{}'), true;
  if (name === 'page/next') return waiting.push(a), true;
  return false;
};
const { url, browser, asked, close } = await served(host);
const look = () => {
  const [p, key, line] = ['#agent', '#ai-key', '#line-key'].map((q) => document.querySelector(q));
  const box = (el) => (({ left, right, top, bottom, width }) => ({ left, right, top, bottom, width }))(el.getBoundingClientRect());
  const tabs = [...p.querySelectorAll('button')].filter((b) => b.hasAttribute('aria-pressed'));
  return {
    shown: getComputedStyle(p).display !== 'none', key: !key.hidden && box(key), line: box(line), at: box(p), wide: innerWidth, high: innerHeight,
    tabs: tabs.map((b) => b.textContent).join(), tab: tabs.find((b) => b.getAttribute('aria-pressed') === 'true')?.textContent ?? null,
    says: p.querySelector('.note')?.textContent ?? '', waits: key.classList.contains('waits'),
  };
};
const press = (tab) => on(tab, () => document.querySelector('#ai-key').click());
const choose = (tab, name) => on(tab, (name) => [...document.querySelectorAll('#agent button')].find((b) => b.textContent === name).click(), name);
const apart = (a, b) => a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
const shoot = async (tab, name) => {
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  let got = await until(tab, look, (g) => g.key, 'its key is there');
  check(!got.shown && got.key.bottom <= got.line.top && Math.abs(got.key.right - got.line.right) < 1, 'closed at first, its key over the line\'s');

  // What the page loads of itself after its start comes first; then every request counts.
  for (let n = -1; n !== asked.length; await wait(700)) n = asked.length;
  const before = asked.length;
  await press(tab);
  got = await until(tab, look, (g) => g.shown && g.tab, 'the key opens it');
  check(got.tabs === 'No AI,Local model,MCP' && got.tab === 'No AI', `with No AI on: ${got.tabs}, ${got.tab}`);
  check(got.at.width >= 264 && Math.abs(got.at.width / got.wide - 0.25) < 0.02, `a quarter of the screen: ${got.at.width}`);
  check(got.at.top < 80 && got.high - got.at.bottom < 20, `as high as the screen: ${got.at.top} to ${got.at.bottom}`);
  check(apart(got.at, got.key) && apart(got.at, got.line), 'the keys stay free');
  await shoot(tab, 'none');
  await on(tab, () => window.pad.send({ do: 'line', open: true }));
  await wait(200);
  got = await on(tab, look);
  const line = await on(tab, () => document.querySelector('#line').getBoundingClientRect().top);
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
  check(got.at.left <= 12 && got.wide - got.at.right <= 12, `a phone's whole width: ${got.at.left} to ${got.at.right} of ${got.wide}`);
  check(apart(got.key, got.line) && apart(got.at, got.key) && apart(got.at, got.line), 'its keys stay free there too');
  await shoot(tab, 'phone');
  await tab.size(1200, 800);

  // Opened by a program: the link stands from the start, stops with No AI and comes back with MCP.
  book = await on(tab, () => window.pad.pad.book());
  const other = await browser.tab();
  await other.size(1200, 800);
  // Another name for this computer: a page of its own, where no tab was chosen yet.
  await other.open(`${url('ludwig').replace('127.0.0.1', 'localhost')}#${TOKEN}`);
  await ready(other);
  const next = () => asked.filter((n) => n === 'page/next').length;
  const patient = async (n) => { for (let i = 0; i < 100 && next() < n; i++) await wait(20); };
  await patient(1);
  check(next() === 1, 'its page asks the program for a question');
  waiting.shift()?.writeHead(204).end();
  await patient(2);
  got = await on(other, look);
  if (!got.shown) await press(other);
  got = await until(other, look, (g) => g.shown && g.tab === 'MCP' && /^Connected/.test(g.says), 'and says that it is connected');
  await shoot(other, 'program');
  const dropped = new Promise((r) => waiting[0].on('close', () => r(true)));
  await choose(other, 'No AI');
  check(await Promise.race([dropped, wait(3000)]), 'No AI drops the request that waits');
  await wait(1000);
  check(next() === 2, `and none follows: ${next()}`);
  await choose(other, 'MCP');
  await patient(3);
  check(next() === 3, 'MCP asks again');
} finally {
  waiting.forEach((a) => a.end());
  await close();
}
