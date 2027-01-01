// The page beside a program that asks for an agent: what the pad answers on the real module, and the carrying.

import { Beside, token } from '../../apps/pad/beside.js';
import { FileBook } from '../../apps/pad/filebook.js';
import { FX } from '../../apps/pad/wasm.js';
import { check } from './common.mjs';
import { analysis, drafting } from './drafting-pad.mjs';

const pad = await drafting(41, analysis);
const ask = (q) => {
  const { text, bits } = pad.answer(JSON.stringify(q));
  return { bits, ...JSON.parse(text) };
};
const { session, revision, sheet, book } = ask({ ask: 'read', known: null });
check(book.sheets[0].head.meta.id === sheet, 'read: the open book, and the sheet in hand');
const at = { session, revision, sheet };
check(!('book' in ask({ ask: 'read', known: at })), 'read: a book that is known is not sent again');
const line = { id: 'line', args: { refs: [[0, 0], [30, 40]] }, checks: [{ item: 0, length: 50 }] };
const { record, summary, bits: dry } = ask({ ask: 'propose', at, request: line });
check(record.ok && dry === (FX.SCENE | FX.CHROME), 'propose: checked, and shown to the person; nothing to save');
check(summary === `line on ${sheet}: makes 1 item (length 50); 1 check passed.`, `propose: ${summary}`);
const made = ask({ ask: 'commit', at, proposal: record.proposal });
check(made.revision === revision + 1 && made.bits & FX.SCENE && made.bits & FX.BOOK, 'commit: drawn and to be saved');
check(ask({ ask: 'commit', at, proposal: record.proposal }).refused.code === 'stale', 'commit: once only');
check(ask({ ask: 'receipt', proposal: record.proposal }).revision === made.revision, 'receipt: for a lost answer');
check(JSON.parse(pad.answer('é{').text).refused.code === 'bad_request', 'a question that does not read is refused');

const key = '0123456789abcdef0123456789abcdef';
check(token({ hostname: '127.0.0.1', hash: `#${key}` }) === key, 'the program on this computer gives a token');
check(token({ hostname: 'example.org', hash: `#${key}` }) === null, 'a page from elsewhere has none');
check(token({ hostname: '127.0.0.1', hash: '#sheet-2' }) === null, 'another address part is no token');

/** Runs the page's side against these replies in turn; returns what it sent, said and waited. */
async function run(replies) {
  const [sent, states, waits] = [[], [], []];
  let beats = 0;
  await new Beside({
    token: key,
    page: 'p1',
    answer: (q) => `said ${q}`,
    say: (s) => states.push(s),
    beat: () => (beats += 1),
    wait: async (ms) => waits.push(ms),
    ask: async (path, { method, headers, body }) => {
      sent.push({ path, method, token: headers['X-Ludwig-Session'], ...JSON.parse(body) });
      const [status, reply] = replies.shift();
      if (!status) throw new TypeError('no connection');
      return { status, ok: status < 300, json: async () => reply };
    },
  }).run();
  return { sent, states, waits, beats };
}
const { sent, states, waits, beats } = await run([
  [204], [200, { id: 7, question: 'a' }], [0], [500], [0], [0], [200, { id: 8, question: 'b' }], [204], [0], [409],
]);
const carried = sent.map((s) => s.answer ?? '-').join(',');
check(carried === '-,-,said a,said a,said a,said a,said a,said b,-,-', `an answer is sent until it is taken: ${carried}`);
check(sent.every((s) => s.path === '/page/next' && s.method === 'POST' && s.token === key), 'each request has the token');
check(sent.every((s) => s.page === 'p1') && sent[2].id === 7, 'the page and the question are named');
check(states.join() === 'open,lost,open,lost,taken', `the person hears each change once: ${states}`);
check(beats === 4, `each reply is a beat, for what a sleeping timer left undone: ${beats}`);
check(waits.join() === '250,1000,4000,4000,250', `it waits longer each time, and short again after an answer: ${waits}`);
check((await run([[403]])).states.join() === 'refused', 'a token no longer known ends it');
{
  // The person stops it (No AI) and lets it go on: the request that waits is dropped, and nothing is asked meanwhile.
  const [log, states] = [[], []];
  const link = new Beside({
    token: key, page: 'p1', answer: (q) => q, say: (s) => states.push(s),
    ask: (path, { signal }) => new Promise((ok, no) => {
      log.push(signal);
      if (log.length === 1) return ok({ status: 204, ok: true });
      signal.addEventListener('abort', () => no(new Error('dropped')));
    }),
  });
  const later = () => new Promise((r) => setTimeout(r, 5));
  link.run();
  link.run();
  await later();
  check(log.length === 2 && states.join() === 'open', `one request at a time, however often it is started: ${log.length}`);
  link.stop();
  await later();
  check(log[1].aborted && log.length === 2 && states.length === 2 && states[1] === null, `stopped, it asks no more: ${states}`);
  link.run();
  await later();
  check(log.length === 3, 'and goes on when asked to');
  link.stop();
}
{
  // Another window opens the drawing: this one saves all of it before it asks again, which hands the drawing over.
  const log = [];
  let written;
  const replies = [{ save: true }, null];
  const link = new Beside({
    token: key, page: 'p1', answer: () => log.push('asked'), say: (s) => log.push(s),
    save: () => (log.push('saves'), new Promise((r) => (written = r))),
    ask: async (path, { body }) => {
      log.push(Object.keys(JSON.parse(body)).join());
      const reply = replies.shift();
      return reply ? { status: 200, ok: true, json: async () => reply } : { status: 409, ok: false };
    },
  });
  const over = link.run();
  await new Promise((r) => setTimeout(r, 5));
  check(log.join(' ') === 'page,who open saves', `it saves first: ${log.join(' ')}`);
  written();
  await over;
  check(log.join(' ') === 'page,who open saves page,who taken', `and then asks again, with nothing to answer: ${log.join(' ')}`);
}

/** A file-backed book against a program that gives these replies in turn. */
function filed(replies) {
  const log = { calls: [], notes: [], waits: 0 };
  let drawn = 'one';
  const book = new FileBook({
    call: async (method, body) => {
      log.calls.push(body ?? method);
      const [status, reply] = await replies.shift();
      if (!status) throw new TypeError('no connection');
      return { ok: status < 300, arrayBuffer: async () => new TextEncoder().encode(reply), json: async () => reply };
    },
    pack: async () => `packed ${drawn}`,
    unpack: async (bytes) => new TextDecoder().decode(bytes).replace('packed ', ''),
    report: (note) => log.notes.push(note),
    wait: async () => log.waits++,
  });
  return { book, log, draw: (text) => ((drawn = text), book.change()) };
}
const no = (code, detail = '') => ({ error: { code, detail } });
{
  let first;
  const { book, log, draw } = filed([
    [200, 'packed file'], new Promise((r) => (first = r)), [200, {}], [500, no('io', 'disk full')], [0], [200, {}],
  ]);
  let loaded = null;
  check((await book.restore((text) => ((loaded = text), true))) && loaded === 'file', 'the file opens unpacked');
  await book.flush();
  check(log.calls.length === 1 && !book.unsaved, 'nothing drawn, nothing written');
  check(draw('one') === true && book.unsaved, 'a change is to be written');
  const writing = book.flush();
  await null;
  draw('two');
  draw('three');
  book.flush();
  check(book.unsaved, 'a write on its way is not saved yet');
  first([200, {}]);
  await writing;
  check(log.calls.slice(1).join() === 'packed one,packed three', `one write at a time, the last state last: ${log.calls}`);
  check(!book.unsaved && log.notes.length === 0, 'saved, and nothing to say');
  draw('four');
  await book.flush();
  check(log.calls.slice(3).join() === 'packed four,packed four,packed four' && log.waits === 2, 'a failed write is tried again');
  check(!book.unsaved && log.notes.length === 2 && log.notes[1] === '', 'the person hears it once, and that it is over');
}
for (const [code, words] of [['taken', /Another window/], ['file_changed', /changed outside/], ['forbidden', /no longer knows/]]) {
  const { book, log, draw } = filed([[200, 'packed file'], [409, no(code)]]);
  await book.restore(() => true);
  draw('one');
  await book.flush();
  check(words.test(log.notes[0]) && book.unsaved && draw('two') === false, `${code}: said, and no more writes`);
  await book.flush();
  check(log.calls.length === 2, `${code}: the file is left alone`);
}
for (const [replies, takes, why] of [
  [[[500, no('unreadable', 'not a book')]], true, /not a book/],
  [[[200, 'packed file']], false, /does not read/],
  [[[0]], true, /no connection/],
]) {
  const { book, log, draw } = filed(replies);
  check((await book.restore(() => takes)) === false && why.test(log.notes[0]), `an unopened file is named: ${log.notes}`);
  check(draw('one') === false && (await book.flush(), log.calls.length === 1), 'and never written over');
}
