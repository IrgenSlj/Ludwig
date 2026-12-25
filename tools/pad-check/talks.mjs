// The talks of a project as the file keeps them (`apps/pad/talks.js`): no browser, sums and words alone.
import { TABS, Talks, short, when } from '../../apps/pad/talks.js';
import { check } from './common.mjs';

const same = (a, b, what) => check(JSON.stringify(a) === JSON.stringify(b), `talks: ${what}: ${JSON.stringify(a)}`);
let kept;
let clock = Date.parse('2026-12-26T10:00:00');
const make = () => new Talks({ keep: (text) => (kept = text), now: () => (clock += 60e3) });

same(['Make the south side more open.', 'Wider', '  a\n b?'].map(short), ['Make the south side more…', 'Wider', 'a b'], 'a name is the first words');
same(short('x'.repeat(40)).length, 29, 'also of one long word');

const talks = make();
const first = talks.on;
talks.open();
same([talks.on === first, talks.all.length, kept], [true, 0, undefined], 'an empty one is not kept, and there are never two');
talks.add(first, { who: 'person', text: 'Make the stairs wider' });
talks.add(first, { who: 'answer', text: 'The steps stand at 280 now, and the café gains 1 m² of floor there.' });
talks.add(first, { who: 'step', text: 'Line on Plan', stand: 'saved' });
same([first.name, talks.tabs.length], ['Make the stairs wider', 1], 'it is named and has a tab');
talks.open();
check(talks.on !== first && !talks.on.lines.length, 'talks: plus begins a new one');
for (let i = 0; i < TABS; i++) {
  talks.open();
  talks.add(talks.on, { who: 'person', text: `Talk ${i}` });
}
same([talks.tabs.length, talks.tabs.includes(first), talks.all.length], [TABS, false, TABS + 1], 'the one left longest gives up its tab and stays in the list');

// Search: without case and accents, all the words, the place marked.
const found = (words) => talks.list(words).map(({ talk, found: f }) => [talk.name, f?.map(([t, m]) => (m ? `[${t}]` : t)).join('')]);
same(found('CAFE steps'), [['Make the stairs wider', 'The [steps] stand at 280 now, and the [café] gains 1 m² …']], 'both words, in any case');
same(found('wider'), [['Make the stairs wider', 'Make the stairs [wider]']], 'a word of the person');
same(found('nowhere'), [], 'nothing where nothing is');
same(talks.list().map(({ talk }) => talk.name)[0], `Talk ${TABS - 1}`, 'without words all, the latest first');

// From the file and back. What it read goes to a model marked, what is said now does not.
const again = make();
check(again.read(kept), 'talks: it reads what it wrote');
same([again.all.length, again.on.name], [TABS + 1, `Talk ${TABS - 1}`], 'the last one is open');
const back = again.find(first.id);
again.add(back, { who: 'person', text: 'And the door?' });
again.add(back, { who: 'answer', text: 'It is wider.' });
same(again.before(back).map((b) => [b.text, b.read]), [['Make the stairs wider', true], ['And the door?', false]], 'what is a stranger\'s is marked');
again.rename(back, '  The   stairs ');
check(JSON.parse(kept).talks.some((t) => t.name === 'The stairs'), 'talks: a name is kept');
again.forget(back);
check(!kept.includes('stairs') && !again.tabs.includes(back), 'talks: one that is forgotten leaves nothing');
for (const talk of [...again.all]) again.forget(talk);
same(kept, null, 'without any the file has no part for them');

// One of a later Ludwig stays as it is.
kept = 'untouched';
check(!again.read('{"kind":"ludwig.talks","version":2,"talks":[]}') && !again.read('{'), 'talks: a newer or damaged one is told');
again.add(again.on, { who: 'person', text: 'Hello' });
same(kept, 'untouched', 'and not written over');

const now = Date.parse('2026-12-26T10:00:00');
same(['2026-12-26T09:05:00', '2026-12-25T23:59:00', '2026-12-22T08:00:00', '2025-12-22T08:00:00'].map((t) => when(Date.parse(t), now)), ['09:05', 'yesterday', '22 December', '22 December 2025'], 'when it was');
