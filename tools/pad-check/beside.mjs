// The page beside a program that asks for an agent: what the pad answers on the real module, and the carrying.

import { Beside, token } from '../../apps/pad/beside.js';
import { FX } from '../../apps/pad/wasm.js';
import { check } from './common.mjs';
import { analysis, drafting } from './drafting.mjs';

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
check(record.ok && dry === 0, 'propose: checked, and nothing to draw again');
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
  await new Beside({
    token: key,
    answer: (q) => `said ${q}`,
    say: (s) => states.push(s),
    wait: async (ms) => waits.push(ms),
    ask: async (path, { method, headers, body }) => {
      sent.push({ path, method, token: headers['X-Ludwig-Session'], ...JSON.parse(body) });
      const [status, reply] = replies.shift();
      if (!status) throw new TypeError('no connection');
      return { status, ok: status < 300, json: async () => reply };
    },
  }).run();
  return { sent, states, waits };
}
const { sent, states, waits } = await run([
  [204], [200, { id: 7, question: 'a' }], [0], [500], [0], [0], [200, { id: 8, question: 'b' }], [204], [0], [409],
]);
const carried = sent.map((s) => s.answer ?? '-').join(',');
check(carried === '-,-,said a,said a,said a,said a,said a,said b,-,-', `an answer is sent until it is taken: ${carried}`);
check(sent.every((s) => s.path === '/page/next' && s.method === 'POST' && s.token === key), 'each request has the token');
check(new Set(sent.map((s) => s.page)).size === 1 && sent[2].id === 7, 'the page and the question are named');
check(states.join() === 'open,lost,open,lost,taken', `the person hears each change once: ${states}`);
check(waits.join() === '250,1000,4000,4000,250', `it waits longer each time, and short again after an answer: ${waits}`);
check((await run([[403]])).states.join() === 'refused', 'a token no longer known ends it');
