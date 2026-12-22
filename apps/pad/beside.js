// The program on this computer that opened this page (docs/AGENT-MODEL.md "Hosts"): it asks the pad on an agent's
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
   * words. `say` hears how the link stands when that changes: `open`, `lost` (tried again), `taken` (another window
   * has the drawing) or `refused`; after the last two it is over.
   */
  constructor({ token, page, answer, say, ask = (...a) => fetch(...a), wait = (ms) => new Promise((r) => setTimeout(r, ms)) }) {
    Object.assign(this, { token, page, answer, say, ask, wait });
    this.state = null;
  }

  async run() {
    let said = {};
    let tries = 0;
    for (;;) {
      let reply = null;
      try {
        reply = await this.ask('/page/next', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', 'X-Ludwig-Session': this.token },
          body: JSON.stringify({ page: this.page, ...said }),
        });
        if (reply.status === 409) return this.stands('taken');
        if (reply.status === 403) return this.stands('refused');
        if (!reply.ok) throw new Error(`status ${reply.status}`);
        const next = reply.status === 204 ? null : await reply.json();
        tries = 0;
        this.stands('open');
        said = next ? { id: next.id, answer: this.answer(next.question) } : {};
      } catch {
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
