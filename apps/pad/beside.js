// The program on this computer that opened this page (docs/AGENT.md "The hosts"): it asks the pad on an agent's
// behalf. The page keeps one request waiting there. The reply is a question; the next request carries what the pad
// said to it. The pad decides everything: this file only carries.

/** Ms before the next try when the program does not answer; the last one repeats. */
const AGAIN = [250, 1000, 4000];

/** The program's token, when it opened this page: only it can, from this computer. Else null. */
export function token({ hostname, hash } = location) {
  const own = hostname === '127.0.0.1' || hostname === 'localhost';
  return (own && /^#([0-9a-f]{32})$/.exec(hash)?.[1]) || null;
}

export class Beside {
  /**
   * `page` names this window, which has loaded the drawing. `answer` gives a question to the pad and returns its
   * words. `save` writes the drawing, before another window is given it. `say` hears how the link stands when that changes: `open`, `lost` (tried again), `taken` (another window
   * has the drawing) or `refused`; after the last two it is over. The person may stop it, which `say` hears as null. `beat` is called
   * each time the program has replied, every 25 s at the latest: a window behind others hears replies when its timers stand still.
   */
  constructor({ token, page, answer, save, say, beat = () => {}, ask = (...a) => fetch(...a), wait = (ms) => new Promise((r) => setTimeout(r, ms)) }) {
    Object.assign(this, { token, page, answer, save, say, beat, ask, wait });
    this.state = null;
  }

  /** Asks no more: what waits there is dropped. */
  stop() {
    this.turn?.abort();
    this.turn = null;
    if (!this.over) this.stands(null);
  }

  /** Asks for whom its questions are taken: another program (`mcp`) or the model the person talks to (`local`). */
  async run(who = 'mcp') {
    if (this.over || (this.turn && this.who === who)) return;
    this.turn?.abort();
    this.who = who;
    const { signal } = (this.turn = new AbortController());
    let said = {};
    let tries = 0;
    while (!signal.aborted) {
      let reply = null;
      try {
        reply = await this.ask('/page/next', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', 'X-Ludwig-Session': this.token },
          body: JSON.stringify({ page: this.page, who, ...said }),
          signal,
        });
        if (signal.aborted) return;
        this.over = { 409: 'taken', 403: 'refused' }[reply.status];
        if (this.over) return this.stands(this.over);
        if (!reply.ok) throw new Error(`status ${reply.status}`);
        const next = reply.status === 204 ? null : await reply.json();
        tries = 0;
        this.stands('open');
        if (next?.save) await this.save();
        said = next?.id ? { id: next.id, answer: await this.answer(next.question) } : {};
        this.beat();
      } catch {
        if (signal.aborted) return;
        // What the pad said is kept and sent again: the program knows its question by the id.
        this.stands('lost');
        await this.wait(AGAIN[Math.min(tries++, AGAIN.length - 1)]);
      }
    }
  }

  stands(state) {
    if (state === this.state) return;
    this.state = state;
    this.say(state);
  }
}
